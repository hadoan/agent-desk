//! Controller-owned forward proxy. Every engine request leaves through here,
//! so destination rules hold for navigations, redirects, frames, popups and
//! subresources even where the engine's own interception is incomplete.
//! The page never sees this policy and cannot change it.
use std::{
    collections::{BTreeMap, VecDeque},
    net::{IpAddr, Ipv4Addr, SocketAddr},
    sync::{
        Arc, Mutex,
        atomic::{AtomicU64, Ordering},
    },
    time::Duration,
};
use tokio::{
    io::{AsyncReadExt, AsyncWriteExt},
    net::{TcpListener, TcpStream},
    sync::Semaphore,
};

type Result<T> = std::result::Result<T, String>;
const HEAD: usize = 16 * 1024;
const BLOCKED: usize = 64;

/// A normalized `scheme://host:port` with an explicit port.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct Origin {
    pub secure: bool,
    pub host: String,
    pub port: u16,
}

impl Origin {
    /// Production origins are HTTPS with a DNS name. No userinfo, path or IP.
    pub fn parse(raw: &str) -> Result<Self> {
        let url = crate::browser::https(raw).map_err(|_| "invalid origin")?;
        if url.path() != "/" || url.query().is_some() || url.fragment().is_some() {
            return Err("invalid origin".into());
        }
        Ok(Self {
            secure: true,
            host: url.domain().ok_or("invalid origin")?.to_ascii_lowercase(),
            port: url.port_or_known_default().unwrap_or(443),
        })
    }
    pub fn public_name(&self) -> bool {
        let host = &self.host;
        host.len() <= 253
            && host.contains('.')
            && host.parse::<IpAddr>().is_err()
            && host.split('.').all(|label| {
                !label.is_empty()
                    && label.len() <= 63
                    && !label.starts_with('-')
                    && !label.ends_with('-')
                    && label
                        .bytes()
                        .all(|b| b.is_ascii_alphanumeric() || b == b'-')
            })
            && ![
                ".localhost",
                ".local",
                ".internal",
                ".lan",
                ".home",
                ".test",
                ".invalid",
                ".example",
                ".home.arpa",
                ".onion",
            ]
            .iter()
            .any(|suffix| host.ends_with(suffix))
            && reqwest::Url::parse(&format!("https://{host}/"))
                .ok()
                .is_some_and(|url| url.domain() == Some(host.as_str()))
    }

    pub fn public_https(raw: &str) -> bool {
        crate::browser::https(raw)
            .ok()
            .and_then(|url| Self::of(&url))
            .is_some_and(|origin| origin.port == 443 && origin.public_name())
    }

    pub fn of(url: &reqwest::Url) -> Option<Self> {
        let secure = match url.scheme() {
            "https" => true,
            "http" => false,
            _ => return None,
        };
        Some(Self {
            secure,
            host: url.host_str()?.to_ascii_lowercase(),
            port: url.port_or_known_default()?,
        })
    }
}

impl std::fmt::Display for Origin {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        let scheme = if self.secure { "https" } else { "http" };
        let default = if self.secure { 443 } else { 80 };
        if self.port == default {
            write!(f, "{scheme}://{}", self.host)
        } else {
            write!(f, "{scheme}://{}:{}", self.host, self.port)
        }
    }
}

#[derive(Clone, Debug)]
pub struct Policy {
    public_web: bool,
    allowed: Vec<Origin>,
    /// Test fixture names mapped to loopback listeners. Empty in production.
    fixture: BTreeMap<String, SocketAddr>,
}

