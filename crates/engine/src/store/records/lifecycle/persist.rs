//! Commit only the transition's run, associated attempt and fields.
//! All changes share the workspace version fence and audit entry.
use super::*;

// Map inserts change the manifest only on the first write. Lease renewal
// and a new decision on an edited draft replace an existing field.
async fn field(
    db: &mut SqliteConnection,
    w: &str,
    version: i64,
    counts: &mut Counts,
    kind: &str,
    key: &str,
    value: Value,
) -> Answer<()> {
    let payload = value.to_string();
    let result = sqlx::query(
        "INSERT INTO workspace_fields(slug,kind,field,payload,revision)
        VALUES(?,?,?,?,?) ON CONFLICT(slug,kind,field) DO NOTHING",
    )
    .bind(w)
    .bind(kind)
    .bind(key)
    .bind(&payload)
    .bind(version)
    .execute(&mut *db)
    .await
    .map_err(err)?;
    if result.rows_affected() == 1 {
        *counts.get_mut(kind).ok_or(INVALID)? += 1;
    } else {
        if !matches!(kind, "leases" | "deciders" | "draft_history" | "due") {
            return Err(INVALID.into());
        }
        sqlx::query(
            "UPDATE workspace_fields SET payload=?,revision=?
         WHERE slug=? AND kind=? AND field=? AND payload<>?",
        )
        .bind(&payload)
        .bind(version)
        .bind(w)
        .bind(kind)
        .bind(key)
        .bind(&payload)
        .execute(db)
        .await
        .map_err(err)?;
    }
    Ok(())
}

async fn insert(
    db: &mut SqliteConnection,
    w: &str,
    version: i64,
    counts: &mut Counts,
    kind: &str,
    value: Value,
) -> Answer<()> {
    let n = counts.get_mut(kind).ok_or(INVALID)?;
    sqlx::query(
        "INSERT INTO workspace_records(slug,kind,position,record_id,payload,revision)
         VALUES(?,?,?,?,?,?)",
    )
    .bind(w)
    .bind(kind)
    .bind(*n as i64)
    .bind(value["id"].as_str().unwrap_or_default())
    .bind(value.to_string())
    .bind(version)
    .execute(db)
    .await
    .map_err(err)?;
    *n += 1;
    Ok(())
}

async fn update(
    db: &mut SqliteConnection,
    w: &str,
    version: i64,
    kind: &str,
    position: i64,
    value: Value,
) -> Answer<()> {
    let payload = value.to_string();
    sqlx::query(
        "UPDATE workspace_records SET payload=?,revision=?
         WHERE slug=? AND kind=? AND position=? AND record_id=? AND payload<>?",
    )
    .bind(&payload)
    .bind(version)
    .bind(w)
    .bind(kind)
    .bind(position)
    .bind(value["id"].as_str().unwrap_or_default())
    .bind(&payload)
    .execute(db)
    .await
    .map_err(err)?;
    Ok(())
}

