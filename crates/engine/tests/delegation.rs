//! Exercise the public handoff protocol against inline and normalized storage.
use contracts::Request;
use engine::{Answer, Desk};
use serde_json::{Value, json};
use sqlx::{SqlitePool, sqlite::SqliteConnectOptions};
use tempfile::TempDir;

fn request(action: &str, fields: Value) -> Request {
    Request {
        workspace: "lab".into(),
        action: action.into(),
        args: serde_json::from_value(fields).unwrap(),
    }
}

fn transfer(agent: &str) -> Request {
    request(
        "handoff",
        json!({"task":"job","agent":agent,"text":"Confirm the source"}),
    )
}

fn child(agent: &str, parent: &str) -> Request {
    let mut command = transfer(agent);
    command.args.insert("parent".into(), parent.into());
    command
}

fn latest(state: &Value) -> &Value {
    state["messages"].as_array().unwrap().last().unwrap()
}

async fn state(d: &Desk) -> Answer {
    d.call(request("state", json!({}))).await
}

async fn open(root: &TempDir) -> Answer<Desk> {
    Desk::at(root.path().to_owned(), || 42).await
}

async fn fixture(rows: bool) -> Answer<(TempDir, Desk, SqlitePool)> {
    let root = tempfile::tempdir().unwrap();
    let d = open(&root).await?;
    d.call(request("init", json!({"template":"demo"}))).await?;
    let db = SqlitePool::connect_with(
        SqliteConnectOptions::new().filename(root.path().join("desk.sqlite")),
    )
    .await
    .unwrap();
    // Use the six original fields exactly, as stored by earlier versions.
    let messages: Vec<_> = (0..if rows { 130 } else { 1 })
        .map(|i| {
            json!({
                "id":format!("old-{i}"),
                "task":if i == 0 { "DEMO-1".to_owned() } else { "archive".to_owned() },
                "agent":"cpo", "text":"Earlier note", "due":"", "ack":i != 0
            })
        })
        .collect();
    sqlx::query(
        "UPDATE spaces SET snapshot=json_set(snapshot,'$.data.messages',json(?)) WHERE slug='lab'",
    )
    .bind(json!(messages).to_string())
    .execute(&db)
    .await
    .unwrap();
    d.call(request(
        "task",
        json!({"id":"job","title":"Review","criteria":"List two findings"}),
    ))
    .await?;
    let normalized: bool = sqlx::query_scalar(
        "SELECT EXISTS(SELECT 1 FROM workspace_layout WHERE slug='lab' AND task_safe=1)",
    )
    .fetch_one(&db)
    .await
    .unwrap();
    assert_eq!(normalized, rows);
    Ok((root, d, db))
}

#[tokio::test]
async fn mixed_legacy_and_new_messages_survive_ack_and_restart() -> Answer<()> {
    for rows in [false, true] {
        let (root, d, _db) = fixture(rows).await?;
        d.call(request("ack", json!({"id":"old-0"}))).await?;
        // Earlier messages can be acknowledged but lack a verifiable chain.
        let mut legacy = child("owner", "old-0");
        legacy.args.insert("task".into(), "DEMO-1".into());
        assert!(d.call(legacy).await.is_err());
        let mut first = transfer("cpo");
        first.args.insert("previous".into(), "".into());
        first.args.insert("due".into(), "Friday".into());
        first
            .args
            .insert("evidence".into(), "Brief · Hà Nội §4".into());
        d.call(first).await?;
        let mut expected = latest(&state(&d).await?).clone();
        let id = expected["id"].as_str().unwrap().to_owned();
        assert!(!id.is_empty());
        assert_eq!(expected["sender"], "owner");
        assert_eq!(expected["agent"], "cpo");
        assert_eq!(expected["criteria"], "List two findings");
        assert_eq!(expected["evidence"], "Brief · Hà Nội §4");
        assert_eq!(expected["text"], "Confirm the source");
        assert_eq!(expected["due"], "Friday");
        assert_eq!(expected["ack"], false);
        assert_eq!(expected["correlation"], id);
        assert_eq!(expected["depth"], 1);
        assert!(expected["parent"].is_null());
        d.call(request("ack", json!({"id":id}))).await?;
        expected["ack"] = json!(true);
        drop(d);
        let peer = open(&root).await?;
        let mut follow = child("owner", &id);
        follow.args.insert("previous".into(), "cpo".into());
        follow
            .args
            .insert("criteria".into(), "Approve or return".into());
        peer.call(follow).await?;
        drop(peer);
        let after = state(&open(&root).await?).await?;
        let messages = after["messages"].as_array().unwrap();
        assert_eq!(
            messages[0],
            json!({
                "id":"old-0","task":"DEMO-1","agent":"cpo",
                "text":"Earlier note","due":"","ack":true
            })
        );
        assert_eq!(
            after["events"]
                .as_array()
                .unwrap()
                .iter()
                .filter(|event| event["action"] == "ack" && event["actor"] == "owner")
                .count(),
            2
        );
        assert_eq!(messages[messages.len() - 2], expected);
        let reply = latest(&after);
        assert_eq!(reply["sender"], "cpo");
        assert_eq!(reply["agent"], "owner");
        assert_eq!(reply["criteria"], "Approve or return");
        assert_eq!(reply["depth"], 2);
        assert_eq!(reply["parent"], id);
        assert_eq!(reply["correlation"], id);
        assert_eq!(reply["ack"], false);
        let job = after["tasks"]
            .as_array()
            .unwrap()
            .iter()
            .find(|t| t["id"] == "job")
            .unwrap();
        assert_eq!(job["owner"], "owner");
        assert_eq!(job["status"], "claimed");
        assert_eq!(job["criteria"], "List two findings");
    }
    Ok(())
}

