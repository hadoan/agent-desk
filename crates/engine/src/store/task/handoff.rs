//! Handoffs share the task command's version check, write transaction and audit.
use super::*;
use sqlx::SqliteConnection;

const INVALID: &str = "storage or format error";

pub(in crate::store) async fn prior(
    db: &mut SqliteConnection,
    w: &str,
    task: &str,
    count: i64,
) -> Answer<Vec<Message>> {
    // Refuse to append at a stale position. This tail lookup uses the
    // (slug,kind,position) primary key independently of message size.
    let last: Option<i64> = sqlx::query_scalar(
        "SELECT position FROM workspace_records WHERE slug=? AND kind='messages'
         ORDER BY position DESC LIMIT 1",
    )
    .bind(w)
    .fetch_optional(&mut *db)
    .await
    .map_err(err)?;
    if last.unwrap_or(-1).checked_add(1) != Some(count) || count == i64::MAX {
        return Err(INVALID.into());
    }
    let rows: Vec<(String, String)> = sqlx::query_as(
        "SELECT record_id,payload FROM workspace_records INDEXED BY messages_by_task
         WHERE slug=? AND kind='messages' AND json_extract(payload,'$.task')=?
         ORDER BY position DESC LIMIT ?",
    )
    .bind(w)
    .bind(task)
    .bind(MAX_HANDOFFS as i64)
    .fetch_all(db)
    .await
    .map_err(err)?;
    rows.into_iter()
        .rev()
        .map(|(id, body)| {
            let message: Message = serde_json::from_str(&body).map_err(err)?;
            if message.id != id || message.task != task {
                return Err(INVALID.into());
            }
            Ok(message)
        })
        .collect()
}

