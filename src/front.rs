use crate::{Res, Ty};

#[derive(Debug)]
pub enum Expr {
    Num(i64),
    Real(f64),
    Literal(Vec<u8>),
    Bit(bool),
    Name(String),
    Call(String, Vec<Expr>),
    Binary(String, Box<Expr>, Box<Expr>),
}
pub enum End {
    Give(Expr),
    Next(Vec<Expr>),
    Fail(i64),
}
pub struct Gate {
    pub name: String,
    pub params: Vec<(String, Ty)>,
    pub ret: Ty,
    pub input: bool,
    pub data: bool,
    pub clock: bool,
    pub net: bool,
    pub tasks: bool,
    pub enter: Option<Expr>,
    pub hold: Option<Expr>,
    pub leave: Option<Expr>,
    pub spans: Vec<std::ops::Range<usize>>,
    pub bindings: Vec<(String, Expr)>,
    pub arms: Vec<(Option<Expr>, End)>,
}

pub(super) fn lex(s: &str) -> Res<Vec<(&str, usize)>> {
    tokenize(s, false)
}
fn tokenize(s: &str, linked: bool) -> Res<Vec<(&str, usize)>> {
    let (bytes, count) = if linked {
        (1048576, 131072)
    } else {
        (65536, 8192)
    };
    if s.len() > bytes || !s.is_ascii() {
        return Err(format!("source: require ASCII, at most {bytes} bytes"));
    }
    let b = s.as_bytes();
    let mut i = 0;
    let mut tokens = vec![];
    while i < b.len() {
        let start = i;
        let c = b[i];
        i += 1;
        match c {
            b'"' => {
                while i < b.len() && b[i] != b'"' {
                    if !(32..=126).contains(&b[i]) {
                        return Err(format!("byte {i}: non-printable literal"));
                    }
                    if b[i] == b'\\' {
                        i += 1;
                        if !matches!(b.get(i), Some(b'\\' | b'"' | b'n' | b't' | b'r')) {
                            return Err(format!("byte {i}: bad escape"));
                        }
                    }
                    i += 1;
                }
                if i == b.len() {
                    return Err(format!("byte {start}: unclosed literal"));
                }
                i += 1;
            }
            b'#' => {
                while i < b.len() && b[i] != b'\n' {
                    i += 1
                }
                continue;
            }
            _ if c.is_ascii_whitespace() => continue,
            _ if c.is_ascii_alphabetic() => {
                while i < b.len() && (b[i].is_ascii_alphanumeric() || b[i] == b'_') {
                    i += 1
                }
            }
            b'0'..=b'9' => {
                while i < b.len() && b[i].is_ascii_digit() {
                    i += 1;
                }
                if b.get(i) == Some(&b'.') && b.get(i + 1).is_some_and(u8::is_ascii_digit) {
                    i += 1;
                    while i < b.len() && b[i].is_ascii_digit() {
                        i += 1;
                    }
                }
            }
            _ if matches!(
                s.get(start..start + 2),
                Some("->" | "=>" | ":=" | "==" | "!=" | "<=" | ">=")
            ) =>
            {
                i += 1
            }
            _ if b"(){}:;,!_+-*/%<>".contains(&c) => (),
            _ => return Err(format!("byte {start}: invalid character")),
        }
        if i - start > (if c == b'"' { 4096 } else { 80 }) || tokens.len() >= count {
            return Err(format!("byte {start}: token limit"));
        }
        tokens.push((&s[start..i], start));
    }
    tokens.push(("", s.len()));
    Ok(tokens)
}
#[derive(Default)]
pub struct Schema {
    pub names: Vec<String>,
    pub fields: Vec<Vec<(String, Ty)>>,
}
struct Parser<'a> {
    schema: Schema,
    tokens: Vec<(&'a str, usize)>,
    i: usize,
}
impl<'a> Parser<'a> {
    fn peek(&self) -> &'a str {
        self.tokens[self.i].0
    }
    fn eat(&mut self, k: &str) -> bool {
        if self.peek() == k {
            self.i += 1;
            true
        } else {
            false
        }
    }
    fn need(&mut self, k: &str) -> Res<()> {
        if self.eat(k) {
            Ok(())
        } else {
            Err(format!("expected {k}, got {:?}", self.peek()))
        }
    }
    fn id(&mut self) -> Res<String> {
        let s = self.peek();
        if !s.starts_with(|c: char| c.is_ascii_alphabetic())
            || matches!(
                s,
                "gate"
                    | "enter"
                    | "hold"
                    | "leave"
                    | "next"
                    | "give"
                    | "fail"
                    | "true"
                    | "false"
                    | "int"
                    | "bit"
                    | "parcel"
                    | "result"
                    | "pack"
                    | "take"
                    | "input"
            )
        {
            return Err(format!("expected identifier, got {s:?}"));
        }
        self.i += 1;
        Ok(s.into())
    }
    fn ty(&mut self) -> Res<Ty> {
        let t = match self.peek() {
            "dict" => Ty::Dict,
            "json" => Ty::Json,
            "int" => Ty::Int,
            "ints" => Ty::Ints,
            "floats" => Ty::Floats,
            "f64" => Ty::F64,
            "bit" => Ty::Bit,
            "ibuf" => Ty::IBuf,
            "fbuf" => Ty::FBuf,
            "parcel" => Ty::Parcel,
            "bytes" => Ty::Bytes,
            n => Ty::Record(
                self.schema
                    .names
                    .iter()
                    .position(|x| x == n)
                    .ok_or("expected type")?,
            ),
        };
        self.i += 1;
        Ok(t)
    }
    fn number(&mut self) -> Res<i64> {
        let n = self.peek().parse().map_err(|_| "expected i64 literal")?;
        self.i += 1;
        Ok(n)
    }
    fn args(&mut self, d: usize) -> Res<Vec<Expr>> {
        self.need("(")?;
        let mut xs = vec![];
        if !self.eat(")") {
            loop {
                xs.push(self.expr(0, d)?);
                if self.eat(")") {
                    break;
                }
                self.need(",")?;
            }
        }
        Ok(xs)
    }
    fn expr(&mut self, min: u8, d: usize) -> Res<Expr> {
        if d > 32 {
            return Err("nesting limit".into());
        }
        let start = self.i;
        let mut x = match self.peek() {
            "(" => {
                self.i += 1;
                let e = self.expr(0, d + 1)?;
                self.need(")")?;
                e
            }
            "true" | "false" => {
                let b = self.peek() == "true";
                self.i += 1;
                Expr::Bit(b)
            }
            s if s.starts_with('"') => {
                self.i += 1;
                let mut v = Vec::new();
                let mut it = s[1..s.len() - 1].bytes();
                while let Some(c) = it.next() {
                    v.push(if c == b'\\' {
                        match it.next().ok_or("bad escape")? {
                            b'n' => 10,
                            b't' => 9,
                            b'r' => 13,
                            d => d,
                        }
                    } else {
                        c
                    })
                }
                Expr::Literal(v)
            }
            s if s.starts_with(|c: char| c.is_ascii_digit()) && s.contains('.') => {
                self.i += 1;
                Expr::Real(s.parse().map_err(|_| "invalid decimal")?)
            }
            s if s.starts_with(|c: char| c.is_ascii_digit()) => Expr::Num(self.number()?),
            s => {
                let name = if matches!(s, "input" | "result" | "pack" | "take") {
                    self.i += 1;
                    s.into()
                } else {
                    self.id()?
                };
                if self.peek() == "(" {
                    Expr::Call(name, self.args(d + 1)?)
                } else {
                    Expr::Name(name)
                }
            }
        };
        let mut compared = false;
        loop {
            let op = self.peek();
            let prec = match op {
                "==" | "!=" | "<" | ">" | "<=" | ">=" => 1,
                "+" | "-" => 2,
                "*" | "/" | "%" => 3,
                _ => break,
            };
            if prec < min {
                break;
            }
            if compared {
                return Err("chained comparison".into());
            }
            compared = prec == 1;
            self.i += 1;
            let y = self.expr(prec + 1, d + 1)?;
            x = Expr::Binary(op.into(), Box::new(x), Box::new(y));
            if self.i - start > 128 {
                return Err("expression limit".into());
            }
        }
        Ok(x)
    }
    fn clause(&mut self, k: &str) -> Res<Option<Expr>> {
        if self.eat(k) {
            Ok(Some(self.expr(0, 0)?))
        } else {
            Ok(None)
        }
    }
    fn gate(&mut self) -> Res<Gate> {
        self.need("gate")?;
        let name = self.id()?;
        self.need("(")?;
        let mut params = vec![];
        if !self.eat(")") {
            loop {
                let n = self.id()?;
                self.need(":")?;
                params.push((n, self.ty()?));
                if self.eat(")") {
                    break;
                }
                self.need(",")?;
            }
        }
        self.need("->")?;
        let ret = self.ty()?;
        let mut input = false;
        let mut data = false;
        let mut clock = false;
        let mut net = false;
        let mut tasks = false;
        while self.eat("!") {
            if self.eat("input") && !input {
                input = true
            } else if self.eat("data") && !data {
                data = true
            } else if self.eat("clock") && !clock {
                clock = true
            } else if self.eat("net") && !net {
                net = true
            } else if self.eat("tasks") && !tasks {
                tasks = true
            } else {
                return Err("expected unique ! input, ! data, ! net, ! tasks or ! clock".into());
            }
        }
        let enter = self.clause("enter")?;
        let hold = self.clause("hold")?;
        let leave = self.clause("leave")?;
        self.need("{")?;
        let mut spans = vec![];
        let mut bindings = vec![];
        while self.tokens.get(self.i + 1).is_some_and(|t| t.0 == ":=") {
            let n = self.id()?;
            self.i += 1;
            let start = self.tokens[self.i].1;
            bindings.push((n, self.expr(0, 0)?));
            spans.push(start..self.tokens[self.i].1);
            self.need(";")?;
        }
        let mut arms = vec![];
        loop {
            let g = if self.eat("_") {
                None
            } else {
                Some(self.expr(0, 0)?)
            };
            self.need("=>")?;
            let end = if self.eat("give") {
                End::Give(self.expr(0, 0)?)
            } else if self.eat("next") {
                End::Next(self.args(0)?)
            } else {
                self.need("fail")?;
                End::Fail(self.number()?)
            };
            self.need(";")?;
            let last = g.is_none();
            arms.push((g, end));
            if last {
                break;
            }
        }
        self.need("}")?;
        Ok(Gate {
            name,
            params,
            ret,
            input,
            data,
            clock,
            net,
            tasks,
            enter,
            hold,
            leave,
            spans,
            bindings,
            arms,
        })
    }
}
pub fn parse(s: &str) -> Res<Vec<Gate>> {
    Ok(module(s, false)?.1)
}
pub fn module(s: &str, linked: bool) -> Res<(Schema, Vec<Gate>)> {
    let mut p = Parser {
        schema: Schema::default(),
        tokens: tokenize(s, linked)?,
        i: 0,
    };
    let mut gates = vec![];
    while !p.peek().is_empty() {
        if p.eat("struct") {
            let name = p.id()?;
            if !name.starts_with(|c: char| c.is_ascii_uppercase())
                || p.schema.names.contains(&name)
                || p.schema.names.len() >= 64
            {
                return Err("expected unique capitalized struct name (max 64)".into());
            }
            p.need("(")?;
            let mut fields = Vec::new();
            loop {
                let key = p.id()?;
                p.need(":")?;
                let t = p.ty()?;
                if t.linear() || fields.iter().any(|(k, _)| k == &key) || fields.len() >= 64 {
                    return Err("invalid or duplicate struct field".into());
                }
                fields.push((key, t));
                if p.eat(")") {
                    break;
                }
                p.need(",")?;
            }
            p.need(";")?;
            p.schema.names.push(name);
            p.schema.fields.push(fields);
            continue;
        }
        if gates.len() >= if linked { 512 } else { 64 } {
            return Err("gate limit".into());
        }
        gates.push(
            p.gate()
                .map_err(|e| format!("byte {}: {e}", p.tokens[p.i].1))?,
        )
    }
    Ok((p.schema, gates))
}
