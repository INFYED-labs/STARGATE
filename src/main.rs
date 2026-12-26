#![forbid(unsafe_code)]
use stargate::{DATA_LIMIT, Output, compile, evaluate};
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
    let mut args = env::args_os()
        .skip(1)
        .map(|s| s.into_string().map_err(|_| "invalid UTF-8 argument"))
        .collect::<Result<Vec<_>, _>>()?
        .into_iter();
    let cmd = args.next().ok_or(
        "stargate check|run|verify|sweep|audit|ir|build|inspect|propose file.sg [--input N] [--text TEXT | --data FILE]",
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
    let mut grant = None;
    let mut data = None;
    let mut path = None;
    while let Some(flag) = args.next() {
        if !matches!(cmd.as_str(), "run" | "verify") {
            return Err("unexpected argument".into());
        }
        let value = args.next().ok_or("missing grant value")?;
        match flag.as_str() {
            "--input" if grant.is_none() => {
                grant = Some(value.parse::<i64>().map_err(|_| "invalid integer")?)
            }
            "--text" if data.is_none() && path.is_none() => data = Some(value.into_bytes()),
            "--data" if data.is_none() && path.is_none() => path = Some(value),
            _ => return Err("unknown or repeated grant".into()),
        }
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
    if let Some(path) = path {
        if !p.needs_data() {
            return Err("program does not declare ! data".into());
        }
        if !std::fs::metadata(&path)
            .map_err(|e| e.to_string())?
            .is_file()
        {
            return Err("expected a regular data file".into());
        }
        let mut buf = Vec::new();
        File::open(path)
            .and_then(|file| file.take(65537).read_to_end(&mut buf))
            .map_err(|e| e.to_string())?;
        if buf.len() > DATA_LIMIT {
            return Err("data exceeds 65536 bytes".into());
        }
        data = Some(buf);
    }
    let result = || -> Result<String, String> {
        match evaluate(&p, grant, data.as_deref(), 100000)? {
            Output::Number(v) => Ok(v.to_string()),
            Output::Bytes(b) => {
                let s = String::from_utf8(b).map_err(|_| "non-UTF-8 output; use the byte API")?;
                if s.chars()
                    .any(|c| c.is_control() && !matches!(c, '\n' | '\t'))
                {
                    return Err("unsafe control character in text output".into());
                }
                Ok(s)
            }
        }
    };
    if let Some((lo, hi)) = range {
        let count = stargate::sweep(&p, lo, hi)?;
        println!("checked {count} traces in [{lo}, {hi}]; universal correctness: unknown");
        return Ok(());
    }
    match cmd.as_str() {
        "run" => println!("{}", result()?),
        "build" => build(&stargate::llvm_cli(&p)?)?,
        "check" => println!("static checks passed"),
        "verify" => println!(
            "trace checked: result {}; universal correctness: unknown",
            result()?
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
            if matches!(
                env::args_os()
                    .nth(1)
                    .and_then(|s| s.into_string().ok())
                    .as_deref(),
                Some("inspect" | "propose")
            ) {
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
