use std::fs::{File, OpenOptions};
use std::io::{Read, Write};
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};

use crate::builtins::{run_builtin, BuiltinResult};
use crate::object::{
    filter_objects, ingest_chitin_stdout, is_object_builtin, pipeline_needs_object_mode,
    render_listing_text, show_objects,
};
use crate::parse::{CommandLine, Redirects};
use crate::session;

#[cfg(unix)]
use std::os::unix::fs::PermissionsExt;

fn is_shell_builtin(name: &str) -> bool {
    matches!(
        name,
        "help" | "echo" | "clear" | "cd" | "pwd" | "exit" | "quit" | "filter" | "show" | "open" | "pick"
    )
}

fn is_listing_binary(name: &str) -> bool {
    name == "ls"
}

fn resolve_executable(name: &str) -> Option<PathBuf> {
    if name.contains('/') {
        let p = PathBuf::from(name);
        return if is_executable(&p) { Some(p) } else { None };
    }
    let path = std::env::var("PATH").unwrap_or_else(|_| "/bin".into());
    for dir in path.split(':').filter(|d| !d.is_empty()) {
        let candidate = Path::new(dir).join(name);
        if is_executable(&candidate) {
            return Some(candidate);
        }
    }
    None
}

fn is_executable(path: &Path) -> bool {
    if !path.is_file() {
        return false;
    }
    #[cfg(unix)]
    {
        path.metadata()
            .map(|m| m.permissions().mode() & 0o111 != 0)
            .unwrap_or(true)
    }
    #[cfg(not(unix))]
    {
        true
    }
}

fn apply_stdio_redirects(cmd: &mut Command, redirects: &Redirects, stdin: bool, stdout: bool) {
    if stdin {
        if let Some(path) = &redirects.stdin_path {
            if let Ok(file) = File::open(path) {
                cmd.stdin(file);
            }
        }
    }
    if stdout {
        if let Some(path) = &redirects.stdout_path {
            let file = if redirects.stdout_append {
                OpenOptions::new().create(true).append(true).open(path)
            } else {
                OpenOptions::new()
                    .create(true)
                    .write(true)
                    .truncate(true)
                    .open(path)
            };
            if let Ok(file) = file {
                cmd.stdout(file);
            }
        }
    }
}

pub fn run_pipeline(commands: &[CommandLine]) -> i32 {
    if commands.is_empty() {
        return 0;
    }
    if commands.len() == 1 {
        return run_single(&commands[0]);
    }

    if pipeline_needs_object_mode(commands) {
        return run_object_pipeline(commands);
    }

    if commands[0].words[0] == "echo" {
        let text = format!("{}\n", commands[0].words[1..].join(" "));
        if commands.len() == 2 {
            return run_external_with_stdin(&commands[1], &text);
        }
        return run_external_pipeline(&commands[1..], Some(text.into_bytes()));
    }
    if commands.iter().any(|c| is_shell_builtin(&c.words[0]) && !is_object_builtin(&c.words[0])) {
        eprintln!("chitin: pipeline: built-in commands cannot be used in a pipeline (except object verbs and leading echo)");
        return 1;
    }
    run_external_pipeline(commands, None)
}

fn run_object_pipeline(commands: &[CommandLine]) -> i32 {
    let mut stream: Vec<crate::ir::Envelope> = Vec::new();
    let last_idx = commands.len() - 1;

    for (i, line) in commands.iter().enumerate() {
        let name = &line.words[0];
        if is_object_builtin(name) {
            match name.as_str() {
                "filter" => {
                    if stream.is_empty() {
                        eprintln!("chitin: filter: empty object stream");
                        return 1;
                    }
                    let expr = line.words[1..].join(" ");
                    match filter_objects(&stream, &expr) {
                        Ok(next) => stream = next,
                        Err(e) => {
                            eprintln!("{e}");
                            return 1;
                        }
                    }
                }
                "show" => {
                    if stream.is_empty() {
                        eprintln!("chitin: show: empty object stream");
                        return 1;
                    }
                    if let Err(e) = show_objects(&stream) {
                        eprintln!("chitin: show: {e}");
                        return 1;
                    }
                    if i == last_idx {
                        stream.clear();
                    }
                }
                "pick" => return crate::object::run_pick(&line.words[1..]),
                "open" => return crate::object::run_open(&line.words[1..]),
                _ => {}
            }
            continue;
        }

        if is_listing_binary(name) {
            match run_ls_chitin(&line.words[1..], &line.redirects) {
                Ok(objs) => {
                    session::set_last(objs.clone());
                    stream = objs;
                }
                Err(code) => return code,
            }
            continue;
        }

        eprintln!("chitin: pipeline: '{name}' cannot participate in object pipeline yet");
        return 1;
    }
    0
}

/// Run `ls` with `--chitin`; capture JSONL objects.
fn run_ls_chitin(args: &[String], redirects: &Redirects) -> Result<Vec<crate::ir::Envelope>, i32> {
    let program = match resolve_executable("ls") {
        Some(p) => p,
        None => {
            eprintln!("chitin: ls: command not found");
            return Err(127);
        }
    };
    let mut cmd = Command::new(program);
    cmd.arg("--chitin");
    cmd.args(args);
    apply_stdio_redirects(&mut cmd, redirects, true, true);
    cmd.stdout(Stdio::piped());
    let mut child = match cmd.spawn() {
        Ok(c) => c,
        Err(e) => {
            eprintln!("chitin: ls: {e}");
            return Err(1);
        }
    };
    let mut buf = String::new();
    if let Some(mut out) = child.stdout.take() {
        let _ = out.read_to_string(&mut buf);
    }
    let status = match child.wait() {
        Ok(s) => s,
        Err(e) => {
            eprintln!("chitin: wait: {e}");
            return Err(1);
        }
    };
    let code = status.code().unwrap_or(1);
    if code != 0 && buf.is_empty() {
        return Err(code);
    }
    let objs = match ingest_chitin_stdout(&buf) {
        Ok(v) => v,
        Err(e) => {
            eprintln!("{e}");
            return Err(1);
        }
    };
    Ok(objs)
}

