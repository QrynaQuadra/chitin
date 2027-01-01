use std::io::{self, Write};

use crate::ir::{parse_jsonl, Envelope, FieldValue};
use crate::session;

pub fn is_object_builtin(name: &str) -> bool {
    matches!(name, "filter" | "show" | "open" | "pick")
}

pub fn pipeline_needs_object_mode(commands: &[crate::parse::CommandLine]) -> bool {
    commands.iter().any(|c| is_object_builtin(&c.words[0]))
}

pub fn filter_objects(list: &[Envelope], expr: &str) -> Result<Vec<Envelope>, String> {
    let expr = expr.trim();
    if expr.is_empty() {
        return Err("chitin: filter: empty expression".into());
    }
    let pred = parse_filter_expr(expr)?;
    Ok(list
        .iter()
        .filter(|e| pred(e))
        .cloned()
        .collect())
}

struct FilterPred {
    field: String,
    op: CmpOp,
    value: FilterRhs,
}

#[derive(Clone, Copy)]
enum CmpOp {
    Gt,
    Lt,
    Ge,
    Le,
    Eq,
    Ne,
}

#[derive(Clone)]
enum FilterRhs {
    Int(i64),
    Str(String),
}

fn parse_filter_expr(expr: &str) -> Result<impl Fn(&Envelope) -> bool, String> {
    let pred = parse_filter_struct(expr)?;
    let field = pred.field;
    let op = pred.op;
    let value = pred.value;
    Ok(move |e: &Envelope| compare_envelope(e, &field, op, &value))
}

fn parse_filter_struct(expr: &str) -> Result<FilterPred, String> {
    let expr = expr.split_whitespace().collect::<Vec<_>>();
    if expr.len() < 3 {
        return Err(format!(
            "chitin: filter: expected '<field> <op> <value>', got '{expr:?}'"
        ));
    }
    let field = expr[0].to_string();
    let op = match expr[1] {
        ">" => CmpOp::Gt,
        "<" => CmpOp::Lt,
        ">=" => CmpOp::Ge,
        "<=" => CmpOp::Le,
        "==" | "=" => CmpOp::Eq,
        "!=" => CmpOp::Ne,
        other => return Err(format!("chitin: filter: unknown operator '{other}'")),
    };
    let rhs_raw = expr[2..].join(" ");
    let value = if rhs_raw.starts_with('"') && rhs_raw.ends_with('"') && rhs_raw.len() >= 2 {
        FilterRhs::Str(rhs_raw[1..rhs_raw.len() - 1].to_string())
    } else if let Ok(n) = rhs_raw.parse::<i64>() {
        FilterRhs::Int(n)
    } else {
        FilterRhs::Str(rhs_raw)
    };
    Ok(FilterPred { field, op, value })
}

fn compare_envelope(e: &Envelope, field: &str, op: CmpOp, rhs: &FilterRhs) -> bool {
    match rhs {
        FilterRhs::Int(want) => {
            let Some(got) = e.field_i64(field) else {
                return false;
            };
            match op {
                CmpOp::Gt => got > *want,
                CmpOp::Lt => got < *want,
                CmpOp::Ge => got >= *want,
                CmpOp::Le => got <= *want,
                CmpOp::Eq => got == *want,
                CmpOp::Ne => got != *want,
            }
        }
        FilterRhs::Str(want) => {
            let got = e.field_str(field).unwrap_or("");
            match op {
                CmpOp::Eq => got == want,
                CmpOp::Ne => got != want,
                _ => false,
            }
        }
    }
}

pub fn show_objects(list: &[Envelope]) -> io::Result<()> {
    let mut out = io::stdout();
    for e in list {
        match e.kind.as_str() {
            "dir-entry" => {
                let name = e.field_str("name").unwrap_or("?");
                let size = e.field_i64("size").unwrap_or(0);
                let path = e.field_str("path").unwrap_or("");
                writeln!(out, "{name}\t{size}\t{path}")?;
            }
            other => writeln!(
                out,
                "{} {}",
                other,
                e.field_str("name").unwrap_or("-")
            )?,
        }
    }
    Ok(())
}

pub fn render_listing_text(list: &[Envelope]) {
    for e in list {
        if e.kind != "dir-entry" {
            continue;
        }
        let name = e.field_str("name").unwrap_or("?");
        println!("{name}");
    }
}

pub fn run_open(args: &[String]) -> i32 {
    if args.is_empty() {
        eprintln!("chitin: open: missing index or path");
        return 1;
    }
    let arg = &args[0];
    if let Ok(idx) = arg.parse::<usize>() {
        match session::last_get(idx) {
            Some(e) => {
                if let Some(path) = e.field_str("path") {
                    println!("{path}");
                    return 0;
                }
            }
            None => {
                eprintln!(
                    "chitin: open: no item {idx} in $last (len {})",
                    session::last_len()
                );
                return 1;
            }
        }
    }
    println!("{arg}");
    0
}

pub fn run_pick(args: &[String]) -> i32 {
    if args.is_empty() {
        eprintln!("chitin: pick: missing indices");
        return 1;
    }
    if args[0] == "where" {
        eprintln!("chitin: pick where: not implemented in this milestone");
        return 1;
    }
    let mut indices = Vec::new();
    for a in args {
        let idx: usize = match a.parse() {
            Ok(n) => n,
            Err(_) => {
                eprintln!("chitin: pick: invalid index '{a}'");
                return 1;
            }
        };
        indices.push(idx);
    }
    session::set_pick(indices);
    0
}

pub fn ingest_chitin_stdout(data: &str) -> Result<Vec<Envelope>, String> {
    parse_jsonl(data)
}

pub fn envelope_display_name(e: &Envelope) -> String {
    e.field_str("name")
        .map(String::from)
        .unwrap_or_else(|| e.kind.clone())
}

#[allow(dead_code)]
pub fn set_field(envelope: &mut Envelope, key: &str, val: FieldValue) {
    envelope.fields.insert(key.to_string(), val);
}