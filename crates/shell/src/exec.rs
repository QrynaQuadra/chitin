use std::collections::HashMap;
use std::env;
use std::fs::{File, OpenOptions};
use std::io::{self, PipeReader, Read, Write};
use std::path::{Path, PathBuf};
use std::process::{self, Child, Stdio};
use std::rc::Rc;
use std::thread;

use tools::glob;

use crate::builtins;
use crate::ir::{parse_jsonl, Envelope};
use crate::kit::{stack_position, Callable, Scope};
use crate::object::{by_index, from_path, render, Style};
use crate::parse::{self, Command, ErrorTarget, Expr, Part, Pipeline, Source, Stmt, StmtKind};
use crate::term::{interrupted, Terminal};
use crate::value::Value;

#[derive(Default)]
pub struct Shell {
    /// Blocks have no scope of their own: `let` inside one updates the same variable.
    pub scope: Rc<Scope>,
    /// Parameters and variables of the running function; it can read `scope` but not change it.
    pub locals: Option<HashMap<String, Value>>,
    /// Kits loaded so far, by full path.
    pub kits: HashMap<PathBuf, Rc<Scope>>,
    /// Kits that are being loaded, to find circular imports.
    pub loading: Vec<PathBuf>,
    /// Stack address at the start of `run`.
    pub stack: usize,
    /// `$last`: the objects printed most recently, so `open 2` means the second line on screen.
    pub last: Vec<Envelope>,
    picked: Option<Vec<Envelope>>,
    focus: Vec<PathBuf>,
    pub status: i32,
    /// Status before the running pipeline, for `exit`.
    previous: i32,
    /// Set in an interactive shell on a terminal.
    pub terminal: Option<Terminal>,
}

#[derive(Debug)]
pub enum Stop {
    Exit(i32),
    /// Ctrl-C in the interactive shell.
    Interrupted,
    /// `return`, on its way to the call.
    Return(Option<Value>),
    /// Script error: line (and column for parse errors) plus message.
    Error { line: usize, col: Option<usize>, msg: String, incomplete: bool },
}

struct Listing {
    items: Vec<Envelope>,
    style: Style,
    /// Taken from `$last` or the selection; printing it must not replace them.
    from_session: bool,
}

/// What flows between two pipeline stages.
enum Stream {
    Inherit,
    File(File),
    Pipe(PipeReader),
    Text(Vec<u8>),
    Objects(Listing),
}

#[derive(Clone, Copy, PartialEq)]
enum Mode {
    Print,
    /// `let x = …` and `for x in …`: keep the result, print nothing.
    Capture,
    /// `if (…)`: objects are only tested, command output is printed.
    Test,
}

pub enum Failure {
    /// The command failed: report it, set the exit status, go on.
    Command(i32, String),
    /// The script itself is wrong: stop it.
    Fatal(String),
    /// From inside a function, with its own line.
    Stop(Stop),
    Exit(i32),
    Interrupted,
}

impl From<String> for Failure {
    fn from(msg: String) -> Self {
        Failure::Fatal(msg)
    }
}

fn failed<T>(msg: impl Into<String>) -> Result<T, Failure> {
    Err(Failure::Command(1, msg.into()))
}

impl Shell {
    pub fn run(&mut self, src: &str) -> Result<(), Stop> {
        self.stack = stack_position();
        let mut names = self.scope.vars.keys().chain(self.scope.kits.keys()).cloned().collect();
        let program = parse::parse(src, &mut names).map_err(|e| Stop::Error {
            line: e.line,
            col: Some(e.col),
            msg: e.msg,
            incomplete: e.incomplete,
        })?;
        self.block(&program)
    }

    pub fn var(&self, name: &str) -> Option<&Value> {
        let local = self.locals.as_ref().and_then(|locals| locals.get(name));
        local.or_else(|| self.scope.vars.get(name))
    }

    fn set_var(&mut self, name: &str, value: Value) {
        let vars = match &mut self.locals {
            Some(locals) => locals,
            None => &mut Rc::make_mut(&mut self.scope).vars,
        };
        vars.insert(name.into(), value);
    }

    pub fn block(&mut self, stmts: &[Stmt]) -> Result<(), Stop> {
        // Checked here so that `while (true) { }` ends too.
        if interrupted() {
            return Err(Stop::Interrupted);
        }
        stmts.iter().try_for_each(|stmt| self.stmt(stmt))
    }

