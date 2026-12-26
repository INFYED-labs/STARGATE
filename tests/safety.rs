use stargate::{compile, execute, propose};
fn main_src(body: &str) -> String {
    format!("gate main()->int {{ {body} }}")
}
#[test]
fn rejects_invalid() {
    for s in [
        "_=>give true;",
        "_=>give 1+true;",
        "_=>give 1<2<3;",
        "_=>give ghost;",
        "_=>give main();",
        "x:=3;x:=4;_=>give x;",
        "_=>give input();",
        "true=>give 0;",
        "_=>give 2;_=>give 3;",
        "1=>give 1;_=>give 0;",
        "_=>next(1);",
        "_=>give 9223372036854775808;",
        "_=>give @;",
        "_=>give ١;",
        "_=>give 0; } gate f()->int { _=>give true;",
    ] {
        assert!(compile(&main_src(s)).is_err(), "{s}")
    }
}
#[test]
fn linear() {
    for s in [
        "a:=pack(4);_=>give 1;",
        "a:=pack(4);b:=a;_=>give take(a);",
        "a:=pack(4);_=>give take(a)+take(a);",
        "a:=pack(4);false=>give 1;_=>give take(a);",
        "a:=pack(4);_=>next();",
    ] {
        assert!(compile(&main_src(s)).is_err(), "{s}")
    }
    let p = compile(&main_src(
        "a:=pack(9);b:=a;true=>give take(b);_=>give take(b);",
    ))
    .unwrap();
    assert_eq!(execute(&p, None, 1), Ok(9));
}
#[test]
fn effects() {
    let s = "gate read()->int ! input {_=>give input();} gate main()->int {_=>give read();}";
    assert!(compile(s).unwrap_err().contains("requires"));
}
#[test]
fn failure() {
    for (s, msg) in [
        ("_=>next();", "fuel"),
        ("_=>fail 7;", "fail 7"),
        ("_=>give 1/0;", "arithmetic"),
        ("_=>give 9223372036854775807+1;", "arithmetic"),
        ("_=>give (0-9223372036854775807-1)%(0-1);", "arithmetic"),
    ] {
        assert!(
            execute(&compile(&main_src(s)).unwrap(), None, 4)
                .unwrap_err()
                .contains(msg)
        )
    }
}
#[test]
fn bounded_parser() {
    for s in [
        "x".repeat(65537),
        "+".repeat(8193),
        main_src(&format!("_=>give {}0{};", "(".repeat(200), ")".repeat(200))),
        main_src(&format!("_=>give {}0;", "1+".repeat(500))),
    ] {
        assert!(compile(&s).is_err())
    }
}
#[test]
fn generated() {
    let s = "gate main()->int ! input { x:=input(); x<0=>give 0-x; _=>give x; }";
    let p = compile(s).unwrap();
    for n in -500..=500 {
        assert_eq!(execute(&p, Some(n), 1), Ok(n.abs()))
    }
}
#[test]
fn transaction() {
    let s = "gate main()->int leave result==4 { x:=2+2; _=>give x; }";
    assert_eq!(
        propose(s, "main.x", "8/2").unwrap(),
        s.replace("2+2", "8/2")
    );
    for x in ["5", "false", "1; _=>give 4; } #", "2/0", "input()"] {
        assert!(propose(s, "main.x", x).is_err())
    }
    assert!(propose(s, "main.leave", "true").is_err());
}
#[test]
fn warning_policy() {
    let p =
        compile("gate ghost()->int{_=>give 0;} gate main()->int{ x:=1;false=>give 1;_=>give 2;}")
            .unwrap();
    assert_eq!(p.warnings.len(), 3);
    assert_eq!(execute(&p, None, 1), Ok(2));
}
#[test]
fn precedence_and_lazy_arms() {
    let p = compile(&main_src("false=>give 1/0;_=>give 11-3-2*3;")).unwrap();
    assert_eq!(execute(&p, None, 1), Ok(2));
}