impl Patch {
    async fn persist(
        mut self,
        db: &mut SqliteConnection,
        state: &Company,
        version: i64,
        actor: &str,
    ) -> Answer<()> {
        let w = &state.workspace;
        let counts = &mut self.counts;
        if let Change::Schedule { id, tasks } = &self.kind {
            if let Some(next) = state.due.get(id) {
                field(db, w, version, counts, "due", id, json!(next)).await?;
            } else {
                let deleted = sqlx::query(
                    "DELETE FROM workspace_fields WHERE slug=? AND kind='due' AND field=?",
                )
                .bind(w)
                .bind(id)
                .execute(&mut *db)
                .await
                .map_err(err)?;
                if deleted.rows_affected() != 1 {
                    return Err(INVALID.into());
                }
                *counts.get_mut("due").ok_or(INVALID)? -= 1;
            }
            match &state.data.tasks[*tasks..] {
                [] => {}
                [task] => insert(db, w, version, counts, "tasks", json!(task)).await?,
                _ => return Err(INVALID.into()),
            }
        }
        match self.kind {
            Change::Schedule { .. } if state.data.runs.len() == self.runs.len() => {}
            Change::Enqueue | Change::Schedule { .. } => {
                let [run] = &state.data.runs[self.runs.len()..] else {
                    return Err(INVALID.into());
                };
                let id = &run.id;
                let (key, record) = state.keys.first_key_value().ok_or(INVALID)?;
                if state.keys.len() != 1 || record.1 != *id {
                    return Err(INVALID.into());
                }
                insert(db, w, version, counts, "runs", json!(run)).await?;
                if matches!(self.kind, Change::Schedule { .. }) {
                    if !state.scheduled.contains(id) {
                        return Err(INVALID.into());
                    }
                    insert(db, w, version, counts, "scheduled", json!(id)).await?;
                }
                for (kind, key, value) in [
                    ("keys", key, json!(record)),
                    (
                        "bindings",
                        id,
                        json!(state.bindings.get(id).ok_or(INVALID)?),
                    ),
                    ("pins", id, json!(state.pins.get(id).ok_or(INVALID)?)),
                    (
                        "context_notes",
                        id,
                        json!(state.context_notes.get(id).ok_or(INVALID)?),
                    ),
                ] {
                    field(db, w, version, counts, kind, key, value).await?;
                }
            }
            Change::Record(action, id) => {
                let (position, run) = self
                    .runs
                    .iter()
                    .zip(&state.data.runs)
                    .find(|(_, run)| run.id == id)
                    .ok_or(INVALID)?;
                update(db, w, version, "runs", *position, json!(run)).await?;
                if matches!(action, Action::Edit | Action::Decide) {
                    if !counts.contains_key("draft_history") {
                        sqlx::query("UPDATE spaces SET snapshot=json_set(snapshot,'$.draft_history',NULL) WHERE slug=?")
                            .bind(w).execute(&mut *db).await.map_err(err)?;
                        counts.insert("draft_history".into(), 0);
                    }
                    let history = state.draft_history.get(&run.id).ok_or(INVALID)?;
                    field(
                        db,
                        w,
                        version,
                        counts,
                        "draft_history",
                        &run.id,
                        json!(history),
                    )
                    .await?;
                }
                if action == Action::Decide {
                    field(db, w, version, counts, "deciders", &run.id, json!(actor)).await?;
                }
                // Cancellation can race with a leased worker. Commit its
                // terminal attempt with the run, preserving lease evidence.
                if action == Action::Cancel {
                    for (pos, attempt) in self.attempts.iter().zip(&state.attempts) {
                        if attempt.run.0 == id {
                            update(db, w, version, "attempts", *pos, json!(attempt)).await?;
                        }
                    }
                }
            }
            Change::Flow => {}
            Change::Statement => {
                for (id, entry) in state.ledger.settled_rows() {
                    let body = entry.to_string();
                    sqlx::query("UPDATE workspace_fields SET payload=?,revision=? WHERE slug=? AND kind='entries' AND field=? AND payload<>?")
                    .bind(&body).bind(version).bind(w).bind(id).bind(&body)
                    .execute(&mut *db).await.map_err(err)?;
                }
            }
            Change::Task {
                id,
                position,
                messages,
            } => {
                let task = state
                    .data
                    .tasks
                    .iter()
                    .find(|t| t.id == id)
                    .ok_or(INVALID)?;
                if let Some(pos) = position {
                    update(db, w, version, "tasks", pos, json!(task)).await?;
                } else {
                    insert(db, w, version, counts, "tasks", json!(task)).await?;
                }
                match &state.data.messages[messages..] {
                    [] => {}
                    [message] => insert(db, w, version, counts, "messages", json!(message)).await?,
                    _ => return Err(INVALID.into()),
                }
            }
            Change::Worker(None) => return Err(INVALID.into()),
            Change::Worker(Some(id)) => {
                if self.runs.len() != state.data.runs.len()
                    || !(self.attempts.len()..=self.attempts.len() + 1)
                        .contains(&state.attempts.len())
                {
                    return Err(INVALID.into());
                }
                let (pos, run) = self
                    .runs
                    .iter()
                    .zip(&state.data.runs)
                    .find(|(_, run)| run.id == id)
                    .ok_or(INVALID)?;
                update(db, w, version, "runs", *pos, json!(run)).await?;
                for (pos, attempt) in self.attempts.iter().zip(&state.attempts) {
                    if attempt.run.0 == id {
                        update(db, w, version, "attempts", *pos, json!(attempt)).await?;
                    }
                }
                if let Some(attempt) = state.attempts.get(self.attempts.len()) {
                    if attempt.run.0 != id {
                        return Err(INVALID.into());
                    }
                    insert(db, w, version, counts, "attempts", json!(attempt)).await?;
                }
                if let Some(lease) = state.leases.get(&id) {
                    field(db, w, version, counts, "leases", &id, json!(lease)).await?;
                }
            }
        }
        // The domain may advance or invalidate a gate during any transition.
        // Match the canonical payload so unchanged graphs retain their revision.
        for (i, flow) in state.board.flows.iter().enumerate() {
            if i < counts["flows"] {
                update(db, w, version, "flows", i as i64, json!(flow)).await?;
            } else {
                insert(db, w, version, counts, "flows", json!(flow)).await?;
            }
        }
        // Check the whole workspace even when only one decision was loaded.
        let idle = counts["due"] == 0
            && counts["review_dates"] == 0
            && counts["retention"] == 0
            && !sqlx::query_scalar::<_, bool>(
                "SELECT EXISTS(SELECT 1 FROM workspace_records INDEXED BY active_runs
             WHERE slug=? AND kind='runs' AND json_extract(payload,'$.status')
             IN ('queued','manual','running','supervising','retry_wait')
             AND json_extract(payload,'$.status')<>'manual')",
            )
            .bind(w)
            .fetch_one(&mut *db)
            .await
            .map_err(err)?;
        let safe = counts["flows"] == 0 && state.attempts.iter().all(|a| a.ended.is_some());
        sqlx::query(
            "UPDATE workspace_layout SET counts=?,task_base=?,task_safe=?,idle=? WHERE slug=?",
        )
        .bind(serde_json::to_string(counts).map_err(err)?)
        .bind(version)
        .bind(safe)
        .bind(idle)
        .bind(w)
        .execute(db)
        .await
        .map_err(err)?;
        Ok(())
    }
}