    fn stmt(&mut self, stmt: &Stmt) -> Result<(), Stop> {
        let stop = |f: Failure| match f {
            Failure::Stop(stop) => stop,
            Failure::Exit(code) => Stop::Exit(code),
            Failure::Interrupted => Stop::Interrupted,
            Failure::Command(_, msg) | Failure::Fatal(msg) => {
                Stop::Error { line: stmt.line, col: None, msg, incomplete: false }
            }
        };
        match &stmt.kind {
            StmtKind::Pipe(p) => {
                self.pipeline(p, Mode::Print).map_err(stop)?;
            }
            StmtKind::Let(name, source) => {
                let value = self.source(source).map_err(stop)?;
                self.set_var(name, value);
            }
            StmtKind::Fn(name, f) => self.define(name, Callable::Fn(f.clone())),
            StmtKind::Object(name, t) => self.define(name, Callable::Object(t.clone())),
            StmtKind::Import(target) => self.import(target).map_err(stop)?,
            StmtKind::Export(inner) => {
                self.export(inner).map_err(|e| stop(e.into()))?;
                self.stmt(inner)?;
            }
            StmtKind::Return(source) => {
                let value = source.as_ref().map(|s| self.source(s)).transpose().map_err(stop)?;
                return Err(Stop::Return(value));
            }
            StmtKind::If(cond, then, otherwise) => {
                let hit = self.test(cond).map_err(stop)?;
                self.block(if hit { then } else { otherwise })?;
            }
            StmtKind::While(cond, body) => {
                while self.test(cond).map_err(stop)? {
                    self.block(body)?;
                }
            }
            StmtKind::For(name, source, body) => {
                let items = match self.source(source).map_err(stop)? {
                    Value::List(items) => items,
                    Value::Str(s) => s.lines().map(|l| Value::Str(l.into())).collect(),
                    v => return Err(stop(format!("for: cannot loop over {}", v.type_name()).into())),
                };
                for item in items {
                    self.set_var(name, item);
                    self.block(body)?;
                }
            }
        }
        Ok(())
    }

    fn source(&mut self, source: &Source) -> Result<Value, Failure> {
        let pipe = match source {
            Source::Expr(e) => return self.eval(e, None),
            Source::Pipe(p) => p,
        };
        Ok(match self.pipeline(pipe, Mode::Capture)? {
            Stream::Objects(l) => Value::List(l.items.into_iter().map(Value::Obj).collect()),
            Stream::Text(t) => Value::Str(String::from_utf8_lossy(&t).trim_end_matches('\n').into()),
            _ => Value::Str(String::new()),
        })
    }

    /// A command is true when it succeeds, an object pipeline when it also finds something.
    fn test(&mut self, source: &Source) -> Result<bool, Failure> {
        let pipe = match source {
            Source::Expr(e) => {
                let status = self.status;
                let hit = self.eval(e, None)?.truthy()?;
                self.status = status;
                return Ok(hit);
            }
            Source::Pipe(p) => p,
        };
        let out = self.pipeline(pipe, Mode::Test)?;
        let found = !matches!(out, Stream::Objects(l) if l.items.is_empty());
        // The condition answered the question; it is not the script's exit status.
        Ok(std::mem::take(&mut self.status) == 0 && found)
    }

    /// Selection made by `pick`, else the last listing.
    pub fn selection(&self) -> &[Envelope] {
        self.picked.as_deref().unwrap_or(&self.last)
    }

