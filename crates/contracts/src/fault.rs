//! Only fixed, reviewed text crosses the process boundary. Never echo an
//! adapter's diagnostics, a parser fragment or the submitted field values.
use serde::{Deserialize, Serialize};
use ts_rs::TS;
use uuid::Uuid;

macro_rules! faults {
    ($($name:ident => $text:literal,)*) => {
        #[derive(Clone, Copy, Debug, Eq, PartialEq, Serialize, Deserialize)]
        #[serde(rename_all = "snake_case")]
        pub enum FaultCode { $($name,)* }

        impl FaultCode {
            pub const ALL: &[Self] = &[$(Self::$name,)*];
            pub const fn message(self) -> &'static str {
                match self { $(Self::$name => $text,)* }
            }
        }
    };
}

faults! {
    InvalidFields => "Check the required fields and remove unexpected or duplicate fields.",
    InvalidBody => "Expected a bounded JSON object with distinct string fields.",
    InvalidWorkspace => "Select a valid workspace.",
    UnknownAction => "This action is not supported on this connection.",
    NotFound => "The requested record was not found. Refresh the workspace.",
    Denied => "Access denied. Check the current permissions and membership.",
    InvalidCredential => "The credential was rejected or is unavailable.",
    BrowserDisabled => "Browser access is disabled.",
    UseGet => "Use GET for the health check.",
    Busy => "The service is busy. Try again later.",
    ClaimRequired => "Claim the task before continuing.",
    LeaseBusy => "An active lease already exists.",
    StaleLease => "This lease has expired or been revoked.",
    RefreshRequired => "The record changed. Refresh and review it again.",
    Conflict => "This request conflicts with an existing record or reservation.",
    ApprovalRequired => "Review the current content and confirm the exact action.",
    LimitExceeded => "The request exceeds a configured size or capacity limit.",
    BudgetExceeded => "The budget cannot accommodate this run. Check limits and reservations.",
    Paused => "The workspace is paused.",
    Offline => "Service offline or unreachable. Check state before retrying.",
    Storage => "Cannot read or save local data. Check the data directory.",
    InvalidResponse => "Unexpected response. Inspect the current state before retrying.",
    HostMismatch => "The active host did not confirm CLI compatibility. Check agentdesk host and inspect state before retrying. Quit the old desktop or stop the old worker, then use matching builds.",
    DesktopUnavailable => "Open the matching Windows desktop with the same data directory before using desktop controls.",
    WorkerRequired => "Start agentdesk worker start in a second terminal for this workspace, or open the matching desktop before sending.",
    Reconcile => "The outcome is uncertain. Check existing evidence before retrying.",
    ShortcutConflict => "Shortcut already in use",
    InvalidBackup => "The backup does not match this workspace or its reviewed data.",
    MissingProfile => "No local MCP profile. See docs/mcp.md",
    InvalidCertificate => "Check the pinned team certificate and device enrollment.",
    InvalidPublisher => "Publisher verification failed. Check the archive, manifest and independently trusted public key.",
    CodexUnavailable => "Check the Codex installation and ChatGPT sign-in in AI Providers, then reconnect this agent.",
    RuntimeBusy => "Cancel active work and disable this agent's schedules before switching runtimes.",
    BrowserEngineMissing => "The embedded browser engine is missing or its pinned digest changed. Manual Handoffs and other features still work.",
    BrowserHostRequired => "Open the desktop or start agentdesk worker start before using a browser session.",
    BrowserProfileBusy => "This browser profile is open in another Agent Desk process.",
    BrowserNotOpen => "Open this browser profile first.",
    BrowserControlChanged => "Control of this tab changed. Check the browser panel before continuing.",
    BrowserDestination => "That destination is not approved for this browser profile.",
    BrowserIdentity => "The signed-in account could not be verified. Sign in again in the browser panel.",
    HandbookInvalid => "The workspace handbook cannot be used. Keep AGENTS.md as plain text of at most 8 KiB with no credentials.",
    RepositoryInvalid => "The source repository cannot be used. Select the root of a local Git repository. Commit its AGENTS.md and CLAUDE.md files and keep them free of credentials.",
    ActionFailed => "The action failed. Check its prerequisites and current state.",
}

