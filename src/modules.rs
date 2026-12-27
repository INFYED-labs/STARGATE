use crate::{Res, front};
use std::{collections::BTreeSet, io::Read, path::Path};
/// Resolve explicit imports in dependency order, preserving the single shared namespace.
pub fn resolve(source: &str, root: Option<&Path>) -> Res<String> {
    let mut graph = Graph {
        root,
        active: BTreeSet::new(),
        done: BTreeSet::new(),
        merged: String::new(),
        remaining: 1048576,
    };
    graph.visit(source)?;
    Ok(graph.merged)
}
struct Graph<'a> {
    root: Option<&'a Path>,
    active: BTreeSet<String>,
    done: BTreeSet<String>,
    merged: String,
    remaining: usize,
}
impl Graph<'_> {
    fn visit(&mut self, s: &str) -> Res<()> {
        self.remaining = self
            .remaining
            .checked_sub(s.len())
            .ok_or("module byte limit")?;
        let tokens = front::lex(s)?;
        let mut i = 0;
        while tokens[i].0 == "import" {
            let name = tokens[i + 1].0;
            if !name.starts_with(|c: char| c.is_ascii_alphabetic())
                || tokens.get(i + 2).map(|t| t.0) != Some(";")
            {
                return Err("expected import name;".into());
            }
            i += 3;
            if self.done.contains(name) {
                continue;
            }
            if self.active.len() >= 32 || self.active.len() + self.done.len() >= 256 {
                return Err("module count limit".into());
            }
            if !self.active.insert(name.to_string()) {
                return Err(format!("circular import {name}"));
            }
            let path = self
                .root
                .ok_or("denied: imports require --modules DIR")?
                .join(format!("{name}.sg"));
            let meta = path
                .symlink_metadata()
                .map_err(|e| format!("{name}: {e}"))?;
            if !meta.is_file() {
                return Err("module must be a regular non-link file".into());
            }
            let mut data = String::new();
            std::fs::File::open(path)
                .and_then(|f| f.take(65537).read_to_string(&mut data))
                .map_err(|e| e.to_string())?;
            self.visit(&data)?;
            self.active.remove(name);
            self.done.insert(name.to_owned());
        }
        if !self.active.is_empty()
            && tokens[i..]
                .windows(2)
                .any(|w| w[0].0 == "gate" && w[1].0 == "main")
        {
            return Err("import cannot define main".into());
        }
        if !self.merged.is_empty() {
            self.merged.push('\n')
        }
        self.merged
            .push_str(&s[if i == 0 { 0 } else { tokens[i].1 }..]);
        Ok(())
    }
}
