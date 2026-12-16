//! Cold owner windows. A partial Company is only used to construct a read
//! projection. It must never enter a command handler or the write basis.
mod activity;
mod search;
use super::*;
use crate::selection::{self, Selection};
use std::collections::{BTreeSet, HashSet};

pub(crate) struct WindowData {
    pub state: Company,
    pub summary: WindowSummary,
}

#[derive(Default)]
pub(crate) struct WindowSummary {
    pub done: HashSet<String>,
    pub failed_tasks: HashSet<String>,
    pub open: usize,
    pub unread: usize,
    pub unread_ids: Option<Vec<String>>,
    pub selected_page: Option<(usize, usize)>,
}

// The manifest and the selected records must describe the same transaction.
// record_changes covers the position (part of the WITHOUT ROWID primary key).
// With unique nonnegative positions, count and maximum detect any gaps.
async fn validate(
    db: &mut SqliteConnection,
    w: &str,
    body: &str,
    counts: &str,
) -> Answer<(Value, usize, usize, usize)> {
    let mut root: Value = serde_json::from_str(body).map_err(err)?;
    let mut expected: Counts = serde_json::from_str(counts).map_err(err)?;
    let tasks = *expected.get("tasks").ok_or(INVALID)?;
    let messages = *expected.get("messages").ok_or(INVALID)?;
    let runs = *expected.get("runs").ok_or(INVALID)?;
    let groups: Vec<(String, i64, i64)> = sqlx::query_as(
        "SELECT kind,count(*),max(position) FROM workspace_records INDEXED BY record_changes
         WHERE slug=? GROUP BY kind",
    )
    .bind(w)
    .fetch_all(&mut *db)
    .await
    .map_err(err)?;
    let mut lists = Counts::new();
    for (kind, n, last) in groups {
        if n - 1 != last {
            return Err(INVALID.into());
        }
        lists.insert(kind, n as usize);
    }
    let groups: Vec<(String, i64)> = sqlx::query_as(
        "SELECT kind,count(*) FROM workspace_fields INDEXED BY field_counts WHERE slug=? GROUP BY kind")
        .bind(w).fetch_all(&mut *db).await.map_err(err)?;
    let mut maps: Counts = groups.into_iter().map(|(k, n)| (k, n as usize)).collect();
    for (paths, actual, empty) in [
        (ARRAYS, &mut lists, json!([])),
        (MAPS, &mut maps, json!({})),
    ] {
        for &path in paths {
            let slot = root.pointer_mut(path).ok_or(INVALID)?;
            let key = name(path);
            if !slot.is_null()
                || expected.remove(key) != Some(actual.remove(key).unwrap_or_default())
            {
                return Err(INVALID.into());
            }
            *slot = empty.clone();
        }
    }
    if !expected.is_empty() || !lists.is_empty() || !maps.is_empty() {
        return Err(INVALID.into());
    }
    Ok((root, tasks, runs, messages))
}

// Failures and dependencies require completed IDs even when task bodies are absent.
async fn completed(db: &mut SqliteConnection, w: &str) -> Answer<HashSet<String>> {
    let completed: Vec<String> =
        sqlx::query_scalar("SELECT record_id FROM task_summary WHERE slug=? AND done=1")
            .bind(w)
            .fetch_all(&mut *db)
            .await
            .map_err(err)?;
    Ok(completed.into_iter().collect())
}

async fn dashboard(db: &mut SqliteConnection, w: &str, done: &HashSet<String>) -> Answer<Vec<i64>> {
    let first: Vec<i64> = sqlx::query_scalar(
        "SELECT position FROM task_summary WHERE slug=? AND done=0 ORDER BY position LIMIT ?",
    )
    .bind(w)
    .bind(selection::OVERVIEW_TASKS as i64)
    .fetch_all(&mut *db)
    .await
    .map_err(err)?;
    let mut positions: BTreeSet<_> = first.into_iter().collect();
    let dependencies: Vec<(i64, String)> = sqlx::query_as(
        "SELECT position,dependencies FROM task_summary
         WHERE slug=? AND done=0 AND dependencies<>''",
    )
    .bind(w)
    .fetch_all(&mut *db)
    .await
    .map_err(err)?;
    for (position, deps) in dependencies {
        if selection::blocked(&deps, done) {
            positions.insert(position);
        }
    }
    Ok(positions.into_iter().collect())
}

