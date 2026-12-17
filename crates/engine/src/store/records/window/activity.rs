//! Select evidence inside the same read transaction as the workspace header.
use super::*;
use crate::execution::Attempt;

async fn attempts(db: &mut SqliteConnection, w: &str, positions: &[i64]) -> Answer<Vec<Attempt>> {
    // Unlike runs, attempt records have no "id" field. Their storage key is
    // empty and their association is the indexed (run, number) pair.
    selected_rows(db, w, "attempts", positions, |_| "").await
}

pub(super) async fn page(
    db: &mut SqliteConnection,
    w: &str,
    state: &mut Company,
    start: usize,
    total: usize,
) -> Answer<()> {
    // Read the tail in storage order. Windows reverses runs exactly once.
    let end = total - start;
    let positions: Vec<_> = (end.saturating_sub(selection::LIMIT)..end)
        .map(|p| p as i64)
        .collect();
    let runs = selected_rows(db, w, "runs", &positions, |r: &Run| &r.id).await?;
    if runs.is_empty() {
        return Ok(());
    }

    let keys: Vec<_> = runs.iter().map(|r| (r.id.clone(), r.attempt)).collect();
    let evidence = links(db, w, &keys).await?;
    state.data.runs = runs;
    state.attempts = evidence.attempts;
    state.transmissions = evidence.transmissions;
    Ok(())
}

pub(crate) struct RunLinks {
    pub attempts: Vec<Attempt>,
    pub transmissions: BTreeMap<String, Value>,
}

async fn links(db: &mut SqliteConnection, w: &str, keys: &[(String, u32)]) -> Answer<RunLinks> {
    // Probe the index from the short page, never from the entire history.
    // Ordering and deduplication follow the complete projection's link set.
    let requested = serde_json::to_string(keys).map_err(err)?;
    let positions: Vec<i64> = sqlx::query_scalar(
        "SELECT DISTINCT a.position
         FROM json_each(?) AS wanted
         CROSS JOIN workspace_records AS a INDEXED BY attempts_by_run
         WHERE a.slug=? AND a.kind='attempts'
           AND json_extract(a.payload,'$.run')=json_extract(wanted.value,'$[0]')
           AND json_extract(a.payload,'$.number')=json_extract(wanted.value,'$[1]')
         ORDER BY a.position",
    )
    .bind(&requested)
    .bind(w)
    .fetch_all(&mut *db)
    .await
    .map_err(err)?;
    let attempts = attempts(db, w, &positions).await?;
    let entries: Vec<(String, String)> = sqlx::query_as(
        "SELECT field,payload FROM workspace_fields
         WHERE slug=? AND kind='transmissions'
           AND field IN (SELECT json_extract(value,'$[0]') FROM json_each(?))",
    )
    .bind(w)
    .bind(requested)
    .fetch_all(&mut *db)
    .await
    .map_err(err)?;
    let mut transmissions = BTreeMap::new();
    for (id, raw) in entries {
        transmissions.insert(id, serde_json::from_str(&raw).map_err(err)?);
    }
    Ok(RunLinks {
        attempts,
        transmissions,
    })
}

impl Desk {
    // Search runs outside the read transaction. Bind the small evidence
    // lookup to the same committed generation, even for cached search hits.
    pub(crate) async fn search_links(
        &self,
        w: &str,
        version: i64,
        keys: &[(String, u32)],
    ) -> Answer<RunLinks> {
        let mut tx = self.pool.begin().await.map_err(err)?;
        let current: Option<i64> = sqlx::query_scalar("SELECT version FROM spaces WHERE slug=?")
            .bind(w)
            .fetch_optional(&mut *tx)
            .await
            .map_err(err)?;
        if current != Some(version) {
            return Err("stale version".into());
        }
        let evidence = links(&mut tx, w, keys).await?;
        tx.commit().await.map_err(err)?;
        Ok(evidence)
    }
}

async fn field<T: serde::de::DeserializeOwned>(
    db: &mut SqliteConnection,
    w: &str,
    kind: &str,
    key: &str,
) -> Answer<Option<T>> {
    let raw: Option<String> = sqlx::query_scalar(
        "SELECT payload FROM workspace_fields WHERE slug=? AND kind=? AND field=?",
    )
    .bind(w)
    .bind(kind)
    .bind(key)
    .fetch_optional(db)
    .await
    .map_err(err)?;
    raw.map(|s| serde_json::from_str(&s).map_err(err))
        .transpose()
}

pub(super) async fn detail(
    db: &mut SqliteConnection,
    w: &str,
    state: &mut Company,
    id: &str,
) -> Answer<()> {
    let position: Option<i64> = sqlx::query_scalar(
        "SELECT position FROM workspace_records
         WHERE slug=? AND kind='runs' AND record_id=? ORDER BY position DESC LIMIT 1",
    )
    .bind(w)
    .bind(id)
    .fetch_optional(&mut *db)
    .await
    .map_err(err)?;
    let Some(position) = position else {
        // Keep missing-ID and malformed-request errors in the shared builder.
        return Ok(());
    };
    let runs = selected_rows(db, w, "runs", &[position], |r: &Run| &r.id).await?;
    let agent = &runs[0].agent;
    if let Some(connection) = field(db, w, "connections", agent).await? {
        state.connections.insert(agent.clone(), connection);
    }
    if let Some(receipt) = field(db, w, "transmissions", id).await? {
        state.transmissions.insert(id.into(), receipt);
    }
    if let Some(skill) = field::<String>(db, w, "bindings", id).await? {
        let bound = crate::skill_set::run_ids(&runs[0], &skill).collect::<Vec<_>>();
        // Keep every reviewed revision for the historical binding. A current
        // agent setting or a newer unreviewed revision cannot replace it.
        let positions: Vec<i64> = sqlx::query_scalar(
            "SELECT position FROM workspace_records
             WHERE slug=? AND kind='skills' AND record_id IN (SELECT value FROM json_each(?))
             AND json_extract(payload,'$.reviewed')=1
             ORDER BY position",
        )
        .bind(w)
        .bind(json!(bound).to_string())
        .fetch_all(&mut *db)
        .await
        .map_err(err)?;
        state.data.skills = selected_rows(db, w, "skills", &positions, |s: &Skill| &s.id).await?;
        state.bindings.insert(id.into(), skill);
    }
    let positions: Vec<i64> = sqlx::query_scalar(
        "SELECT position FROM workspace_records INDEXED BY attempts_by_run
         WHERE slug=? AND kind='attempts' AND json_extract(payload,'$.run')=? ORDER BY position",
    )
    .bind(w)
    .bind(id)
    .fetch_all(&mut *db)
    .await
    .map_err(err)?;
    state.attempts = attempts(db, w, &positions).await?;
    state.data.runs = runs;
    Ok(())
}
