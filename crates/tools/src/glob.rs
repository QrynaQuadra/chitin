//! Wildcards for `find -name` and the shell: `*` is any text, `?` one character,
//! `\x` the plain character x.

use std::fs;
use std::path::Path;

pub fn matches(pattern: &str, name: &str) -> bool {
    let pattern: Vec<char> = pattern.chars().collect();
    let name: Vec<char> = name.chars().collect();
    let (mut p, mut n) = (0, 0);
    // Where to go on when the text after the last `*` does not fit.
    let mut retry: Option<(usize, usize)> = None;
    loop {
        match (pattern.get(p), name.get(n)) {
            (None, None) => return true,
            (Some('*'), _) => {
                retry = Some((p + 1, n));
                p += 1;
                continue;
            }
            (Some('?'), Some(_)) => {
                (p, n) = (p + 1, n + 1);
                continue;
            }
            (Some('\\'), Some(c)) if pattern.get(p + 1) == Some(c) => {
                (p, n) = (p + 2, n + 1);
                continue;
            }
            (Some(a), Some(b)) if a == b && *a != '\\' => {
                (p, n) = (p + 1, n + 1);
                continue;
            }
            _ => {}
        }
        match retry {
            Some((after, from)) if from < name.len() => {
                retry = Some((after, from + 1));
                (p, n) = (after, from + 1);
            }
            _ => return false,
        }
    }
}

/// `text` as a pattern that matches only itself.
pub fn escape(text: &str) -> String {
    let special = |c| matches!(c, '*' | '?' | '\\');
    text.chars().flat_map(|c| special(c).then_some('\\').into_iter().chain([c])).collect()
}

fn unescape(pattern: &str) -> String {
    let mut out = String::new();
    let mut chars = pattern.chars();
    while let Some(c) = chars.next() {
        out.push(if c == '\\' { chars.next().unwrap_or(c) } else { c });
    }
    out
}

fn has_wildcard(pattern: &str) -> bool {
    let mut chars = pattern.chars();
    while let Some(c) = chars.next() {
        match c {
            '*' | '?' => return true,
            '\\' => {
                chars.next();
            }
            _ => {}
        }
    }
    false
}

/// Existing paths that match `pattern`, sorted. Hidden files need a pattern with a leading dot.
pub fn expand(pattern: &str) -> Vec<String> {
    let mut found = vec![String::new()];
    for (i, part) in pattern.split('/').enumerate() {
        let slash = if i > 0 { "/" } else { "" };
        if !has_wildcard(part) {
            let part = unescape(part);
            for path in &mut found {
                *path += slash;
                *path += &part;
            }
            continue;
        }
        let mut next = Vec::new();
        for dir in found {
            let dir = dir + slash;
            let read = fs::read_dir(if dir.is_empty() { Path::new(".") } else { Path::new(&dir) });
            let names = read.into_iter().flatten().flatten().filter_map(|e| e.file_name().into_string().ok());
            let mut names: Vec<String> = names
                .filter(|n| part.starts_with('.') || !n.starts_with('.'))
                .filter(|n| matches(part, n))
                .collect();
            names.sort();
            next.extend(names.into_iter().map(|n| dir.clone() + &n));
        }
        found = next;
    }
    found.retain(|path| fs::symlink_metadata(path).is_ok());
    for path in &mut found {
        // A file called `-r` must not become an option.
        if path.starts_with('-') {
            path.insert_str(0, "./");
        }
    }
    found
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn patterns() {
        for (pattern, name, want) in [
            ("*", "", true),
            ("a*t", "a.txt", true),
            ("a*t", "a.txtx", false),
            ("*.t?t", "çay.txt", true),
            ("?", "ç", true),
            ("?", "", false),
            ("*a*b*", "xxaxxbxx", true),
            ("*ab", "aab", true),
            (r"\*", "*", true),
            (r"\*", "x", false),
            (r"a\\b", r"a\b", true),
            ("", "a", false),
        ] {
            assert_eq!(matches(pattern, name), want, "{pattern} {name}");
        }
        assert!(matches(&escape(r"a*?\b"), r"a*?\b"));
        // Would take ages with naive backtracking.
        assert!(!matches(&("a*".repeat(30) + "b"), &"a".repeat(200)));
    }

    #[test]
    fn files() {
        let dir = std::env::temp_dir().join(format!("chitin-glob-{}", std::process::id()));
        fs::create_dir_all(dir.join("sub")).unwrap();
        for f in ["b.txt", "a.txt", ".hidden.txt", "sub/c.txt", "x*y"] {
            fs::write(dir.join(f), "").unwrap_or_default();
        }
        let base = escape(&dir.to_string_lossy().replace('\\', "/"));
        let names = |p: &str| -> Vec<String> {
            let skip = dir.to_string_lossy().len() + 1;
            expand(&format!("{base}/{p}")).iter().map(|f| f[skip..].to_string()).collect()
        };
        assert_eq!(names("*.txt"), ["a.txt", "b.txt"]);
        assert_eq!(names(".h*"), [".hidden.txt"]);
        assert_eq!(names("*/*.txt"), ["sub/c.txt"]);
        assert_eq!(names("s*/c.txt"), ["sub/c.txt"]);
        assert!(names("*.nope").is_empty() && names("s*/nope").is_empty());
        fs::remove_dir_all(dir).unwrap();
    }
}
