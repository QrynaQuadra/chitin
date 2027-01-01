//! `/etc/chitin/services.toml`: boot commands and services (small TOML subset).

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Restart {
    Never,
    OnFailure,
    Always,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Definition {
    pub name: String,
    pub command: Vec<String>,
    pub restart: Restart,
}

#[derive(Debug, Default, PartialEq)]
pub struct Config {
    pub oneshots: Vec<Vec<String>>,
    pub services: Vec<Definition>,
}

enum Section {
    None,
    Oneshot,
    Service,
}

/// The valid entries, and one message for each mistake: a typo must not stop the boot.
pub fn parse(text: &str) -> (Config, Vec<String>) {
    let mut config = Config::default();
    let mut errors = Vec::new();
    let mut section = Section::None;
    for (i, line) in text.lines().enumerate() {
        if let Err(e) = parse_line(line.trim(), &mut section, &mut config) {
            errors.push(format!("services.toml:{}: {e}", i + 1));
        }
    }
    config.oneshots.retain(|c| !c.is_empty());
    let mut names: Vec<String> = Vec::new();
    config.services.retain(|s| {
        let problem = if !valid_name(&s.name) {
            "a service needs a name of letters, digits, '.', '_' or '-'"
        } else if s.command.is_empty() {
            "missing command"
        } else if names.contains(&s.name) {
            "defined twice"
        } else {
            names.push(s.name.clone());
            return true;
        };
        errors.push(format!("services.toml: service '{}': {problem}", s.name.escape_default()));
        false
    });
    (config, errors)
}

fn parse_line(line: &str, section: &mut Section, config: &mut Config) -> Result<(), String> {
    if line.is_empty() || line.starts_with('#') {
        return Ok(());
    }
    if line.starts_with('[') {
        match line.split('#').next().unwrap_or("").trim() {
            "[[oneshot]]" => {
                *section = Section::Oneshot;
                config.oneshots.push(Vec::new());
            }
            "[[service]]" => {
                *section = Section::Service;
                config.services.push(Definition {
                    name: String::new(),
                    command: Vec::new(),
                    restart: Restart::OnFailure,
                });
            }
            other => {
                *section = Section::None;
                return Err(format!("unknown section {other}"));
            }
        }
        return Ok(());
    }
    let (key, value) = line.split_once('=').ok_or("expected key = \"value\"")?;
    let (value, rest) = value
        .trim()
        .strip_prefix('"')
        .and_then(|v| v.split_once('"'))
        .ok_or("the value needs double quotes")?;
    if !rest.trim().is_empty() && !rest.trim().starts_with('#') {
        return Err("unexpected text after the value".into());
    }
    let words = || value.split_whitespace().map(String::from).collect();
    match (section, key.trim()) {
        (Section::Oneshot, "command") => *config.oneshots.last_mut().unwrap() = words(),
        (Section::Service, key) => {
            let service = config.services.last_mut().unwrap();
            match (key, value) {
                ("name", _) => service.name = value.into(),
                ("command", _) => service.command = words(),
                ("restart", "never") => service.restart = Restart::Never,
                ("restart", "on-failure") => service.restart = Restart::OnFailure,
                ("restart", "always") => service.restart = Restart::Always,
                ("restart", _) => return Err("restart is never, on-failure or always".into()),
                _ => return Err(format!("unknown key '{key}'")),
            }
        }
        (_, key) => return Err(format!("unknown key '{key}'")),
    }
    Ok(())
}

/// The name becomes a log file name.
fn valid_name(name: &str) -> bool {
    name.starts_with(|c: char| c.is_ascii_alphanumeric())
        && name.chars().all(|c| c.is_ascii_alphanumeric() || "._-".contains(c))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn good_entries_survive_bad_ones() {
        let (c, errors) = parse(
            r##"# comment
[[oneshot]]
command = "/bin/chitin-net apply"   # network
[[service]]
name = "web"
command = "/bin/web --title a#b"
restart = "always"
[[service]]
name = "../evil"
command = "/bin/x"
[[service]]
name = "web"
command = "/bin/y"
[[service]]
name = "empty"
restart = "sometimes"
[[service]]
name = "plain"
command = "/bin/z"
"##,
        );
        assert_eq!(c.oneshots, [["/bin/chitin-net", "apply"]]);
        let names: Vec<_> = c.services.iter().map(|s| (s.name.as_str(), s.restart)).collect();
        assert_eq!(names, [("web", Restart::Always), ("plain", Restart::OnFailure)]);
        assert_eq!(c.services[0].command, ["/bin/web", "--title", "a#b"]);
        assert_eq!(errors.len(), 4, "{errors:?}");
        assert!(errors[0].starts_with("services.toml:16: restart is"), "{errors:?}");
    }

    #[test]
    fn mistakes_are_named() {
        for (text, want) in [
            ("name = \"x\"", "unknown key"),
            ("[[service]]\nname = x", "double quotes"),
            ("[[service]]\nname = \"x\" y", "unexpected text"),
            ("[[service]]\nport = \"1\"", "unknown key 'port'"),
            ("[[timer]]", "unknown section"),
            ("hello", "expected key"),
        ] {
            let (_, errors) = parse(text);
            assert!(errors[0].contains(want), "{text}: {errors:?}");
        }
    }
}