impl Desk {
    pub(crate) async fn save_run(
        &self,
        basis: RunVersion,
        state: &mut Company,
        action: &str,
        actor: &str,
        time: i64,
    ) -> Answer<()> {
        let w = state.workspace.clone();
        let v = basis.version;
        let Some(patch) = basis.patch else {
            return self.save(&w, v, state, action, actor, time).await;
        };
        if patch.workspace != w {
            return Err("workspace mismatch".into());
        }
        Self::settle(state, time)?;
        let mut tx = self.pool.begin().await.map_err(err)?;
        let result = if matches!(patch.kind, Change::Enqueue | Change::Schedule { .. }) {
            sqlx::query(
                "UPDATE spaces SET version=version+1,
                snapshot=json_set(snapshot,'$.month',?,'$.data.used',?) WHERE slug=? AND version=?",
            )
            .bind(state.run_month())
            .bind(state.data.used)
            .bind(&w)
            .bind(v)
            .execute(&mut *tx)
            .await
        } else {
            sqlx::query("UPDATE spaces SET version=version+1 WHERE slug=? AND version=?")
                .bind(&w)
                .bind(v)
                .execute(&mut *tx)
                .await
        }
        .map_err(err)?;
        if result.rows_affected() != 1 {
            return Err("version conflict, refresh and retry".into());
        }
        patch.persist(&mut tx, state, v + 1, actor).await?;
        Self::audit(&mut tx, &w, v, actor, action, time).await?;
        tx.commit().await.map_err(err)
    }
}
