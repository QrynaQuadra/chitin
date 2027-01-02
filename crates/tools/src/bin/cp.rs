use std::env;
use std::fs;
use std::path::Path;

fn copy_recursive(from: &Path, to: &Path) -> Result<(), String> {
    let meta = fs::symlink_metadata(from).map_err(|e| format!("{}: {e}", from.display()))?;
    // A link stays a link: followed, one that points back up would be copied without end.
    #[cfg(unix)]
    if meta.is_symlink() {
        // Like a file, it replaces what an earlier copy left there.
        let _ = fs::remove_file(to);
        let target = fs::read_link(from).map_err(|e| format!("{}: {e}", from.display()))?;
        return std::os::unix::fs::symlink(target, to).map_err(|e| format!("{}: {e}", to.display()));
    }
    if meta.is_dir() {
        fs::create_dir_all(to).map_err(|e| format!("{}: {e}", to.display()))?;
        for entry in fs::read_dir(from).map_err(|e| format!("{}: {e}", from.display()))? {
            let entry = entry.map_err(|e| format!("{}: {e}", from.display()))?;
            let name = entry.file_name();
            copy_recursive(&entry.path(), &to.join(name))?;
        }
    } else {
        if let Some(parent) = to.parent() {
            let _ = fs::create_dir_all(parent);
        }
        fs::copy(from, to).map_err(|e| format!("{}: {e}", from.display()))?;
    }
    Ok(())
}

fn main() {
    let args: Vec<String> = env::args().skip(1).collect();
    let mut recursive = false;
    let mut paths: Vec<String> = Vec::new();
    for a in args {
        if a == "-r" || a == "-R" {
            recursive = true;
        } else if a.starts_with('-') {
            let _ = tools::err("cp", &format!("unsupported option '{a}'"));
            std::process::exit(1);
        } else {
            paths.push(a);
        }
    }
    if paths.len() < 2 {
        let _ = tools::err("cp", "usage: cp [-r] source… dest");
        std::process::exit(1);
    }
    let dest = Path::new(paths.last().unwrap());
    let sources = &paths[..paths.len() - 1];
    let mut code = 0;
    if sources.len() > 1 && !dest.is_dir() {
        let _ = tools::err("cp", &format!("{}: not a directory", dest.display()));
        std::process::exit(1);
    }
    for src in sources {
        let from = Path::new(src);
        let to = if dest.is_dir() {
            dest.join(from.file_name().unwrap_or_default())
        } else {
            dest.to_path_buf()
        };
        let meta = match fs::metadata(from) {
            Ok(m) => m,
            Err(e) => {
                let _ = tools::err_path("cp", from, e);
                code = 1;
                continue;
            }
        };
        if tools::overlaps(from, &to) {
            let _ = tools::err("cp", &format!("{}: cannot copy onto or into itself", from.display()));
            code = 1;
            continue;
        }
        let result = if meta.is_dir() {
            if !recursive {
                let _ = tools::err("cp", &format!("{}: is a directory (use -r)", from.display()));
                code = 1;
                continue;
            }
            // `from` itself may be a link to a directory; copy what it points to.
            match fs::canonicalize(from) {
                Ok(from) => copy_recursive(&from, &to),
                Err(e) => Err(format!("{}: {e}", from.display())),
            }
        } else {
            if let Some(parent) = to.parent() {
                let _ = fs::create_dir_all(parent);
            }
            fs::copy(from, &to)
                .map(|_| ())
                .map_err(|e| format!("{}: {e}", from.display()))
        };
        if let Err(msg) = result {
            eprintln!("cp: {msg}");
            code = 1;
        }
    }
    std::process::exit(code);
}