    /// Work out the words of one command. This may run functions, so it happens before the
    /// pipeline starts any program: a nested one would take the terminal from it.
    fn prepare(&mut self, cmd: &Command, alone: bool) -> Result<Ready, Failure> {
        let mut ready = Ready::default();
        match &cmd.stderr {
            None => {}
            Some(ErrorTarget::Stdout) => ready.errors = Some(Errors::Stdout),
            Some(ErrorTarget::File(word, append)) => {
                let path = self.join(word, None)?;
                let file = open_target(&path, *append);
                ready.errors = Some(Errors::File(file.map_err(|e| Failure::Command(1, e))?));
            }
        }
        for (path, word) in [(&mut ready.stdin, &cmd.stdin), (&mut ready.stdout, &cmd.stdout)] {
            if let Some(word) = word {
                *path = Some(self.join(word, None)?);
            }
        }
        if let Some(Expr::Call(kit, name, args)) = &cmd.call {
            let args = args.iter().map(|a| self.eval(a, None)).collect::<Result<_, _>>()?;
            ready.start = Some(match self.call(kit.as_deref(), name, args)? {
                Some(value) => stream_of(value)?,
                None if alone && ready.stdout.is_none() => Stream::Text(Vec::new()),
                None => return Err(format!("{name}: returned no value").into()),
            });
            return Ok(ready);
        }
        if let Some(call) = &cmd.call {
            // `name(…).field`
            ready.start = Some(stream_of(self.eval(call, None)?)?);
            return Ok(ready);
        }
        // `$big | show`: a variable holding objects starts a pipeline.
        if let [word] = cmd.words.as_slice() {
            if let [Part::Dollar(name)] = word.as_slice() {
                if let Some(Value::List(items)) = self.var(name) {
                    let objects = items.iter().map(|v| match v {
                        Value::Obj(e) => Ok(e.clone()),
                        v => Err(format!("${name} holds a {}, not objects", v.type_name())),
                    });
                    ready.start = Some(objects_of(objects.collect::<Result<_, _>>()?));
                    return Ok(ready);
                }
            }
        }
        for (i, word) in cmd.words.iter().enumerate() {
            if i > 0 && word.iter().any(|part| matches!(part, Part::Wild(_))) {
                ready.words.extend(self.expand(word)?);
            } else {
                ready.words.push(self.join(word, None)?);
            }
        }
        Ok(ready)
    }

    /// File names for a word with `*` or `?`. Everything else in the word is plain text.
    fn expand(&mut self, word: &[Part]) -> Result<Vec<String>, Failure> {
        let mut pattern = String::new();
        for part in word {
            match part {
                Part::Wild(c) => pattern.push(*c),
                part => pattern += &glob::escape(&self.join(std::slice::from_ref(part), None)?),
            }
        }
        let found = glob::expand(&pattern);
        if found.is_empty() {
            let text = self.join(word, None)?;
            return failed(format!("no file matches {text} (quote it if it is text)"));
        }
        Ok(found)
    }

    fn pipeline(&mut self, commands: &Pipeline, mode: Mode) -> Result<Stream, Failure> {
        let alone = commands.len() == 1;
        let previous = std::mem::take(&mut self.status);
        let ready = commands.iter().map(|cmd| self.prepare(cmd, alone)).collect::<Result<Vec<_>, _>>();
        // Only now: a function in the words has run pipelines of its own.
        self.previous = previous;
        let ready = match ready {
            Ok(ready) => ready,
            // For example no file for `*.txt`: nothing ran, the script goes on.
            Err(Failure::Command(code, msg)) => {
                eprintln!("chitin: {msg}");
                self.status = code;
                return Ok(Stream::Text(Vec::new()));
            }
            Err(stop) => return Err(stop),
        };
        let mut children: Vec<Child> = Vec::new();
        let mut stream = Stream::Inherit;
        let mut result = Ok(());
        // Set when the last stage is a child whose exit code decides the status.
        let mut wait_last = false;
        for (i, (cmd, ready)) in commands.iter().zip(ready).enumerate() {
            let last = i + 1 == commands.len();
            // A function that starts the pipeline has set the status already.
            if ready.start.is_none() {
                self.status = 0;
            }
            let before = children.len();
            let errors = ready.errors.as_ref().map(Errors::again).transpose()?;
            let target = ready.stdout.clone();
            stream = match self.stage(cmd, ready, stream, alone, last, mode, &mut children) {
                Ok(next) => next,
                Err(Failure::Command(code, msg)) => {
                    self.status = code;
                    report(errors, target, &format!("chitin: {msg}\n"))
                }
                Err(stop) => {
                    result = Err(stop);
                    stream = Stream::Inherit;
                    break;
                }
            };
            wait_last = last && children.len() > before;
        }
        if result.is_ok() {
            stream = self.finish(stream, mode)?;
        } else {
            drop(stream);
            stream = Stream::Inherit;
        }
        let count = children.len();
        for (i, child) in children.iter_mut().enumerate() {
            let code = wait(child);
            if wait_last && i + 1 == count {
                self.status = code;
            }
            if code == INTERRUPTED && self.terminal.is_some() && result.is_ok() {
                result = Err(Failure::Interrupted);
            }
        }
        if let Some(terminal) = &self.terminal {
            terminal.reclaim();
        }
        result.map(|()| stream)
    }

