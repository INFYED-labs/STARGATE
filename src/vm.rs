use super::*;
pub fn execute(p: &Program, input: Option<i64>, fuel: u64) -> Res<i64> {
    match evaluate(p, input, None, fuel)? {
        Output::Number(n) => Ok(n),
        _ => Err("non-integer result requires evaluate".into()),
    }
}
#[derive(Debug, PartialEq)]
pub enum Output {
    Number(i64),
    Float(f64),
    Bytes(Vec<u8>),
}
pub fn evaluate(p: &Program, input: Option<i64>, data: Option<&[u8]>, fuel: u64) -> Res<Output> {
    evaluate_at(p, input, data, fuel, None)
}
/// A single host-supplied Unix millisecond snapshot makes a trace replayable.
pub fn evaluate_at(
    p: &Program,
    input: Option<i64>,
    data: Option<&[u8]>,
    fuel: u64,
    clock: Option<i64>,
) -> Res<Output> {
    evaluate_with_port(p, input, data, fuel, clock, None)
}
pub fn evaluate_with_port(
    p: &Program,
    input: Option<i64>,
    data: Option<&[u8]>,
    fuel: u64,
    clock: Option<i64>,
    port: Option<u16>,
) -> Res<Output> {
    let mut budget = Budget {
        network: net::Network {
            port,
            pending: vec![],
        },
        clock,
        fuel,
        work: 16777216,
    };
    run(p, input, data, &mut budget)
}
struct Budget {
    network: net::Network,
    clock: Option<i64>,
    fuel: u64,
    work: usize,
}
fn run(p: &Program, input: Option<i64>, data: Option<&[u8]>, budget: &mut Budget) -> Res<Output> {
    let entry = &p.units[p.entry];
    if entry.net && budget.network.port.is_none() {
        return Err("denied: missing network grant".into());
    }
    if entry.clock && budget.clock.is_none() {
        return Err("denied: missing clock grant".into());
    }
    if entry.data && data.is_none() {
        return Err("denied: missing data grant".into());
    }
    let mut arena = bytes::Arena::new(data)?;
    let v = call(
        p,
        p.entry,
        vec![],
        input,
        budget,
        &mut arena,
        &mut numeric::Arrays::default(),
    )?;
    if entry.ret == Ty::F64 {
        return Ok(Output::Float(f64::from_ne_bytes(v.to_ne_bytes())));
    }
    if entry.ret == Ty::Bytes {
        Ok(Output::Bytes(arena.get(v)?.to_vec()))
    } else {
        Ok(Output::Number(v))
    }
}
/// One shared bound prevents multiplying the full fuel budget by the domain size.
pub fn sweep(p: &Program, lo: i64, hi: i64) -> Res<u64> {
    if !p.units[p.entry].input {
        return Err("sweep needs ! input".into());
    }
    if hi < lo || hi.abs_diff(lo) >= 10000 {
        return Err("expected 1..10000 inputs".into());
    }
    let mut budget = Budget {
        fuel: 1000000,
        network: Default::default(),
        clock: None,
        work: 16777216,
    };
    for n in lo..=hi {
        run(p, Some(n), None, &mut budget).map_err(|e| format!("input {n}: {e}"))?;
    }
    Ok(hi.abs_diff(lo) + 1)
}
fn call(
    p: &Program,
    id: usize,
    mut slots: Vec<i64>,
    input: Option<i64>,
    budget: &mut Budget,
    arena: &mut bytes::Arena,
    arrays: &mut numeric::Arrays,
) -> Res<i64> {
    let u = &p.units[id];
    if u.input && input.is_none() {
        return Err("denied: missing input grant".into());
    }
    slots.resize(u.types.len(), 0);
    let mut pc = 0;
    let mut scratch = Vec::with_capacity(u.arity);
    loop {
        let op = &u.code[pc];
        pc += 1;
        match op {
            Op::Literal(i, v) => {
                budget.work = budget
                    .work
                    .checked_sub(v.len() + 1)
                    .ok_or("unknown: byte work budget exhausted")?;
                slots[*i] = arena.push(v)?
            }
            Op::Numeric(i, f, args) => {
                slots[*i] = arrays.apply(*f, args, &slots, &mut budget.work, arena)?
            }
            Op::Bytes(i, f, args) => slots[*i] = arena.apply(*f, args, &slots, &mut budget.work)?,
            Op::Const(i, n) => slots[*i] = *n,
            Op::Move(i, j) => slots[*i] = slots[*j],
            Op::Spawn(i, worker, src) => {
                // Reserve before scheduling: a worker cannot multiply a caller's fuel or work cap.
                let fuel = (budget.fuel / 2).min(10000);
                let work = (budget.work / 2).min(1048576);
                budget.fuel -= fuel;
                budget.work -= work;
                let program = p.clone();
                let worker = *worker;
                let data = arena.get(slots[*src])?.to_vec();
                slots[*i] = budget.network.spawn(move || {
                    let mut local = Budget {
                        network: Default::default(),
                        clock: None,
                        fuel,
                        work,
                    };
                    let mut mem = bytes::Arena::default();
                    let arg = mem.push(&data)?;
                    let output = call(
                        &program,
                        worker,
                        vec![arg],
                        None,
                        &mut local,
                        &mut mem,
                        &mut numeric::Arrays::default(),
                    )?;
                    Ok(mem.get(output)?.to_vec())
                })?
            }
            Op::Post(i, j) => slots[*i] = budget.network.post(arena.get(slots[*j])?)?,
            Op::Wait(i, j) => slots[*i] = arena.push(&budget.network.wait(slots[*j])?)?,
            Op::Clock(i) => slots[*i] = budget.clock.ok_or("denied: missing clock grant")?,
            Op::Input(i) => slots[*i] = input.ok_or("denied")?,
            Op::Binary(i, k, l, r) if u.types[*l] == Ty::F64 => {
                slots[*i] = numeric::binary(k, slots[*l], slots[*r])?
            }
            Op::Binary(i, k, l, r) => slots[*i] = calc(k, slots[*l], slots[*r])?,
            Op::Call(i, j, v) => {
                slots[*i] = call(
                    p,
                    *j,
                    v.iter().map(|&k| slots[k]).collect(),
                    input,
                    budget,
                    arena,
                    arrays,
                )?
            }
            Op::Check(i, k) => {
                if slots[*i] == 0 {
                    return Err(format!("{}: {k} violated", u.name));
                }
            }
            Op::Tick => {
                budget.fuel = budget
                    .fuel
                    .checked_sub(1)
                    .ok_or("unknown: fuel exhausted")?
            }
            Op::Unless(i, to) => {
                if slots[*i] == 0 {
                    pc = *to
                }
            }
            Op::Next(v) => {
                scratch.clear();
                scratch.extend(v.iter().map(|&k| slots[k]));
                slots[..v.len()].copy_from_slice(&scratch);
                pc = u.header
            }
            Op::Return(i) => return Ok(slots[*i]),
            Op::Fail(n) => return Err(format!("{}: fail {n}", u.name)),
        }
    }
}
