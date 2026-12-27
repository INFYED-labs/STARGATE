use stargate::{compile, execute};
use std::{hint::black_box, time::Instant};
type Case = (&'static str, &'static str, fn(i64) -> i64);
pub fn run() -> Result<(), String> {
    let cases: [Case; 3] = [
        (
            "integer",
            "gate main()->int ! input{x:=input();_=>give x*x+3;}",
            |n| n * n + 3,
        ),
        ("array", include_str!("../examples/rank.sg"), |n| {
            let scores = black_box([0.25, n as f64 / 100.0, 0.75]);
            let mut best = 0;
            for i in 1..scores.len() {
                if scores[i] > scores[best] {
                    best = i
                }
            }
            best as i64
        }),
        (
            "float",
            "gate main()->int ! input{_=>give trunc(sqrt(real(input()))*100.0);}",
            |n| ((n as f64).sqrt() * 100.0) as i64,
        ),
    ];
    for (name, src, reference) in cases {
        let start = Instant::now();
        for _ in 0..100 {
            black_box(compile(black_box(src))?);
        }
        let compile_ns = start.elapsed().as_nanos() / 100;
        let p = compile(src)?;
        for n in 0..1000 {
            if execute(&p, Some(n), 100)? != reference(n) {
                return Err(format!("{name} mismatch at {n}"));
            }
        }
        let start = Instant::now();
        for n in 0..10000 {
            black_box(execute(&p, Some(black_box(n % 1000)), 100)?);
        }
        let vm_ns = start.elapsed().as_nanos() / 10000;
        let start = Instant::now();
        for n in 0..10000 {
            black_box(reference(black_box(n % 1000)));
        }
        let rust_ps = start.elapsed().as_nanos() * 1000 / 10000;
        println!("{name} compile={compile_ns}ns vm={vm_ns}ns rust_oracle={rust_ps}ps matches=1000");
    }
    let grow = compile(
        "gate grow(a:ints,n:int)->int{len(a)==n=>give n;_=>next(push(a,1),n);}gate main()->int ! input{_=>give grow(ints(),input());}",
    )?;
    for n in [64, 128, 256, 512, 1024] {
        let start = Instant::now();
        match execute(&grow, Some(n), 2000) {
            Ok(got) if got == n => {
                println!("push n={n} elapsed_us={}", start.elapsed().as_micros())
            }
            Err(e) if e.starts_with("unknown:") => println!("push n={n} {e}"),
            _ => return Err(format!("push mismatch at {n}")),
        }
    }
    Ok(())
}
