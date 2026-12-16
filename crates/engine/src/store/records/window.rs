//! Cold owner windows. A partial Company is only used to construct a read
//! projection. It must never enter a command handler or the write basis.
use super::*;
use crate::selection::{self, Selection};
use std::collections::{BTreeSet, HashSet};

pub(crate) struct WindowData {
    pub state: Company,
    pub done: HashSet<String>,
    pub open: usize,
    pub work_page: Option<(usize, usize)>,
}

// The manifest and the selected records must describe the same transaction.
// record_changes covers the position (part of the WITHOUT ROWID primary key).
// With unique nonnegative positions, count and maximum detect any gaps.
async fn validate(
    db: &mut SqliteConnection,
    w: &str,
    body: &str,
    counts: &str,
) -> Answer<(Value, usize)> {
    let mut root: Value = serde_json::from_str(body).map_err(err)?;
    let mut expected: Counts = serde_json::from_str(counts).map_err(err)?;
    let tasks = *expected.get("tasks").ok_or(INVALID)?;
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
    Ok((root, tasks))
}

// Fetch only the first open positions plus blocked tasks. Keep completed
// IDs for the failure and dependency checks even when their bodies are absent.
async fn dashboard(
    db: &mut SqliteConnection,
    w: &str,
    done: &mut HashSet<String>,
) -> Answer<Vec<i64>> {
    let completed: Vec<String> =
        sqlx::query_scalar("SELECT record_id FROM task_summary WHERE slug=? AND done=1")
            .bind(w)
            .fetch_all(&mut *db)
            .await
            .map_err(err)?;
    done.extend(completed);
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

impl Desk {
    pub(crate) async fn load_window(
        &self,
        w: &str,
        version: i64,
        selection: &Selection,
    ) -> Answer<Option<WindowData>> {
        let mut tx = self.pool.begin().await.map_err(err)?;
        let head: Option<(String, String, i64)> = sqlx::query_as(
            "SELECT snapshot,counts,version FROM spaces
             JOIN workspace_layout USING(slug) WHERE slug=?",
        )
        .bind(w)
        .fetch_optional(&mut *tx)
        .await
        .map_err(err)?;
        let Some((body, counts, v)) = head else {
            return Ok(None);
        };
        if v != version {
            return Err("stale version".into());
        }
        let (mut root, total) = validate(&mut tx, w, &body, &counts).await?;
        let (count, open): (i64, i64) = sqlx::query_as(
            "SELECT count(*),count(*)-coalesce(sum(done),0) FROM task_summary WHERE slug=?",
        )
        .bind(w)
        .fetch_one(&mut *tx)
        .await
        .map_err(err)?;
        if count as usize != total {
            return Err(INVALID.into());
        }
        let mut done = HashSet::new();
        let mut work_page = None;
        let positions = match selection {
            Selection::Overview => dashboard(&mut tx, w, &mut done).await?,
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
                work_page = Some((start, total));
                (start..(start + selection::LIMIT).min(total))
                    .map(|n| n as i64)
                    .collect()
            }
        };
        let mut tasks = Vec::with_capacity(positions.len());
        for chunk in positions.chunks(BATCH_SIZE as usize) {
            let rows: Vec<(String, String)> = sqlx::query_as(
                "SELECT record_id,payload FROM workspace_records
                 WHERE slug=? AND kind='tasks' AND position IN (SELECT value FROM json_each(?))
                 ORDER BY position",
            )
            .bind(w)
            .bind(json!(chunk).to_string())
            .fetch_all(&mut *tx)
            .await
            .map_err(err)?;
            if rows.len() != chunk.len() {
                return Err(INVALID.into());
            }
            for (id, raw) in rows {
                let task: Task = serde_json::from_str(&raw).map_err(err)?;
                if task.id != id {
                    return Err(INVALID.into());
                }
                tasks.push(task);
            }
        }

        // All views expose workspace spending totals. No note, credential,
        // instruction or role-grant body is needed for these three views.
        let fields: Vec<(String, String, String)> = sqlx::query_as(
            "SELECT kind,field,payload FROM workspace_fields
             WHERE slug=? AND kind IN ('roles','entries')",
        )
        .bind(w)
        .fetch_all(&mut *tx)
        .await
        .map_err(err)?;
        for (kind, key, payload) in fields {
            root["ledger"][kind][key] = serde_json::from_str(&payload).map_err(err)?;
        }
        let paths: &[&str] = match selection {
            Selection::Overview => &[
                "/data/agents",
                "/data/messages",
                "/data/runs",
                "/data/schedules",
                "/board/flows",
                "/board/posts",
            ],
            Selection::Task(_) => &["/data/agents"],
            Selection::Work(_) => &[],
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
        if let Selection::Task(id) = selection {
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
        tx.commit().await.map_err(err)?;
        state.data.tasks = tasks;
        state.bind_workspace(w)?;
        Ok(Some(WindowData {
            state,
            done,
            open: open as usize,
            work_page,
        }))
    }
}
