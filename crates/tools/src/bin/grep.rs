use std::env;
use std::fs::File;
use std::io::{self, BufRead};

fn grep_lines(needle: &str, lines: impl Iterator<Item = io::Result<String>>, invert: bool) -> io::Result<u64> {
    let mut matches = 0u64;
    for line in lines {
        let line = match line {
            Ok(line) => line,
            // Binary data: skip the line. Any other error would repeat forever.
            Err(e) if e.kind() == io::ErrorKind::InvalidData => continue,
            Err(e) => return Err(e),
        };
        let hit = line.contains(needle);
        if hit != invert {
            tools::print_line(line);
            matches += 1;
        }
    }
    Ok(matches)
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
    let mut found = false;
    let mut failed = false;
    if files.is_empty() {
        match grep_lines(pattern, io::stdin().lock().lines(), invert) {
            Ok(m) => found = m > 0,
            Err(e) => {
                let _ = tools::err("grep", &e.to_string());
                failed = true;
            }
        }
    } else {
        for path in files {
            let result = File::open(path)
                .and_then(|f| grep_lines(pattern, io::BufReader::new(f).lines(), invert));
            match result {
                Ok(m) => found |= m > 0,
                Err(e) => {
                    let _ = tools::err_path("grep", path.as_ref(), e);
                    failed = true;
                }
            }
        }
    }
    std::process::exit(if failed { 2 } else { i32::from(!found) });
}