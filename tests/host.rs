use stargate::{Output, compile, evaluate_with_port, resolve};
use std::{
    io::{Read, Write},
    net::TcpListener,
    path::Path,
    thread,
    time::{Duration, Instant},
};
fn server(count: usize, status: u16, payload: &'static str) -> (u16, thread::JoinHandle<()>) {
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let port = listener.local_addr().unwrap().port();
    listener.set_nonblocking(true).unwrap();
    let t = thread::spawn(move || {
        let mut clients = vec![];
        let deadline = Instant::now() + Duration::from_secs(5);
        while clients.len() < count {
            assert!(Instant::now() < deadline, "requests did not overlap");
            match listener.accept() {
                Ok((mut s, _)) => {
                    s.set_nonblocking(false).unwrap();
                    s.set_read_timeout(Some(Duration::from_secs(2))).unwrap();
                    let mut req = vec![];
                    let mut buf = [0; 2048];
                    loop {
                        let n = s.read(&mut buf).unwrap();
                        assert!(n > 0);
                        req.extend_from_slice(&buf[..n]);
                        if let Some(at) = req.windows(4).position(|w| w == b"\r\n\r\n") {
                            let headers = std::str::from_utf8(&req[..at]).unwrap();
                            assert!(headers.starts_with("POST /v1/chat/completions HTTP/1.1"));
                            let len: usize = headers
                                .lines()
                                .find_map(|l| l.strip_prefix("Content-Length: "))
                                .unwrap()
                                .parse()
                                .unwrap();
                            if req.len() == at + 4 + len {
                                let _: serde_json::Value =
                                    serde_json::from_slice(&req[at + 4..]).unwrap();
                                break;
                            }
                        }
                    }
                    clients.push(s)
                }
                Err(e) if e.kind() == std::io::ErrorKind::WouldBlock => {
                    thread::sleep(Duration::from_millis(5))
                }
                Err(e) => panic!("{e}"),
            }
        }
        // No response before all requests arrive: a sequential implementation fails this test.
        for mut s in clients {
            write!(s,"HTTP/1.1 {status} Test\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{payload}",payload.len()).unwrap()
        }
    });
    (port, t)
}
#[test]
fn overlap_and_grants() {
    let p=compile(r#"gate main()->bytes ! net {a:=post("{}");b:=post("{}");_=>give join(await(b),await(a));}"#).unwrap();
    assert!(
        evaluate_with_port(&p, None, None, 100, None, None)
            .unwrap_err()
            .contains("denied")
    );
    let (port, t) = server(2, 200, "ok");
    assert_eq!(
        evaluate_with_port(&p, None, None, 100, None, Some(port)),
        Ok(Output::Bytes(b"okok".to_vec()))
    );
    t.join().unwrap();
}
#[test]
fn linear_tickets() {
    for src in [
        r#"gate main()->bytes { _=>give await(post("{}")); }"#,
        r#"gate main()->int ! net { a:=post("{}");_=>give 1;}"#,
        r#"gate main()->bytes ! net {a:=post("{}");_=>give join(await(a),await(a));}"#,
        r#"gate f()->bytes ! net{_=>give await(post("{}"));}gate main()->bytes{_=>give f();}"#,
    ] {
        assert!(compile(src).is_err())
    }
}
#[test]
fn model_boundary() {
    let src = include_str!("../examples/agent.sg");
    assert!(resolve(src, None).is_err());
    let p = compile(&resolve(src, Some(Path::new("examples"))).unwrap()).unwrap();
    for (status, body, expected) in [
        (503, "{}", "HTTP request failed"),
        (200, "not json", "invalid JSON"),
        (
            200,
            r#"{"choices":[{"message":{"content":"SHELL"}}]}"#,
            "fail 42",
        ),
        (200, "{}", "missing JSON pointer"),
    ] {
        let (port, t) = server(1, status, body);
        let result = evaluate_with_port(
            &p,
            None,
            Some(br#"{"goal":"a\"b","a":5,"b":6}"#),
            100,
            None,
            Some(port),
        );
        t.join().unwrap();
        assert!(result.unwrap_err().contains(expected));
    }
}
#[test]
fn import_graph() {
    let root = std::env::current_dir().unwrap().join(format!(
        "target/modules-{}-{}",
        std::process::id(),
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_nanos()
    ));
    std::fs::create_dir(&root).unwrap();
    for (name, data) in [
        ("a", "import b;"),
        ("b", "import a;"),
        ("c", "gate c()->int{_=>give 3;}"),
        ("bad", "gate main()->int{_=>give 1;}"),
    ] {
        std::fs::write(root.join(format!("{name}.sg")), data).unwrap();
    }
    let load = |s| resolve(s, Some(&root));
    assert!(load("import a;").unwrap_err().contains("circular"));
    for s in ["import ../x;", "import bad;", "import unknown;"] {
        assert!(load(s).is_err());
    }
    let src = load("import c;import c;gate main()->int{_=>give c();}").unwrap();
    assert_eq!(stargate::execute(&compile(&src).unwrap(), None, 10), Ok(3));
    #[cfg(unix)]
    {
        std::os::unix::fs::symlink(root.join("c.sg"), root.join("link.sg")).unwrap();
        assert!(load("import link;").is_err());
    }
}
