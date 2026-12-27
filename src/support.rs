//! Runtime primitives only, no compiler, PC or guest control flow.
use super::*;
use std::io::Read;
pub struct NativeState {
    args: Vec<i64>,
    bytes: bytes::Arena,
    arrays: numeric::Arrays,
    work: usize,
}
impl Default for NativeState {
    fn default() -> Self {
        Self {
            args: vec![],
            bytes: Default::default(),
            arrays: Default::default(),
            work: 16777216,
        }
    }
}
impl NativeState {
    pub fn arg(&mut self, v: i64) {
        self.args.push(v)
    }
    pub fn apply(&mut self, group: i32, opcode: i32) -> Res<i64> {
        let key = usize::try_from(opcode).map_err(|_| "invalid opcode")?;
        let slots = (0..self.args.len()).collect::<Vec<_>>();
        let value = match group {
            0 => {
                let f = numeric::Fn::ALL.get(key).ok_or("numeric opcode")?;
                self.arrays
                    .apply(*f, &slots, &self.args, &mut self.work, &mut self.bytes)?
            }
            1 => {
                let f = bytes::Fn::ALL.get(key).ok_or("byte opcode")?;
                self.bytes.apply(*f, &slots, &self.args, &mut self.work)?
            }
            2 => {
                self.work = self
                    .work
                    .checked_sub(self.args.len() + 1)
                    .ok_or("unknown: byte work budget exhausted")?;
                let literal = self
                    .args
                    .iter()
                    .map(|&v| u8::try_from(v))
                    .collect::<Result<Vec<_>, _>>()
                    .map_err(|_| "invalid literal")?;
                self.bytes.push(&literal)?
            }
            3 => {
                println!("{}", f64::from_ne_bytes(self.args[0].to_ne_bytes()));
                0
            }
            4 => {
                let text = std::str::from_utf8(self.bytes.get(self.args[0])?)
                    .map_err(|_| "non-UTF-8 output")?;
                if text
                    .chars()
                    .any(|c| c.is_control() && !matches!(c, '\n' | '\t'))
                {
                    return Err("unsafe control character in text output".into());
                }
                println!("{text}");
                0
            }
            5 => {
                let mut data = vec![];
                std::io::stdin()
                    .take(65537)
                    .read_to_end(&mut data)
                    .map_err(|e| e.to_string())?;
                self.bytes = bytes::Arena::new(Some(&data))?;
                0
            }
            _ => return Err("bad runtime primitive".into()),
        };
        self.args.clear();
        Ok(value)
    }
}
