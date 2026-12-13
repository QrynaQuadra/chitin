use std::fs;
use std::path::{Path, PathBuf};

use crate::manifest::Manifest;

pub const REGISTRY_DIR: &str = "/var/lib/molt";

pub fn registry_path(name: &str) -> PathBuf {
    Path::new(REGISTRY_DIR).join(format!("{name}.toml"))
}

pub fn write_installed(manifest: &Manifest) -> Result<(), String> {
    fs::create_dir_all(REGISTRY_DIR).map_err(|e| format!("molt: registry: {e}"))?;
    let body = format!(
        "name = \"{}\"\nversion = \"{}\"\ndescription = \"{}\"\n",
        manifest.name, manifest.version, manifest.description
    );
    fs::write(registry_path(&manifest.name), body)
        .map_err(|e| format!("molt: write registry: {e}"))
}

pub fn remove_installed(name: &str) -> Result<(), String> {
    let p = registry_path(name);
    if p.is_file() {
        fs::remove_file(&p).map_err(|e| format!("molt: shed: {e}"))
    } else {
        Err(format!("molt: package '{name}' is not installed"))
    }
}

pub fn list_installed() -> Result<Vec<(String, String)>, String> {
    fs::create_dir_all(REGISTRY_DIR).map_err(|e| format!("molt: registry: {e}"))?;
    let mut out = Vec::new();
    for entry in fs::read_dir(REGISTRY_DIR).map_err(|e| format!("molt: list: {e}"))? {
        let entry = entry.map_err(|e| format!("molt: list: {e}"))?;
        let path = entry.path();
        if path.extension().is_some_and(|e| e == "toml") {
            let text = fs::read_to_string(&path).map_err(|e| format!("molt: list: {e}"))?;
            if let Ok(m) = crate::manifest::parse_manifest(&text) {
                out.push((m.name, m.version));
            }
        }
    }
    out.sort_by(|a, b| a.0.cmp(&b.0));
    Ok(out)
}

pub fn read_installed(name: &str) -> Result<Manifest, String> {
    let text = fs::read_to_string(registry_path(name))
        .map_err(|_| format!("molt: package '{name}' is not installed"))?;
    crate::manifest::parse_manifest(&text)
}