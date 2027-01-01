mod builtins;
mod exec;
mod ir;
mod object;
mod parse;
mod session;

use std::io::{self, Write};

use parse::parse_pipeline;

const PROMPT: &str = "chitin> ";

fn print_banner() {
    println!("Chitin shell — type 'help' for builtins, 'exit' to quit.");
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
                match parse_pipeline(&line) {
                    Ok(commands) => {
                        if commands.is_empty() {
                            continue;
                        }
                        if commands.len() == 1 && commands[0].words[0] == "exit" {
                            break;
                        }
                        if commands.len() == 1 && commands[0].words[0] == "quit" {
                            break;
                        }
                        let _ = exec::run_pipeline(&commands);
                    }
                    Err(e) => eprintln!("{e}"),
                }
            }
            Err(e) => {
                eprintln!("chitin: read error: {e}");
                break;
            }
        }
    }
}