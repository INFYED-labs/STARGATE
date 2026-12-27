use super::*;
use front::{End, Expr, Gate};
use std::collections::{BTreeMap, BTreeSet};
struct Builder<'a> {
    prior: &'a [Unit],
    records: &'a BTreeMap<String, (usize, Option<usize>)>,
    schema: &'a front::Schema,
    u: Unit,
    names: BTreeMap<String, Slot>,
    live: BTreeSet<Slot>,
    used: BTreeSet<String>,
    warnings: &'a mut Vec<String>,
}
impl Builder<'_> {
    fn slot(&mut self, t: Ty) -> Res<Slot> {
        let i = self.u.types.len();
        if i >= 1024 {
            return Err("slot limit".into());
        }
        self.u.types.push(t);
        Ok(i)
    }
    fn bind(&mut self, n: &str, i: Slot) -> Res<()> {
        if self.names.insert(n.into(), i).is_some() {
            return Err(format!("duplicate {n}"));
        }
        if self.u.types[i].linear() {
            self.live.insert(i);
        }
        Ok(())
    }
    fn expect(&self, i: Slot, want: Ty) -> Res<()> {
        let got = self.u.types[i];
        if got != want {
            return Err(format!("expected {want:?}, got {got:?}"));
        }
        Ok(())
    }
    fn args(&mut self, xs: &[Expr], params: &[Ty]) -> Res<Vec<Slot>> {
        if xs.len() != params.len() {
            return Err("arity mismatch".into());
        }
        xs.iter()
            .zip(params)
            .map(|(x, &t)| {
                let i = self.expr(x, false)?;
                self.expect(i, t)?;
                Ok(i)
            })
            .collect()
    }
    fn expr(&mut self, x: &Expr, pure: bool) -> Res<Slot> {
        let op = match x {
            Expr::Literal(v) => Op::Literal(self.slot(Ty::Bytes)?, v.clone()),
            Expr::Real(n) => Op::Const(self.slot(Ty::F64)?, i64::from_ne_bytes(n.to_ne_bytes())),
            Expr::Num(n) => Op::Const(self.slot(Ty::Int)?, *n),
            Expr::Bit(b) => Op::Const(self.slot(Ty::Bit)?, i64::from(*b)),
            Expr::Name(n) => {
                let i = *self
                    .names
                    .get(n)
                    .ok_or_else(|| format!("unknown binding {n}"))?;
                self.used.insert(n.clone());
                if self.u.types[i].linear() && (pure || !self.live.remove(&i)) {
                    return Err(format!("linear binding {n} moved or used in predicate"));
                }
                return Ok(i);
            }
            Expr::Binary(k, a, b) => {
                let l = self.expr(a, pure)?;
                let r = self.expr(b, pure)?;
                let t = self.u.types[l];
                self.expect(r, t)?;
                if t == Ty::Bytes {
                    let f = match k.as_str() {
                        "==" => bytes::Fn::Equal,
                        "!=" => bytes::Fn::Different,
                        _ => return Err(format!("invalid {k} for bytes")),
                    };
                    let dst = self.slot(Ty::Bit)?;
                    self.u.code.push(Op::Bytes(dst, f, vec![l, r]));
                    return Ok(dst);
                }
                if matches!(
                    t,
                    Ty::Ticket
                        | Ty::IBuf
                        | Ty::FBuf
                        | Ty::Parcel
                        | Ty::Ints
                        | Ty::Floats
                        | Ty::Record(_)
                        | Ty::Dict
                        | Ty::Json
                ) || (t == Ty::Bit && !matches!(k.as_str(), "==" | "!="))
                {
                    return Err(format!("invalid {k} for {t:?}"));
                }
                let out = if matches!(k.as_str(), "+" | "-" | "*" | "/" | "%") {
                    t
                } else {
                    Ty::Bit
                };
                Op::Binary(self.slot(out)?, k.clone(), l, r)
            }
            Expr::Call(n, xs) => {
                if let Some(&(id, field)) = self.records.get(n) {
                    let fields = &self.schema.fields[id];
                    let ty = Ty::Record(id);
                    let (op, ret, args) = if let Some(j) = field {
                        if xs.len() != 1 {
                            return Err("field arity".into());
                        }
                        let object = self.expr(&xs[0], pure)?;
                        self.expect(object, ty)?;
                        let k = self.slot(Ty::Int)?;
                        self.u.code.push(Op::Const(k, j as i64));
                        (numeric::Fn::Get, fields[j].1, vec![object, k])
                    } else {
                        if fields.len() != xs.len() {
                            return Err("struct arity".into());
                        }
                        let mut v = vec![];
                        for (x, (_, t)) in xs.iter().zip(fields) {
                            let i = self.expr(x, pure)?;
                            self.expect(i, *t)?;
                            v.push(i)
                        }
                        (numeric::Fn::Ints, ty, v)
                    };
                    let dst = self.slot(ret)?;
                    self.u.code.push(Op::Numeric(dst, op, args));
                    return Ok(dst);
                }
                if let Some(f) = numeric::Fn::lookup(n) {
                    if pure
                        && matches!(
                            f,
                            numeric::Fn::Write | numeric::Fn::Thaw | numeric::Fn::Freeze
                        )
                    {
                        return Err("buffer operation in predicate".into());
                    }
                    let args = xs
                        .iter()
                        .map(|x| self.expr(x, pure))
                        .collect::<Res<Vec<_>>>()?;
                    let ts = args.iter().map(|&i| self.u.types[i]).collect::<Vec<_>>();
                    if n == "len" && ts == [Ty::Bytes] {
                        let dst = self.slot(Ty::Int)?;
                        self.u.code.push(Op::Bytes(dst, bytes::Fn::Len, args));
                        return Ok(dst);
                    }
                    let dst = self.slot(f.result(&ts)?)?;
                    self.u.code.push(Op::Numeric(dst, f, args));
                    return Ok(dst);
                }
                if let Some((f, params, ret)) = bytes::signature(n) {
                    if f == bytes::Fn::Data && (pure || !self.u.data) {
                        return Err("data() requires ! data outside predicates".into());
                    }
                    if params.len() != xs.len() {
                        return Err(format!("{n}: arity mismatch"));
                    }
                    let mut v = vec![];
                    for (arg, t) in xs.iter().zip(params) {
                        let i = self.expr(arg, pure)?;
                        self.expect(i, *t)?;
                        v.push(i)
                    }
                    let dst = self.slot(ret)?;
                    self.u.code.push(Op::Bytes(dst, f, v));
                    return Ok(dst);
                }
                if pure {
                    return Err("call in predicate".into());
                }
                match n.as_str() {
                    "spawn" => {
                        let [Expr::Name(worker), arg] = xs.as_slice() else {
                            return Err("expected spawn(gate, bytes)".into());
                        };
                        if !self.u.tasks {
                            return Err("spawn requires ! tasks".into());
                        }
                        let (id, f) = self
                            .prior
                            .iter()
                            .enumerate()
                            .find(|(_, f)| &f.name == worker)
                            .ok_or("unknown worker")?;
                        if f.tasks
                            || f.net
                            || f.input
                            || f.data
                            || f.clock
                            || f.types[..f.arity] != [Ty::Bytes]
                            || f.ret != Ty::Bytes
                        {
                            return Err("worker must be a pure (bytes) -> bytes gate".into());
                        }
                        let src = self.expr(arg, false)?;
                        self.expect(src, Ty::Bytes)?;
                        Op::Spawn(self.slot(Ty::Ticket)?, id, src)
                    }
                    "post" | "await" => {
                        if !self.u.net && (n == "post" || !self.u.tasks) {
                            return Err("post requires ! net; await needs ! net or ! tasks".into());
                        }
                        if n == "post" {
                            let src = self.args(xs, &[Ty::Bytes])?[0];
                            Op::Post(self.slot(Ty::Ticket)?, src)
                        } else {
                            let src = self.args(xs, &[Ty::Ticket])?[0];
                            Op::Wait(self.slot(Ty::Bytes)?, src)
                        }
                    }
                    "clock" => {
                        if !xs.is_empty() || !self.u.clock {
                            return Err("clock() requires ! clock".into());
                        }
                        Op::Clock(self.slot(Ty::Int)?)
                    }
                    "input" => {
                        if !xs.is_empty() || !self.u.input {
                            return Err("input() requires ! input".into());
                        }
                        Op::Input(self.slot(Ty::Int)?)
                    }
                    "pack" | "take" => {
                        let (from, to) = if n == "pack" {
                            (Ty::Int, Ty::Parcel)
                        } else {
                            (Ty::Parcel, Ty::Int)
                        };
                        let i = self.args(xs, &[from])?[0];
                        Op::Move(self.slot(to)?, i)
                    }
                    _ => {
                        let (idx, f) = self
                            .prior
                            .iter()
                            .enumerate()
                            .find(|(_, f)| f.name == *n)
                            .ok_or_else(|| format!("unknown or forward call {n}"))?;
                        if f.tasks && !self.u.tasks {
                            return Err(format!("{n} requires ! tasks"));
                        }
                        if f.net && !self.u.net {
                            return Err(format!("{n} requires ! net"));
                        }
                        if f.clock && !self.u.clock {
                            return Err(format!("{n} requires ! clock"));
                        }
                        if f.data && !self.u.data {
                            return Err(format!("{n} requires ! data"));
                        }
                        if f.input && !self.u.input {
                            return Err(format!("{n} requires ! input"));
                        }
                        let v = self.args(xs, &f.types[..f.arity])?;
                        Op::Call(self.slot(f.ret)?, idx, v)
                    }
                }
            }
        };
        self.u.code.push(op);
        Ok(self.u.types.len() - 1)
    }
    fn check(&mut self, e: &Option<Expr>, k: &'static str) -> Res<()> {
        if let Some(x) = e {
            let i = self.expr(x, true)?;
            self.expect(i, Ty::Bit)?;
            self.u.code.push(Op::Check(i, k))
        }
        Ok(())
    }
    fn lower(mut self, g: &Gate) -> Res<Unit> {
        for (n, t) in &g.params {
            let i = self.slot(*t)?;
            self.bind(n, i)?
        }
        let params = self.names.clone();
        self.check(&g.enter, "enter")?;
        self.u.header = self.u.code.len();
        self.u.code.push(Op::Tick);
        self.check(&g.hold, "hold")?;
        for (n, x) in &g.bindings {
            let mut i = self.expr(x, false)?;
            if self.u.types[i].linear() {
                let dst = self.slot(self.u.types[i])?;
                self.u.code.push(Op::Move(dst, i));
                i = dst;
            }
            self.bind(n, i)?;
            self.u.locals.push(i);
        }
        let start = self.live.clone();
        let mut gives = false;
        for (guard, end) in &g.arms {
            self.live.clone_from(&start);
            let mut skip = None;
            if let Some(x) = guard {
                let i = self.expr(x, true)?;
                self.expect(i, Ty::Bit)?;
                skip = Some((self.u.code.len(), i));
                self.u.code.push(Op::Unless(i, 0));
                if let Expr::Bit(b) = x {
                    self.warnings.push(format!(
                        "{}: constant guard {b}; unreachable branch",
                        g.name
                    ))
                }
            }
            let op = match end {
                End::Fail(n) => Op::Fail(*n),
                End::Next(xs) => {
                    let ts = self.u.types[..self.u.arity].to_vec();
                    Op::Next(self.args(xs, &ts)?)
                }
                End::Give(x) => {
                    gives = true;
                    let i = self.expr(x, false)?;
                    self.expect(i, self.u.ret)?;
                    let old = std::mem::replace(&mut self.names, params.clone());
                    self.names.insert("result".into(), i);
                    self.check(&g.leave, "leave")?;
                    self.names = old;
                    Op::Return(i)
                }
            };
            if !matches!(op, Op::Fail(_)) && !self.live.is_empty() {
                return Err("unconsumed parcel, buffer or ticket".into());
            }
            self.u.code.push(op);
            if let Some((pos, i)) = skip {
                self.u.code[pos] = Op::Unless(i, self.u.code.len())
            }
        }
        if !gives && g.leave.is_some() {
            return Err("leave requires a give arm".into());
        }
        for (n, _) in &g.bindings {
            if !self.used.contains(n) {
                self.warnings
                    .push(format!("{}: unused binding {n}", g.name))
            }
        }
        Ok(self.u)
    }
}
pub fn compile(s: &str) -> Res<Program> {
    compile_profile(s, false)
}
pub fn compile_linked(s: &str) -> Res<Program> {
    compile_profile(s, true)
}
fn compile_profile(s: &str, linked: bool) -> Res<Program> {
    let mut depths: Vec<usize> = Vec::new();
    let mut units: Vec<Unit> = vec![];
    let mut warnings = vec![];
    let (schema, gates) = front::module(s, linked)?;
    let mut records = BTreeMap::new();
    for (i, n) in schema.names.iter().enumerate() {
        if records.insert(n.clone(), (i, None)).is_some() {
            return Err("record name collision".into());
        }
        for (j, (k, _)) in schema.fields[i].iter().enumerate() {
            if records.insert(format!("{n}_{k}"), (i, Some(j))).is_some() {
                return Err("field name collision".into());
            }
        }
    }
    for g in gates {
        if records.contains_key(&g.name) {
            return Err("reserved record name".into());
        }
        if units.iter().any(|u| u.name == g.name) {
            return Err(format!("duplicate gate {}", g.name));
        }
        if matches!(g.name.as_str(), "clock" | "post" | "await" | "spawn")
            || numeric::Fn::lookup(&g.name).is_some()
            || bytes::signature(&g.name).is_some()
        {
            return Err(format!("reserved builtin {}", g.name));
        }
        let u = Unit {
            name: g.name.clone(),
            arity: g.params.len(),
            ret: g.ret,
            input: g.input,
            data: g.data,
            clock: g.clock,
            net: g.net,
            tasks: g.tasks,
            types: vec![],
            locals: vec![],
            code: vec![],
            header: 0,
        };
        let b = Builder {
            prior: &units,
            records: &records,
            schema: &schema,
            u,
            names: BTreeMap::new(),
            used: BTreeSet::new(),
            live: BTreeSet::new(),
            warnings: &mut warnings,
        };
        let mut unit = b.lower(&g).map_err(|e| format!("{}: {e}", g.name))?;
        // Each temporary has a single definition. Never fold a trap or assume a parameter constant.
        let mut constants = vec![None; unit.types.len()];
        for op in &mut unit.code {
            match op {
                Op::Const(i, n) => constants[*i] = Some(*n),
                Op::Binary(i, k, l, r) if unit.types[*l] != Ty::F64 => {
                    if let (Some(x), Some(y)) = (constants[*l], constants[*r])
                        && let Ok(v) = calc(k, x, y)
                    {
                        constants[*i] = Some(v);
                        *op = Op::Const(*i, v);
                    }
                }
                _ => {}
            }
        }
        let depth = 1 + unit
            .code
            .iter()
            .filter_map(|op| match op {
                Op::Call(_, j, _) => Some(depths[*j]),
                _ => None,
            })
            .max()
            .unwrap_or(0);
        if depth > 64 {
            return Err("gate call depth exceeds 64".into());
        }
        depths.push(depth);
        units.push(unit);
    }
    let entry = units
        .iter()
        .position(|u| u.name == "main")
        .ok_or("missing main")?;
    if units[entry].arity != 0 || !matches!(units[entry].ret, Ty::Int | Ty::Bytes | Ty::F64) {
        return Err("require main() -> int, f64 or bytes".into());
    }
    let mut reachable = BTreeSet::from([entry]);
    for (i, u) in units.iter().enumerate().rev() {
        if !reachable.contains(&i) {
            warnings.push(format!("unreachable gate {}", u.name));
            continue;
        }
        for op in &u.code {
            if let Op::Call(_, j, _) | Op::Spawn(_, j, _) = op {
                reachable.insert(*j);
            }
        }
    }
    Ok(Program {
        units,
        entry,
        warnings,
    })
}
