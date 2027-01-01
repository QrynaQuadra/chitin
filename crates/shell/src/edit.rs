//! Line editing without any terminal access, so it can be tested.

#[derive(Debug, PartialEq)]
pub enum Key {
    Char(char),
    Enter,
    Left,
    Right,
    Up,
    Down,
    Home,
    End,
    Backspace,
    Delete,
    KillToEnd,
    KillToStart,
    KillWord,
    Clear,
    Interrupt,
    Eof,
    Other,
}

/// Decode one key. `next` returns None at end of input.
pub fn read_key<E>(next: &mut impl FnMut() -> Result<Option<u8>, E>) -> Result<Key, E> {
    let Some(first) = next()? else {
        return Ok(Key::Eof);
    };
    Ok(match first {
        b'\r' | b'\n' => Key::Enter,
        b'\t' => Key::Char(' '),
        0x01 => Key::Home,
        0x02 => Key::Left,
        0x03 => Key::Interrupt,
        0x04 => Key::Eof,
        0x05 => Key::End,
        0x06 => Key::Right,
        0x08 | 0x7f => Key::Backspace,
        0x0b => Key::KillToEnd,
        0x0c => Key::Clear,
        0x0e => Key::Down,
        0x10 => Key::Up,
        0x15 => Key::KillToStart,
        0x17 => Key::KillWord,
        0x1b => escape(next)?,
        0x20..=0x7e => Key::Char(first as char),
        0xc2..=0xf4 => {
            let len = if first < 0xe0 { 2 } else if first < 0xf0 { 3 } else { 4 };
            let mut bytes = vec![first];
            while bytes.len() < len {
                match next()? {
                    Some(b) => bytes.push(b),
                    None => return Ok(Key::Eof),
                }
            }
            match std::str::from_utf8(&bytes).ok().and_then(|s| s.chars().next()) {
                Some(c) if !c.is_control() => Key::Char(c),
                _ => Key::Other,
            }
        }
        _ => Key::Other,
    })
}

/// `ESC [ … letter` and `ESC O letter`.
/// shortcut: a lone Esc waits for the next key, use a read timeout if Esc gets a meaning.
fn escape<E>(next: &mut impl FnMut() -> Result<Option<u8>, E>) -> Result<Key, E> {
    if !matches!(next()?, Some(b'[' | b'O')) {
        return Ok(Key::Other);
    }
    let mut number = 0u32;
    while let Some(b) = next()? {
        match b {
            b'0'..=b'9' => number = number.saturating_mul(10).saturating_add((b - b'0').into()),
            0x40..=0x7e => {
                return Ok(match (b, number) {
                    (b'A', _) => Key::Up,
                    (b'B', _) => Key::Down,
                    (b'C', _) => Key::Right,
                    (b'D', _) => Key::Left,
                    (b'H', _) | (b'~', 1 | 7) => Key::Home,
                    (b'F', _) | (b'~', 4 | 8) => Key::End,
                    (b'~', 3) => Key::Delete,
                    _ => Key::Other,
                });
            }
            _ => {}
        }
    }
    Ok(Key::Eof)
}

pub struct Editor<'a> {
    text: Vec<char>,
    pos: usize,
    history: &'a [String],
    /// Index into `history`; `history.len()` is the new line, kept in `draft` meanwhile.
    at: usize,
    draft: Vec<char>,
}

impl<'a> Editor<'a> {
    pub fn new(history: &'a [String]) -> Self {
        Editor { text: Vec::new(), pos: 0, history, at: history.len(), draft: Vec::new() }
    }

    pub fn line(&self) -> String {
        self.text.iter().collect()
    }

    pub fn is_empty(&self) -> bool {
        self.text.is_empty()
    }

