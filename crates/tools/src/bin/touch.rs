use std::env;
use std::fs::{File, OpenOptions};
use std::io;
use std::path::Path;
use std::time::SystemTime;

/// Create the file, or set its modification time to now.
fn touch(path: &Path) -> io::Result<()> {
    let file = if path.is_dir() {
        File::open(path)?
    } else {
        OpenOptions::new().append(true).create(true).open(path)?
    };
    file.set_modified(SystemTime::now())
}

fn main() {
    let paths: Vec<String> = env::args().skip(1).collect();
    if paths.is_empty() {
        tools::fail("touch", "usage: touch path…");
    }
    let mut code = 0;
    for path in &paths {
        if let Err(e) = touch(path.as_ref()) {
            let _ = tools::err_path("touch", path.as_ref(), e);
            code = 1;
        }
    }
    std::process::exit(code);
}
