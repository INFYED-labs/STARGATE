//! Scalar-only ABI: the compiler never hands a guest pointer to Rust.
use stargate::NativeState;
use std::cell::RefCell;
thread_local! {static STATE: RefCell<NativeState>=RefCell::new(NativeState::default());}
// SAFETY: sg03_* symbols are reserved for this version of the generated LLVM module.
#[unsafe(no_mangle)]
pub extern "C" fn sg03_arg(value: i64) {
    STATE.with_borrow_mut(|s| s.arg(value))
}
// SAFETY: reserved symbol, only fixed width integer arguments, no borrowed memory.
#[unsafe(no_mangle)]
pub extern "C" fn sg03_apply(group: i32, opcode: i32) -> i64 {
    match STATE.with_borrow_mut(|s| s.apply(group, opcode)) {
        Ok(v) => v,
        Err(e) => {
            eprintln!("error: {e}");
            std::process::exit(if e.starts_with("unknown:") { 22 } else { 28 })
        }
    }
}
