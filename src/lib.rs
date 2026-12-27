#![forbid(unsafe_code)]
mod agent;
mod modules;
mod net;
pub use modules::resolve;
mod bytes;
mod front;
mod numeric;
pub use agent::{inspect, inspect_linked, propose, propose_with};
mod native;
mod support;
pub use native::{llvm, llvm_cli};
pub use support::NativeState;
mod lower;
mod vm;
pub use lower::{compile, compile_linked};
pub use vm::{Output, evaluate, evaluate_at, evaluate_with_port, execute, sweep};
pub const DATA_LIMIT: usize = 65536;
type Res<T> = Result<T, String>;
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Ty {
    Int,
    F64,
    Ticket,
    IBuf,
    FBuf,
    Dict,
    Json,
    Record(usize),
    Ints,
    Floats,
    Bit,
    Parcel,
    Bytes,
}
impl Ty {
    fn linear(self) -> bool {
        matches!(self, Self::Parcel | Self::Ticket | Self::IBuf | Self::FBuf)
    }
}
type Slot = usize;
#[derive(Debug, Clone)]
enum Op {
    Const(Slot, i64),
    Input(Slot),
    Clock(Slot),
    Post(Slot, Slot),
    Spawn(Slot, usize, Slot),
    Wait(Slot, Slot),
    Numeric(Slot, numeric::Fn, Vec<Slot>),
    Literal(Slot, Vec<u8>),
    Bytes(Slot, bytes::Fn, Vec<Slot>),
    Move(Slot, Slot),
    Binary(Slot, String, Slot, Slot),
    Call(Slot, usize, Vec<Slot>),
    Check(Slot, &'static str),
    Tick,
    Unless(Slot, usize),
    Next(Vec<Slot>),
    Return(Slot),
    Fail(i64),
}
#[derive(Debug, Clone)]
struct Unit {
    name: String,
    arity: usize,
    types: Vec<Ty>,
    locals: Vec<Slot>,
    ret: Ty,
    input: bool,
    data: bool,
    clock: bool,
    net: bool,
    tasks: bool,
    code: Vec<Op>,
    header: usize,
}
#[derive(Debug, Clone)]
pub struct Program {
    units: Vec<Unit>,
    entry: usize,
    pub warnings: Vec<String>,
}
impl Program {
    pub fn needs_data(&self) -> bool {
        self.units[self.entry].data
    }
}
fn calc(op: &str, x: i64, y: i64) -> Res<i64> {
    let value = match op {
        "+" => x.checked_add(y),
        "-" => x.checked_sub(y),
        "*" => x.checked_mul(y),
        "/" => x.checked_div(y),
        "%" => x.checked_rem(y),
        "==" => Some(i64::from(x == y)),
        "!=" => Some(i64::from(x != y)),
        "<" => Some(i64::from(x < y)),
        ">" => Some(i64::from(x > y)),
        "<=" => Some(i64::from(x <= y)),
        ">=" => Some(i64::from(x >= y)),
        _ => None,
    };
    value.ok_or_else(|| format!("arithmetic trap: {x} {op} {y}"))
}
