use stargate::{Output, compile, evaluate};
#[test]
fn dispatch() {
    let src = include_str!("../examples/parallel.sg");
    let p = compile(src).unwrap();
    assert_eq!(
        evaluate(&p, None, Some(b" ORBIT "), 1000),
        Ok(Output::Bytes(b"orbit:7".to_vec()))
    );
    assert!(stargate::llvm_cli(&p).is_err());
    for bad in [
        src.replace("! tasks", ""),
        src.replace("await(count)", "await(name)"),
        src.replace(
            "bytes { _=>give ascii_lower",
            "bytes ! clock { _=>give ascii_lower",
        ),
        src.replace("spawn(size,payload)", "post(payload)"),
    ] {
        assert!(compile(&bad).is_err())
    }
}
#[test]
fn worker_failures() {
    let src = include_str!("../examples/parallel.sg");
    for (body, reason) in [("next(s)", "fuel"), ("fail 39", "fail 39")] {
        let p = compile(&src.replace("give decimal(len(s))", body)).unwrap();
        assert!(
            evaluate(&p, None, Some(b"hi"), 1000)
                .unwrap_err()
                .contains(reason)
        )
    }
}
