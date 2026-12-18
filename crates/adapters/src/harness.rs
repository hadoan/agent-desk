//! Effect adapters for grants created by a local owner. The model selects
//! a name. Paths, tests, destinations and executables always come from policy.
use crate::{git, tools};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use sha2::{Digest, Sha256};
use std::path::PathBuf;
type Result<T> = std::result::Result<T, String>;

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case", deny_unknown_fields)]
pub enum Tool {
    Measure {
        path: PathBuf,
        pointer: String,
    },
    Inspect {
        repo: PathBuf,
        base: String,
        file: String,
        contains: String,
    },
    Patch {
        repo: PathBuf,
        parent: PathBuf,
        issue: u64,
        base: String,
        file: String,
        find: String,
        contains: String,
        #[serde(default)]
        commit_sha256: Option<String>,
    },
    Bridge {
        executable: PathBuf,
        sha256: String,
        capability: String,
        target: String,
        artifact: String,
    },
    /// One step in a signed-in embedded browser tab. The engine crate runs it.
    /// `write` is a one-use permission bound to the account, the destination
    /// and the digest of the reviewed text.
    Browser {
        profile: String,
        account: String,
        scope: String,
        expires: i64,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        destination: Option<String>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        field: Option<String>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        submit: Option<String>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        receipt: Option<String>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        content_sha256: Option<String>,
    },
}

#[derive(Debug)]
pub struct Evidence {
    pub baseline: Option<i64>,
    pub observed: i64,
    pub receipt: String,
}

fn sha(input: &str) -> String {
    format!("{:x}", Sha256::digest(input))
}
fn hash(s: &str) -> bool {
    s.len() == 64 && s.bytes().all(|b| b.is_ascii_hexdigit())
}
fn clean_id(s: &str) -> bool {
    !s.is_empty()
        && s.len() <= 160
        && s.bytes()
            .all(|b| b.is_ascii_alphanumeric() || b"-_.:/@".contains(&b))
}
fn blob(repo: &std::path::Path, base: &str, file: &str) -> Result<String> {
    git::check_root(repo)?;
    git::validate_path(file)?;
    if !matches!(base.len(), 40 | 64)
        || !base.bytes().all(|b| b.is_ascii_hexdigit())
        || git::raw(repo, &["rev-parse", "HEAD"])?.trim() != base
    {
        return Err("stale_target".into());
    }
    let entry = git::raw(repo, &["--literal-pathspecs", "ls-tree", base, "--", file])?;
    if !entry.starts_with("100644 blob ") {
        return Err("select tracked text".into());
    }
    git::raw(repo, &["show", &format!("{base}:{file}")])
}
fn measurement(path: &std::path::Path, pointer: &str) -> Result<Evidence> {
    use std::io::Read;
    if !path.is_absolute()
        || (cfg!(windows) && path.to_string_lossy().starts_with(['\\', '/']))
        || !path.symlink_metadata().is_ok_and(|m| m.is_file())
        || !pointer.starts_with('/')
    {
        return Err("choose local aggregate".into());
    }
    let mut raw = Vec::new();
    std::fs::File::open(path)
        .map_err(|_| "missing aggregate")?
        .take(65537)
        .read_to_end(&mut raw)
        .map_err(|_| "read")?;
    if raw.len() > 65536 {
        return Err("aggregate too large".into());
    }
    let data: Value = serde_json::from_slice(&raw).map_err(|_| "invalid aggregate")?;
    let observed = data
        .pointer(pointer)
        .and_then(Value::as_i64)
        .ok_or("integer metric missing")?;
    Ok(Evidence {
        observed,
        baseline: None,
        receipt: format!("{:x}", Sha256::digest(raw)),
    })
}

