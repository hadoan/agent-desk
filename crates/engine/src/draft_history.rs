//! Owner-only evidence. Keep superseded drafts out of every Run projection.
use super::*;
use contracts::responses::{DraftDecision, DraftHistory, DraftRevision};

const LIMIT: usize = 8;
const INVALID: &str = "storage or format error";

fn masked(value: &str) -> String {
    if memory::contains_credential(value) || value.len() > 65_536 {
        memory::MASK.into()
    } else {
        value.into()
    }
}

fn bind(record: &mut DraftHistory, run: &Run) -> Answer<()> {
    if record.id.is_empty() && record.revisions.is_empty() && record.review.is_none() {
        record.id.clone_from(&run.id);
        record.fingerprint.clone_from(&run.fingerprint);
    }
    if record.id != run.id
        || record.fingerprint != run.fingerprint
        || record.revisions.len() > LIMIT
    {
        return Err(INVALID.into());
    }
    Ok(())
}

pub fn before_edit(record: &mut DraftHistory, run: &Run, actor: &str, time: i64) -> Answer<()> {
    bind(record, run)?;
    if record.revisions.len() == LIMIT {
        record.revisions.remove(0);
    }
    record.revisions.push(DraftRevision {
        fingerprint: masked(&run.fingerprint),
        text: masked(&run.text),
        destination: masked(&run.destination),
        editor: masked(actor),
        edited_at: time,
        decision: masked(&run.decision),
        review: record.review.take(),
    });
    Ok(())
}

pub fn decided(record: &mut DraftHistory, run: &Run, actor: &str, time: i64) -> Answer<()> {
    bind(record, run)?;
    record.review = Some(DraftDecision {
        actor: masked(actor),
        at: time,
        decision: run.decision.clone(),
    });
    Ok(())
}

fn sanitize(history: &mut DraftHistory) {
    for rev in &mut history.revisions {
        for field in [
            &mut rev.text,
            &mut rev.destination,
            &mut rev.editor,
            &mut rev.decision,
            &mut rev.fingerprint,
        ] {
            *field = masked(field);
        }
    }
    for review in history.review.iter_mut().chain(
        history
            .revisions
            .iter_mut()
            .filter_map(|r| r.review.as_mut()),
    ) {
        review.actor = masked(&review.actor);
        review.decision = masked(&review.decision);
    }
}

impl Company {
    pub(crate) fn validate_draft_history(&mut self) -> Answer<()> {
        if self.draft_history.is_empty() {
            return Ok(());
        }
        let mut matched = 0;
        for run in &self.data.runs {
            if let Some(history) = self.draft_history.get_mut(&run.id) {
                bind(history, run).map_err(|_| "backup mismatch")?;
                sanitize(history);
                matched += 1;
            }
        }
        if matched != self.draft_history.len() {
            return Err("backup mismatch".into());
        }
        Ok(())
    }
}

impl Desk {
    pub(crate) async fn draft_history(&self, workspace: &str, args: &Args) -> Answer {
        let id = required(args, "id")?;
        let fingerprint = required(args, "fingerprint")?;
        let mode = store::RunRead::Record(Action::DraftHistory, id);
        let mut state = match self.run_scope(workspace, mode).await? {
            Some((state, _)) => state,
            None => self.load(workspace).await?.ok_or("workspace not found")?.0,
        };
        let run = state
            .data
            .runs
            .iter()
            .find(|r| r.id == id)
            .ok_or("unknown run")?;
        if run.fingerprint != fingerprint {
            return Err("stale draft".into());
        }
        let mut history = state.draft_history.remove(id).unwrap_or_default();
        bind(&mut history, run)?;
        sanitize(&mut history);
        Ok(json!(history))
    }
}
