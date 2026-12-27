//! Checked slot IR -> LLVM. Only compiler-generated names enter the assembly.
use super::*;
use std::fmt::Write;
const PRELUDE: &str = r#"@fuel = internal global i64 100000
@fmt = private constant [6 x i8] c"%lld\0A\00"
declare i32 @printf(ptr, ...)
declare void @exit(i32) noreturn
declare {i64,i1} @llvm.sadd.with.overflow.i64(i64,i64)
declare {i64,i1} @llvm.ssub.with.overflow.i64(i64,i64)
declare {i64,i1} @llvm.smul.with.overflow.i64(i64,i64)
"#;
#[derive(Default)]
struct Emitter {
    out: String,
    serial: usize,
}
impl Emitter {
    fn temp(&mut self, expr: String) -> String {
        self.serial += 1;
        let n = format!("%v{}", self.serial);
        writeln!(self.out, "  {n} = {expr}").expect("string write");
        n
    }
    fn load(&mut self, i: Slot) -> String {
        self.temp(format!("load i64, ptr %s{i}"))
    }
    fn store(&mut self, i: Slot, v: impl std::fmt::Display) {
        writeln!(self.out, "  store i64 {v}, ptr %s{i}").expect("string write")
    }
    fn trap_if(&mut self, cond: &str, label: &str) {
        self.serial += 1;
        let n = self.serial;
        writeln!(
            self.out,
            "  br i1 {cond}, label %{label}, label %ok{n}\nok{n}:"
        )
        .expect("string write")
    }
    fn binary(&mut self, k: &str, l: Slot, r: Slot) -> String {
        let a = self.load(l);
        let b = self.load(r);
        match k {
            "+" | "-" | "*" => {
                let op = match k {
                    "+" => "sadd",
                    "-" => "ssub",
                    _ => "smul",
                };
                let pair = self.temp(format!(
                    "call {{i64,i1}} @llvm.{op}.with.overflow.i64(i64 {a}, i64 {b})"
                ));
                let bad = self.temp(format!("extractvalue {{i64,i1}} {pair}, 1"));
                self.trap_if(&bad, "arith");
                self.temp(format!("extractvalue {{i64,i1}} {pair}, 0"))
            }
            "/" | "%" => {
                let zero = self.temp(format!("icmp eq i64 {b}, 0"));
                self.trap_if(&zero, "arith");
                let min = self.temp(format!("icmp eq i64 {a}, -9223372036854775808"));
                let neg = self.temp(format!("icmp eq i64 {b}, -1"));
                let bad = self.temp(format!("and i1 {min}, {neg}"));
                self.trap_if(&bad, "arith");
                let op = if k == "/" { "sdiv" } else { "srem" };
                self.temp(format!("{op} i64 {a}, {b}"))
            }
            _ => {
                let cmp = match k {
                    "==" => "eq",
                    "!=" => "ne",
                    "<" => "slt",
                    ">" => "sgt",
                    "<=" => "sle",
                    ">=" => "sge",
                    _ => unreachable!(),
                };
                let c = self.temp(format!("icmp {cmp} i64 {a}, {b}"));
                self.temp(format!("zext i1 {c} to i64"))
            }
        }
    }
    fn real(&mut self, op: &str, l: Slot, r: Slot) -> String {
        let a = self.load(l);
        let b = self.load(r);
        let a = self.temp(format!("bitcast i64 {a} to double"));
        let b = self.temp(format!("bitcast i64 {b} to double"));
        let code = match op {
            "+" => "fadd",
            "-" => "fsub",
            "*" => "fmul",
            "/" => "fdiv",
            "%" => "frem",
            "==" => "fcmp oeq",
            "!=" => "fcmp une",
            "<" => "fcmp olt",
            "<=" => "fcmp ole",
            ">" => "fcmp ogt",
            ">=" => "fcmp oge",
            _ => unreachable!(),
        };
        let v = self.temp(format!("{code} double {a}, {b}"));
        if code.starts_with("fcmp") {
            self.temp(format!("zext i1 {v} to i64"))
        } else {
            self.temp(format!("bitcast double {v} to i64"))
        }
    }
    fn primitive(&mut self, dst: Slot, group: i32, code: i32, args: &[Slot]) {
        for &arg in args {
            let v = self.load(arg);
            writeln!(self.out, "  call void @sg03_arg(i64 {v})").expect("string write")
        }
        let result = self.temp(format!("call i64 @sg03_apply(i32 {group}, i32 {code})"));
        self.store(dst, result)
    }
    fn gate(&mut self, id: usize, u: &Unit) {
        macro_rules! line{($($x:tt)*)=>{writeln!(self.out,$($x)*).expect("string write")}}
        let params = (0..u.arity)
            .map(|i| format!("i64 %p{i}"))
            .collect::<Vec<_>>()
            .join(", ");
        line!("define internal i64 @g{id}({params}) {{\nentry:");
        for i in 0..u.types.len() {
            line!("  %s{i} = alloca i64");
            if i < u.arity {
                self.store(i, format!("%p{i}"))
            }
        }
        line!("  br label %b0");
        for (pc, op) in u.code.iter().enumerate() {
            let next = pc + 1;
            line!("b{pc}:");
            match op {
                Op::Const(i, n) => self.store(*i, n),
                Op::Input(i) => {
                    let v = self.temp("load i64, ptr @grant".into());
                    self.store(*i, v)
                }
                Op::Spawn(..) | Op::Post(..) | Op::Wait(..) | Op::Clock(..) => unreachable!(),
                Op::Numeric(i, f, args) => self.primitive(*i, 0, *f as i32, args),
                Op::Bytes(i, f, args) => self.primitive(*i, 1, *f as i32, args),
                Op::Literal(i, bytes) => {
                    for byte in bytes {
                        line!("  call void @sg03_arg(i64 {byte})")
                    }
                    self.primitive(*i, 2, 0, &[])
                }
                Op::Move(i, j) => {
                    let v = self.load(*j);
                    self.store(*i, v)
                }
                Op::Binary(i, k, l, r) => {
                    let v = if u.types[*l] == Ty::F64 {
                        self.real(k, *l, *r)
                    } else {
                        self.binary(k, *l, *r)
                    };
                    self.store(*i, v)
                }
                Op::Call(i, j, args) => {
                    let a = args
                        .iter()
                        .map(|&i| format!("i64 {}", self.load(i)))
                        .collect::<Vec<_>>()
                        .join(", ");
                    let v = self.temp(format!("call i64 @g{j}({a})"));
                    self.store(*i, v)
                }
                Op::Check(i, k) => {
                    let x = self.load(*i);
                    let bad = self.temp(format!("icmp eq i64 {x}, 0"));
                    self.trap_if(&bad, k)
                }
                Op::Tick => {
                    let f = self.temp("load i64, ptr @fuel".into());
                    let bad = self.temp(format!("icmp eq i64 {f}, 0"));
                    self.trap_if(&bad, "limit");
                    let v = self.temp(format!("sub i64 {f}, 1"));
                    line!("  store i64 {v}, ptr @fuel")
                }
                Op::Unless(i, to) => {
                    let x = self.load(*i);
                    let b = self.temp(format!("icmp ne i64 {x}, 0"));
                    line!("  br i1 {b}, label %b{next}, label %b{to}");
                    continue;
                }
                Op::Next(xs) => {
                    let values = xs.iter().map(|&i| self.load(i)).collect::<Vec<_>>();
                    for (i, v) in values.iter().enumerate() {
                        self.store(i, v)
                    }
                    line!("  br label %b{}", u.header);
                    continue;
                }
                Op::Fail(n) => {
                    line!(
                        "  call i32 (ptr, ...) @printf(ptr @fmt, i64 {n})\n  call void @exit(i32 26)\n  unreachable"
                    );
                    continue;
                }
                Op::Return(i) => {
                    let x = self.load(*i);
                    line!("  ret i64 {x}");
                    continue;
                }
            }
            line!("  br label %b{next}");
        }
        for (code, k) in [
            (21, "arith"),
            (22, "limit"),
            (23, "enter"),
            (24, "hold"),
            (25, "leave"),
        ] {
            line!("{k}:\n  call void @exit(i32 {code})\n  unreachable")
        }
        line!("}}");
    }
}
pub fn llvm(p: &Program) -> Res<String> {
    if p.units.iter().any(|u| u.input || u.data) {
        return Err("pure LLVM profile excludes ! input and ! data".into());
    }
    llvm_cli(p)
}
pub fn llvm_cli(p: &Program) -> Res<String> {
    if p.units.iter().any(|u| u.tasks) {
        return Err("tasks require the CLI VM".into());
    }
    if p.units.iter().any(|u| u.net) {
        return Err("network requires the CLI VM".into());
    }
    if p.units.iter().any(|u| u.clock) {
        return Err("clock requires the VM".into());
    }
    if p.units[p.entry].data && p.units[p.entry].input {
        return Err("native: cannot combine stdin and integer grants".into());
    }
    let mut e = Emitter::default();
    e.out.push_str(PRELUDE);
    e.out
        .push_str("declare void @sg03_arg(i64)\ndeclare i64 @sg03_apply(i32,i32)\n");
    if p.units[p.entry].data {
        e.out.push_str(
            r#"@stdin_flag = private constant [8 x i8] c"--stdin\00"
declare i32 @strcmp(ptr,ptr)
define internal void @read_stdin(i32 %argc,ptr %argv){
entry:
  %ok = icmp eq i32 %argc, 2
  br i1 %ok, label %flag, label %deny
flag:
  %addr = getelementptr ptr, ptr %argv, i64 1
  %arg = load ptr, ptr %addr
  %same = call i32 @strcmp(ptr %arg, ptr @stdin_flag)
  %allow = icmp eq i32 %same, 0
  br i1 %allow, label %read, label %deny
read:
  call i64 @sg03_apply(i32 5,i32 0)
  ret void
deny:
  call void @exit(i32 27)
  unreachable
}
"#,
        )
    }
    if p.units.iter().any(|u| u.input) {
        e.out.push_str(include_str!("argv.ll"))
    }
    let init = if p.units[p.entry].input {
        "call void @read_grant(i32 %argc, ptr %argv)"
    } else {
        ""
    };
    for (i, u) in p.units.iter().enumerate() {
        e.gate(i, u)
    }
    let entry = &p.units[p.entry];
    writeln!(e.out, "define i32 @main(i32 %argc, ptr %argv) {{\n  {init}").expect("string write");
    if entry.data {
        e.out
            .push_str("  call void @read_stdin(i32 %argc,ptr %argv)\n");
    }
    writeln!(e.out, "  %r = call i64 @g{}()", p.entry).expect("string write");
    match entry.ret {
        Ty::F64 | Ty::Bytes => {
            let ty = if entry.ret == Ty::F64 { 3 } else { 4 };
            writeln!(
                e.out,
                "  call void @sg03_arg(i64 %r)\n  call i64 @sg03_apply(i32 {ty},i32 0)"
            )
            .expect("string write");
        }
        _ => e
            .out
            .push_str("  call i32 (ptr, ...) @printf(ptr @fmt, i64 %r)\n"),
    }
    e.out.push_str("  ret i32 0\n}\n");
    Ok(e.out)
}
