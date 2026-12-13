use std::env;
use std::fs;

fn main() {
    let args: Vec<String> = env::args().skip(1).collect();
    if args.is_empty() {
        let _ = tools::err("mkdir", "missing operand");
        std::process::exit(1);
    }
    let mut exit_code = 0;
    for arg in args {
        let path = std::path::Path::new(&arg);
        if let Err(e) = fs::create_dir(path) {
            let _ = tools::err_path("mkdir", path, e);
            exit_code = 1;
        }
    }
    std::process::exit(exit_code);
}