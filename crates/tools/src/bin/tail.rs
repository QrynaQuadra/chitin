use std::collections::VecDeque;
use std::env;
use std::fs::File;
use std::io::{self, BufRead};

fn tail_file(n: usize, path: Option<&str>) -> io::Result<()> {
    let reader: Box<dyn BufRead> = match path {
        Some(p) => Box::new(io::BufReader::new(File::open(p)?)),
        None => Box::new(io::BufReader::new(io::stdin())),
    };
    let mut buf: VecDeque<String> = VecDeque::with_capacity(n + 1);
    for line in reader.lines() {
        let line = line?;
        if buf.len() == n {
            buf.pop_front();
        }
        buf.push_back(line);
    }
    for line in buf {
        println!("{line}");
    }
    Ok(())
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
                let _ = tools::err("tail", "-n requires a number");
                std::process::exit(1);
            }
            n = args[i].parse().unwrap_or_else(|_| {
                eprintln!("tail: invalid number '{}'", args[i]);
                std::process::exit(1);
            });
        } else if args[i].starts_with('-') {
            let _ = tools::err("tail", &format!("unsupported option '{}'", args[i]));
            std::process::exit(1);
        } else {
            paths.push(args[i].clone());
        }
        i += 1;
    }
    let mut code = 0;
    if paths.is_empty() {
        if let Err(e) = tail_file(n, None) {
            let _ = tools::err("tail", &e.to_string());
            code = 1;
        }
    } else {
        for p in &paths {
            if let Err(e) = tail_file(n, Some(p)) {
                let _ = tools::err_path("tail", p.as_ref(), e);
                code = 1;
            }
        }
    }
    std::process::exit(code);
}