//! Installed packages: `<name>.toml` (metadata) and `<name>.files` (owned paths).

use std::collections::BTreeMap;
use std::fs;
use std::io::{self, ErrorKind, Write};
use std::path::{Path, PathBuf};

use crate::manifest::{is_plain, key_value, parse_manifest, Manifest};

pub const REGISTRY_DIR: &str = "var/lib/molt";

#[derive(Debug, Clone, PartialEq)]
pub struct Installed {
    pub manifest: Manifest,
    /// `local` or `remote`
    pub source: String,
    pub channel: String,
}

pub fn dir(root: &Path) -> PathBuf {
    root.join(REGISTRY_DIR)
}

fn file(root: &Path, name: &str, ext: &str) -> PathBuf {
    dir(root).join(format!("{name}.{ext}"))
}

/// Chitin has no shutdown command yet, so a rename must reach the disk right away.
pub fn sync_parent(path: &Path) -> io::Result<()> {
    if cfg!(unix) {
        fs::File::open(path.parent().unwrap_or(path))?.sync_all()?;
    }
    Ok(())
}

/// Write through a temporary file so a crash never leaves half a file.
pub fn write_atomic(path: &Path, data: &[u8]) -> Result<(), String> {
    let tmp = path.with_extension("tmp");
    let save = || -> io::Result<()> {
        let mut file = fs::File::create(&tmp)?;
        file.write_all(data)?;
        file.sync_all()?;
        fs::rename(&tmp, path)?;
        sync_parent(path)
    };
    save()
        .map_err(|e| format!("write {}: {e}", path.display()))
}

pub fn write(root: &Path, pkg: &Installed, files: &[String]) -> Result<(), String> {
    fs::create_dir_all(dir(root)).map_err(|e| format!("registry: {e}"))?;
    let m = &pkg.manifest;
    write_atomic(&file(root, &m.name, "files"), (files.join("\n") + "\n").as_bytes())?;
    let body = format!(
        "name = \"{}\"\nversion = \"{}\"\ndescription = \"{}\"\nsource = \"{}\"\nchannel = \"{}\"\n",
        m.name, m.version, m.description, pkg.source, pkg.channel
    );
    write_atomic(&file(root, &m.name, "toml"), body.as_bytes())
}

pub fn read(root: &Path, name: &str) -> Result<Option<Installed>, String> {
    if !is_plain(name) {
        return Err(format!("invalid package name '{}'", name.escape_default()));
    }
    let text = match fs::read_to_string(file(root, name, "toml")) {
        Ok(text) => text,
        Err(e) if e.kind() == ErrorKind::NotFound => return Ok(None),
        Err(e) => return Err(format!("registry: {name}: {e}")),
    };
    let get = |key| text.lines().filter_map(key_value).find(|(k, _)| *k == key).map(|(_, v)| v.to_string());
    Ok(Some(Installed {
        manifest: parse_manifest(&text).map_err(|e| format!("registry: {name}: {e}"))?,
        // Phase 3 entries have neither field.
        source: get("source").unwrap_or_else(|| "local".into()),
        channel: get("channel").unwrap_or_default(),
    }))
}

/// Paths owned by `name`, relative to the root; directories end in `/`.
pub fn files(root: &Path, name: &str) -> Result<Vec<String>, String> {
    match fs::read_to_string(file(root, name, "files")) {
        Ok(text) => Ok(text.lines().filter(|l| !l.is_empty()).map(String::from).collect()),
        Err(e) if e.kind() == ErrorKind::NotFound => Ok(Vec::new()),
        Err(e) => Err(format!("registry: {name}: {e}")),
    }
}

pub fn list(root: &Path) -> Result<Vec<Installed>, String> {
    let mut out = BTreeMap::new();
    let entries = match fs::read_dir(dir(root)) {
        Ok(entries) => entries,
        Err(e) if e.kind() == ErrorKind::NotFound => return Ok(Vec::new()),
        Err(e) => return Err(format!("registry: {e}")),
    };
    for entry in entries {
        let path = entry.map_err(|e| format!("registry: {e}"))?.path();
        let name = path.file_stem().unwrap_or_default().to_string_lossy().into_owned();
        if path.extension().is_some_and(|e| e == "toml") {
            if let Some(pkg) = read(root, &name)? {
                out.insert(name, pkg);
            }
        }
    }
    Ok(out.into_values().collect())
}

pub fn forget(root: &Path, name: &str) -> Result<(), String> {
    for ext in ["toml", "files"] {
        match fs::remove_file(file(root, name, ext)) {
            Err(e) if e.kind() != ErrorKind::NotFound => return Err(format!("registry: {name}: {e}")),
            _ => {}
        }
    }
    Ok(())
}
