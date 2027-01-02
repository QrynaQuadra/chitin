use std::env;
use std::fs::File;
use std::io::{self, BufRead, Write};

fn head_file(n: usize, path: Option<&str>) -> io::Result<()> {
    let reader: Box<dyn BufRead> = match path {
        Some(p) => Box::new(io::BufReader::new(File::open(p)?)),
        None => Box::new(io::BufReader::new(io::stdin())),
    };
    for line in tools::byte_lines(reader).take(n) {
        tools::print_bytes(&line?);
    }
    io::stdout().flush()
}

fn main() {
    let args: Vec<String> = env::args().skip(1).collect();
    let mut n = 10usize;
    let mut paths: Vec<String> = Vec::new();
    let mut i = 0;
    while i < args.len() {
        if args[i] == "-n" {
            i += 1;
            if i >= args.len() {
                let _ = tools::err("head", "-n requires a number");
                std::process::exit(1);
            }
            n = args[i].parse().unwrap_or_else(|_| {
                eprintln!("head: invalid number '{}'", args[i]);
                std::process::exit(1);
            });
        } else if args[i].starts_with('-') {
            let _ = tools::err("head", &format!("unsupported option '{}'", args[i]));
            std::process::exit(1);
        } else {
            paths.push(args[i].clone());
        }
        i += 1;
    }
    let mut code = 0;
    if paths.is_empty() {
        if let Err(e) = head_file(n, None) {
            let _ = tools::err("head", &e.to_string());
            code = 1;
        }
    } else {
        for p in &paths {
            if let Err(e) = head_file(n, Some(p)) {
                let _ = tools::err_path("head", p.as_ref(), e);
                code = 1;
            }
        }
    }
    std::process::exit(code);
}