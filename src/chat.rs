//! CLI-only, operator-selected local endpoint and optional, bounded chat history.
use serde_json::{Value, json};
use std::{
    fs::{self, File},
    io::{self, BufRead, BufReader, Read, Write},
    os::unix::fs::{DirBuilderExt, OpenOptionsExt, PermissionsExt},
    path::PathBuf,
    process::{Command, Stdio},
};
type Result<T> = std::result::Result<T, String>;
fn err(e: impl std::fmt::Display) -> String {
    e.to_string()
}
struct Store {
    path: PathBuf,
    _lock: File,
    port: u16,
}
impl Store {
    fn open(dir: PathBuf, port: u16) -> Result<Self> {
        match fs::DirBuilder::new().mode(0o700).create(&dir) {
            Ok(()) => (),
            Err(e) if e.kind() == io::ErrorKind::AlreadyExists => (),
            Err(e) => return Err(err(e)),
        }
        let meta = dir.symlink_metadata().map_err(err)?;
        if !meta.is_dir() || meta.permissions().mode() & 0o077 != 0 {
            return Err("use a private directory (0700), not a symlink".into());
        }
        let lock = File::open(&dir).map_err(err)?;
        lock.try_lock()
            .map_err(|_| "history busy or directory locking unsupported")?;
        Ok(Self {
            path: dir.join("history.json"),
            _lock: lock,
            port,
        })
    }
    fn read(&self) -> Result<Vec<[String; 2]>> {
        match self.path.symlink_metadata() {
            Err(e) if e.kind() == io::ErrorKind::NotFound => return Ok(vec![]),
            Err(e) => return Err(err(e)),
            Ok(m) if !m.is_file() || m.len() > 65536 || m.permissions().mode() & 0o077 != 0 => {
                return Err("invalid or non-private memory file".into());
            }
            _ => (),
        }
        let (port, rows): (u16, Vec<[String; 2]>) =
            serde_json::from_reader(File::open(&self.path).map_err(err)?.take(65537))
                .map_err(err)?;
        if port != self.port {
            return Err(
                "history belongs to another port; select a separate memory directory".into(),
            );
        }
        if rows.len() > 8 {
            return Err("history too large".into());
        }
        Ok(rows)
    }
    fn store(&self, mut rows: Vec<[String; 2]>) -> Result<()> {
        let bytes = loop {
            let buf = serde_json::to_vec(&(self.port, &rows)).map_err(err)?;
            if rows.len() <= 8 && buf.len() <= 32768 {
                break buf;
            }
            if rows.len() == 1 {
                return Err("turn exceeds history limit".into());
            }
            rows.remove(0);
        };
        let tmp = self
            .path
            .with_extension(format!("{}.part", std::process::id()));
        let mut f = File::options()
            .create_new(true)
            .write(true)
            .mode(0o600)
            .open(&tmp)
            .map_err(err)?;
        f.write_all(&bytes)
            .and_then(|_| f.sync_all())
            .map_err(err)?;
        fs::rename(tmp, &self.path).map_err(err)
    }
}
fn stream(input: impl Read, mut output: impl Write) -> Result<String> {
    let mut answer = String::new();
    let mut done = false;
    let mut sse = false;
    let mut lines = BufReader::new(input.take(262145)).lines();
    let first = lines.next().ok_or("no model response")?.map_err(err)?;
    if first.split_whitespace().nth(1) != Some("200") {
        return Err("expected HTTP 200 from local model".into());
    }
    for line in lines.by_ref() {
        let line = line.map_err(err)?;
        if line.is_empty() {
            break;
        }
        if let Some((name, value)) = line.split_once(':')
            && name.eq_ignore_ascii_case("content-type")
        {
            sse = value.trim().split(';').next() == Some("text/event-stream")
        }
    }
    if !sse {
        return Err("expected text/event-stream".into());
    }
    for line in lines {
        let line = line.map_err(err)?;
        if line.is_empty() || line.starts_with(':') {
            continue;
        }
        if done {
            return Err("unexpected data after stream end".into());
        }
        let data = line
            .strip_prefix("data:")
            .ok_or("invalid SSE field")?
            .trim();
        if data == "[DONE]" {
            done = true;
            continue;
        }
        let msg: Value = serde_json::from_str(data).map_err(err)?;
        if msg.get("error").is_some()
            || msg
                .pointer("/choices/0/finish_reason")
                .is_some_and(|v| !v.is_null() && v != "stop")
        {
            return Err("incomplete model reply; history not updated".into());
        }
        let delta = msg
            .pointer("/choices/0/delta")
            .and_then(Value::as_object)
            .ok_or("invalid chat event")?;
        if delta.contains_key("tool_calls") {
            return Err("model tools are disabled".into());
        }
        let Some(content) = delta.get("content") else {
            continue;
        };
        if content.is_null() {
            continue;
        }
        let part = content.as_str().ok_or("invalid content")?;
        if part
            .chars()
            .any(|c| c.is_control() && !matches!(c, '\n' | '\t'))
            || answer.len() + part.len() > 16384
        {
            return Err("unsafe or oversized reply".into());
        }
        output
            .write_all(part.as_bytes())
            .and_then(|_| output.flush())
            .map_err(err)?;
        answer.push_str(part);
    }
    if !done || answer.trim().is_empty() {
        return Err("incomplete model reply; history not updated".into());
    }
    Ok(answer)
}
fn request(port: u16, body: &[u8]) -> Result<String> {
    // curl decodes chunked transfer framing. No shell, proxies, user config, redirects or URL from guest data.
    let mut child = Command::new("/usr/bin/curl")
        .env_clear()
        .args([
            "-q",
            "--noproxy",
            "*",
            "--no-buffer",
            "--silent",
            "--show-error",
            "--include",
            "--connect-timeout",
            "3",
            "--max-time",
            "60",
            "--max-filesize",
            "262144",
            "--header",
            "Content-Type: application/json",
            "--data-binary",
            "@-",
        ])
        .arg(format!("http://127.0.0.1:{port}/v1/chat/completions"))
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .spawn()
        .map_err(err)?;
    let result = (|| {
        child
            .stdin
            .take()
            .ok_or("missing request pipe")?
            .write_all(body)
            .map_err(err)?;
        stream(
            child.stdout.take().ok_or("missing response pipe")?,
            io::stdout().lock(),
        )
    })();
    if result.is_err() {
        let _ = child.kill();
    }
    let status = child.wait().map_err(err)?;
    let text = result?;
    if !status.success() {
        return Err(format!("local transfer failed: {status}"));
    }
    Ok(text)
}
pub fn run(mut args: impl Iterator<Item = String>) -> Result<()> {
    let mut dir = None;
    let mut port = None;
    while let Some(flag) = args.next() {
        let value = args.next().ok_or("missing option value")?;
        match flag.as_str() {
            "--post" if port.is_none() => {
                port = Some(
                    value
                        .parse::<u16>()
                        .ok()
                        .filter(|v| *v >= 1024)
                        .ok_or("bad local port")?,
                )
            }
            "--memory" if dir.is_none() => dir = Some(PathBuf::from(value)),
            _ => return Err("chat --post PORT [--memory PRIVATE_DIR] (prompt via stdin)".into()),
        }
    }
    let port = port.ok_or("chat requires --post PORT")?;
    let mut question = String::new();
    io::stdin()
        .take(8193)
        .read_to_string(&mut question)
        .map_err(err)?;
    if question.trim().is_empty() || question.len() > 8192 {
        return Err("expected 1..8192 prompt bytes".into());
    }
    let store = dir.map(|dir| Store::open(dir, port)).transpose()?;
    let mut rows = store
        .as_ref()
        .map(Store::read)
        .transpose()?
        .unwrap_or_default();
    let mut messages = vec![];
    for [q, a] in &rows {
        messages.push(json!({"role":"user","content":q}));
        messages.push(json!({"role":"assistant","content":a}));
    }
    messages.push(json!({"role":"user","content":question}));
    let program = stargate::compile(include_str!("../examples/chat.sg"))?;
    let input = serde_json::to_vec(&messages).map_err(err)?;
    let stargate::Output::Bytes(body) = stargate::evaluate(&program, None, Some(&input), 1000)?
    else {
        return Err("invalid chat request".into());
    };
    let answer = request(port, &body)?;
    if let Some(store) = store {
        rows.push([question, answer]);
        store.store(rows)?
    }
    println!();
    Ok(())
}