// Keep the stored sequence, including older decisions that still need review.
// Only the latest attempt can flag a task as failed. Its successor might be
// absent from this window, so establish that fact against the full index.
async fn history(
    db: &mut SqliteConnection,
    w: &str,
    state: &mut Company,
    summary: &mut WindowSummary,
) -> Answer<()> {
    let reviews: Vec<i64> = sqlx::query_scalar(
        "SELECT position FROM workspace_records INDEXED BY dashboard_reviews
         WHERE slug=? AND kind='runs' AND (json_extract(payload,'$.decision')='pending'
                                          OR json_extract(payload,'$.status')='manual')",
    )
    .bind(w)
    .fetch_all(&mut *db)
    .await
    .map_err(err)?;
    let mut selected: BTreeSet<_> = reviews.into_iter().collect();
    let failures: Vec<(String, i64)> = sqlx::query_as(
        "WITH candidates AS (
             SELECT json_extract(payload,'$.task') AS task, max(position) AS pos
             FROM workspace_records INDEXED BY dashboard_failures
             WHERE slug=? AND kind='runs' AND json_extract(payload,'$.status')='failed'
             GROUP BY json_extract(payload,'$.task')
         )
         SELECT task,pos FROM candidates AS c WHERE NOT EXISTS (
             SELECT 1 FROM workspace_records INDEXED BY runs_by_task
             WHERE slug=? AND kind='runs' AND json_extract(payload,'$.task')=c.task
                   AND position>c.pos
         )",
    )
    .bind(w)
    .bind(w)
    .fetch_all(&mut *db)
    .await
    .map_err(err)?;
    for (task, position) in failures {
        if !summary.done.contains(&task) {
            summary.failed_tasks.insert(task);
            selected.insert(position);
        }
    }
    let positions: Vec<_> = selected.into_iter().collect();
    state.data.runs = selected_rows(db, w, "runs", &positions, |r: &Run| &r.id).await?;

    Ok(())
}

// SQLite can count compact index entries without seeking into every body.
// Check membership against the validated workspace manifest in the same read.
async fn unread_count(db: &mut SqliteConnection, w: &str, total: usize) -> Answer<usize> {
    let (n, unread): (i64, i64) = sqlx::query_as(
        "SELECT count(*), count(*)-coalesce(sum(ack),0)
         FROM message_summary INDEXED BY message_order WHERE slug=?",
    )
    .bind(w)
    .fetch_one(db)
    .await
    .map_err(err)?;
    if n as usize != total {
        return Err(INVALID.into());
    }
    Ok(unread as usize)
}

async fn unread_messages(
    db: &mut SqliteConnection,
    w: &str,
    total: usize,
    compact: bool,
    alerts: bool,
    summary: &mut WindowSummary,
) -> Answer<Vec<Message>> {
    summary.unread = unread_count(db, w, total).await?;
    if alerts {
        let ids: Vec<String> = sqlx::query_scalar(
            "SELECT record_id FROM message_summary WHERE slug=? AND ack=0 ORDER BY position",
        )
        .bind(w)
        .fetch_all(&mut *db)
        .await
        .map_err(err)?;
        if ids.len() != summary.unread {
            return Err(INVALID.into());
        }
        summary.unread_ids = Some(ids);
    }
    let take = if compact {
        summary.unread.min(1)
    } else {
        summary.unread
    };
    let positions: Vec<i64> = sqlx::query_scalar(
        "SELECT position FROM message_summary WHERE slug=? AND ack=0 ORDER BY position LIMIT ?",
    )
    .bind(w)
    .bind(take as i64)
    .fetch_all(&mut *db)
    .await
    .map_err(err)?;
    let messages = selected_rows(db, w, "messages", &positions, |m: &Message| &m.id).await?;
    if messages.len() != take
        || messages.iter().any(|m| m.ack)
        || summary
            .unread_ids
            .as_ref()
            .is_some_and(|ids| ids.first() != messages.first().map(|m| &m.id))
    {
        return Err(INVALID.into());
    }
    Ok(messages)
}

