//! Shared lexer/parser for the interactive shell and `.chi` scripts (SPEC §10.5).
//!
//! Scannerless on purpose: `>` is a redirect in a command but a comparison in an
//! expression (`filter size > 1024`), so the tokens depend on the context.

use std::collections::HashSet;

#[derive(Debug, Clone, PartialEq)]
pub enum Part {
    Lit(String),
    Dollar(String),
    Expr(Expr),
}

/// One command argument or double-quoted string: parts are joined as text.
pub type Word = Vec<Part>;

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Op {
    Or,
    And,
    Eq,
    Ne,
    Lt,
    Le,
    Gt,
    Ge,
    Add,
    Sub,
    Mul,
    Div,
}

#[derive(Debug, Clone, PartialEq)]
pub enum Expr {
    Int(i64),
    Bool(bool),
    Text(Word),
    List(Vec<Expr>),
    Map(Vec<(String, Expr)>),
    Name(String),
    Dollar(String),
    Field(Box<Expr>, String),
    Index(Box<Expr>, Box<Expr>),
    Not(Box<Expr>),
    Neg(Box<Expr>),
    Bin(Op, Box<Expr>, Box<Expr>),
}

#[derive(Debug, Clone, Default, PartialEq)]
pub struct Command {
    pub words: Vec<Word>,
    /// Predicate of `filter <expr>` and `pick where <expr>`.
    pub pred: Option<Expr>,
    pub stdin: Option<Word>,
    pub stdout: Option<Word>,
    pub append: bool,
}

pub type Pipeline = Vec<Command>;

#[derive(Debug, Clone, PartialEq)]
pub enum Source {
    Expr(Expr),
    Pipe(Pipeline),
}

#[derive(Debug, Clone, PartialEq)]
pub enum StmtKind {
    Let(String, Source),
    If(Source, Vec<Stmt>, Vec<Stmt>),
    While(Source, Vec<Stmt>),
    For(String, Source, Vec<Stmt>),
    Pipe(Pipeline),
}

#[derive(Debug, Clone, PartialEq)]
pub struct Stmt {
    pub line: usize,
    pub kind: StmtKind,
}

#[derive(Debug)]
pub struct ParseError {
    pub line: usize,
    pub col: usize,
    pub msg: String,
    /// Input ended inside a block, bracket or quote; more lines may complete it.
    pub incomplete: bool,
}

type Res<T> = Result<T, ParseError>;

/// Blocks, parentheses and operators recurse; PID 1's shell must not overflow its stack.
const MAX_DEPTH: usize = 300;

/// Parse a program. `vars` holds the variables known so far and gains new ones:
/// `let x = name …` is an expression when `name` is a variable, else a pipeline.
pub fn parse(src: &str, vars: &mut HashSet<String>) -> Res<Vec<Stmt>> {
    let mut p = Parser {
        chars: src.chars().collect(),
        pos: 0,
        vars,
        blocks: 0,
        brackets: 0,
        depth: 0,
        stop: None,
    };
    p.stmts()
}

struct Parser<'a> {
    chars: Vec<char>,
    pos: usize,
    vars: &'a mut HashSet<String>,
    blocks: usize,
    /// Inside ( [ or { of an expression newlines are plain whitespace.
    brackets: usize,
    depth: usize,
    /// Ends a pipeline used as a header: `)` of if/while, `{` of for.
    stop: Option<char>,
}

fn is_name_start(c: char) -> bool {
    c.is_ascii_alphabetic() || c == '_'
}

fn is_name_char(c: char) -> bool {
    c.is_ascii_alphanumeric() || c == '_'
}

