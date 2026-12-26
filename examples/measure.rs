use stargate::{compile, execute};
use std::{hint::black_box, time::Instant};
fn measure(label: &str, n: u32, mut f: impl FnMut()) {
    let mut samples = Vec::new();
    for _ in 0..11 {
        let now = Instant::now();
        for _ in 0..n {
            f();
        }
        samples.push(now.elapsed().as_nanos() / u128::from(n));
    }
    samples.sort();
    println!(
        "{label}: median {} ns/op, range {}..{}",
        samples[5], samples[0], samples[10]
    );
}
fn rust_sum(mut n: i64) -> i64 {
    let mut acc = 0i64;
    assert!(n >= 0);
    while n > 0 {
        acc = acc.checked_add(n).unwrap();
        n -= 1;
        assert!(acc >= 0)
    }
    acc
}
fn main() {
    let s = include_str!("series.sg");
    let p = compile(s).unwrap();
    let expected = rust_sum(60000);
    assert_eq!(execute(&p, None, 100000), Ok(expected));
    measure("frontend + checks + fold", 1000, || {
        black_box(compile(black_box(s)).unwrap());
    });
    measure("VM incl. contracts", 20, || {
        assert_eq!(execute(black_box(&p), None, 100000), Ok(expected))
    });
    measure("Rust checked loop, no fuel", 100, || {
        assert_eq!(rust_sum(black_box(60000)), expected)
    });
}
