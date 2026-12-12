use serde_json::{json, Value};
use sha2::Digest;
use std::{
    io::{BufRead, BufReader, Read, Write},
    net::TcpStream,
    process::{Command, Stdio},
};
struct Child(std::process::Child);
impl Drop for Child {
    fn drop(&mut self) {
        let _ = self.0.kill();
        let _ = self.0.wait();
    }
}
fn req(addr: &str, token: &str, p: Value, origin: &str) -> (u16, Value) {
    let mut s = TcpStream::connect(addr).unwrap();
    s.set_read_timeout(Some(std::time::Duration::from_secs(10)))
        .unwrap();
    let body = p.to_string();
    write!(s,"POST /api/model HTTP/1.1\r\nHost: {addr}\r\nOrigin: {origin}\r\nAuthorization: Bearer {token}\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}",body.len()).unwrap();
    let mut response = String::new();
    s.read_to_string(&mut response).unwrap();
    let (header, body) = response.split_once("\r\n\r\n").unwrap();
    (
        header.split_whitespace().nth(1).unwrap().parse().unwrap(),
        serde_json::from_str(body).unwrap(),
    )
}
#[test]
fn local_workspace_api() {
    let dir = std::env::temp_dir().join(format!("mbos-web-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let db = dir.join("db");
    let mut child = Child(
        Command::new(env!("CARGO_BIN_EXE_mbos"))
            .arg(&db)
            .args(["serve", "127.0.0.1:0"])
            .stdout(Stdio::piped())
            .spawn()
            .unwrap(),
    );
    let mut line = String::new();
    // Keep the pipe open for the whole test: the server also prints the agent token line.
    let mut out = BufReader::new(child.0.stdout.take().unwrap());
    out.read_line(&mut line).unwrap();
    let parts = line.split_whitespace().collect::<Vec<_>>();
    assert_eq!(&parts[..3], &["MBOS", "WEB", "READY"]);
    let (addr, token) = (parts[3], parts[5]);
    let origin = format!("http://{addr}");
    assert_eq!(req(addr, "wrong", json!({"op":"list"}), &origin).0, 401);
    assert_eq!(
        req(addr, token, json!({"op":"list"}), "http://evil.invalid").0,
        403
    );
    let call = |p| {
        let (code, value) = req(addr, token, p, &origin);
        assert_eq!(code, 200, "{value}");
        value
    };
    assert_eq!(
        call(json!({"op":"put","id":"budget","kind":"data","expected":0,"payload":{"amount":50}})),
        1
    );
    assert_eq!(
        call(
            json!({"op":"template","id":"report","expected":0,"text":"Live {{budget:amount}}, pinned {{budget:amount@1}}"})
        ),
        1
    );
    call(json!({"op":"baseline","name":"initial"}));
    assert_eq!(
        call(json!({"op":"put","id":"budget","kind":"data","expected":1,"payload":{"amount":60}})),
        2
    );
    assert_eq!(
        call(json!({"op":"resolve","id":"report"}))["rendered"],
        "Live 60, pinned 50"
    );
    assert_eq!(
        call(json!({"op":"resolve","id":"report","baseline":"initial"}))["rendered"],
        "Live 50, pinned 50"
    );
    assert_eq!(
        req(
            addr,
            token,
            json!({"op":"put","id":"budget","kind":"data","expected":1,"payload":{"amount":99}}),
            &origin
        )
        .0,
        409
    );
    assert_eq!(
        call(json!({"op":"impact","id":"budget"})),
        json!(["report"])
    );
    assert!(call(json!({"op":"verify"}))["head"].is_string());
    drop(child);
    std::fs::remove_dir_all(dir).unwrap();
}

#[test]
fn agent_token_is_read_and_preview_only() {
    let dir = std::env::temp_dir().join(format!("mbos-web-agent-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let db = dir.join("db");
    let mut child = Child(
        Command::new(env!("CARGO_BIN_EXE_mbos"))
            .arg(&db)
            .args(["serve", "127.0.0.1:0"])
            .stdout(Stdio::piped())
            .spawn()
            .unwrap(),
    );
    let mut out = BufReader::new(child.0.stdout.take().unwrap());
    let (mut ready, mut agent_line) = (String::new(), String::new());
    out.read_line(&mut ready).unwrap();
    out.read_line(&mut agent_line).unwrap();
    let parts = ready.split_whitespace().collect::<Vec<_>>();
    let (addr, token) = (parts[3], parts[5]);
    let agent = agent_line.strip_prefix("MBOS AGENT TOKEN ").unwrap().trim();
    assert_ne!(agent, token);
    let origin = format!("http://{addr}");
    assert_eq!(
        req(
            addr,
            token,
            json!({"op":"put","id":"budget","kind":"data","expected":0,"payload":{"amount":50}}),
            &origin
        )
        .0,
        200
    );
    let head = req(addr, token, json!({"op":"verify"}), &origin).1["head"].clone();
    // Reads and previews are allowed.
    for p in [
        json!({"op":"list"}),
        json!({"op":"get","id":"budget"}),
        json!({"op":"semantic-context"}),
        json!({"op":"trace","id":"budget"}),
    ] {
        assert_eq!(req(addr, agent, p.clone(), &origin).0, 200, "{p}");
    }
    let source = "Budget report";
    let plan = json!({"contract":"mbos.semantic.v1","head":head,"source":source,"source_hash":sha2::Sha256::digest(source.as_bytes()).iter().map(|b|format!("{b:02x}")).collect::<String>(),"planner":"agent-test","unresolved":[],"document_id":"imported","document_expected":0,"template":"Budget report: {{budget:amount}}","operations":[]});
    let preview = req(
        addr,
        agent,
        json!({"op":"import-preview","plan":plan}),
        &origin,
    );
    assert_eq!(preview.0, 200, "{}", preview.1);
    // Every mutation is denied for the agent token, including committing its own previewed plan.
    for p in [
        json!({"op":"put","id":"budget","kind":"data","expected":1,"payload":{"amount":1}}),
        json!({"op":"template","id":"x","expected":0,"text":"t"}),
        json!({"op":"restore","id":"budget","revision":1,"expected":1}),
        json!({"op":"baseline","name":"agent"}),
        json!({"op":"what-if","id":"budget","expected":1,"payload":{"amount":2}}),
        json!({"op":"import-commit","plan":plan,"approval":preview.1["plan_hash"]}),
    ] {
        let (code, body) = req(addr, agent, p.clone(), &origin);
        assert_ne!(code, 200, "{p}");
        assert!(
            body["error"]
                .as_str()
                .unwrap()
                .contains("read/preview only"),
            "{body}"
        );
    }
    // Nothing changed: same head, budget still at revision 1, no imported document.
    assert_eq!(
        req(addr, token, json!({"op":"verify"}), &origin).1["head"],
        head
    );
    assert_eq!(
        req(addr, token, json!({"op":"get","id":"budget"}), &origin).1[0],
        1
    );
    assert_ne!(
        req(addr, token, json!({"op":"get","id":"imported"}), &origin).0,
        200
    );
    drop(child);
    std::fs::remove_dir_all(dir).unwrap();
}

fn post(addr: &str, path: &str, token: &str, body: &str) -> (u16, String) {
    let mut s = TcpStream::connect(addr).unwrap();
    write!(s,"POST {path} HTTP/1.1\r\nHost: {addr}\r\nOrigin: http://{addr}\r\nAuthorization: Bearer {token}\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}",body.len()).unwrap();
    let mut r = String::new();
    s.read_to_string(&mut r).unwrap();
    let (h, b) = r.split_once("\r\n\r\n").unwrap();
    (
        h.split_whitespace().nth(1).unwrap().parse().unwrap(),
        b.to_owned(),
    )
}
#[test]
fn gateway_only_forwards_to_the_broker() {
    use std::os::unix::net::UnixListener;
    let dir = std::env::temp_dir().join(format!("mbos-gw-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let sock = dir.join("broker.sock");
    let listener = UnixListener::bind(&sock).unwrap();
    // Fake broker: echoes each request line as {"ok":true,"result":{"seen":request}}.
    std::thread::spawn(move || {
        for conn in listener.incoming().flatten() {
            let mut line = String::new();
            if BufReader::new(&conn).read_line(&mut line).unwrap_or(0) == 0 {
                continue;
            }
            let seen: Value = serde_json::from_str(&line).unwrap();
            writeln!(&conn, "{}", json!({"ok":true,"result":{"seen":seen}})).unwrap();
        }
    });
    let mut child = Child(
        Command::new(env!("CARGO_BIN_EXE_mbos"))
            .arg(&sock)
            .args(["gateway", "127.0.0.1:0"])
            .stdout(Stdio::piped())
            .spawn()
            .unwrap(),
    );
    let mut out = BufReader::new(child.0.stdout.take().unwrap());
    let mut ready = String::new();
    out.read_line(&mut ready).unwrap();
    let parts = ready.split_whitespace().collect::<Vec<_>>();
    let (addr, token) = (parts[3], parts[5]);
    let mut page = String::new();
    let mut s = TcpStream::connect(addr).unwrap();
    write!(
        s,
        "GET / HTTP/1.1\r\nHost: {addr}\r\nConnection: close\r\n\r\n"
    )
    .unwrap();
    s.read_to_string(&mut page).unwrap();
    assert!(page.contains("MBOS Runtime"));
    // Any other bearer is a session token for the broker to verify; the body cannot pick one.
    let seen = |t: &str, b: &str| {
        serde_json::from_str::<Value>(&post(addr, "/api/runtime", t, b).1).unwrap()
    };
    assert_eq!(
        seen("abc", r#"{"op":"identity","session":"forged"}"#)["result"]["seen"]["session"],
        "abc"
    );
    assert!(
        seen(token, r#"{"op":"identity","session":"forged"}"#)["result"]["seen"]
            .get("session")
            .is_none()
    );
    assert!(
        seen("abc", r#"{"op":"session-login","user":"u","password":"p"}"#)["result"]["seen"]
            .get("session")
            .is_none()
    );
    assert_eq!(seen("", r#"{"op":"identity"}"#)["ok"], false); // never reaches the broker
    assert_eq!(post(addr, "/api/model", token, r#"{"op":"list"}"#).0, 404);
    let (code, body) = post(addr, "/api/runtime", token, r#"{"op":"service-observe"}"#);
    assert_eq!(code, 200, "{body}");
    assert_eq!(
        serde_json::from_str::<Value>(&body).unwrap()["result"]["seen"]["op"],
        "service-observe"
    );
    let (_, body) = post(
        addr,
        "/api/runtime",
        token,
        r#"{"op":"resource-open","id":"file:notes","mode":"read"}"#,
    );
    assert_eq!(
        serde_json::from_str::<Value>(&body).unwrap()["ok"],
        false,
        "{body}"
    );
    // No agent token in gateway mode: agents use MCP under their own UID.
    drop(child);
    let mut rest = String::new();
    out.read_to_string(&mut rest).unwrap();
    assert!(!rest.contains("AGENT"));
    std::fs::remove_dir_all(dir).unwrap();
}

#[test]
fn gateway_serves_tls_with_a_generated_pinned_certificate() {
    use rustls::pki_types::{pem::PemObject, CertificateDer, ServerName};
    use std::os::unix::{fs::PermissionsExt, net::UnixListener};
    use std::sync::Arc;
    let dir = std::env::temp_dir().join(format!("mbos-tls-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    let (sock, tls) = (dir.join("broker.sock"), dir.join("tls"));
    let listener = UnixListener::bind(&sock).unwrap();
    std::thread::spawn(move || {
        for conn in listener.incoming().flatten() {
            let mut line = String::new();
            if BufReader::new(&conn).read_line(&mut line).unwrap_or(0) == 0 {
                continue;
            }
            writeln!(&conn, "{}", json!({"ok":true,"result":{"uid":61900}})).unwrap();
        }
    });
    let uid = unsafe { libc::geteuid() }.to_string();
    let start = || {
        let mut c = Child(
            Command::new(env!("CARGO_BIN_EXE_mbos"))
                .arg(&sock)
                .args(["gateway", "127.0.0.1:0", &uid, tls.to_str().unwrap()])
                .stdout(Stdio::piped())
                .spawn()
                .unwrap(),
        );
        let mut out = BufReader::new(c.0.stdout.take().unwrap());
        let (mut fp, mut ready) = (String::new(), String::new());
        out.read_line(&mut fp).unwrap();
        out.read_line(&mut ready).unwrap();
        let parts = ready
            .split_whitespace()
            .map(str::to_owned)
            .collect::<Vec<_>>();
        (
            c,
            fp.trim()
                .strip_prefix("MBOS WEB TLS SHA256 ")
                .unwrap()
                .to_owned(),
            parts[3].clone(),
            parts[5].clone(),
        )
    };
    let (first, fingerprint, _, _) = start();
    drop(first);
    let (_child, again, addr, token) = start();
    assert_eq!(fingerprint, again, "certificate kept across restarts");
    assert_eq!(
        std::fs::metadata(tls.join("key.pem"))
            .unwrap()
            .permissions()
            .mode()
            & 0o777,
        0o600
    );
    let der = CertificateDer::from_pem_file(tls.join("cert.pem")).unwrap();
    let printed = sha2::Sha256::digest(&der)
        .iter()
        .map(|b| format!("{b:02X}"))
        .collect::<Vec<_>>()
        .join(":");
    assert_eq!(printed, fingerprint);
    // A client that trusts exactly this certificate verifies it for 127.0.0.1.
    let mut roots = rustls::RootCertStore::empty();
    roots.add(der).unwrap();
    #[allow(deprecated)]
    let provider = Arc::new(rustls::crypto::ring::default_provider());
    let config = Arc::new(
        rustls::ClientConfig::builder_with_provider(provider)
            .with_safe_default_protocol_versions()
            .unwrap()
            .with_root_certificates(roots)
            .with_no_client_auth(),
    );
    let https = |origin: &str| -> String {
        let conn = rustls::ClientConnection::new(
            config.clone(),
            ServerName::try_from("127.0.0.1").unwrap(),
        )
        .unwrap();
        let mut s = rustls::StreamOwned::new(conn, TcpStream::connect(&addr).unwrap());
        let body = r#"{"op":"identity"}"#;
        write!(s,"POST /api/runtime HTTP/1.1\r\nHost: {addr}\r\nOrigin: {origin}\r\nAuthorization: Bearer {token}\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}",body.len()).unwrap();
        let mut r = Vec::new();
        let _ = s.read_to_end(&mut r);
        String::from_utf8_lossy(&r).into_owned()
    };
    let ok = https(&format!("https://{addr}"));
    assert!(
        ok.starts_with("HTTP/1.1 200") && ok.contains("61900"),
        "{ok}"
    );
    assert!(
        https(&format!("http://{addr}")).starts_with("HTTP/1.1 403"),
        "origin must be https"
    );
    // Plain HTTP on the TLS port gets no HTTP answer.
    let mut plain = TcpStream::connect(&addr).unwrap();
    plain
        .set_read_timeout(Some(std::time::Duration::from_secs(5)))
        .unwrap();
    write!(plain, "GET / HTTP/1.1\r\nHost: {addr}\r\n\r\n").unwrap();
    let mut r = Vec::new();
    let _ = plain.read_to_end(&mut r);
    assert!(!String::from_utf8_lossy(&r).contains("MBOS Runtime"));
    std::fs::remove_dir_all(dir).unwrap();
}

#[test]
fn lan_gateway_requires_tls_and_accepts_only_sessions() {
    use rustls::pki_types::{pem::PemObject, CertificateDer, ServerName};
    use std::os::unix::net::UnixListener;
    use std::sync::Arc;
    let dir = std::env::temp_dir().join(format!("mbos-lan-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    let (sock, tls) = (dir.join("broker.sock"), dir.join("tls"));
    let listener = UnixListener::bind(&sock).unwrap();
    std::thread::spawn(move || {
        for conn in listener.incoming().flatten() {
            let mut line = String::new();
            if BufReader::new(&conn).read_line(&mut line).unwrap_or(0) == 0 {
                continue;
            }
            let seen: Value = serde_json::from_str(&line).unwrap();
            writeln!(&conn, "{}", json!({"ok":true,"result":{"seen":seen}})).unwrap();
        }
    });
    let uid = unsafe { libc::geteuid() }.to_string();
    let bin = env!("CARGO_BIN_EXE_mbos");
    // No public host without TLS.
    let out = Command::new(bin)
        .arg(&sock)
        .args(["gateway", "127.0.0.1:0", &uid, "", "mbos.test"])
        .output()
        .unwrap();
    assert!(!out.status.success());
    let mut c = Child(
        Command::new(bin)
            .arg(&sock)
            .args([
                "gateway",
                "127.0.0.1:0",
                &uid,
                tls.to_str().unwrap(),
                "mbos.test",
            ])
            .stdout(Stdio::piped())
            .spawn()
            .unwrap(),
    );
    let mut out = BufReader::new(c.0.stdout.take().unwrap());
    let (mut fp, mut ready) = (String::new(), String::new());
    out.read_line(&mut fp).unwrap();
    out.read_line(&mut ready).unwrap();
    assert!(
        ready.contains("LAN mbos.test SESSIONS ONLY") && !ready.contains("TOKEN"),
        "{ready}"
    );
    let addr = ready.split_whitespace().nth(3).unwrap().to_owned();
    // The generated certificate names the public host.
    let mut roots = rustls::RootCertStore::empty();
    roots
        .add(CertificateDer::from_pem_file(tls.join("cert.pem")).unwrap())
        .unwrap();
    #[allow(deprecated)]
    let provider = Arc::new(rustls::crypto::ring::default_provider());
    let config = Arc::new(
        rustls::ClientConfig::builder_with_provider(provider)
            .with_safe_default_protocol_versions()
            .unwrap()
            .with_root_certificates(roots)
            .with_no_client_auth(),
    );
    let https = |host: &str, bearer: &str| -> String {
        let conn = rustls::ClientConnection::new(
            config.clone(),
            ServerName::try_from("mbos.test").unwrap(),
        )
        .unwrap();
        let mut s = rustls::StreamOwned::new(conn, TcpStream::connect(&addr).unwrap());
        let body = r#"{"op":"identity"}"#;
        write!(s,"POST /api/runtime HTTP/1.1\r\nHost: {host}\r\nOrigin: https://{host}\r\nAuthorization: Bearer {bearer}\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}",body.len()).unwrap();
        let mut r = Vec::new();
        let _ = s.read_to_end(&mut r);
        String::from_utf8_lossy(&r).into_owned()
    };
    let ok = https("mbos.test", "sess");
    assert!(
        ok.starts_with("HTTP/1.1 200") && ok.contains(r#""session":"sess""#),
        "{ok}"
    ); // forwarded as a session for the broker to verify
    assert!(https("evil.test", "sess").starts_with("HTTP/1.1 403"));
    let none = https("mbos.test", "");
    assert!(
        none.contains(r#""ok":false"#) && !none.contains("seen"),
        "{none}"
    ); // nothing reaches the broker without a session
    std::fs::remove_dir_all(dir).unwrap();
}
