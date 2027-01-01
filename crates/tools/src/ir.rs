/// Minimal JSONL Envelope lines for Chitin object mode (no serde).
pub fn escape_json(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    for c in s.chars() {
        match c {
            '"' | '\\' => {
                out.push('\\');
                out.push(c);
            }
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            '\t' => out.push_str("\\t"),
            c if c.is_control() => out.push_str(&format!("\\u{:04x}", c as u32)),
            c => out.push(c),
        }
    }
    out
}

pub fn dir_entry_line(name: &str, path: &str, size: u64, mode: &str) -> String {
    format!(
        r#"{{"kind":"dir-entry","fields":{{"name":"{}","path":"{}","size":{},"mode":"{}"}},"children":[]}}"#,
        escape_json(name),
        escape_json(path),
        size,
        mode
    )
}