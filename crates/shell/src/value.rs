use std::collections::BTreeMap;

use crate::ir::Envelope;

#[derive(Debug, Clone, PartialEq)]
pub enum Value {
    Int(i64),
    Str(String),
    Bool(bool),
    List(Vec<Value>),
    Map(BTreeMap<String, Value>),
    /// Data object (SPEC `File`, `dir-entry`, `package`, …).
    Obj(Envelope),
}

impl Value {
    pub fn type_name(&self) -> &'static str {
        match self {
            Value::Int(_) => "Int",
            Value::Str(_) => "String",
            Value::Bool(_) => "Bool",
            Value::List(_) => "List",
            Value::Map(_) => "Map",
            Value::Obj(_) => "object",
        }
    }

    /// Text form for arguments and strings; only scalars have one.
    pub fn text(&self) -> Result<String, String> {
        match self {
            Value::Int(n) => Ok(n.to_string()),
            Value::Str(s) => Ok(s.clone()),
            Value::Bool(b) => Ok(b.to_string()),
            Value::Obj(_) => Err("cannot use an object as text; pick a field, e.g. ${x.path}".into()),
            other => Err(format!("cannot use a {} as text", other.type_name())),
        }
    }

    pub fn truthy(&self) -> Result<bool, String> {
        match self {
            Value::Bool(b) => Ok(*b),
            other => Err(format!("expected a Bool condition, got {}", other.type_name())),
        }
    }
}
