#[derive(Debug, Clone, Default, PartialEq)]
pub struct Manifest {
    pub name: String,
    pub version: String,
    pub description: String,
}

/// `key = "value"` or `key = value` of our TOML subset; None for other lines.
pub fn key_value(line: &str) -> Option<(&str, &str)> {
    let (key, val) = line.split_once('=')?;
    let (key, val) = (key.trim(), val.trim());
    if key.is_empty() || key.starts_with('#') {
        return None;
    }
    let val = match val.strip_prefix('"') {
        Some(rest) => rest.split_once('"')?.0,
        None => val.split('#').next().unwrap_or("").trim(),
    };
    Some((key, val))
}

/// Names and versions become file names and registry text, so keep them plain.
pub fn is_plain(s: &str) -> bool {
    s.starts_with(|c: char| c.is_ascii_alphanumeric())
        && s.chars().all(|c| c.is_ascii_alphanumeric() || "._+-".contains(c))
}

/// Minimal TOML subset (no external parser).
pub fn parse_manifest(text: &str) -> Result<Manifest, String> {
    let mut m = Manifest::default();
    for (key, val) in text.lines().take_while(|l| !l.trim().starts_with('[')).filter_map(key_value) {
        match key {
            "name" => m.name = val.to_string(),
            "version" => m.version = val.to_string(),
            "description" => m.description = val.to_string(),
            _ => {}
        }
    }
    for (what, val) in [("name", &m.name), ("version", &m.version)] {
        if val.is_empty() {
            return Err(format!("manifest missing {what}"));
        }
        if !is_plain(val) {
            return Err(format!("manifest has an invalid {what} '{}'", val.escape_default()));
        }
    }
    Ok(m)
}