    /// Apply an editing key. True when the key only added a character at the end.
    pub fn apply(&mut self, key: &Key) -> bool {
        match key {
            Key::Char(c) => {
                self.text.insert(self.pos, *c);
                self.pos += 1;
                return self.pos == self.text.len();
            }
            Key::Left => self.pos = self.pos.saturating_sub(1),
            Key::Right => self.pos = (self.pos + 1).min(self.text.len()),
            Key::Home => self.pos = 0,
            Key::End => self.pos = self.text.len(),
            Key::Backspace if self.pos > 0 => {
                self.pos -= 1;
                self.text.remove(self.pos);
            }
            Key::Delete if self.pos < self.text.len() => {
                self.text.remove(self.pos);
            }
            Key::KillToEnd => self.text.truncate(self.pos),
            Key::KillToStart => self.kill_from(0),
            Key::KillWord => {
                let before = &self.text[..self.pos];
                let end = before.iter().rposition(|c| *c != ' ').map_or(0, |i| i + 1);
                self.kill_from(before[..end].iter().rposition(|c| *c == ' ').map_or(0, |i| i + 1));
            }
            Key::Up if self.at > 0 => self.recall(self.at - 1),
            Key::Down if self.at < self.history.len() => self.recall(self.at + 1),
            _ => {}
        }
        false
    }

    fn kill_from(&mut self, start: usize) {
        self.text.drain(start..self.pos);
        self.pos = start;
    }

    fn recall(&mut self, at: usize) {
        if self.at == self.history.len() {
            self.draft = std::mem::take(&mut self.text);
        }
        self.at = at;
        self.text = match self.history.get(at) {
            Some(line) => line.chars().collect(),
            None => std::mem::take(&mut self.draft),
        };
        self.pos = self.text.len();
    }

    /// The part that fits in `room` columns, and the cursor column inside it.
    /// shortcut: counts one column per character, needs a width table for CJK and emoji.
    pub fn view(&self, room: usize) -> (String, usize) {
        let start = self.pos.saturating_sub(room);
        (self.text[start..].iter().take(room).collect(), self.pos - start)
    }

    pub fn fits(&self, room: usize) -> bool {
        self.text.len() <= room
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Type `bytes` and return the line with `|` at the cursor.
    fn typed(bytes: &str, history: &[&str]) -> String {
        let history: Vec<String> = history.iter().map(|s| s.to_string()).collect();
        let mut editor = Editor::new(&history);
        let mut input = bytes.bytes();
        loop {
            match read_key::<()>(&mut || Ok(input.next())).unwrap() {
                Key::Eof => break,
                key => editor.apply(&key),
            };
        }
        let mut text = editor.text.clone();
        text.insert(editor.pos, '|');
        text.into_iter().collect()
    }

    #[test]
    fn editing_keys() {
        assert_eq!(typed("echo\x1b[D\x1b[DX", &[]), "ecX|ho");
        assert_eq!(typed("çığ\x7f\x1b[H>", &[]), ">|çı");
        assert_eq!(typed("abc\x01\x1b[3~\x05!", &[]), "bc!|");
        assert_eq!(typed("ls /bin  \x17x", &[]), "ls x|");
        assert_eq!(typed("one two\x1b[D\x1b[D\x1b[D\x0b", &[]), "one |");
        assert_eq!(typed("one two\x1b[D\x15", &[]), "|o");
        assert_eq!(typed("a\x1b[D\x1b[D\x7f\x1b[C\x1b[C\x1b[3~b", &[]), "ab|");
        assert_eq!(typed("a\x1b[1;5Cb\x1bOHc", &[]), "c|ab");
    }

    #[test]
    fn history_keeps_the_draft() {
        let h = ["first", "second"];
        assert_eq!(typed("\x1b[A", &h), "second|");
        assert_eq!(typed("\x1b[A\x1b[A\x1b[A", &h), "first|");
        assert_eq!(typed("dra\x1b[A\x1b[Bft", &h), "draft|");
        assert_eq!(typed("\x1b[B\x1b[A!\x1b[A\x1b[B", &h), "second|");
    }

    #[test]
    fn long_lines_scroll() {
        let mut e = Editor::new(&[]);
        "0123456789".chars().for_each(|c| {
            e.apply(&Key::Char(c));
        });
        assert_eq!(e.view(4), ("6789".into(), 4));
        e.apply(&Key::Home);
        assert_eq!(e.view(4), ("0123".into(), 0));
        assert!(e.fits(10) && !e.fits(9));
    }
}