#[derive(Clone, Debug, Eq, PartialEq, Serialize, TS)]
pub struct Fault {
    #[ts(type = "1")]
    pub version: u8,
    #[ts(type = "FaultCode")]
    pub code: FaultCode,
    pub message: String,
    pub correlation: String,
}
impl Fault {
    pub fn new(code: FaultCode) -> Self {
        Self {
            version: 1,
            code,
            message: code.message().into(),
            correlation: Uuid::new_v4().to_string(),
        }
    }
    pub fn bindings() -> String {
        let messages = serde_json::to_string(
            &FaultCode::ALL
                .iter()
                .map(|code| {
                    (
                        serde_json::to_value(code)
                            .unwrap()
                            .as_str()
                            .unwrap()
                            .to_owned(),
                        code.message(),
                    )
                })
                .collect::<std::collections::BTreeMap<_, _>>(),
        )
        .unwrap();
        let codes = serde_json::to_string(FaultCode::ALL).expect("unit variants");
        format!(
            "export const faultCodes = {codes} as const;\nexport const faultMessages = {messages} as const;\nexport type FaultCode = typeof faultCodes[number];\nexport {}\n",
            Self::decl()
        )
    }
}
impl<'de> Deserialize<'de> for Fault {
    fn deserialize<D: serde::Deserializer<'de>>(d: D) -> Result<Self, D::Error> {
        #[derive(Deserialize)]
        #[serde(deny_unknown_fields)]
        struct Wire {
            version: u8,
            code: FaultCode,
            message: String,
            correlation: String,
        }
        let w = Wire::deserialize(d)?;
        if w.version != 1
            || w.message != w.code.message()
            || !Uuid::parse_str(&w.correlation).is_ok_and(|id| {
                id.get_version_num() == 4
                    && id.get_variant() == uuid::Variant::RFC4122
                    && id.to_string() == w.correlation
            })
        {
            return Err(serde::de::Error::custom("invalid fault"));
        }
        Ok(Self {
            version: w.version,
            code: w.code,
            message: w.message,
            correlation: w.correlation,
        })
    }
}
impl std::fmt::Display for Fault {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(&self.message)
    }
}
impl std::error::Error for Fault {}

