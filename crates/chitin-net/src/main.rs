mod config;
mod linux;

use std::env;
use std::process::ExitCode;

const CONFIG: &str = "/etc/chitin/network.toml";

fn usage() {
    eprintln!(
        "\
chitin-net — static interface setup (Phase 3)

Usage:
  chitin-net help
  chitin-net apply    Read {CONFIG} and configure loopback + ethernet"
    );
}

fn apply() -> Result<(), String> {
    let cfg = config::load(CONFIG)?;
    linux::set_ipv4(&cfg.loopback_if, "127.0.0.1", "255.0.0.0", false)?;
    println!("[ OK ] {} up 127.0.0.1", cfg.loopback_if);
    if !cfg.ethernet_if.is_empty() && !cfg.address.is_empty() {
        let mask = if cfg.netmask.is_empty() {
            "255.255.255.0"
        } else {
            &cfg.netmask
        };
        // MVP: address + IFF_UP; kernel assigns classful netmask for common QEMU IPs.
        match linux::set_ipv4(&cfg.ethernet_if, &cfg.address, mask, false) {
            Ok(()) => println!("[ OK ] {} up {}", cfg.ethernet_if, cfg.address),
            Err(e) => {
                eprintln!("[ WARN ] {e} (interface may appear later in QEMU)");
            }
        }
    }
    Ok(())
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
        "apply" => match apply() {
            Ok(()) => ExitCode::SUCCESS,
            Err(e) => {
                eprintln!("{e}");
                ExitCode::from(1)
            }
        },
        _ => {
            eprintln!("chitin-net: unknown command '{cmd}'");
            usage();
            ExitCode::from(1)
        }
    }
}