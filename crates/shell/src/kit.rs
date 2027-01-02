//! Functions, object templates and `.kit` modules (SPEC §11).

use std::collections::{BTreeMap, HashMap, HashSet};
use std::fs;
use std::mem;
use std::path::{Path, PathBuf};
use std::rc::Rc;

use crate::exec::{Failure, Shell, Stop};
use crate::ir::Envelope;
use crate::parse::{self, Function, ParseError, Stmt, StmtKind, Template};
use crate::value::Value;

const KITS: &str = "/lib/chitin/kits";

/// Calls use the real stack (8 MB on Linux). This leaves room for the deepest allowed expression.
const MAX_STACK: usize = 4 << 20;

/// What the top level of a script, a kit or the interactive session defines.
#[derive(Clone, Default)]
pub struct Scope {
    pub vars: HashMap<String, Value>,
    pub calls: HashMap<String, Callable>,
    pub kits: HashMap<String, Rc<Scope>>,
    exported_vars: HashSet<String>,
    exported_calls: HashSet<String>,
    /// The kit's path; empty for the script itself.
    origin: String,
    /// Where `import` looks first; empty is the current directory.
    pub dir: PathBuf,
}

#[derive(Clone)]
pub enum Callable {
    Fn(Rc<Function>),
    Object(Rc<Template>),
}

impl Scope {
    pub fn constant(&self, kit: &str, name: &str) -> Option<Result<Value, String>> {
        let scope = self.kits.get(kit)?;
        let value = scope.vars.get(name).filter(|_| scope.exported_vars.contains(name));
        Some(value.cloned().ok_or_else(|| format!("kit '{kit}' exports no value '{name}'")))
    }
}

impl Shell {
    pub fn define(&mut self, name: &str, callable: Callable) {
        Rc::make_mut(&mut self.scope).calls.insert(name.into(), callable);
    }

    pub fn export(&mut self, stmt: &Stmt) -> Result<(), String> {
        if self.scope.origin.is_empty() {
            return Err("export: only a .kit can export".into());
        }
        let scope = Rc::make_mut(&mut self.scope);
        match &stmt.kind {
            StmtKind::Let(name, _) => scope.exported_vars.insert(name.clone()),
            StmtKind::Fn(name, _) | StmtKind::Object(name, _) => {
                scope.exported_calls.insert(name.clone())
            }
            _ => return Err("export: expected let, fn or object".into()),
        };
        Ok(())
    }

    /// None: the function ended without `return value`.
    pub fn call(
        &mut self,
        kit: Option<&str>,
        name: &str,
        args: Vec<Value>,
    ) -> Result<Option<Value>, Failure> {
        let scope = match kit {
            None => None,
            Some(kit) => match self.scope.kits.get(kit) {
                Some(scope) => Some(scope.clone()),
                None => return Err(format!("no kit '{kit}'; add: import {kit}").into()),
            },
        };
        let callable = match &scope {
            None => self.scope.calls.get(name),
            Some(scope) => scope.calls.get(name).filter(|_| scope.exported_calls.contains(name)),
        };
        let function = match (callable.cloned(), kit) {
            (Some(Callable::Fn(f)), _) => f,
            (Some(Callable::Object(t)), _) => return Ok(Some(build(name, &t, args)?)),
            (None, None) => return Ok(Some(native(name, &args)?)),
            (None, Some(kit)) => return Err(format!("kit '{kit}' exports no function '{name}'").into()),
        };
        if function.params.len() != args.len() {
            let (want, got) = (function.params.len(), args.len());
            return Err(format!("{name}: expected {want} arguments, got {got}").into());
        }
        if self.stack.abs_diff(stack_position()) > MAX_STACK {
            return Err(format!("{name}: calls are nested too deeply").into());
        }
        let locals = function.params.iter().cloned().zip(args).collect();
        let caller_locals = self.locals.replace(locals);
        let caller = scope.map(|scope| mem::replace(&mut self.scope, scope));
        self.status = 0;
        let result = self.block(&function.body);
        self.locals = caller_locals;
        let origin = match caller {
            Some(caller) => mem::replace(&mut self.scope, caller).origin.clone(),
            None => String::new(),
        };
        match result {
            Ok(()) => Ok(None),
            Err(Stop::Return(value)) => Ok(value),
            Err(stop) => Err(located(stop, &origin)),
        }
    }

