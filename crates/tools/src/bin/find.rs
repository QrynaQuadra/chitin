use std::env;
use std::fs;
use std::io;
use std::path::{Path, PathBuf};

fn simple_glob_match(name: &str, pattern: &str) -> bool {
    if pattern == "*" {
        return true;
    }
    if let Some(suffix) = pattern.strip_prefix('*') {
        return name.ends_with(suffix);
    }
    if let Some(prefix) = pattern.strip_suffix('*') {
        return name.starts_with(prefix);
    }
    name == pattern
}

fn walk(dir: &Path, maxdepth: Option<usize>, name_glob: Option<&str>, depth: usize) -> io::Result<()> {
    if let Some(max) = maxdepth {
        if depth > max {
            return Ok(());
        }
    }
    let read = fs::read_dir(dir).map_err(|e| io::Error::new(e.kind(), format!("{}: {e}", dir.display())))?;
    let mut failed = None;
    for entry in read {
        let entry = entry?;
        let path = entry.path();
        let base = path
            .file_name()
            .unwrap_or_default()
            .to_string_lossy();
        if name_glob.is_none() || simple_glob_match(&base, name_glob.unwrap()) {
            tools::print_line(path.display());
        }
        // Not through symlinks: a link back up (as in /sys) would never end.
        if entry.file_type()?.is_dir() {
            if let Err(e) = walk(&path, maxdepth, name_glob, depth + 1) {
                failed = Some(e);
            }
        }
    }
    failed.map_or(Ok(()), Err)
}

fn main() {
    let args: Vec<String> = env::args().skip(1).collect();
    let mut maxdepth: Option<usize> = None;
    let mut name_glob: Option<String> = None;
    let mut roots: Vec<PathBuf> = Vec::new();
    let mut i = 0;
    while i < args.len() {
        match args[i].as_str() {
            "-maxdepth" => {
                i += 1;
                if i >= args.len() {
                    let _ = tools::err("find", "-maxdepth requires a number");
                    std::process::exit(1);
                }
                maxdepth = Some(args[i].parse().unwrap_or_else(|_| {
                    eprintln!("find: invalid -maxdepth");
                    std::process::exit(1);
                }));
            }
            "-name" => {
                i += 1;
                if i >= args.len() {
                    let _ = tools::err("find", "-name requires a pattern");
                    std::process::exit(1);
                }
                name_glob = Some(args[i].clone());
            }
            s if s.starts_with('-') => {
                let _ = tools::err("find", &format!("unsupported option '{s}'"));
                std::process::exit(1);
            }
            _ => roots.push(PathBuf::from(&args[i])),
        }
        i += 1;
    }
    if roots.is_empty() {
        roots.push(PathBuf::from("."));
    }
    let glob_ref = name_glob.as_deref();
    let mut code = 0;
    for root in roots {
        if let Err(e) = walk(&root, maxdepth, glob_ref, 0) {
            eprintln!("find: {}", e);
            code = 1;
        }
    }
    std::process::exit(code);
}