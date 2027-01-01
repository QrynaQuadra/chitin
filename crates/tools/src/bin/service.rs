use std::env;
use tools::ir::escape_json;

const USAGE: &str = "usage: service list | service start|stop|restart name…";
const SOCKET: &str = "/run/chitin/init.sock";

/// Send one request to init and return the result lines.
#[cfg(unix)]
fn ask(request: &str) -> Result<Vec<String>, String> {
    use std::io::{Read, Write};
    use std::os::unix::net::UnixStream;

    let talk = || -> std::io::Result<String> {
        let mut stream = UnixStream::connect(SOCKET)?;
        stream.write_all(format!("{request}\n").as_bytes())?;
        let mut reply = String::new();
        stream.read_to_string(&mut reply)?;
        Ok(reply)
    };
    let reply = talk().map_err(|e| format!("{SOCKET}: {e}"))?;
    let mut lines = reply.lines();
    match lines.next() {
        Some("ok") => Ok(lines.map(String::from).collect()),
        Some(error) => Err(error.strip_prefix("error ").unwrap_or(error).to_string()),
        None => Err("init gave no answer".into()),
    }
}

#[cfg(not(unix))]
fn ask(_: &str) -> Result<Vec<String>, String> {
    Err(format!("{SOCKET}: not available on this system"))
}

fn print(row: &str, chitin: bool) {
    let fields: Vec<&str> = row.splitn(5, '\t').collect();
    let &[name, state, pid, restarts, command] = &fields[..] else {
        return;
    };
    if chitin {
        tools::print_line(format!(
            r#"{{"kind":"service","fields":{{"ref":"service:{name}","name":"{name}","state":"{state}","pid":{pid},"restarts":{restarts},"command":"{}"}},"children":[]}}"#,
            escape_json(command)
        ));
    } else {
        tools::print_line(format!("{name:<16} {state:<10} {pid:>7} {command}"));
    }
}

fn act(action: &str, name: &str) -> Result<Vec<String>, String> {
    // Objects from `service list` arrive as references.
    let name = name.strip_prefix("service:").unwrap_or(name);
    if name.is_empty() || name.contains(char::is_whitespace) {
        return Err(format!("invalid service name '{}'", name.escape_default()));
    }
    if action == "restart" {
        ask(&format!("stop {name}"))?;
        return ask(&format!("start {name}"));
    }
    ask(&format!("{action} {name}"))
}

fn main() {
    let args: Vec<String> = env::args().skip(1).collect();
    let args: Vec<&str> = args.iter().map(String::as_str).collect();
    let (results, chitin) = match args[..] {
        ["list"] => (vec![ask("list")], false),
        ["list", "--chitin"] => (vec![ask("list")], true),
        [action @ ("start" | "stop" | "restart"), ref names @ ..] if !names.is_empty() => {
            (names.iter().map(|name| act(action, name)).collect(), false)
        }
        _ => (vec![Err(USAGE.to_string())], false),
    };
    let mut code = 0;
    for result in results {
        match result {
            Ok(rows) => rows.iter().for_each(|row| print(row, chitin)),
            Err(e) => {
                let _ = tools::err("service", &e);
                code = 1;
            }
        }
    }
    std::process::exit(code);
}
