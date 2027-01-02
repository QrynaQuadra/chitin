pub mod glob;
pub mod ir;
pub mod keys;
pub mod mounts;

use std::fs;
use std::io::{self, BufRead, Write};
use std::path::Path;

/// Print one line. Ends the tool quietly when the reader is gone (`grep x big | head -n 1`),
/// because Rust programs ignore SIGPIPE and `println!` would panic.
pub fn print_line(line: impl std::fmt::Display) {
    if writeln!(io::stdout(), "{line}").is_err() {
        std::process::exit(1);
    }
}

/// Print bytes as they are; like `print_line` for text that may not be UTF-8.
pub fn print_bytes(bytes: &[u8]) {
    if io::stdout().write_all(bytes).is_err() {
        std::process::exit(1);
    }
}

/// Lines with their line ends, as bytes: a damaged log must stay readable.
pub fn byte_lines(mut reader: impl BufRead) -> impl Iterator<Item = io::Result<Vec<u8>>> {
    std::iter::from_fn(move || {
        let mut line = Vec::new();
        match reader.read_until(b'\n', &mut line) {
            Ok(0) => None,
            Ok(_) => Some(Ok(line)),
            Err(e) => Some(Err(e)),
        }
    })
}

/// Print `message` and end the tool.
pub fn fail(name: &str, message: impl std::fmt::Display) -> ! {
    eprintln!("{name}: {message}");
    std::process::exit(1);
}

pub fn err(name: &str, msg: &str) -> io::Error {
    let mut w = io::stderr();
    let _ = writeln!(w, "{name}: {msg}");
    io::Error::new(io::ErrorKind::Other, msg)
}

pub fn err_path(name: &str, path: &Path, e: io::Error) -> io::Error {
    let _ = writeln!(
        io::stderr(),
        "{name}: {}: {e}",
        path.display()
    );
    e
}

/// True when `to` is `from`, or lies inside it: copying would destroy data or never end.
pub fn overlaps(from: &Path, to: &Path) -> bool {
    let Ok(from) = fs::canonicalize(from) else {
        return false;
    };
    // `to` may not exist yet; its nearest existing parent decides.
    let mut base = to.to_path_buf();
    let to = loop {
        if let Ok(p) = fs::canonicalize(if base.as_os_str().is_empty() { Path::new(".") } else { &base }) {
            break p;
        }
        if !base.pop() {
            return false;
        }
    };
    #[cfg(unix)]
    {
        use std::os::unix::fs::MetadataExt;
        if let (Ok(a), Ok(b)) = (fs::metadata(&from), fs::metadata(&to)) {
            if a.is_file() && (a.dev(), a.ino()) == (b.dev(), b.ino()) {
                return true;
            }
        }
    }
    to.starts_with(&from)
}

/// Send signal number `signal` to one process.
#[cfg(unix)]
pub fn send_signal(pid: i32, signal: i32) -> io::Result<()> {
    use rustix::process::{kill_process, Pid, Signal};
    // 0 and negative numbers would address whole groups, or every process.
    let pid = Pid::from_raw(pid).filter(|_| pid > 0);
    match (pid, Signal::from_named_raw(signal)) {
        (Some(pid), Some(signal)) => Ok(kill_process(pid, signal)?),
        _ => Err(io::ErrorKind::InvalidInput.into()),
    }
}

#[cfg(not(unix))]
pub fn send_signal(_: i32, _: i32) -> io::Result<()> {
    Err(io::ErrorKind::Unsupported.into())
}

/// Ask init to stop the system (`crates/init/src/shutdown.rs`).
pub fn ask_init(name: &str, signal: i32) -> ! {
    if std::env::args().len() > 1 {
        let _ = err(name, "takes no arguments");
        std::process::exit(1);
    }
    if let Err(e) = send_signal(1, signal) {
        let _ = err(name, &e.to_string());
        std::process::exit(1);
    }
    std::process::exit(0);
}

/// One row of `df`; the shell prints mount objects the same way.
pub fn mount_line(source: &str, size: u64, used: u64, free: u64, path: &str) -> String {
    let (size, used, free) = (human(size), human(used), human(free));
    format!("{source:<14} {size:>8} {used:>8} used {free:>8} free  {path}")
}

fn human(bytes: u64) -> String {
    let (mut value, mut unit) = (bytes as f64, "B");
    for next in ["KB", "MB", "GB", "TB"] {
        if value < 1024.0 {
            break;
        }
        (value, unit) = (value / 1024.0, next);
    }
    if unit == "B" { format!("{bytes} B") } else { format!("{value:.1} {unit}") }
}
