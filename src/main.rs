#![forbid(unsafe_code)]
use stargate::{compile, execute};
use std::{env, fs::File, io::Read, process::ExitCode};
fn build(ir: &str) -> Result<(), String> {
    use std::{fs, process::Command};
    let dir = env::current_dir()
        .map_err(|e| e.to_string())?
        .join(format!("sg-build-{}", std::process::id()));
    fs::create_dir(&dir).map_err(|e| e.to_string())?;
    let ll = dir.join("program.ll");
    let bin = dir.join("program");
    fs::write(&ll, ir).map_err(|e| e.to_string())?;
    let status = Command::new("/usr/bin/clang")
        .args(["-O2", "-Wno-override-module", "-x", "ir"])
        .arg(ll)
        .arg("-o")
        .arg(&bin)
        .status()
        .map_err(|e| e.to_string())?;
    if !status.success() {
        return Err(format!("clang failed: {status}"));
    }
    println!("{}", bin.display());
    Ok(())
}
fn cli() -> Result<(), String> {
    let mut args = env::args().skip(1);
    let cmd = args.next().ok_or(
        "stargate check|run|verify|sweep|audit|ir|build|inspect|propose file.sg [--input N]",
    )?;
    let file = args.next().ok_or("missing source path")?;
    let edit = if cmd == "propose" {
        Some((
            args.next().ok_or("missing gate.binding")?,
            args.next().ok_or("missing expression")?,
        ))
    } else {
        None
    };
    let range = if cmd == "sweep" {
        let mut bound = || {
            args.next()
                .ok_or("missing bound")?
                .parse::<i64>()
                .map_err(|_| "invalid bound")
        };
        Some((bound()?, bound()?))
    } else {
        None
    };
    let grant = match args.next().as_deref() {
        None => None,
        Some("--input") if matches!(cmd.as_str(), "run" | "verify") => Some(
            args.next()
                .ok_or("missing integer")?
                .parse::<i64>()
                .map_err(|_| "invalid integer")?,
        ),
        _ => return Err("unexpected argument".into()),
    };
    if args.next().is_some() {
        return Err("extra argument".into());
    }
    let mut s = String::new();
    File::open(file)
        .and_then(|f| f.take(65537).read_to_string(&mut s))
        .map_err(|e| e.to_string())?;
    if let Some((id, expr)) = edit {
        print!("{}", stargate::propose(&s, &id, &expr)?);
        return Ok(());
    }
    if cmd == "inspect" {
        println!("{}", stargate::inspect(&s)?);
        return Ok(());
    }
    let p = compile(&s)?;
    if let Some((lo, hi)) = range {
        let count = stargate::sweep(&p, lo, hi)?;
        println!("checked {count} traces in [{lo}, {hi}]; universal correctness: unknown");
        return Ok(());
    }
    match cmd.as_str() {
        "run" => println!("{}", execute(&p, grant, 100000)?),
        "build" => build(&stargate::llvm(&p)?)?,
        "check" => println!("static checks passed"),
        "verify" => println!(
            "trace checked: result {}; universal correctness: unknown",
            execute(&p, grant, 100000)?
        ),
        "ir" => println!("{p:#?}"),
        "audit" => {
            for w in &p.warnings {
                println!("warning: {w}")
            }
            println!("{} warnings", p.warnings.len())
        }
        _ => return Err("unknown command".into()),
    }
    Ok(())
}
fn main() -> ExitCode {
    match cli() {
        Ok(()) => ExitCode::SUCCESS,
        Err(e) => {
            if matches!(env::args().nth(1).as_deref(), Some("inspect" | "propose")) {
                let msg: String = e
                    .chars()
                    .map(|c| match c {
                        '"' | '\\' => format!("\\{c}"),
                        c if c.is_control() => format!("\\u{:04x}", u32::from(c)),
                        c => c.to_string(),
                    })
                    .collect();
                eprintln!(r#"{{"protocol":1,"status":"rejected","message":"{msg}"}}"#);
            } else {
                eprintln!("error: {e}");
            }
            ExitCode::FAILURE
        }
    }
}
