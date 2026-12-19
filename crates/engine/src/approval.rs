//! Workspace approval mode for the run loop. A run keeps the authority it
//! was started with, capped by the current mode, so relaxing the mode never
//! reaches back to earlier runs. Publication, external writes, trust
//! decisions and workflow gates never pass through this module.
use super::*;
use contracts::responses::ApprovalMode::{self, Auto, Manual, Plan};
use store::{RunRead, RunVersion};

/// Recorded as the reviewer of an automatic approval. Not a valid member id.
pub(crate) const REVIEWER: &str = "mode:auto";

impl Company {
    // Only a run the owner starts by hand is stamped. Scheduled, selection
    // and objective runs keep every manual step.
    pub(crate) fn stamp(&mut self, receipt: &Value, a: &Args) -> Option<ApprovalMode> {
        let mode = match self.policy.mode() {
            Manual => return None,
            // The reviewed plan digest is the single approval.
            Plan if !a.contains_key("plan") => return None,
            mode => mode,
        };
        if get(a, "key").starts_with("schedule:") {
            return None;
        }
        let id = receipt["id"].as_str()?;
        let i = self.data.runs.iter().position(|r| r.id == id)?;
        let task = &self.data.runs[i].task;
        if self.data.runs[i].picking.is_some() || self.objectives.iter().any(|g| g.contains(task)) {
            return None;
        }
        self.data.runs[i].approval = Some(mode);
        Some(mode)
    }

    fn standing(&self, r: &Run) -> ApprovalMode {
        r.approval.unwrap_or(Manual).min(self.policy.mode())
    }

    // The same request the owner would confirm with "send-once". A run is
    // sent this way at most once, and a failed send is never repeated.
    pub(crate) fn approved_send(&self, id: &str, time: i64) -> Answer<(Args, ApprovalMode)> {
        let r = self
            .data
            .runs
            .iter()
            .find(|r| r.id == id)
            .ok_or("unknown run")?;
        let mode = self.standing(r);
        if mode < Plan
            || r.picking.is_some()
            || self.transmissions.contains_key(id)
            || !self.sends_unattended(&r.agent)
        {
            return Err("approval required".into());
        }
        let plan = self.preview_supervised(id, time)?;
        let field = |key: &str| plan[key].as_str().unwrap_or_default().to_owned();
        Ok((
            Args::from([
                ("id".into(), id.into()),
                ("expires".into(), field("expires")),
                ("fingerprint".into(), field("fingerprint")),
                ("confirm".into(), "send-once".into()),
            ]),
            mode,
        ))
    }

    // The decision a reviewer would submit. The usual review checks,
    // including a restricted "Approve draft" capability, still apply.
    pub(crate) fn approved_review(&self, id: &str, time: i64) -> Option<Args> {
        let r = self.data.runs.iter().find(|r| r.id == id)?;
        (self.standing(r) == Auto
            && r.status == "succeeded"
            && r.decision == "pending"
            && time < r.expires)
            .then(|| {
                Args::from([
                    ("id".into(), id.into()),
                    ("fingerprint".into(), r.fingerprint.clone()),
                    ("decision".into(), "approved".into()),
                ])
            })
    }
}

impl Desk {
    pub(crate) async fn send_approved(&self, w: &str, id: &str) -> Answer {
        let (state, v) = self.load(w).await?.ok_or("workspace not found")?;
        let time = (self.clock)();
        let (args, mode) = state.approved_send(id, time)?;
        self.supervise(w, state, v, &args, time, Some(mode)).await
    }

    // Uses the reviewer's own transition, so the draft history, decider and
    // workflow settlement match a manual approval.
    pub(crate) async fn approve_draft(&self, w: &str, id: &str) -> Answer<bool> {
        for _ in 0..3 {
            let scope = RunRead::Record(Action::Decide, id);
            let (mut state, basis) = match self.run_scope(w, scope).await? {
                Some(scoped) => scoped,
                None => {
                    let (state, v) = self.load(w).await?.ok_or("workspace not found")?;
                    (state, RunVersion::full(v))
                }
            };
            let time = (self.clock)();
            let Some(args) = state.approved_review(id, time) else {
                return Ok(false);
            };
            state.apply(Action::Decide, &args, time, REVIEWER)?;
            match self
                .save_run(basis, &mut state, "approval-mode-approved", REVIEWER, time)
                .await
            {
                Err(e) if e == "version conflict, refresh and retry" => continue,
                saved => return saved.map(|_| true),
            }
        }
        Ok(false)
    }

    // A pasted result or an edited draft returns to review. Under Auto the
    // owner already wrote this text, so the review settles at once.
    pub(crate) async fn review_draft(&self, w: &str, a: Action, args: &Args) {
        if matches!(a, Action::Result | Action::Edit) {
            let _ = Box::pin(self.approve_draft(w, get(args, "id"))).await;
        }
    }
}
