//! Small full-screen text editor: `edit file`.

use std::path::Path;

use tools::keys::Key;

const TAB: usize = 4;

/// The text and the cursor, without any terminal access.
struct Buffer {
    lines: Vec<Vec<char>>,
    row: usize,
    /// May lie behind the end of the line after Up and Down; `column` gives the real place.
    col: usize,
    /// First visible row and screen column.
    top: usize,
    left: usize,
    changed: bool,
    /// Lines taken out with Ctrl-K, for Ctrl-U.
    cut: Vec<Vec<char>>,
    /// The last key was Ctrl-K too, so the next line joins the others.
    cutting: bool,
}

impl Buffer {
    fn new(text: &str) -> Buffer {
        Buffer {
            lines: text.split('\n').map(|l| l.chars().collect()).collect(),
            row: 0,
            col: 0,
            top: 0,
            left: 0,
            changed: false,
            cut: Vec::new(),
            cutting: false,
        }
    }

    fn text(&self) -> String {
        let lines: Vec<String> = self.lines.iter().map(|l| l.iter().collect()).collect();
        lines.join("\n")
    }

    fn column(&self) -> usize {
        self.col.min(self.lines[self.row].len())
    }

    fn insert(&mut self, c: char) {
        let col = self.column();
        self.lines[self.row].insert(col, c);
        self.col = col + 1;
        self.changed = true;
    }

    /// Remove the character before the cursor, or join with the line above.
    fn backspace(&mut self) {
        let col = self.column();
        if col > 0 {
            self.lines[self.row].remove(col - 1);
            self.col = col - 1;
        } else if self.row > 0 {
            let line = self.lines.remove(self.row);
            self.row -= 1;
            self.col = self.lines[self.row].len();
            self.lines[self.row].extend(line);
        } else {
            return;
        }
        self.changed = true;
    }

    /// `page` is the number of visible lines.
    fn apply(&mut self, key: &Key, page: usize) {
        let col = self.column();
        let end = self.lines[self.row].len();
        let last = self.lines.len() - 1;
        let cutting = std::mem::take(&mut self.cutting);
        match key {
            Key::Char(c) => self.insert(*c),
            Key::Tab => self.insert('\t'),
            Key::Enter => {
                let rest = self.lines[self.row].split_off(col);
                self.row += 1;
                self.lines.insert(self.row, rest);
                self.col = 0;
                self.changed = true;
            }
            Key::Backspace => self.backspace(),
            Key::Delete if col < end || self.row < last => {
                self.step_right();
                self.backspace();
            }
            Key::Left if col > 0 => self.col = col - 1,
            Key::Left if self.row > 0 => {
                self.row -= 1;
                self.col = self.lines[self.row].len();
            }
            Key::Right => self.step_right(),
            Key::Up => self.row = self.row.saturating_sub(1),
            Key::Down => self.row = (self.row + 1).min(last),
            Key::PageUp => self.row = self.row.saturating_sub(page),
            Key::PageDown => self.row = (self.row + page).min(last),
            Key::Home | Key::Ctrl('a') => self.col = 0,
            Key::End | Key::Ctrl('e') => self.col = end,
            Key::Ctrl('k') => {
                if !cutting {
                    self.cut.clear();
                }
                self.cut.push(self.lines.remove(self.row));
                if self.lines.is_empty() {
                    self.lines.push(Vec::new());
                }
                self.row = self.row.min(self.lines.len() - 1);
                self.col = 0;
                self.cutting = true;
                self.changed = true;
            }
            Key::Ctrl('u') if !self.cut.is_empty() => {
                let count = self.cut.len();
                self.lines.splice(self.row..self.row, self.cut.iter().cloned());
                self.row += count;
                self.col = 0;
                self.changed = true;
            }
            _ => {}
        }
    }

    fn step_right(&mut self) {
        let col = self.column();
        if col < self.lines[self.row].len() {
            self.col = col + 1;
        } else if self.row + 1 < self.lines.len() {
            self.row += 1;
            self.col = 0;
        }
    }

    /// Go to the next `text` after the cursor, from the top again at the end.
    fn find(&mut self, text: &str) -> bool {
        let want: Vec<char> = text.chars().collect();
        if want.is_empty() {
            return false;
        }
        let at = |line: &[char], from: usize| {
            let rest = line.get(from..)?;
            rest.windows(want.len()).position(|w| w == want).map(|i| from + i)
        };
        let count = self.lines.len();
        for i in 0..=count {
            let row = (self.row + i) % count;
            let from = if i == 0 { self.column() + 1 } else { 0 };
            if let Some(col) = at(&self.lines[row], from) {
                (self.row, self.col) = (row, col);
                return true;
            }
        }
        false
    }

