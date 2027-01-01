use std::collections::HashMap;

#[derive(Debug, Clone)]
pub struct Envelope {
    pub kind: String,
    pub fields: HashMap<String, FieldValue>,
    pub children: Vec<Envelope>,
}

#[derive(Debug, Clone)]
pub enum FieldValue {
    String(String),
    Number(i64),
    Bool(bool),
}

impl Envelope {
    pub fn field_usize(&self, key: &str) -> Option<usize> {
        match self.fields.get(key) {
            Some(FieldValue::Number(n)) if *n >= 0 => Some(*n as usize),
            _ => None,
        }
    }

    pub fn field_i64(&self, key: &str) -> Option<i64> {
        match self.fields.get(key) {
            Some(FieldValue::Number(n)) => Some(*n),
            Some(FieldValue::String(s)) => s.parse().ok(),
            _ => None,
        }
    }

    pub fn field_str(&self, key: &str) -> Option<&str> {
        match self.fields.get(key) {
            Some(FieldValue::String(s)) => Some(s.as_str()),
            _ => None,
        }
    }
}

pub fn parse_jsonl(data: &str) -> Result<Vec<Envelope>, String> {
    let mut out = Vec::new();
    for (lineno, line) in data.lines().enumerate() {
        let line = line.trim();
        if line.is_empty() {
            continue;
        }
        out.push(parse_envelope_line(line).map_err(|e| {
            format!("chitin: object parse line {}: {e}", lineno + 1)
        })?);
    }
    Ok(out)
}

fn parse_envelope_line(line: &str) -> Result<Envelope, String> {
    let kind = extract_string_field(line, "kind")?.ok_or("missing kind")?;
    let fields_block = extract_object_block(line, "fields").ok_or("missing fields")?;
    let fields = parse_fields_map(&fields_block)?;
    Ok(Envelope {
        kind,
        fields,
        children: Vec::new(),
    })
}

fn parse_fields_map(block: &str) -> Result<HashMap<String, FieldValue>, String> {
    let inner = block.trim();
    let inner = inner
        .strip_prefix('{')
        .and_then(|s| s.strip_suffix('}'))
        .ok_or("bad fields object")?;
    let mut map = HashMap::new();
    let mut rest = inner.trim();
    while !rest.is_empty() {
        rest = rest.trim_start_matches(|c: char| c == ',' || c.is_whitespace());
        if rest.is_empty() {
            break;
        }
        let key = parse_json_string_at(rest)?;
        let (key_str, after_key) = key;
        let rest2 = after_key.trim_start().strip_prefix(':').ok_or("expected ':'")?;
        let (val, rest3) = parse_field_value(rest2.trim_start())?;
        map.insert(key_str, val);
        rest = rest3;
    }
    Ok(map)
}

fn parse_field_value(s: &str) -> Result<(FieldValue, &str), String> {
    let s = s.trim_start();
    if s.starts_with('"') {
        let (v, rest) = parse_json_string_at(s)?;
        return Ok((FieldValue::String(v), rest));
    }
    if s.starts_with("true") {
        return Ok((FieldValue::Bool(true), &s[4..]));
    }
    if s.starts_with("false") {
        return Ok((FieldValue::Bool(false), &s[5..]));
    }
    let end = s
        .find(|c: char| c == ',' || c == '}')
        .unwrap_or(s.len());
    let num_str = s[..end].trim();
    let n: i64 = num_str
        .parse()
        .map_err(|_| format!("bad number '{num_str}'"))?;
    Ok((FieldValue::Number(n), &s[end..]))
}

fn parse_json_string_at(s: &str) -> Result<(String, &str), String> {
    if !s.starts_with('"') {
        return Err("expected string".into());
    }
    let mut out = String::new();
    let mut chars = s[1..].char_indices();
    loop {
        match chars.next() {
            Some((_, '\\')) => match chars.next() {
                Some((_, 'n')) => out.push('\n'),
                Some((_, 'r')) => out.push('\r'),
                Some((_, 't')) => out.push('\t'),
                Some((_, '"')) => out.push('"'),
                Some((_, '\\')) => out.push('\\'),
                Some((_, c)) => return Err(format!("bad escape \\{c}")),
                None => return Err("unterminated string".into()),
            },
            Some((i, '"')) => {
                let rest_idx = 1 + i + 1;
                return Ok((out, &s[rest_idx..]));
            }
            Some((_, c)) => out.push(c),
            None => return Err("unterminated string".into()),
        }
    }
}

fn extract_string_field(line: &str, key: &str) -> Result<Option<String>, String> {
    let needle = format!("\"{key}\":");
    let pos = line.find(&needle).ok_or_else(|| format!("missing {key}"))?;
    let rest = &line[pos + needle.len()..].trim_start();
    if !rest.starts_with('"') {
        return Err(format!("{key} not a string"));
    }
    let (v, _) = parse_json_string_at(rest)?;
    Ok(Some(v))
}

fn extract_object_block(line: &str, key: &str) -> Option<String> {
    let needle = format!("\"{key}\":");
    let pos = line.find(&needle)?;
    let mut rest = line[pos + needle.len()..].trim_start();
    if !rest.starts_with('{') {
        return None;
    }
    let mut depth = 0i32;
    let mut end = 0;
    for (i, c) in rest.char_indices() {
        match c {
            '{' => depth += 1,
            '}' => {
                depth -= 1;
                if depth == 0 {
                    end = i + c.len_utf8();
                    break;
                }
            }
            _ => {}
        }
    }
    if depth != 0 {
        return None;
    }
    Some(rest[..end].to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parse_dir_entry() {
        let line = r#"{"kind":"dir-entry","fields":{"name":"a","path":"/a","size":99},"children":[]}"#;
        let e = parse_envelope_line(line).unwrap();
        assert_eq!(e.kind, "dir-entry");
        assert_eq!(e.field_i64("size"), Some(99));
        assert_eq!(e.field_str("name"), Some("a"));
    }
}