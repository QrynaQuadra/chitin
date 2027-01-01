use std::env;
use std::fs::File;
use std::io::{self, BufRead};

fn grep_lines(needle: &str, lines: impl Iterator<Item = io::Result<String>>, invert: bool) -> u64 {
    let mut matches = 0u64;
    for line in lines {
        let Ok(line) = line else { continue };
        let hit = line.contains(needle);
        if hit != invert {
            println!("{line}");
            matches += 1;
        }
    }
    matches
}

fn main() {
    let args: Vec<String> = env::args().skip(1).collect();
    if args.is_empty() {
        let _ = tools::err("grep", "usage: grep pattern [file…]");
        std::process::exit(1);
    }
    let mut invert = false;
    let mut rest: Vec<String> = Vec::new();
    for a in args {
        if a == "-v" {
            invert = true;
        } else if a.starts_with('-') {
            let _ = tools::err("grep", &format!("unsupported option '{a}'"));
            std::process::exit(1);
        } else {
            rest.push(a);
        }
    }
    if rest.is_empty() {
        let _ = tools::err("grep", "missing pattern");
        std::process::exit(1);
    }
    let pattern = &rest[0];
    let files = &rest[1..];
    let mut code = 1;
    if files.is_empty() {
        let m = grep_lines(pattern, io::stdin().lock().lines(), invert);
        if m > 0 {
            code = 0;
        }
    } else {
        for path in files {
            let f = match File::open(path) {
                Ok(f) => f,
                Err(e) => {
                    let _ = tools::err_path("grep", path.as_ref(), e);
                    code = 2;
                    continue;
                }
            };
            let m = grep_lines(pattern, io::BufReader::new(f).lines(), invert);
            if m > 0 {
                code = 0;
            }
        }
    }
    std::process::exit(code);
}