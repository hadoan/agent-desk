//! Supervised text-only Codex CLI. The caller supplies a dedicated per-workspace
//! auth directory and a previously reviewed executable digest, never a command.
use crate::runtime::Draft;
use std::{path::Path, sync::atomic::AtomicBool};

/// Read once in the broker so the process deadline and its recovery lease agree.
pub fn draft_timeout() -> std::time::Duration {
    static DEADLINE: std::sync::OnceLock<std::time::Duration> = std::sync::OnceLock::new();
    *DEADLINE.get_or_init(|| {
        let value = std::env::var("AGENTDESK_CODEX_TIMEOUT_SECONDS").ok();
        std::time::Duration::from_secs(timeout_seconds(value.as_deref()))
    })
}

fn timeout_seconds(value: Option<&str>) -> u64 {
    value
        .and_then(|s| s.parse().ok())
        .filter(|s| (1..=3600).contains(s))
        .unwrap_or(85)
}

#[test]
fn configurable_draft_timeout_is_bounded() {
    assert_eq!(timeout_seconds(Some("240")), 240);
    for invalid in [None, Some("0"), Some("3601"), Some("unlimited")] {
        assert_eq!(timeout_seconds(invalid), 85);
    }
}

pub mod coding;
#[cfg(any(windows, test))]
mod profile;
#[cfg(windows)]
mod windows;

#[derive(Debug)]
pub struct Status {
    pub path: String,
    pub version: String,
    pub sha256: String,
    pub authenticated: bool,
}

pub fn valid_model(model: &str) -> bool {
    model.len() <= 64
        && model
            .as_bytes()
            .first()
            .is_some_and(u8::is_ascii_alphanumeric)
        && model
            .bytes()
            .all(|c| c.is_ascii_alphanumeric() || matches!(c, b'-' | b'_' | b'.'))
        && ![
            "sk-",
            "sk_",
            "rk-",
            "sess-",
            "ghp_",
            "github_pat_",
            "aiza",
            "xoxb-",
            "xoxp-",
            "eyj",
        ]
        .iter()
        .any(|prefix| {
            model
                .get(..prefix.len())
                .is_some_and(|s| s.eq_ignore_ascii_case(prefix))
        })
}

pub struct Codex {
    #[cfg(windows)]
    binary: windows::Binary,
    #[cfg(windows)]
    profile: profile::Profile,
    #[cfg(windows)]
    model: String,
}

#[cfg(windows)]
pub fn status(home: &Path) -> Result<Status, String> {
    let binary = windows::Binary::open()?;
    let profile = profile::Profile::new(home, windows::system()?)?;
    let version = profile.version(&binary.path)?;
    let authenticated = profile.authenticated(&binary.path)?;
    Ok(Status {
        path: binary.path.to_str().ok_or("invalid path")?.to_owned(),
        version,
        sha256: binary.sha256,
        authenticated,
    })
}

#[cfg(windows)]
fn checked(home: &Path, pin: &str) -> Result<(windows::Binary, profile::Profile), String> {
    if pin.len() != 64 || !pin.bytes().all(|b| b.is_ascii_hexdigit()) {
        return Err("invalid Codex settings".into());
    }
    let binary = windows::Binary::open()?;
    if binary.sha256 != pin {
        return Err("Codex executable changed".into());
    }
    let profile = profile::Profile::new(home, windows::system()?)?;
    profile.version(&binary.path)?;
    Ok((binary, profile))
}

#[cfg(windows)]
pub fn login(home: &Path, pin: &str) -> Result<(), String> {
    let (binary, profile) = checked(home, pin)?;
    if profile.authenticated(&binary.path)? {
        return Err("Codex already signed in".into());
    }
    windows::launch_login(binary, profile)
}

/// Hold the verified binary until the owner has fenced prior send approvals.
pub type Logout = Box<dyn FnOnce() -> Result<(), String> + Send>;

#[cfg(windows)]
pub fn prepare_logout(home: &Path, pin: &str) -> Result<Logout, String> {
    let (binary, profile) = checked(home, pin)?;
    Ok(Box::new(move || {
        let result = profile.logout(&binary.path);
        drop(binary);
        result
    }))
}

#[cfg(not(windows))]
pub fn prepare_logout(_: &Path, _: &str) -> Result<Logout, String> {
    Err("Codex Store package unavailable".into())
}

#[cfg(windows)]
impl Codex {
    pub fn prepare(home: &Path, pin: &str, model: &str) -> Result<Self, String> {
        if !valid_model(model) {
            return Err("invalid Codex settings".into());
        }
        let (binary, profile) = checked(home, pin)?;
        if !profile.authenticated(&binary.path)? {
            return Err("Codex login required".into());
        }
        Ok(Self {
            binary,
            profile,
            model: model.into(),
        })
    }

    pub fn draft(self, input: &str, cancel: &AtomicBool) -> Result<Draft, String> {
        self.profile
            .draft(&self.binary.path, &self.model, input, cancel)
    }
}

#[cfg(not(windows))]
pub fn login(_: &Path, _: &str) -> Result<(), String> {
    Err("Codex Store package unavailable".into())
}
#[cfg(not(windows))]
pub fn status(_: &Path) -> Result<Status, String> {
    Err("Codex Store package unavailable".into())
}
#[cfg(not(windows))]
impl Codex {
    pub fn prepare(_: &Path, _: &str, _: &str) -> Result<Self, String> {
        Err("Codex Store package unavailable".into())
    }
    pub fn draft(self, _: &str, _: &AtomicBool) -> Result<Draft, String> {
        Err("Codex Store package unavailable".into())
    }
}
