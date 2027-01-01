mod archive;
mod manifest;
mod picker;
mod registry;
mod remote;
#[cfg(test)]
mod tests;

use std::env;
use std::path::Path;
use std::process::ExitCode;

use remote::{cached_index, Package, Repo, Version};

const USAGE: &str = "\
molt — Chitin package manager

Usage:
  molt sync                     Refresh the package index
  molt list                     Installed and available packages
  molt inspect <pkg|file.molt>  Show versions and metadata
  molt install <pkg>            Choose a version and install it
  molt install -a <pkg>         Install the default version (--auto)
  molt install <file.molt>      Install a local package
  molt upgrade [pkg]            Move remote packages to their default version
  molt remove <pkg>             Delete a package and its files
  molt help

Aliases: add = install, shed = remove, update = upgrade";

fn main() -> ExitCode {
    let args: Vec<String> = env::args().skip(1).collect();
    let args: Vec<&str> = args.iter().map(String::as_str).collect();
    match run(Path::new("/"), &args) {
        Ok(()) => ExitCode::SUCCESS,
        Err(e) => {
            eprintln!("molt: {e}");
            ExitCode::from(1)
        }
    }
}

fn is_file(arg: &str) -> bool {
    arg.ends_with(".molt") || arg.contains('/')
}

fn run(root: &Path, args: &[&str]) -> Result<(), String> {
    match args {
        ["help" | "-h" | "--help"] => {
            println!("{USAGE}");
            Ok(())
        }
        ["sync"] => {
            let packages = Repo::open(root)?.sync()?;
            println!("molt: index has {} package(s)", packages.len());
            Ok(())
        }
        ["list"] => list(root, false),
        ["list", "--chitin"] => list(root, true),
        ["inspect", pkg] => inspect(root, pkg),
        // `update <file>` is the Phase 3 form.
        ["install" | "add" | "upgrade" | "update", file] if is_file(file) => {
            let pkg = archive::install(root, Path::new(file), "local", "", None)?;
            println!("molt: installed {} {}", pkg.manifest.name, pkg.manifest.version);
            Ok(())
        }
        ["install" | "add", "-a" | "--auto", name] | ["install" | "add", name, "-a" | "--auto"] => {
            let pkg = find(root, name)?;
            install_remote(root, &pkg, pkg.default_version())
        }
        ["install" | "add", name] if !name.starts_with('-') => {
            let pkg = find(root, name)?;
            match picker::pick(&pkg)? {
                Some(version) => install_remote(root, &pkg, version),
                None => Err("cancelled".into()),
            }
        }
        ["upgrade" | "update"] => upgrade(root, None),
        ["upgrade" | "update", name] => upgrade(root, Some(name)),
        ["remove" | "shed", name] => {
            let pkg = archive::remove(root, name)?;
            println!("molt: removed {} {}", pkg.manifest.name, pkg.manifest.version);
            Ok(())
        }
        [] => Err(format!("missing command\n{USAGE}")),
        _ => Err(format!("cannot run 'molt {}'\n{USAGE}", args.join(" "))),
    }
}

fn find(root: &Path, name: &str) -> Result<Package, String> {
    let index = cached_index(root)?;
    if index.is_empty() {
        return Err("no package index; run 'molt sync' first".into());
    }
    index
        .into_iter()
        .find(|p| p.name == name)
        .ok_or_else(|| format!("package '{name}' is not in the index"))
}

fn install_remote(root: &Path, pkg: &Package, v: &Version) -> Result<(), String> {
    println!("molt: installing {} {} ({})", pkg.name, v.version, v.channel);
    let path = Repo::open(root)?.fetch(&pkg.name, v)?;
    archive::install(root, &path, "remote", &v.channel, Some((&pkg.name, &v.version))).inspect_err(|_| {
        // Do not keep a package that may be damaged; the next try downloads it again.
        let _ = std::fs::remove_file(&path);
    })?;
    println!("molt: installed {} {}", pkg.name, v.version);
    Ok(())
}

fn upgrade(root: &Path, only: Option<&str>) -> Result<(), String> {
    if let Some(name) = only {
        if registry::read(root, name)?.is_none() {
            return Err(format!("package '{name}' is not installed"));
        }
    }
    let index = cached_index(root)?;
    let mut count = 0;
    for installed in registry::list(root)? {
        let name = &installed.manifest.name;
        if only.is_some_and(|o| o != name) || installed.source != "remote" {
            continue;
        }
        let Some(pkg) = index.iter().find(|p| &p.name == name) else {
            continue;
        };
        if pkg.default != installed.manifest.version {
            install_remote(root, pkg, pkg.default_version())?;
            count += 1;
        }
    }
    println!("molt: {count} package(s) upgraded");
    Ok(())
}

fn list(root: &Path, chitin: bool) -> Result<(), String> {
    let installed = registry::list(root)?;
    let mut rows: Vec<(String, String, String, String)> = installed
        .into_iter()
        .map(|p| (p.manifest.name, p.manifest.version, p.source, p.channel))
        .collect();
    for p in cached_index(root)? {
        if !rows.iter().any(|(name, ..)| *name == p.name) {
            let channel = p.default_version().channel.clone();
            rows.push((p.name, p.default, "available".into(), channel));
        }
    }
    if rows.is_empty() && !chitin {
        println!("(no packages installed)");
    }
    for (name, version, source, channel) in rows {
        if chitin {
            let fields = serde_json::json!({
                "name": name, "version": version, "source": source, "channel": channel
            });
            println!("{}", serde_json::json!({"kind": "package", "fields": fields, "children": []}));
        } else if source == "available" {
            println!("{name} {version} (available)");
        } else {
            println!("{name} {version}");
        }
    }
    Ok(())
}

fn inspect(root: &Path, arg: &str) -> Result<(), String> {
    if is_file(arg) {
        let m = archive::read_manifest(Path::new(arg))?;
        println!("name: {}\nversion: {}\ndescription: {}", m.name, m.version, m.description);
        return Ok(());
    }
    let installed = registry::read(root, arg)?;
    let remote = cached_index(root)?.into_iter().find(|p| p.name == arg);
    if installed.is_none() && remote.is_none() {
        return Err(format!("package '{arg}' is neither installed nor in the index"));
    }
    println!("name: {arg}");
    if let Some(p) = installed {
        let channel = if p.channel.is_empty() { String::new() } else { format!(", {}", p.channel) };
        println!("installed: {} ({}{channel})", p.manifest.version, p.source);
        println!("description: {}", p.manifest.description);
        for f in registry::files(root, arg)?.iter().filter(|f| !f.ends_with('/')) {
            println!("file: /{f}");
        }
    }
    for v in remote.iter().flat_map(|p| &p.versions) {
        let default = if remote.as_ref().is_some_and(|p| p.default == v.version) { ", default" } else { "" };
        println!("available: {} ({}{default})", v.version, v.channel);
    }
    Ok(())
}
