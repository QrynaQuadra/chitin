//! `/run/chitin/init.sock`: one request line (`list`, `start NAME`, `stop NAME`), then
//! `ok` and result lines, or `error MESSAGE`. Only root can reach the socket.

use std::fs::{self, DirBuilder};
use std::io::{self, BufRead, BufReader, Read, Write};
use std::os::unix::fs::{DirBuilderExt, PermissionsExt};
use std::os::unix::net::{UnixListener, UnixStream};
use std::path::Path;
use std::thread;
use std::time::Duration;

use crate::services::Services;

pub fn listen(path: &Path, services: Services) -> io::Result<()> {
    let dir = path.parent().unwrap_or(Path::new("/"));
    DirBuilder::new().recursive(true).mode(0o700).create(dir)?;
    // The directory may be left from an earlier boot on a root disk.
    fs::set_permissions(dir, fs::Permissions::from_mode(0o700))?;
    let _ = fs::remove_file(path);
    let listener = UnixListener::bind(path)?;
    thread::spawn(move || {
        for stream in listener.incoming() {
            match stream {
                Ok(stream) => {
                    let services = services.clone();
                    // `stop` may take seconds; others must not wait for it.
                    let _ = thread::Builder::new().spawn(move || serve(stream, &services));
                }
                // For example out of file descriptors: do not spin.
                Err(_) => thread::sleep(Duration::from_millis(200)),
            }
        }
    });
    Ok(())
}

fn serve(mut stream: UnixStream, services: &Services) -> io::Result<()> {
    stream.set_read_timeout(Some(Duration::from_secs(5)))?;
    stream.set_write_timeout(Some(Duration::from_secs(5)))?;
    let mut line = String::new();
    BufReader::new((&stream).take(512)).read_line(&mut line)?;
    let result = match line.split_whitespace().collect::<Vec<_>>()[..] {
        ["list"] => Ok(services.list()),
        ["start", name] => services.start(name).map(|row| vec![row]),
        ["stop", name] => services.stop(name).map(|row| vec![row]),
        _ => Err("unknown request".into()),
    };
    let reply = match result {
        Ok(rows) => rows.iter().fold("ok\n".to_string(), |all, row| all + row + "\n"),
        Err(e) => format!("error {e}\n"),
    };
    stream.write_all(reply.as_bytes())
}
