use std::env;
use std::fs::File;
use std::io::{self, Write};

fn main() {
    let paths: Vec<String> = env::args().skip(1).collect();
    let mut stdout = io::stdout();
    if paths.is_empty() {
        if let Err(e) = io::copy(&mut io::stdin(), &mut stdout) {
            if e.kind() != io::ErrorKind::BrokenPipe {
                let _ = tools::err("cat", &e.to_string());
            }
            std::process::exit(1);
        }
        let _ = stdout.flush();
        return;
    }
    let mut exit_code = 0;
    for p in paths {
        let path = std::path::Path::new(&p);
        let mut file = match File::open(path) {
            Ok(f) => f,
            Err(e) => {
                let _ = tools::err_path("cat", path, e);
                exit_code = 1;
                continue;
            }
        };
        if let Err(e) = io::copy(&mut file, &mut stdout) {
            if e.kind() == io::ErrorKind::BrokenPipe {
                std::process::exit(1);
            }
            let _ = tools::err_path("cat", path, e);
            exit_code = 1;
        }
    }
    let _ = stdout.flush();
    std::process::exit(exit_code);
}