impl From<String> for Fault {
    fn from(reason: String) -> Self {
        Self::from(reason.as_str())
    }
}
impl From<&str> for Fault {
    fn from(reason: &str) -> Self {
        use FaultCode::*;
        // Compatibility boundary for internal domain and adapter errors.
        // Match only known reasons. Never include the untrusted input.
        Self::new(match reason {
            "unknown action"
            | "unsupported CLI action"
            | "unsupported broker operation"
            | "Unsupported team operation" => UnknownAction,
            "select a valid workspace" | "workspace required" | "invalid workspace" => {
                InvalidWorkspace
            }
            "workspace not found"
            | "unknown workspace"
            | "unknown task"
            | "unknown note"
            | "unknown run"
            | "unknown schedule"
            | "unknown message"
            | "unknown reservation" => NotFound,
            "expected distinct JSON string fields" | "stdin unavailable" => InvalidBody,
            "workspace paused or approval restricted"
            | "permission denied"
            | "Team permission denied"
            | "unauthorized"
            | "owner required"
            | "membership revoked"
            | "inactive or unknown member"
            | "run permission denied"
            | "review denied"
            | "delivery receipt denied"
            | "MCP echo denied"
            | "broker identity rejected"
            | "only a local owner may request a run" => Denied,
            "Team credential rejected"
            | "credential detected in skill export"
            | "credential detected in Codex input"
            | "device credential unavailable"
            | "invalid bearer credential" => InvalidCredential,
            "invalid publisher proof" => InvalidPublisher,
            "browser engine missing"
            | "browser engine changed"
            | "browser engine unavailable"
            | "browser engine unreadable"
            | "the embedded browser requires Windows" => BrowserEngineMissing,
            "browser host required" => BrowserHostRequired,
            "browser profile in use" => BrowserProfileBusy,
            "browser not open" | "engine connection lost" => BrowserNotOpen,
            "browser control changed" | "stale element" => BrowserControlChanged,
            "destination not approved" => BrowserDestination,
            "browser identity unverified" => BrowserIdentity,
            "workspace handbook unusable" => HandbookInvalid,
            "workspace repository unusable" => RepositoryInvalid,
            "workspace paused" => Paused,
            "Shortcut already in use" => ShortcutConflict,
            "claim task first" | "not claimant" => ClaimRequired,
            "expired lease" | "stale attempt" => StaleLease,
            "Team busy. Try again later." | "worker already running" => Busy,
            "archive changed after verification"
            | "stale or invalid review"
            | "stale version"
            | "stale draft"
            | "stale workflow"
            | "refresh access policy"
            | "refresh handoff evidence"
            | "stale authorization"
            | "context changed, preview again"
            | "activity changed, refresh before continuing"
            | "reviewed revision changed"
            | "source changed, import and review again"
            | "note changed, refresh before editing"
            | "Team conflict. Refresh shared state." => RefreshRequired,
            "approval required"
            | "review skill first"
            | "confirm workspace slug"
            | "confirm approval mode"
            | "expired or unconfirmed"
            | "stale or unconfirmed grant"
            | "stale or unconfirmed MCP invocation"
            | "expired or changed Git approval, preview again" => ApprovalRequired,
            "already exists"
            | "already assigned"
            | "request key conflict"
            | "reservation key conflict"
            | "already restricted"
            | "ticket already reserved"
            | "issue already reserved" => Conflict,
            "request too large"
            | "broker frame limit exceeded"
            | "context exceeds limit"
            | "package too large"
            | "skill too large"
            | "too many files" => LimitExceeded,
            "codex unavailable" => CodexUnavailable,
            "runtime in use" => RuntimeBusy,
            "unknown provider cost cannot satisfy a hard budget"
            | "monthly limit reached"
            | "spend limit reached or upper bound breached"
            | "paused, expired or unpriced call under a budget" => BudgetExceeded,
            "broker unavailable"
            | "broker connection refused"
            | "Team offline or timed out. Refresh shared state before retrying." => Offline,
            "broker timeout, inspect state before retrying"
            | "reconcile"
            | "needs_reconciliation" => Reconcile,
            "storage or format error" | "no data directory" | "absolute data root required" => {
                Storage
            }
            "backup mismatch"
            | "backup package metadata mismatch"
            | "backup snapshot mismatch"
            | "board workspace mismatch" => InvalidBackup,
            "invalid broker frame"
            | "invalid broker header"
            | "broker reply mismatch"
            | "Invalid team response" => InvalidResponse,
            "duplicate field"
            | "invalid skill list"
            | "expected FIELD=VALUE"
            | "unsupported command fields"
            | "Invalid team fields" => InvalidFields,
            "No local MCP profile. See docs/mcp.md" => MissingProfile,
            "invalid team certificate"
            | "Invalid pinned team certificate"
            | "missing team certificate" => InvalidCertificate,
            s if s.starts_with("missing ")
                || s.starts_with("Missing team field ")
                || s.starts_with("invalid ") =>
            {
                InvalidFields
            }
            _ => ActionFailed,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn stable_codes_reject_untrusted_diagnostics() {
        for code in FaultCode::ALL {
            let value = Fault::new(*code);
            let wire = serde_json::to_value(&value).unwrap();
            assert_eq!(
                serde_json::from_value::<Fault>(wire.clone()).unwrap(),
                value
            );
            for (key, bad) in [
                ("version", serde_json::json!(2)),
                ("message", "private detail".into()),
                ("correlation", "bad".into()),
                ("code", "arbitrary".into()),
            ] {
                let mut changed = wire.clone();
                changed[key] = bad;
                assert!(serde_json::from_value::<Fault>(changed).is_err());
            }
        }
        assert_eq!(
            Fault::from("stale version").code,
            FaultCode::RefreshRequired
        );
        assert_eq!(Fault::from("permission denied").code, FaultCode::Denied);
        assert!(
            !serde_json::to_string(&Fault::from("unexpected secret"))
                .unwrap()
                .contains("secret")
        );
    }
}
