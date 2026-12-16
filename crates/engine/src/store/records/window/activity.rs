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

    // Probe the index from the short page, never from the entire history.
    // Ordering and deduplication follow the complete projection's link set.
    let keys: Vec<_> = runs.iter().map(|r| (&r.id, r.attempt)).collect();
    let requested = serde_json::to_string(&keys).map_err(err)?;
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
    state.attempts = attempts(db, w, &positions).await?;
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
    for (id, raw) in entries {
        state
            .transmissions
            .insert(id, serde_json::from_str(&raw).map_err(err)?);
    }
    state.data.runs = runs;
    Ok(())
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
        // Keep every reviewed revision for the historical binding. A current
        // agent setting or a newer unreviewed revision cannot replace it.
        let positions: Vec<i64> = sqlx::query_scalar(
            "SELECT position FROM workspace_records
             WHERE slug=? AND kind='skills' AND record_id=? AND json_extract(payload,'$.reviewed')=1
             ORDER BY position",
        )
        .bind(w)
        .bind(&skill)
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
