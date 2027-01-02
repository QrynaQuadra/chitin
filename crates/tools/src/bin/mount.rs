use std::env;
use std::io;

#[cfg(unix)]
fn mount(source: &str, path: &str, kind: &str, read_only: bool) -> io::Result<()> {
    use rustix::mount::{mount, MountFlags};
    let flags = if read_only { MountFlags::RDONLY } else { MountFlags::empty() };
    Ok(mount(source, path, kind, flags, None)?)
}

#[cfg(not(unix))]
fn mount(_: &str, _: &str, _: &str, _: bool) -> io::Result<()> {
    Err(io::ErrorKind::Unsupported.into())
}

fn list() {
    match tools::mounts::read() {
        Ok(mounts) => {
            for m in mounts {
                tools::print_line(format!("{} on {} type {} ({})", m.source, m.path, m.kind, m.options));
            }
        }
        Err(e) => tools::fail("mount", format!("/proc/mounts: {e}")),
    }
}

/// File systems for disks that this kernel knows.
fn disk_kinds() -> Vec<String> {
    let text = std::fs::read_to_string("/proc/filesystems").unwrap_or_default();
    text.lines().filter_map(|l| l.strip_prefix('\t')).map(String::from).collect()
}

fn main() {
    let mut args = env::args().skip(1);
    let (mut kind, mut read_only, mut rest) = (None, false, Vec::new());
    while let Some(arg) = args.next() {
        match arg.as_str() {
            "-t" => kind = args.next(),
            "-r" => read_only = true,
            a if a.starts_with('-') => tools::fail("mount", format!("unsupported option '{a}'")),
            _ => rest.push(arg),
        }
    }
    let (source, path) = match rest.as_slice() {
        [] if kind.is_none() && !read_only => return list(),
        [source, path] => (source, path),
        _ => tools::fail("mount", "usage: mount [-t type] [-r] device directory"),
    };
    let kinds = kind.map_or_else(disk_kinds, |k| vec![k]);
    let mut result = Err(io::ErrorKind::Unsupported.into());
    for kind in kinds {
        result = mount(source, path, &kind, read_only);
        // EINVAL: no such file system on the device; the next type may fit.
        if !matches!(&result, Err(e) if e.kind() == io::ErrorKind::InvalidInput) {
            break;
        }
    }
    if let Err(e) = result {
        tools::fail("mount", format!("{source} on {path}: {e}"));
    }
}
