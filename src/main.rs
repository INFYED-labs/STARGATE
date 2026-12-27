#![forbid(unsafe_code)]
mod benchmark;
mod chat;
mod protocol;
use stargate::{DATA_LIMIT, Output, compile, evaluate_with_port};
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
    let mut clang = Command::new("/usr/bin/clang");
    clang
        .args(["-O2", "-Wno-override-module", "-x", "ir"])
        .arg(ll);
    if ir.contains("call i64 @sg03_apply") {
        let lib = env::current_exe()
            .map_err(|e| e.to_string())?
            .with_file_name("libsg_support.a");
        if !lib.is_file() {
            return Err(
                "missing matching runtime: cargo build --workspace (use --release for release CLI)"
                    .into(),
            );
        }
        clang.args(["-x", "none"]).arg(lib);
        #[cfg(target_os = "macos")]
        clang.args([
            "-framework",
            "CoreFoundation",
            "-framework",
            "Security",
            "-liconv",
        ]);
        #[cfg(target_os = "linux")]
        clang.args(["-ldl", "-lpthread", "-lm"]);
    }
    let status = clang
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
        "stargate check|run|verify|sweep|audit|ir|build|inspect|propose|modify|bench file.sg [--json] [--clock] [--modules DIR] [--post PORT] [--out NEW_FILE] [--input N] [--text TEXT | --data FILE]",
    )?;
    if cmd == "chat" {
        return chat::run(args);
    }
    if cmd == "bench" {
        if args.next().is_some() {
            return Err("bench takes no arguments".into());
        }
        return benchmark::run();
    }
    let file = args.next().ok_or("missing source path")?;
    let edit = if cmd == "modify" {
        if args.next().as_deref() != Some("--json") {
            return Err("expected --json patch".into());
        }
        Some(protocol::patch(&args.next().ok_or("missing patch")?)?)
    } else if cmd == "propose" {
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
    let mut out = None;
    let mut modules = None;
    let mut port = None;
    let mut json = false;
    let mut clock = None;
    while let Some(flag) = args.next() {
        if flag == "--json"
            && env::args_os().nth(3).is_some_and(|v| v == "--json")
            && matches!(cmd.as_str(), "inspect" | "verify")
            && !json
        {
            json = true;
            continue;
        }
        if flag == "--clock" && matches!(cmd.as_str(), "run" | "verify") && clock.is_none() {
            clock = Some(
                i64::try_from(
                    std::time::SystemTime::now()
                        .duration_since(std::time::UNIX_EPOCH)
                        .map_err(|e| e.to_string())?
                        .as_millis(),
                )
                .map_err(|_| "clock overflow")?,
            );
            continue;
        }
        if flag == "--modules" && modules.is_none() && edit.is_none() {
            modules = Some(std::path::PathBuf::from(
                args.next().ok_or("missing modules root")?,
            ));
            continue;
        }
        if !matches!(cmd.as_str(), "run" | "verify" | "modify") {
            return Err("unexpected argument".into());
        }
        let value = args.next().ok_or("missing grant value")?;
        match flag.as_str() {
            "--post" if cmd == "run" && port.is_none() => {
                port = Some(
                    value
                        .parse::<u16>()
                        .ok()
                        .filter(|p| *p >= 1024)
                        .ok_or("expected loopback port 1024..65535")?,
                )
            }
            "--out" if cmd == "run" && out.is_none() => out = Some(value),
            "--input" if grant.is_none() => {
                grant = Some(value.parse::<i64>().map_err(|_| "invalid integer")?)
            }
            "--text" if data.is_none() && path.is_none() => data = Some(value.into_bytes()),
            "--data" if cmd != "modify" && data.is_none() && path.is_none() => path = Some(value),
            _ => return Err("unknown or repeated grant".into()),
        }
    }
    let mut s = String::new();
    File::open(file)
        .and_then(|f| f.take(65537).read_to_string(&mut s))
        .map_err(|e| e.to_string())?;
    let s = stargate::resolve(&s, modules.as_deref())?;
    if let Some((id, expr)) = edit {
        if cmd == "modify" {
            let candidate = stargate::propose_with(&s, &id, &expr, grant, data.as_deref())?;
            println!(
                r#"{{"protocol":1,"status":"trace_checked","source":"{}","written":false}}"#,
                protocol::escape(&candidate)
            );
        } else {
            print!("{}", stargate::propose(&s, &id, &expr)?);
        }
        return Ok(());
    }
    if cmd == "inspect" {
        println!(
            "{}",
            if modules.is_some() {
                stargate::inspect_linked(&s)?
            } else {
                stargate::inspect(&s)?
            }
        );
        return Ok(());
    }
    let p = if modules.is_some() {
        stargate::compile_linked(&s)?
    } else {
        compile(&s)?
    };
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
        match evaluate_with_port(&p, grant, data.as_deref(), 100000, clock, port)? {
            Output::Float(x) => Ok(x.to_string()),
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
        "run" => {
            if let Some(path) = out {
                use std::io::Write;
                let Output::Bytes(bytes) =
                    evaluate_with_port(&p, grant, data.as_deref(), 100000, clock, port)?
                else {
                    return Err("--out requires a bytes result".into());
                };
                let mut f = File::create_new(path).map_err(|e| e.to_string())?;
                f.write_all(&bytes)
                    .and_then(|_| f.sync_all())
                    .map_err(|e| format!("output may be incomplete: {e}"))?;
            } else {
                println!("{}", result()?)
            }
        }
        "verify" if json => {
            evaluate_with_port(&p, grant, data.as_deref(), 100000, clock, port)?;
            println!(
                r#"{{"protocol":1,"status":"pass","obligation":"one execution trace","universal":"unknown"}}"#
            )
        }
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
            if (env::args_os().nth(1).is_some_and(|v| v == "verify")
                && env::args_os().nth(3).is_some_and(|v| v == "--json"))
                || matches!(
                    env::args_os()
                        .nth(1)
                        .and_then(|s| s.into_string().ok())
                        .as_deref(),
                    Some("inspect" | "propose" | "modify")
                )
            {
                let msg = protocol::escape(&e);
                if env::args_os().nth(1).as_deref() == Some(std::ffi::OsStr::new("verify")) {
                    let status = if e.starts_with("unknown:") || e.starts_with("denied:") {
                        "unknown"
                    } else {
                        "fail"
                    };
                    eprintln!(
                        r#"{{"protocol":1,"status":"{status}","obligation":"one execution trace","universal":"unknown","message":"{msg}"}}"#
                    );
                } else {
                    eprintln!(r#"{{"protocol":1,"status":"rejected","message":"{msg}"}}"#);
                }
            } else {
                eprintln!("error: {e}");
            }
            ExitCode::FAILURE
        }
    }
}
