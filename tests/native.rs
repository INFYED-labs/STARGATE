use stargate::{compile, execute, llvm};
use std::{fs, process::Command};
#[test]
fn native_matches_vm() {
    let folder = std::env::current_dir()
        .unwrap()
        .join(format!("target/diff-{}", std::process::id()));
    fs::create_dir(&folder).unwrap();
    for (i,(s,code)) in [
(include_str!("../examples/gcd.sg"),0),(include_str!("../examples/series.sg"),0),
("gate f(a:int,b:int)->int{a<b=>next(b,a);_=>give a-b;} gate main()->int{_=>give f(2,7);}",0),
("gate f(x:parcel)->int{_=>give take(x);} gate main()->int{_=>give f(pack(4));}",0),
("gate main()->int{_=>give 9223372036854775807+1;}",21),
("gate main()->int{_=>give (0-9223372036854775807-1)/(0-1);}",21),
("gate main()->int{_=>give 3%0;}",21),
("gate main()->int{_=>next();}",22),
("gate main()->int enter false {_=>give 1;}",23),
("gate main()->int hold false {_=>give 1;}",24),
("gate main()->int leave result>2 {_=>give 1;}",25),
("gate main()->int{_=>fail 83;}",26)
].iter().enumerate(){let p=compile(s).unwrap();let vm=execute(&p,None,100000);let ll=folder.join(format!("{i}.ll"));let exe=folder.join(i.to_string());fs::write(&ll,llvm(&p).unwrap()).unwrap();assert!(Command::new("/usr/bin/clang").args(["-Wno-override-module","-O2","-x","ir"]).arg(ll).arg("-o").arg(&exe).status().unwrap().success());let out=Command::new(exe).output().unwrap();assert_eq!(out.status.code(),Some(*code),"{s}");assert_eq!(vm.is_ok(),*code==0);if let Ok(v)=vm{assert_eq!(String::from_utf8(out.stdout).unwrap(),format!("{v}\n"))}}
    assert!(llvm(&compile(include_str!("../examples/input.sg")).unwrap()).is_err());
}