    /// A line as it looks on the screen, and the screen column of character `col`.
    /// shortcut: counts one column per character, needs a width table for CJK and emoji.
    fn layout(line: &[char], col: usize) -> (Vec<char>, usize) {
        let mut out = Vec::new();
        let mut at = None;
        for (i, c) in line.iter().enumerate() {
            if i == col {
                at = Some(out.len());
            }
            match c {
                '\t' => out.resize((out.len() / TAB + 1) * TAB, ' '),
                // For example the \r of a Windows file: visible, and harmless to the terminal.
                c if c.is_control() => out.push('?'),
                c => out.push(*c),
            }
        }
        let at = at.unwrap_or(out.len());
        (out, at)
    }

    /// Scroll to the cursor; the visible lines and the cursor inside them.
    fn view(&mut self, rows: usize, columns: usize) -> (Vec<String>, usize, usize) {
        self.top = self.top.clamp((self.row + 1).saturating_sub(rows), self.row);
        let (_, x) = Self::layout(&self.lines[self.row], self.column());
        // Sideways only when the cursor needs it: short lines must stay visible.
        self.left = if x < columns { 0 } else { self.left.clamp(x + 1 - columns, x) };
        let visible = self.lines.iter().skip(self.top).take(rows);
        let lines = visible.map(|l| Self::layout(l, 0).0.into_iter().skip(self.left).take(columns).collect());
        (lines.collect(), self.row - self.top, x - self.left)
    }
}

/// Write next to the file and rename, so that a full disk or a crash keeps the old text.
fn save(path: &Path, text: &str) -> std::io::Result<()> {
    use std::io::Write;
    // Through a link: the link itself must stay.
    let path = std::fs::canonicalize(path).unwrap_or_else(|_| path.to_path_buf());
    let name = path.file_name().unwrap_or_default().to_string_lossy();
    let tmp = path.with_file_name(format!(".{name}.edit-{}", std::process::id()));
    let old = std::fs::metadata(&path).ok();
    let write = || {
        let mut file = std::fs::OpenOptions::new().write(true).create_new(true).open(&tmp)?;
        #[cfg(unix)]
        if let Some(old) = &old {
            use std::os::unix::fs::{fchown, MetadataExt};
            fchown(&file, Some(old.uid()), Some(old.gid()))?;
        }
        if let Some(old) = &old {
            file.set_permissions(old.permissions())?;
        }
        file.write_all(text.as_bytes())?;
        // Other tools expect every line to end, the last one too.
        if !text.is_empty() && !text.ends_with('\n') {
            file.write_all(b"\n")?;
        }
        file.sync_all()?;
        std::fs::rename(&tmp, &path)
    };
    write().inspect_err(|_| {
        let _ = std::fs::remove_file(&tmp);
    })
}

#[cfg(not(unix))]
fn main() {
    let _ = (Buffer::new("").view(1, 1), Buffer::text, Buffer::apply, Buffer::find, save);
    tools::fail("edit", "supported on Linux only");
}

#[cfg(unix)]
fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let path = match args.as_slice() {
        [path] if !path.starts_with('-') => Path::new(path),
        _ => tools::fail("edit", "usage: edit file"),
    };
    let text = match std::fs::read(path) {
        Ok(data) => String::from_utf8(data)
            .unwrap_or_else(|_| tools::fail("edit", format!("{}: not a text file", path.display()))),
        // Like other editors, an unknown name is a new file.
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => String::new(),
        Err(e) => tools::fail("edit", format!("{}: {e}", path.display())),
    };
    let screen = screen::Screen::open()
        .unwrap_or_else(|e| tools::fail("edit", format!("needs a terminal: {e}")));
    let result = screen::run(&screen, path, Buffer::new(&text));
    drop(screen);
    if let Err(e) = result {
        tools::fail("edit", e);
    }
}

#[cfg(unix)]
mod screen {
    use std::io::{self, Write};
    use std::path::Path;

    use rustix::stdio::stdin;
    use rustix::termios::{tcgetattr, tcgetwinsize, tcsetattr, OptionalActions, Termios};
    use tools::keys::{read_key, Key};

