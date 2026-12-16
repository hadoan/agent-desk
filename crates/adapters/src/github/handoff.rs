//! Offline GitHub evidence reconciliation. No network, credentials, command
//! execution or URL fetching. The only observations are manually attested or
//! supplied by a disposable fixture. Never infer absence from a failed lookup.
use super::{Outcome, segment, sha};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq)]
#[serde(deny_unknown_fields)]
pub struct Project {
    pub number: String,
    pub node: String,
}
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq)]
#[serde(deny_unknown_fields)]
pub struct Target {
    pub account: String,
    pub repository: String,
    pub repository_id: String,
    pub issue: String,
    pub branch: String,
    pub head: String,
    pub base_branch: String,
    pub base: String,
    pub project: Option<Project>,
}
#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Pull {
    pub url: String,
    pub head: String,
    pub base: String,
    pub open: bool,
    pub draft: bool,
}
#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Board {
    pub private: bool,
    pub editable: bool,
    pub linked: bool,
    /// All active items for this exact repository and issue.
    pub items: Vec<String>,
}
#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Observation {
    pub target: Target,
    pub complete: bool,
    pub may_write: bool,
    pub issue_open: bool,
    /// All matches on this repository and branch, including closed PRs.
    pub pulls: Vec<Pull>,
    pub board: Option<Board>,
}
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq, Copy)]
#[serde(rename_all = "snake_case")]
pub enum Action {
    Draft,
    LinkProject,
    AddIssue,
}
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq, Copy)]
#[serde(rename_all = "snake_case")]
pub enum Status {
    Check,
    Preview,
    Pending,
    Recorded,
    Escalate,
}
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Journal {
    pub target: Target,
    pub version: u32,
    pub status: Status,
    pub next: Option<Action>,
    pub pending: Option<Action>,
    pub reason: String,
    pub pull: String,
    pub linked: bool,
    pub item: String,
    pub checked_at: i64,
    pub expires: i64,
    pub fingerprint: String,
    #[serde(default)]
    pub restored: bool,
}
fn number(s: &str) -> bool {
    !s.starts_with('0')
        && s.len() <= 20
        && s.bytes().all(|b| b.is_ascii_digit())
        && s.parse::<u64>().is_ok_and(|n| n > 0)
}
fn node(s: &str) -> bool {
    s.len() <= 128
        && !s.is_empty()
        && s.bytes()
            .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'_' | b'-'))
}
impl Target {
    fn valid(&self) -> bool {
        let Some((owner, name)) = self.repository.split_once('/') else {
            return false;
        };
        segment(owner)
            && segment(name)
            && segment(&self.account)
            && segment(&self.base_branch)
            && number(&self.repository_id)
            && number(&self.issue)
            && self.branch == format!("desk/ticket-{}", self.issue)
            && sha(&self.head)
            && sha(&self.base)
            && self.head != self.base
            && self
                .project
                .as_ref()
                .is_none_or(|p| node(&p.node) && number(&p.number))
    }
}
impl Journal {
    pub fn new(target: Target) -> Outcome<Self> {
        if !target.valid() {
            return Err("invalid GitHub handoff target".into());
        }
        Ok(Self {
            target,
            version: 1,
            status: Status::Check,
            next: None,
            pending: None,
            reason: String::new(),
            pull: String::new(),
            linked: false,
            item: String::new(),
            checked_at: 0,
            expires: 0,
            fingerprint: String::new(),
            restored: false,
        })
    }

    fn key(&self, scope: &str) -> Outcome<String> {
        let bytes = serde_json::to_vec(&(
            "manual-handoff-v1",
            scope,
            &self.target,
            self.version,
            self.next,
            self.checked_at,
            self.expires,
            &self.pull,
            self.linked,
            &self.item,
        ))
        .map_err(|_| "invalid handoff")?;
        Ok(format!("{:x}", Sha256::digest(bytes)))
    }

