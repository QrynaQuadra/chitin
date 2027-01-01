mod builtins;
mod eval;
mod exec;
mod ir;
mod object;
mod parse;
#[cfg(test)]
mod tests;
mod value;

use std::env;
use std::fs;
use std::io::{self, Write};
use std::process;

use exec::{Shell, Stop};

/// `/bin/shell`, `/bin/sh` and `/bin/chitin-sh` are this binary:
/// no arguments = interactive, `-c text` or a `.chi` file = run and exit.
fn main() {
    let args: Vec<String> = env::args().skip(1).collect();
    let code = match args.as_slice() {
        [] => interactive(),
        [flag, src, ..] if flag == "-c" => run_source(src, "-c"),
        [flag, ..] if flag == "-c" => usage(),
        [path, ..] if path.ends_with(".kit") => {
            eprintln!("chitin: {path}: .kit files are modules, not scripts");
            1
        }
        [path, ..] => match fs::read_to_string(path) {
            Ok(src) => run_source(&src, path),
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

fn run_source(src: &str, origin: &str) -> i32 {
    let mut shell = Shell::default();
    match shell.run(src) {
        Ok(()) => shell.status,
        Err(Stop::Exit(code)) => code,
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
    let mut input = String::new();
    loop {
        print!("{}", if input.is_empty() { "chitin> " } else { "... " });
        let _ = io::stdout().flush();
        let eof = match io::stdin().read_line(&mut input) {
            Ok(n) => n == 0,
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
        match shell.run(&input) {
            Ok(()) => {}
            Err(Stop::Exit(code)) => return code,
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
