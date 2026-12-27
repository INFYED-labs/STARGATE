//! Narrow, explicitly granted HTTP profile. Request tickets are linear in the frontend.
use super::{DATA_LIMIT, Res};
use std::thread::JoinHandle;
#[derive(Default)]
pub struct Network {
    pub port: Option<u16>,
    pub pending: Vec<Option<JoinHandle<Res<Vec<u8>>>>>,
}
impl Network {
    pub fn post(&mut self, body: &[u8]) -> Res<i64> {
        let port = self
            .port
            .filter(|p| *p >= 1024)
            .ok_or("denied: missing network grant")?;
        let data = body.to_vec();
        self.spawn(move || request(port, &data))
    }
    pub fn spawn(&mut self, work: impl FnOnce() -> Res<Vec<u8>> + Send + 'static) -> Res<i64> {
        if self.pending.len() >= 4 {
            return Err("unknown: task budget exhausted".into());
        }
        if cfg!(target_arch = "wasm32") {
            return Err("tasks require the CLI VM".into());
        }
        let id = self.pending.len();
        let task = std::thread::Builder::new()
            .stack_size(4 * 1024 * 1024)
            .spawn(work)
            .map_err(|e| e.to_string())?;
        self.pending.push(Some(task));
        Ok(id as i64)
    }
    pub fn wait(&mut self, id: i64) -> Res<Vec<u8>> {
        self.pending
            .get_mut(usize::try_from(id).map_err(|_| "ticket")?)
            .and_then(Option::take)
            .ok_or("invalid ticket")?
            .join()
            .map_err(|_| "task failed")?
    }
}
impl Drop for Network {
    fn drop(&mut self) {
        for task in self.pending.drain(..).flatten() {
            let _ = task.join();
        }
    }
}
fn request(port: u16, body: &[u8]) -> Res<Vec<u8>> {
    use std::{
        io::{Read, Write},
        net::{Ipv4Addr, TcpStream},
        time::{Duration, Instant},
    };
    let io = |e: std::io::Error| format!("network: {e}");
    let end = Instant::now() + Duration::from_secs(30);
    let mut socket =
        TcpStream::connect_timeout(&(Ipv4Addr::LOCALHOST, port).into(), Duration::from_secs(2))
            .map_err(io)?;
    socket
        .set_write_timeout(Some(Duration::from_secs(2)))
        .map_err(io)?;
    let header = format!(
        "POST /v1/chat/completions HTTP/1.1\r\nHost: 127.0.0.1:{port}\r\nConnection: close\r\nContent-Type: application/json\r\nContent-Length: {}\r\n\r\n",
        body.len()
    );
    socket
        .write_all(header.as_bytes())
        .and_then(|_| socket.write_all(body))
        .map_err(io)?;
    let mut buf = vec![];
    let mut block = [0; 4096];
    loop {
        let left = end
            .checked_duration_since(Instant::now())
            .ok_or("network timeout")?;
        socket.set_read_timeout(Some(left)).map_err(io)?;
        let n = socket.read(&mut block).map_err(io)?;
        if n == 0 {
            break;
        }
        buf.extend_from_slice(&block[..n]);
        if buf.len() > DATA_LIMIT + 8192 {
            return Err("response too large".into());
        }
    }
    let split = buf
        .windows(4)
        .position(|w| w == b"\r\n\r\n")
        .filter(|&n| n <= 8192)
        .ok_or("invalid HTTP header")?;
    let mut lines = std::str::from_utf8(&buf[..split])
        .map_err(|_| "invalid headers")?
        .split("\r\n");
    let status = lines
        .next()
        .ok_or("missing HTTP status")?
        .split_ascii_whitespace()
        .collect::<Vec<_>>();
    if !matches!(status.as_slice(), ["HTTP/1.1" | "HTTP/1.0", "200", ..]) {
        return Err("HTTP request failed: expected 200".into());
    }
    let mut size = None;
    for line in lines {
        let (k, v) = line.split_once(':').ok_or("invalid header")?;
        if k.eq_ignore_ascii_case("transfer-encoding") {
            return Err("unsupported HTTP encoding".into());
        }
        if k.eq_ignore_ascii_case("content-length") {
            if size.is_some() {
                return Err("duplicate HTTP size".into());
            }
            size = Some(v.trim().parse::<usize>().map_err(|_| "bad HTTP size")?)
        }
    }
    let data = &buf[split + 4..];
    if data.len() > DATA_LIMIT || size != Some(data.len()) {
        return Err("invalid HTTP body size".into());
    }
    Ok(data.to_vec())
}