impl Parser<'_> {
    fn peek(&self) -> Option<char> {
        self.chars.get(self.pos).copied()
    }

    fn at(&self, offset: usize) -> Option<char> {
        self.chars.get(self.pos + offset).copied()
    }

    fn eat(&mut self, c: char) -> bool {
        let hit = self.peek() == Some(c);
        self.pos += hit as usize;
        hit
    }

    fn line(&self) -> usize {
        1 + self.chars[..self.pos].iter().filter(|c| **c == '\n').count()
    }

    fn err<T>(&self, msg: impl Into<String>) -> Res<T> {
        let before = &self.chars[..self.pos];
        let col = 1 + before.iter().rev().take_while(|c| **c != '\n').count();
        Err(ParseError {
            line: self.line(),
            col,
            msg: msg.into(),
            incomplete: self.pos >= self.chars.len(),
        })
    }

    fn expect(&mut self, c: char) -> Res<()> {
        if self.eat(c) {
            return Ok(());
        }
        match self.peek() {
            Some(got) => self.err(format!("expected '{c}', got '{}'", got.escape_default())),
            None => self.err(format!("expected '{c}' before end of input")),
        }
    }

    fn enter(&mut self) -> Res<()> {
        self.depth += 1;
        if self.depth > MAX_DEPTH {
            return Err(ParseError {
                incomplete: false,
                ..self.err::<()>("nested too deeply").unwrap_err()
            });
        }
        Ok(())
    }

    fn blanks(&mut self) {
        while let Some(c) = self.peek() {
            if c == '#' && (self.pos == 0 || self.chars[self.pos - 1].is_whitespace()) {
                while self.peek().is_some_and(|c| c != '\n') {
                    self.pos += 1;
                }
            } else if c == ' ' || c == '\t' || c == '\r' || (c == '\n' && self.brackets > 0) {
                self.pos += 1;
            } else {
                break;
            }
        }
    }

    /// Blanks plus statement separators.
    fn gaps(&mut self) {
        loop {
            self.blanks();
            if !matches!(self.peek(), Some('\n' | ';')) {
                break;
            }
            self.pos += 1;
        }
    }

    fn name(&mut self) -> Option<String> {
        if !self.peek().is_some_and(is_name_start) {
            return None;
        }
        let start = self.pos;
        while self.peek().is_some_and(is_name_char) {
            self.pos += 1;
        }
        Some(self.chars[start..self.pos].iter().collect())
    }

    /// Consume `word` when it stands alone at the cursor.
    fn keyword(&mut self, word: &str) -> bool {
        let start = self.pos;
        if self.name().as_deref() == Some(word) {
            return true;
        }
        self.pos = start;
        false
    }

    // --- statements ---

    fn stmts(&mut self) -> Res<Vec<Stmt>> {
        let mut out = Vec::new();
        loop {
            self.gaps();
            match self.peek() {
                None => return Ok(out),
                Some('}') if self.blocks > 0 => return Ok(out),
                _ => {}
            }
            let line = self.line();
            out.push(Stmt { line, kind: self.stmt()? });
            self.blanks();
            match self.peek() {
                None | Some('\n' | ';') => {}
                Some('}') if self.blocks > 0 => {}
                Some(c) => return self.err(format!("unexpected '{c}'")),
            }
        }
    }

    fn block(&mut self) -> Res<Vec<Stmt>> {
        self.blanks();
        self.expect('{')?;
        self.enter()?;
        let (stop, brackets) = (self.stop.take(), std::mem::take(&mut self.brackets));
        self.blocks += 1;
        let body = self.stmts()?;
        self.expect('}')?;
        self.blocks -= 1;
        self.depth -= 1;
        (self.stop, self.brackets) = (stop, brackets);
        Ok(body)
    }

    fn stmt(&mut self) -> Res<StmtKind> {
        if self.keyword("let") {
            self.blanks();
            let Some(name) = self.name() else {
                return self.err("let: expected a variable name");
            };
            self.blanks();
            self.expect('=')?;
            let value = self.source()?;
            self.vars.insert(name.clone());
            return Ok(StmtKind::Let(name, value));
        }
        if self.keyword("if") {
            return self.if_rest();
        }
        if self.keyword("while") {
            let cond = self.condition()?;
            return Ok(StmtKind::While(cond, self.block()?));
        }
        if self.keyword("for") {
            self.blanks();
            let Some(name) = self.name() else {
                return self.err("for: expected a variable name");
            };
            self.blanks();
            if !self.keyword("in") {
                return self.err("for: expected 'in'");
            }
            let outer = self.stop.replace('{');
            let list = self.source()?;
            self.stop = outer;
            self.vars.insert(name.clone());
            return Ok(StmtKind::For(name, list, self.block()?));
        }
        for word in ["fn", "import"] {
            let start = self.pos;
            if self.keyword(word) && self.peek() == Some(' ') {
                return self.err(format!("'{word}' is not available before Phase 3.6"));
            }
            self.pos = start;
        }
        Ok(StmtKind::Pipe(self.pipeline()?))
    }

    fn if_rest(&mut self) -> Res<StmtKind> {
        let cond = self.condition()?;
        let then = self.block()?;
        let after = self.pos;
        self.gaps();
        if !self.keyword("else") {
            self.pos = after;
            return Ok(StmtKind::If(cond, then, Vec::new()));
        }
        self.blanks();
        let line = self.line();
        if self.keyword("if") {
            self.enter()?;
            let kind = self.if_rest()?;
            self.depth -= 1;
            return Ok(StmtKind::If(cond, then, vec![Stmt { line, kind }]));
        }
        Ok(StmtKind::If(cond, then, self.block()?))
    }

    fn condition(&mut self) -> Res<Source> {
        self.blanks();
        self.expect('(')?;
        let outer = self.stop.replace(')');
        self.brackets += 1;
        let cond = self.source()?;
        self.blanks();
        self.brackets -= 1;
        self.stop = outer;
        self.expect(')')?;
        Ok(cond)
    }

    /// Right-hand side of let/if/while/for: a value or an embedded pipeline.
    fn source(&mut self) -> Res<Source> {
        self.blanks();
        let start = self.pos;
        let is_expr = match self.peek() {
            None => return self.err("expected a value or a command"),
            Some('"' | '\'' | '[' | '(' | '$') => true,
            Some('{') => self.stop != Some('{'),
            Some('-') => self.at(1).is_some_and(|c| c.is_ascii_digit() || is_name_start(c)),
            Some(c) if c.is_ascii_digit() => true,
            _ => {
                let name = self.name().unwrap_or_default();
                self.pos = start;
                matches!(name.as_str(), "true" | "false" | "not") || self.vars.contains(&name)
            }
        };
        if is_expr {
            Ok(Source::Expr(self.expr()?))
        } else {
            Ok(Source::Pipe(self.pipeline()?))
        }
    }

    // --- commands ---

    fn pipeline(&mut self) -> Res<Pipeline> {
        let mut out = vec![self.command()?];
        while self.eat('|') {
            // A pipeline may continue on the next line after `|`.
            loop {
                self.blanks();
                if !self.eat('\n') {
                    break;
                }
            }
            out.push(self.command()?);
        }
        Ok(out)
    }

    fn command(&mut self) -> Res<Command> {
        let mut cmd = Command::default();
        loop {
            self.blanks();
            match self.peek() {
                None | Some('|' | ';' | '\n') => break,
                Some('}') if self.blocks > 0 => break,
                Some(c) if self.stop == Some(c) => break,
                Some('<') => {
                    self.pos += 1;
                    cmd.stdin = Some(self.redirect_path()?);
                    continue;
                }
                Some('>') => {
                    self.pos += 1;
                    cmd.append = self.eat('>');
                    cmd.stdout = Some(self.redirect_path()?);
                    continue;
                }
                _ => {}
            }
            let word = self.word()?;
            if word == [Part::Lit("&&".into())] {
                return self.err("'&&' is not supported; use if (command) { … }");
            }
            cmd.words.push(word);
            let lit = |i: usize| match cmd.words.get(i).map(Vec::as_slice) {
                Some([Part::Lit(s)]) => s.as_str(),
                _ => "",
            };
            let takes_pred = match cmd.words.len() {
                1 => lit(0) == "filter",
                2 => lit(0) == "pick" && lit(1) == "where",
                _ => false,
            };
            if takes_pred {
                self.blanks();
                if matches!(self.peek(), None | Some('|' | ';' | '\n')) {
                    return Err(ParseError {
                        incomplete: false,
                        ..self
                            .err::<()>(format!("{}: expected a condition, e.g. size > 1024", lit(0)))
                            .unwrap_err()
                    });
                }
                cmd.pred = Some(self.expr()?);
            }
        }
        if cmd.words.is_empty() {
            return self.err("missing command");
        }
        Ok(cmd)
    }

    fn redirect_path(&mut self) -> Res<Word> {
        self.blanks();
        let word = self.word()?;
        if word.is_empty() {
            return Err(ParseError {
                incomplete: false,
                ..self.err::<()>("expected path after redirection").unwrap_err()
            });
        }
        Ok(word)
    }

    fn word(&mut self) -> Res<Word> {
        let mut parts = Word::new();
        while let Some(c) = self.peek() {
            match c {
                c if c.is_whitespace() => break,
                '|' | ';' | '<' | '>' => break,
                ')' if self.stop == Some(')') => break,
                '\'' => {
                    let s = self.single_quoted()?;
                    push_lit(&mut parts, &s);
                }
                '"' => {
                    let quoted = self.double_quoted()?;
                    parts.extend(quoted);
                }
                '\\' => {
                    self.pos += 1;
                    let Some(c) = self.peek() else {
                        return self.err("expected a character after '\\'");
                    };
                    push_lit(&mut parts, &c.to_string());
                    self.pos += 1;
                }
                '$' => self.dollar(&mut parts)?,
                c => {
                    push_lit(&mut parts, &c.to_string());
                    self.pos += 1;
                }
            }
        }
        Ok(parts)
    }

    fn single_quoted(&mut self) -> Res<String> {
        self.pos += 1;
        let start = self.pos;
        while self.peek().is_some_and(|c| c != '\'') {
            self.pos += 1;
        }
        let s = self.chars[start..self.pos].iter().collect();
        self.expect('\'')?;
        Ok(s)
    }

    /// Always yields at least one part, so `""` stays an (empty) argument.
    fn double_quoted(&mut self) -> Res<Word> {
        self.pos += 1;
        let mut parts = vec![Part::Lit(String::new())];
        loop {
            match self.peek() {
                None => return self.err("unterminated string"),
                Some('"') => {
                    self.pos += 1;
                    return Ok(parts);
                }
                Some('$') => self.dollar(&mut parts)?,
                Some('\\') => {
                    self.pos += 1;
                    let text = match self.peek() {
                        None => return self.err("unterminated string"),
                        Some('n') => "\n".to_string(),
                        Some('t') => "\t".to_string(),
                        Some(c @ ('"' | '\\' | '$')) => c.to_string(),
                        Some(c) => format!("\\{c}"),
                    };
                    push_lit(&mut parts, &text);
                    self.pos += 1;
                }
                Some(c) => {
                    push_lit(&mut parts, &c.to_string());
                    self.pos += 1;
                }
            }
        }
    }

    /// `$name`, `${expr}` or a literal `$`.
    fn dollar(&mut self, parts: &mut Word) -> Res<()> {
        self.pos += 1;
        if self.eat('{') {
            self.brackets += 1;
            let e = self.expr()?;
            self.blanks();
            self.brackets -= 1;
            self.expect('}')?;
            parts.push(Part::Expr(e));
        } else if let Some(name) = self.name() {
            parts.push(Part::Dollar(name));
        } else {
            push_lit(parts, "$");
        }
        Ok(())
    }

    // --- expressions ---

    fn expr(&mut self) -> Res<Expr> {
        self.binary(0)
    }

    fn binary(&mut self, level: usize) -> Res<Expr> {
        if level == 5 {
            return self.unary();
        }
        self.enter()?;
        let mut left = if level == 2 && { self.blanks(); self.keyword("not") } {
            // `not a == b` negates the whole comparison.
            Expr::Not(Box::new(self.binary(2)?))
        } else {
            self.binary(level + 1)?
        };
        while let Some(op) = self.operator(level) {
            let right = self.binary(level + 1)?;
            left = Expr::Bin(op, Box::new(left), Box::new(right));
            if level == 2 && self.operator(2).is_some() {
                return self.err("comparisons cannot be chained; use 'and'");
            }
        }
        self.depth -= 1;
        Ok(left)
    }

    fn operator(&mut self, level: usize) -> Option<Op> {
        self.blanks();
        let (c, next) = (self.peek()?, self.at(1));
        let (op, len) = match (level, c, next) {
            (0, 'o', _) => return self.keyword("or").then_some(Op::Or),
            (1, 'a', _) => return self.keyword("and").then_some(Op::And),
            (2, '=', Some('=')) => (Op::Eq, 2),
            (2, '!', Some('=')) => (Op::Ne, 2),
            (2, '<', Some('=')) => (Op::Le, 2),
            (2, '>', Some('=')) => (Op::Ge, 2),
            (2, '<', _) => (Op::Lt, 1),
            (2, '>', _) => (Op::Gt, 1),
            (3, '+', _) => (Op::Add, 1),
            (3, '-', _) => (Op::Sub, 1),
            (4, '*', _) => (Op::Mul, 1),
            (4, '/', _) => (Op::Div, 1),
            _ => return None,
        };
        self.pos += len;
        Some(op)
    }

    fn unary(&mut self) -> Res<Expr> {
        self.blanks();
        if self.eat('-') {
            self.enter()?;
            let e = self.unary()?;
            self.depth -= 1;
            return Ok(Expr::Neg(Box::new(e)));
        }
        let mut e = self.primary()?;
        loop {
            if self.eat('.') {
                let Some(field) = self.name() else {
                    return self.err("expected a field name after '.'");
                };
                e = Expr::Field(Box::new(e), field);
            } else if self.eat('[') {
                self.brackets += 1;
                let i = self.expr()?;
                self.blanks();
                self.brackets -= 1;
                self.expect(']')?;
                e = Expr::Index(Box::new(e), Box::new(i));
            } else {
                return Ok(e);
            }
        }
    }

    fn primary(&mut self) -> Res<Expr> {
        match self.peek() {
            Some('"') => Ok(Expr::Text(self.double_quoted()?)),
            Some('\'') => Ok(Expr::Text(vec![Part::Lit(self.single_quoted()?)])),
            Some('$') => {
                self.pos += 1;
                match self.name() {
                    Some(name) => Ok(Expr::Dollar(name)),
                    None => self.err("expected a name after '$'"),
                }
            }
            Some('(') => {
                self.pos += 1;
                self.brackets += 1;
                let e = self.expr()?;
                self.blanks();
                self.brackets -= 1;
                self.expect(')')?;
                Ok(e)
            }
            Some('[') => Ok(Expr::List(self.items(']', Self::expr)?)),
            Some('{') => Ok(Expr::Map(self.items('}', |p| {
                let Some(key) = p.name() else {
                    return p.err("expected a key name");
                };
                p.blanks();
                p.expect(':')?;
                Ok((key, p.expr()?))
            })?)),
            Some(c) if c.is_ascii_digit() => self.number(),
            _ => match self.name().as_deref() {
                Some("true") => Ok(Expr::Bool(true)),
                Some("false") => Ok(Expr::Bool(false)),
                Some(name) => Ok(Expr::Name(name.to_string())),
                None => self.err("expected a value"),
            },
        }
    }

    fn items<T>(&mut self, close: char, item: impl Fn(&mut Self) -> Res<T>) -> Res<Vec<T>> {
        self.pos += 1;
        self.brackets += 1;
        let mut out = Vec::new();
        loop {
            self.blanks();
            if self.peek() == Some(close) {
                break;
            }
            out.push(item(self)?);
            self.blanks();
            if !self.eat(',') {
                break;
            }
        }
        self.brackets -= 1;
        self.expect(close)?;
        Ok(out)
    }

    /// Integer with an optional byte-size suffix: KB, MB, GB (powers of 1024).
    fn number(&mut self) -> Res<Expr> {
        let start = self.pos;
        while self.peek().is_some_and(|c| c.is_ascii_digit()) {
            self.pos += 1;
        }
        let digits: String = self.chars[start..self.pos].iter().collect();
        let scale = match self.name().as_deref() {
            None => 1,
            Some("KB") => 1 << 10,
            Some("MB") => 1 << 20,
            Some("GB") => 1 << 30,
            Some(other) => return self.err(format!("unknown number suffix '{other}'")),
        };
        match digits.parse::<i64>().ok().and_then(|n| n.checked_mul(scale)) {
            Some(n) => Ok(Expr::Int(n)),
            None => self.err("number is too large"),
        }
    }
}

fn push_lit(parts: &mut Word, s: &str) {
    if let Some(Part::Lit(last)) = parts.last_mut() {
        last.push_str(s);
    } else {
        parts.push(Part::Lit(s.to_string()));
    }
}
