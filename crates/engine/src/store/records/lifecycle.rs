//! Scoped inputs for normalized run transitions. Never send the partial
//! state to the full writer. Capture storage positions in the same read
//! transaction as the header, authority and input evidence.
mod evidence;
mod persist;
use super::*;
use std::collections::{BTreeSet, HashSet};

#[derive(Clone, Copy)]
pub(crate) enum RunRead<'a> {
    Start(&'a Args, i64),
    Record(Action, &'a str),
    Dispatch(i64),
    Finish(&'a str),
    Flow(&'a Args),
    Statement(&'a spend::Statement),
    Task(Action, &'a str),
}

pub(crate) struct RunVersion {
    version: i64,
    patch: Option<Box<Patch>>,
}
impl RunVersion {
    pub(crate) fn version(&self) -> i64 {
        self.version
    }
    pub(crate) fn for_worker(mut self, id: &str) -> Self {
        if let Some(patch) = self.patch.as_mut()
            && let Change::Worker(target) = &mut patch.kind
        {
            *target = Some(id.to_owned());
        }
        self
    }

    pub(crate) fn full(version: i64) -> Self {
        Self {
            version,
            patch: None,
        }
    }
}

struct Patch {
    workspace: String,
    counts: Counts,
    runs: Vec<i64>,
    attempts: Vec<i64>,
    kind: Change,
}

enum Change {
    Enqueue,
    Schedule {
        id: String,
        tasks: usize,
    },
    Record(Action, String),
    Worker(Option<String>),
    Flow,
    Statement,
    Task {
        id: String,
        position: Option<i64>,
        messages: usize,
    },
}

// Live rows drive capacity, exclusivity and dispatch. A manager also needs
// the last successful run per report, including ties in storage order.
async fn positions(
    db: &mut SqliteConnection,
    w: &str,
    mode: RunRead<'_>,
    root: &Value,
) -> Answer<Vec<i64>> {
    if let RunRead::Record(_, id) = mode {
        return sqlx::query_scalar(
            "SELECT position FROM workspace_records WHERE slug=? AND kind='runs'
            AND record_id=? ORDER BY position LIMIT 1",
        )
        .bind(w)
        .bind(id)
        .fetch_all(db)
        .await
        .map_err(err);
    }
    if matches!(
        mode,
        RunRead::Flow(_) | RunRead::Task(..) | RunRead::Statement(_)
    ) {
        return Ok(Vec::new());
    }
    let mut ids: Vec<i64> = sqlx::query_scalar(
        "SELECT position FROM workspace_records INDEXED BY active_runs
         WHERE slug=? AND kind='runs' AND json_extract(payload,'$.status')
         IN ('queued','manual','running','supervising','retry_wait') ORDER BY position",
    )
    .bind(w)
    .fetch_all(&mut *db)
    .await
    .map_err(err)?;
    if let RunRead::Start(args, now) = mode {
        let manager = get(args, "agent");
        for member in root["data"]["agents"]
            .as_array()
            .ok_or(INVALID)?
            .iter()
            .filter(|a| a["manager"] == manager && a["status"] == "active")
            .take(24)
        {
            let last: Option<i64> = sqlx::query_scalar(
                "SELECT position FROM workspace_records INDEXED BY manager_results
                 WHERE slug=? AND kind='runs' AND json_extract(payload,'$.status')='succeeded'
                 AND json_extract(payload,'$.agent')=? AND json_extract(payload,'$.created')<=?
                 ORDER BY json_extract(payload,'$.created') DESC,position DESC LIMIT 1",
            )
            .bind(w)
            .bind(member["id"].as_str().ok_or(INVALID)?)
            .bind(now)
            .fetch_optional(&mut *db)
            .await
            .map_err(err)?;
            ids.extend(last);
        }
        ids.sort_unstable();
        ids.dedup();
    }
    Ok(ids)
}

async fn load_tasks(
    db: &mut SqliteConnection,
    w: &str,
    root: &mut Value,
    mode: RunRead<'_>,
    evidence: &evidence::References,
) -> Answer<()> {
    let mut ids = match mode {
        RunRead::Task(_, id) => vec![id],
        RunRead::Start(args, _) => vec![get(args, "task")],
        RunRead::Dispatch(_) => root["data"]["runs"]
            .as_array()
            .ok_or(INVALID)?
            .iter()
            .filter_map(|r| r["task"].as_str())
            .collect(),
        _ => Vec::new(),
    };
    ids.extend(evidence.tasks.iter().map(String::as_str));
    if ids.is_empty() {
        return Ok(());
    }
    let rows: Vec<String> = sqlx::query_scalar(
        "SELECT payload FROM workspace_records INDEXED BY record_identity
         WHERE slug=? AND kind='tasks' AND record_id IN (SELECT value FROM json_each(?))
         ORDER BY position",
    )
    .bind(w)
    .bind(json!(ids).to_string())
    .fetch_all(&mut *db)
    .await
    .map_err(err)?;
    let mut tasks: Vec<Task> = rows
        .into_iter()
        .map(|r| serde_json::from_str(&r).map_err(err))
        .collect::<Answer<_>>()?;
    if matches!(mode, RunRead::Start(..)) || !evidence.tasks.is_empty() {
        let present: HashSet<_> = tasks.iter().map(|t| t.id.as_str()).collect();
        let deps: BTreeSet<_> = tasks
            .iter()
            .flat_map(|t| t.dependencies.split(','))
            .map(str::trim)
            .filter(|s| !s.is_empty() && !present.contains(s))
            .collect();
        if !deps.is_empty() {
            let done: Vec<String> = sqlx::query_scalar(
                "SELECT payload FROM workspace_records INDEXED BY record_identity
                 WHERE slug=? AND kind='tasks' AND record_id IN (SELECT value FROM json_each(?))",
            )
            .bind(w)
            .bind(json!(deps).to_string())
            .fetch_all(db)
            .await
            .map_err(err)?;
            for item in done {
                tasks.push(serde_json::from_str(&item).map_err(err)?);
            }
        }
    }
    root["data"]["tasks"] = json!(tasks);
    Ok(())
}

async fn fill(
    db: &mut SqliteConnection,
    w: &str,
    root: &mut Value,
    mode: RunRead<'_>,
) -> Answer<Option<(Vec<i64>, Vec<i64>)>> {
    let inputs = matches!(mode, RunRead::Start(..) | RunRead::Dispatch(_));
    let evidence = evidence::load(db, w, root, mode).await?;
    if !matches!(mode, RunRead::Finish(_) | RunRead::Statement(_))
        || !root["board"]["flows"].as_array().ok_or(INVALID)?.is_empty()
    {
        for path in [
            "/data/agents",
            "/data/skills",
            "/policy/restrictions",
            "/data/notes",
        ] {
            if !inputs && path == "/data/notes" {
                continue;
            }
            let values: Vec<String> = sqlx::query_scalar(
                "SELECT payload FROM workspace_records WHERE slug=? AND kind=? ORDER BY position",
            )
            .bind(w)
            .bind(name(path))
            .fetch_all(&mut *db)
            .await
            .map_err(err)?;
            let list = root
                .pointer_mut(path)
                .and_then(Value::as_array_mut)
                .ok_or(INVALID)?;
            for raw in values {
                list.push(serde_json::from_str(&raw).map_err(err)?);
            }
        }
    }
    let mut runs = positions(db, w, mode, root).await?;
    if !evidence.runs.is_empty() {
        let linked: Vec<i64> = sqlx::query_scalar(
            "SELECT position FROM workspace_records INDEXED BY record_identity
         WHERE slug=? AND kind='runs' AND record_id IN (SELECT value FROM json_each(?))",
        )
        .bind(w)
        .bind(json!(evidence.runs).to_string())
        .fetch_all(&mut *db)
        .await
        .map_err(err)?;
        runs.extend(linked);
        runs.sort_unstable();
        runs.dedup();
    }
    let selected: Vec<(String, String)> = sqlx::query_as(
        "SELECT record_id,payload FROM workspace_records WHERE slug=? AND kind='runs'
         AND position IN (SELECT value FROM json_each(?)) ORDER BY position",
    )
    .bind(w)
    .bind(json!(runs).to_string())
    .fetch_all(&mut *db)
    .await
    .map_err(err)?;
    if runs.len() != selected.len() {
        return Err(INVALID.into());
    }
    let mut ids = HashSet::new();
    for (id, raw) in selected {
        let value: Value = serde_json::from_str(&raw).map_err(err)?;
        if id.trim().is_empty() || value["id"] != id || !ids.insert(id) {
            return Ok(None);
        }
        root["data"]["runs"]
            .as_array_mut()
            .ok_or(INVALID)?
            .push(value);
    }
    load_tasks(db, w, root, mode, &evidence).await?;
    let keys = json!(ids).to_string();
    let mut maps = Vec::new();
    if inputs {
        maps.extend([
            "review_dates",
            "retention",
            "note_versions",
            "manifests",
            "snapshot_pins",
        ]);
    }

    if matches!(mode, RunRead::Record(..)) {
        maps.push("grants");
    }
    for kind in maps {
        let fields: Vec<(String, String)> =
            sqlx::query_as("SELECT field,payload FROM workspace_fields WHERE slug=? AND kind=?")
                .bind(w)
                .bind(kind)
                .fetch_all(&mut *db)
                .await
                .map_err(err)?;
        for (key, raw) in fields {
            root[kind][key] = serde_json::from_str(&raw).map_err(err)?;
        }
    }
    if let RunRead::Start(args, _) = mode {
        // The plan covers the current agent's provider registration. Load
        // just that binding for a subscription run in normalized storage.
        let agent = get(args, "agent");
        if root["data"]["agents"].as_array().is_some_and(|rows| {
            rows.iter()
                .any(|a| a["id"] == agent && a["runtime"] == "codex")
        }) {
            let raw: Option<String> = sqlx::query_scalar(
                "SELECT payload FROM workspace_fields WHERE slug=? AND kind='connections' AND field=?",
            ).bind(w).bind(agent).fetch_optional(&mut *db).await.map_err(err)?;
            if let Some(raw) = raw {
                root["connections"][agent] = serde_json::from_str(&raw).map_err(err)?;
            }
        }
        let key = get(args, "key");
        let prior: Option<String> = sqlx::query_scalar(
            "SELECT payload FROM workspace_fields WHERE slug=? AND kind='keys' AND field=?",
        )
        .bind(w)
        .bind(key)
        .fetch_optional(&mut *db)
        .await
        .map_err(err)?;
        if let Some(raw) = prior {
            root["keys"][key] = serde_json::from_str(&raw).map_err(err)?;
        }
    }
    if !matches!(mode, RunRead::Start(..)) || !evidence.runs.is_empty() {
        let fields: Vec<(String, String, String)> = sqlx::query_as(
            "SELECT kind,field,payload FROM workspace_fields WHERE slug=?
             AND kind IN ('bindings','pins','context_notes','leases')
             AND field IN (SELECT value FROM json_each(?))",
        )
        .bind(w)
        .bind(&keys)
        .fetch_all(&mut *db)
        .await
        .map_err(err)?;
        for (kind, key, raw) in fields {
            root[kind][key] = serde_json::from_str(&raw).map_err(err)?;
        }
        let scheduled: Vec<String> = sqlx::query_scalar(
            "SELECT json_extract(payload,'$') FROM workspace_records INDEXED BY scheduled_membership
             WHERE slug=? AND kind='scheduled' AND json_extract(payload,'$') IN (SELECT value FROM json_each(?))")
            .bind(w).bind(&keys).fetch_all(&mut *db).await.map_err(err)?;
        root["scheduled"] = json!(scheduled);
    }
    if let RunRead::Record(Action::Edit | Action::Decide | Action::DraftHistory, id) = mode {
        let row: Option<String> = sqlx::query_scalar(
            "SELECT payload FROM workspace_fields WHERE slug=? AND kind='draft_history' AND field=?")
            .bind(w).bind(id).fetch_optional(&mut *db).await.map_err(err)?;
        if let Some(raw) = row {
            root["draft_history"][id] = serde_json::from_str(&raw).map_err(err)?;
        }
    }
    let mut attempts = Vec::new();
    if matches!(
        mode,
        RunRead::Dispatch(_) | RunRead::Finish(_) | RunRead::Record(Action::Cancel, _)
    ) {
        let mut selected: BTreeSet<i64> = sqlx::query_scalar(
            "SELECT position FROM workspace_records INDEXED BY unfinished_attempts
             WHERE slug=? AND kind='attempts' AND json_extract(payload,'$.ended') IS NULL",
        )
        .bind(w)
        .fetch_all(&mut *db)
        .await
        .map_err(err)?
        .into_iter()
        .collect();
        if let RunRead::Finish(id) = mode {
            let prior: Vec<i64> = sqlx::query_scalar(
                "SELECT position FROM workspace_records INDEXED BY attempts_by_run
                 WHERE slug=? AND kind='attempts' AND json_extract(payload,'$.run')=?",
            )
            .bind(w)
            .bind(id)
            .fetch_all(&mut *db)
            .await
            .map_err(err)?;
            selected.extend(prior);
        }
        attempts = selected.into_iter().collect();
        let data: Vec<String> = sqlx::query_scalar(
            "SELECT payload FROM workspace_records WHERE slug=? AND kind='attempts' AND record_id=''
             AND position IN (SELECT value FROM json_each(?)) ORDER BY position",
        )
        .bind(w)
        .bind(json!(attempts).to_string())
        .fetch_all(db)
        .await
        .map_err(err)?;
        if data.len() != attempts.len() {
            return Err(INVALID.into());
        }
        for raw in data {
            let v: Value = serde_json::from_str(&raw).map_err(err)?;
            if v["ended"].is_null() && !ids.contains(v["run"].as_str().ok_or(INVALID)?) {
                return Ok(None);
            }
            root["attempts"].as_array_mut().ok_or(INVALID)?.push(v);
        }
    }
    Ok(Some((runs, attempts)))
}

impl Desk {
    pub(crate) async fn run_scope(
        &self,
        w: &str,
        mode: RunRead<'_>,
    ) -> Answer<Option<(Company, RunVersion)>> {
        // Objective caps and prior evidence require the complete run history.
        if let RunRead::Start(args, _) = mode
            && get(args, "task").starts_with("obj-")
        {
            return Ok(None);
        }
        let mut tx = self.pool.begin().await.map_err(err)?;
        let head: Option<(String, String, i64, bool)> = sqlx::query_as(
            "SELECT snapshot,counts,version,task_safe FROM spaces
             JOIN workspace_layout USING(slug) WHERE slug=?",
        )
        .bind(w)
        .fetch_optional(&mut *tx)
        .await
        .map_err(err)?;
        let Some((body, raw, v, safe)) = head else {
            return Ok(None);
        };
        let counts: Counts = serde_json::from_str(&raw).map_err(err)?;
        let unfinished = !safe
            && sqlx::query_scalar::<_, bool>(
                "SELECT EXISTS(SELECT 1 FROM workspace_records INDEXED BY unfinished_attempts
             WHERE slug=? AND kind='attempts' AND json_extract(payload,'$.ended') IS NULL)",
            )
            .bind(w)
            .fetch_one(&mut *tx)
            .await
            .map_err(err)?;
        if unfinished
            && !matches!(
                mode,
                RunRead::Dispatch(_) | RunRead::Finish(_) | RunRead::Record(Action::Cancel, _)
            )
        {
            return Ok(None);
        }
        let (mut root, ..) = validate(&mut tx, w, &body, &raw).await?;
        // Backlog tasks retain their original IDs when attached to a goal.
        // Their run caps and completion hooks need the entire objective history.
        if root.get("objectives").is_some()
            && matches!(
                mode,
                RunRead::Start(..) | RunRead::Task(Action::Complete, _)
            )
        {
            return Ok(None);
        }
        // Resolve the first due schedule in the same snapshot used for its
        // budget, replay key, active runs, manager evidence and task.
        let mut scheduled = None;
        let slot_args;
        let mut selection = mode;
        if let RunRead::Dispatch(now) = mode
            && counts["due"] > 0
        {
            let due: Option<(String, i64)> = sqlx::query_as(
                "SELECT field,json_extract(payload,'$') FROM workspace_fields
                 WHERE slug=? AND kind='due' AND json_extract(payload,'$')<=?
                 ORDER BY field LIMIT 1",
            )
            .bind(w)
            .bind(now)
            .fetch_optional(&mut *tx)
            .await
            .map_err(err)?;
            if let Some((id, time)) = due {
                // A local grant can consume authority and dispatch a module.
                // Keep those effects and any interrupted work in the aggregate.
                if counts["local_slots"] > 0 || unfinished {
                    return Ok(None);
                }
                let raw: Option<String> = sqlx::query_scalar(
                    "SELECT payload FROM workspace_records WHERE slug=? AND kind='schedules'
                     AND record_id=? ORDER BY position LIMIT 1",
                )
                .bind(w)
                .bind(&id)
                .fetch_optional(&mut *tx)
                .await
                .map_err(err)?;
                let Some(raw) = raw else { return Ok(None) };
                let schedule: Schedule = serde_json::from_str(&raw).map_err(err)?;
                if schedule.id != id {
                    return Err(INVALID.into());
                }
                slot_args = worker::schedule_args(&schedule, time);
                root["data"]["schedules"] = json!([schedule]);
                root["due"][&id] = json!(time);
                scheduled = Some(id);
                selection = RunRead::Start(&slot_args, now);
            }
        }
        if let RunRead::Statement(input) = mode {
            // Search the ledger for both reservation and reference collisions.
            // A reference already applied to another run must never be reused.
            let (keys, hashes) = input.lookup();
            let entries:Vec<(String,String)>=sqlx::query_as(
                "SELECT field,payload FROM workspace_fields WHERE slug=? AND kind='entries'
                 AND (field IN (SELECT value FROM json_each(?))
                   OR json_extract(payload,'$.reference_hash') IN (SELECT value FROM json_each(?)))")
                 .bind(w).bind(json!(keys).to_string()).bind(json!(hashes).to_string())
                 .fetch_all(&mut *tx).await.map_err(err)?;
            for (key, raw) in entries {
                root["ledger"]["entries"][key] = serde_json::from_str(&raw).map_err(err)?;
            }
        }
        let Some((runs, attempts)) = fill(&mut tx, w, &mut root, selection).await? else {
            return Ok(None);
        };
        let task_position = if let RunRead::Task(action, id) = mode {
            if action == Action::Handoff {
                root["data"]["messages"] =
                    json!(task::prior(&mut tx, w, id, counts["messages"] as i64).await?);
            }
            sqlx::query_scalar(
                "SELECT position FROM workspace_records WHERE slug=? AND kind='tasks'
                AND record_id=? ORDER BY position LIMIT 1",
            )
            .bind(w)
            .bind(id)
            .fetch_optional(&mut *tx)
            .await
            .map_err(err)?
        } else {
            None
        };
        tx.commit().await.map_err(err)?;
        let mut state: Company = serde_json::from_value(root).map_err(err)?;
        state.bind_workspace(w)?;
        state.handbook = self.handbook(w);
        let kind = match mode {
            RunRead::Flow(_) => Change::Flow,
            RunRead::Statement(_) => Change::Statement,
            RunRead::Task(_, id) => Change::Task {
                id: id.into(),
                position: task_position,
                messages: state.data.messages.len(),
            },
            RunRead::Start(..) => Change::Enqueue,
            RunRead::Record(action, id) => Change::Record(action, id.to_owned()),
            RunRead::Dispatch(_) => match scheduled {
                Some(id) => Change::Schedule {
                    id,
                    tasks: state.data.tasks.len(),
                },
                None => Change::Worker(None),
            },
            RunRead::Finish(id) => Change::Worker(Some(id.to_owned())),
        };
        Ok(Some((
            state,
            RunVersion {
                version: v,
                patch: Some(Box::new(Patch {
                    workspace: w.to_owned(),
                    counts,
                    runs,
                    attempts,
                    kind,
                })),
            },
        )))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::execution::{Attempt, Outcome};

    #[tokio::test]
    async fn archive_stays_out_of_run_inputs_and_stale_or_foreign_writes_fail() -> Answer<()> {
        let root = tempfile::tempdir().unwrap();
        let desk = Desk::at(root.path().to_owned(), || 100).await?;
        let mut state = Company::create("desk", &Args::from([("template".into(), "demo".into())]))?;
        for i in 0..160 {
            let r = Run {
                id: format!("prior{i}"),
                agent: "archived".into(),
                status: "succeeded".into(),
                attempt: 1,
                text: "unrelated history".into(),
                ..Default::default()
            };
            let mut a = Attempt::start(&r, 50, String::new());
            a.finish(51, Outcome::Succeeded)?;
            state.attempts.push(a);
            state
                .transmissions
                .insert(r.id.clone(), json!({"archive":i}));
            state.data.runs.push(r);
        }
        desk.save("desk", 0, &mut state, "init", "owner", 100)
            .await?;
        let args = Args::from([
            ("agent".into(), "cpo".into()),
            ("task".into(), "DEMO-1".into()),
            ("key".into(), "same".into()),
        ]);
        let mode = RunRead::Start(&args, 100);
        let (mut first, one) = desk.run_scope("desk", mode).await?.unwrap();
        let (mut second, two) = desk.run_scope("desk", mode).await?.unwrap();
        assert!(
            first.data.runs.is_empty()
                && first.attempts.is_empty()
                && first.transmissions.is_empty()
        );
        let reply = first.apply(Action::Start, &args, 100, "owner")?;
        let id = reply["id"].as_str().unwrap();
        second.apply(Action::Start, &args, 100, "owner")?;
        desk.save_run(one, &mut first, "start", "owner", 100)
            .await?;
        assert_eq!(
            desk.save_run(two, &mut second, "start", "owner", 100)
                .await
                .unwrap_err(),
            "version conflict, refresh and retry"
        );
        let (mut queued, basis) = desk
            .run_scope("desk", RunRead::Dispatch(100))
            .await?
            .unwrap();
        assert_eq!(queued.data.runs.len(), 1);
        assert!(queued.attempts.is_empty() && queued.transmissions.is_empty());
        queued.workspace = "other".into();
        assert_eq!(
            desk.save_run(basis.for_worker(id), &mut queued, "running", "worker", 100)
                .await
                .unwrap_err(),
            "workspace mismatch"
        );
        assert_eq!(desk.tick("desk").await?["id"], id);
        let (review, _) = desk
            .run_scope("desk", RunRead::Record(Action::Decide, id))
            .await?
            .unwrap();
        assert_eq!(review.data.runs.len(), 1);
        assert!(
            review.attempts.is_empty()
                && review.data.tasks.is_empty()
                && review.transmissions.is_empty()
        );
        let (full, v) = desk.load("desk").await?.unwrap();
        assert_eq!(v, 4);
        assert_eq!(full.data.runs.len(), 161);
        assert_eq!(full.attempts.len(), 161);
        assert_eq!(full.transmissions.len(), 160);
        assert_eq!(full.data.used, 1);
        assert_eq!(full.replay(&args)?, Some(reply));
        Ok(())
    }

    #[tokio::test]
    async fn unrelated_live_records_are_not_rewritten_and_redecisions_reuse_one_field() -> Answer<()>
    {
        let root = tempfile::tempdir().unwrap();
        let desk = Desk::at(root.path().to_owned(), || 100).await?;
        let mut state = Company::create("desk", &Args::from([("template".into(), "demo".into())]))?;
        for i in 0..140 {
            state.data.messages.push(Message {
                id: format!("m{i}"),
                ..Default::default()
            });
        }
        state.data.runs.push(Run {
            id: "unrelated".into(),
            agent: "other".into(),
            status: "manual".into(),
            ..Default::default()
        });
        state.leases.insert("unrelated".into(), 12);
        desk.save("desk", 0, &mut state, "init", "owner", 100)
            .await?;
        for (table, selector) in [
            ("workspace_fields", "field='unrelated'"),
            ("workspace_records", "record_id='unrelated'"),
        ] {
            sqlx::query(&format!(
                "CREATE TRIGGER forbid_{table} BEFORE UPDATE ON {table} WHEN old.{selector}
                BEGIN SELECT RAISE(ABORT,'unrelated update'); END"
            ))
            .execute(&desk.pool)
            .await
            .map_err(err)?;
        }
        let call = |action: &str, fields: Value| Request {
            workspace: "desk".into(),
            action: action.into(),
            args: serde_json::from_value(fields).unwrap(),
        };
        let id = desk
            .call(call(
                "start",
                json!({"agent":"cpo","task":"DEMO-1","key":"now"}),
            ))
            .await?["id"]
            .clone();
        desk.tick("desk").await?;
        // Simulate a normalized database from before edit evidence was
        // introduced. There is no map or count in its schema 12 header.
        sqlx::query("UPDATE spaces SET snapshot=json_remove(snapshot,'$.draft_history')")
            .execute(&desk.pool)
            .await
            .map_err(err)?;
        sqlx::query("UPDATE workspace_layout SET counts=json_remove(counts,'$.draft_history')")
            .execute(&desk.pool)
            .await
            .map_err(err)?;
        assert!(desk.load("desk").await?.unwrap().0.draft_history.is_empty());
        for decision in ["changes", "approved"] {
            if decision == "approved" {
                desk.call(call(
                    "edit",
                    json!({"id":id,"text":"edited","destination":"manual"}),
                ))
                .await?;
            }
            let view = desk
                .call(call("state", json!({"view":"run","record":id})))
                .await?;
            desk.call(call(
                "decide",
                json!({"id":id,"fingerprint":view["runs"][0]["fingerprint"],"decision":decision}),
            ))
            .await?;
        }
        let (full, v) = desk.load("desk").await?.unwrap();
        assert_eq!(full.data.runs[1].decision, "approved");
        let history = &full.draft_history[id.as_str().unwrap()];
        assert_eq!(history.revisions.len(), 1);
        assert_eq!(
            history.revisions[0].review.as_ref().unwrap().decision,
            "changes"
        );
        assert_eq!(history.review.as_ref().unwrap().decision, "approved");
        let evidence = desk
            .call(call(
                "draft-history",
                json!({"id":id,"fingerprint":full.data.runs[1].fingerprint}),
            ))
            .await?;
        assert_eq!(evidence, json!(history));
        let public = desk.load_for_projection("desk").await?.unwrap().0;
        assert!(public.draft_history.is_empty());
        assert_eq!(full.leases["unrelated"], 12);
        assert_eq!(v, 7);
        let (n,idle,safe,base):(i64,bool,bool,i64)=sqlx::query_as(
            "SELECT json_extract(counts,'$.deciders'),idle,task_safe,task_base FROM workspace_layout WHERE slug='desk'")
            .fetch_one(&desk.pool).await.map_err(err)?;
        assert_eq!((n, idle, safe, base), (1, true, true, v));
        Ok(())
    }
}
