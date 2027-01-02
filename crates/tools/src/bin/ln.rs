use std::env;
use std::path::Path;

fn main() {
    let mut args: Vec<String> = env::args().skip(1).collect();
    let symbolic = args.first().is_some_and(|a| a == "-s");
    if symbolic {
        args.remove(0);
    }
    let [target, link] = args.as_slice() else {
        tools::fail("ln", "usage: ln [-s] target link");
    };
    let mut path = Path::new(link).to_path_buf();
    if path.is_dir() {
        path.push(Path::new(target).file_name().unwrap_or_default());
    }
    #[cfg(unix)]
    let symlink = |target: &str, path: &Path| std::os::unix::fs::symlink(target, path);
    #[cfg(not(unix))]
    let symlink = |_: &str, _: &Path| Err(std::io::ErrorKind::Unsupported.into());
    let result = if symbolic { symlink(target, &path) } else { std::fs::hard_link(target, &path) };
    if let Err(e) = result {
        tools::fail("ln", format!("{} -> {target}: {e}", path.display()));
    }
}
