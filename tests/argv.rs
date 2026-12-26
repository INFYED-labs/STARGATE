use std::process::Command;
#[test]
fn cli_input() {
    let out = Command::new(env!("CARGO_BIN_EXE_stargate"))
        .args(["build", "examples/identity.sg"])
        .output()
        .unwrap();
    assert!(
        out.status.success(),
        "{}",
        String::from_utf8_lossy(&out.stderr)
    );
    let path = String::from_utf8(out.stdout).unwrap();
    let run = |args: &[&str]| Command::new(path.trim()).args(args).output().unwrap();
    for s in [
        "0",
        "-0",
        "+17",
        "-32",
        "0003",
        "9223372036854775807",
        "-9223372036854775808",
    ] {
        let r = run(&[s]);
        assert!(r.status.success());
        assert_eq!(
            r.stdout,
            format!("{}\n", s.parse::<i64>().unwrap()).as_bytes()
        )
    }
    for s in [
        "",
        " ",
        "2 ",
        "-",
        "+",
        "--8",
        "1x",
        "9223372036854775808",
        "-9223372036854775809",
        "90000000000000000000000",
    ] {
        assert_eq!(run(&[s]).status.code(), Some(27), "{s}")
    }
    assert_eq!(run(&[]).status.code(), Some(27));
    assert_eq!(run(&["1", "2"]).status.code(), Some(27));
}
