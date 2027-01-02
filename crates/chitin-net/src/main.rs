mod config;
mod dhcp;
mod linux;

use std::env;
use std::process::ExitCode;

const CONFIG: &str = "/etc/chitin/network.toml";

fn usage() {
    eprintln!(
        "\
chitin-net — network interface setup

Usage:
  chitin-net help
  chitin-net apply    Set up loopback, and the static address of {CONFIG}
  chitin-net dhcp     With address = \"dhcp\": get an address and keep it (a service)"
    );
}

fn apply() -> Result<(), String> {
    let cfg = config::load(CONFIG)?;
    linux::set_ipv4(&cfg.loopback_if, "127.0.0.1", "255.0.0.0")?;
    println!("[ OK ] {} up 127.0.0.1", cfg.loopback_if);
    if cfg.address == "dhcp" {
        println!("[ INFO ] {} gets its address by DHCP", cfg.ethernet_if);
    } else if !cfg.ethernet_if.is_empty() && !cfg.address.is_empty() {
        let mask = if cfg.netmask.is_empty() {
            "255.255.255.0"
        } else {
            &cfg.netmask
        };
        match linux::set_ipv4(&cfg.ethernet_if, &cfg.address, mask) {
            Ok(()) => {
                println!("[ OK ] {} up {}", cfg.ethernet_if, cfg.address);
                if !cfg.gateway.is_empty() {
                    linux::add_default_route(&cfg.gateway)?;
                    println!("[ OK ] default route via {}", cfg.gateway);
                }
            }
            Err(e) => {
                eprintln!("[ WARN ] {e} (interface may appear later in QEMU)");
            }
        }
    }
    Ok(())
}

fn dhcp() -> Result<(), String> {
    let cfg = config::load(CONFIG)?;
    if cfg.address != "dhcp" {
        println!("{CONFIG} sets a static address; nothing to do");
        return Ok(());
    }
    dhcp::run(&cfg.ethernet_if)
}

fn finish(result: Result<(), String>) -> ExitCode {
    match result {
        Ok(()) => ExitCode::SUCCESS,
        Err(e) => {
            eprintln!("{e}");
            ExitCode::from(1)
        }
    }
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
        "apply" => finish(apply()),
        "dhcp" => finish(dhcp()),
        _ => {
            eprintln!("chitin-net: unknown command '{cmd}'");
            usage();
            ExitCode::from(1)
        }
    }
}