use std::env;
use std::fs;

fn main() {
    let mut args: Vec<String> = env::args().skip(1).collect();
    let parents = args.first().is_some_and(|a| a == "-p");
    if parents {
        args.remove(0);
    }
    if args.is_empty() {
        let _ = tools::err("mkdir", "missing operand");
        std::process::exit(1);
    }
    let mut exit_code = 0;
    for arg in args {
        let path = std::path::Path::new(&arg);
        let made = if parents { fs::create_dir_all(path) } else { fs::create_dir(path) };
        if let Err(e) = made {
            let _ = tools::err_path("mkdir", path, e);
            exit_code = 1;
        }
    }
    std::process::exit(exit_code);
}