#[tokio::test]
async fn parent_must_be_latest_for_this_task_and_still_owned_by_its_recipient() -> Answer<()> {
    for rows in [false, true] {
        let (_root, d, _db) = fixture(rows).await?;
        d.call(transfer("cpo")).await?;
        let root_id = latest(&state(&d).await?)["id"].as_str().unwrap().to_owned();
        // The same recipient still owns the task, but the prior parent is obsolete.
        d.call(transfer("cpo")).await?;
        let current = latest(&state(&d).await?)["id"].as_str().unwrap().to_owned();
        let mut other = transfer("cpo");
        other.args.insert("task".into(), "DEMO-1".into());
        d.call(other).await?;
        let before = state(&d).await?;
        let foreign = latest(&before)["id"].as_str().unwrap();
        for parent in [&root_id, foreign, "unknown"] {
            assert!(d.call(child("owner", parent)).await.is_err());
        }
        for previous in ["", "owner"] {
            let mut stale = child("owner", &current);
            stale.args.insert("previous".into(), previous.into());
            assert!(d.call(stale).await.is_err());
        }
        assert_eq!(state(&d).await?, before);
        d.call(child("owner", &current)).await?;
        let newest = latest(&state(&d).await?)["id"].as_str().unwrap().to_owned();
        d.call(request("release", json!({"task":"job","agent":"owner"})))
            .await?;
        let released = state(&d).await?;
        assert!(d.call(child("cpo", &newest)).await.is_err());
        assert_eq!(state(&d).await?, released);
    }
    Ok(())
}

#[tokio::test]
async fn depth_eight_and_twelve_total_transfers_are_independent_limits() -> Answer<()> {
    for rows in [false, true] {
        let (_root, d, _db) = fixture(rows).await?;
        d.call(transfer("cpo")).await?;
        let first = latest(&state(&d).await?)["id"].as_str().unwrap().to_owned();
        let mut parent = first.clone();
        for depth in 2..=8 {
            d.call(child(if depth % 2 == 0 { "owner" } else { "cpo" }, &parent))
                .await?;
            let view = state(&d).await?;
            let message = latest(&view);
            assert_eq!(message["correlation"], first);
            assert_eq!(message["parent"], parent);
            assert_eq!(message["depth"], depth);
            parent = message["id"].as_str().unwrap().to_owned();
        }
        let before = state(&d).await?;
        assert!(d.call(child("cpo", &parent)).await.is_err());
        assert_eq!(state(&d).await?, before);
        for _ in 9..=12 {
            d.call(transfer("cpo")).await?;
            let view = state(&d).await?;
            let message = latest(&view);
            assert_eq!(message["correlation"], message["id"]);
            assert_eq!(message["depth"], 1);
        }
        let full = state(&d).await?;
        assert!(d.call(transfer("owner")).await.is_err());
        assert_eq!(state(&d).await?, full);
    }
    Ok(())
}

#[tokio::test]
async fn task_history_preserves_chain_order_and_search_includes_delegation_fields() -> Answer<()> {
    for rows in [false, true] {
        let (root, d, _db) = fixture(rows).await?;
        d.call(request(
            "agent",
            json!({
                "id":"referee","name":"Referee","kind":"agent","status":"active","runtime":"manual"
            }),
        ))
        .await?;
        let retained = open(&root).await?;
        let task = request("state", json!({"view":"task","record":"job"}));
        let search = |term: &str| request("state", json!({"view":"search","query":term}));
        assert_eq!(retained.call(task.clone()).await?["messages"], json!([]));
        assert_eq!(retained.call(search("điện")).await?["messages"], json!([]));

        let mut first = transfer("cpo");
        first.args.insert("evidence".into(), "ĐIỆN · Hà Nội".into());
        d.call(first).await?;
        let id = latest(&state(&d).await?)["id"].as_str().unwrap().to_owned();
        let mut next = child("referee", &id);
        next.args
            .insert("criteria".into(), "Validate provenance".into());
        d.call(next).await?;
        let second = latest(&state(&d).await?)["id"].as_str().unwrap().to_owned();
        let mut unrelated = transfer("owner");
        unrelated.args.insert("task".into(), "DEMO-1".into());
        d.call(unrelated).await?;
        d.call(child("owner", &second)).await?;
        let third = latest(&state(&d).await?)["id"].as_str().unwrap().to_owned();
        d.call(request("ack", json!({"id":id}))).await?;

        for reader in [&retained, &open(&root).await?] {
            let detail = reader.call(task.clone()).await?;
            let history = detail["messages"].as_array().unwrap();
            assert_eq!(history.len(), 3);
            assert_eq!(history[0]["id"], id);
            assert_eq!(history[0]["ack"], true);
            assert_eq!(history[1]["id"], second);
            assert_eq!(history[1]["sender"], "cpo");
            assert_eq!(history[1]["agent"], "referee");
            assert_eq!(history[2]["id"], third);
            assert_eq!(history[2]["sender"], "referee");
            for (term, expected) in [
                ("điện", vec![&id]),
                ("PROVENANCE", vec![&second]),
                ("referee", vec![&second, &third]),
                (id.as_str(), vec![&id, &second, &third]),
            ] {
                let result = reader.call(search(term)).await?;
                let matches = result["messages"].as_array().unwrap();
                assert_eq!(matches.len(), expected.len(), "{term}");
                for key in expected {
                    assert!(matches.iter().any(|m| m["id"] == *key), "{term}");
                }
            }
        }
    }
    Ok(())
}

