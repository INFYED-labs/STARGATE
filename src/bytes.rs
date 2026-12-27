//! Immutable, per-run byte arena. Only typed IR can produce a handle.
use super::*;
use std::ops::Range;
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Fn {
    Data,
    Dict,
    Put,
    Lookup,
    Has,
    Erase,
    Json,
    Pointer,
    Text,
    Quote,
    Dump,
    Len,
    At,
    Slice,
    Join,
    Decimal,
    Parse,
    Trim,
    Equal,
    Different,
    Byte,
    AsciiLower,
    Contains,
}
pub(super) fn signature(n: &str) -> Option<(Fn, &'static [Ty], Ty)> {
    use Ty::*;
    Some(match n {
        "ascii_lower" => (Fn::AsciiLower, &[Bytes], Bytes),
        "contains" => (Fn::Contains, &[Bytes, Bytes], Bit),
        "dict" => (Fn::Dict, &[], Dict),
        "put" => (Fn::Put, &[Dict, Bytes, Bytes], Dict),
        "lookup" => (Fn::Lookup, &[Dict, Bytes], Bytes),
        "has" => (Fn::Has, &[Dict, Bytes], Bit),
        "erase" => (Fn::Erase, &[Dict, Bytes], Dict),
        "json" => (Fn::Json, &[Bytes], Json),
        "pointer" => (Fn::Pointer, &[Json, Bytes], Json),
        "text" => (Fn::Text, &[Json], Bytes),
        "quote" => (Fn::Quote, &[Bytes], Bytes),
        "dump" => (Fn::Dump, &[Json], Bytes),
        "data" => (Fn::Data, &[], Bytes),
        "at" => (Fn::At, &[Bytes, Int], Int),
        "slice" => (Fn::Slice, &[Bytes, Int, Int], Bytes),
        "join" => (Fn::Join, &[Bytes, Bytes], Bytes),
        "decimal" => (Fn::Decimal, &[Int], Bytes),
        "parse" => (Fn::Parse, &[Bytes], Int),
        "trim" => (Fn::Trim, &[Bytes], Bytes),
        "byte" => (Fn::Byte, &[Int], Bytes),
        _ => return None,
    })
}
#[derive(Default)]
pub(super) struct Arena {
    pool: Vec<u8>,
    views: Vec<Range<usize>>,
    grant: Option<i64>,
}
fn index(n: i64) -> Res<usize> {
    usize::try_from(n).map_err(|_| "byte index out of bounds".into())
}
impl Arena {
    pub fn new(data: Option<&[u8]>) -> Res<Self> {
        let mut arena = Self::default();
        if let Some(d) = data {
            if d.len() > DATA_LIMIT {
                return Err("data exceeds 65536 bytes".into());
            }
            arena.grant = Some(arena.push(d)?)
        }
        Ok(arena)
    }
    fn view(&mut self, r: Range<usize>) -> Res<i64> {
        if self.views.len() >= 131072 {
            return Err("unknown: byte view budget exhausted".into());
        }
        let i = i64::try_from(self.views.len()).map_err(|_| "view index")?;
        self.views.push(r);
        Ok(i)
    }
    fn room(&self, n: usize) -> Res<()> {
        if n > DATA_LIMIT {
            return Err("value exceeds 65536 bytes".into());
        }
        if self.pool.len() + n > 4194304 {
            return Err("unknown: byte arena exhausted".into());
        }
        Ok(())
    }
    pub fn push(&mut self, d: &[u8]) -> Res<i64> {
        self.room(d.len())?;
        let start = self.pool.len();
        self.pool.extend_from_slice(d);
        self.view(start..self.pool.len())
    }
    fn range(&self, i: i64) -> Res<Range<usize>> {
        self.views
            .get(index(i)?)
            .cloned()
            .ok_or_else(|| "invalid byte handle".into())
    }
    pub fn get(&self, i: i64) -> Res<&[u8]> {
        Ok(&self.pool[self.range(i)?])
    }
    fn document(&mut self, f: Fn, args: &[Slot], s: &[i64], work: &mut usize) -> Res<i64> {
        use serde_json::Value;
        let arg = |i: usize| self.get(s[args[i]]);
        let string = |i| std::str::from_utf8(arg(i)?).map_err(|_| "expected UTF-8".to_string());
        for &i in args {
            *work = work
                .checked_sub(self.get(s[i])?.len() + 1)
                .ok_or("unknown: document budget exhausted")?;
        }
        let encoded = |v: &Value| serde_json::to_vec(v).map_err(|e| e.to_string());
        if f == Fn::Dict {
            return self.push(b"{}");
        }
        if f == Fn::Quote {
            return self.push(&encoded(&Value::String(string(0)?.into()))?);
        }
        if f == Fn::Dump {
            return Ok(s[args[0]]);
        }
        let mut doc: Value =
            serde_json::from_slice(arg(0)?).map_err(|e| format!("invalid JSON: {e}"))?;
        let result = match f {
            Fn::Json => return Ok(s[args[0]]),
            Fn::Pointer => encoded(doc.pointer(string(1)?).ok_or("missing JSON pointer")?)?,
            Fn::Text => doc
                .as_str()
                .ok_or("expected JSON string")?
                .as_bytes()
                .to_vec(),
            Fn::Lookup => doc
                .get(string(1)?)
                .and_then(Value::as_str)
                .ok_or("missing dictionary key")?
                .as_bytes()
                .to_vec(),
            Fn::Has => return Ok(i64::from(doc.get(string(1)?).is_some())),
            Fn::Put | Fn::Erase => {
                let map = doc.as_object_mut().ok_or("expected dictionary")?;
                if f == Fn::Put {
                    map.insert(string(1)?.into(), Value::String(string(2)?.into()));
                } else {
                    map.remove(string(1)?);
                }
                encoded(&doc)?
            }
            _ => return Err("invalid document operation".into()),
        };
        self.push(&result)
    }
    pub fn apply(&mut self, f: Fn, args: &[Slot], s: &[i64], work: &mut usize) -> Res<i64> {
        let a = |i: usize| s[args[i]];
        if matches!(
            f,
            Fn::Dict
                | Fn::Put
                | Fn::Lookup
                | Fn::Has
                | Fn::Erase
                | Fn::Json
                | Fn::Pointer
                | Fn::Text
                | Fn::Quote
                | Fn::Dump
        ) {
            return self.document(f, args, s, work);
        }
        let cost = match f {
            Fn::Contains => self
                .range(a(0))?
                .len()
                .saturating_mul(self.range(a(1))?.len())
                .min(16777217),
            Fn::AsciiLower | Fn::Parse | Fn::Trim | Fn::Equal | Fn::Different => {
                self.range(a(0))?.len()
            }
            Fn::Join => self.range(a(0))?.len() + self.range(a(1))?.len(),
            _ => 0,
        };
        *work = work
            .checked_sub(cost + 1)
            .ok_or("unknown: byte work budget exhausted")?;
        match f {
            Fn::AsciiLower => self.push(&self.get(a(0))?.to_ascii_lowercase()),
            Fn::Contains => {
                let pattern = self.get(a(1))?;
                Ok(i64::from(
                    pattern.is_empty()
                        || self.get(a(0))?.windows(pattern.len()).any(|w| w == pattern),
                ))
            }
            Fn::Data => self
                .grant
                .ok_or_else(|| "denied: missing data grant".into()),
            Fn::Len => i64::try_from(self.range(a(0))?.len()).map_err(|_| "length overflow".into()),
            Fn::At => self
                .get(a(0))?
                .get(index(a(1))?)
                .copied()
                .map(i64::from)
                .ok_or_else(|| "byte index out of bounds".into()),
            Fn::Slice => {
                let r = self.range(a(0))?;
                let (l, h) = (index(a(1))?, index(a(2))?);
                if l > h || h > r.len() {
                    return Err("slice out of bounds".into());
                }
                self.view(r.start + l..r.start + h)
            }
            Fn::Join => {
                self.room(cost)?;
                let start = self.pool.len();
                for i in 0..2 {
                    self.pool.extend_from_within(self.range(a(i))?)
                }
                self.view(start..self.pool.len())
            }
            Fn::Decimal => self.push(a(0).to_string().as_bytes()),
            Fn::Byte => self.push(&[u8::try_from(a(0)).map_err(|_| "byte outside 0..255")?]),
            Fn::Parse => std::str::from_utf8(self.get(a(0))?)
                .ok()
                .and_then(|x| x.parse::<i64>().ok())
                .ok_or_else(|| "invalid signed decimal integer".into()),
            Fn::Trim => {
                let r = self.range(a(0))?;
                let d = &self.pool[r.clone()];
                let start = r.end - d.trim_ascii_start().len();
                self.view(start..start + d.trim_ascii().len())
            }
            Fn::Equal | Fn::Different => Ok(i64::from(
                (self.get(a(0))? == self.get(a(1))?) == (f == Fn::Equal),
            )),
            _ => Err("unexpected byte operation".into()),
        }
    }
}
impl Fn {
    pub const ALL: &'static [Self] = &[
        Self::Data,
        Self::Dict,
        Self::Put,
        Self::Lookup,
        Self::Has,
        Self::Erase,
        Self::Json,
        Self::Pointer,
        Self::Text,
        Self::Quote,
        Self::Dump,
        Self::Len,
        Self::At,
        Self::Slice,
        Self::Join,
        Self::Decimal,
        Self::Parse,
        Self::Trim,
        Self::Equal,
        Self::Different,
        Self::Byte,
        Self::AsciiLower,
        Self::Contains,
    ];
}
