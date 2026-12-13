mod archive;
mod manifest;
mod registry;

use std::env;
use std::path::Path;
use std::process::ExitCode;

fn usage() {
    eprintln!(
        "\
molt — Chitin package manager (Phase 3 MVP, std-only)

Usage:
  molt help
  molt list
  molt add <package.molt>
  molt shed <name>
  molt update <package.molt>"
    );
}

fn main() -> ExitCode {
    let mut args = env::args().skip(1);
    let Some(cmd) = args.next() else {
        usage();
        return ExitCode::from(1);
    };

    match cmd.as_str() {
        "help" | "-h" | "--help" => {
            usage();
            ExitCode::SUCCESS
        }
        "list" => match registry::list_installed() {
            Ok(pkgs) => {
                if pkgs.is_empty() {
                    println!("(no packages installed)");
                } else {
                    for (name, ver) in pkgs {
                        println!("{name} {ver}");
                    }
                }
                ExitCode::SUCCESS
            }
            Err(e) => {
                eprintln!("{e}");
                ExitCode::from(1)
            }
        },
        "add" => {
            let Some(path) = args.next() else {
                eprintln!("molt: add: missing package path");
                return ExitCode::from(1);
            };
            let root = Path::new("/");
            match archive::install_molt_package(Path::new(&path), root) {
                Ok(manifest) => {
                    if let Err(e) = registry::write_installed(&manifest) {
                        eprintln!("{e}");
                        return ExitCode::from(1);
                    }
                    println!("molt: installed {} {}", manifest.name, manifest.version);
                    ExitCode::SUCCESS
                }
                Err(e) => {
                    eprintln!("{e}");
                    ExitCode::from(1)
                }
            }
        }
        "shed" => {
            let Some(name) = args.next() else {
                eprintln!("molt: shed: missing package name");
                return ExitCode::from(1);
            };
            match registry::remove_installed(&name) {
                Ok(()) => {
                    println!("molt: removed '{name}' from registry (files not purged in MVP)");
                    ExitCode::SUCCESS
                }
                Err(e) => {
                    eprintln!("{e}");
                    ExitCode::from(1)
                }
            }
        }
        "update" => {
            let Some(path) = args.next() else {
                eprintln!("molt: update: missing package path");
                return ExitCode::from(1);
            };
            match archive::install_molt_package(Path::new(&path), Path::new("/")) {
                Ok(manifest) => {
                    if let Err(e) = registry::write_installed(&manifest) {
                        eprintln!("{e}");
                        return ExitCode::from(1);
                    }
                    println!("molt: updated {} {}", manifest.name, manifest.version);
                    ExitCode::SUCCESS
                }
                Err(e) => {
                    eprintln!("{e}");
                    ExitCode::from(1)
                }
            }
        }
        _ => {
            eprintln!("molt: unknown command '{cmd}'");
            usage();
            ExitCode::from(1)
        }
    }
}