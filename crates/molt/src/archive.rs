use std::fs::{self, File};
use std::io::{copy, Read};
use std::path::{Component, Path, PathBuf};

use flate2::read::GzDecoder;
use tar::Archive;

use crate::manifest::{parse_manifest, Manifest};

pub fn install_molt_package(archive_path: &Path, dest_root: &Path) -> Result<Manifest, String> {
    let file = File::open(archive_path).map_err(|e| format!("molt: open archive: {e}"))?;
    let gz = GzDecoder::new(file);
    let mut archive = Archive::new(gz);

    let mut manifest: Option<Manifest> = None;

    for entry in archive.entries().map_err(|e| format!("molt: read tar: {e}"))? {
        let mut entry = entry.map_err(|e| format!("molt: tar entry: {e}"))?;
        let path = entry.path().map_err(|e| format!("molt: tar path: {e}"))?;
        let rel = safe_rel_path(&path)?;

        if rel == Path::new("manifest.toml") {
            let mut text = String::new();
            entry
                .read_to_string(&mut text)
                .map_err(|e| format!("molt: manifest read: {e}"))?;
            manifest = Some(parse_manifest(&text)?);
            continue;
        }

        let out_path = dest_root.join(rel);
        if let Some(parent) = out_path.parent() {
            fs::create_dir_all(parent).map_err(|e| format!("molt: mkdir: {e}"))?;
        }
        if entry.header().entry_type().is_file() {
            let mut out =
                File::create(&out_path).map_err(|e| format!("molt: extract {}: {e}", out_path.display()))?;
            copy(&mut entry, &mut out).map_err(|e| format!("molt: extract: {e}"))?;
        }
    }

    manifest.ok_or_else(|| "molt: archive missing manifest.toml".to_string())
}

fn safe_rel_path(path: &Path) -> Result<PathBuf, String> {
    let mut out = PathBuf::new();
    for component in path.components() {
        match component {
            Component::ParentDir => return Err("molt: invalid path in archive".into()),
            Component::RootDir | Component::Prefix(_) => {}
            Component::CurDir => {}
            Component::Normal(p) => out.push(p),
        }
    }
    Ok(out)
}