#[tokio::test]
async fn sensitive_or_oversized_handoff_material_leaves_no_assignment_or_audit() -> Answer<()> {
    for rows in [false, true] {
        let (_root, d, _db) = fixture(rows).await?;
        let before = state(&d).await?;
        for (field, value) in [
            ("evidence", "DB_PASSWORD = fixture".into()),
            ("criteria", "client_secret: sample".into()),
            ("text", "Authorization: Bearer fixture".into()),
            ("due", "sample\0due".into()),
            ("evidence", "x".repeat(2049)),
            ("criteria", "x".repeat(4097)),
        ] {
            let mut command = transfer("cpo");
            command.args.insert(field.into(), value);
            assert!(d.call(command).await.is_err(), "{field}");
        }
        assert_eq!(state(&d).await?, before);
    }
    Ok(())
}

#[tokio::test]
async fn only_one_writer_can_delegate_an_unassigned_task_with_an_empty_owner_guard() -> Answer<()> {
    for rows in [false, true] {
        let (root, d, _db) = fixture(rows).await?;
        let peer = open(&root).await?;
        let before = state(&d).await?;
        let guarded = |recipient| {
            let mut command = transfer(recipient);
            command.args.insert("previous".into(), String::new());
            command
        };
        let (human, agent) = tokio::join!(d.call(guarded("owner")), peer.call(guarded("cpo")));
        assert_ne!(human.is_ok(), agent.is_ok());
        let winner = if human.is_ok() { "owner" } else { "cpo" };
        let after = state(&open(&root).await?).await?;
        assert_eq!(latest(&after)["agent"], winner);
        assert_eq!(latest(&after)["sender"], "owner");
        assert_eq!(
            after["messages"].as_array().unwrap().len(),
            before["messages"].as_array().unwrap().len() + 1
        );
        assert!(d.call(guarded("owner")).await.is_err());
        assert_eq!(state(&peer).await?, after);
    }
    Ok(())
}

#[tokio::test]
async fn failed_audit_rolls_back_owner_and_child_before_retry() -> Answer<()> {
    for rows in [false, true] {
        let (root, d, db) = fixture(rows).await?;
        d.call(transfer("cpo")).await?;
        let before = state(&d).await?;
        let command = child("owner", latest(&before)["id"].as_str().unwrap());
        sqlx::query(
            "CREATE TRIGGER reject_handoff BEFORE INSERT ON audit WHEN NEW.action='handoff'
            BEGIN SELECT RAISE(ABORT,'audit fixture'); END",
        )
        .execute(&db)
        .await
        .unwrap();
        assert!(d.call(command.clone()).await.is_err());
        drop(d);
        let peer = open(&root).await?;
        assert_eq!(state(&peer).await?, before);
        sqlx::query("DROP TRIGGER reject_handoff")
            .execute(&db)
            .await
            .unwrap();
        peer.call(command).await?;
        let after = state(&peer).await?;
        assert_eq!(latest(&after)["depth"], 2);
        assert_eq!(
            after["messages"].as_array().unwrap().len(),
            before["messages"].as_array().unwrap().len() + 1
        );
    }
    Ok(())
}

#[tokio::test]
async fn oversized_legacy_task_shows_latest_twelve_in_both_projections() -> Answer<()> {
    let (root, d, _db) = fixture(true).await?;
    d.call(request(
        "task",
        json!({"id":"archive","title":"Imported task"}),
    ))
    .await?;
    let detail = || request("state", json!({"view":"task","record":"archive"}));
    let cold = open(&root).await?.call(detail()).await?;
    assert_eq!(cold["messages"].as_array().unwrap().len(), 12);
    assert_eq!(cold["messages"][0]["id"], "old-118");
    assert_eq!(cold["messages"][11]["id"], "old-129");
    d.call(request("state", json!({"view":"search","query":"Earlier"})))
        .await?;
    assert_eq!(d.call(detail()).await?, cold);
    let mut command = transfer("owner");
    command.args.insert("task".into(), "archive".into());
    assert!(d.call(command).await.is_err());
    Ok(())
}
