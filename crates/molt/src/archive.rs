//! Install and remove `.molt` archives (tar.gz with `manifest.toml` and a file tree).

use std::collections::BTreeSet;
use std::fs::{self, File};
use std::io::{self, ErrorKind, Read};
use std::path::{Component, Path, PathBuf};

use flate2::read::GzDecoder;
use tar::{Archive, EntryType};

use crate::manifest::{parse_manifest, Manifest};
use crate::registry::{self, Installed, REGISTRY_DIR};

const MANIFEST: &str = "manifest.toml";

fn open(path: &Path) -> Result<Archive<GzDecoder<File>>, String> {
    let file = File::open(path).map_err(|e| format!("{}: {e}", path.display()))?;
    Ok(Archive::new(GzDecoder::new(file)))
}

/// Path inside the root as registry text. Rejects `..` and control characters.
fn relative(path: &Path) -> Result<String, String> {
    let mut parts = Vec::new();
    for component in path.components() {
        match component {
            Component::Normal(p) => parts.push(p.to_str().ok_or("archive path is not UTF-8")?),
            Component::ParentDir => return Err(format!("unsafe path in archive: {}", path.display())),
            _ => {}
        }
    }
    let rel = parts.join("/");
    if rel.chars().any(char::is_control) {
        return Err("control character in archive path".into());
    }
    Ok(rel)
}

struct Contents {
    manifest: Manifest,
    files: BTreeSet<String>,
}

/// Read the whole archive without touching the system, so a bad one changes nothing.
fn inspect_all(path: &Path) -> Result<Contents, String> {
    let bad = |e: io::Error| format!("{}: {e}", path.display());
    let mut manifest = None;
    let mut files = BTreeSet::new();
    let mut links = Vec::new();
    for entry in open(path)?.entries().map_err(bad)? {
        let mut entry = entry.map_err(bad)?;
        let rel = relative(&entry.path().map_err(bad)?)?;
        let kind = entry.header().entry_type();
        if rel == MANIFEST {
            let mut text = String::new();
            entry.by_ref().take(64 * 1024).read_to_string(&mut text).map_err(bad)?;
            manifest = Some(parse_manifest(&text)?);
            continue;
        }
        match kind {
            EntryType::Directory => continue,
            EntryType::Regular | EntryType::Continuous => {}
            EntryType::Symlink => links.push(format!("{rel}/")),
            _ => return Err(format!("unsupported entry type in archive: {rel}")),
        }
        if rel.is_empty() || rel.starts_with(&format!("{REGISTRY_DIR}/")) {
            return Err(format!("package may not write to '{rel}'"));
        }
        if !files.insert(rel.clone()) {
            return Err(format!("duplicate file in archive: {rel}"));
        }
        // Read the data too: this finds a truncated archive before anything is installed.
        io::copy(&mut entry, &mut io::sink()).map_err(bad)?;
    }
    if let Some(f) = files.iter().find(|f| links.iter().any(|l| f.starts_with(l))) {
        return Err(format!("archive writes through its own symlink: {f}"));
    }
    Ok(Contents { manifest: manifest.ok_or("archive missing manifest.toml")?, files })
}

pub fn read_manifest(path: &Path) -> Result<Manifest, String> {
    Ok(inspect_all(path)?.manifest)
}

fn staged(path: &Path) -> PathBuf {
    let name = path.file_name().unwrap_or_default().to_string_lossy();
    path.with_file_name(format!(".{name}.molt-new"))
}

/// Install or replace a package. Files are staged next to their target and renamed
/// only when all of them are on disk.
pub fn install(
    root: &Path,
    archive: &Path,
    source: &str,
    channel: &str,
    expect: Option<(&str, &str)>,
) -> Result<Installed, String> {
    let Contents { manifest, files } = inspect_all(archive)?;
    if let Some((name, version)) = expect {
        if (manifest.name.as_str(), manifest.version.as_str()) != (name, version) {
            return Err(format!(
                "expected {name} {version}, but the package says {} {}",
                manifest.name, manifest.version
            ));
        }
    }
    let old = registry::files(root, &manifest.name)?;
    for f in &files {
        // Otherwise `molt remove` would later delete a file the package never owned.
        if !old.contains(f) && root.join(f).symlink_metadata().is_ok() {
            return Err(format!("/{f} already exists and does not belong to {}", manifest.name));
        }
    }

    let mut new_dirs: BTreeSet<String> = old.iter().filter(|f| f.ends_with('/')).cloned().collect();
    let staging = stage(root, archive, &mut new_dirs);
    let targets = match staging {
        Ok(targets) => targets,
        Err((done, e)) => {
            for path in done {
                let _ = fs::remove_file(staged(&path));
            }
            remove_dirs(root, new_dirs.iter().filter(|d| !old.contains(d)));
            return Err(e);
        }
    };

    let pkg = Installed { manifest, source: source.into(), channel: channel.into() };
    let owned: Vec<String> = files.iter().cloned().chain(new_dirs).collect();
    // Record ownership first: after a crash `molt remove` can still clean up.
    registry::write(root, &pkg, &owned)?;
    for path in targets {
        fs::rename(staged(&path), &path)
            .and_then(|()| registry::sync_parent(&path))
            .map_err(|e| format!("install {}: {e}", path.display()))?;
    }
    for f in old.iter().filter(|f| !owned.contains(f) && !f.ends_with('/')) {
        remove_file(&root.join(f))?;
    }
    Ok(pkg)
}

