use stargate::{Output, compile, evaluate_at, execute, llvm_cli};
use std::process::Command;
fn cli(args: &[&str]) -> std::process::Output {
    Command::new(env!("CARGO_BIN_EXE_stargate"))
        .args(args)
        .output()
        .unwrap()
}
#[test]
fn grants() {
    let p = compile(include_str!("../examples/stamp.sg")).unwrap();
    assert_eq!(
        evaluate_at(&p, None, Some(b" test "), 10, Some(123)),
        Ok(Output::Bytes(b"123: test".to_vec()))
    );
    assert!(evaluate_at(&p, None, Some(b""), 10, None).is_err());
    assert!(llvm_cli(&p).is_err());
    for s in [
        "gate main()->int{_=>give clock();}",
        "gate t()->int ! clock{_=>give clock();}gate main()->int{_=>give t();}",
        "gate main()->int ! clock leave clock()==0{_=>give 0;}",
    ] {
        assert!(compile(s).is_err());
    }
}
#[test]
fn output() {
    let path = format!(
        "target/stamp-{}-{}",
        std::process::id(),
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_nanos()
    );
    let args = [
        "run",
        "examples/stamp.sg",
        "--text",
        "hello",
        "--out",
        &path,
        "--clock",
    ];
    assert!(!cli(&args[..6]).status.success());
    assert!(!std::path::Path::new(&path).exists());
    assert!(cli(&args).status.success());
    let saved = std::fs::read_to_string(&path).unwrap();
    assert!(saved.ends_with(": hello"));
    assert!(!cli(&args).status.success());
    assert_eq!(std::fs::read_to_string(path).unwrap(), saved);
}
#[test]
fn agent() {
    let path = "examples/rank.sg";
    let before = std::fs::read(path).unwrap();
    let modify = |patch: &str| cli(&["modify", path, "--json", patch, "--input", "90"]);
    assert!(
        modify(r#"["main.scores","floats(1.0,0.0)"]"#)
            .status
            .success()
    );
    for patch in [
        r#"["main.scores","floats()"]"#,
        r#"["main.scores","ints()"]"#,
        r#"["main.scores","floats(); x:=1"]"#,
        r#"["main.scores","floats()"]x"#,
        r#"["best.leave","true"]"#,
    ] {
        assert!(!modify(patch).status.success());
    }
    assert_eq!(std::fs::read(path).unwrap(), before);
}
#[test]
fn limits() {
    let p = compile(
        "gate more(a:ints)->int{_=>next(push(a,0));}gate main()->int{_=>give more(ints());}",
    )
    .unwrap();
    assert_eq!(
        execute(&p, None, 100000).unwrap_err(),
        "unknown: array budget exhausted"
    );
}
#[test]
fn ieee() {
    for (expr, want) in [("1.0/0.0", "inf"), ("0.0/0.0", "NaN"), ("0.5*0.5", "0.25")] {
        let p = compile(&format!("gate main()->bytes{{_=>give format({expr});}}")).unwrap();
        assert_eq!(
            evaluate_at(&p, None, None, 10, None),
            Ok(Output::Bytes(want.as_bytes().to_vec()))
        );
    }
}
