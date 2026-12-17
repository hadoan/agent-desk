//! Read-only v1 bridge. Owner-pinned policies bind the source, lifetime,
//! stop files and private receipt directory. No model-selected URLs or scripts.
use serde::Deserialize;
use serde_json::json;
use sha2::{Digest, Sha256};
use std::{
    collections::BTreeMap,
    fs,
    io::{Read, Write},
    path::{Path, PathBuf},
    time::{SystemTime, UNIX_EPOCH},
};
type Result<T> = std::result::Result<T, &'static str>;

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Request {
    version: u8,
    id: String,
    operation: String,
    capability: String,
    target: PathBuf,
    artifact: String,
}
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Policy {
    expires: u64,
    pins: BTreeMap<PathBuf, String>,
    stop: Vec<PathBuf>,
    receipts: PathBuf,
    probe: Probe,
}
#[derive(Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case", deny_unknown_fields)]
enum Probe {
    Aggregate {
        file: PathBuf,
        source: String,
        metric: String,
        max_age: u64,
    },
    Health {
        url: String,
    },
    Journey {
        python: PathBuf,
        browser: PathBuf,
        start: String,
        reveal: String,
        link: String,
        destination: String,
        empty_stylesheet_host: Option<String>,
        visible: String,
        width: u16,
        height: u16,
    },
}
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Snapshot {
    source: String,
    as_of: u64,
    metrics: BTreeMap<String, i64>,
}
#[derive(serde::Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Record {
    id: String,
    artifact: String,
    as_of: u64,
    observed: i64,
    digest: String,
}
fn now() -> Result<u64> {
    Ok(SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_err(|_| "clock")?
        .as_secs())
}
fn hash(data: impl AsRef<[u8]>) -> String {
    format!("{:x}", Sha256::digest(data))
}
fn local(path: &Path) -> bool {
    path.is_absolute() && !(cfg!(windows) && path.to_string_lossy().starts_with(['\\', '/']))
}
fn file(path: &Path, limit: u64) -> Result<Vec<u8>> {
    if !local(path)
        || !path
            .symlink_metadata()
            .is_ok_and(|m| m.is_file() && m.len() <= limit)
    {
        return Err("invalid source");
    }
    let mut bytes = Vec::new();
    fs::File::open(path)
        .map_err(|_| "open")?
        .take(limit + 1)
        .read_to_end(&mut bytes)
        .map_err(|_| "read")?;
    if bytes.len() as u64 > limit {
        return Err("size");
    }
    Ok(bytes)
}
fn check_url(s: &str) -> Result<()> {
    let url = reqwest::Url::parse(s).map_err(|_| "url")?;
    if url.scheme() != "https"
        || url.domain().is_none()
        || url.query().is_some()
        || url.fragment().is_some()
        || !url.username().is_empty()
        || url.password().is_some()
        || url.port().is_some()
    {
        return Err("unsupported URL");
    }
    Ok(())
}
impl Policy {
    fn check(&self, scope: &str) -> Result<()> {
        let expected = match &self.probe {
            Probe::Aggregate { .. } => "analytics",
            Probe::Health { url } => {
                check_url(url)?;
                "test"
            }
            Probe::Journey {
                python,
                browser,
                start,
                destination,
                ..
            } => {
                check_url(start)?;
                check_url(destination)?;
                if !self.pins.contains_key(python) || !self.pins.contains_key(browser) {
                    return Err("unbound runtime");
                }
                "browser"
            }
        };
        let stopped = self.stop.iter().any(|p| {
            !local(p)
                || match p.symlink_metadata() {
                    Err(e) => e.kind() != std::io::ErrorKind::NotFound,
                    Ok(_) => true,
                }
        });
        if scope != expected
            || self.expires <= now()?
            || self.stop.is_empty()
            || self.pins.is_empty()
            || stopped
            || !local(&self.receipts)
            || !self.receipts.symlink_metadata().is_ok_and(|m| m.is_dir())
        {
            return Err("inactive policy");
        }
        for (path, digest) in &self.pins {
            if !local(path)
                || !path
                    .symlink_metadata()
                    .is_ok_and(|m| m.is_file() && m.len() <= 512 * 1024 * 1024)
            {
                return Err("missing pin");
            }
            let mut input = fs::File::open(path)
                .map_err(|_| "read pin")?
                .take(512 * 1024 * 1024 + 1);
            let mut h = Sha256::new();
            if std::io::copy(&mut input, &mut h).map_err(|_| "read pin")? > 512 * 1024 * 1024
                || format!("{:x}", h.finalize()) != *digest
            {
                return Err("pin changed");
            }
        }
        Ok(())
    }
}
impl Probe {
    async fn read(&self) -> Result<(u64, i64, String)> {
        match self {
            Self::Aggregate {
                file: path,
                source,
                metric,
                max_age,
            } => {
                let raw = file(path, 65536)?;
                let data: Snapshot =
                    serde_json::from_slice(&raw).map_err(|_| "invalid snapshot")?;
                if &data.source != source
                    || now()?
                        .checked_sub(data.as_of)
                        .is_none_or(|age| age > *max_age)
                {
                    return Err("expired or wrong source");
                }
                Ok((
                    data.as_of,
                    *data.metrics.get(metric).ok_or("unavailable metric")?,
                    hash(raw),
                ))
            }
            Self::Health { url } => {
                let response = reqwest::Client::builder()
                    .no_proxy()
                    .redirect(reqwest::redirect::Policy::none())
                    .timeout(std::time::Duration::from_secs(11))
                    .build()
                    .map_err(|_| "client")?
                    .get(url)
                    .send()
                    .await;
                // Zero means the deadline passed without an HTTP status.
                let status = match response {
                    Ok(r) => r.status().as_u16(),
                    Err(e) if e.is_timeout() => 0,
                    Err(_) => return Err("no response"),
                };
                Ok((now()?, status.into(), hash(format!("{url}/{status}"))))
            }
            Self::Journey {
                python,
                browser,
                start,
                reveal,
                link,
                destination,
                empty_stylesheet_host,
                visible,
                width,
                height,
            } => {
                let config = json!({
                    "browser":browser, "start":start, "reveal":reveal, "link":link,
                    "destination":destination, "visible":visible, "width":width,
                    "height":height, "empty_stylesheet_host": empty_stylesheet_host
                });
                let result = journey(python, &config.to_string())?;
                Ok((now()?, result, hash(format!("{config}/{result}"))))
            }
        }
    }
}

