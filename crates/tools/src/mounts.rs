//! `/proc/mounts` for `df`, `mount` and `umount`.

use std::fs;
use std::io;

pub struct Mount {
    pub source: String,
    pub path: String,
    pub kind: String,
    pub options: String,
}

/// The kernel writes spaces and a few other characters as `\040`.
fn unescape(text: &str) -> String {
    let mut out = Vec::new();
    let mut bytes = text.as_bytes();
    while let [first, rest @ ..] = bytes {
        let code = rest.get(..3).filter(|_| *first == b'\\');
        let code = code.and_then(|c| u8::from_str_radix(std::str::from_utf8(c).ok()?, 8).ok());
        out.push(code.unwrap_or(*first));
        bytes = if code.is_some() { &rest[3..] } else { rest };
    }
    String::from_utf8_lossy(&out).into_owned()
}

fn parse(text: &str) -> Vec<Mount> {
    text.lines()
        .filter_map(|line| {
            let mut parts = line.split(' ').map(unescape);
            Some(Mount {
                source: parts.next()?,
                path: parts.next()?,
                kind: parts.next()?,
                options: parts.next()?,
            })
        })
        .collect()
}

pub fn read() -> io::Result<Vec<Mount>> {
    Ok(parse(&fs::read_to_string("/proc/mounts")?))
}

#[test]
fn escapes() {
    let m = &parse("/dev/sda1 /mnt/my\\040disk ext4 rw,noatime 0 0\n")[0];
    assert_eq!((m.source.as_str(), m.path.as_str()), ("/dev/sda1", "/mnt/my disk"));
    assert_eq!((m.kind.as_str(), m.options.as_str()), ("ext4", "rw,noatime"));
    assert_eq!(unescape("a\\é\\9"), "a\\é\\9");
}
