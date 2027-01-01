pub mod ir;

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