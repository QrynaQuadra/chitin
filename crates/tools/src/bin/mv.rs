use std::env;
use std::fs;
use std::path::Path;

fn main() {
    let args: Vec<String> = env::args().skip(1).collect();
    if args.len() < 2 {
        let _ = tools::err("mv", "usage: mv source… dest");
        std::process::exit(1);
    }
    let dest = Path::new(args.last().unwrap());
    let sources = &args[..args.len() - 1];
    let mut code = 0;
    if sources.len() > 1 && !dest.is_dir() {
        let _ = tools::err("mv", &format!("{}: not a directory", dest.display()));
        std::process::exit(1);
    }
    for src in sources {
        let from = Path::new(src);
        let to = if dest.is_dir() {
            dest.join(from.file_name().unwrap_or_default())
        } else {
            dest.to_path_buf()
        };
        if let Err(e) = fs::rename(from, &to) {
            let _ = tools::err_path("mv", from, e);
            code = 1;
        }
    }
    std::process::exit(code);
}