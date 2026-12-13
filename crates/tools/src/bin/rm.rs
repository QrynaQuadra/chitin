use std::env;
use std::fs;

fn rm_path(path: &std::path::Path) -> Result<(), std::io::Error> {
    let meta = fs::symlink_metadata(path)?;
    if meta.is_dir() {
        fs::remove_dir(path)
    } else {
        fs::remove_file(path)
    }
}

fn main() {
  let args: Vec<String> = env::args().skip(1).collect();
  if args.is_empty() {
    let _ = tools::err("rm", "missing operand");
    std::process::exit(1);
  }
  let mut exit_code = 0;
  for arg in args {
    let path = std::path::Path::new(&arg);
    if let Err(e) = rm_path(path) {
      let _ = tools::err_path("rm", path, e);
      exit_code = 1;
    }
  }
  std::process::exit(exit_code);
}