    use super::{save, Buffer};

    const HELP: &str = "Ctrl-S save  Ctrl-Q quit  Ctrl-F find  Ctrl-K cut line  Ctrl-U paste";

    pub struct Screen {
        original: Termios,
    }

    impl Screen {
        pub fn open() -> io::Result<Screen> {
            let original = tcgetattr(stdin())?;
            let mut raw = original.clone();
            raw.make_raw();
            tcsetattr(stdin(), OptionalActions::Flush, &raw)?;
            // The alternate screen brings the shell's output back at the end.
            print!("\x1b[?1049h");
            Ok(Screen { original })
        }
    }

    impl Drop for Screen {
        fn drop(&mut self) {
            print!("\x1b[?1049l");
            let _ = io::stdout().flush();
            let _ = tcsetattr(stdin(), OptionalActions::Flush, &self.original);
        }
    }

    fn key() -> io::Result<Key> {
        read_key(&mut || -> io::Result<Option<u8>> {
            let mut byte = [0u8];
            loop {
                match rustix::io::read(stdin(), &mut byte) {
                    Ok(n) => return Ok((n == 1).then_some(byte[0])),
                    Err(rustix::io::Errno::INTR) => {}
                    Err(e) => return Err(e.into()),
                }
            }
        })
    }

    /// Serial consoles report 0 by 0.
    fn size() -> (usize, usize) {
        match tcgetwinsize(stdin()) {
            Ok(w) if w.ws_row > 2 && w.ws_col > 0 => (w.ws_row.into(), w.ws_col.into()),
            _ => (24, 80),
        }
    }

    fn draw(buffer: &mut Buffer, title: &str, note: &str) -> io::Result<()> {
        let (rows, columns) = size();
        // The last column stays free: some terminals wrap there.
        let columns = columns.max(2) - 1;
        let (lines, y, x) = buffer.view(rows - 2, columns);
        let mut out = String::from("\x1b[?25l\x1b[H");
        for i in 0..rows - 2 {
            out += lines.get(i).map_or("~", String::as_str);
            out += "\x1b[K\r\n";
        }
        let state = if buffer.changed { " (changed)" } else { "" };
        let place = format!("{title}{state}  line {} of {}", buffer.row + 1, buffer.lines.len());
        let fit = |s: &str| s.chars().filter(|c| !c.is_control()).take(columns).collect::<String>();
        out += &format!("\x1b[7m{}\x1b[K\x1b[m\r\n{}\x1b[K", fit(&place), fit(note));
        out += &format!("\x1b[{};{}H\x1b[?25h", y + 1, x + 1);
        let mut stdout = io::stdout();
        stdout.write_all(out.as_bytes())?;
        stdout.flush()
    }

    /// Ask for one line at the bottom. None after Ctrl-C.
    fn ask(buffer: &mut Buffer, title: &str, question: &str, start: &str) -> io::Result<Option<String>> {
        let mut text = start.to_string();
        loop {
            draw(buffer, title, &format!("{question}{text}"))?;
            match key()? {
                Key::Enter => return Ok(Some(text)),
                Key::Ctrl('c' | 'q') | Key::Eof => return Ok(None),
                Key::Backspace => {
                    text.pop();
                }
                Key::Char(c) => text.push(c),
                _ => {}
            }
        }
    }

