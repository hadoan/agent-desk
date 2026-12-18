//! Narrow, opt-in tools. All public methods are for a trusted composition root.
//! Never obtain executable paths, grants or server addresses from model output.
use crate::process::exchange;
#[cfg(any(test, not(windows)))]
use crate::process::read_limited;
use serde::Deserialize;
use serde_json::{Value, json};
use sha2::{Digest, Sha256};
use std::{
    io::{BufRead, BufReader, Read, Write},
    path::{Path, PathBuf},
    process::Command,
    sync::atomic::AtomicBool,
    time::Duration,
};

const VERSION: &str = "2025-11-25";
type Outcome<T> = Result<T, String>;

pub fn registry() -> Value {
    json!([
        {"id":"git.inspect","destination":"trusted local repository","timeoutSeconds":15,"effect":"read metadata","approval":"selected repository","cost":"none"},
        {"id":"git.ticket","destination":"trusted local worktree","timeoutSeconds":15,"effect":"local branch","approval":"exact ticket and base","cost":"none"},
        {"id":"mcp.echo","destination":"pinned server","timeoutSeconds":15,"effect":"echo text","approval":"per invocation","cost":"unknown"},
        {"id":"fs.digest","destination":"local file","timeoutSeconds":15,"effect":"hash selected file","approval":"selected file","cost":"none"}
    ])
}

pub fn digest(path: &Path) -> Outcome<String> {
    digest_bounded(path, 128 * 1024 * 1024)
}

pub(crate) fn digest_bounded(path: &Path, limit: u64) -> Outcome<String> {
    let stat = path.symlink_metadata().map_err(|_| "missing_file")?;
    if !stat.is_file() || stat.len() > limit {
        return Err("unsupported_file".into());
    }
    let mut file = std::fs::File::open(path).map_err(|_| "read")?;
    let mut hash = Sha256::new();
    let mut buf = [0; 65536];
    let mut total = 0;
    let start = std::time::Instant::now();
    loop {
        let n = file.read(&mut buf).map_err(|_| "read")?;
        if n == 0 {
            break;
        }
        total += n as u64;
        if total > limit || start.elapsed() > Duration::from_secs(15) {
            return Err("limit".into());
        }
        hash.update(&buf[..n])
    }
    Ok(format!("{:x}", hash.finalize()))
}

pub struct Registration {
    executable: PathBuf,
    expected: String,
}

impl Registration {
    /// Administrator-only registration. The program itself must be trusted.
    /// No shell, user-supplied arguments, environment secrets or script shims.
    pub fn trusted(executable: &Path, expected: &str) -> Outcome<Self> {
        if !executable.is_absolute()
            || (cfg!(windows)
                && (executable
                    .extension()
                    .is_none_or(|v| !v.eq_ignore_ascii_case("exe"))
                    || executable.to_string_lossy().starts_with(['\\', '/'])))
            || digest(executable)? != expected
        {
            return Err("executable_mismatch".into());
        }
        Ok(Self {
            executable: executable.canonicalize().map_err(|_| "path")?,
            expected: expected.to_owned(),
        })
    }
    fn command(&self, dir: &Path) -> Outcome<Command> {
        if digest(&self.executable)? != self.expected {
            return Err("executable_mismatch".into());
        }
        let mut cmd = Command::new(&self.executable);
        cmd.env_clear().current_dir(dir);
        if let Some(root) = std::env::var_os("SystemRoot") {
            cmd.env("SystemRoot", root);
        }
        Ok(cmd)
    }
    /// Trusted owner-installed bridge. Only a fixed protocol switch, no
    /// shell, inherited workspace environment, model arguments or raw logs.
    pub(crate) fn harness(&self, body: String) -> Outcome<String> {
        let dir = tempfile::tempdir().map_err(|_| "private_root")?;
        let mut cmd = self.command(dir.path())?;
        cmd.arg("--agentdesk-tool-v1");
        exchange(
            &mut cmd,
            &AtomicBool::new(false),
            move |mut stdin, stdout| {
                writeln!(stdin, "{body}").map_err(|_| "write")?;
                drop(stdin);
                crate::process::read_limited(stdout)
            },
        )
    }

