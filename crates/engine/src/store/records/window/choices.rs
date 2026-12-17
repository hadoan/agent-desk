//! Read only the choice lists consumed by the member and schedule editors.
//! Keep payloads, attempt evidence and private notes in their detail views.
use super::*;

pub(super) async fn load(
    db: &mut SqliteConnection,
    w: &str,
    selection: &Selection,
    state: &mut Company,
) -> Answer<()> {
    for a in &mut state.data.agents {
        *a = Agent {
            id: std::mem::take(&mut a.id),
            kind: std::mem::take(&mut a.kind),
            ..Default::default()
        };
    }
    let Selection::Roster(member) = selection else {
        let ids: Vec<String> =
            sqlx::query_scalar("SELECT record_id FROM task_summary WHERE slug=? ORDER BY position")
                .bind(w)
                .fetch_all(&mut *db)
                .await
                .map_err(err)?;
        state.data.tasks = ids
            .into_iter()
            .map(|id| Task {
                id,
                ..Default::default()
            })
            .collect();
        return Ok(());
    };
    let skills: Vec<String> = sqlx::query_scalar(
        "SELECT json_extract(payload,'$.id') FROM workspace_records
         WHERE slug=? AND kind='skills' AND json_extract(payload,'$.reviewed')=1 ORDER BY position",
    )
    .bind(w)
    .fetch_all(&mut *db)
    .await
    .map_err(err)?;
    state.data.skills = skills
        .into_iter()
        .map(|id| Skill {
            id,
            reviewed: true,
            ..Default::default()
        })
        .collect();
    let Some(id) = member else { return Ok(()) };
    if !state.data.agents.iter().any(|a| a.id == *id) {
        return Err("unknown agent".into());
    }
    let tasks: Vec<(String, String)> = sqlx::query_as(
        "SELECT record_id,json_extract(payload,'$.title') FROM workspace_records
         WHERE slug=? AND kind='tasks' AND json_extract(payload,'$.owner')=? ORDER BY position",
    )
    .bind(w)
    .bind(id)
    .fetch_all(&mut *db)
    .await
    .map_err(err)?;
    state.data.tasks = tasks
        .into_iter()
        .map(|(key, title)| Task {
            id: key,
            title,
            owner: id.clone(),
            ..Default::default()
        })
        .collect();
    // AgentEditor has always used the last appended run, including failed
    // and cancelled work, independent of clock changes and approval state.
    let latest: Option<(String, String)> = sqlx::query_as(
        "SELECT record_id,json_extract(payload,'$.status') FROM workspace_records
         WHERE slug=? AND kind='runs' AND json_extract(payload,'$.agent')=?
         ORDER BY position DESC LIMIT 1",
    )
    .bind(w)
    .bind(id)
    .fetch_optional(db)
    .await
    .map_err(err)?;
    if let Some((key, status)) = latest {
        state.data.runs.push(Run {
            id: key,
            status,
            agent: id.clone(),
            ..Default::default()
        });
    }
    Ok(())
}
