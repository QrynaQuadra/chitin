use std::io::{self, Write};

const PROMPT: &str = "chitin> ";

fn clear_screen() {
    // Works on Linux console and most modern terminals (including Windows).
    print!("\x1b[2J\x1b[H");
    let _ = io::stdout().flush();
}

fn print_banner() {
    println!("Chitin shell — type 'help' for builtins, 'exit' to quit.");
}

fn print_help() {
    println!(
        "\
Built-in commands:
  help          Show this message
  echo [text…]  Print arguments
  clear         Clear the screen
  exit          Leave the shell"
    );
}

fn run_line(line: &str) -> bool {
    let line = line.trim();
    if line.is_empty() {
        return true;
    }

    let mut parts = line.split_whitespace();
    let cmd = parts.next().unwrap();
    let args: Vec<&str> = parts.collect();

    match cmd {
        "exit" | "quit" => return false,
        "help" => print_help(),
        "echo" => println!("{}", args.join(" ")),
        "clear" => clear_screen(),
        _ => eprintln!("chitin: unknown command '{cmd}'. Type 'help' for builtins."),
    }

    true
}

fn main() {
    print_banner();

    loop {
        print!("{PROMPT}");
        let _ = io::stdout().flush();

        let mut line = String::new();
        match io::stdin().read_line(&mut line) {
            Ok(0) => break,
            Ok(_) => {
                if !run_line(&line) {
                    break;
                }
            }
            Err(e) => {
                eprintln!("chitin: read error: {e}");
                break;
            }
        }
    }
}