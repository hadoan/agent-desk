//! Narrow write path for owner tasks and acknowledgements. A workflow or pending
//! attempt can change other records during settlement, so use the aggregate
//! path whenever either could participate.
use super::*;
mod ack;

pub(crate) struct Delta {
    pub tasks: Vec<(usize, Task)>,
    pub messages: Vec<(usize, Message)>,
    pub paused: bool,
    pub limit: u32,
}

// Read the latest payload for each changed position. Use the revision index
// even for very deep histories where ordering by position could favor a scan.
async fn changes<T: serde::de::DeserializeOwned>(
    db: &mut sqlx::SqliteConnection,
    w: &str,
    kind: &str,
    from: i64,
    id: fn(&T) -> &str,
) -> Answer<Vec<(usize, T)>> {
    let rows: Vec<(i64, String, String)> = sqlx::query_as(
        "SELECT position,record_id,payload FROM workspace_records INDEXED BY record_changes
         WHERE slug=? AND kind=? AND revision>? ORDER BY position",
    )
    .bind(w)
    .bind(kind)
    .bind(from)
    .fetch_all(db)
    .await
    .map_err(err)?;
    rows.into_iter()
        .map(|(position, key, raw)| {
            let record = serde_json::from_str(&raw).map_err(err)?;
            if id(&record) != key {
                return Err("storage or format error".into());
            }
            Ok((usize::try_from(position).map_err(err)?, record))
        })
        .collect()
}

impl Desk {
    // All supported commands overwrite exactly one scalar. Never route
    // Emergency through this path: it also cancels runs and revokes slots.
    pub(crate) async fn update_header(
        &self,
        w: &str,
        action: Action,
        args: &Args,
    ) -> Answer<Option<Value>> {
        let head: Option<(i64, String)> = sqlx::query_as(
            "SELECT version,snapshot FROM spaces JOIN workspace_layout USING(slug)
             WHERE slug=? AND task_safe=1",
        )
        .bind(w)
        .fetch_optional(&self.pool)
        .await
        .map_err(err)?;
        let Some((version, raw)) = head else {
            return Ok(None);
        };
        let mut header: Value = serde_json::from_str(&raw).map_err(err)?;
        let mut state = Company::default();
        let time = (self.clock)();
        let reply = state.apply(action, args, time, "owner")?;
        match action {
            Action::PauseAll | Action::Resume => {
                header["data"]["paused"] = json!(state.data.paused)
            }
            Action::WorkerStart | Action::WorkerStop => header["worker"] = json!(state.worker),
            Action::Budget => header["data"]["limit"] = json!(state.data.limit),
            _ => return Err("invalid control".into()),
        }
        let mut tx = self.pool.begin().await.map_err(err)?;
        let changed = sqlx::query(
            "UPDATE spaces SET version=version+1,snapshot=? WHERE slug=? AND version=?",
        )
        .bind(header.to_string())
        .bind(w)
        .bind(version)
        .execute(&mut *tx)
        .await
        .map_err(err)?;
        if changed.rows_affected() != 1 {
            return Err("version conflict, refresh and retry".into());
        }
        if matches!(action, Action::PauseAll | Action::Resume) {
            sqlx::query("UPDATE workspace_layout SET paused=? WHERE slug=?")
                .bind(state.data.paused)
                .bind(w)
                .execute(&mut *tx)
                .await
                .map_err(err)?;
        }
        Self::audit(&mut tx, w, version, "owner", action.name(), time).await?;
        tx.commit().await.map_err(err)?;
        Ok(Some(reply))
    }

    pub(crate) async fn idle_tick(&self, w: &str) -> Answer<Option<Value>> {
        let paused: Option<bool> =
            sqlx::query_scalar("SELECT paused FROM workspace_layout WHERE slug=? AND idle=1")
                .bind(w)
                .fetch_optional(&self.pool)
                .await
                .map_err(err)?;
        Ok(paused.map(|p| json!(if p { "paused" } else { "idle" })))
    }

    pub(crate) async fn row_worker_status(&self, w: &str) -> Answer<Option<Value>> {
        let worker:Option<Option<String>>=sqlx::query_scalar(
            "SELECT json_extract(s.snapshot,'$.worker') FROM workspace_layout l JOIN spaces s USING(slug) WHERE l.slug=?")
            .bind(w).fetch_optional(&self.pool).await.map_err(err)?;
        Ok(worker.map(|id| json!({"worker":id})))
    }

