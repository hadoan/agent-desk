use super::*;

impl Desk {
    // Only the owner route can enter this method. Other actors and workspaces
    // requiring workflow or attempt settlement go through the full aggregate.
    pub(crate) async fn acknowledge(&self, w: &str, args: &Args) -> Answer<Option<Value>> {
        let mut read = self.pool.begin().await.map_err(err)?;
        let head: Option<(i64, i64)> = sqlx::query_as(
            "SELECT version,json_extract(counts,'$.messages') FROM spaces
             JOIN workspace_layout USING(slug) WHERE slug=? AND task_safe=1
             AND json_extract(snapshot,'$.workspace')=slug
             AND json_extract(snapshot,'$.board.workspace')=slug",
        )
        .bind(w)
        .fetch_optional(&mut *read)
        .await
        .map_err(err)?;
        let Some((version, count)) = head else {
            return Ok(None);
        };
        let id = get(args, "id");
        let record: Option<(i64, String)> = sqlx::query_as(
            "SELECT position,payload FROM workspace_records
             WHERE slug=? AND kind='messages' AND record_id=? ORDER BY position LIMIT 1",
        )
        .bind(w)
        .bind(id)
        .fetch_optional(&mut *read)
        .await
        .map_err(err)?;
        read.commit().await.map_err(err)?;

        let mut state = Company::default();
        let change = if let Some((position, raw)) = record {
            let message: Message = serde_json::from_str(&raw).map_err(err)?;
            if message.id != id || position >= count {
                return Err("storage or format error".into());
            }
            let changed = !message.ack;
            state.data.messages.push(message);
            changed.then_some(position)
        } else {
            None
        };
        let time = (self.clock)();
        let reply = state.apply(Action::Ack, args, time, "owner")?;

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
        // A repeated acknowledgement still has an audit entry and advances
        // the workspace version, but it does not dirty the message index.
        if let Some(position) = change {
            let message = state
                .data
                .messages
                .first()
                .ok_or("storage or format error")?;
            let payload = serde_json::to_value(message).map_err(err)?.to_string();
            let changed = sqlx::query(
                "UPDATE workspace_records SET payload=?,revision=?
                 WHERE slug=? AND kind='messages' AND position=? AND record_id=?",
            )
            .bind(payload)
            .bind(version + 1)
            .bind(w)
            .bind(position)
            .bind(id)
            .execute(&mut *tx)
            .await
            .map_err(err)?;
            if changed.rows_affected() != 1 {
                return Err("storage or format error".into());
            }
        }
        Self::audit(&mut tx, w, version, "owner", Action::Ack.name(), time).await?;
        tx.commit().await.map_err(err)?;
        Ok(Some(reply))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn ack(id: &str) -> Request {
        Request {
            workspace: "lab".into(),
            action: "ack".into(),
            args: Args::from([("id".into(), id.into())]),
        }
    }

    fn fixture(slug: &str, count: usize) -> Answer<Company> {
        let mut state = Company::create(slug, &Args::from([("template".into(), "blank".into())]))?;
        state.data.messages = (0..count)
            .map(|i| Message {
                id: format!("msg-{i}"),
                text: format!("{slug} Straße {i}"),
                ..Default::default()
            })
            .collect();
        Ok(state)
    }

    #[tokio::test]
    async fn acknowledgements_coalesce_and_preserve_scope_after_reopening() -> Answer<()> {
        let root = tempfile::tempdir().unwrap();
        let reader = Desk::at(root.path().to_owned(), || 0).await?;
        for slug in ["lab", "other"] {
            reader
                .save(slug, 0, &mut fixture(slug, 260)?, "init", "owner", 0)
                .await?;
        }
        let writer = Desk::at(root.path().to_owned(), || 42).await?;
        assert!(writer.as_member(ack("msg-1"), "visitor").await.is_err());
        assert_eq!(
            writer.call(ack("missing")).await.unwrap_err(),
            "unknown message"
        );
        assert_eq!(reader.snapshot_version("lab").await?, 1);
        for id in ["msg-259", "msg-1", "msg-259"] {
            assert_eq!(writer.call(ack(id)).await?, json!({"ok":true}));
        }
        let delta = reader.task_delta("lab", 1, 4).await?.unwrap();
        assert!(delta.tasks.is_empty());
        let changed: Vec<_> = delta
            .messages
            .iter()
            .map(|(i, m)| (*i, m.id.as_str(), m.ack))
            .collect();
        assert_eq!(changed, [(1, "msg-1", true), (259, "msg-259", true)]);
        assert_eq!(delta.messages[1].1.text, "lab Straße 259");
        assert!(
            reader
                .task_delta("lab", 3, 4)
                .await?
                .unwrap()
                .messages
                .is_empty()
        );
        assert!(reader.task_delta("lab", 1, 3).await?.is_none());
        let audits: i64 = sqlx::query_scalar(
            "SELECT count(*) FROM audit WHERE slug='lab' AND actor='owner'
             AND action='ack' AND at=42 AND version BETWEEN 2 AND 4",
        )
        .fetch_one(&reader.pool)
        .await
        .map_err(err)?;
        assert_eq!(audits, 3);
        let (other, version) = reader.load("other").await?.unwrap();
        assert_eq!(version, 1);
        assert!(other.data.messages.iter().all(|m| !m.ack));

        // A general write may reorder messages. Never patch across this fence.
        let (mut current, version) = writer.load("lab").await?.unwrap();
        assert!(current.data.messages[1].ack && current.data.messages[259].ack);
        current.data.messages.reverse();
        writer
            .save("lab", version, &mut current, "restore", "owner", 43)
            .await?;
        assert!(reader.task_delta("lab", 1, 5).await?.is_none());
        Ok(())
    }

    #[tokio::test]
    async fn failed_audit_rolls_back_acknowledgement_and_membership() -> Answer<()> {
        let root = tempfile::tempdir().unwrap();
        let desk = Desk::at(root.path().to_owned(), || 0).await?;
        desk.save("lab", 0, &mut fixture("lab", 200)?, "init", "owner", 0)
            .await?;
        sqlx::query(
            "CREATE TRIGGER reject_ack BEFORE INSERT ON audit WHEN NEW.action='ack'
             BEGIN SELECT RAISE(ABORT,'rollback'); END",
        )
        .execute(&desk.pool)
        .await
        .map_err(err)?;
        assert!(desk.call(ack("msg-1")).await.is_err());
        let (state, version) = desk.load("lab").await?.unwrap();
        assert_eq!(version, 1);
        assert!(!state.data.messages[1].ack);
        let changed: i64 = sqlx::query_scalar(
            "SELECT count(*) FROM message_summary JOIN workspace_records USING(slug,kind,position)
             WHERE slug='lab' AND (ack=1 OR revision<>1)",
        )
        .fetch_one(&desk.pool)
        .await
        .map_err(err)?;
        assert_eq!(changed, 0);
        Ok(())
    }

    #[tokio::test]
    async fn inline_and_unsettled_workspaces_use_the_aggregate() -> Answer<()> {
        let root = tempfile::tempdir().unwrap();
        let desk = Desk::at(root.path().to_owned(), || 0).await?;
        let args = ack("msg-1").args;
        desk.save("lab", 0, &mut fixture("lab", 2)?, "init", "owner", 0)
            .await?;
        assert!(desk.acknowledge("lab", &args).await?.is_none());
        desk.call(ack("msg-1")).await?;
        assert!(desk.load("lab").await?.unwrap().0.data.messages[1].ack);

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
        assert!(desk.acknowledge("lab", &args).await?.is_none());
        desk.call(ack("msg-1")).await?;
        let (after, version) = desk.load("lab").await?.unwrap();
        assert!(after.data.messages[1].ack);
        assert!(after.attempts[0].ended.is_none());
        assert!(desk.task_delta("lab", 3, version).await?.is_none());

        let mut workflow = fixture("lab", 200)?;
        workflow.apply(
            Action::FlowCreate,
            &Args::from([
                ("name".into(), "Review".into()),
                (
                    "steps".into(),
                    json!([{
                        "id":"review","title":"Review","actor":"owner","gate":true
                    }])
                    .to_string(),
                ),
            ]),
            0,
            "owner",
        )?;
        desk.save("lab", version, &mut workflow, "flow_create", "owner", 0)
            .await?;
        assert!(desk.acknowledge("lab", &args).await?.is_none());
        desk.call(ack("msg-1")).await?;
        let (after, latest) = desk.load("lab").await?.unwrap();
        assert!(after.data.messages[1].ack);
        assert_eq!(json!(after.board.flows), json!(workflow.board.flows));
        assert!(desk.task_delta("lab", version + 1, latest).await?.is_none());
        Ok(())
    }
}