    pub fn draft(&self, input: &str, cancel: &AtomicBool) -> Outcome<String> {
        #[derive(Deserialize)]
        #[serde(deny_unknown_fields)]
        struct Answer {
            version: u8,
            draft: String,
        }
        let body = crate::runtime::handoff(input)?;
        #[cfg(windows)]
        let output = crate::native::exchange(&self.executable, &self.expected, body, cancel)?;
        #[cfg(not(windows))]
        let output = {
            let dir = tempfile::tempdir().map_err(|_| "private_root")?;
            exchange(
                &mut self.command(dir.path())?,
                cancel,
                move |mut stdin, stdout| {
                    writeln!(stdin, "{body}").map_err(|_| "write")?;
                    drop(stdin);
                    read_limited(stdout)
                },
            )?
        };
        let result: Answer = serde_json::from_str(&output).map_err(|_| "invalid_response")?;
        if result.version != 1 {
            return Err("version".into());
        }
        crate::runtime::import(&result.draft)
    }

    /// The caller passes a separate authorization callback. This is invoked
    /// after listing tools, just before sending the approved text.
    pub fn echo(
        &self,
        server: &str,
        text: &str,
        cancel: &AtomicBool,
        allow: impl FnOnce(&str, &str) -> bool + Send + 'static,
    ) -> Outcome<String> {
        let dir = tempfile::tempdir().map_err(|_| "private_root")?;
        let text = bounded(text)?;
        let server = server.to_owned();
        exchange(
            &mut self.command(dir.path())?,
            cancel,
            move |mut stdin, stdout| {
                let mut reader = BufReader::new(stdout);
                let mut request = |body: Value| -> Outcome<Value> {
                    writeln!(stdin, "{body}").map_err(|_| "write")?;
                    if body.get("id").is_none() {
                        return Ok(Value::Null);
                    }
                    let mut line = String::new();
                    (&mut reader)
                        .take(65537)
                        .read_line(&mut line)
                        .map_err(|_| "read")?;
                    if line.len() > 65536 || !line.ends_with('\n') {
                        return Err("invalid_frame".into());
                    }
                    response(
                        &body,
                        serde_json::from_str(&line).map_err(|_| "invalid_response")?,
                    )
                };
                ready(&request(init())?, &server)?;
                request(initialized())?;
                verify_echo(&request(list())?)?;
                if !allow(&server, &text) {
                    return Err("denied".into());
                }
                check_echo(&request(call(&text))?, &text)
            },
        )
    }
}
fn bounded(text: &str) -> Outcome<String> {
    if text.len() > 2048 {
        return Err("limit".into());
    }
    crate::runtime::import(text)
}
fn init() -> Value {
    json!({"jsonrpc":"2.0","id":1,"method":"initialize","params":{"protocolVersion":VERSION,"capabilities":{},"clientInfo":{"name":"agentdesk","version":env!("CARGO_PKG_VERSION")}}})
}
fn initialized() -> Value {
    json!({"jsonrpc":"2.0","method":"notifications/initialized"})
}
fn list() -> Value {
    json!({"jsonrpc":"2.0","id":2,"method":"tools/list","params":{}})
}
fn call(text: &str) -> Value {
    json!({"jsonrpc":"2.0","id":3,"method":"tools/call","params":{"name":"echo","arguments":{"text":text}}})
}
fn response(body: &Value, v: Value) -> Outcome<Value> {
    if v["id"] != body["id"]
        || v["jsonrpc"] != "2.0"
        || !v["error"].is_null()
        || !v["result"].is_object()
    {
        return Err("invalid_rpc".into());
    }
    Ok(v["result"].clone())
}
fn ready(info: &Value, name: &str) -> Outcome<()> {
    if info["protocolVersion"] != VERSION
        || info["serverInfo"]["name"] != name
        || !info["capabilities"]["tools"].is_object()
    {
        return Err("server_mismatch".into());
    }
    Ok(())
}
fn verify_echo(result: &Value) -> Outcome<()> {
    let tools = result["tools"].as_array().ok_or("schema")?;
    let mut echo = tools.iter().filter(|v| v["name"] == "echo");
    let schema = &echo.next().ok_or("missing_tool")?["inputSchema"];
    if echo.next().is_some()
        || schema["properties"]
            .as_object()
            .is_none_or(|p| p.len() != 1)
        || schema["type"] != "object"
        || schema["properties"]["text"]["type"] != "string"
        || schema["required"] != json!(["text"])
    {
        return Err("schema".into());
    }
    Ok(())
}
fn check_echo(result: &Value, text: &str) -> Outcome<String> {
    if result["isError"] == true || result["content"] != json!([{"type":"text","text":text}]) {
        return Err("unexpected_result".into());
    }
    Ok(text.into())
}