    pub(crate) async fn update_task(
        &self,
        w: &str,
        action: Action,
        args: &Args,
    ) -> Answer<Option<Value>> {
        let mut read = self.pool.begin().await.map_err(err)?;
        let head:Option<(i64,i64)>=sqlx::query_as(
            "SELECT s.version,json_extract(l.counts,'$.tasks') FROM workspace_layout l JOIN spaces s USING(slug)
             WHERE l.slug=? AND l.task_safe=1")
            .bind(w).fetch_optional(&mut *read).await.map_err(err)?;
        let Some((version, count)) = head else {
            return Ok(None);
        };
        let (key, who) = if action == Action::Task {
            ("id", "owner")
        } else {
            ("task", "agent")
        };
        let id = required(args, key)?;
        let mut state = Company::default();
        if let Some(agent) = args.get(who).filter(|s| !s.is_empty()) {
            let body:Option<String>=sqlx::query_scalar(
                "SELECT payload FROM workspace_records WHERE slug=? AND kind='agents' AND record_id=? ORDER BY position LIMIT 1")
                .bind(w).bind(agent).fetch_optional(&mut *read).await.map_err(err)?;
            if let Some(body) = body {
                state
                    .data
                    .agents
                    .push(serde_json::from_str(&body).map_err(err)?);
            }
        }
        let current:Option<(i64,String)>=sqlx::query_as(
            "SELECT position,payload FROM workspace_records WHERE slug=? AND kind='tasks' AND record_id=? ORDER BY position LIMIT 1")
            .bind(w).bind(id).fetch_optional(&mut *read).await.map_err(err)?;
        read.commit().await.map_err(err)?;
        let position = if let Some((position, body)) = current {
            let task: Task = serde_json::from_str(&body).map_err(err)?;
            if task.id != id || position >= count {
                return Err("storage or format error".into());
            }
            state.data.tasks.push(task);
            position
        } else {
            count
        };
        // Use the same assignment, status and claim checks as a full write.
        let time = (self.clock)();
        let reply = state.apply(action, args, time, "owner")?;
        let task = state.data.tasks.first().ok_or("storage or format error")?;
        if task.id != id || state.data.tasks.len() != 1 {
            return Err("storage or format error".into());
        }
        let payload = serde_json::to_value(task).map_err(err)?.to_string();
        let mut tx = self.pool.begin().await.map_err(err)?;
        let changed = sqlx::query("UPDATE spaces SET version=version+1 WHERE slug=? AND version=?")
            .bind(w)
            .bind(version)
            .execute(&mut *tx)
            .await
            .map_err(err)?;
        if changed.rows_affected() != 1 {
            return Err("version conflict, refresh and retry".into());
        }
        if position == count {
            sqlx::query("INSERT INTO workspace_records VALUES(?,'tasks',?,?,?,?)")
                .bind(w)
                .bind(position)
                .bind(id)
                .bind(payload)
                .bind(version + 1)
                .execute(&mut *tx)
                .await
                .map_err(err)?;
            sqlx::query(
                "UPDATE workspace_layout SET counts=json_set(counts,'$.tasks',?) WHERE slug=?",
            )
            .bind(count + 1)
            .bind(w)
            .execute(&mut *tx)
            .await
            .map_err(err)?;
        } else {
            sqlx::query("UPDATE workspace_records SET payload=?,revision=? WHERE slug=? AND kind='tasks' AND position=? AND payload<>?")
                .bind(&payload).bind(version+1).bind(w).bind(position).bind(&payload)
                .execute(&mut *tx).await.map_err(err)?;
        }
        Self::audit(&mut tx, w, version, "owner", action.name(), time).await?;
        tx.commit().await.map_err(err)?;
        Ok(Some(reply))
    }

    // General commits advance task_base. Task edits and acknowledgements
    // preserve storage order, so coalesce changes by position in one snapshot.
    pub(crate) async fn task_delta(&self, w: &str, from: i64, to: i64) -> Answer<Option<Delta>> {
        let mut tx = self.pool.begin().await.map_err(err)?;
        let header: Option<(bool, u32)> = sqlx::query_as(
            "SELECT paused,json_extract(snapshot,'$.data.limit') FROM workspace_layout
             JOIN spaces USING(slug) WHERE slug=? AND version=? AND task_base<=?",
        )
        .bind(w)
        .bind(to)
        .bind(from)
        .fetch_optional(&mut *tx)
        .await
        .map_err(err)?;
        let Some((paused, limit)) = header else {
            return Ok(None);
        };
        let tasks = changes(&mut tx, w, "tasks", from, |t: &Task| &t.id).await?;
        let messages = changes(&mut tx, w, "messages", from, |m: &Message| &m.id).await?;
        tx.commit().await.map_err(err)?;
        Ok(Some(Delta {
            tasks,
            messages,
            paused,
            limit,
        }))
    }
}
