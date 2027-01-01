pub mod ir;

use std::io::{self, Write};
use std::path::Path;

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