    fn assess(&self, e: &Observation) -> Result<(), &'static str> {
        if !e.complete {
            return Err("incomplete_inventory");
        }
        if !e.may_write || !e.issue_open {
            return Err("access_or_issue_changed");
        }
        if self.target != e.target {
            return Err("target_changed");
        }
        match &e.pulls[..] {
            [] if self.pull.is_empty() => (),
            [p] if p.open
                && p.draft
                && p.head == self.target.head
                && p.base == self.target.base
                && (self.pull.is_empty() || p.url == self.pull)
                && p.url
                    .strip_prefix(&format!(
                        "https://github.com/{}/pull/",
                        self.target.repository
                    ))
                    .is_some_and(number) => {}
            _ => return Err("pull_conflict"),
        }
        match (&self.target.project, &e.board) {
            (None, None) => (),
            (Some(_), Some(b)) if b.private && b.editable && (!self.linked || b.linked) => {
                match &b.items[..] {
                    [] if self.item.is_empty() => (),
                    [id] if node(id) && (self.item.is_empty() || *id == self.item) => (),
                    _ => return Err("item_conflict"),
                }
            }
            _ => return Err("project_conflict"),
        }
        if self.pending.is_some_and(|action| match action {
            Action::Draft => e.pulls.is_empty(),
            Action::LinkProject => !e.board.as_ref().is_some_and(|b| b.linked),
            Action::AddIssue => e.board.as_ref().is_none_or(|b| b.items.is_empty()),
        }) {
            return Err("outcome_unknown");
        }
        Ok(())
    }

    /// The caller persists this result even on escalation. Never discard an
    /// outstanding action until positive evidence for that same action arrives.
    pub fn observe(&mut self, scope: &str, observation: &Observation, now: i64) -> Outcome<()> {
        self.version = self.version.checked_add(1).ok_or("revision limit")?;
        self.fingerprint.clear();
        self.checked_at = now;
        self.expires = 0;
        self.next = None;
        self.reason.clear();
        if let Err(reason) = self.assess(observation) {
            self.status = Status::Escalate;
            self.reason = reason.into();
            return Ok(());
        }
        self.pending = None;
        if let Some(p) = observation.pulls.first() {
            self.pull = p.url.clone()
        }
        if let Some(board) = &observation.board {
            self.linked = board.linked;
            if let Some(id) = board.items.first() {
                self.item = id.clone()
            }
        }
        self.next = if self.pull.is_empty() {
            Some(Action::Draft)
        } else if self.target.project.is_some() && !self.linked {
            Some(Action::LinkProject)
        } else if self.target.project.is_some() && self.item.is_empty() {
            Some(Action::AddIssue)
        } else {
            None
        };
        if self.next.is_none() {
            self.status = Status::Recorded;
        } else if self.restored {
            self.next = None;
            self.status = Status::Escalate;
            self.reason = "restored_history".into();
        } else {
            self.status = Status::Preview;
            self.expires = now.saturating_add(900);
            self.fingerprint = self.key(scope)?;
        }
        Ok(())
    }
    /// Reserve a single human follow-up. This method never sends anything.
    pub fn mark(&mut self, scope: &str, approved: &str, now: i64) -> Outcome<Action> {
        if self.status != Status::Preview
            || self.pending.is_some()
            || self.restored
            || now < self.checked_at
            || now >= self.expires
            || approved != self.fingerprint
            || approved != self.key(scope)?
        {
            return Err("expired or changed handoff".into());
        }
        let action = self.next.take().ok_or("missing action")?;
        self.pending = Some(action);
        self.status = Status::Pending;
        self.fingerprint.clear();
        self.expires = 0;
        self.version = self.version.checked_add(1).ok_or("revision limit")?;
        Ok(action)
    }
    pub fn freeze(&mut self) {
        self.restored = true;
        self.status = Status::Escalate;
        self.reason = "restored_history".into();
        self.fingerprint.clear();
        self.next = None;
        self.expires = 0;
        self.version = self.version.saturating_add(1);
    }
}