type Staging = Result<Vec<PathBuf>, (Vec<PathBuf>, String)>;

fn stage(root: &Path, archive: &Path, new_dirs: &mut BTreeSet<String>) -> Staging {
    let mut done: Vec<PathBuf> = Vec::new();
    let mut run = || -> Result<(), String> {
        for entry in open(archive)?.entries().map_err(|e| e.to_string())? {
            let mut entry = entry.map_err(|e| e.to_string())?;
            let rel = relative(&entry.path().map_err(|e| e.to_string())?)?;
            if rel == MANIFEST || entry.header().entry_type().is_dir() {
                continue;
            }
            let path = root.join(&rel);
            let fail = |e: io::Error| format!("install {}: {e}", path.display());
            let mut dir = PathBuf::new();
            for part in Path::new(&rel).parent().into_iter().flat_map(Path::components) {
                dir.push(part);
                match fs::create_dir(root.join(&dir)) {
                    Ok(()) => {
                        new_dirs.insert(format!("{}/", dir.display()));
                    }
                    Err(e) if e.kind() == ErrorKind::AlreadyExists => {}
                    Err(e) => return Err(fail(e)),
                }
            }
            let tmp = staged(&path);
            remove_file(&tmp)?;
            done.push(path.clone());
            if entry.header().entry_type().is_symlink() {
                let target = entry.link_name().map_err(fail)?.ok_or("symlink without target")?;
                symlink(&target, &tmp).map_err(fail)?;
            } else {
                let mut out = File::create(&tmp).map_err(fail)?;
                io::copy(&mut entry, &mut out).map_err(fail)?;
                set_mode(&out, entry.header().mode().unwrap_or(0o644)).map_err(fail)?;
                out.sync_all().map_err(fail)?;
            }
        }
        Ok(())
    };
    match run() {
        Ok(()) => Ok(done),
        Err(e) => Err((done, e)),
    }
}

#[cfg(unix)]
fn symlink(target: &Path, link: &Path) -> io::Result<()> {
    std::os::unix::fs::symlink(target, link)
}

#[cfg(not(unix))]
fn symlink(_: &Path, _: &Path) -> io::Result<()> {
    Err(ErrorKind::Unsupported.into())
}

/// Permission bits only: a package cannot bring setuid files.
#[cfg(unix)]
fn set_mode(file: &File, mode: u32) -> io::Result<()> {
    use std::os::unix::fs::PermissionsExt;
    file.set_permissions(fs::Permissions::from_mode(mode & 0o777))
}

#[cfg(not(unix))]
fn set_mode(_: &File, _: u32) -> io::Result<()> {
    Ok(())
}

fn remove_file(path: &Path) -> Result<(), String> {
    match fs::remove_file(path) {
        Err(e) if e.kind() != ErrorKind::NotFound => Err(format!("remove {}: {e}", path.display())),
        _ => Ok(()),
    }
}

/// Deepest first; a directory that still holds other files stays.
fn remove_dirs<'a>(root: &Path, dirs: impl DoubleEndedIterator<Item = &'a String>) {
    for d in dirs.rev() {
        let _ = fs::remove_dir(root.join(d));
    }
}

pub fn remove(root: &Path, name: &str) -> Result<Installed, String> {
    let pkg = registry::read(root, name)?.ok_or_else(|| format!("package '{name}' is not installed"))?;
    let owned = registry::files(root, name)?;
    for f in owned.iter().filter(|f| !f.ends_with('/')) {
        remove_file(&root.join(f))?;
    }
    let dirs: BTreeSet<&String> = owned.iter().filter(|f| f.ends_with('/')).collect();
    remove_dirs(root, dirs.into_iter());
    registry::forget(root, name)?;
    Ok(pkg)
}
