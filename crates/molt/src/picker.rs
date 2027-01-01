//! Version picker of `molt install <pkg>` (SPEC §10.6).

use std::io::{self, IsTerminal, Write};

use crossterm::cursor::MoveUp;
use crossterm::event::{read, Event, KeyCode, KeyEventKind, KeyModifiers};
use crossterm::terminal::{disable_raw_mode, enable_raw_mode, Clear, ClearType};
use crossterm::queue;

use crate::remote::{Package, Version};

/// Restores the terminal on every way out.
struct RawMode;

impl Drop for RawMode {
    fn drop(&mut self) {
        let _ = disable_raw_mode();
    }
}

pub fn lines(pkg: &Package, selected: usize) -> Vec<String> {
    let mut out = vec![format!("  <<  {}  >>", pkg.name), String::new()];
    for (i, v) in pkg.versions.iter().enumerate() {
        let mark = if i == selected { '>' } else { ' ' };
        out.push(format!("{mark} {:<14} ({})", v.version, v.channel));
    }
    out.push(String::new());
    out.push("Up/Down to move, Enter to install, Esc to cancel".into());
    out
}

/// None when the user cancels.
pub fn pick(pkg: &Package) -> Result<Option<&Version>, String> {
    if !io::stdin().is_terminal() || !io::stdout().is_terminal() {
        return Err(format!("no terminal for the version picker; use: molt install -a {}", pkg.name));
    }
    let fail = |e: io::Error| format!("terminal: {e}");
    let mut selected = pkg.versions.iter().position(|v| v.version == pkg.default).unwrap_or(0);
    let mut out = io::stdout();
    enable_raw_mode().map_err(fail)?;
    let _raw = RawMode;
    loop {
        let view = lines(pkg, selected);
        for line in &view {
            queue!(out, Clear(ClearType::CurrentLine)).map_err(fail)?;
            write!(out, "{line}\r\n").map_err(fail)?;
        }
        out.flush().map_err(fail)?;
        let Event::Key(key) = read().map_err(fail)? else {
            queue!(out, MoveUp(view.len() as u16)).map_err(fail)?;
            continue;
        };
        if key.kind != KeyEventKind::Release {
            match key.code {
                KeyCode::Up | KeyCode::Char('k') => selected = selected.saturating_sub(1),
                KeyCode::Down | KeyCode::Char('j') => {
                    selected = (selected + 1).min(pkg.versions.len() - 1);
                }
                KeyCode::Enter => return Ok(Some(&pkg.versions[selected])),
                KeyCode::Esc | KeyCode::Char('q') => return Ok(None),
                KeyCode::Char('c') if key.modifiers.contains(KeyModifiers::CONTROL) => return Ok(None),
                _ => {}
            }
        }
        queue!(out, MoveUp(view.len() as u16)).map_err(fail)?;
    }
}