    /// `import name` looks next to the importing file, then in `/lib/chitin/kits`.
    /// `import "path/x.kit"` is relative to the importing file.
    pub fn import(&mut self, target: &str) -> Result<(), Failure> {
        let name = parse::kit_name(target);
        let found = if target.ends_with(".kit") {
            vec![self.scope.dir.join(target)]
        } else {
            let file = format!("{name}.kit");
            vec![self.scope.dir.join(&file), Path::new(KITS).join(&file)]
        };
        let Some(path) = found.iter().find_map(|p| fs::canonicalize(p).ok()) else {
            let tried: Vec<_> = found.iter().map(|p| p.display().to_string()).collect();
            return Err(format!("import: no kit '{name}' (looked for {})", tried.join(", ")).into());
        };
        let kit = match self.kits.get(&path) {
            Some(kit) => kit.clone(),
            None => self.load(path)?,
        };
        let kits = &mut Rc::make_mut(&mut self.scope).kits;
        match kits.get(name) {
            Some(other) if !Rc::ptr_eq(other, &kit) => {
                Err(format!("import: another kit named '{name}' is already imported").into())
            }
            _ => {
                kits.insert(name.into(), kit);
                Ok(())
            }
        }
    }

    fn load(&mut self, path: PathBuf) -> Result<Rc<Scope>, Failure> {
        let origin = path.display().to_string();
        if let Some(start) = self.loading.iter().position(|p| *p == path) {
            let mut chain: Vec<_> = self.loading[start..].iter().map(|p| p.display().to_string()).collect();
            chain.push(origin);
            return Err(format!("circular import: {}", chain.join(" -> ")).into());
        }
        let src = fs::read_to_string(&path).map_err(|e| format!("{origin}: {e}"))?;
        let program = parse::parse(&src, &mut HashSet::new())
            .map_err(|ParseError { line, col, msg, .. }| format!("{origin}:{line}:{col}: {msg}"))?;
        for stmt in &program {
            if let StmtKind::If(..) | StmtKind::While(..) | StmtKind::For(..) | StmtKind::Pipe(_) = stmt.kind {
                let line = stmt.line;
                return Err(format!("{origin}:{line}: a .kit holds only import, let, fn and object").into());
            }
        }
        let scope = Scope {
            origin: origin.clone(),
            dir: path.parent().unwrap_or(Path::new("/")).to_path_buf(),
            ..Scope::default()
        };
        let importer = mem::replace(&mut self.scope, Rc::new(scope));
        self.loading.push(path.clone());
        let result = self.block(&program);
        self.loading.pop();
        let kit = mem::replace(&mut self.scope, importer);
        result.map_err(|stop| located(stop, &origin))?;
        self.kits.insert(path, kit.clone());
        Ok(kit)
    }
}

pub fn stack_position() -> usize {
    let marker = 0u8;
    std::hint::black_box(&marker) as *const u8 as usize
}

/// An error inside a kit names the kit's line; the caller adds its own in front.
fn located(stop: Stop, origin: &str) -> Failure {
    match stop {
        Stop::Error { line, msg, .. } if !origin.is_empty() => {
            Failure::Fatal(format!("{origin}:{line}: {msg}"))
        }
        stop => Failure::Stop(stop),
    }
}

/// `Note({title: "x", size: 3})`
fn build(name: &str, template: &Template, args: Vec<Value>) -> Result<Value, String> {
    let Ok([Value::Map(mut given)]) = <[Value; 1]>::try_from(args) else {
        return Err(format!("{name}: expected one map, e.g. {name}({{field: value}})"));
    };
    let mut fields = BTreeMap::new();
    for (field, want) in &template.fields {
        let value = given.remove(field).ok_or_else(|| format!("{name}: missing field '{field}'"))?;
        if value.type_name() != want {
            return Err(format!("{name}.{field}: expected {want}, got {}", value.type_name()));
        }
        fields.insert(field.clone(), value);
    }
    if let Some(field) = given.keys().next() {
        return Err(format!("{name}: unknown field '{field}'"));
    }
    Ok(Value::Obj(Envelope { kind: name.into(), fields, children: Vec::new() }))
}

/// The few functions that the language itself cannot express.
fn native(name: &str, args: &[Value]) -> Result<Value, String> {
    let count = |n: usize| Value::Int(n as i64);
    Ok(match (name, args) {
        ("len", [Value::Str(s)]) => count(s.chars().count()),
        ("len", [Value::List(l)]) => count(l.len()),
        ("len", [Value::Map(m)]) => count(m.len()),
        ("trim", [Value::Str(s)]) => Value::Str(s.trim().into()),
        ("split", [Value::Str(_), Value::Str(by)]) if by.is_empty() => {
            return Err("split: the separator is empty".into());
        }
        ("split", [Value::Str(s), Value::Str(by)]) => {
            Value::List(s.split(by.as_str()).map(|p| Value::Str(p.into())).collect())
        }
        ("int", [Value::Str(s)]) => match s.trim().parse() {
            Ok(n) => Value::Int(n),
            Err(_) => return Err(format!("int: not a whole number: '{s}'")),
        },
        ("exists", [Value::Str(path)]) => Value::Bool(Path::new(path).exists()),
        ("len" | "trim" | "split" | "int" | "exists", _) => {
            let got: Vec<_> = args.iter().map(Value::type_name).collect();
            return Err(format!("{name}: cannot take ({})", got.join(", ")));
        }
        _ => return Err(format!("unknown function '{name}'")),
    })
}