fn journey(python: &Path, config: &str) -> Result<i64> {
    use std::process::{Command, Stdio};
    let temp = std::env::current_dir().map_err(|_| "directory")?;
    let mut cmd = Command::new(python);
    cmd.env_clear()
        .env("TEMP", &temp)
        .env("TMP", &temp)
        .env("HOME", &temp)
        .env("USERPROFILE", &temp)
        .env("LOCALAPPDATA", &temp);
    if let Some(root) = std::env::var_os("SystemRoot") {
        cmd.env("SystemRoot", root);
    }
    let output = cmd
        .args(["-I", "-B", "-c", include_str!("observe/journey.py"), config])
        .stdin(Stdio::null())
        .stderr(Stdio::null())
        .output()
        .map_err(|_| "browser unavailable")?;
    if !output.status.success() {
        return Err("browser failed");
    }
    match output.stdout.trim_ascii() {
        b"1" => Ok(1),
        b"0" => Ok(0),
        _ => Err("browser result"),
    }
}

#[tokio::main(flavor = "current_thread")]
async fn main() -> Result<()> {
    if std::env::args().nth(1).as_deref() != Some("--agentdesk-tool-v1") {
        return Err("protocol");
    }
    let req: Request =
        serde_json::from_reader(std::io::stdin().take(16384)).map_err(|_| "request")?;
    if req.version != 1
        || req.id.is_empty()
        || req.id.len() > 80
        || !req
            .id
            .bytes()
            .all(|c| c.is_ascii_alphanumeric() || c == b'-')
        || !matches!(req.operation.as_str(), "execute" | "inspect")
    {
        return Err("identity");
    }
    let raw = file(&req.target, 32768)?;
    if hash(&raw) != req.artifact {
        return Err("policy changed");
    }
    let policy: Policy = serde_json::from_slice(&raw).map_err(|_| "policy")?;
    policy.check(&req.capability)?;
    let path = policy
        .receipts
        .join(format!("{}-{}.json", req.artifact, req.id));
    if req.operation == "execute" && !path.try_exists().map_err(|_| "receipt")? {
        let (as_of, observed, digest) = policy.probe.read().await?;
        policy.check(&req.capability)?;
        let r = Record {
            id: req.id.clone(),
            artifact: req.artifact.clone(),
            as_of,
            observed,
            digest,
        };
        let mut f = tempfile::NamedTempFile::new_in(&policy.receipts).map_err(|_| "write")?;
        f.write_all(&serde_json::to_vec(&r).map_err(|_| "encode")?)
            .map_err(|_| "write")?;
        f.as_file().sync_all().map_err(|_| "sync")?;
        f.persist_noclobber(&path).map_err(|_| "reserve")?;
    }
    let raw = file(&path, 4096)?;
    let r: Record = serde_json::from_slice(&raw).map_err(|_| "receipt")?;
    if r.id != req.id || r.artifact != req.artifact || r.as_of > now()? {
        return Err("wrong receipt");
    }
    println!(
        "{}",
        json!({"version":1,"id":r.id,"target":req.target,"artifact":r.artifact,"observed":r.observed,
        "receipt":format!("observation-{}-{}",r.as_of,hash(raw))})
    );
    Ok(())
}
