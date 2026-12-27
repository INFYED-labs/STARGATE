use stargate::{Output, compile, evaluate, execute};
#[test]
fn growth() {
    let p=compile("gate grow(a:ints)->int{len(a)==50000=>give get(a,49999);_=>next(push(a,len(a)));} gate main()->int{_=>give grow(ints());}").unwrap();
    assert_eq!(execute(&p, None, 60000), Ok(49999));
}
#[test]
fn fork() {
    let p=compile("gate main()->int{a:=ints(3);b:=push(a,4);c:=push(a,7);d:=push(pop(b),9);_=>give len(a)*1000+get(b,1)*100+get(c,1)*10+get(d,1);}").unwrap();
    assert_eq!(execute(&p, None, 50), Ok(1479));
}
#[test]
fn records() {
    let src = r#"struct Task(name:bytes,score:int); gate label(t:Task)->bytes{_=>give Task_name(t);}gate main()->bytes{t:=Task("plan",4); d:=put(dict(),label(t),decimal(Task_score(t)));_=>give lookup(d,"plan");}"#;
    assert_eq!(
        evaluate(&compile(src).unwrap(), None, None, 30),
        Ok(Output::Bytes(b"4".to_vec()))
    );
    assert!(compile(&src.replace("plan\",4", "plan\",false")).is_err());
}
#[test]
fn json() {
    let p = compile(
        r#"gate main()->bytes ! data{j:=json(data());_=>give text(pointer(j,"/items/0"));}"#,
    )
    .unwrap();
    assert_eq!(
        evaluate(&p, None, Some(br#"{"items":["ok"]}"#), 10),
        Ok(Output::Bytes(b"ok".to_vec()))
    );
    for bad in ["{}", "{", "null", "{\"items\":[1]}"] {
        assert!(evaluate(&p, None, Some(bad.as_bytes()), 10).is_err())
    }
}
#[test]
fn buffers() {
    let p = compile(include_str!("../examples/mutate.sg")).unwrap();
    assert_eq!(execute(&p, None, 60000), Ok(312));
    for bad in [
        "b:=thaw(ints(1));c:=write(b,0,3);_=>give len(freeze(b))+len(freeze(c));",
        "b:=thaw(ints(0));_=>give 1;",
        "b:=thaw(floats(1.0));_=>give len(freeze(write(b,0,3)));",
    ] {
        assert!(compile(&format!("gate main()->int{{{bad}}}")).is_err())
    }
    let p = compile("gate main()->int{_=>give len(freeze(write(thaw(ints()),0,1)));}").unwrap();
    assert!(execute(&p, None, 10).unwrap_err().contains("bounds"));
}
