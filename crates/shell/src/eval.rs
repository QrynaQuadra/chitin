//! Expression evaluation for `.chi` and `filter` predicates.

use std::cmp::Ordering;

use crate::exec::Shell;
use crate::ir::Envelope;
use crate::parse::{Expr, Op, Part};
use crate::value::Value;

impl Shell {
    /// `row` is the object a `filter` predicate is tested on; its fields win over variables.
    pub fn eval(&self, e: &Expr, row: Option<&Envelope>) -> Result<Value, String> {
        Ok(match e {
            Expr::Int(n) => Value::Int(*n),
            Expr::Bool(b) => Value::Bool(*b),
            Expr::Text(parts) => Value::Str(self.join(parts, row)?),
            Expr::List(items) => {
                Value::List(items.iter().map(|i| self.eval(i, row)).collect::<Result<_, _>>()?)
            }
            Expr::Map(items) => Value::Map(
                items
                    .iter()
                    .map(|(k, v)| Ok((k.clone(), self.eval(v, row)?)))
                    .collect::<Result<_, String>>()?,
            ),
            Expr::Name(name) => match row.and_then(|r| r.fields.get(name)).or(self.vars.get(name)) {
                Some(v) => v.clone(),
                None if row.is_some() => {
                    return Err(format!("no field or variable '{name}' (quote it if it is text)"));
                }
                None => return Err(format!("undefined variable '{name}'")),
            },
            Expr::Dollar(name) => self
                .dollar(name)
                .ok_or_else(|| format!("undefined variable '${name}'"))?,
            Expr::Field(base, field) => member(self.eval(base, row)?, field)?,
            Expr::Index(base, index) => match (self.eval(base, row)?, self.eval(index, row)?) {
                (Value::List(items), Value::Int(n)) => usize::try_from(n)
                    .ok()
                    .and_then(|n| n.checked_sub(1))
                    .and_then(|n| items.get(n).cloned())
                    .ok_or_else(|| format!("no item {n} in a list of {} (1-based)", items.len()))?,
                (base, Value::Str(key)) => member(base, &key)?,
                (base, index) => {
                    let (b, i) = (base.type_name(), index.type_name());
                    return Err(format!("cannot index {b} with {i}"));
                }
            },
            Expr::Not(e) => Value::Bool(!self.eval(e, row)?.truthy()?),
            Expr::Neg(e) => match self.eval(e, row)? {
                Value::Int(n) => Value::Int(n.checked_neg().ok_or("number overflow")?),
                v => return Err(format!("cannot negate {}", v.type_name())),
            },
            Expr::Bin(Op::And, a, b) => {
                Value::Bool(self.eval(a, row)?.truthy()? && self.eval(b, row)?.truthy()?)
            }
            Expr::Bin(Op::Or, a, b) => {
                Value::Bool(self.eval(a, row)?.truthy()? || self.eval(b, row)?.truthy()?)
            }
            Expr::Bin(op, a, b) => binary(*op, self.eval(a, row)?, self.eval(b, row)?)?,
        })
    }

    /// `$name`: session list, script variable, then environment.
    fn dollar(&self, name: &str) -> Option<Value> {
        let objects = |list: &[Envelope]| Value::List(list.iter().cloned().map(Value::Obj).collect());
        match name {
            "last" => Some(objects(&self.last)),
            "pick" => Some(objects(self.selection())),
            _ => self
                .vars
                .get(name)
                .cloned()
                .or_else(|| std::env::var(name).ok().map(Value::Str)),
        }
    }

    pub fn join(&self, parts: &[Part], row: Option<&Envelope>) -> Result<String, String> {
        let mut out = String::new();
        for part in parts {
            match part {
                Part::Lit(s) => out.push_str(s),
                // An unset environment variable is empty text, as in Phase 2.
                Part::Dollar(name) => match self.dollar(name) {
                    Some(v) => out.push_str(&v.text()?),
                    None => {}
                },
                Part::Expr(e) => out.push_str(&self.eval(e, row)?.text()?),
            }
        }
        Ok(out)
    }
}

fn member(base: Value, key: &str) -> Result<Value, String> {
    let (found, what) = match base {
        Value::Map(mut map) => (map.remove(key), "map"),
        Value::Obj(mut e) => match e.fields.remove(key) {
            None if key == "kind" => (Some(Value::Str(e.kind)), "object"),
            found => (found, "object"),
        },
        other => return Err(format!("{} has no field '{key}'", other.type_name())),
    };
    found.ok_or_else(|| format!("{what} has no field '{key}'"))
}

fn binary(op: Op, a: Value, b: Value) -> Result<Value, String> {
    let mismatch = || format!("cannot combine {} and {}", a.type_name(), b.type_name());
    if let Op::Add | Op::Sub | Op::Mul | Op::Div = op {
        return match (&a, &b) {
            (Value::Int(_), Value::Int(0)) if op == Op::Div => Err("division by zero".into()),
            (Value::Int(x), Value::Int(y)) => match op {
                Op::Add => x.checked_add(*y),
                Op::Sub => x.checked_sub(*y),
                Op::Mul => x.checked_mul(*y),
                _ => x.checked_div(*y),
            }
            .map(Value::Int)
            .ok_or_else(|| "number overflow".into()),
            (Value::Str(x), Value::Str(y)) if op == Op::Add => Ok(Value::Str(format!("{x}{y}"))),
            _ => Err(mismatch()),
        };
    }
    let order = match (&a, &b) {
        (Value::Int(x), Value::Int(y)) => x.cmp(y),
        (Value::Str(x), Value::Str(y)) => x.cmp(y),
        _ if a.type_name() == b.type_name() && matches!(op, Op::Eq | Op::Ne) => {
            if a == b { Ordering::Equal } else { Ordering::Less }
        }
        _ => return Err(format!("cannot compare {} with {}", a.type_name(), b.type_name())),
    };
    Ok(Value::Bool(match op {
        Op::Eq => order.is_eq(),
        Op::Ne => order.is_ne(),
        Op::Lt => order.is_lt(),
        Op::Le => order.is_le(),
        Op::Gt => order.is_gt(),
        _ => order.is_ge(),
    }))
}
