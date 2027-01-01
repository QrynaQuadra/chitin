use std::env;

/// Linux x86_64 numbers.
const SIGNALS: [(&str, i32); 9] = [
    ("HUP", 1),
    ("INT", 2),
    ("QUIT", 3),
    ("KILL", 9),
    ("USR1", 10),
    ("USR2", 12),
    ("TERM", 15),
    ("CONT", 18),
    ("STOP", 19),
];

fn parse_signal(text: &str) -> Option<i32> {
    let name = text.to_uppercase();
    let name = name.strip_prefix("SIG").unwrap_or(&name);
    SIGNALS
        .iter()
        .find(|(known, number)| *known == name || number.to_string() == name)
        .map(|(_, number)| *number)
}

fn main() {
    let mut args: Vec<String> = env::args().skip(1).collect();
    let mut signal = 15;
    if let Some(text) = args.first().and_then(|a| a.strip_prefix('-')) {
        let Some(number) = parse_signal(text) else {
            let _ = tools::err("kill", &format!("unknown signal '{text}'"));
            std::process::exit(1);
        };
        signal = number;
        args.remove(0);
    }
    if args.is_empty() {
        let _ = tools::err("kill", "usage: kill [-TERM|-KILL|-INT|…] pid…");
        std::process::exit(1);
    }
    let mut code = 0;
    for arg in args {
        let result = match arg.parse() {
            Ok(pid) if pid > 0 => tools::send_signal(pid, signal).map_err(|e| e.to_string()),
            _ => Err("not a process id".into()),
        };
        if let Err(e) = result {
            let _ = tools::err("kill", &format!("{arg}: {e}"));
            code = 1;
        }
    }
    std::process::exit(code);
}