impl Policy {
    pub fn new(allowed: Vec<Origin>) -> Result<Self> {
        if allowed.iter().any(|o| !o.secure) {
            return Err("invalid origin".into());
        }
        Ok(Self {
            public_web: false,
            allowed,
            fixture: BTreeMap::new(),
        })
    }
    /// Loopback exception for the synthetic test site only. Each name must end
    /// in the reserved `.test` label and map to a loopback listener. Nothing
    /// else on the private network becomes reachable.
    pub fn fixture(names: &[(&str, SocketAddr)], allowed: &[&str]) -> Result<Self> {
        let mut fixture = BTreeMap::new();
        for (name, address) in names {
            if !name.ends_with(".test") || !address.ip().is_loopback() {
                return Err("invalid fixture".into());
            }
            fixture.insert(name.to_string(), *address);
        }
        let allowed = allowed
            .iter()
            .map(|host| {
                fixture
                    .contains_key(*host)
                    .then(|| Origin {
                        secure: false,
                        host: host.to_string(),
                        port: 80,
                    })
                    .ok_or("invalid fixture")
            })
            .collect::<std::result::Result<_, _>>()?;
        Ok(Self {
            public_web: false,
            allowed,
            fixture,
        })
    }
    /// Browsing across public sites is independent of the profile's account
    /// and write destinations. Keep fixtures and restricted callers opt-in.
    pub fn browsing(reviewed: Vec<Origin>) -> Result<Self> {
        if reviewed.iter().any(|o| !o.public_name()) {
            return Err("invalid origin".into());
        }
        let mut policy = Self::new(reviewed)?;
        policy.public_web = true;
        Ok(policy)
    }

    pub fn allows(&self, origin: &Origin) -> bool {
        if self.public_web && origin.secure && origin.port == 443 && origin.public_name() {
            return true;
        }
        self.allowed.contains(origin)
    }
    pub fn origins(&self) -> &[Origin] {
        &self.allowed
    }
    async fn resolve(&self, origin: &Origin) -> Result<SocketAddr> {
        if let Some(address) = self.fixture.get(&origin.host) {
            return Ok(*address);
        }
        if !origin.secure {
            return Err("insecure destination".into());
        }
        let found: Vec<SocketAddr> = tokio::net::lookup_host((origin.host.as_str(), origin.port))
            .await
            .map_err(|_| "destination not found")?
            .collect();
        // Refuse the whole answer if any address is internal, then pin one.
        if found.is_empty() || found.iter().any(|a| forbidden(a.ip())) {
            return Err("internal destination".into());
        }
        Ok(found[0])
    }
}

/// Loopback, private, shared, link-local, metadata, multicast and reserved space.
pub fn forbidden(ip: IpAddr) -> bool {
    match ip {
        IpAddr::V4(v4) => forbidden_v4(v4),
        IpAddr::V6(v6) => {
            if let Some(v4) = v6.to_ipv4_mapped().or_else(|| v6.to_ipv4()) {
                return forbidden_v4(v4);
            }
            let s = v6.segments();
            v6.is_loopback()
                || v6.is_unspecified()
                || v6.is_multicast()
                || s[0] & 0xfe00 == 0xfc00
                || s[0] & 0xffc0 == 0xfe80
                || (s[0] == 0x2001 && (s[1] == 0x0db8 || s[1] == 0))
                || s[0] == 0x2002
                || (s[0] == 0x0064 && s[1] == 0xff9b)
                || s[0] == 0x0100
                || s[0] & 0xfff0 == 0x3ff0
        }
    }
}

fn forbidden_v4(ip: Ipv4Addr) -> bool {
    let o = ip.octets();
    ip.is_loopback()
        || ip.is_private()
        || ip.is_link_local()
        || ip.is_multicast()
        || ip.is_broadcast()
        || ip.is_unspecified()
        || ip.is_documentation()
        || o[0] == 0
        || o[0] >= 240
        || (o[0] == 100 && o[1] & 0xc0 == 64)
        || (o[0] == 192 && o[1] == 0 && o[2] == 0)
        || (o[0] == 192 && o[1] == 88 && o[2] == 99)
        || (o[0] == 198 && o[1] & 0xfe == 18)
}

#[derive(Default)]
struct Log {
    blocked: Mutex<VecDeque<String>>,
    refused: AtomicU64,
    carried: AtomicU64,
}

/// Running proxy. Dropping it stops the listener.
pub struct Egress {
    port: u16,
    log: Arc<Log>,
    task: tokio::task::JoinHandle<()>,
}

