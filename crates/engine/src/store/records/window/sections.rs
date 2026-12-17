//! Section-specific inputs to the normal masked owner projection. Filtering,
//! display order and transport boundaries stay in the shared page builder.
use super::*;

// Restore only maps that can contribute to the requested response. In
// particular, a note list does not include revision or retention records.
pub(super) async fn fields(
    db: &mut SqliteConnection,
    w: &str,
    selection: &Selection,
    root: &mut Value,
) -> Answer<()> {
    let rows: Vec<(String, String, String)> = match selection {
        Selection::Skills => sqlx::query_as(
            "SELECT kind,field,payload FROM workspace_fields
             WHERE slug=? AND kind IN ('reviewed_skills','snapshot_pins')
               AND field IN (SELECT record_id FROM workspace_records
                             WHERE slug=? AND kind='skills')",
        )
        .bind(w)
        .bind(w),
        Selection::Roster(Some(id)) => sqlx::query_as(
            "SELECT kind,field,payload FROM workspace_fields
             WHERE slug=? AND kind='grants' AND field=?",
        )
        .bind(w)
        .bind(id),
        Selection::Note(id) => sqlx::query_as(
            "SELECT kind,field,payload FROM workspace_fields
             WHERE slug=? AND kind IN ('note_versions','retention','review_dates') AND field=?",
        )
        .bind(w)
        .bind(id),
        Selection::Settings => sqlx::query_as(
            "SELECT kind,field,payload FROM workspace_fields
             WHERE slug=? AND kind IN ('connections','local_slots','roles')
             UNION ALL
             SELECT kind,field,payload FROM workspace_fields
             WHERE slug=? AND kind='tool_receipts' AND json_extract(payload,'$.tool')='echo'",
        )
        .bind(w)
        .bind(w),
        _ => return Ok(()),
    }
    .fetch_all(&mut *db)
    .await
    .map_err(err)?;
    for (kind, key, payload) in rows {
        let target = if kind == "roles" {
            &mut root["ledger"]["roles"]
        } else {
            &mut root[&kind]
        };
        target
            .as_object_mut()
            .ok_or(INVALID)?
            .insert(key, serde_json::from_str(&payload).map_err(err)?);
    }

    // Ledger::view also lists agents with only released or past charges,
    // using the workspace limits if there is no explicit role override.
    // Preserve that membership via the covering index, without fetching a
    // historical charge. Only the read-only projection gets these defaults.
    if matches!(selection, Selection::Settings) && !root["ledger"]["workspace"].is_null() {
        let agents: Vec<String> = sqlx::query_scalar(
            "SELECT DISTINCT json_extract(payload,'$.agent')
             FROM workspace_fields INDEXED BY ledger_agent WHERE slug=? AND kind='entries'",
        )
        .bind(w)
        .fetch_all(db)
        .await
        .map_err(err)?;
        let defaults = root["ledger"]["workspace"].clone();
        let roles = root["ledger"]["roles"].as_object_mut().ok_or(INVALID)?;
        for id in agents {
            roles.entry(id).or_insert_with(|| defaults.clone());
        }
    }
    Ok(())
}

pub(super) async fn note(db: &mut SqliteConnection, w: &str, id: &str) -> Answer<Vec<Note>> {
    let positions: Vec<i64> = sqlx::query_scalar(
        "SELECT position FROM workspace_records
         WHERE slug=? AND kind='notes' AND record_id=? ORDER BY position",
    )
    .bind(w)
    .bind(id)
    .fetch_all(&mut *db)
    .await
    .map_err(err)?;
    selected_rows(db, w, "notes", &positions, |n: &Note| &n.id).await
}

