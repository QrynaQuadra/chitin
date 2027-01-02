//! Keys of a terminal in raw mode, for the shell and `edit`.

#[derive(Debug, PartialEq)]
pub enum Key {
    Char(char),
    /// Ctrl and a lower case letter.
    Ctrl(char),
    Enter,
    Tab,
    Left,
    Right,
    Up,
    Down,
    Home,
    End,
    PageUp,
    PageDown,
    Backspace,
    Delete,
    /// The terminal is gone.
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
        b'\t' => Key::Tab,
        0x08 | 0x7f => Key::Backspace,
        0x01..=0x1a => Key::Ctrl((first + b'a' - 1) as char),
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
                    (b'~', 5) => Key::PageUp,
                    (b'~', 6) => Key::PageDown,
                    _ => Key::Other,
                });
            }
            _ => {}
        }
    }
    Ok(Key::Eof)
}
