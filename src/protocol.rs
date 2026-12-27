//! Minimal JSON profile for an edit: exactly ["gate.binding", "expression"].
pub fn escape(text: &str) -> String {
    text.chars()
        .map(|c| match c {
            '"' | '\\' => format!("\\{c}"),
            c if c.is_control() => format!("\\u{:04x}", u32::from(c)),
            c => c.to_string(),
        })
        .collect()
}
pub fn patch(input: &str) -> Result<(String, String), String> {
    let err = "expected [\"gate.binding\",\"expression\"] (printable ASCII strings)";
    if input.len() > 8192 {
        return Err("patch too large".into());
    }
    fn ws(s: &str) -> &str {
        s.trim_start_matches([' ', '\r', '\n', '\t'])
    }
    fn string(s: &str) -> Option<(String, &str)> {
        let mut rest = ws(s).strip_prefix('"')?.chars();
        let mut text = String::new();
        loop {
            match rest.next()? {
                '"' => return Some((text, rest.as_str())),
                '\\' => match rest.next()? {
                    c @ ('"' | '\\' | '/') => text.push(c),
                    _ => return None,
                },
                c @ ' '..='~' => text.push(c),
                _ => return None,
            }
        }
    }
    let (id, s) = string(ws(input).strip_prefix('[').ok_or(err)?).ok_or(err)?;
    let (expr, s) = string(ws(s).strip_prefix(',').ok_or(err)?).ok_or(err)?;
    if !ws(ws(s).strip_prefix(']').ok_or(err)?).is_empty() {
        return Err(err.into());
    }
    Ok((id, expr))
}
