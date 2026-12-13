#[derive(Debug, Clone)]
pub struct Manifest {
    pub name: String,
    pub version: String,
    pub description: String,
    pub files: Vec<String>,
}

/// Minimal TOML subset for Phase 3 MVP (no external parser).
pub fn parse_manifest(text: &str) -> Result<Manifest, String> {
    let mut name = None;
    let mut version = None;
    let mut description = None;
    let mut files: Vec<String> = Vec::new();
    let mut in_files = false;

    for line in text.lines() {
        let line = line.split('#').next().unwrap_or("").trim();
        if line.is_empty() {
            continue;
        }
        if line == "[[files]]" || line == "[files]" {
            in_files = true;
            continue;
        }
        if let Some((key, val)) = line.split_once('=') {
            let key = key.trim();
            let val = val.trim().trim_matches('"');
            if in_files && key == "path" {
                files.push(val.to_string());
                continue;
            }
            in_files = false;
            match key {
                "name" => name = Some(val.to_string()),
                "version" => version = Some(val.to_string()),
                "description" => description = Some(val.to_string()),
                _ => {}
            }
        } else if in_files && line.starts_with('"') {
            files.push(line.trim_matches('"').to_string());
        }
    }

    Ok(Manifest {
        name: name.ok_or("molt: manifest missing name")?,
        version: version.ok_or("molt: manifest missing version")?,
        description: description.unwrap_or_default(),
        files,
    })
}