use stargate::{compile, execute, llvm_cli};
fn run(expr: &str) -> Result<i64, String> {
    execute(
        &compile(&format!("gate main()->int{{_=>give {expr};}}"))?,
        None,
        100,
    )
}
#[test]
fn ranking() {
    let p = compile(include_str!("../examples/rank.sg")).unwrap();
    assert!(llvm_cli(&p).unwrap().contains("fdiv double"));
    for score in -10..=110 {
        assert_eq!(
            execute(&p, Some(score), 20),
            Ok(if score >= 75 { 1 } else { 2 })
        );
    }
}
#[test]
fn updates() {
    let p=compile("gate main()->int{a:=ints(3,4); b:=set(a,0,7); c:=pop(push(b,9));_=>give get(a,0)*100+get(c,0)*10+len(c);}").unwrap();
    assert_eq!(execute(&p, None, 100), Ok(372));
    assert_eq!(run("len(pop(ints(1)))"), Ok(0));
}
#[test]
fn bounds() {
    for e in [
        "get(ints(),0)",
        "get(ints(1),0-1)",
        "len(set(ints(2),1,9))",
        "len(pop(ints()))",
    ] {
        assert!(run(e).unwrap_err().contains("bounds"));
    }
}
#[test]
fn types() {
    for e in [
        "get(ints(1.0),0)",
        "len(push(floats(),1))",
        "len(set(ints(1),0,true))",
        "1+2.0",
        "len(1)",
        "get(ints(1),true)",
        "ints()==ints()",
    ] {
        assert!(compile(&format!("gate main()->int{{false=>give {e};_=>give 0;}}")).is_err());
    }
}
#[test]
fn arithmetic() {
    assert_eq!(
        run("trunc(max(sqrt(81.0),pow(2.0,3.0))+abs(0.0-1.5))"),
        Ok(10)
    );
    for x in [
        "trunc(1.0/0.0)",
        "trunc(sqrt(0.0-1.0))",
        "trunc(9223372036854775808.0)",
    ] {
        assert!(run(x).unwrap_err().contains("conversion"));
    }
}
