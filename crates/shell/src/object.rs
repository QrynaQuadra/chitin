//! Object verbs: filter, show, pick, open (SPEC §10.3).

use std::path::Path;

use crate::exec::{Failure, Shell};
use crate::ir::Envelope;
use crate::parse::Expr;
use crate::value::Value;

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Style {
    /// Default text form: what external commands see (SPEC §10.4).
    Name,
    /// `ls -l`
    Long,
    /// `open`
    Path,
    /// `show`
    Table,
}

pub fn render(items: &[Envelope], style: Style) -> String {
    items.iter().map(|e| line(e, style) + "\n").collect()
}

fn line(e: &Envelope, style: Style) -> String {
    let text = |key: &str| e.fields.get(key).and_then(|v| v.text().ok()).unwrap_or_default();
    let name = text("name");
    match (e.kind.as_str(), style) {
        ("package", Style::Table) => format!("{name}\t{}\t{}", text("version"), text("source")),
        ("package", _) => {
            let note = if text("source") == "available" { " (available)" } else { "" };
            format!("{name} {}{note}", text("version"))
        }
        ("process", Style::Table) => {
            format!("{}\t{}\t{}\t{name}", text("pid"), text("state"), text("memory"))
        }
        // The same line as plain `ps`.
        ("process", _) => {
            format!("{:>7} {:<10} {:>10} {}", text("pid"), text("state"), text("memory"), text("command"))
        }
        ("service", Style::Table) => {
            format!("{name}\t{}\t{}\t{}", text("state"), text("pid"), text("command"))
        }
        ("mount", _) => {
            let number = |key: &str| match e.fields.get(key) {
                Some(Value::Int(n)) => *n as u64,
                _ => 0,
            };
            tools::mount_line(&name, number("size"), number("used"), number("free"), &text("path"))
        }
        // The same line as plain `service list`.
        ("service", _) => {
            format!("{name:<16} {:<10} {:>7} {}", text("state"), text("pid"), text("command"))
        }
        // Objects of a template. Only the reference of a resource leaves the shell.
        (kind, style) if kind.starts_with(|c: char| c.is_ascii_uppercase()) => {
            match e.fields.get("ref") {
                Some(reference) if style != Style::Table => reference.text().unwrap_or_default(),
                _ => {
                    let all = e.fields.keys().map(|key| format!("{key}={}", text(key)));
                    all.collect::<Vec<_>>().join("\t")
                }
            }
        }
        (_, Style::Name) => name,
        (_, Style::Long) => format!("{} {:>8} {name}", text("mode"), text("size")),
        (_, Style::Path) => text("path"),
        (_, Style::Table) => format!("{name}\t{}\t{}", text("size"), text("path")),
    }
}

impl Shell {
    pub fn select(&mut self, items: Vec<Envelope>, pred: &Expr) -> Result<Vec<Envelope>, Failure> {
        let mut out = Vec::new();
        for e in items {
            if self.eval(pred, Some(&e))?.truthy()? {
                out.push(e);
            }
        }
        Ok(out)
    }
}

/// `2`, `2-4`, `2,5` and combinations; None when `arg` is not an index list.
fn indices(arg: &str) -> Option<Vec<(usize, usize)>> {
    arg.split(',')
        .map(|part| {
            let (from, to) = part.split_once('-').unwrap_or((part, part));
            Some((from.parse().ok()?, to.parse().ok()?))
        })
        .collect()
}

/// Items at 1-based `args`; None when some argument is not an index list.
pub fn by_index(items: &[Envelope], args: &[String]) -> Option<Result<Vec<Envelope>, String>> {
    let ranges: Vec<_> = args.iter().map(|a| indices(a)).collect::<Option<Vec<_>>>()?.concat();
    let mut out = Vec::new();
    for (from, to) in ranges {
        match from.checked_sub(1).and_then(|start| items.get(start..to)) {
            Some(slice) if !slice.is_empty() => out.extend_from_slice(slice),
            _ => {
                let range = if from == to { from.to_string() } else { format!("{from}-{to}") };
                return Some(Err(format!("no item {range} in the listing (1-{})", items.len())));
            }
        }
    }
    Some(Ok(out))
}

pub fn from_path(arg: &str) -> Result<Envelope, String> {
    let meta = std::fs::metadata(arg).map_err(|e| format!("{arg}: {e}"))?;
    let path = std::path::absolute(arg).map_err(|e| format!("{arg}: {e}"))?;
    let name = path.file_name().unwrap_or(Path::new("/").as_os_str());
    Ok(Envelope {
        kind: if meta.is_dir() { "dir" } else { "file" }.into(),
        fields: [
            ("name".to_string(), Value::Str(name.to_string_lossy().into_owned())),
            ("path".to_string(), Value::Str(path.to_string_lossy().into_owned())),
            ("size".to_string(), Value::Int(meta.len() as i64)),
        ]
        .into(),
        children: Vec::new(),
    })
}
