use std::env;
use std::fs::File;
use std::io::{self, BufRead, Read};

struct Counts {
    lines: u64,
    words: u64,
    bytes: u64,
}

fn count_reader(mut r: impl Read) -> io::Result<Counts> {
    let mut buf = Vec::new();
    r.read_to_end(&mut buf)?;
    let bytes = buf.len() as u64;
    let text = String::from_utf8_lossy(&buf);
    let mut lines = 0u64;
    let mut words = 0u64;
    for line in text.lines() {
        lines += 1;
        words += line.split_whitespace().count() as u64;
    }
    if !text.ends_with('\n') && !text.is_empty() {
        // lines() does not count incomplete last line without newline as separate in some cases
    }
    if text.is_empty() {
        lines = 0;
    } else if !text.ends_with('\n') {
        // already counted by lines iterator
    }
    Ok(Counts { lines, words, bytes })
}

fn main() {
    let args: Vec<String> = env::args().skip(1).collect();
    let mut show_lines = false;
    let mut show_words = false;
    let mut show_bytes = false;
    let mut paths: Vec<String> = Vec::new();
    if args.is_empty() {
        show_lines = true;
        show_words = true;
        show_bytes = true;
    }
    for a in args {
        match a.as_str() {
            "-l" => show_lines = true,
            "-w" => show_words = true,
            "-c" => show_bytes = true,
            s if s.starts_with('-') => {
                let _ = tools::err("wc", &format!("unsupported option '{a}'"));
                std::process::exit(1);
            }
            _ => paths.push(a),
        }
    }
    if paths.is_empty() {
        match count_reader(io::stdin()) {
            Ok(c) => print_counts(&c, show_lines, show_words, show_bytes, None),
            Err(e) => {
                let _ = tools::err("wc", &e.to_string());
                std::process::exit(1);
            }
        }
        return;
    }
    if !show_lines && !show_words && !show_bytes {
        show_lines = true;
        show_words = true;
        show_bytes = true;
    }
    let mut total = Counts { lines: 0, words: 0, bytes: 0 };
    let mut code = 0;
    for p in &paths {
        let f = match File::open(p) {
            Ok(f) => f,
            Err(e) => {
                let _ = tools::err_path("wc", p.as_ref(), e);
                code = 1;
                continue;
            }
        };
        match count_reader(f) {
            Ok(c) => {
                total.lines += c.lines;
                total.words += c.words;
                total.bytes += c.bytes;
                print_counts(&c, show_lines, show_words, show_bytes, Some(p));
            }
            Err(e) => {
                let _ = tools::err("wc", &e.to_string());
                code = 1;
            }
        }
    }
    if paths.len() > 1 {
        print_counts(&total, show_lines, show_words, show_bytes, Some("total"));
    }
    std::process::exit(code);
}

fn print_counts(c: &Counts, lines: bool, words: bool, bytes: bool, label: Option<&str>) {
    let mut out = String::new();
    if lines {
        out.push_str(&format!("{:8}", c.lines));
    }
    if words {
        if !out.is_empty() {
            out.push(' ');
        }
        out.push_str(&format!("{:8}", c.words));
    }
    if bytes {
        if !out.is_empty() {
            out.push(' ');
        }
        out.push_str(&format!("{:8}", c.bytes));
    }
    if let Some(name) = label {
        if !out.is_empty() {
            out.push(' ');
        }
        out.push_str(name);
    }
    println!("{out}");
}