//! Envelope IR (SPEC §10.2): one JSON object per line between processes.

use std::collections::BTreeMap;

use crate::value::Value;

#[derive(Debug, Clone, PartialEq)]
pub struct Envelope {
    pub kind: String,
    pub fields: BTreeMap<String, Value>,
    pub children: Vec<Envelope>,
}

impl Envelope {
    pub fn str(&self, key: &str) -> Option<&str> {
        match self.fields.get(key) {
            Some(Value::Str(s)) => Some(s),
            _ => None,
        }
    }
}

pub fn parse_jsonl(data: &str) -> Result<Vec<Envelope>, String> {
    data.lines()
        .enumerate()
        .filter(|(_, line)| !line.trim().is_empty())
        .map(|(i, line)| {
            let mut json = Json { src: line, depth: 0 };
            let value = json.value().and_then(|v| match json.src.trim() {
                "" => to_envelope(v),
                _ => Err("text after object".into()),
            });
            value.map_err(|e| format!("object parse line {}: {e}", i + 1))
        })
        .collect()
}

fn to_envelope(v: Value) -> Result<Envelope, String> {
    let Value::Map(mut map) = v else {
        return Err("expected an object".into());
    };
    let Some(Value::Str(kind)) = map.remove("kind") else {
        return Err("missing kind".into());
    };
    let Some(Value::Map(fields)) = map.remove("fields") else {
        return Err("missing fields".into());
    };
    if fields.values().any(|v| matches!(v, Value::List(_) | Value::Map(_))) {
        return Err("fields must be string, number or bool".into());
    }
    let children = match map.remove("children") {
        None => Vec::new(),
        Some(Value::List(items)) => items.into_iter().map(to_envelope).collect::<Result<_, _>>()?,
        Some(_) => return Err("children must be a list".into()),
    };
    Ok(Envelope { kind, fields, children })
}

/// JSON reader for envelopes: integers only, no null (SPEC `Value`).
struct Json<'a> {
    src: &'a str,
    depth: usize,
}

impl Json<'_> {
    fn eat(&mut self, c: char) -> bool {
        self.src = self.src.trim_start();
        match self.src.strip_prefix(c) {
            Some(rest) => {
                self.src = rest;
                true
            }
            None => false,
        }
    }

    fn expect(&mut self, c: char) -> Result<(), String> {
        if self.eat(c) { Ok(()) } else { Err(format!("expected '{c}'")) }
    }

    fn value(&mut self) -> Result<Value, String> {
        self.depth += 1;
        if self.depth > 32 {
            return Err("nested too deeply".into());
        }
        let v = self.value_inner();
        self.depth -= 1;
        v
    }

    fn value_inner(&mut self) -> Result<Value, String> {
        if self.eat('"') {
            return self.string().map(Value::Str);
        }
        if self.eat('[') {
            let mut items = Vec::new();
            if !self.eat(']') {
                loop {
                    items.push(self.value()?);
                    if !self.eat(',') {
                        break;
                    }
                }
                self.expect(']')?;
            }
            return Ok(Value::List(items));
        }
        if self.eat('{') {
            let mut map = BTreeMap::new();
            if !self.eat('}') {
                loop {
                    self.expect('"')?;
                    let key = self.string()?;
                    self.expect(':')?;
                    map.insert(key, self.value()?);
                    if !self.eat(',') {
                        break;
                    }
                }
                self.expect('}')?;
            }
            return Ok(Value::Map(map));
        }
        self.src = self.src.trim_start();
        let end = self
            .src
            .find(|c: char| !c.is_ascii_alphanumeric() && !"+-.".contains(c))
            .unwrap_or(self.src.len());
        let (token, rest) = self.src.split_at(end);
        self.src = rest;
        match token {
            "true" => Ok(Value::Bool(true)),
            "false" => Ok(Value::Bool(false)),
            _ => token.parse().map(Value::Int).map_err(|_| format!("bad value '{token}'")),
        }
    }

    /// Body of a string; the opening quote is already consumed.
    fn string(&mut self) -> Result<String, String> {
        let mut out = String::new();
        let mut chars = self.src.chars();
        loop {
            match chars.next().ok_or("unterminated string")? {
                '"' => break,
                '\\' => match chars.next().ok_or("unterminated string")? {
                    'n' => out.push('\n'),
                    'r' => out.push('\r'),
                    't' => out.push('\t'),
                    'b' => out.push('\u{8}'),
                    'f' => out.push('\u{c}'),
                    c @ ('"' | '\\' | '/') => out.push(c),
                    'u' => {
                        let hex: String = chars.by_ref().take(4).collect();
                        // shortcut: no surrogate pairs; our producers write such characters as UTF-8.
                        let c = u32::from_str_radix(&hex, 16).ok().and_then(char::from_u32);
                        out.push(c.ok_or_else(|| format!("bad escape \\u{hex}"))?);
                    }
                    c => return Err(format!("bad escape \\{c}")),
                },
                c => out.push(c),
            }
        }
        self.src = chars.as_str();
        Ok(out)
    }
}
