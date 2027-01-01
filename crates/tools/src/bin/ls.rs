use std::env;
use std::fs;
use std::io::{self, Write};

#[cfg(unix)]
use std::os::unix::fs::MetadataExt;

fn mode_string(meta: &fs::Metadata) -> String {
    let mut s = if meta.is_dir() {
        String::from("d")
    } else {
        String::from("-")
    };
    #[cfg(unix)]
    {
        let mode = meta.mode();
        for i in 0..9 {
            let bit = 1 << (8 - i);
            let c = match i % 3 {
                0 => if mode & bit != 0 { 'r' } else { '-' },
                1 => if mode & bit != 0 { 'w' } else { '-' },
                _ => if mode & bit != 0 { 'x' } else { '-' },
            };
            s.push(c);
        }
    }
    #[cfg(not(unix))]
    {
        s.push_str("rw-r--r--");
    }
    s
}

fn entry_size(meta: &fs::Metadata) -> u64 {
    #[cfg(unix)]
    {
        meta.size() as u64
    }
    #[cfg(not(unix))]
    {
        meta.len()
    }
}

fn emit_chitin_entry(path: &std::path::Path, name: &str) {
    let meta = match fs::metadata(path) {
        Ok(m) => m,
        Err(e) => {
            let _ = tools::err_path("ls", path, e);
            return;
        }
    };
    let size = entry_size(&meta);
    let full = path.to_string_lossy();
    let line = tools::ir::dir_entry_line(name, &full, size);
    let _ = writeln!(io::stdout(), "{line}");
}

fn list_long(path: &std::path::Path, name: &str) {
    let meta = match fs::metadata(path) {
        Ok(m) => m,
        Err(e) => {
            let _ = tools::err_path("ls", path, e);
            return;
        }
    };
    let size = entry_size(&meta);
    println!("{} {:>8} {}", mode_string(&meta), size, name);
}

fn list_dir(dir: &std::path::Path, show_all: bool, long: bool, chitin: bool) {
    let read = match fs::read_dir(dir) {
        Ok(r) => r,
        Err(e) => {
            let _ = tools::err_path("ls", dir, e);
            return;
        }
    };
    let mut names: Vec<String> = read
        .filter_map(|e| e.ok())
        .map(|e| e.file_name().to_string_lossy().into_owned())
        .filter(|n| show_all || !n.starts_with('.'))
        .collect();
    names.sort();
    for name in names {
        let path = dir.join(&name);
        if chitin {
            emit_chitin_entry(&path, &name);
        } else if long {
            list_long(&path, &name);
        } else {
            println!("{name}");
        }
    }
}

fn main() {
    let args: Vec<String> = env::args().skip(1).collect();
    let mut show_all = false;
    let mut long = false;
    let mut chitin = false;
    let mut paths: Vec<String> = Vec::new();
    for arg in args {
        if arg == "-a" {
            show_all = true;
        } else if arg == "-l" {
            long = true;
        } else if arg == "--chitin" {
            chitin = true;
        } else if arg.starts_with('-') {
            let _ = tools::err("ls", &format!("unsupported option '{arg}'"));
            std::process::exit(1);
        } else {
            paths.push(arg);
        }
    }
    if paths.is_empty() {
        paths.push(".".into());
    }
    let mut exit_code = 0;
    for p in paths {
        let path = std::path::Path::new(&p);
        let meta = match fs::metadata(path) {
            Ok(m) => m,
            Err(e) => {
                let _ = tools::err_path("ls", path, e);
                exit_code = 1;
                continue;
            }
        };
        if meta.is_dir() {
            list_dir(path, show_all, long && !chitin, chitin);
        } else if chitin {
            let name = path
                .file_name()
                .unwrap_or_default()
                .to_string_lossy();
            emit_chitin_entry(path, &name);
        } else if long {
            list_long(path, path.file_name().unwrap_or_default().to_string_lossy().as_ref());
        } else {
            let _ = writeln!(io::stdout(), "{}", path.display());
        }
    }
    std::process::exit(exit_code);
}