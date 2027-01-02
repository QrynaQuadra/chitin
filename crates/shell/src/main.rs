mod builtins;
mod edit;
mod eval;
mod exec;
mod ir;
mod kit;
mod object;
mod parse;
#[cfg_attr(not(unix), path = "term_stub.rs")]
mod term;
#[cfg(test)]
mod tests;
mod value;

use std::env;
use std::fs;
use std::io::{self, Write};
use std::path::{Path, PathBuf};
use std::process;
use std::rc::Rc;

use exec::{Shell, Stop};
use term::{Input, Terminal};

/// `/bin/shell`, `/bin/sh` and `/bin/chitin-sh` are this binary:
/// no arguments = interactive, `-c text` or a `.chi` file = run and exit.
fn main() {
    let args: Vec<String> = env::args().skip(1).collect();
    let code = match args.as_slice() {
        [] => interactive(),
        [flag, src, ..] if flag == "-c" => run_source(src, "-c", PathBuf::new()),
        [flag, ..] if flag == "-c" => usage(),
        [path, ..] if path.ends_with(".kit") => {
            eprintln!("chitin: {path}: .kit files are modules, not scripts");
            1
        }
        [path, ..] => match fs::read_to_string(path) {
            Ok(src) => {
                // `import` starts from the real place of the script, also after `cd`.
                let file = fs::canonicalize(path).unwrap_or_default();
                let dir = file.parent().unwrap_or(Path::new("")).to_path_buf();
                run_source(&src, path, dir)
            }
            Err(e) => {
                eprintln!("chitin: {path}: {e}");
                127
            }
        },
    };
    process::exit(code);
}

fn usage() -> i32 {
    eprintln!("usage: chitin-sh [script.chi | -c text]");
    2
}

fn run_source(src: &str, origin: &str, dir: PathBuf) -> i32 {
    let mut shell = Shell::default();
    Rc::make_mut(&mut shell.scope).dir = dir;
    match shell.run(src) {
        // The parser allows `return` only inside fn.
        Ok(()) | Err(Stop::Return(_)) => shell.status,
        Err(Stop::Exit(code)) => code,
        Err(Stop::Interrupted) => 130,
        Err(Stop::Error { line, col, msg, .. }) => {
            let col = col.map(|c| format!(":{c}")).unwrap_or_default();
            eprintln!("chitin: {origin}:{line}{col}: {msg}");
            1
        }
    }
}

fn interactive() -> i32 {
    println!("Chitin shell — type 'help' for builtins, 'exit' to quit.");
    let mut shell = Shell::default();
    shell.terminal = Terminal::open();
    let mut history = History::load();
    let mut input = String::new();
    loop {
        let prompt = if input.is_empty() { "chitin> " } else { "... " };
        let line = match &shell.terminal {
            Some(terminal) => terminal.read_line(prompt, &history.lines),
            None => plain_line(prompt),
        };
        let eof = match line {
            Ok(Input::Line(line)) => {
                if shell.terminal.is_some() {
                    history.add(&line);
                }
                input.push_str(&line);
                input.push('\n');
                false
            }
            Ok(Input::Cancel) => {
                input.clear();
                shell.status = 130;
                continue;
            }
            Ok(Input::Eof) => true,
            Err(e) => {
                eprintln!("chitin: read error: {e}");
                input.clear();
                // Invalid UTF-8 costs one line; any other error would repeat forever.
                if e.kind() == io::ErrorKind::InvalidData {
                    continue;
                }
                return 1;
            }
        };
        // A Ctrl-C from before this command must not stop it.
        term::interrupted();
        match shell.run(&input) {
            Ok(()) | Err(Stop::Return(_)) => {}
            Err(Stop::Exit(code)) => return code,
            Err(Stop::Interrupted) => {
                println!();
                shell.status = 130;
            }
            Err(Stop::Error { incomplete: true, .. }) if !eof => continue,
            Err(Stop::Error { msg, .. }) => {
                eprintln!("chitin: {msg}");
                shell.status = 1;
            }
        }
        if eof {
            return shell.status;
        }
        input.clear();
    }
}

/// Line input when stdin is not a terminal.
fn plain_line(prompt: &str) -> io::Result<Input> {
    print!("{prompt}");
    let _ = io::stdout().flush();
    let mut line = String::new();
    if io::stdin().read_line(&mut line)? == 0 {
        return Ok(Input::Eof);
    }
    Ok(Input::Line(line.trim_end_matches(['\r', '\n']).to_string()))
}

/// Command history in `~/.chitin_history`. Without a writable home it lasts for the session.
struct History {
    lines: Vec<String>,
    path: Option<PathBuf>,
}

impl History {
    const KEEP: usize = 1000;

    fn load() -> History {
        let path = env::var_os("HOME").map(|home| PathBuf::from(home).join(".chitin_history"));
        let text = path.as_ref().and_then(|p| fs::read(p).ok()).unwrap_or_default();
        let text = String::from_utf8_lossy(&text);
        let mut lines: Vec<String> = text.lines().map(String::from).collect();
        lines.drain(..lines.len().saturating_sub(Self::KEEP));
        History { lines, path }
    }

    fn add(&mut self, line: &str) {
        if line.trim().is_empty() || self.lines.last().is_some_and(|last| last == line) {
            return;
        }
        self.lines.push(line.to_string());
        let Some(path) = &self.path else {
            return;
        };
        let mut open = fs::OpenOptions::new();
        open.create(true).append(true);
        #[cfg(unix)]
        std::os::unix::fs::OpenOptionsExt::mode(&mut open, 0o600);
        // History is a convenience: a read-only disk must not disturb the shell.
        let _ = open.open(path).and_then(|mut f| writeln!(f, "{line}"));
    }
}
