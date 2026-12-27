//! Typed operations on binary64 and immutable snapshots of numeric arrays.
use super::*;
#[derive(Clone, Copy, Debug)]
pub(super) enum Fn {
    Ints,
    Floats,
    Len,
    Get,
    Set,
    Push,
    Pop,
    Real,
    Trunc,
    Sqrt,
    Pow,
    Abs,
    Min,
    Max,
    Format,
    Thaw,
    Write,
    Freeze,
}
impl Fn {
    pub fn lookup(name: &str) -> Option<Self> {
        use self::Fn::*;
        Some(match name {
            "ints" => Ints,
            "floats" => Floats,
            "len" => Len,
            "get" => Get,
            "set" => Set,
            "push" => Push,
            "pop" => Pop,
            "real" => Real,
            "trunc" => Trunc,
            "sqrt" => Sqrt,
            "pow" => Pow,
            "abs" => Abs,
            "min" => Min,
            "max" => Max,
            "format" => Format,
            "thaw" => Thaw,
            "write" => Write,
            "freeze" => Freeze,
            _ => return None,
        })
    }
    pub fn result(self, ts: &[Ty]) -> Res<Ty> {
        use Ty::*;
        let array = ts.first().copied().unwrap_or(Bit);
        let elem = if array == Ints { Int } else { F64 };
        let valid = matches!(array, Ints | Floats);
        Ok(match self {
            Self::Ints if ts.iter().all(|t| *t == Int) => Ints,
            Self::Floats if ts.iter().all(|t| *t == F64) => Floats,
            Self::Len if valid && ts.len() == 1 => Int,
            Self::Get if valid && ts == [array, Int] => elem,
            Self::Set if valid && ts == [array, Int, elem] => array,
            Self::Push if valid && ts == [array, elem] => array,
            Self::Pop if valid && ts.len() == 1 => array,
            Self::Thaw if ts == [Ints] => IBuf,
            Self::Thaw if ts == [Floats] => FBuf,
            Self::Freeze if ts == [IBuf] => Ints,
            Self::Freeze if ts == [FBuf] => Floats,
            Self::Write if ts == [IBuf, Int, Int] || ts == [FBuf, Int, F64] => array,
            Self::Real if ts == [Int] => F64,
            Self::Trunc if ts == [F64] => Int,
            Self::Format if ts == [F64] => Bytes,
            Self::Sqrt | Self::Abs if ts == [F64] => F64,
            Self::Pow | Self::Min | Self::Max if ts == [F64, F64] => F64,
            _ => return Err(format!("invalid arguments to {self:?}: {ts:?}")),
        })
    }
}
fn encode(x: f64) -> i64 {
    i64::from_ne_bytes(x.to_ne_bytes())
}
fn decode(x: i64) -> f64 {
    f64::from_ne_bytes(x.to_ne_bytes())
}
pub fn binary(op: &str, l: i64, r: i64) -> Res<i64> {
    let (a, b) = (decode(l), decode(r));
    Ok(match op {
        "+" => encode(a + b),
        "-" => encode(a - b),
        "*" => encode(a * b),
        "/" => encode(a / b),
        "%" => encode(a % b),
        "==" => i64::from(a == b),
        "!=" => i64::from(a != b),
        "<" => i64::from(a < b),
        ">" => i64::from(a > b),
        "<=" => i64::from(a <= b),
        ">=" => i64::from(a >= b),
        _ => return Err("invalid float operator".into()),
    })
}
#[derive(Default)]
pub struct Arrays {
    values: Vec<Vec<i64>>,
    views: Vec<(usize, usize)>,
    cells: usize,
}
impl Arrays {
    pub fn apply(
        &mut self,
        f: Fn,
        args: &[Slot],
        s: &[i64],
        work: &mut usize,
        bytes: &mut bytes::Arena,
    ) -> Res<i64> {
        use self::Fn::*;
        let a = |i: usize| s[args[i]];
        let x = |i| decode(a(i));
        let charge = |w: &mut usize, n: usize| -> Res<()> {
            *w = w
                .checked_sub(n)
                .ok_or("unknown: numeric work budget exhausted")?;
            Ok(())
        };
        charge(work, 1)?;
        let row = match f {
            Real => return Ok(encode(a(0) as f64)),
            Trunc => {
                let v = x(0).trunc();
                if !(-9223372036854775808.0..9223372036854775808.0).contains(&v) {
                    return Err("invalid f64 to int conversion".into());
                }
                return Ok(v as i64);
            }
            Sqrt => return Ok(encode(x(0).sqrt())),
            Abs => return Ok(encode(x(0).abs())),
            Pow => return Ok(encode(x(0).powf(x(1)))),
            Min => return Ok(encode(x(0).min(x(1)))),
            Max => return Ok(encode(x(0).max(x(1)))),
            Format => {
                let text = x(0).to_string();
                charge(work, text.len())?;
                return bytes.push(text.as_bytes());
            }
            Ints | Floats => {
                charge(work, args.len())?;
                args.iter().map(|&i| s[i]).collect()
            }
            _ => {
                let bounds = "array index out of bounds";
                let &(id, len) = self
                    .views
                    .get(usize::try_from(a(0)).map_err(|_| bounds)?)
                    .ok_or(bounds)?;
                let index = || usize::try_from(a(1)).map_err(|_| bounds);
                let row = &self.values[id][..len];
                match f {
                    Freeze => return Ok(a(0)),
                    Write => {
                        let k = index()?;
                        if k >= len {
                            return Err(bounds.into());
                        }
                        self.values[id][k] = a(2);
                        return Ok(a(0));
                    }
                    Len => return Ok(len as i64),
                    Get => return row.get(index()?).copied().ok_or(bounds.into()),
                    Pop => return self.view(id, len.checked_sub(1).ok_or(bounds)?),
                    // A prefix never observes the tail. Only branch copies need new storage.
                    Push if len == self.values[id].len() => {
                        if len >= 65536 || self.cells >= 524288 {
                            return Err("unknown: array budget exhausted".into());
                        }
                        self.values[id].push(a(1));
                        self.cells += 1;
                        return self.view(id, len + 1);
                    }
                    _ => {}
                }
                charge(work, len + 1)?;
                let mut copy = row.to_vec();
                match f {
                    Thaw => (),
                    Set => *copy.get_mut(index()?).ok_or(bounds)? = a(2),
                    Push => copy.push(a(1)),
                    _ => return Err("invalid array operation".into()),
                }
                copy
            }
        };
        if row.len() > 65536 || self.cells + row.len() > 524288 || self.values.len() >= 65536 {
            return Err("unknown: array budget exhausted".into());
        }
        self.cells += row.len();
        let id = self.values.len();
        let len = row.len();
        self.values.push(row);
        self.view(id, len)
    }
    fn view(&mut self, id: usize, len: usize) -> Res<i64> {
        if self.views.len() >= 65536 {
            return Err("unknown: array budget exhausted".into());
        }
        let handle = self.views.len();
        self.views.push((id, len));
        Ok(handle as i64)
    }
}
impl Fn {
    pub const ALL: &'static [Self] = &[
        Self::Ints,
        Self::Floats,
        Self::Len,
        Self::Get,
        Self::Set,
        Self::Push,
        Self::Pop,
        Self::Real,
        Self::Trunc,
        Self::Sqrt,
        Self::Pow,
        Self::Abs,
        Self::Min,
        Self::Max,
        Self::Format,
        Self::Thaw,
        Self::Write,
        Self::Freeze,
    ];
}
