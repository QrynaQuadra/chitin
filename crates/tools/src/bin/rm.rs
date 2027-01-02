use std::env;
use std::fs;
use std::io::{self, ErrorKind};
use std::path::Path;

/// Also for `/..` or a path through a link.
fn is_root(path: &Path) -> io::Result<bool> {
    Ok(fs::canonicalize(path)?.parent().is_none())
}

fn remove(path: &Path, recursive: bool) -> io::Result<()> {
    // Links are removed, never followed.
    if !fs::symlink_metadata(path)?.is_dir() {
        return fs::remove_file(path);
    }
    if !recursive {
        // An empty directory goes without -r.
        return fs::remove_dir(path);
    }
    if is_root(path)? {
        return Err(io::Error::new(ErrorKind::InvalidInput, "refusing to remove the root directory"));
    }
    fs::remove_dir_all(path)
}

fn main() {
    let (mut recursive, mut force) = (false, false);
    let mut args = env::args().skip(1).peekable();
    while let Some(arg) = args.next_if(|a| a.len() > 1 && a.starts_with('-')) {
        if arg == "--" {
            break;
        }
        for c in arg.chars().skip(1) {
            match c {
                'r' | 'R' => recursive = true,
                'f' => force = true,
                _ => tools::fail("rm", format!("unsupported option '{arg}'")),
            }
        }
    }
    let paths: Vec<String> = args.collect();
    if paths.is_empty() && !force {
        tools::fail("rm", "usage: rm [-r] [-f] path…");
    }
    let mut code = 0;
    for path in &paths {
        let path = Path::new(path);
        match remove(path, recursive) {
            Err(e) if force && e.kind() == ErrorKind::NotFound => {}
            Err(e) => {
                let _ = tools::err_path("rm", path, e);
                code = 1;
            }
            Ok(()) => {}
        }
    }
    std::process::exit(code);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_root_directory_is_known() {
        assert!(is_root("/".as_ref()).unwrap() && is_root("/..".as_ref()).unwrap());
        assert!(!is_root(&std::env::temp_dir()).unwrap());
    }
}
