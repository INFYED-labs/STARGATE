use stargate::{compile, execute, sweep};
const ROOT: &str = include_str!("../examples/root.sg");
#[test]
fn root_oracle() {
    let p = compile(ROOT).unwrap();
    for n in 0i64..10000 {
        assert_eq!(execute(&p, Some(n), 150), Ok(n.isqrt()), "{n}")
    }
}
#[test]
fn sweep_limits() {
    let p = compile(ROOT).unwrap();
    assert_eq!(sweep(&p, 0, 9999), Ok(10000));
    for (lo, hi) in [(2, 1), (0, 10000), (i64::MIN, i64::MAX), (-1, 1)] {
        assert!(sweep(&p, lo, hi).is_err())
    }
    let mutated = compile(&ROOT.replace("candidate := k + 1", "candidate := k + 2")).unwrap();
    assert_eq!(
        sweep(&mutated, 0, 9).unwrap_err(),
        "input 1: root: leave violated"
    );
}
#[test]
fn single_byte_mutations() {
    for i in 0..ROOT.len() {
        for c in *b" #();0!\0" {
            let mut bytes = ROOT.as_bytes().to_vec();
            bytes[i] = c;
            let s = std::str::from_utf8(&bytes).unwrap();
            if let Ok(p) = compile(s) {
                let _ = execute(&p, Some(8), 128);
            }
        }
    }
}