impl Egress {
    pub async fn start(policy: Policy) -> Result<Self> {
        let listener = TcpListener::bind((Ipv4Addr::LOCALHOST, 0))
            .await
            .map_err(|_| "egress listener")?;
        let port = listener.local_addr().map_err(|_| "egress listener")?.port();
        let log = Arc::new(Log::default());
        let (policy, shared) = (Arc::new(policy), log.clone());
        let slots = Arc::new(Semaphore::new(64));
        let task = tokio::spawn(async move {
            loop {
                let Ok((stream, peer)) = listener.accept().await else {
                    tokio::time::sleep(Duration::from_millis(50)).await;
                    continue;
                };
                if !peer.ip().is_loopback() {
                    continue;
                }
                let Ok(slot) = slots.clone().try_acquire_owned() else {
                    continue;
                };
                let (policy, log) = (policy.clone(), shared.clone());
                tokio::spawn(async move {
                    let _slot = slot;
                    let _ = serve(stream, &policy, &log).await;
                });
            }
        });
        Ok(Self { port, log, task })
    }
    pub fn port(&self) -> u16 {
        self.port
    }
    /// Destinations refused since the last call. Origins only, never paths.
    pub fn take_blocked(&self) -> Vec<String> {
        self.log.blocked.lock().unwrap().drain(..).collect()
    }
    pub fn refused(&self) -> u64 {
        self.log.refused.load(Ordering::Acquire)
    }
    pub fn carried(&self) -> u64 {
        self.log.carried.load(Ordering::Acquire)
    }
}

impl Drop for Egress {
    fn drop(&mut self) {
        self.task.abort();
    }
}

async fn refuse(mut stream: TcpStream, log: &Log, what: String) -> Result<()> {
    log.refused.fetch_add(1, Ordering::AcqRel);
    {
        let mut blocked = log.blocked.lock().unwrap();
        if blocked.len() == BLOCKED {
            blocked.pop_front();
        }
        blocked.push_back(what.chars().take(160).collect());
    }
    let _ = stream
        .write_all(b"HTTP/1.1 403 Forbidden\r\nContent-Length: 0\r\nConnection: close\r\n\r\n")
        .await;
    Ok(())
}