    pub fn run(_: &Screen, path: &Path, mut buffer: Buffer) -> Result<(), String> {
        let title = path.display().to_string();
        let mut note = HELP.to_string();
        let mut wanted = String::new();
        let show = |e: io::Error| format!("terminal: {e}");
        loop {
            draw(&mut buffer, &title, &note).map_err(show)?;
            note = HELP.to_string();
            match key().map_err(show)? {
                Key::Ctrl('s') => match save(path, &buffer.text()) {
                    Ok(()) => {
                        buffer.changed = false;
                        note = "Saved".into();
                    }
                    Err(e) => note = format!("Not saved: {e}"),
                },
                Key::Ctrl('q') if !buffer.changed => return Ok(()),
                Key::Ctrl('q') => {
                    draw(&mut buffer, &title, "Save the changes? y = yes, n = no, other keys = go on").map_err(show)?;
                    match key().map_err(show)? {
                        Key::Char('y' | 'Y') => match save(path, &buffer.text()) {
                            Ok(()) => return Ok(()),
                            Err(e) => note = format!("Not saved: {e}"),
                        },
                        Key::Char('n' | 'N') => return Ok(()),
                        _ => {}
                    }
                }
                Key::Ctrl('f') => {
                    if let Some(text) = ask(&mut buffer, &title, "Find: ", &wanted).map_err(show)? {
                        if !buffer.find(&text) {
                            note = format!("'{text}' not found");
                        }
                        wanted = text;
                    }
                }
                Key::Eof => return Err("the terminal is gone; changes are lost".into()),
                key => buffer.apply(&key, size().0 - 2),
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Type keys into `text`; `|` marks the cursor in the result.
    fn typed(text: &str, keys: &[Key]) -> String {
        let mut b = Buffer::new(text);
        keys.iter().for_each(|k| b.apply(k, 2));
        let col = b.column();
        b.lines[b.row].insert(col, '|');
        b.text()
    }

    #[test]
    fn editing() {
        use Key::*;
        assert_eq!(typed("ab\ncd\n", &[End, Enter, Char('ç')]), "ab\nç|\ncd\n");
        assert_eq!(typed("ab\ncd", &[Down, Backspace]), "ab|cd");
        assert_eq!(typed("ab\ncd", &[End, Delete]), "ab|cd");
        assert_eq!(typed("ab", &[Backspace, End, Delete]), "ab|");
        // The column survives a shorter line.
        assert_eq!(typed("long\nx\nlong", &[End, Down, Down]), "long\nx\nlong|");
        assert_eq!(typed("long\nx", &[End, Down, Char('y')]), "long\nxy|");
        assert_eq!(typed("a\nb", &[End, Right, Left]), "a|\nb");
        assert_eq!(typed("1\n2\n3\n4", &[PageDown, PageDown, PageUp]), "1\n|2\n3\n4");
        assert_eq!(typed("1\n2\n3", &[Ctrl('k'), Ctrl('k'), Ctrl('u'), Ctrl('u')]), "1\n2\n1\n2\n|3");
        assert_eq!(typed("1", &[Ctrl('k'), Ctrl('k')]), "|");
        assert_eq!(typed("", &[Up, Down, Left, Right, Ctrl('u')]), "|");
    }

    #[test]
    fn text_stays_as_it_was() {
        for text in ["", "\n", "a", "a\n", "a\r\nb\r\n", "\tçay\n\n"] {
            assert_eq!(Buffer::new(text).text(), text);
        }
    }

    #[test]
    fn find_goes_round() {
        let mut b = Buffer::new("one two\ntwo");
        assert!(b.find("two") && (b.row, b.col) == (0, 4));
        assert!(b.find("two") && (b.row, b.col) == (1, 0));
        assert!(b.find("two") && (b.row, b.col) == (0, 4));
        assert!(!b.find("three") && !b.find(""));
        assert!(b.find("one two"));
    }

    #[test]
    fn scrolling() {
        let mut b = Buffer::new("a\tb\n2\n3\n4");
        b.col = 2;
        assert_eq!(b.view(2, 80), (vec!["a   b".into(), "2".into()], 0, 4));
        assert_eq!(b.view(2, 3), (vec!["  b".into(), "".into()], 0, 2));
        b.apply(&Key::PageDown, 3);
        assert_eq!(b.view(2, 80), (vec!["3".into(), "4".into()], 1, 1));
    }

    #[test]
    fn saving_keeps_links_and_modes() {
        let dir = std::env::temp_dir().join(format!("chitin-edit-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let file = dir.join("f");
        save(&file, "one").unwrap();
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            std::fs::set_permissions(&file, std::fs::Permissions::from_mode(0o750)).unwrap();
            std::os::unix::fs::symlink("f", dir.join("link")).unwrap();
            save(&dir.join("link"), "two").unwrap();
            assert!(std::fs::symlink_metadata(dir.join("link")).unwrap().is_symlink());
            assert_eq!(std::fs::metadata(&file).unwrap().permissions().mode() & 0o777, 0o750);
            assert_eq!(std::fs::read_to_string(&file).unwrap(), "two\n");
        }
        assert!(save(&dir.join("no/f"), "x").is_err());
        assert!(std::fs::read_dir(&dir).unwrap().all(|e| !e.unwrap().file_name().to_string_lossy().contains("edit-")));
        std::fs::remove_dir_all(dir).unwrap();
    }
}