pub(super) async fn append(
    db: &mut SqliteConnection,
    w: &str,
    position: i64,
    revision: i64,
    message: &Message,
) -> Answer<()> {
    // Keep the canonical JSON representation used by aggregate saves.
    let payload = serde_json::to_value(message).map_err(err)?.to_string();
    sqlx::query(
        "INSERT INTO workspace_records(slug,kind,position,record_id,payload,revision)
         VALUES(?,'messages',?,?,?,?)",
    )
    .bind(w)
    .bind(position)
    .bind(&message.id)
    .bind(payload)
    .bind(revision)
    .execute(&mut *db)
    .await
    .map_err(err)?;
    let changed = sqlx::query(
        "UPDATE workspace_layout SET counts=json_set(counts,'$.messages',?)
         WHERE slug=? AND json_extract(counts,'$.messages')=?",
    )
    .bind(position + 1)
    .bind(w)
    .bind(position)
    .execute(db)
    .await
    .map_err(err)?;
    if changed.rows_affected() != 1 {
        return Err(INVALID.into());
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn fixture(slug: &str, count: usize) -> Answer<Company> {
        let mut state = Company::create(slug, &Args::from([("template".into(), "blank".into())]))?;
        // Simulate an older directory with an inactive entry before a live one.
        for (id, status) in [
            ("team", "inactive"),
            ("away", "inactive"),
            ("team", "active"),
        ] {
            state.data.agents.push(Agent {
                id: id.into(),
                status: status.into(),
                kind: "human".into(),
                ..Default::default()
            });
        }
        state.data.tasks = (0..count)
            .map(|i| Task {
                id: format!("t-{i}"),
                title: format!("Title {i}"),
                owner: "owner".into(),
                status: if i == 0 { "done" } else { "open" }.into(),
                ..Default::default()
            })
            .collect();
        Ok(state)
    }

    fn handoff(task: &str, agent: &str) -> Request {
        Request {
            workspace: "lab".into(),
            action: "handoff".into(),
            args: Args::from([
                ("task".into(), task.into()),
                ("agent".into(), agent.into()),
                ("text".into(), "Hà Nội · Straße".into()),
                ("due".into(), "Friday".into()),
            ]),
        }
    }

    #[tokio::test]
    async fn handoff_appends_one_message_and_claims_one_task_in_one_revision() -> Answer<()> {
        let root = tempfile::tempdir().unwrap();
        let reader = Desk::at(root.path().to_owned(), || 0).await?;
        for w in ["lab", "other"] {
            reader
                .save(w, 0, &mut fixture(w, 200)?, "init", "owner", 0)
                .await?;
        }
        let writer = Desk::at(root.path().to_owned(), || 42).await?;
        assert!(
            writer
                .as_member(handoff("t-199", "team"), "visitor")
                .await
                .is_err()
        );
        assert_eq!(
            writer.call(handoff("t-199", "team")).await?,
            json!({"ok":true})
        );
        let delta = reader.task_delta("lab", 1, 2).await?.unwrap();
        assert_eq!(delta.tasks.len(), 1);
        assert_eq!(delta.tasks[0].0, 199);
        let task = &delta.tasks[0].1;
        assert_eq!(task.owner, "team");
        assert_eq!(task.status, "claimed");
        assert_eq!(task.title, "Title 199");
        assert_eq!(delta.message_count, 1);
        assert_eq!(delta.messages.len(), 1);
        assert_eq!(delta.messages[0].0, 0);
        let m = &delta.messages[0].1;
        assert!(!m.id.is_empty());
        assert_eq!(m.task, "t-199");
        assert_eq!(m.agent, "team");
        assert_eq!(m.text, "Hà Nội · Straße");
        assert_eq!(m.due, "Friday");
        assert!(!m.ack);
        // Same recipient appends normally without dirtying the task again.
        writer.call(handoff("t-199", "team")).await?;
        let second = reader.task_delta("lab", 2, 3).await?.unwrap();
        assert!(second.tasks.is_empty());
        assert_eq!(second.message_count, 2);
        assert_eq!(second.messages.len(), 1);
        assert_eq!(second.messages[0].0, 1);
        assert_ne!(second.messages[0].1.id, m.id);
        let (state, v) = reader.load("lab").await?.unwrap();
        assert_eq!(v, 3);
        assert_eq!(json!(state.data.messages), json!([m, second.messages[0].1]));
        let audit: i64 = sqlx::query_scalar(
            "SELECT count(*) FROM audit WHERE slug='lab' AND actor='owner'
             AND action='handoff' AND at=42 AND version BETWEEN 2 AND 3",
        )
        .fetch_one(&reader.pool)
        .await
        .map_err(err)?;
        assert_eq!(audit, 2);
        let (other, v) = reader.load("other").await?.unwrap();
        assert_eq!(v, 1);
        assert!(other.data.messages.is_empty());
        assert_eq!(other.data.tasks[199].owner, "owner");
        Ok(())
    }

    #[tokio::test]
    async fn active_member_and_task_bound_match_the_domain_even_with_archived_handoffs()
    -> Answer<()> {
        let root = tempfile::tempdir().unwrap();
        let desk = Desk::at(root.path().to_owned(), || 0).await?;
        let mut state = fixture("lab", 200)?;
        state.data.messages = (0..MAX_HANDOFFS * 2 - 1)
            .map(|i| Message {
                id: format!("old-{i}"),
                task: if i % 2 == 0 { "t-2" } else { "t-1" }.into(),
                ack: true,
                ..Default::default()
            })
            .collect();
        desk.save("lab", 0, &mut state, "init", "owner", 0).await?;
        let mut blank = handoff("t-1", "team");
        blank.args.insert("text".into(), "   ".into());
        for command in [
            handoff("t-1", "away"),
            handoff("", "team"),
            handoff("missing", "team"),
            handoff("t-0", "team"),
            handoff("t-2", "team"),
            blank,
        ] {
            let expected = state
                .apply(Action::Handoff, &command.args, 0, "owner")
                .unwrap_err();
            assert_eq!(desk.call(command).await.unwrap_err(), expected);
        }
        assert_eq!(desk.snapshot_version("lab").await?, 1);
        desk.call(handoff("t-1", "team")).await?;
        assert_eq!(
            desk.call(handoff("t-1", "owner")).await.unwrap_err(),
            "handoff blocked"
        );
        let (after, v) = desk.load("lab").await?.unwrap();
        assert_eq!(v, 2);
        assert_eq!(after.data.tasks[1].owner, "team");
        assert_eq!(after.data.tasks[2].owner, "owner");
        assert_eq!(after.data.messages.len(), MAX_HANDOFFS * 2);
        assert_eq!(after.data.messages.iter().filter(|m| !m.ack).count(), 1);
        Ok(())
    }

    #[tokio::test]
    async fn competing_transfers_share_one_remaining_slot_and_one_revision() -> Answer<()> {
        let root = tempfile::tempdir().unwrap();
        let a = Desk::at(root.path().to_owned(), || 0).await?;
        let b = Desk::at(root.path().to_owned(), || 0).await?;
        let mut state = fixture("lab", 200)?;
        state.data.messages = (0..MAX_HANDOFFS - 1)
            .map(|i| Message {
                id: format!("prior-{i}"),
                task: "t-1".into(),
                ack: true,
                ..Default::default()
            })
            .collect();
        a.save("lab", 0, &mut state, "init", "owner", 0).await?;
        let (one, two) = tokio::join!(
            a.call(handoff("t-1", "team")),
            b.call(handoff("t-1", "owner"))
        );
        assert_ne!(one.is_ok(), two.is_ok());
        let winner = if one.is_ok() { "team" } else { "owner" };
        let (after, version) = b.load("lab").await?.unwrap();
        assert_eq!(version, 2);
        assert_eq!(after.data.tasks[1].owner, winner);
        assert_eq!(after.data.tasks[1].status, "claimed");
        assert_eq!(after.data.messages.len(), MAX_HANDOFFS);
        assert_eq!(after.data.messages.last().unwrap().agent, winner);
        let delta = a.task_delta("lab", 1, 2).await?.unwrap();
        assert_eq!(delta.tasks.len(), 1);
        assert_eq!(delta.messages.len(), 1);
        assert_eq!(delta.tasks[0].1.owner, delta.messages[0].1.agent);
        assert_eq!(delta.messages[0].0, MAX_HANDOFFS - 1);
        assert_eq!(delta.message_count, MAX_HANDOFFS);
        Ok(())
    }

    #[tokio::test]
    async fn audit_failure_rolls_back_both_rows_and_message_membership() -> Answer<()> {
        let root = tempfile::tempdir().unwrap();
        let desk = Desk::at(root.path().to_owned(), || 0).await?;
        desk.save("lab", 0, &mut fixture("lab", 200)?, "init", "owner", 0)
            .await?;
        sqlx::query(
            "CREATE TRIGGER reject_handoff BEFORE INSERT ON audit WHEN NEW.action='handoff'
                         BEGIN SELECT RAISE(ABORT,'rollback'); END",
        )
        .execute(&desk.pool)
        .await
        .map_err(err)?;
        assert!(desk.call(handoff("t-10", "team")).await.is_err());
        let (state, v) = desk.load("lab").await?.unwrap();
        assert_eq!(v, 1);
        assert_eq!(state.data.tasks[10].owner, "owner");
        assert_eq!(state.data.tasks[10].status, "open");
        assert!(state.data.messages.is_empty());
        let summary: i64 =
            sqlx::query_scalar("SELECT count(*) FROM message_summary WHERE slug='lab'")
                .fetch_one(&desk.pool)
                .await
                .map_err(err)?;
        assert_eq!(summary, 0);
        Ok(())
    }

    #[tokio::test]
    async fn handoff_requires_bound_normalized_storage_without_settlement() -> Answer<()> {
        let root = tempfile::tempdir().unwrap();
        let desk = Desk::at(root.path().to_owned(), || 0).await?;
        let args = handoff("t-1", "team").args;
        desk.save("lab", 0, &mut fixture("lab", 2)?, "init", "owner", 0)
            .await?;
        assert!(
            desk.update_task("lab", Action::Handoff, &args)
                .await?
                .is_none()
        );
        desk.call(handoff("t-1", "team")).await?;
        let mut state = fixture("lab", 200)?;
        let run = Run {
            id: "running".into(),
            attempt: 1,
            status: "running".into(),
            ..Default::default()
        };
        state
            .attempts
            .push(execution::Attempt::start(&run, 0, String::new()));
        state.data.runs.push(run);
        desk.save("lab", 2, &mut state, "start", "owner", 0).await?;
        assert!(
            desk.update_task("lab", Action::Handoff, &args)
                .await?
                .is_none()
        );
        desk.call(handoff("t-1", "team")).await?;
        assert!(desk.task_delta("lab", 3, 4).await?.is_none());
        desk.save("lab", 4, &mut fixture("lab", 200)?, "restore", "owner", 0)
            .await?;
        sqlx::query("UPDATE spaces SET snapshot=json_set(snapshot,'$.board.workspace','other') WHERE slug='lab'")
            .execute(&desk.pool).await.map_err(err)?;
        assert!(
            desk.update_task("lab", Action::Handoff, &args)
                .await?
                .is_none()
        );
        assert_eq!(
            desk.call(handoff("t-1", "team")).await.unwrap_err(),
            "board workspace mismatch"
        );
        assert_eq!(desk.snapshot_version("lab").await?, 5);
        Ok(())
    }
}
