use std::fs;
use std::path::{Path, PathBuf};

use flate2::{write::GzEncoder, Compression};
use tar::{Builder, EntryType, Header};

use crate::manifest::parse_manifest;
use crate::remote::{parse_index, Repo};
use crate::{archive, picker, registry, run};

struct Root(PathBuf);

impl Root {
    fn new(name: &str) -> Root {
        let dir = std::env::temp_dir().join(format!("molt-{}-{name}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(dir.join("bin")).unwrap();
        Root(dir)
    }
    fn has(&self, path: &str) -> bool {
        self.0.join(path).symlink_metadata().is_ok()
    }
}

impl Drop for Root {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

enum E<'a> {
    File(&'a str, u32, &'a str),
    Link(&'a str, &'a str),
}

fn pack(root: &Root, name: &str, version: &str, entries: &[E]) -> PathBuf {
    let path = root.0.join("pkg.molt");
    let gz = GzEncoder::new(fs::File::create(&path).unwrap(), Compression::fast());
    let mut tar = Builder::new(gz);
    let manifest = format!("name = \"{name}\"\nversion = \"{version}\"\ndescription = \"C# demo\" # note\n");
    let mut all = vec![E::File("manifest.toml", 0o644, &manifest)];
    all.extend(entries.iter().map(|e| match e {
        E::File(p, m, d) => E::File(p, *m, d),
        E::Link(p, t) => E::Link(p, t),
    }));
    for e in all {
        let mut h = Header::new_gnu();
        let (path, data) = match e {
            E::File(p, mode, data) => {
                h.set_mode(mode);
                h.set_size(data.len() as u64);
                (p, data)
            }
            E::Link(p, target) => {
                h.set_entry_type(EntryType::Symlink);
                h.set_link_name(target).unwrap();
                h.set_size(0);
                (p, "")
            }
        };
        // Written raw: Builder refuses `..`, a hostile archive would not.
        h.as_old_mut().name[..path.len()].copy_from_slice(path.as_bytes());
        h.set_cksum();
        tar.append(&h, data.as_bytes()).unwrap();
    }
    tar.into_inner().unwrap().finish().unwrap();
    path
}

fn install(root: &Root, pkg: &Path) -> Result<(), String> {
    archive::install(&root.0, pkg, "local", "", None).map(|_| ())
}

#[test]
fn install_replace_remove() {
    let r = Root::new("cycle");
    let v1 = [E::File("bin/hi", 0o4755, "one"), E::Link("bin/hey", "hi"), E::File("opt/a/old", 0o600, "x")];
    install(&r, &pack(&r, "hi", "1.0", &v1)).unwrap();
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        let mode = fs::metadata(r.0.join("bin/hi")).unwrap().permissions().mode();
        assert_eq!(mode & 0o7777, 0o755);
        assert_eq!(fs::read_link(r.0.join("bin/hey")).unwrap(), Path::new("hi"));
    }
    install(&r, &pack(&r, "hi", "2.0", &[E::File("bin/hi", 0o755, "two")])).unwrap();
    assert_eq!(fs::read_to_string(r.0.join("bin/hi")).unwrap(), "two");
    assert!(!r.has("bin/hey") && !r.has("opt/a/old"));
    let p = registry::read(&r.0, "hi").unwrap().unwrap();
    assert_eq!((p.manifest.version.as_str(), p.manifest.description.as_str()), ("2.0", "C# demo"));
    run(&r.0, &["shed", "hi"]).unwrap();
    assert!(!r.has("bin/hi") && !r.has("opt") && r.has("bin"));
    assert!(registry::list(&r.0).unwrap().is_empty());
    assert!(run(&r.0, &["remove", "hi"]).is_err());
}

#[test]
fn bad_archives_change_nothing() {
    let r = Root::new("bad");
    fs::write(r.0.join("bin/shell"), "system").unwrap();
    let ok = || E::File("bin/ok", 0o755, "ok");
    for (bad, why) in [
        (E::File("../evil", 0o644, "x"), "unsafe path"),
        (E::File("bin/shell", 0o755, "x"), "already exists"),
        (E::File("var/lib/molt/other.toml", 0o644, "x"), "may not write"),
    ] {
        let e = install(&r, &pack(&r, "p", "1", &[ok(), bad])).unwrap_err();
        assert!(e.contains(why), "{e}");
    }
    let through = [ok(), E::Link("bin/d", "/etc"), E::File("bin/d/passwd", 0o644, "x")];
    assert!(install(&r, &pack(&r, "p", "1", &through)).unwrap_err().contains("symlink"));
    for name in ["../p", "a\\b", ".p", "a b"] {
        assert!(install(&r, &pack(&r, name, "1", &[ok()])).unwrap_err().contains("invalid name"), "{name}");
    }
    let cut = pack(&r, "p", "1", &[ok()]);
    let data = fs::read(&cut).unwrap();
    fs::write(&cut, &data[..data.len() / 2]).unwrap();
    assert!(install(&r, &cut).is_err());
    let other = pack(&r, "p", "1", &[ok()]);
    assert!(archive::install(&r.0, &other, "remote", "", Some(("p", "2"))).is_err());

    assert!(!r.has("bin/ok") && !r.has("var"));
    assert_eq!(fs::read_to_string(r.0.join("bin/shell")).unwrap(), "system");
    assert_eq!(fs::read_dir(r.0.join("bin")).unwrap().count(), 1);
}

const INDEX: &str = r#"{"packages":[{"name":"hello","default":"1.2.0","versions":[
    {"version":"snapshot-1","channel":"snapshot","artifact":"/packages/s.molt"},
    {"version":"1.2.0","channel":"stable","artifact":"/packages/h.molt"}]}]}"#;

#[test]
fn index_and_picker() {
    let pkg = parse_index(INDEX.as_bytes()).unwrap().remove(0);
    assert_eq!(pkg.default_version().channel, "stable");
    let view = picker::lines(&pkg, 1);
    assert_eq!(view[0], "  <<  hello  >>");
    assert_eq!(view[2], "  snapshot-1     (snapshot)");
    assert_eq!(view[3], "> 1.2.0          (stable)");
    for bad in [
        "{}",
        "nope",
        &INDEX.replace("\"hello\"", "\"../x\""),
        &INDEX.replace("default\":\"1.2.0", "default\":\"9"),
    ] {
        assert!(parse_index(bad.as_bytes()).is_err(), "{bad}");
    }
}

#[test]
fn repository_must_be_https() {
    let r = Root::new("conf");
    assert!(Repo::open(&r.0).err().unwrap().contains("no repository"));
    fs::create_dir_all(r.0.join("etc/chitin")).unwrap();
    fs::write(r.0.join("etc/chitin/molt.toml"), "repo = \"http://example.org\"\n").unwrap();
    assert!(Repo::open(&r.0).err().unwrap().contains("https"));
    assert!(run(&r.0, &["install", "-a", "x"]).unwrap_err().contains("molt sync"));
}

#[test]
fn manifest_needs_name_and_version() {
    assert!(parse_manifest("name = \"a\"\n").is_err());
    assert!(parse_manifest("version = \"1\"\n").is_err());
    assert!(parse_manifest("name = \"a\"\nversion = \"1\"\n").is_ok());
}
