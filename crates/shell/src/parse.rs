#[derive(Debug, Clone, Default)]
pub struct Redirects {
    pub stdin_path: Option<String>,
    pub stdout_path: Option<String>,
    pub stdout_append: bool,
}

#[derive(Debug, Clone)]
pub struct CommandLine {
    pub words: Vec<String>,
    pub redirects: Redirects,
}

/// Split on `|`, then parse each segment for trailing `>`, `>>`, `<`.
pub fn parse_pipeline(line: &str) -> Result<Vec<CommandLine>, String> {
    let line = line.trim();
    if line.is_empty() {
        return Ok(Vec::new());
    }
    let segments: Vec<&str> = line.split('|').map(str::trim).collect();
    let mut out = Vec::with_capacity(segments.len());
    for seg in segments {
        if seg.is_empty() {
            return Err("chitin: empty command in pipeline".into());
        }
        out.push(parse_segment(seg)?);
    }
    Ok(out)
}

fn parse_segment(seg: &str) -> Result<CommandLine, String> {
    let raw: Vec<&str> = seg.split_whitespace().collect();
    let mut words = Vec::new();
    let mut redirects = Redirects::default();
    let mut i = 0;
    while i < raw.len() {
        match raw[i] {
            ">" => {
                i += 1;
                let path = next_token(raw.as_slice(), &mut i)?;
                redirects.stdout_path = Some(path);
                redirects.stdout_append = false;
            }
            ">>" => {
                i += 1;
                let path = next_token(raw.as_slice(), &mut i)?;
                redirects.stdout_path = Some(path);
                redirects.stdout_append = true;
            }
            "<" => {
                i += 1;
                let path = next_token(raw.as_slice(), &mut i)?;
                redirects.stdin_path = Some(path);
            }
            token => {
                words.push(expand_vars(token)?);
                i += 1;
            }
        }
    }
    if words.is_empty() {
        return Err("chitin: missing command".into());
    }
    Ok(CommandLine { words, redirects })
}

fn next_token(raw: &[&str], i: &mut usize) -> Result<String, String> {
    let t = raw
        .get(*i)
        .ok_or_else(|| "chitin: expected path after redirection".to_string())?;
    *i += 1;
    expand_vars(t)
}

pub fn expand_vars(word: &str) -> Result<String, String> {
    if !word.contains('$') {
        return Ok(word.to_string());
    }
  let mut out = String::new();
  let chars: Vec<char> = word.chars().collect();
  let mut idx = 0;
  while idx < chars.len() {
    if chars[idx] == '$' {
      idx += 1;
      if idx >= chars.len() {
        out.push('$');
        break;
      }
      let mut name = String::new();
      while idx < chars.len() {
        let c = chars[idx];
        if c.is_ascii_alphanumeric() || c == '_' {
          name.push(c);
          idx += 1;
        } else {
          break;
        }
      }
      if name.is_empty() {
        out.push('$');
        continue;
      }
      match std::env::var(&name) {
        Ok(val) => out.push_str(&val),
        Err(_) => {}
      }
    } else {
      out.push(chars[idx]);
      idx += 1;
    }
  }
  Ok(out)
}