use std::env;
use std::io::{self, Write};
use std::path::Path;

pub fn print_help() {
    println!(
        "\
Built-in commands:
  help          Show this message
  echo [text…]  Print arguments
  clear         Clear the screen
  cd [dir]      Change working directory
  pwd           Print working directory
  exit          Leave the shell

Object shell (Phase 3.5):
  filter        Filter object stream (use after ls in a pipeline)
  show          Print filtered listing (path, size, name)
  open [n]      Print path for $last index n (1-based)
  pick n …      Select indices from $last for later commands

External commands run from PATH (/bin). Pipes and > >> redirection supported.
North-star: ls | filter size > 1024 | show"
    );
}

pub fn clear_screen() {
    print!("\x1b[2J\x1b[H");
    let _ = io::stdout().flush();
}

pub enum BuiltinResult {
    Continue,
    Exit,
}

pub fn run_builtin(cmd: &str, args: &[String]) -> Result<Option<BuiltinResult>, String> {
    match cmd {
        "exit" | "quit" => Ok(Some(BuiltinResult::Exit)),
        "help" => {
            print_help();
            Ok(Some(BuiltinResult::Continue))
        }
        "echo" => {
            println!("{}", args.join(" "));
            Ok(Some(BuiltinResult::Continue))
        }
        "clear" => {
            clear_screen();
            Ok(Some(BuiltinResult::Continue))
        }
        "pwd" => {
            match env::current_dir() {
                Ok(p) => println!("{}", p.display()),
                Err(e) => return Err(format!("chitin: pwd: {e}")),
            }
            Ok(Some(BuiltinResult::Continue))
        }
        "cd" => {
            let home = env::var("HOME").unwrap_or_else(|_| "/".to_string());
            let target = args.first().map(String::as_str).unwrap_or(home.as_str());
            let path = Path::new(target);
            env::set_current_dir(path)
                .map_err(|e| format!("chitin: cd: {}: {e}", path.display()))?;
            Ok(Some(BuiltinResult::Continue))
        }
        _ => Ok(None),
    }
}