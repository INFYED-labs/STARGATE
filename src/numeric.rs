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
                let row = self
                    .values
                    .get(usize::try_from(a(0)).map_err(|_| bounds)?)
                    .ok_or(bounds)?;
                let index = || usize::try_from(a(1)).map_err(|_| bounds);
                match f {
                    Len => return Ok(row.len() as i64),
                    Get => return row.get(index()?).copied().ok_or(bounds.into()),
                    _ => (),
                }
                charge(work, row.len() + 1)?;
                let mut updated = row.clone();
                match f {
                    Set => *updated.get_mut(index()?).ok_or(bounds)? = a(2),
                    Push => updated.push(a(1)),
                    Pop => {
                        updated.pop().ok_or(bounds)?;
                    }
                    _ => return Err("invalid array operation".into()),
                }
                updated
            }
        };
        if row.len() > 65536 || self.cells + row.len() > 524288 || self.values.len() >= 65536 {
            return Err("unknown: array budget exhausted".into());
        }
        self.cells += row.len();
        let id = self.values.len();
        self.values.push(row);
        Ok(id as i64)
    }
}
