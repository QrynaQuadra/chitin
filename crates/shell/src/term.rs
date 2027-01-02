//! Terminal of the interactive shell: line input, foreground jobs and Ctrl-C.

use std::io::{self, Write};
use std::os::fd::{AsFd, AsRawFd, BorrowedFd, OwnedFd};
use std::os::unix::process::CommandExt;
use std::process::Command;
use std::sync::atomic::{AtomicBool, Ordering};

use rustix::process::{getpgrp, Pid, Signal};
use rustix::termios::{
    tcgetattr, tcgetpgrp, tcgetwinsize, tcsetattr, tcsetpgrp, InputModes, LocalModes,
    OptionalActions, SpecialCodeIndex, Termios,
};

use tools::keys::{read_key, Key};

use crate::edit::Editor;

static INTERRUPTED: AtomicBool = AtomicBool::new(false);

// rustix offers this only in its experimental `runtime` module, and std links libc anyway.
unsafe extern "C" {
    fn signal(signum: i32, handler: usize) -> usize;
}
const SIG_DFL: usize = 0;
const SIG_IGN: usize = 1;

extern "C" fn on_interrupt(_: i32) {
    INTERRUPTED.store(true, Ordering::Relaxed);
}

/// True once after Ctrl-C.
pub fn interrupted() -> bool {
    INTERRUPTED.swap(false, Ordering::Relaxed)
}

pub enum Input {
    Line(String),
    /// Ctrl-C: forget what was typed.
    Cancel,
    Eof,
}

pub struct Terminal {
    tty: OwnedFd,
    /// Settings found at start, put back on exit.
    original: Termios,
    /// Settings for commands.
    cooked: Termios,
    /// Our process group; None when this is not our controlling terminal.
    group: Option<Pid>,
}

impl Terminal {
    /// None when stdin is not a terminal.
    pub fn open() -> Option<Terminal> {
        let tty = io::stdin().as_fd().try_clone_to_owned().ok()?;
        let original = tcgetattr(&tty).ok()?;
        let mut cooked = original.clone();
        // No job control yet: a stopped command could not be continued.
        cooked.special_codes[SpecialCodeIndex::VSUSP] = 0;
        let group = tcgetpgrp(&tty).ok().filter(|g| *g == getpgrp());
        if group.is_some() {
            // Handlers fall back to the default in commands; the ignored one is reset in `prepare`.
            unsafe {
                signal(Signal::INT.as_raw(), on_interrupt as *const () as usize);
                signal(Signal::QUIT.as_raw(), on_interrupt as *const () as usize);
                signal(Signal::TTOU.as_raw(), SIG_IGN);
            }
        }
        let terminal = Terminal { tty, original, cooked, group };
        terminal.reclaim();
        Some(terminal)
    }

    /// Run `cmd` in the foreground in process group `job` (None starts a new one), so that
    /// Ctrl-C reaches the whole pipeline but not the shell.
    pub fn prepare(&self, cmd: &mut Command, job: Option<u32>) {
        if self.group.is_none() {
            return;
        }
        cmd.process_group(job.map_or(0, |pid| pid as i32));
        let tty = self.tty.as_raw_fd();
        // The child itself takes the terminal, so it cannot read before it owns it.
        // Only async-signal-safe system calls happen here.
        unsafe {
            cmd.pre_exec(move || {
                let _ = tcsetpgrp(BorrowedFd::borrow_raw(tty), getpgrp());
                signal(Signal::TTOU.as_raw(), SIG_DFL);
                Ok(())
            });
        }
    }

    /// Take the terminal back after a command, also from one that died in raw mode.
    pub fn reclaim(&self) {
        if let Some(group) = self.group {
            let _ = tcsetpgrp(&self.tty, group);
        }
        let _ = tcsetattr(&self.tty, OptionalActions::Now, &self.cooked);
    }

    pub fn read_line(&self, prompt: &str, history: &[String]) -> io::Result<Input> {
        let mut raw = self.cooked.clone();
        raw.local_modes -= LocalModes::ICANON | LocalModes::ECHO | LocalModes::ISIG | LocalModes::IEXTEN;
        raw.input_modes -= InputModes::IXON;
        tcsetattr(&self.tty, OptionalActions::Now, &raw)?;
        let result = self.edit(prompt, history);
        tcsetattr(&self.tty, OptionalActions::Now, &self.cooked)?;
        result
    }

    fn edit(&self, prompt: &str, history: &[String]) -> io::Result<Input> {
        let mut out = io::stdout();
        let mut editor = Editor::new(history);
        write!(out, "{prompt}")?;
        out.flush()?;
        // One byte at a time: what follows the line belongs to the command.
        let mut next = || -> io::Result<Option<u8>> {
            let mut byte = [0u8];
            loop {
                match rustix::io::read(&self.tty, &mut byte) {
                    Ok(n) => return Ok((n == 1).then_some(byte[0])),
                    Err(rustix::io::Errno::INTR) => {}
                    Err(e) => return Err(e.into()),
                }
            }
        };
        loop {
            let key = read_key(&mut next)?;
            // Serial consoles report 0 columns.
            let columns = tcgetwinsize(&self.tty).map_or(0, |w| w.ws_col);
            let columns = if columns == 0 { 80 } else { columns.into() };
            let room = usize::saturating_sub(columns, prompt.len() + 1).max(1);
            match key {
                Key::Enter => {
                    writeln!(out)?;
                    return Ok(Input::Line(editor.line()));
                }
                Key::Ctrl('c') => {
                    writeln!(out, "^C")?;
                    return Ok(Input::Cancel);
                }
                // Also in the middle of a line when the terminal itself is gone.
                Key::Eof => return Ok(Input::Eof),
                Key::Ctrl('d') if editor.is_empty() => {
                    writeln!(out)?;
                    return Ok(Input::Eof);
                }
                Key::Ctrl('d') => {
                    editor.apply(&Key::Delete);
                }
                Key::Ctrl('l') => write!(out, "\x1b[2J\x1b[H{prompt}")?,
                Key::Char(c) => {
                    if editor.apply(&Key::Char(c)) && editor.fits(room) {
                        write!(out, "{c}")?;
                        out.flush()?;
                        continue;
                    }
                }
                _ => {
                    editor.apply(&key);
                }
            }
            let (text, column) = editor.view(room);
            let start = prompt.len();
            write!(out, "\r\x1b[{start}C{text}\x1b[K\r\x1b[{}C", start + column)?;
            out.flush()?;
        }
    }
}

impl Drop for Terminal {
    fn drop(&mut self) {
        let _ = tcsetattr(&self.tty, OptionalActions::Now, &self.original);
    }
}