    /// Print or collect what the last stage produced.
    fn finish(&mut self, stream: Stream, mode: Mode) -> Result<Stream, Failure> {
        match (stream, mode) {
            (Stream::Objects(l), Mode::Print) => {
                print_text(render(&l.items, l.style).as_bytes());
                self.shown(&l);
                Ok(Stream::Inherit)
            }
            (Stream::Text(t), Mode::Print | Mode::Test) => {
                print_text(&t);
                Ok(Stream::Inherit)
            }
            (Stream::Pipe(mut out), Mode::Capture) => {
                let mut buf = Vec::new();
                out.read_to_end(&mut buf).map_err(|e| format!("read: {e}"))?;
                Ok(Stream::Text(buf))
            }
            (stream, _) => Ok(stream),
        }
    }

    fn shown(&mut self, listing: &Listing) {
        if !listing.from_session {
            self.last = listing.items.clone();
            self.picked = None;
        }
    }

    fn stage(
        &mut self,
        cmd: &Command,
        ready: Ready,
        mut input: Stream,
        alone: bool,
        last: bool,
        mode: Mode,
        children: &mut Vec<Child>,
    ) -> Result<Stream, Failure> {
        let (name, args) = match ready.words.split_first() {
            Some((name, args)) => (name.as_str(), args),
            None => ("", [].as_slice()),
        };
        if let Some(path) = &ready.stdin {
            match File::open(path) {
                Ok(f) => input = Stream::File(f),
                Err(e) => return failed(format!("{path}: {e}")),
            }
        }
        let mut target = None;
        if let Some(path) = &ready.stdout {
            target = Some(open_target(path, cmd.append).map_err(|e| Failure::Command(1, e))?);
        }

        let output = match name {
            _ if ready.start.is_some() => ready.start.unwrap_or(Stream::Inherit),
            "help" => Stream::Text(builtins::HELP.into()),
            "clear" => Stream::Text(builtins::CLEAR.into()),
            "echo" => Stream::Text((args.join(" ") + "\n").into()),
            "pwd" => match env::current_dir() {
                Ok(p) => Stream::Text(format!("{}\n", p.display()).into()),
                Err(e) => return failed(format!("pwd: {e}")),
            },
            "cd" | "focus" | "back" | "exit" | "quit" => {
                if !alone {
                    return Err(Failure::Fatal(format!("{name}: cannot be used in a pipeline")));
                }
                self.session_command(name, args)?;
                Stream::Text(Vec::new())
            }
            "env" if args.is_empty() => {
                let all = env::vars_os().map(|(k, v)| format!("{}={}\n", k.display(), v.display()));
                let mut all: Vec<String> = all.collect();
                all.sort();
                Stream::Text(all.concat().into())
            }
            "env" => {
                if !alone {
                    return Err(Failure::Fatal("env: cannot be set in a pipeline".into()));
                }
                set_environment(args)?;
                Stream::Text(Vec::new())
            }
            "filter" | "show" | "pick" => {
                let listing = self.verb(name, args, cmd, input)?;
                if name == "show" {
                    if last && target.is_none() && mode == Mode::Print {
                        self.shown(&listing);
                    }
                    Stream::Text(render(&listing.items, Style::Table).into())
                } else {
                    Stream::Objects(listing)
                }
            }
            "open" => Stream::Objects(self.open(args)?),
            _ if name == "ls"
                || name == "ps"
                || name == "df"
                || (matches!(name, "molt" | "service") && args.first().is_some_and(|a| a == "list")) =>
            {
                Stream::Objects(self.listing(name, args, ready.errors, children)?)
            }
            _ => {
                let capture = target.is_none() && (!last || mode == Mode::Capture);
                let mut args = args.to_vec();
                // `ps | filter … | kill`: only the reference goes on, never the object.
                let reference = match name {
                    "kill" => Some(("process", "pid", "kill: needs processes from ps")),
                    "service" => Some(("service", "ref", "service: needs services from service list")),
                    _ => None,
                };
                if let (Some((kind, field, message)), Stream::Objects(l)) = (reference, &input) {
                    if l.items.is_empty() {
                        return Ok(Stream::Text(Vec::new()));
                    }
                    for e in &l.items {
                        match e.fields.get(field) {
                            Some(value) if e.kind == kind => args.push(value.text()?),
                            _ => return Err(Failure::Fatal(message.into())),
                        }
                    }
                    input = Stream::Inherit;
                }
                let job = children.first().map(Child::id);
                let output = match target {
                    Some(f) => Output::File(f),
                    None if capture => Output::Pipe,
                    None => Output::Inherit,
                };
                let started = Start { name, args: &args, input, output, errors: ready.errors };
                let out = spawn(started, children, self.terminal.as_ref(), job)?;
                return Ok(out.map_or(Stream::Text(Vec::new()), Stream::Pipe));
            }
        };
        let Some(mut file) = target else {
            return Ok(output);
        };
        let text = match output {
            Stream::Objects(l) => render(&l.items, l.style).into(),
            Stream::Text(t) => t,
            _ => Vec::new(),
        };
        match file.write_all(&text) {
            Ok(()) => Ok(Stream::Text(Vec::new())),
            Err(e) => failed(format!("write: {e}")),
        }
    }

