use std::env;
use std::io;

#[cfg(unix)]
fn unmount(path: &str) -> io::Result<()> {
    Ok(rustix::mount::unmount(path, rustix::mount::UnmountFlags::empty())?)
}

#[cfg(not(unix))]
fn unmount(_: &str) -> io::Result<()> {
    Err(io::ErrorKind::Unsupported.into())
}

fn main() {
    let args: Vec<String> = env::args().skip(1).collect();
    let [path] = args.as_slice() else {
        tools::fail("umount", "usage: umount directory|device");
    };
    // A device stands for the place where it is mounted.
    let mounts = tools::mounts::read().unwrap_or_default();
    let place = mounts.iter().rev().find(|m| m.source == *path && path.starts_with('/'));
    if let Err(e) = unmount(place.map_or(path, |m| &m.path)) {
        tools::fail("umount", format!("{path}: {e}"));
    }
}
