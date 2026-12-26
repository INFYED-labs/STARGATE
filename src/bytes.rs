//! Immutable, per-run byte arena. Only typed IR can produce a handle.
use super::*;
use std::ops::Range;
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Fn {
    Data,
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
}
pub(super) fn signature(n: &str) -> Option<(Fn, &'static [Ty], Ty)> {
    use Ty::*;
    Some(match n {
        "data" => (Fn::Data, &[], Bytes),
        "len" => (Fn::Len, &[Bytes], Int),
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
    pub fn apply(&mut self, f: Fn, args: &[Slot], s: &[i64], work: &mut usize) -> Res<i64> {
        let a = |i: usize| s[args[i]];
        let cost = match f {
            Fn::Parse | Fn::Trim | Fn::Equal | Fn::Different => self.range(a(0))?.len(),
            Fn::Join => self.range(a(0))?.len() + self.range(a(1))?.len(),
            _ => 0,
        };
        *work = work
            .checked_sub(cost + 1)
            .ok_or("unknown: byte work budget exhausted")?;
        match f {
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
        }
    }
}