async fn serve(mut client: TcpStream, policy: &Policy, log: &Log) -> Result<()> {
    let mut head = Vec::with_capacity(1024);
    let mut buf = [0u8; 2048];
    let end = loop {
        if let Some(i) = head.windows(4).position(|w| w == b"\r\n\r\n") {
            break i + 4;
        }
        if head.len() > HEAD {
            return refuse(client, log, "oversized request".into()).await;
        }
        let n = tokio::time::timeout(Duration::from_secs(15), client.read(&mut buf))
            .await
            .map_err(|_| "idle")?
            .map_err(|_| "read")?;
        if n == 0 {
            return Ok(());
        }
        head.extend_from_slice(&buf[..n]);
    };
    let text = std::str::from_utf8(&head[..end]).map_err(|_| "encoding")?;
    let mut lines = text.split("\r\n");
    let mut request = lines.next().unwrap_or_default().split(' ');
    let (method, target, version) = (
        request.next().unwrap_or_default(),
        request.next().unwrap_or_default(),
        request.next().unwrap_or_default(),
    );
    if request.next().is_some() || !version.starts_with("HTTP/1.") {
        return refuse(client, log, "malformed request".into()).await;
    }
    if method == "CONNECT" {
        let origin = target.rsplit_once(':').and_then(|(host, port)| {
            Some(Origin {
                secure: true,
                host: host.to_ascii_lowercase(),
                port: port.parse().ok()?,
            })
        });
        let Some(origin) = origin.filter(|o| policy.allows(o)) else {
            return refuse(client, log, target.to_string()).await;
        };
        let Ok(address) = policy.resolve(&origin).await else {
            return refuse(client, log, format!("{origin} (internal)")).await;
        };
        let mut upstream = connect(address).await?;
        client
            .write_all(b"HTTP/1.1 200 Connection Established\r\n\r\n")
            .await
            .map_err(|_| "write")?;
        upstream
            .write_all(&head[end..])
            .await
            .map_err(|_| "write")?;
        log.carried.fetch_add(1, Ordering::AcqRel);
        let _ = tokio::io::copy_bidirectional(&mut client, &mut upstream).await;
        return Ok(());
    }
    let parsed = reqwest::Url::parse(target).ok();
    let origin = parsed
        .as_ref()
        .filter(|u| u.scheme() == "http" && u.username().is_empty() && u.password().is_none())
        .and_then(Origin::of);
    let (Some(url), Some(origin)) = (parsed, origin.filter(|o| policy.allows(o))) else {
        let label = reqwest::Url::parse(target)
            .ok()
            .and_then(|u| Origin::of(&u))
            .map_or_else(|| "unsupported request".to_string(), |o| o.to_string());
        return refuse(client, log, label).await;
    };
    let Ok(address) = policy.resolve(&origin).await else {
        return refuse(client, log, format!("{origin} (internal)")).await;
    };
    let mut path = url.path().to_string();
    if let Some(query) = url.query() {
        path.push('?');
        path.push_str(query);
    }
    let mut forward = format!("{method} {path} {version}\r\n");
    for line in lines.take_while(|l| !l.is_empty()) {
        let name = line.split(':').next().unwrap_or_default().trim();
        if name.eq_ignore_ascii_case("connection")
            || name.eq_ignore_ascii_case("keep-alive")
            || name.to_ascii_lowercase().starts_with("proxy-")
        {
            continue;
        }
        forward.push_str(line);
        forward.push_str("\r\n");
    }
    // One request per proxy connection, so a reused connection can never
    // carry a later request to a destination that was not checked.
    forward.push_str("Connection: close\r\n\r\n");
    let mut upstream = connect(address).await?;
    upstream
        .write_all(forward.as_bytes())
        .await
        .map_err(|_| "write")?;
    upstream
        .write_all(&head[end..])
        .await
        .map_err(|_| "write")?;
    log.carried.fetch_add(1, Ordering::AcqRel);
    let _ = tokio::io::copy_bidirectional(&mut client, &mut upstream).await;
    Ok(())
}

