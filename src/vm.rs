use super::*;
pub fn execute(p: &Program, input: Option<i64>, fuel: u64) -> Res<i64> {
    let mut left = fuel;
    call(p, p.entry, vec![], input, &mut left)
}
/// One shared bound prevents multiplying the full fuel budget by the domain size.
pub fn sweep(p: &Program, lo: i64, hi: i64) -> Res<u64> {
    if !p.units[p.entry].input {
        return Err("sweep needs ! input".into());
    }
    if hi < lo || hi.abs_diff(lo) >= 10000 {
        return Err("expected 1..10000 inputs".into());
    }
    let mut fuel = 1000000;
    for n in lo..=hi {
        call(p, p.entry, vec![], Some(n), &mut fuel).map_err(|e| format!("input {n}: {e}"))?;
    }
    Ok(hi.abs_diff(lo) + 1)
}
fn call(
    p: &Program,
    id: usize,
    mut slots: Vec<i64>,
    input: Option<i64>,
    fuel: &mut u64,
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
            Op::Const(i, n) => slots[*i] = *n,
            Op::Move(i, j) => slots[*i] = slots[*j],
            Op::Input(i) => slots[*i] = input.ok_or("denied")?,
            Op::Binary(i, k, l, r) => slots[*i] = calc(k, slots[*l], slots[*r])?,
            Op::Call(i, j, v) => {
                slots[*i] = call(p, *j, v.iter().map(|&k| slots[k]).collect(), input, fuel)?
            }
            Op::Check(i, k) => {
                if slots[*i] == 0 {
                    return Err(format!("{}: {k} violated", u.name));
                }
            }
            Op::Tick => *fuel = fuel.checked_sub(1).ok_or("unknown: fuel exhausted")?,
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
