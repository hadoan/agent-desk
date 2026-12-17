//! Single-use handoff for a long-running, trusted local release adapter.
//! Only the objective worker can authorize effects. This bridge never runs code.
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::{
    io::{Read, Write},
    path::Path,
};

#[derive(Deserialize, Serialize, PartialEq)]
#[serde(deny_unknown_fields)]
struct Request {
    version: u8,
    operation: String,
    id: String,
    capability: String,
    target: String,
    artifact: String,
}
#[derive(Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
struct Response {
    version: u8,
    id: String,
    target: String,
    artifact: String,
    observed: i64,
    receipt: String,
}
type Result<T> = std::result::Result<T, &'static str>;

fn read(path: &Path, limit: u64) -> Result<Vec<u8>> {
    if !path
        .symlink_metadata()
        .is_ok_and(|s| s.is_file() && s.len() <= limit)
    {
        return Err("missing or invalid file");
    }
    let mut bytes = Vec::new();
    std::fs::File::open(path)
        .map_err(|_| "open")?
        .take(limit + 1)
        .read_to_end(&mut bytes)
        .map_err(|_| "read")?;
    if bytes.len() > limit as usize {
        return Err("size");
    }
    Ok(bytes)
}
fn main() -> Result<()> {
    if std::env::args().nth(1).as_deref() != Some("--agentdesk-tool-v1") {
        return Err("protocol");
    }
    let mut req: Request =
        serde_json::from_reader(std::io::stdin().take(16384)).map_err(|_| "request")?;
    if req.version != 1
        || req.id.is_empty()
        || req.id.len() > 80
        || !req
            .id
            .bytes()
            .all(|c| c.is_ascii_alphanumeric() || c == b'-')
        || req.capability != "release"
        || !matches!(req.operation.as_str(), "execute" | "inspect")
    {
        return Err("scope");
    }
    let manifest = Path::new(&req.target);
    if !manifest.is_absolute()
        || (cfg!(windows) && req.target.starts_with(['\\', '/']))
        || manifest.file_name().and_then(|n| n.to_str()) != Some("manifest.json")
        || format!("{:x}", Sha256::digest(read(manifest, 32768)?)) != req.artifact
    {
        return Err("manifest mismatch");
    }
    let dir = manifest.parent().ok_or("directory")?;
    if !dir.symlink_metadata().is_ok_and(|m| m.is_dir())
        || dir.join("STOP").try_exists().unwrap_or(true)
    {
        return Err("stopped");
    }
    let job = dir.join("request.json");
    let result = dir.join("receipt.json");
    let execute = req.operation == "execute";
    req.operation = "execute".into();
    if execute && !job.try_exists().map_err(|_| "request path")? {
        if result.try_exists().unwrap_or(true) {
            return Err("stale receipt");
        }
        let mut f = tempfile::NamedTempFile::new_in(dir).map_err(|_| "temporary file")?;
        f.write_all(&serde_json::to_vec(&req).map_err(|_| "encoding")?)
            .map_err(|_| "request write")?;
        f.as_file().sync_all().map_err(|_| "request sync")?;
        f.persist_noclobber(&job).map_err(|_| "request reserved")?;
    }
    let previous: Request =
        serde_json::from_slice(&read(&job, 16384)?).map_err(|_| "invalid request")?;
    if previous != req {
        return Err("already reserved");
    }
    // An unfinished job has no evidence. The engine holds it until receipt inspection.
    let response: Response =
        serde_json::from_slice(&read(&result, 16384)?).map_err(|_| "receipt pending")?;
    if response.version != 1
        || response.id != req.id
        || response.target != req.target
        || response.artifact != req.artifact
        || response.receipt.is_empty()
        || !matches!(response.observed, 0 | 1)
    {
        return Err("wrong receipt");
    }
    println!(
        "{}",
        serde_json::to_string(&response).map_err(|_| "encoding")?
    );
    Ok(())
}