async fn connect(address: SocketAddr) -> Result<TcpStream> {
    tokio::time::timeout(Duration::from_secs(15), TcpStream::connect(address))
        .await
        .map_err(|_| "destination timeout")?
        .map_err(|_| "destination unreachable".into())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn internal_and_metadata_addresses_are_forbidden() {
        for bad in [
            "127.0.0.1",
            "10.1.2.3",
            "172.16.0.1",
            "192.168.1.1",
            "169.254.169.254",
            "100.100.100.200",
            "0.0.0.0",
            "224.0.0.1",
            "::1",
            "fe80::1",
            "fd00::1",
            "::ffff:127.0.0.1",
            "64:ff9b::7f00:1",
        ] {
            assert!(forbidden(bad.parse().unwrap()), "{bad}");
        }
        for good in ["93.184.216.34", "1.1.1.1", "2606:4700::1111"] {
            assert!(!forbidden(good.parse().unwrap()), "{good}");
        }
    }

    #[test]
    fn production_origins_are_https_names_and_fixtures_stay_on_loopback() {
        assert_eq!(
            Origin::parse("https://Example.org").unwrap().to_string(),
            "https://example.org"
        );
        for bad in [
            "http://example.org",
            "https://127.0.0.1",
            "https://example.org/path",
            "https://user@example.org",
            "file:///c:/x",
        ] {
            assert!(Origin::parse(bad).is_err(), "{bad}");
        }
        let loopback: SocketAddr = "127.0.0.1:9".parse().unwrap();
        assert!(Policy::fixture(&[("shop.test", loopback)], &["shop.test"]).is_ok());
        assert!(Policy::fixture(&[("shop.example", loopback)], &["shop.example"]).is_err());
        let lan: SocketAddr = "192.168.1.9:80".parse().unwrap();
        assert!(Policy::fixture(&[("shop.test", lan)], &["shop.test"]).is_err());
        assert!(
            Policy::new(vec![Origin {
                secure: false,
                host: "shop.test".into(),
                port: 80
            }])
            .is_err()
        );
    }

    #[test]
    fn public_browsing_keeps_network_boundaries() {
        let policy = Policy::browsing(vec![
            Origin::parse("https://shop.example.com:8443").unwrap(),
        ])
        .unwrap();
        for host in [
            "login.example.org",
            "images.example.net",
            "shop.example.com:8443",
        ] {
            assert!(policy.allows(&Origin::parse(&format!("https://{host}")).unwrap()));
        }
        for raw in [
            "https://login.example.org:8443",
            "http://example.org",
            "https://127.0.0.1",
            "https://localhost",
            "https://metadata.google.internal",
            "https://x.local.",
            "https://intranet",
            "https://169.254.169.254",
            "https://[::1]",
            "https://10.0.0.1",
        ] {
            assert!(!Origin::public_https(raw), "{raw}");
            let origin = Origin::of(&reqwest::Url::parse(raw).unwrap()).unwrap();
            assert!(!policy.allows(&origin), "{raw}");
        }
        let mut url = reqwest::Url::parse("https://user@example.org/").unwrap();
        assert!(!Origin::public_https(url.as_str()));
        url.set_password(Some("dummy")).unwrap();
        assert!(!Origin::public_https(url.as_str()));
    }

    #[tokio::test]
    async fn refuses_unlisted_internal_and_tunnelled_destinations() {
        let site = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let address = site.local_addr().unwrap();
        tokio::spawn(async move {
            loop {
                let (mut s, _) = site.accept().await.unwrap();
                let mut b = [0u8; 1024];
                let n = s.read(&mut b).await.unwrap();
                let seen = String::from_utf8_lossy(&b[..n]).to_string();
                assert!(seen.starts_with("GET /a?b=1 HTTP/1.1\r\n"), "{seen}");
                assert!(!seen.to_lowercase().contains("proxy-"));
                s.write_all(b"HTTP/1.1 200 OK\r\nContent-Length: 2\r\nConnection: close\r\n\r\nok")
                    .await
                    .unwrap();
            }
        });
        let policy = Policy::fixture(
            &[("shop.test", address), ("other.test", address)],
            &["shop.test"],
        )
        .unwrap();
        let egress = Egress::start(policy).await.unwrap();
        let ask = |request: &'static str| {
            let port = egress.port();
            async move {
                let mut s = TcpStream::connect(("127.0.0.1", port)).await.unwrap();
                s.write_all(request.as_bytes()).await.unwrap();
                let mut out = String::new();
                s.read_to_string(&mut out).await.unwrap();
                out
            }
        };
        let ok = ask("GET http://shop.test/a?b=1 HTTP/1.1\r\nHost: shop.test\r\nProxy-Connection: keep-alive\r\n\r\n").await;
        assert!(ok.ends_with("ok"), "{ok}");
        for refused in [
            "GET http://other.test/ HTTP/1.1\r\nHost: other.test\r\n\r\n",
            "GET http://127.0.0.1/ HTTP/1.1\r\nHost: 127.0.0.1\r\n\r\n",
            "GET http://169.254.169.254/latest HTTP/1.1\r\nHost: x\r\n\r\n",
            "CONNECT shop.test:443 HTTP/1.1\r\nHost: shop.test:443\r\n\r\n",
            "CONNECT localhost:5432 HTTP/1.1\r\nHost: localhost\r\n\r\n",
            "GET /relative HTTP/1.1\r\nHost: shop.test\r\n\r\n",
            "GET file:///c:/secret HTTP/1.1\r\nHost: x\r\n\r\n",
        ] {
            assert!(ask(refused).await.starts_with("HTTP/1.1 403"), "{refused}");
        }
        assert_eq!(egress.refused(), 7);
        assert_eq!(egress.carried(), 1);
        let blocked = egress.take_blocked();
        assert!(
            blocked.contains(&"http://other.test".to_string()),
            "{blocked:?}"
        );
        assert!(blocked.iter().all(|b| !b.contains("latest")), "{blocked:?}");
    }
}
