use std::env;
use std::io;

use tools::ir::escape_json;
use tools::mounts;

struct Space {
    size: u64,
    used: u64,
    free: u64,
}

#[cfg(unix)]
fn space(path: &str) -> io::Result<Space> {
    let s = rustix::fs::statvfs(path)?;
    Ok(Space {
        size: s.f_blocks * s.f_frsize,
        used: s.f_blocks.saturating_sub(s.f_bfree) * s.f_frsize,
        // What programs may still write; ext4 keeps a reserve.
        free: s.f_bavail * s.f_frsize,
    })
}

#[cfg(not(unix))]
fn space(_: &str) -> io::Result<Space> {
    Err(io::ErrorKind::Unsupported.into())
}

fn main() {
    let chitin = match env::args().skip(1).collect::<Vec<_>>().as_slice() {
        [] => false,
        [flag] if flag == "--chitin" => true,
        _ => tools::fail("df", "usage: df"),
    };
    let mounts = mounts::read().unwrap_or_else(|e| tools::fail("df", format!("/proc/mounts: {e}")));
    for (i, m) in mounts.iter().enumerate() {
        // Hidden under a later mount at the same place.
        if mounts[i + 1..].iter().any(|later| later.path == m.path) {
            continue;
        }
        let Ok(s) = space(&m.path) else { continue };
        // /proc, /sys and the like hold no data.
        if s.size == 0 {
            continue;
        }
        if chitin {
            tools::print_line(format!(
                r#"{{"kind":"mount","fields":{{"name":"{}","path":"{}","type":"{}","size":{},"used":{},"free":{}}},"children":[]}}"#,
                escape_json(&m.source), escape_json(&m.path), escape_json(&m.kind), s.size, s.used, s.free
            ));
        } else {
            tools::print_line(tools::mount_line(&m.source, s.size, s.used, s.free, &m.path));
        }
    }
}
