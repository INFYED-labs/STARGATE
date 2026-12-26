use std::process::Command;
fn cli(file: &str, args: &[&str]) -> std::process::Output {
    Command::new(env!("CARGO_BIN_EXE_stargate"))
        .args(["run", file])
        .args(args)
        .output()
        .unwrap()
}
#[test]
fn file_grant() {
    let path = "examples/lines.sg";
    let r = cli(path, &["--data", path]);
    assert!(r.status.success(), "{:?}", r.stderr);
    let n = include_bytes!("../examples/lines.sg")
        .iter()
        .filter(|&&x| x == 10)
        .count();
    assert_eq!(r.stdout, format!("{n}\n").as_bytes());
    assert!(!cli(path, &[]).status.success());
}
#[test]
fn calculator() {
    for (s, n) in [
        ("21*2", 42),
        ("-7/-2", 3),
        (" 5+-11\n", -6),
        ("-8%3", -2),
        ("7-4", 3),
    ] {
        let r = cli("examples/calculator.sg", &["--text", s]);
        assert_eq!(r.stdout, format!("Result: {n}\n").as_bytes(), "{s}");
    }
    for s in ["", "x", "2+", "1/0", "3?5", "9223372036854775807+1"] {
        assert!(
            !cli("examples/calculator.sg", &["--text", s])
                .status
                .success()
        )
    }
}