async fn handoffs(
    db: &mut SqliteConnection,
    w: &str,
    start: usize,
    total: usize,
) -> Answer<Vec<Message>> {
    let unread = unread_count(db, w, total).await?;
    let positions: Vec<i64> = sqlx::query_scalar(
        "SELECT position FROM message_summary INDEXED BY message_order
         WHERE slug=? ORDER BY ack,position LIMIT ? OFFSET ?",
    )
    .bind(w)
    .bind(selection::LIMIT as i64)
    .bind(start as i64)
    .fetch_all(&mut *db)
    .await
    .map_err(err)?;
    // selected_rows returns storage order. Windows then stably partitions by ack.
    let messages = selected_rows(db, w, "messages", &positions, |m: &Message| &m.id).await?;
    if messages.len() != selection::LIMIT.min(total - start)
        || messages.iter().filter(|m| !m.ack).count()
            != unread.saturating_sub(start).min(selection::LIMIT)
    {
        return Err(INVALID.into());
    }
    Ok(messages)
}

// Ascending positions keep each collection in storage order, with
// bounded intermediate buffers even when every record needs attention.
async fn selected_rows<T: serde::de::DeserializeOwned>(
    db: &mut SqliteConnection,
    w: &str,
    kind: &str,
    positions: &[i64],
    id: fn(&T) -> &str,
) -> Answer<Vec<T>> {
    let mut items = Vec::with_capacity(positions.len());
    for chunk in positions.chunks(BATCH_SIZE as usize) {
        let rows: Vec<(String, String)> = sqlx::query_as(
            "SELECT record_id,payload FROM workspace_records
             WHERE slug=? AND kind=? AND position IN (SELECT value FROM json_each(?))
             ORDER BY position",
        )
        .bind(w)
        .bind(kind)
        .bind(json!(chunk).to_string())
        .fetch_all(&mut *db)
        .await
        .map_err(err)?;
        if rows.len() != chunk.len() {
            return Err(INVALID.into());
        }
        for (key, raw) in rows {
            let item = serde_json::from_str(&raw).map_err(err)?;
            if id(&item) != key {
                return Err(INVALID.into());
            }
            items.push(item);
        }
    }
    Ok(items)
}

// Read the current month's settlements and all outstanding liabilities. A
// run detail also exposes the selected agent's limits even when all of its
// charges were released or settled in previous months. One indexed record
// establishes that membership without materializing the agent's history.
async fn spending(
    db: &mut SqliteConnection,
    w: &str,
    month: &str,
    agent: Option<&str>,
    ledger: &mut crate::spend::Ledger,
) -> Answer<()> {
    if !ledger.configured() {
        return Ok(());
    }
    let mut entries: Vec<(String, String)> = sqlx::query_as(
        "SELECT field,payload FROM workspace_fields INDEXED BY ledger_outstanding
         WHERE slug=? AND kind='entries' AND json_extract(payload,'$.charge') IN ('Reserved','Unknown')
         UNION ALL
         SELECT field,payload FROM workspace_fields INDEXED BY ledger_settled
         WHERE slug=? AND kind='entries' AND json_type(payload,'$.charge.Settled') IS NOT NULL
           AND json_extract(payload,'$.month')=?",
    )
    .bind(w)
    .bind(w)
    .bind(month)
    .fetch_all(&mut *db)
    .await
    .map_err(err)?;
    let mut role = None;
    if let Some(id) = agent {
        let limits: Option<String> = sqlx::query_scalar(
            "SELECT payload FROM workspace_fields WHERE slug=? AND kind='roles' AND field=?",
        )
        .bind(w)
        .bind(id)
        .fetch_optional(&mut *db)
        .await
        .map_err(err)?;
        if let Some(limits) = limits {
            role = Some((id, limits));
        } else if let Some(entry) = sqlx::query_as::<_, (String, String)>(
            "SELECT field,payload FROM workspace_fields INDEXED BY ledger_agent
             WHERE slug=? AND kind='entries' AND json_extract(payload,'$.agent')=? LIMIT 1",
        )
        .bind(w)
        .bind(id)
        .fetch_optional(&mut *db)
        .await
        .map_err(err)?
        {
            entries.push(entry);
        }
    }
    ledger.load_window_entries(entries, role)
}

