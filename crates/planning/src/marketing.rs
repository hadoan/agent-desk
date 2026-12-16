use crate::{
    Board,
    workflow::{Args, required},
};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use sha2::{Digest, Sha256};

const DAY: i64 = 86400;

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Post {
    pub id: String,
    pub title: String,
    pub copy: String,
    pub destination: String,
    pub evidence: String,
    pub live: String,
    pub receipt: String,
    pub status: PostStatus,
    pub fingerprint: String,
    pub revision: u32,
    pub expires: i64,
    pub qualified: Option<u32>,
    pub prepared_minutes: Option<u32>,
    pub review_minutes: Option<u32>,
    pub corrections: Option<u32>,
    pub submitted: Option<i64>,
    pub decided: Option<i64>,
    pub delivered: Option<i64>,
    pub history: Vec<Decision>,
    #[serde(default)]
    pub revisions: Vec<CopyRevision>,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct CopyRevision {
    pub revision: u32,
    pub copy: String,
    pub destination: String,
    pub live: String,
    pub expires: i64,
    pub fingerprint: String,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum PostStatus {
    Draft,
    Pending,
    Approved,
    Rejected,
    Changes,
    Delivered,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Decision {
    pub actor: String,
    pub at: i64,
    pub revision: u32,
    pub fingerprint: String,
    pub status: PostStatus,
}

fn metric(args: &Args, key: &str) -> Result<Option<u32>, String> {
    args.get(key)
        .filter(|v| !v.is_empty())
        .map(|v| v.parse::<u32>().map_err(|_| format!("invalid {key}")))
        .transpose()
}

impl Post {
    fn new(id: String, args: &Args) -> Result<Self, String> {
        Ok(Self {
            id,
            title: required(args, "title", 256)?.into(),
            copy: required(args, "copy", 16384)?.into(),
            destination: required(args, "destination", 512)?.into(),
            evidence: required(args, "evidence", 2048)?.into(),
            live: String::new(),
            receipt: String::new(),
            status: PostStatus::Draft,
            fingerprint: String::new(),
            revision: 1,
            expires: 0,
            qualified: None,
            prepared_minutes: None,
            review_minutes: None,
            corrections: None,
            submitted: None,
            decided: None,
            delivered: None,
            history: vec![],
            revisions: vec![],
        })
    }

    fn digest(&self, workspace: &str) -> String {
        let canonical = json!([
            "v1",
            "manual_handoff",
            workspace,
            self.id,
            self.revision,
            self.title,
            self.copy,
            self.destination,
            self.evidence,
            self.live,
            self.expires,
            "owner"
        ]);
        format!("{:x}", Sha256::digest(canonical.to_string().as_bytes()))
    }

    fn snapshot(&self) -> CopyRevision {
        CopyRevision {
            revision: self.revision,
            copy: self.copy.clone(),
            destination: self.destination.clone(),
            live: self.live.clone(),
            expires: self.expires,
            fingerprint: self.fingerprint.clone(),
        }
    }

    fn check(&self, workspace: &str, now: i64, args: &Args) -> Result<(), String> {
        if self.live.trim().is_empty()
            || self.expires <= now
            || self.fingerprint != self.digest(workspace)
            || required(args, "fingerprint", 64)? != self.fingerprint
        {
            return Err("unconfirmed release, stale revision or expired decision".into());
        }
        Ok(())
    }

    fn apply(
        &mut self,
        workspace: &str,
        action: &str,
        args: &Args,
        now: i64,
    ) -> Result<(), String> {
        use PostStatus::*;
        if self.status == Delivered {
            return Err("receipt already recorded".into());
        }
        match action {
            "post_confirm" | "post_edit" => {
                if self.revision >= 64 {
                    return Err("revision limit reached".into());
                }
                let previous = self.snapshot();
                if action == "post_confirm" {
                    self.live = required(args, "live", 2048)?.into();
                } else {
                    let copy = required(args, "copy", 16384)?.to_owned();
                    let destination = required(args, "destination", 512)?.to_owned();
                    self.copy = copy;
                    self.destination = destination;
                }
                self.revisions.push(previous);
                self.revision += 1;
                self.decided = None;
                if !self.live.is_empty() {
                    self.status = Pending;
                    self.submitted = Some(now);
                    self.expires = now.saturating_add(2 * DAY);
                    self.fingerprint = self.digest(workspace);
                }
            }
            "post_decide" if self.status == Pending => {
                self.check(workspace, now, args)?;
                self.status = match required(args, "decision", 16)? {
                    "approve" => Approved,
                    "reject" => Rejected,
                    "changes" => Changes,
                    _ => return Err("invalid review decision".into()),
                };
                self.decided = Some(now);
                self.history.push(Decision {
                    actor: "owner".into(),
                    at: now,
                    revision: self.revision,
                    fingerprint: self.fingerprint.clone(),
                    status: self.status.clone(),
                });
            }
            "post_receipt" if self.status == Approved => {
                self.check(workspace, now, args)?;
                let receipt = required(args, "receipt", 1024)?.to_owned();
                let metrics = (
                    metric(args, "qualified")?,
                    metric(args, "prepared_minutes")?,
                    metric(args, "review_minutes")?,
                    metric(args, "corrections")?,
                );
                (
                    self.qualified,
                    self.prepared_minutes,
                    self.review_minutes,
                    self.corrections,
                ) = metrics;
                self.receipt = receipt;
                self.status = Delivered;
                self.delivered = Some(now);
            }
            _ => return Err("unsupported post transition".into()),
        }
        Ok(())
    }
}

impl Board {
    /// A restored database may predate a manual delivery. Require fresh
    /// release evidence and a new explicit review before recording a receipt.
    pub fn freeze(&mut self) {
        for p in &mut self.posts {
            if matches!(p.status, PostStatus::Delivered | PostStatus::Draft) {
                continue;
            }
            p.revisions.push(p.snapshot());
            p.revision += 1;
            p.status = PostStatus::Draft;
            p.submitted = None;
            p.decided = None;
            p.expires = 0;
            p.live.clear();
            p.fingerprint.clear();
        }
    }

    pub(crate) fn apply_post(
        &mut self,
        action: &str,
        args: &Args,
        now: i64,
    ) -> Result<Value, String> {
        if self.workspace.is_empty() {
            return Err("missing workspace".into());
        }
        if action == "post_create" {
            if self.posts.len() >= 256 {
                return Err("outbox limit".into());
            }
            let id = format!("post-{}", self.posts.len() + 1);
            self.posts.push(Post::new(id.clone(), args)?);
            return Ok(json!({"id":id}));
        }
        if action == "post_report" {
            return Ok(
                json!({"previous":self.window(now.saturating_sub(14*DAY)),"current":self.window(now)}),
            );
        }
        let id = required(args, "id", 64)?;
        if action == "post_receipt"
            && self
                .posts
                .iter()
                .any(|p| Some(&p.receipt) == args.get("receipt"))
        {
            return Err("duplicate receipt".into());
        }
        let p = self
            .posts
            .iter_mut()
            .find(|p| p.id == id)
            .ok_or("post not found")?;
        if let Some(rev) = args.get("revision")
            && *rev != p.revision.to_string()
        {
            return Err("stale revision".into());
        }
        p.apply(&self.workspace, action, args, now)?;
        Ok(json!({"id":id,"status":p.status,"fingerprint":p.fingerprint}))
    }

    fn window(&self, end: i64) -> Value {
        let start = end.saturating_sub(14 * DAY);
        let entries = self
            .posts
            .iter()
            .filter(|p| p.delivered.is_some_and(|t| t > start && t <= end))
            .collect::<Vec<_>>();
        let sum = |f: fn(&Post) -> Option<u64>| {
            if entries.is_empty() {
                None
            } else {
                entries.iter().map(|p| f(p)).sum::<Option<u64>>()
            }
        };
        json!({
            "from_exclusive":start, "through":end, "deliveries":entries.len(),
            "qualified":sum(|p|p.qualified.map(u64::from)),
            "prepared_minutes":sum(|p|p.prepared_minutes.map(u64::from)),
            "review_minutes":sum(|p|p.review_minutes.map(u64::from)),
            "corrections":sum(|p|p.corrections.map(u64::from)),
            "approval_seconds":sum(|p|u64::try_from(p.decided?.checked_sub(p.submitted?)?).ok()),
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn exact_release_and_manual_receipt() {
        let mut b = Board {
            workspace: "test".into(),
            ..Board::default()
        };
        let mut a = [
            ("title", "Carrier announcement"),
            ("copy", "New dispatch view"),
            ("destination", "Website"),
            ("evidence", "Verified behavior, test 12"),
            ("id", "post-1"),
            ("live", "CTO confirmed release 12 to production"),
            ("decision", "approve"),
            ("receipt", "Receipt 004"),
            ("qualified", "3"),
        ]
        .into_iter()
        .map(|(k, v)| (k.into(), v.into()))
        .collect::<Args>();
        b.apply_post("post_create", &a, 1).unwrap();
        assert!(b.apply_post("post_decide", &a, 2).is_err());
        assert!(b.apply_post("post_receipt", &a, 3).is_err());
        b.apply_post("post_confirm", &a, 4).unwrap();
        for field in ["copy", "destination"] {
            a.insert("fingerprint".into(), b.posts[0].fingerprint.clone());
            assert!(b.apply_post("post_decide", &a, 4 + 2 * DAY + 100).is_err());
            b.apply_post("post_decide", &a, 5).unwrap();
            a.insert(field.into(), format!("Edited {field}"));
            b.apply_post("post_edit", &a, 5).unwrap();
            assert!(b.apply_post("post_receipt", &a, 5).is_err());
            assert!(b.apply_post("post_decide", &a, 5).is_err());
        }
        a.insert("fingerprint".into(), b.posts[0].fingerprint.clone());
        b.apply_post("post_decide", &a, 6).unwrap();
        let mut restored = b.clone();
        restored.freeze();
        assert!(restored.apply_post("post_receipt", &a, 7).is_err());
        restored.apply_post("post_confirm", &a, 8).unwrap();
        assert!(restored.apply_post("post_decide", &a, 9).is_err());
        assert_eq!(b.posts[0].revisions[1].copy, "New dispatch view");
        b.apply_post("post_receipt", &a, 7).unwrap();
        assert!(b.apply_post("post_receipt", &a, 7).is_err());
        let report = b.apply_post("post_report", &a, 8).unwrap();
        assert_eq!(report["current"]["qualified"], 3);
        assert!(report["previous"]["qualified"].is_null());
        assert!(report["current"]["corrections"].is_null());
    }
}
