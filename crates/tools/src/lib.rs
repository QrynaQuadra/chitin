pub mod ir;

use std::fs;
use std::io::{self, Write};
use std::path::Path;

/// Print one line. Ends the tool quietly when the reader is gone (`grep x big | head -n 1`),
/// because Rust programs ignore SIGPIPE and `println!` would panic.
pub fn print_line(line: impl std::fmt::Display) {
    if writeln!(io::stdout(), "{line}").is_err() {
        std::process::exit(1);
    }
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
