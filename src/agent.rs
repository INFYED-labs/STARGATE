use super::*;
use std::collections::BTreeSet;
// JSON strings here contain only validated identifiers or printable AST debug text.
pub fn inspect(s: &str) -> Res<String> {
    describe(s, false)
}
pub fn inspect_linked(s: &str) -> Res<String> {
    describe(s, true)
}
fn describe(s: &str, linked: bool) -> Res<String> {
    let p = if linked {
        compile_linked(s)?
    } else {
        compile(s)?
    };
    let mut rows = vec![];
    for (g, u) in front::module(s, linked)?.1.iter().zip(&p.units) {
        let calls = u
            .code
            .iter()
            .filter_map(|op| {
                if let Op::Call(_, j, _) | Op::Spawn(_, j, _) = op {
                    Some(&p.units[*j].name)
                } else {
                    None
                }
            })
            .collect::<BTreeSet<_>>()
            .into_iter()
            .collect::<Vec<_>>();
        let mut nodes = vec![];
        for ((n, x), &i) in g.bindings.iter().zip(&u.locals) {
            let id = format!("{}.{n}", g.name);
            let expr = format!("{x:?}");
            let t = u.types[i];
            nodes.push(format!(
                r#"{{"id":{id:?},"type":"{t:?}","linear":{},"expr":{expr:?}}}"#,
                t.linear()
            ))
        }
        let params = g
            .params
            .iter()
            .map(|(n, t)| format!(r#"{{"name":{n:?},"type":"{t:?}"}}"#))
            .collect::<Vec<_>>()
            .join(",");
        let clauses = [&g.enter, &g.hold, &g.leave].map(|x| format!("{x:?}"));
        rows.push(format!(r#"{{"gate":{:?},"params":[{params}],"return":"{:?}","input":{},"data":{},"clock":{},"net":{},"tasks":{},"calls":{calls:?},"enter":{:?},"hold":{:?},"leave":{:?},"bindings":[{}]}}"#,g.name,u.ret,u.input,u.data,u.clock,u.net,u.tasks,clauses[0],clauses[1],clauses[2],nodes.join(",")));
    }
    Ok(format!(r#"{{"protocol":1,"gates":[{}]}}"#, rows.join(",")))
}

/// Read-only transaction: only a single expression may change. Never publish it.
pub fn propose(s: &str, id: &str, expr: &str) -> Res<String> {
    propose_with(s, id, expr, None, None)
}
pub fn propose_with(
    s: &str,
    id: &str,
    expr: &str,
    input: Option<i64>,
    data: Option<&[u8]>,
) -> Res<String> {
    let original = compile(s)?;
    if expr.len() > 4096
        || expr.contains('#')
        || front::lex(expr)?
            .iter()
            .any(|(t, _)| matches!(*t, ";" | "{" | "}" | "=>" | ":="))
    {
        return Err("protected: expected one expression".into());
    }
    for (j, g) in front::parse(s)?.iter().enumerate() {
        for (i, (name, _)) in g.bindings.iter().enumerate() {
            if id == format!("{}.{name}", g.name) {
                let mut candidate = s.to_owned();
                candidate.replace_range(g.spans[i].clone(), expr);
                let p = compile(&candidate)?;
                let types = |u: &Unit| u.locals.iter().map(|&k| u.types[k]).collect::<Vec<_>>();
                if types(&original.units[j]) != types(&p.units[j]) {
                    return Err("protected: binding types changed".into());
                }
                evaluate(&p, input, data, 100000)?;
                return Ok(candidate);
            }
        }
    }
    Err("unknown editable binding".into())
}
