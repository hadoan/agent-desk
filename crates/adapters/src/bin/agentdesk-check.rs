//! Reference v1 bridge for replaying immutable JSON test assertions.
//! No commands, credentials, application code or network are needed.
use serde::Deserialize;
use serde_json::{Value, json};
use sha2::{Digest, Sha256};
use std::io::Read;
use std::path::Path;

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Request {
    version: u8,
    id: String,
    operation: String,
    capability: String,
    target: String,
    artifact: String,
}
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Check {
    actual: Value,
    expected: Value,
}

fn main() -> Result<(), &'static str> {
    if std::env::args().nth(1).as_deref() != Some("--agentdesk-tool-v1") {
        return Err("protocol required");
    }
    let req: Request =
        serde_json::from_reader(std::io::stdin().take(16384)).map_err(|_| "invalid request")?;
    let path = Path::new(&req.target);
    if req.version != 1
        || !matches!(req.operation.as_str(), "execute" | "inspect")
        || !matches!(req.capability.as_str(), "test" | "browser")
        || !path.is_absolute()
        || (cfg!(windows) && req.target.starts_with(['\\', '/']))
        || !path.symlink_metadata().is_ok_and(|m| m.is_file())
    {
        return Err("unsupported scope");
    }
    let mut bytes = Vec::new();
    std::fs::File::open(path)
        .map_err(|_| "missing evidence")?
        .take(1_048_577)
        .read_to_end(&mut bytes)
        .map_err(|_| "unreadable evidence")?;
    if bytes.len() > 1_048_576 || format!("{:x}", Sha256::digest(&bytes)) != req.artifact {
        return Err("evidence changed");
    }
    let checks: Vec<Check> = serde_json::from_slice(&bytes).map_err(|_| "invalid assertions")?;
    if checks.is_empty() {
        return Err("empty evidence");
    }
    let observed = checks
        .iter()
        .filter(|check| check.actual == check.expected)
        .count();
    println!(
        "{}",
        json!({"version":1,"id":req.id,"target":req.target,
        "artifact":req.artifact,"receipt":format!("checks-{}-{}",checks.len(),req.artifact),
        "observed":observed})
    );
    Ok(())
}