fn run_external_with_stdin(line: &CommandLine, input: &str) -> i32 {
    let program = match resolve_executable(&line.words[0]) {
        Some(p) => p,
        None => {
            eprintln!("chitin: {}: command not found", line.words[0]);
            return 127;
        }
    };
    let mut cmd = Command::new(program);
    cmd.args(&line.words[1..]);
    apply_stdio_redirects(&mut cmd, &line.redirects, true, true);
    cmd.stdin(Stdio::piped());
    let mut child = match cmd.spawn() {
        Ok(c) => c,
        Err(e) => {
            eprintln!("chitin: {}: {e}", line.words[0]);
            return 1;
        }
    };
    if let Some(mut stdin) = child.stdin.take() {
        let _ = stdin.write_all(input.as_bytes());
    }
    match child.wait() {
        Ok(s) => s.code().unwrap_or(1),
        Err(e) => {
            eprintln!("chitin: wait: {e}");
            1
        }
    }
}

fn run_external_pipeline(commands: &[CommandLine], mut initial_stdin: Option<Vec<u8>>) -> i32 {
    let n = commands.len();
    let mut children: Vec<Child> = Vec::with_capacity(n);

    for i in 0..n {
        let line = &commands[i];
        let program = match resolve_executable(&line.words[0]) {
            Some(p) => p,
            None => {
                eprintln!("chitin: {}: command not found", line.words[0]);
                return 127;
            }
        };

        let mut cmd = Command::new(program);
        cmd.args(&line.words[1..]);

        let first = i == 0;
        let last = i + 1 == n;

        if first {
            apply_stdio_redirects(&mut cmd, &line.redirects, true, false);
            if initial_stdin.is_some() {
                cmd.stdin(Stdio::piped());
            }
        }
        if last {
            apply_stdio_redirects(&mut cmd, &line.redirects, false, true);
        }

        if i > 0 {
            let prev = &mut children[i - 1];
            if let Some(out) = prev.stdout.take() {
                cmd.stdin(out);
            }
        }

        if !last {
            cmd.stdout(Stdio::piped());
        }

        let mut child = match cmd.spawn() {
            Ok(c) => c,
            Err(e) => {
                eprintln!("chitin: {}: {e}", line.words[0]);
                return 1;
            }
        };

        if first {
            if let Some(data) = initial_stdin.take() {
                if let Some(mut stdin) = child.stdin.take() {
                    let _ = stdin.write_all(&data);
                }
            }
        }

        children.push(child);
    }

    let mut code = 0;
    for mut child in children {
        match child.wait() {
            Ok(s) => {
                if let Some(c) = s.code() {
                    code = c;
                }
            }
            Err(e) => {
                eprintln!("chitin: wait: {e}");
                code = 1;
            }
        }
    }
    code
}

fn run_single(line: &CommandLine) -> i32 {
    let cmd_name = &line.words[0];
    let args = &line.words[1..];

    if cmd_name == "open" {
        return crate::object::run_open(args);
    }
    if cmd_name == "pick" {
        return crate::object::run_pick(args);
    }
    if cmd_name == "filter" {
        eprintln!("chitin: filter: use in a pipeline after a listing (e.g. ls | filter size > 1024 | show)");
        return 1;
    }
    if cmd_name == "show" {
        eprintln!("chitin: show: use in a pipeline");
        return 1;
    }

    if cmd_name == "ls" && line.redirects.stdout_path.is_none() {
        match run_ls_chitin(args, &line.redirects) {
            Ok(objs) => {
                session::set_last(objs.clone());
                render_listing_text(&objs);
                return 0;
            }
            Err(code) => return code,
        }
    }

    if cmd_name == "echo" && line.redirects.stdout_path.is_some() {
        let text = args.join(" ");
        let path = line.redirects.stdout_path.as_ref().unwrap();
        let open = if line.redirects.stdout_append {
            OpenOptions::new()
                .create(true)
                .append(true)
                .open(path)
        } else {
            OpenOptions::new()
                .create(true)
                .write(true)
                .truncate(true)
                .open(path)
        };
        match open {
            Ok(mut f) => {
                let _ = writeln!(f, "{text}");
                return 0;
            }
            Err(e) => {
                eprintln!("chitin: redirection: {e}");
                return 1;
            }
        }
    }

    match run_builtin(cmd_name, args) {
        Ok(Some(BuiltinResult::Exit)) => return 0,
        Ok(Some(BuiltinResult::Continue)) => return 0,
        Ok(None) => {}
        Err(e) => {
            eprintln!("{e}");
            return 1;
        }
    }

    let program = match resolve_executable(cmd_name) {
        Some(p) => p,
        None => {
            eprintln!("chitin: {cmd_name}: command not found");
            return 127;
        }
    };

    let mut cmd = Command::new(program);
    cmd.args(args);
    apply_stdio_redirects(&mut cmd, &line.redirects, true, true);

    match cmd.status() {
        Ok(s) => s.code().unwrap_or(1),
        Err(e) => {
            eprintln!("chitin: {cmd_name}: {e}");
            1
        }
    }
}