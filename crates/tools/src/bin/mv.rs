use std::env;
use std::fs;
use std::io::{self, ErrorKind};
use std::path::Path;

/// Copy with type, permissions, owner and modification time.
fn copy(from: &Path, to: &Path) -> io::Result<()> {
    let meta = fs::symlink_metadata(from)?;
    let kind = meta.file_type();
    if kind.is_symlink() {
        #[cfg(unix)]
        std::os::unix::fs::symlink(fs::read_link(from)?, to)?;
        #[cfg(not(unix))]
        return Err(ErrorKind::Unsupported.into());
    } else if kind.is_dir() {
        fs::create_dir(to)?;
        for entry in fs::read_dir(from)? {
            let entry = entry?;
            copy(&entry.path(), &to.join(entry.file_name()))?;
        }
    } else if kind.is_file() {
        fs::copy(from, to)?;
    } else {
        return Err(io::Error::new(ErrorKind::Unsupported, "cannot move a device or pipe to another disk"));
    }
    #[cfg(unix)]
    {
        use std::os::unix::fs::{lchown, MetadataExt};
        match lchown(to, Some(meta.uid()), Some(meta.gid())) {
            Err(e) if e.kind() != ErrorKind::PermissionDenied => return Err(e),
            _ => {}
        }
    }
    if !kind.is_symlink() {
        // After lchown, which clears setuid bits, and after filling a read-only directory.
        fs::set_permissions(to, meta.permissions())?;
        let file = fs::File::open(to)?;
        file.set_modified(meta.modified()?)?;
        // The source is deleted next, so the copy must be on the disk.
        file.sync_all()?;
    }
    Ok(())
}

fn remove(path: &Path) -> io::Result<()> {
    if fs::symlink_metadata(path)?.is_dir() {
        fs::remove_dir_all(path)
    } else {
        fs::remove_file(path)
    }
}

fn move_to(from: &Path, to: &Path) -> io::Result<()> {
    match fs::rename(from, to) {
        Err(e) if e.kind() == ErrorKind::CrossesDevices => {}
        result => return result,
    }
    if tools::overlaps(from, to) {
        return Err(io::Error::new(ErrorKind::InvalidInput, "cannot move into itself"));
    }
    // Copy under a temporary name: `to` is replaced only by a complete copy.
    let name = to.file_name().unwrap_or_default().to_string_lossy();
    let tmp = to.with_file_name(format!(".{name}.mv-{}", std::process::id()));
    if let Err(e) = copy(from, &tmp).and_then(|()| fs::rename(&tmp, to)) {
        let _ = remove(&tmp);
        return Err(e);
    }
    #[cfg(unix)]
    if let Some(dir) = to.parent() {
        fs::File::open(if dir.as_os_str().is_empty() { Path::new(".") } else { dir })?.sync_all()?;
    }
    remove(from)
}

fn main() {
    let args: Vec<String> = env::args().skip(1).collect();
    if args.len() < 2 {
        let _ = tools::err("mv", "usage: mv source… dest");
        std::process::exit(1);
    }
    let dest = Path::new(args.last().unwrap());
    let sources = &args[..args.len() - 1];
    let mut code = 0;
    if sources.len() > 1 && !dest.is_dir() {
        let _ = tools::err("mv", &format!("{}: not a directory", dest.display()));
        std::process::exit(1);
    }
    for src in sources {
        let from = Path::new(src);
        let to = if dest.is_dir() {
            dest.join(from.file_name().unwrap_or_default())
        } else {
            dest.to_path_buf()
        };
        if let Err(e) = move_to(from, &to) {
            let _ = tools::err_path("mv", from, e);
            code = 1;
        }
    }
    std::process::exit(code);
}