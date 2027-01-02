use std::env;
use std::fs::File;
use std::io::{self, BufRead, Write};

fn grep_lines(needle: &str, reader: impl BufRead, invert: bool) -> io::Result<u64> {
    let mut matches = 0u64;
    for line in tools::byte_lines(reader) {
        let line = line?;
        let text = line.strip_suffix(b"\n").unwrap_or(&line);
        if String::from_utf8_lossy(text).contains(needle) != invert {
            tools::print_bytes(text);
            tools::print_bytes(b"\n");
            matches += 1;
        }
    }
    io::stdout().flush()?;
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
        match grep_lines(pattern, io::stdin().lock(), invert) {
            Ok(m) => found = m > 0,
            Err(e) => {
                let _ = tools::err("grep", &e.to_string());
                failed = true;
            }
        }
    } else {
        for path in files {
            let result = File::open(path)
                .and_then(|f| grep_lines(pattern, io::BufReader::new(f), invert));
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