    fn session_command(&mut self, name: &str, args: &[String]) -> Result<(), Failure> {
        let dir = match (name, args) {
            ("exit" | "quit", []) => return Err(Failure::Exit(self.previous)),
            ("exit" | "quit", [code]) => {
                return match code.parse() {
                    Ok(code) => Err(Failure::Exit(code)),
                    Err(_) => failed(format!("{name}: invalid code '{code}'")),
                };
            }
            ("cd", []) => env::var("HOME").unwrap_or_else(|_| "/".into()).into(),
            ("cd", [dir]) => PathBuf::from(dir),
            ("focus", [arg]) => match by_index(&self.last, std::slice::from_ref(arg)) {
                Some(Ok(items)) => match items.as_slice() {
                    [e] if e.str("path").is_some() => PathBuf::from(e.str("path").unwrap_or_default()),
                    _ => return failed("focus: expected one directory"),
                },
                Some(Err(e)) => return failed(format!("focus: {e}")),
                None => PathBuf::from(arg),
            },
            ("back", []) => match self.focus.pop() {
                Some(dir) => dir,
                None => return failed("back: nothing to go back to"),
            },
            _ => return failed(format!("{name}: wrong number of arguments")),
        };
        let previous = env::current_dir();
        if let Err(e) = env::set_current_dir(&dir) {
            return failed(format!("{name}: {}: {e}", dir.display()));
        }
        if let ("focus", Ok(previous)) = (name, previous) {
            self.focus.push(previous);
        }
        Ok(())
    }

    fn verb(
        &mut self,
        name: &str,
        args: &[String],
        cmd: &Command,
        input: Stream,
    ) -> Result<Listing, Failure> {
        let mut listing = match input {
            Stream::Objects(l) => l,
            Stream::Inherit => Listing {
                items: if name == "pick" { self.last.clone() } else { self.selection().to_vec() },
                style: Style::Name,
                from_session: true,
            },
            _ => return Err(Failure::Fatal(format!("{name}: needs objects, e.g. from ls"))),
        };
        let extra = args.len() > if name == "pick" { 1 } else { 0 };
        match &cmd.pred {
            Some(_) if extra => {
                return Err(Failure::Fatal(format!("{name}: unexpected text after the condition")));
            }
            Some(pred) => {
                // Functions in the condition must not change the status.
                let status = self.status;
                listing.items = self.select(listing.items, pred)?;
                self.status = status;
            }
            None if name == "pick" && !args.is_empty() => match by_index(&listing.items, args) {
                Some(Ok(items)) => listing.items = items,
                Some(Err(e)) => return failed(format!("pick: {e}")),
                None => return failed("pick: expected indices or 'where <condition>'"),
            },
            None if name == "pick" => return failed("pick: missing indices"),
            None if !args.is_empty() => return failed(format!("{name}: takes no arguments")),
            None => {}
        }
        if name == "pick" && listing.from_session {
            self.picked = Some(listing.items.clone());
        }
        Ok(listing)
    }

    fn open(&self, args: &[String]) -> Result<Listing, Failure> {
        let items = match args {
            [] if self.picked.is_some() => self.selection().to_vec(),
            [] => return failed("open: missing index or path"),
            _ => match by_index(&self.last, args) {
                Some(Ok(items)) => items,
                Some(Err(e)) => return failed(format!("open: {e}")),
                None => match args.iter().map(|a| from_path(a)).collect() {
                    Ok(items) => items,
                    Err(e) => return failed(format!("open: {e}")),
                },
            },
        };
        Ok(Listing { items, style: Style::Path, from_session: true })
    }

