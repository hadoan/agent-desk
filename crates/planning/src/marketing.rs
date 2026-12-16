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
    #[serde(default)]
    pub measurements: Vec<MeasurementChange>,
    pub history: Vec<Decision>,
    #[serde(default)]
    pub revisions: Vec<CopyRevision>,
    /// Absent on local owner attestations, including older workspaces.
    #[serde(default)]
    pub team: Option<ReleaseRecord>,
}
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct MeasurementChange {
    pub actor: String,
    pub at: i64,
    pub previous: Value,
}

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub struct ReleaseRecord {
    pub submitted_by: String,
    pub submitted_at: i64,
    pub confirmed_by: String,
    pub confirmed_at: Option<i64>,
    pub edited_by: String,
    pub recorded_by: String,
    pub withdrawn: bool,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct CopyRevision {
    pub revision: u32,
    pub copy: String,
    pub destination: String,
    pub live: String,
    pub expires: i64,
    pub fingerprint: String,
    #[serde(default)]
    pub team: Option<ReleaseRecord>,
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
            measurements: vec![],
            history: vec![],
            revisions: vec![],
            team: None,
        })
    }

    fn digest(&self, workspace: &str) -> String {
        let scope = match &self.team {
            Some(team) => json!([
                "team-marketing",
                team.submitted_by,
                team.submitted_at,
                team.confirmed_by,
                team.confirmed_at,
                team.edited_by
            ]),
            None => json!("owner"),
        };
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
            scope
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
            team: self.team.clone(),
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
        action: contracts::Action,
        args: &Args,
        now: i64,
        actor: &str,
    ) -> Result<(), String> {
        use PostStatus::*;
        if self.team.is_some() != (actor != "owner") {
            return Err("permission denied".into());
        }
        if let Some(team) = &self.team {
            if team.withdrawn
                || team.submitted_by == actor
                || (action != contracts::Action::PostConfirm
                    && (team.confirmed_by.is_empty() || team.confirmed_by == actor))
            {
                return Err("independent release confirmation required".into());
            }
            if matches!(
                action,
                contracts::Action::PostEdit | contracts::Action::PostConfirm
            ) && required(args, "revision", 10)? != self.revision.to_string()
            {
                return Err("stale revision".into());
            }
            if action == contracts::Action::PostDecide && team.edited_by.is_empty() {
                return Err("marketing must prepare the final copy".into());
            }
            if action == contracts::Action::PostReceipt
                && !self.history.last().is_some_and(|d| {
                    d.actor == actor && d.revision == self.revision && d.status == Approved
                })
            {
                return Err("receipt requires the approving reviewer".into());
            }
        }
        if action == contracts::Action::PostMetrics {
            if actor != "owner"
                || self.team.is_some()
                || self.status != Delivered
                || self.receipt.is_empty()
                || self.delivered.is_none_or(|t| t > now)
                || self.measurements.len() >= 64
                || required(args, "fingerprint", 64)? != self.fingerprint
                || self.digest(workspace) != self.fingerprint
                || required(args, "measurement_version", 4)? != self.measurements.len().to_string()
            {
                return Err("unavailable or stale delivery measurements".into());
            }
            let update = |key: &str, current| {
                if args.contains_key(key) {
                    metric(args, key)
                } else {
                    Ok(current)
                }
            };
            let next = (
                update("qualified", self.qualified)?,
                update("prepared_minutes", self.prepared_minutes)?,
                update("review_minutes", self.review_minutes)?,
                update("corrections", self.corrections)?,
            );
            if next
                == (
                    self.qualified,
                    self.prepared_minutes,
                    self.review_minutes,
                    self.corrections,
                )
            {
                return Err("measurements unchanged".into());
            }
            self.measurements.push(MeasurementChange{
                actor:actor.into(),at:now,
                previous:json!({"qualified":self.qualified,"prepared_minutes":self.prepared_minutes,
                    "review_minutes":self.review_minutes,"corrections":self.corrections})
            });
            (
                self.qualified,
                self.prepared_minutes,
                self.review_minutes,
                self.corrections,
            ) = next;
            return Ok(());
        }
        if self.status == Delivered {
            return Err("receipt already recorded".into());
        }
        match action {
            contracts::Action::PostConfirm | contracts::Action::PostEdit => {
                if self.revision >= 64 {
                    return Err("revision limit reached".into());
                }
                let previous = self.snapshot();
                if action == contracts::Action::PostConfirm {
                    self.live = required(args, "live", 2048)?.into();
                    if let Some(team) = &mut self.team {
                        team.confirmed_by = actor.into();
                        team.confirmed_at = Some(now);
                        team.edited_by.clear();
                    }
                } else {
                    let copy = required(args, "copy", 16384)?.to_owned();
                    let destination = required(args, "destination", 512)?.to_owned();
                    self.copy = copy;
                    self.destination = destination;
                    if let Some(team) = &mut self.team {
                        team.edited_by = actor.into();
                    }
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
            contracts::Action::PostDecide if self.status == Pending => {
                self.check(workspace, now, args)?;
                self.status = match required(args, "decision", 16)? {
                    "approve" => Approved,
                    "reject" => Rejected,
                    "changes" => Changes,
                    _ => return Err("invalid review decision".into()),
                };
                self.decided = Some(now);
                self.history.push(Decision {
                    actor: actor.into(),
                    at: now,
                    revision: self.revision,
                    fingerprint: self.fingerprint.clone(),
                    status: self.status.clone(),
                });
            }
            contracts::Action::PostReceipt if self.status == Approved => {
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
                if let Some(team) = &mut self.team {
                    team.recorded_by = actor.into();
                }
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
        self.invalidate(None);
    }

    /// Losing a grant also retires undelivered decisions made under it.
    /// A withdrawn evidence source requires a fresh developer submission.
    pub fn revoke(&mut self, actor: &str) {
        self.invalidate(Some(actor));
    }

    fn invalidate(&mut self, actor: Option<&str>) {
        for p in &mut self.posts {
            if p.status == PostStatus::Delivered {
                continue;
            }
            if let Some(id) = actor {
                let Some(team) = &p.team else { continue };
                if team.withdrawn
                    || (team.submitted_by != id
                        && team.confirmed_by != id
                        && team.edited_by != id
                        && !p
                            .history
                            .last()
                            .is_some_and(|d| d.revision == p.revision && d.actor == id))
                {
                    continue;
                }
            } else if p.status == PostStatus::Draft && p.team.as_ref().is_none_or(|t| t.withdrawn) {
                continue;
            }
            p.revisions.push(p.snapshot());
            if let Some(team) = &mut p.team {
                team.withdrawn = actor.is_none() || actor == Some(team.submitted_by.as_str());
                team.confirmed_by.clear();
                team.confirmed_at = None;
                team.edited_by.clear();
            }
            p.revision += 1;
            p.status = PostStatus::Draft;
            p.submitted = None;
            p.decided = None;
            p.expires = 0;
            p.live.clear();
            p.fingerprint.clear();
        }
    }

    /// Exclude local posts, historical payloads, delivery records and metrics.
    pub fn post_list(&self) -> Value {
        let pending = self.posts.iter().filter(|p| {
            p.team.as_ref().is_some_and(|t| !t.withdrawn) && p.status != PostStatus::Delivered
        });
        Value::Array(
            pending
                .map(|p| {
                    json!({
                        "id": p.id,
                        "title": p.title,
                        "copy": p.copy,
                        "destination": p.destination,
                        "evidence": p.evidence,
                        "live": p.live,
                        "revision": p.revision,
                        "status": p.status,
                        "fingerprint": p.fingerprint,
                        "expires": p.expires,
                        "team": p.team
                    })
                })
                .collect(),
        )
    }

    pub(crate) fn apply_post(
        &mut self,
        action: contracts::Action,
        args: &Args,
        now: i64,
    ) -> Result<Value, String> {
        self.post_as(action, args, now, "owner")
    }

    pub(crate) fn post_as(
        &mut self,
        action: contracts::Action,
        args: &Args,
        now: i64,
        actor: &str,
    ) -> Result<Value, String> {
        if self.workspace.is_empty() {
            return Err("missing workspace".into());
        }
        if action == contracts::Action::PostList {
            return Ok(self.post_list());
        }
        if action == contracts::Action::PostCreate {
            if self.posts.len() >= 256 {
                return Err("outbox limit".into());
            }
            let id = format!("post-{}", self.posts.len() + 1);
            let mut post = Post::new(id.clone(), args)?;
            if actor != "owner" {
                post.team = Some(ReleaseRecord {
                    submitted_by: actor.into(),
                    submitted_at: now,
                    ..ReleaseRecord::default()
                });
            }
            self.posts.push(post);
            return Ok(json!({"id":id}));
        }
        if action == contracts::Action::PostReport && actor == "owner" {
            return Ok(self.pilot(now));
        }
        let id = required(args, "id", 64)?;
        if action == contracts::Action::PostReceipt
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
        p.apply(&self.workspace, action, args, now, actor)?;
        Ok(json!({"id":id,"status":p.status,"revision":p.revision,"fingerprint":p.fingerprint}))
    }

    pub fn pilot(&self, now: i64) -> Value {
        let previous = self.window(now.saturating_sub(14 * DAY));
        let current = self.window(now);
        let mut delta = json!({});
        let mut mean_delta = json!({});
        for key in [
            "qualified",
            "prepared_minutes",
            "review_minutes",
            "corrections",
            "approval_seconds",
        ] {
            delta[key] = json!(
                current[key]
                    .as_i64()
                    .zip(previous[key].as_i64())
                    .map(|(new, old)| new - old)
            );
            mean_delta[key] = json!(
                current["mean"][key]
                    .as_f64()
                    .zip(previous["mean"][key].as_f64())
                    .map(|(new, old)| new - old)
            );
        }
        json!({"previous":previous,"current":current,"delta":delta,"mean_delta":mean_delta})
    }

    fn window(&self, end: i64) -> Value {
        let start = end.saturating_sub(14 * DAY);
        let entries = self
            .posts
            .iter()
            .filter(|p| {
                p.status == PostStatus::Delivered
                    && !p.receipt.is_empty()
                    && p.delivered.is_some_and(|t| t > start && t <= end)
            })
            .collect::<Vec<_>>();
        let mut result = json!({"from_exclusive":start, "through":end, "deliveries":entries.len(),
            "ids":entries.iter().map(|p|&p.id).collect::<Vec<_>>(),
            "coverage":{},"mean":{}});
        let mut measure = |key: &str, read: fn(&Post) -> Option<u64>| {
            let values = entries.iter().filter_map(|p| read(p)).collect::<Vec<_>>();
            let complete = !entries.is_empty() && entries.len() == values.len();
            let total = complete.then(|| values.iter().sum::<u64>());
            result[key] = json!(total);
            result["coverage"][key] = json!(values.len());
            result["mean"][key] = json!(total.map(|sum| sum as f64 / entries.len() as f64));
        };
        measure("qualified", |p| p.qualified.map(u64::from));
        measure("prepared_minutes", |p| p.prepared_minutes.map(u64::from));
        measure("review_minutes", |p| p.review_minutes.map(u64::from));
        measure("corrections", |p| p.corrections.map(u64::from));
        measure("approval_seconds", |p| {
            let delay = p.decided?.checked_sub(p.submitted?)?;
            (0..2 * DAY).contains(&delay).then_some(delay as u64)
        });
        result
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn team_decisions_remain_bound_to_live_work_and_authority() {
        let members = crate::template("existing").unwrap().agents;
        let mut board = Board {
            workspace: "review".into(),
            ..Board::default()
        };
        let mut args = [
            ("id", "post-1"),
            ("title", "Support article"),
            ("copy", "Filter by carrier."),
            ("destination", "Help center"),
            ("evidence", "Demo check passed"),
            ("live", "Live in demo 42"),
            ("actor", "owner"),
            ("revision", "1"),
            ("decision", "approve"),
            ("receipt", "Simulation 1"),
        ]
        .into_iter()
        .map(|(k, v)| (k.into(), v.into()))
        .collect::<Args>();
        assert!(
            board
                .apply_as(
                    contracts::Action::PostCreate,
                    &args,
                    &members,
                    1,
                    "marketing"
                )
                .is_err()
        );
        board
            .apply_as(contracts::Action::PostCreate, &args, &members, 1, "dev-1")
            .unwrap();
        assert!(
            board
                .apply(contracts::Action::PostConfirm, &args, &members, 2)
                .is_err()
        );
        assert!(
            board
                .apply_as(contracts::Action::PostConfirm, &args, &members, 2, "dev-1")
                .is_err()
        );
        board
            .apply_as(contracts::Action::PostConfirm, &args, &members, 2, "cto")
            .unwrap();
        assert!(
            board
                .apply_as(contracts::Action::PostEdit, &args, &members, 3, "cmo")
                .is_err()
        );
        args.insert("revision".into(), "2".into());
        assert!(
            board
                .apply_as(contracts::Action::PostEdit, &args, &members, 3, "cto")
                .is_err()
        );
        board
            .apply_as(contracts::Action::PostEdit, &args, &members, 3, "cmo")
            .unwrap();
        args.insert("revision".into(), "3".into());
        args.insert("fingerprint".into(), board.posts[0].fingerprint.clone());
        assert!(
            board
                .apply(contracts::Action::PostDecide, &args, &members, 4)
                .is_err()
        );
        board
            .apply_as(contracts::Action::PostDecide, &args, &members, 4, "cmo")
            .unwrap();
        assert!(
            board
                .apply_as(contracts::Action::PostReceipt, &args, &members, 5, "ceo")
                .is_err()
        );
        let mut restored: Board =
            serde_json::from_slice(&serde_json::to_vec(&board).unwrap()).unwrap();
        restored.freeze();
        assert_eq!(restored.post_list(), json!([]));
        board.revoke("cmo");
        assert!(
            board
                .apply_as(contracts::Action::PostReceipt, &args, &members, 6, "cmo")
                .is_err()
        );
        assert_eq!(board.posts[0].status, PostStatus::Draft);
        assert!(board.posts[0].fingerprint.is_empty());
        board.revoke("dev-1");
        assert_eq!(board.post_list(), json!([]));
    }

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
        b.apply_post(contracts::Action::PostCreate, &a, 1).unwrap();
        assert!(b.apply_post(contracts::Action::PostDecide, &a, 2).is_err());
        assert!(b.apply_post(contracts::Action::PostReceipt, &a, 3).is_err());
        b.apply_post(contracts::Action::PostConfirm, &a, 4).unwrap();
        for field in ["copy", "destination"] {
            a.insert("fingerprint".into(), b.posts[0].fingerprint.clone());
            assert!(
                b.apply_post(contracts::Action::PostDecide, &a, 4 + 2 * DAY + 100)
                    .is_err()
            );
            b.apply_post(contracts::Action::PostDecide, &a, 5).unwrap();
            a.insert(field.into(), format!("Edited {field}"));
            b.apply_post(contracts::Action::PostEdit, &a, 5).unwrap();
            assert!(b.apply_post(contracts::Action::PostReceipt, &a, 5).is_err());
            assert!(b.apply_post(contracts::Action::PostDecide, &a, 5).is_err());
        }
        a.insert("fingerprint".into(), b.posts[0].fingerprint.clone());
        b.apply_post(contracts::Action::PostDecide, &a, 6).unwrap();
        let mut restored = b.clone();
        restored.freeze();
        assert!(
            restored
                .apply_post(contracts::Action::PostReceipt, &a, 7)
                .is_err()
        );
        restored
            .apply_post(contracts::Action::PostConfirm, &a, 8)
            .unwrap();
        assert!(
            restored
                .apply_post(contracts::Action::PostDecide, &a, 9)
                .is_err()
        );
        assert_eq!(b.posts[0].revisions[1].copy, "New dispatch view");
        b.apply_post(contracts::Action::PostReceipt, &a, 7).unwrap();
        assert!(b.apply_post(contracts::Action::PostReceipt, &a, 7).is_err());
        let report = b.apply_post(contracts::Action::PostReport, &a, 8).unwrap();
        assert_eq!(report["current"]["qualified"], 3);
        assert!(report["previous"]["qualified"].is_null());
        assert!(report["current"]["corrections"].is_null());
    }
}
