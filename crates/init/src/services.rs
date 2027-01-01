use std::process::Command;

const SERVICES: &str = "/etc/chitin/services.toml";

pub fn run_boot_services() {
    let Ok(text) = std::fs::read_to_string(SERVICES) else {
        return;
    };
    let mut in_oneshot = false;
    let mut cmd_parts: Vec<String> = Vec::new();

    for line in text.lines() {
        let line = line.split('#').next().unwrap_or("").trim();
        if line.is_empty() {
            continue;
        }
        if line == "[[oneshot]]" {
            if in_oneshot && !cmd_parts.is_empty() {
                run_command(&cmd_parts);
                cmd_parts.clear();
            }
            in_oneshot = true;
            continue;
        }
        if in_oneshot {
            if let Some((key, val)) = line.split_once('=') {
                if key.trim() == "command" {
                    let val = val.trim().trim_matches('"');
                    cmd_parts = shell_split(val);
                }
            }
        }
    }
    if in_oneshot && !cmd_parts.is_empty() {
        run_command(&cmd_parts);
    }
}

fn run_command(parts: &[String]) {
    if parts.is_empty() {
        return;
    }
    println!("[ INFO ] Service: {}", parts.join(" "));
    match Command::new(&parts[0]).args(&parts[1..]).spawn().and_then(crate::supervise) {
        Ok(s) if s.success() => println!("[ OK ] Service finished"),
        Ok(s) => eprintln!("[ WARN ] Service exit: {s}"),
        Err(e) => eprintln!("[ WARN ] Service failed: {e}"),
    }
}

fn shell_split(s: &str) -> Vec<String> {
    s.split_whitespace().map(String::from).collect()
}