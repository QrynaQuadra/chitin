use std::env;
use std::fs;

/// `755`, or changes such as `+x`, `u+rw,go-w`, `a=r`. None when `text` is neither.
fn change(text: &str, mut mode: u32) -> Option<u32> {
    if text.starts_with(|c: char| c.is_ascii_digit()) {
        return u32::from_str_radix(text, 8).ok().filter(|m| *m <= 0o7777);
    }
    for part in text.split(',') {
        let at = part.find(['+', '-', '='])?;
        let mut who = 0;
        for c in part[..at].chars() {
            who |= match c {
                'u' => 0o700,
                'g' => 0o070,
                'o' => 0o007,
                'a' => 0o777,
                _ => return None,
            };
        }
        if who == 0 {
            who = 0o777;
        }
        let mut bits = 0;
        for c in part[at + 1..].chars() {
            bits |= match c {
                'r' => 0o444,
                'w' => 0o222,
                'x' => 0o111,
                _ => return None,
            };
        }
        mode = match part.as_bytes()[at] {
            b'+' => mode | bits & who,
            b'-' => mode & !(bits & who),
            _ => mode & !who | bits & who,
        };
    }
    Some(mode)
}

fn main() {
    let args: Vec<String> = env::args().skip(1).collect();
    let [mode, paths @ ..] = args.as_slice() else {
        tools::fail("chmod", "usage: chmod 755|+x|u+rw,go-w path…");
    };
    if paths.is_empty() {
        tools::fail("chmod", "missing path");
    }
    if change(mode, 0).is_none() {
        tools::fail("chmod", format!("invalid mode '{mode}'"));
    }
    let mut code = 0;
    for path in paths {
        #[cfg(unix)]
        let result = fs::metadata(path).and_then(|meta| {
            use std::os::unix::fs::PermissionsExt;
            let new = change(mode, meta.permissions().mode() & 0o7777).unwrap_or_default();
            fs::set_permissions(path, fs::Permissions::from_mode(new))
        });
        #[cfg(not(unix))]
        let result: std::io::Result<()> = fs::metadata(path).and(Err(std::io::ErrorKind::Unsupported.into()));
        if let Err(e) = result {
            let _ = tools::err_path("chmod", path.as_ref(), e);
            code = 1;
        }
    }
    std::process::exit(code);
}

#[cfg(test)]
mod tests {
    use super::change;

    #[test]
    fn modes() {
        for (text, from, want) in [
            ("755", 0o644, Some(0o755)),
            ("+x", 0o644, Some(0o755)),
            ("u+x,go-r", 0o644, Some(0o700)),
            ("a=r", 0o4755, Some(0o4444)),
            ("o=", 0o777, Some(0o770)),
            ("888", 0, None),
            ("77777", 0, None),
            ("x", 0, None),
            ("z+x", 0, None),
            ("u+q", 0, None),
        ] {
            assert_eq!(change(text, from), want, "{text}");
        }
    }
}
