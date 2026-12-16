//! Search input for the existing redacted owner index. Load typed primary
//! collections in storage order, with no draft receipts or attempt history.
use super::*;

pub(super) async fn collection<T: serde::de::DeserializeOwned>(
    db: &mut SqliteConnection,
    w: &str,
    kind: &str,
) -> Answer<Vec<T>> {
    let mut items = Vec::new();
    loop {
        // Each batch is already restricted to a single collection. Aggregate
        // the ordered range directly without a temporary grouping tree.
        let batch: Option<Batch> = sqlx::query_as(
            "SELECT ? AS kind,count(*) AS n,max(position) AS last,group_concat(payload,',') AS payloads
             FROM (SELECT position,payload FROM workspace_records
                   WHERE slug=? AND kind=? AND position>=?
                   ORDER BY position LIMIT ?)
             HAVING count(*)>0",
        )
        .bind(kind)
        .bind(w)
        .bind(kind)
        .bind(items.len() as i64)
        .bind(BATCH_SIZE)
        .fetch_optional(&mut *db)
        .await
        .map_err(err)?;
        let Some(batch) = batch else { break };
        batch.append(&mut items)?;
        if batch.n < BATCH_SIZE {
            break;
        }
    }
    Ok(items)
}

pub(super) async fn read(
    db: &mut SqliteConnection,
    w: &str,
    state: &mut Company,
    runs_only: bool,
) -> Answer<()> {
    state.data.runs = collection(db, w, "runs").await?;
    if runs_only {
        return Ok(());
    }
    state.data.tasks = collection(db, w, "tasks").await?;
    state.data.agents = collection(db, w, "agents").await?;
    state.data.messages = collection(db, w, "messages").await?;
    state.data.skills = collection(db, w, "skills").await?;
    state.data.notes = collection(db, w, "notes").await?;
    state.data.schedules = collection(db, w, "schedules").await?;
    state.board.flows = collection(db, w, "flows").await?;
    state.board.posts = collection(db, w, "posts").await?;

    // Both maps participate in the normal skill link selection. Company::view
    // supplements the stored digests with the currently reviewed revisions.
    let fields: Vec<(String, String, String)> = sqlx::query_as(
        "SELECT kind,field,payload FROM workspace_fields
         WHERE slug=? AND kind IN ('reviewed_skills','snapshot_pins')",
    )
    .bind(w)
    .fetch_all(db)
    .await
    .map_err(err)?;
    for (kind, key, payload) in fields {
        if kind == "reviewed_skills" {
            state
                .reviewed_skills
                .insert(key, serde_json::from_str(&payload).map_err(err)?);
        } else {
            state
                .snapshot_pins
                .insert(key, serde_json::from_str(&payload).map_err(err)?);
        }
    }
    Ok(())
}