    /// Run a listing producer in object mode.
    fn listing(
        &mut self,
        name: &str,
        args: &[String],
        errors: Option<Errors>,
        job: &[Child],
    ) -> Result<Listing, Failure> {
        let long = name == "ls" && args.iter().any(|a| a == "-l");
        let mut argv: Vec<String> = args.iter().filter(|a| !long || *a != "-l").cloned().collect();
        argv.push("--chitin".into());
        let mut children = Vec::new();
        let mut text = String::new();
        let (terminal, job) = (self.terminal.as_ref(), job.first().map(Child::id));
        // Error text among the objects could not be read as objects.
        if matches!(errors, Some(Errors::Stdout)) {
            return Err(Failure::Fatal(format!("{name}: makes objects; use 2> file instead of 2>&1")));
        }
        let started = Start { name, args: &argv, input: Stream::Inherit, output: Output::Pipe, errors };
        let out = spawn(started, &mut children, terminal, job)?;
        if let Some(mut out) = out {
            out.read_to_string(&mut text).map_err(|e| format!("{name}: {e}"))?;
        }
        for mut child in children {
            self.status = wait(&mut child);
        }
        if self.status == INTERRUPTED && self.terminal.is_some() {
            return Err(Failure::Interrupted);
        }
        Ok(Listing {
            items: parse_jsonl(&text)?,
            style: if long { Style::Long } else { Style::Name },
            from_session: false,
        })
    }
}

/// One command of a pipeline with its words worked out.
#[derive(Default)]
struct Ready {
    words: Vec<String>,
    stdin: Option<String>,
    stdout: Option<String>,
    errors: Option<Errors>,
    /// In place of words: objects or text from a variable or function.
    start: Option<Stream>,
}

/// Where error messages go instead of the terminal.
enum Errors {
    File(File),
    Stdout,
}

impl Errors {
    fn again(&self) -> Result<Errors, Failure> {
        Ok(match self {
            Errors::File(f) => Errors::File(f.try_clone().map_err(|e| e.to_string())?),
            Errors::Stdout => Errors::Stdout,
        })
    }
}

fn open_target(path: &str, append: bool) -> Result<File, String> {
    let mut open = OpenOptions::new();
    open.create(true).write(true).append(append).truncate(!append);
    open.open(path).map_err(|e| format!("{path}: {e}"))
}

/// Show an error of the shell itself where the command's own errors would go.
fn report(errors: Option<Errors>, target: Option<String>, text: &str) -> Stream {
    let file = match (errors, target) {
        (None, _) => None,
        (Some(Errors::File(f)), _) => Some(f),
        (Some(Errors::Stdout), None) => return Stream::Text(text.into()),
        (Some(Errors::Stdout), Some(path)) => open_target(&path, true).ok(),
    };
    match file {
        Some(mut f) => {
            let _ = f.write_all(text.as_bytes());
        }
        None => eprint!("{text}"),
    }
    Stream::Text(Vec::new())
}

/// `env NAME=value…` and `env -u NAME…`: for the shell and every program it starts.
fn set_environment(args: &[String]) -> Result<(), Failure> {
    let (remove, args) = match args {
        [flag, rest @ ..] if flag == "-u" => (true, rest),
        _ => (false, args),
    };
    let mut changes = Vec::new();
    for arg in args {
        let (name, value) = match arg.split_once('=') {
            Some((name, value)) if !remove => (name, value),
            None if remove => (arg.as_str(), ""),
            _ => return failed(format!("env: expected {}, got '{arg}'", if remove { "a name" } else { "NAME=value" })),
        };
        let plain = |c: char| c.is_ascii_alphanumeric() || c == '_';
        if name.is_empty() || !name.chars().all(plain) || value.contains('\0') {
            return failed(format!("env: cannot use '{}'", arg.escape_default()));
        }
        changes.push((name, value));
    }
    for (name, value) in changes {
        // SAFETY: std guards its own access, and no other code of the shell touches the
        // environment; the helper threads only write to pipes.
        unsafe {
            if remove {
                env::remove_var(name);
            } else {
                env::set_var(name, value);
            }
        }
    }
    Ok(())
}

fn objects_of(items: Vec<Envelope>) -> Stream {
    Stream::Objects(Listing { items, style: Style::Name, from_session: false })
}

