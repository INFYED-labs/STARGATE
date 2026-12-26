use stargate::{compile, execute};
fn eval(s: &str) -> Result<i64, String> {
    execute(&compile(s)?, None, 1000)
}
#[test]
fn euclid() {
    assert_eq!(eval(include_str!("../examples/gcd.sg")), Ok(21));
}
#[test]
fn grant() {
    let p = compile(include_str!("../examples/input.sg")).unwrap();
    assert!(execute(&p, None, 100).is_err());
    assert_eq!(execute(&p, Some(16), 100), Ok(32));
}
#[test]
fn swap() {
    assert_eq!(
        eval(
            "gate flip(x:int,y:int)->int enter x<y hold x+y==7 { x<y=>next(y,x); _=>give x-y;} gate main()->int{_=>give flip(2,5);}"
        ),
        Ok(3)
    );
}
#[test]
fn bad_edge() {
    assert!(
        eval("gate f(x:int)->int hold x>0 {_=>next(0);} gate main()->int{_=>give f(1);}")
            .unwrap_err()
            .contains("hold")
    );
}