struct WindowHeader {
    root: Value,
    total: usize,
    runs: usize,
    messages: usize,
    open: usize,
}

// Incremental search and cold windows share the generation, manifest and
// task-summary checks. An inline workspace has no normalized header.
async fn window_header(
    db: &mut SqliteConnection,
    w: &str,
    version: i64,
) -> Answer<Option<WindowHeader>> {
    let head: Option<(String, String, i64)> = sqlx::query_as(
        "SELECT snapshot,counts,version FROM spaces
             JOIN workspace_layout USING(slug) WHERE slug=?",
    )
    .bind(w)
    .fetch_optional(&mut *db)
    .await
    .map_err(err)?;
    let Some((body, counts, v)) = head else {
        return Ok(None);
    };
    if v != version {
        return Err("stale version".into());
    }
    let (root, total, runs, messages) = validate(db, w, &body, &counts).await?;
    let (count, open): (i64, i64) = sqlx::query_as(
        "SELECT count(*),count(*)-coalesce(sum(done),0) FROM task_summary WHERE slug=?",
    )
    .bind(w)
    .fetch_one(&mut *db)
    .await
    .map_err(err)?;
    if count as usize != total {
        return Err(INVALID.into());
    }

    Ok(Some(WindowHeader {
        root,
        total,
        runs,
        messages,
        open: open as usize,
    }))
}

