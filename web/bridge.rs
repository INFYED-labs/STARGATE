//! One fresh instance per evaluation. JS writes at most CAP bytes into the exported buffer.
use std::cell::RefCell;
const CAP: usize = 65536;
thread_local! { static BUFFER: RefCell<Box<[u8]>> = RefCell::new(vec![0; CAP].into_boxed_slice()); }

// SAFETY: these unique export names belong to this standalone module, never a host library.
#[unsafe(no_mangle)]
pub extern "C" fn sg_buffer() -> *mut u8 {
    BUFFER.with(|b| b.borrow_mut().as_mut_ptr())
}

// SAFETY: same symbol isolation as sg_buffer. No untrusted pointer crosses into Rust.
#[unsafe(no_mangle)]
pub extern "C" fn sg_run(len: usize, granted: u32, input: i64) -> i32 {
    BUFFER.with(|b| {
        let mut buf = b.borrow_mut();
        let outcome = buf
            .get(..len)
            .and_then(|s| std::str::from_utf8(s).ok())
            .ok_or_else(|| "Invalid source buffer".to_owned())
            .and_then(stargate::compile)
            .and_then(|p| stargate::execute(&p, (granted == 1).then_some(input), 100000));
        let (text, sign) = match outcome {
            Ok(n) => (n.to_string(), 1),
            Err(e) => (e, -1),
        };
        let size = text.len().min(CAP);
        buf[..size].copy_from_slice(&text.as_bytes()[..size]);
        sign * i32::try_from(size).expect("buffer fits i32")
    })
}