pub(super) async fn settings(
    db: &mut SqliteConnection,
    w: &str,
    state: &mut Company,
) -> Answer<()> {
    // Every task ID is a permission scope. Keep original row sizes for
    // multipart accounting even though settings::trim removes most strings.
    state.data.tasks = search::collection(db, w, "tasks").await?;
    state.data.agents = search::collection(db, w, "agents").await?;
    // The policy picker uses only the first stored revision for each ID.
    let skills: Vec<i64> = sqlx::query_scalar(
        "SELECT min(position) FROM workspace_records INDEXED BY record_identity
         WHERE slug=? AND kind='skills' AND record_id<>'' GROUP BY record_id ORDER BY min(position)",
    )
    .bind(w)
    .fetch_all(&mut *db)
    .await
    .map_err(err)?;
    state.data.skills = selected_rows(db, w, "skills", &skills, |s: &Skill| &s.id).await?;
    let schedules: Vec<i64> = sqlx::query_scalar(
        "SELECT position FROM workspace_records
         WHERE slug=? AND kind='schedules' AND json_extract(payload,'$.enabled')=1
           AND json_extract(payload,'$.task')<>'' ORDER BY position",
    )
    .bind(w)
    .fetch_all(&mut *db)
    .await
    .map_err(err)?;
    state.data.schedules =
        selected_rows(db, w, "schedules", &schedules, |s: &Schedule| &s.id).await?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[tokio::test]
    async fn section_reads_skip_unrelated_archive_payloads_and_preserve_role_totals() -> Answer<()>
    {
        let root = tempfile::tempdir().unwrap();
        let desk = Desk::at(root.path().to_owned(), || 0).await?;
        let mut state = Company::create("desk", &Args::from([("template".into(), "demo".into())]))?;
        let run = Run {
            id: "archive".into(),
            status: "succeeded".into(),
            attempt: 1,
            ..Default::default()
        };
        let mut attempt = crate::execution::Attempt::start(&run, 0, String::new());
        attempt.finish(1, crate::execution::Outcome::Succeeded)?;
        state.attempts.push(attempt);
        state.data.runs.push(run);
        state.data.messages = (0..128)
            .map(|n| Message {
                id: format!("m{n}"),
                ack: true,
                ..Default::default()
            })
            .collect();
        state.data.notes.push(Note {
            id: "keep".into(),
            ..Default::default()
        });
        state.note_versions.insert("keep".into(), 5);
        state.note_versions.insert("other".into(), 9);
        state.ledger = serde_json::from_value(json!({
            "currency":"USD","workspace":{"monthly":500,"per_run":50,"alert_percent":80},
            "roles":{"custom":{"monthly":80,"per_run":20,"alert_percent":75}},
            "entries":{
                "past":{"agent":"historic","month":"1969-12","bound":30,"charge":{"Settled":29}},
                "released":{"agent":"retired","month":"1970-01","bound":15,"charge":{"Released":"unused"}},
                "hold":{"agent":"custom","month":"1969-12","bound":10,"charge":"Unknown"},
                "paid":{"agent":"current","month":"1970-01","bound":9,"charge":{"Settled":7}}
            }
        })).unwrap();
        desk.save("desk", 0, &mut state, "init", "owner", 0).await?;
        let expected = state.ledger.view(0);

        // Still valid SQLite JSON, but incompatible with the archived Rust
        // types. A fallback to a full snapshot or a broad map read must fail.
        for statement in [
            "UPDATE workspace_records SET payload=json_set(payload,'$.id',false)
             WHERE slug='desk' AND kind IN ('runs','messages')",
            "UPDATE workspace_records SET payload=json_set(payload,'$.number','bad')
             WHERE slug='desk' AND kind='attempts'",
            "UPDATE workspace_fields SET payload='false'
             WHERE slug='desk' AND kind='note_versions' AND field='other'",
            "UPDATE workspace_fields SET payload=json_set(payload,'$.bound','bad')
             WHERE slug='desk' AND kind='entries' AND field IN ('past','released')",
        ] {
            let result = sqlx::query(statement)
                .execute(&desk.pool)
                .await
                .map_err(err)?;
            assert!(result.rows_affected() > 0);
        }
        assert!(desk.load("desk").await.is_err());
        for selection in [
            Selection::Skills,
            Selection::Outbox,
            Selection::Workflows,
            Selection::Settings,
            Selection::Memory,
            Selection::Note("keep".into()),
        ] {
            let window = desk
                .load_window("desk", 1, "1970-01", &selection)
                .await?
                .unwrap();
            let partial = window.state;
            assert!(partial.data.runs.is_empty());
            assert!(partial.attempts.is_empty());
            assert!(partial.data.messages.is_empty());
            assert_eq!(partial.ledger.view(0)["workspace"], expected["workspace"]);
            if selection == Selection::Settings {
                assert_eq!(partial.ledger.view(0), expected);
                assert_eq!(partial.data.tasks.len(), state.data.tasks.len());
            } else {
                assert!(partial.data.tasks.is_empty());
            }
            if matches!(selection, Selection::Note(_)) {
                assert_eq!(partial.note_versions, BTreeMap::from([("keep".into(), 5)]));
            } else {
                assert!(partial.note_versions.is_empty());
            }
        }
        Ok(())
    }
}