impl Tool {
    pub fn capability(&self) -> &str {
        match self {
            Self::Measure { .. } => "measure",
            Self::Inspect { .. } => "inspect",
            Self::Patch {
                commit_sha256: Some(_),
                ..
            } => "commit",
            Self::Patch { .. } => "experiment",
            Self::Bridge { capability, .. } => capability,
            Self::Browser { scope, .. } => match scope.as_str() {
                "read" => "browser_read",
                "interact" => "browser_interact",
                _ => "browser_write",
            },
        }
    }
    pub fn local_git(&self) -> bool {
        matches!(self, Self::Inspect { .. } | Self::Patch { .. })
    }
    pub fn external(&self) -> bool {
        matches!(
            self.capability(),
            "release" | "rollback" | "publish" | "pull_request" | "browser_write"
        )
    }
    pub fn hint(&self) -> Value {
        match self {
            Self::Patch {
                file,
                find,
                contains,
                ..
            } => json!({"file":file,"replace_this_once":find,"check_occurrences_of":contains}),
            Self::Inspect { file, contains, .. } => {
                json!({"file":file,"check_occurrences_of":contains})
            }
            _ => Value::Null,
        }
    }
    /// Return a binding for the repository identity or program bytes.
    pub fn pin(&self) -> Result<String> {
        match self {
            Self::Measure { path, pointer } => {
                measurement(path, pointer)?;
                Ok(sha(&path.to_string_lossy()))
            }
            Self::Inspect {
                repo,
                base,
                file,
                contains,
            } => {
                if contains.is_empty() {
                    return Err("empty check".into());
                }
                Ok(sha(&blob(repo, base, file)?))
            }
            Self::Patch {
                repo,
                parent,
                issue,
                base,
                file,
                find,
                contains,
                commit_sha256,
            } => {
                let (head, id) = git::target(repo, parent)?;
                if head != *base
                    || *issue == 0
                    || find.is_empty()
                    || contains.is_empty()
                    || commit_sha256.as_ref().is_some_and(|s| !hash(s))
                    || blob(repo, base, file)?.matches(find).count() != 1
                {
                    return Err("invalid experiment".into());
                }
                Ok(id)
            }
            Self::Bridge {
                executable,
                sha256,
                capability,
                target,
                artifact,
            } => {
                if !matches!(
                    capability.as_str(),
                    "test"
                        | "browser"
                        | "analytics"
                        | "research"
                        | "release"
                        | "rollback"
                        | "pull_request"
                        | "publish"
                ) || target.trim().is_empty()
                    || target.len() > 512
                    || target.chars().any(char::is_control)
                    || !hash(artifact)
                {
                    return Err("invalid adapter scope".into());
                }
                tools::Registration::trusted(executable, sha256)?;
                Ok(sha256.clone())
            }
            Self::Browser {
                profile,
                account,
                scope,
                expires,
                destination,
                field,
                submit,
                receipt,
                content_sha256,
            } => {
                let label = |v: &Option<String>| {
                    v.as_ref().is_some_and(|s| {
                        !s.trim().is_empty() && s.len() <= 120 && !s.chars().any(char::is_control)
                    })
                };
                let write = [destination, receipt].iter().all(|u| {
                    u.as_ref().is_some_and(|u| {
                        crate::browser::https(u).is_ok()
                            || u.starts_with("http://") && u.len() <= 2048
                    })
                }) && label(field)
                    && label(submit)
                    && content_sha256.as_ref().is_some_and(|s| hash(s));
                let none = destination.is_none()
                    && field.is_none()
                    && submit.is_none()
                    && receipt.is_none()
                    && content_sha256.is_none();
                if !clean_id(profile)
                    || account.trim().is_empty()
                    || account.len() > 160
                    || account.chars().any(char::is_control)
                    || *expires <= 0
                    || !match scope.as_str() {
                        "read" | "interact" => none,
                        "write" => write,
                        _ => false,
                    }
                {
                    return Err("invalid browser scope".into());
                }
                Ok(sha(&json!(self).to_string()))
            }
        }
    }
    pub fn available(&self) -> Result<()> {
        if let Self::Patch {
            repo,
            parent,
            issue,
            ..
        } = self
        {
            git::available(repo, parent, *issue)?
        }
        Ok(())
    }
    pub fn run(
        &self,
        pin: &str,
        id: &str,
        replacement: Option<&str>,
        inspect: bool,
        passes: impl Fn(i64) -> bool,
    ) -> Result<Evidence> {
        if self.pin()? != pin {
            return Err("tool changed".into());
        }
        match self {
            Self::Browser { .. } => Err("browser steps run in the engine".into()),
            Self::Measure { path, pointer } => measurement(path, pointer),
            Self::Inspect {
                repo,
                base,
                file,
                contains,
            } => {
                let text = blob(repo, base, file)?;
                Ok(Evidence {
                    baseline: None,
                    observed: text.matches(contains).count() as i64,
                    receipt: sha(&text),
                })
            }
            Self::Patch {
                repo,
                parent,
                issue,
                base,
                file,
                find,
                contains,
                commit_sha256,
            } => {
                let replacement = replacement.ok_or("missing change")?;
                let before = blob(repo, base, file)?;
                let candidate = before.replacen(find, replacement, 1);
                let hash = sha(&candidate);
                if candidate == before || commit_sha256.as_ref().is_some_and(|v| v != &hash) {
                    return Err("change not approved".into());
                }
                let ticket = if inspect {
                    git::Ticket::reopen(repo, parent, *issue, base)?
                } else {
                    self.available()?;
                    let t = git::Ticket::checkout(repo, parent, *issue, base)?;
                    t.replace_once(file, find, replacement)?;
                    t.stage_selected(file, "")?;
                    t
                };
                let (tree, head) = ticket.verify_change(file, &hash)?;
                let observed = candidate.matches(contains).count() as i64;
                let receipt = if commit_sha256.is_some() {
                    let head = match (head, inspect) {
                        (Some(head), _) => head,
                        (None, true) => return Err("commit uncertain".into()),
                        (None, false) => ticket.commit(&tree, passes(observed))?,
                    };
                    format!("desk/ticket-{issue} commit {head}")
                } else {
                    format!("desk/ticket-{issue} tree {tree}")
                };
                Ok(Evidence {
                    baseline: Some(before.matches(contains).count() as i64),
                    observed,
                    receipt,
                })
            }
            Self::Bridge {
                executable,
                sha256,
                capability,
                target,
                artifact,
            } => {
                // This is a trusted program, not a sandbox for model code.
                // Neither the prompt nor the provider response goes on stdin.
                let mode = if inspect { "inspect" } else { "execute" };
                let body = json!({"version":1,"id":id,"operation":mode,"capability":capability,"target":target,"artifact":artifact});
                let raw =
                    tools::Registration::trusted(executable, sha256)?.harness(body.to_string())?;
                #[derive(Deserialize)]
                #[serde(deny_unknown_fields)]
                struct Response {
                    version: u8,
                    id: String,
                    target: String,
                    artifact: String,
                    receipt: String,
                    observed: i64,
                }
                let r: Response = serde_json::from_str(&raw).map_err(|_| "invalid receipt")?;
                if r.version != 1
                    || r.id != id
                    || &r.target != target
                    || &r.artifact != artifact
                    || !clean_id(&r.receipt)
                {
                    return Err("unconfirmed receipt".into());
                }
                Ok(Evidence {
                    baseline: None,
                    observed: r.observed,
                    receipt: r.receipt,
                })
            }
        }
    }
}
