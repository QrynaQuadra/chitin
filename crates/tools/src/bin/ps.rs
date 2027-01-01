use std::env;
use std::fs;
use std::path::Path;

use tools::ir::escape_json;

struct Process {
    pid: u32,
    parent: u32,
    name: String,
    state: String,
    /// Resident memory in bytes.
    memory: u64,
    command: String,
    kernel: bool,
}

/// None when the process ended meanwhile.
fn read(pid: u32) -> Option<Process> {
    let dir = Path::new("/proc").join(pid.to_string());
    let status = fs::read(dir.join("status")).ok()?;
    let status = String::from_utf8_lossy(&status);
    let field = |key: &str| {
        let line = status.lines().find_map(|l| l.strip_prefix(key)?.strip_prefix(':'));
        line.unwrap_or("").trim()
    };
    let name = field("Name").to_string();
    // "S (sleeping)"
    let state = field("State").split_once('(').map_or("", |(_, s)| s.trim_end_matches(')'));
    let cmdline = fs::read(dir.join("cmdline")).ok()?;
    let cmdline = String::from_utf8_lossy(&cmdline);
    let args: Vec<&str> = cmdline.split('\0').filter(|a| !a.is_empty()).collect();
    let no_command = args.is_empty();
    Some(Process {
        pid,
        parent: field("PPid").parse().unwrap_or(0),
        state: state.to_string(),
        memory: field("VmRSS").split(' ').next().unwrap_or("").parse().unwrap_or(0) * 1024,
        command: if no_command { format!("[{name}]") } else { args.join(" ") },
        kernel: no_command && state != "zombie",
        name,
    })
}

fn main() {
    let mut all = false;
    let mut chitin = false;
    for arg in env::args().skip(1) {
        match arg.as_str() {
            "-a" => all = true,
            "--chitin" => chitin = true,
            _ => {
                let _ = tools::err("ps", "usage: ps [-a]   (-a adds kernel threads)");
                std::process::exit(1);
            }
        }
    }
    let entries = match fs::read_dir("/proc") {
        Ok(entries) => entries,
        Err(e) => {
            let _ = tools::err_path("ps", "/proc".as_ref(), e);
            std::process::exit(1);
        }
    };
    let mut pids: Vec<u32> = entries
        .filter_map(|e| e.ok()?.file_name().to_str()?.parse().ok())
        // ps itself is gone before anybody can use its entry.
        .filter(|pid| *pid != std::process::id())
        .collect();
    pids.sort_unstable();
    for p in pids.into_iter().filter_map(read).filter(|p| all || !p.kernel) {
        if chitin {
            tools::print_line(format!(
                r#"{{"kind":"process","fields":{{"pid":{},"parent":{},"name":"{}","state":"{}","memory":{},"command":"{}"}},"children":[]}}"#,
                p.pid, p.parent, escape_json(&p.name), escape_json(&p.state), p.memory, escape_json(&p.command)
            ));
        } else {
            tools::print_line(format!("{:>7} {:<10} {:>10} {}", p.pid, p.state, p.memory, p.command));
        }
    }
}