/// A returned value as pipeline input: objects stay objects, the rest is one line per item.
fn stream_of(value: Value) -> Result<Stream, String> {
    let items = match value {
        Value::List(items) => items,
        value => vec![value],
    };
    if items.iter().all(|v| matches!(v, Value::Obj(_))) {
        let objects = items.into_iter().filter_map(|v| match v {
            Value::Obj(e) => Some(e),
            _ => None,
        });
        return Ok(objects_of(objects.collect()));
    }
    let lines = items.iter().map(|v| Ok(v.text()? + "\n"));
    Ok(Stream::Text(lines.collect::<Result<String, String>>()?.into()))
}

/// Exit status of a command that Ctrl-C ended (128 + SIGINT).
const INTERRUPTED: i32 = 130;

fn wait(child: &mut Child) -> i32 {
    let Ok(status) = child.wait() else {
        return 1;
    };
    #[cfg(unix)]
    if let Some(signal) = std::os::unix::process::ExitStatusExt::signal(&status) {
        return 128 + signal;
    }
    status.code().unwrap_or(1)
}

fn print_text(text: &[u8]) {
    let mut out = io::stdout();
    let _ = out.write_all(text).and_then(|()| out.flush());
}

enum Output {
    Inherit,
    Pipe,
    File(File),
}

/// A program to start.
struct Start<'a> {
    name: &'a str,
    args: &'a [String],
    input: Stream,
    output: Output,
    errors: Option<Errors>,
}

fn spawn(
    start: Start,
    children: &mut Vec<Child>,
    terminal: Option<&Terminal>,
    job: Option<u32>,
) -> Result<Option<PipeReader>, Failure> {
    let name = start.name;
    let Some(program) = resolve_executable(name) else {
        return Err(Failure::Command(127, format!("{name}: command not found")));
    };
    let broken = |e: io::Error| Failure::Command(126, format!("{name}: {e}"));
    let mut cmd = process::Command::new(program);
    cmd.args(start.args);
    let merge = matches!(start.errors, Some(Errors::Stdout));
    let mut out = None;
    match start.output {
        Output::Inherit if merge => {
            cmd.stderr(io::stdout());
        }
        Output::Inherit => {}
        Output::File(f) => {
            if merge {
                cmd.stderr(f.try_clone().map_err(broken)?);
            }
            cmd.stdout(f);
        }
        Output::Pipe => {
            let (reader, writer) = io::pipe().map_err(broken)?;
            if merge {
                cmd.stderr(writer.try_clone().map_err(broken)?);
            }
            cmd.stdout(writer);
            out = Some(reader);
        }
    }
    if let Some(Errors::File(f)) = start.errors {
        cmd.stderr(f);
    }
    let mut text = None;
    match start.input {
        Stream::Inherit => {}
        Stream::File(f) => {
            cmd.stdin(f);
        }
        Stream::Pipe(p) => {
            cmd.stdin(p);
        }
        Stream::Text(t) => text = Some(t),
        // object -> external: plain text, one default field per line (SPEC §10.4).
        Stream::Objects(l) => text = Some(render(&l.items, l.style).into()),
    }
    if text.is_some() {
        cmd.stdin(Stdio::piped());
    }
    if let Some(terminal) = terminal {
        terminal.prepare(&mut cmd, job);
    }
    let mut child = cmd.spawn().map_err(broken)?;
    if let (Some(text), Some(mut stdin)) = (text, child.stdin.take()) {
        // Own thread: the child may fill its output pipe before it reads all input.
        thread::spawn(move || {
            let _ = stdin.write_all(&text);
        });
    }
    children.push(child);
    // `cmd` goes here, and with it the shell's copies of the pipe ends.
    Ok(out)
}

fn resolve_executable(name: &str) -> Option<PathBuf> {
    if name.contains('/') {
        return Some(PathBuf::from(name)).filter(|p| is_executable(p));
    }
    let path = env::var("PATH").unwrap_or_else(|_| "/bin".into());
    path.split(':')
        .filter(|d| !d.is_empty() && !name.is_empty())
        .map(|dir| Path::new(dir).join(name))
        .find(|p| is_executable(p))
}

fn is_executable(path: &Path) -> bool {
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        path.metadata().is_ok_and(|m| m.is_file() && m.permissions().mode() & 0o111 != 0)
    }
    #[cfg(not(unix))]
    {
        path.is_file()
    }
}