impl Desk {
    pub(crate) async fn load_window(
        &self,
        w: &str,
        version: i64,
        month: &str,
        selection: &Selection,
    ) -> Answer<Option<WindowData>> {
        let mut tx = self.pool.begin().await.map_err(err)?;
        let Some(WindowHeader {
            mut root,
            total,
            runs,
            messages,
            open,
        }) = window_header(&mut tx, w, version).await?
        else {
            return Ok(None);
        };
        let done = if matches!(
            selection,
            Selection::Overview | Selection::Dashboard { .. } | Selection::Inbox
        ) {
            completed(&mut tx, w).await?
        } else {
            HashSet::new()
        };
        let mut selected_page = None;
        let positions = match selection {
            Selection::Overview | Selection::Dashboard { .. } => {
                dashboard(&mut tx, w, &done).await?
            }
            Selection::Task(id) => sqlx::query_scalar::<_, i64>(
                "SELECT position FROM workspace_records
                 WHERE slug=? AND kind='tasks' AND record_id=? ORDER BY position",
            )
            .bind(w)
            .bind(id)
            .fetch_all(&mut *tx)
            .await
            .map_err(err)?,
            Selection::Work(offset) => {
                let start = selection::page_start(*offset, total);
                selected_page = Some((start, total));
                (start..(start + selection::LIMIT).min(total))
                    .map(|n| n as i64)
                    .collect()
            }
            Selection::Activity(offset) => {
                selected_page = Some((selection::page_start(*offset, runs), runs));
                vec![]
            }
            Selection::Handoffs(offset) => {
                selected_page = Some((selection::page_start(*offset, messages), messages));
                vec![]
            }
            Selection::Inbox
            | Selection::HandoffSearch
            | Selection::Run(_)
            | Selection::RunSearch
            | Selection::Search => vec![],
        };
        let tasks = selected_rows(&mut tx, w, "tasks", &positions, |t: &Task| &t.id).await?;

        let paths: &[&str] = match selection {
            Selection::Overview | Selection::Dashboard { .. } => &[
                "/data/agents",
                "/data/schedules",
                "/board/flows",
                "/board/posts",
            ],
            Selection::Task(_) => &["/data/agents"],
            Selection::Inbox => &["/board/flows", "/board/posts"],
            Selection::Handoffs(_)
            | Selection::HandoffSearch
            | Selection::Work(_)
            | Selection::Activity(_)
            | Selection::Run(_)
            | Selection::RunSearch
            | Selection::Search => &[],
        };
        for &path in paths {
            let values = root
                .pointer_mut(path)
                .and_then(Value::as_array_mut)
                .ok_or(INVALID)?;
            let rows: Vec<String> = sqlx::query_scalar(
                "SELECT payload FROM workspace_records WHERE slug=? AND kind=? ORDER BY position",
            )
            .bind(w)
            .bind(name(path))
            .fetch_all(&mut *tx)
            .await
            .map_err(err)?;
            for raw in rows {
                values.push(serde_json::from_str(&raw).map_err(err)?);
            }
        }
        let mut state: Company = serde_json::from_value(root).map_err(err)?;
        state.data.tasks = tasks;
        let mut summary = WindowSummary {
            done,
            open,
            selected_page,
            ..Default::default()
        };
        match selection {
            Selection::RunSearch | Selection::Search => {
                search::read(&mut tx, w, &mut state, *selection == Selection::RunSearch).await?;
            }
            Selection::Overview | Selection::Dashboard { .. } => {
                history(&mut tx, w, &mut state, &mut summary).await?;
                state.data.messages = unread_messages(
                    &mut tx,
                    w,
                    messages,
                    matches!(selection, Selection::Dashboard { .. }),
                    matches!(selection, Selection::Dashboard { alerts: true }),
                    &mut summary,
                )
                .await?;
            }
            Selection::Inbox => {
                history(&mut tx, w, &mut state, &mut summary).await?;
                state.data.messages = search::collection(&mut tx, w, "messages").await?;
            }
            Selection::HandoffSearch => {
                state.data.messages = search::collection(&mut tx, w, "messages").await?;
            }
            Selection::Handoffs(_) => {
                let (start, total) = summary.selected_page.ok_or(INVALID)?;
                state.data.messages = handoffs(&mut tx, w, start, total).await?;
            }
            Selection::Activity(_) => {
                let (start, total) = summary.selected_page.ok_or(INVALID)?;
                activity::page(&mut tx, w, &mut state, start, total).await?;
            }
            Selection::Run(id) => activity::detail(&mut tx, w, &mut state, id).await?,
            Selection::Work(_) => {}
            Selection::Task(id) => {
                let rows: Vec<String> = sqlx::query_scalar(
                    "SELECT payload FROM workspace_records INDEXED BY runs_by_task
                 WHERE slug=? AND kind='runs' AND json_extract(payload,'$.task')=?
                 ORDER BY position",
                )
                .bind(w)
                .bind(id)
                .fetch_all(&mut *tx)
                .await
                .map_err(err)?;
                for raw in rows {
                    state
                        .data
                        .runs
                        .push(serde_json::from_str(&raw).map_err(err)?);
                }
            }
        }
        let agent = match selection {
            Selection::Run(_) => state.data.runs.first().map(|r| r.agent.as_str()),
            _ => None,
        };
        spending(&mut tx, w, month, agent, &mut state.ledger).await?;
        tx.commit().await.map_err(err)?;
        state.bind_workspace(w)?;
        Ok(Some(WindowData { state, summary }))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[tokio::test]
    async fn message_index_keeps_preview_counts_and_order_across_rewrites() -> Answer<()> {
        let root = tempfile::tempdir().unwrap();
        let desk = Desk::at(root.path().to_owned(), || 0).await?;
        let mut state =
            Company::create("desk", &Args::from([("template".into(), "blank".into())]))?;
        // Keep normalized storage even when the last handoff is removed.
        state.data.tasks = (0..128)
            .map(|i| Task {
                id: format!("t{i}"),
                ..Default::default()
            })
            .collect();
        for (version, (total, gap)) in [(255, 300), (101, 2), (51, 7), (49, 1), (0, 1)]
            .into_iter()
            .enumerate()
        {
            state.data.messages = (0..total)
                .map(|i| Message {
                    id: format!("v{version}-{i}"),
                    ack: i % gap == 0,
                    ..Default::default()
                })
                .collect();
            desk.save("desk", version as i64, &mut state, "update", "owner", 0)
                .await?;
            let mut ordered = state.data.messages.iter().collect::<Vec<_>>();
            ordered.sort_by_key(|m| m.ack);
            let ids = ordered
                .iter()
                .filter(|m| !m.ack)
                .map(|m| m.id.clone())
                .collect::<Vec<_>>();
            for alerts in [false, true] {
                let window = desk
                    .load_window(
                        "desk",
                        version as i64 + 1,
                        "1970-01",
                        &Selection::Dashboard { alerts },
                    )
                    .await?
                    .unwrap();
                assert_eq!(window.summary.unread, ids.len());
                assert_eq!(window.summary.unread_ids.as_ref(), alerts.then_some(&ids));
                assert_eq!(window.state.data.messages.len(), ids.len().min(1));
                assert_eq!(
                    window.state.data.messages.first().map(|m| &m.id),
                    ids.first()
                );
            }
            for offset in [0, 1, 47, 50, 51, 100, 200, 254, 99999] {
                let start = selection::page_start(offset, total);
                let mut page = desk
                    .load_window(
                        "desk",
                        version as i64 + 1,
                        "1970-01",
                        &Selection::Handoffs(offset),
                    )
                    .await?
                    .unwrap()
                    .state
                    .data
                    .messages;
                page.sort_by_key(|m| m.ack);
                assert_eq!(
                    json!(page),
                    json!(ordered[start..(start + selection::LIMIT).min(total)])
                );
            }
        }
        Ok(())
    }

    #[tokio::test]
    async fn archive_charges_stay_out_of_owner_windows_and_in_backups() -> Answer<()> {
        let root = tempfile::tempdir().unwrap();
        let desk = Desk::at(root.path().to_owned(), || 0).await?;
        let mut state =
            Company::create("desk", &Args::from([("template".into(), "blank".into())]))?;
        let mut entries = json!({});
        for i in 0..4096 {
            entries[i.to_string()] = json!({
                "agent":"past","month":"1969-12","bound":30,"charge":{"Settled":29}
            });
        }
        entries["hold"] =
            json!({"agent":"current","month":"1969-12","bound":10,"charge":"Unknown"});
        entries["paid"] =
            json!({"agent":"current","month":"1970-01","bound":9,"charge":{"Settled":7}});
        state.ledger = serde_json::from_value(json!({
            "currency":"USD","workspace":{"monthly":500,"per_run":50,"alert_percent":80},
            "entries":entries,"roles":{}
        }))
        .unwrap();
        for agent in ["current", "past", "absent"] {
            state.data.runs.push(Run {
                id: agent.into(),
                agent: agent.into(),
                ..Default::default()
            });
        }
        desk.save("desk", 0, &mut state, "init", "owner", 0).await?;
        for (selection, expected) in [
            (Selection::Activity(0), 2),
            (Selection::Run("current".into()), 2),
            (Selection::Run("past".into()), 3),
            (Selection::Run("absent".into()), 2),
        ] {
            let window = desk
                .load_window("desk", 1, "1970-01", &selection)
                .await?
                .unwrap();
            let ledger = &window.state.ledger;
            assert_eq!(
                json!(ledger)["entries"].as_object().unwrap().len(),
                expected
            );
            assert_eq!(
                ledger.view(0)["workspace"],
                state.ledger.view(0)["workspace"]
            );
        }
        let (complete, _) = desk.load("desk").await?.unwrap();
        assert_eq!(json!(complete.ledger)["entries"], entries);
        let backup = desk.backup("desk", &complete).await?;
        let data = tokio::fs::read(backup["path"].as_str().unwrap())
            .await
            .unwrap();
        let body: Value = serde_json::from_slice(&data).unwrap();
        assert_eq!(body[2]["ledger"]["entries"], entries);
        Ok(())
    }

    #[tokio::test]
    async fn dashboard_reads_only_actionable_history_and_rolls_back_membership() -> Answer<()> {
        let root = tempfile::tempdir().unwrap();
        let desk = Desk::at(root.path().to_owned(), || 0).await?;
        let mut state =
            Company::create("desk", &Args::from([("template".into(), "blank".into())]))?;
        // Cross a batch boundary with interleaved invisible records.
        for i in 0..=2 * BATCH_SIZE {
            state.data.runs.push(Run {
                id: format!("r{i}"),
                task: "same".into(),
                status: "succeeded".into(),
                decision: if i % 2 == 0 { "pending" } else { "approved" }.into(),
                ..Default::default()
            });
            state.data.messages.push(Message {
                id: format!("m{i}"),
                ack: i % 2 != 0,
                ..Default::default()
            });
        }
        desk.save("desk", 0, &mut state, "init", "owner", 0).await?;
        let read = |v| desk.load_window("desk", v, "1970-01", &Selection::Overview);
        let before = read(1).await?.unwrap().state.data;
        let page = desk
            .load_window(
                "desk",
                1,
                "1970-01",
                &Selection::Handoffs(BATCH_SIZE as usize),
            )
            .await?
            .unwrap();
        assert_eq!(page.state.data.messages.len(), selection::LIMIT);
        assert!(page.state.data.runs.is_empty());
        assert_eq!(
            page.state.data.messages.iter().filter(|m| !m.ack).count(),
            1
        );
        assert!(page.state.data.messages.iter().any(|m| m.id == "m1"));
        assert_eq!(before.messages.len(), BATCH_SIZE as usize + 1);
        assert_eq!(before.runs.len(), before.messages.len());
        for (i, (r, m)) in before.runs.iter().zip(&before.messages).enumerate() {
            assert_eq!(r.id, format!("r{}", i * 2));
            assert_eq!(m.id, format!("m{}", i * 2));
        }

        for m in &mut state.data.messages {
            m.ack = true;
        }
        state.data.runs.truncate(1);
        state.data.runs[0].decision.clear();
        state.data.runs[0].status = "failed".into();
        sqlx::query(
            "CREATE TRIGGER reject_audit BEFORE INSERT ON audit
                     BEGIN SELECT RAISE(ABORT,'rollback'); END",
        )
        .execute(&desk.pool)
        .await
        .map_err(err)?;
        assert!(
            desk.save("desk", 1, &mut state, "update", "owner", 1)
                .await
                .is_err()
        );
        let rollback = read(1).await?.unwrap();
        assert_eq!(json!(rollback.state.data), json!(before));
        assert!(rollback.summary.failed_tasks.is_empty());
        sqlx::query("DROP TRIGGER reject_audit")
            .execute(&desk.pool)
            .await
            .map_err(err)?;
        desk.save("desk", 1, &mut state, "update", "owner", 1)
            .await?;
        let after = read(2).await?.unwrap();
        assert!(after.state.data.messages.is_empty());
        assert_eq!(after.state.data.runs.len(), 1);
        assert!(after.summary.failed_tasks.contains("same"));
        assert!(read(1).await.is_err());
        Ok(())
    }
}
