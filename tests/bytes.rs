use stargate::{Output, compile, evaluate, llvm_cli};
fn run(source: &str, data: Option<&[u8]>) -> Result<Output, String> {
    evaluate(&compile(source)?, None, data, 100000)
}
#[test]
fn bounds() {
    for expr in [
        r#"at("",0)"#,
        r#"at("a",0-1)"#,
        r#"at("a",1)"#,
        r#"len(slice("ab",2,1))"#,
        r#"len(slice("ab",0,3))"#,
        "len(byte(256))",
        "len(byte(0-1))",
        r#"parse("9223372036854775808")"#,
    ] {
        let p = compile(&format!("gate main()->int{{_=>give {expr};}}")).unwrap();
        assert!(evaluate(&p, None, None, 100).is_err(), "{expr}");
    }
}
#[test]
fn grant_is_not_ambient() {
    for s in [
        "gate main()->bytes{_=>give data();}",
        "gate read()->bytes ! data{_=>give data();} gate main()->bytes ! input{_=>give read();}",
        "gate main()->int ! data{_=>give input();}",
        "gate main()->int{_=>give at(1,0);}",
        r#"gate main()->bytes{_=>give "\z";}"#,
        r#"gate main()->bytes{_=>give "abc;}"#,
    ] {
        assert!(compile(s).is_err(), "{s}")
    }
    let p = compile("gate main()->bytes ! data ! input{_=>give join(data(),decimal(input()));}")
        .unwrap();
    assert!(llvm_cli(&p).is_err());
    assert!(evaluate(&p, Some(0), None, 10).is_err());
    assert!(evaluate(&p, None, Some(b""), 10).is_err());
    assert_eq!(
        evaluate(&p, Some(0), Some(b""), 10),
        Ok(Output::Bytes(b"0".to_vec()))
    );
}
#[test]
fn binary_and_slice() {
    let src = r#"gate main()->bytes ! data leave len(result)==4 {s:=data();_=>give join(slice(s,1,3),join(byte(0),byte(255)));}"#;
    assert_eq!(
        run(src, Some(&[1, 0, 254])),
        Ok(Output::Bytes(vec![0, 254, 0, 255]))
    );
    assert_eq!(
        run(
            r##"gate main()->int { trim(" \t#a\n") == "#a" => give 1; _=>give 0;}"##,
            None
        ),
        Ok(Output::Number(1))
    );
}
#[test]
fn limits() {
    let s = include_str!("../examples/lines.sg");
    let mut d = vec![10; 65536];
    assert_eq!(run(s, Some(&d)), Ok(Output::Number(65536)));
    d.push(10);
    assert!(run(s, Some(&d)).is_err());
    let loop_src = r#"gate main()->int ! data {s:=trim(data());_=>next();}"#;
    assert!(
        run(loop_src, Some(&d[..65536]))
            .unwrap_err()
            .contains("budget")
    );
}
#[test]
fn differential_calculator() {
    let p = compile(include_str!("../examples/calculator.sg")).unwrap();
    for a in -15..=15 {
        for b in -9..=9 {
            for (op, expected) in [('+', a + b), ('-', a - b), ('*', a * b)] {
                assert_eq!(
                    evaluate(&p, None, Some(format!("{a}{op}{b}").as_bytes()), 100),
                    Ok(Output::Bytes(format!("Result: {expected}").into_bytes()))
                );
            }
        }
    }
}