// Permit ordinary public IPv4 unicast only. The operator must independently
// vet server ownership, routing, authentication and the allowed data scope.
fn public_v4(ip: std::net::Ipv4Addr) -> bool {
    let [a, b, c, _] = ip.octets();
    !(ip.is_loopback()
        || ip.is_link_local()
        || ip.is_private()
        || ip.is_documentation()
        || a == 0
        || a >= 224
        || a == 100 && (64..=127).contains(&b)
        || a == 198 && (18..=19).contains(&b)
        || a == 192 && ((b == 0 && c == 0) || (b == 88 && c == 99)))
}
/// Stateless, single-response JSON profile of MCP Streamable HTTP. A trusted
/// operator pins a TLS endpoint and token for this exact server.
pub async fn remote_echo(
    endpoint: &str,
    server: &str,
    token: &str,
    text: &str,
    allow: impl Future<Output = bool>,
) -> Outcome<String> {
    let url = reqwest::Url::parse(endpoint).map_err(|_| "url")?;
    if url.scheme() != "https"
        || url.domain().is_none()
        || url.query().is_some()
        || url.fragment().is_some()
        || !url.username().is_empty()
        || url.password().is_some()
        || token.trim().is_empty()
    {
        return Err("invalid_server".into());
    }
    let text = bounded(text)?;
    let domain = url.domain().ok_or("missing domain")?;
    if url.port().is_some() || url.path() != "/mcp" {
        return Err("invalid_server".into());
    }
    let started = tokio::time::Instant::now();
    let addresses = tokio::time::timeout(
        Duration::from_secs(3),
        tokio::net::lookup_host((domain, 443)),
    )
    .await
    .map_err(|_| "timeout")?
    .map_err(|_| "dns")?;
    let ipv4 = addresses.filter(|a| a.is_ipv4()).collect::<Vec<_>>();
    if ipv4.is_empty()
        || !ipv4
            .iter()
            .all(|a| matches!(a.ip(),std::net::IpAddr::V4(ip) if public_v4(ip)))
    {
        return Err("unsupported destination".into());
    }
    let client = reqwest::Client::builder()
        .resolve_to_addrs(domain, &ipv4)
        .https_only(true)
        .retry(reqwest::retry::never())
        .no_proxy()
        .redirect(reqwest::redirect::Policy::none())
        .build()
        .map_err(|_| "tls")?;
    let request = |body: Value| {
        let req = client
            .post(url.clone())
            .bearer_auth(token)
            .header("MCP-Protocol-Version", VERSION)
            .header("Accept", "application/json, text/event-stream")
            .json(&body);
        async move {
            let mut reply = req.send().await.map_err(|_| "network")?;
            if reply.headers().contains_key("Mcp-Session-Id") {
                return Err("stateful_unsupported".into());
            }
            if body.get("id").is_none() && reply.status() == 202 {
                return Ok(Value::Null);
            }
            if reply.status() != 200
                || reply
                    .headers()
                    .get("content-type")
                    .and_then(|v| v.to_str().ok())
                    .and_then(|v| v.split(';').next())
                    .is_none_or(|v| !v.trim().eq_ignore_ascii_case("application/json"))
            {
                return Err("server_error".to_string());
            }
            let mut buf = vec![];
            while let Some(bytes) = reply.chunk().await.map_err(|_| "network")? {
                if buf.len() + bytes.len() > 65536 {
                    return Err("limit".into());
                }
                buf.extend_from_slice(&bytes);
            }
            response(
                &body,
                serde_json::from_slice(&buf).map_err(|_| "invalid_response")?,
            )
        }
    };
    tokio::time::timeout_at(started + Duration::from_secs(15), async {
        ready(&request(init()).await?, server)?;
        request(initialized()).await?;
        verify_echo(&request(list()).await?)?;
        if !allow.await {
            return Err("denied".into());
        }
        check_echo(&request(call(&text)).await?, &text)
    })
    .await
    .map_err(|_| "timeout")?
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::{
        sync::{Arc, atomic::Ordering},
        thread,
        time::Instant,
    };
    #[test]
    fn only_public_v4_mcp_targets() {
        for ip in [
            "127.0.0.1",
            "0.1.1.1",
            "10.0.0.1",
            "169.254.1.3",
            "192.0.2.1",
            "192.168.1.1",
            "100.64.2.3",
            "198.18.0.1",
            "224.2.2.2",
            "255.255.255.255",
        ] {
            assert!(!public_v4(ip.parse().unwrap()))
        }
        assert!(public_v4("8.8.8.8".parse().unwrap()));
    }
    #[test]
    fn stdio_echo_custom_and_cancel_tree() {
        let dir = tempfile::Builder::new()
            .prefix("stdio fixture ")
            .tempdir()
            .unwrap();
        let canary = dir.path().join("private.txt");
        std::fs::write(&canary, "private fixture").unwrap();
        let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        let executable = dir
            .path()
            .join(format!("server{}", std::env::consts::EXE_SUFFIX));
        assert!(
            Command::new("rustc")
                .env("AD_FIXTURE_PRIVATE", &canary)
                .env(
                    "AD_FIXTURE_PORT",
                    listener.local_addr().unwrap().port().to_string()
                )
                .args(["--edition=2024", "tests/fixtures/server.rs", "-o"])
                .arg(&executable)
                .status()
                .unwrap()
                .success()
        );
        let hash = digest(&executable).unwrap();
        assert!(Registration::trusted(&executable, "invalid").is_err());
        let registered = Registration::trusted(&executable, &hash).unwrap();
        #[cfg(windows)]
        {
            let probe = crate::native::exchange(
                &executable,
                &hash,
                "isolation-probe".into(),
                &AtomicBool::new(false),
            )
            .unwrap();
            eprintln!("{probe}");
            assert!(
                ["10013", "10107"]
                    .iter()
                    .any(|e| probe.starts_with(&format!(
                        "read=Some(5) write=Some(5) socket=Some({e}) child=Some("
                    )))
            );
            listener.set_nonblocking(true).unwrap();
            assert_eq!(
                listener.accept().unwrap_err().kind(),
                std::io::ErrorKind::WouldBlock
            );
            assert_eq!(
                crate::native::exchange(
                    &executable,
                    &hash,
                    "overflow".into(),
                    &AtomicBool::new(false)
                )
                .unwrap_err(),
                "output_limit"
            );
            let cancel = Arc::new(AtomicBool::new(false));
            let signal = cancel.clone();
            let t = thread::spawn(move || {
                thread::sleep(Duration::from_millis(800));
                signal.store(true, Ordering::Release)
            });
            let start = Instant::now();
            assert_eq!(
                crate::native::exchange(&executable, &hash, "stall".into(), &cancel).unwrap_err(),
                "cancelled"
            );
            t.join().unwrap();
            assert!(start.elapsed() < Duration::from_secs(8));
        }
        let cancel = Arc::new(AtomicBool::new(false));
        assert_eq!(
            registered.draft("hello", &cancel).unwrap(),
            "fixture result"
        );
        assert_eq!(
            registered
                .echo("fixture", "hello", &cancel, |_, _| true)
                .unwrap(),
            "hello"
        );
        assert_eq!(
            registered
                .echo("fixture", "hello", &cancel, |_, _| false)
                .unwrap_err(),
            "denied"
        );
        assert_eq!(
            registered
                .echo("spoof", "hello", &cancel, |_, _| true)
                .unwrap_err(),
            "server_mismatch"
        );
        let mut command = registered.command(dir.path()).unwrap();
        command.arg("parent");
        let flag = cancel.clone();
        let task =
            thread::spawn(move || exchange(&mut command, &flag, |_, stdout| read_limited(stdout)));
        let start = Instant::now();
        while !dir.path().join("ready").exists() {
            assert!(start.elapsed() < Duration::from_secs(10));
            thread::sleep(Duration::from_millis(10))
        }
        let cancel_start = Instant::now();
        cancel.store(true, Ordering::Release);
        assert_eq!(task.join().unwrap().unwrap_err(), "cancelled");
        eprintln!("Tree cancellation observed in {:?}", cancel_start.elapsed());
        thread::sleep(Duration::from_millis(1200));
        assert!(!dir.path().join("late").exists())
    }
}
