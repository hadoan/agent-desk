use contracts::Request;
use engine::{Answer, Desk};
use serde_json::{Value, json};
use std::sync::atomic::{AtomicI64, Ordering};

fn req(w: &str, action: &str, args: Value) -> Request {
    Request {
        workspace: w.into(),
        action: action.into(),
        args: serde_json::from_value(args).unwrap(),
    }
}
async fn setup(now: fn() -> i64) -> (tempfile::TempDir, Desk) {
    let root = tempfile::tempdir().unwrap();
    let d = Desk::at(root.path().to_owned(), now).await.unwrap();
    for w in ["one", "two"] {
        d.call(req(w, "init", json!({"template":"demo"})))
            .await
            .unwrap();
    }
    (root, d)
}

async fn control(d: &Desk, action: &str, mut fields: Value) -> Answer {
    let current = d.call(req("one", "activity-settings", json!({}))).await?;
    fields["version"] = current["version"].clone();
    fields["confirm"] = json!("one");
    d.call(req("one", action, fields)).await
}

#[tokio::test]
async fn clear_is_scoped_recoverable_and_keeps_decisions() -> Answer<()> {
    let (root, d) = setup(|| 12345).await;
    let run = d
        .call(req(
            "one",
            "start",
            json!({"key":"abc","agent":"cpo","task":"DEMO-1"}),
        ))
        .await?;
    d.tick("one").await?;
    let state = d.call(req("one", "state", json!({}))).await?;
    let id = run["id"].clone();
    d.call(req(
        "one",
        "decide",
        json!({"id":id,"fingerprint":state["runs"][0]["fingerprint"],"decision":"approved"}),
    ))
    .await?;
    d.call(req(
        "one",
        "receipt",
        json!({"id":id,"fingerprint":state["runs"][0]["fingerprint"],"text":"synthetic receipt"}),
    ))
    .await?;
    let before = d.call(req("one", "state", json!({}))).await?;
    let export = control(&d, "activity-export", json!({})).await?;
    let path = std::path::Path::new(export["path"].as_str().unwrap());
    assert_eq!(path.parent(), Some(root.path()));
    let raw = std::fs::read_to_string(path).unwrap();
    assert!(raw.contains("receipt") && !raw.contains("synthetic receipt"));
    let stale = req(
        "one",
        "activity-clear",
        json!({"version":"1","confirm":"one"}),
    );
    assert!(d.call(stale).await.is_err());
    assert!(
        d.call(req(
            "one",
            "activity-clear",
            json!({"confirm":"two","version":"7"})
        ))
        .await
        .is_err()
    );
    control(&d, "activity-clear", json!({})).await?;
    let again = Desk::at(root.path().to_owned(), || 12345).await?;
    let history = again.call(req("one", "history", json!({}))).await?;
    assert_eq!(history.as_array().unwrap().len(), 1);
    assert_eq!(history[0]["action"], "activity-clear");
    let after = again.call(req("one", "state", json!({}))).await?;
    assert_eq!(after["runs"], before["runs"]);
    assert_eq!(after["attempts"], before["attempts"]);
    assert_eq!(after["events"], history);
    assert_eq!(
        again.call(req("two", "history", json!({}))).await?[0]["action"],
        "init"
    );
    control(&again, "activity-recover", json!({})).await?;
    let recovered = again.call(req("one", "history", json!({}))).await?;
    assert_eq!(recovered[0]["action"], "activity-recover");
    assert!(
        recovered
            .as_array()
            .unwrap()
            .iter()
            .any(|e| e["action"] == "receipt")
    );
    Ok(())
}

#[tokio::test]
async fn count_age_and_redelivery_cannot_evade_limits() -> Answer<()> {
    static AT: AtomicI64 = AtomicI64::new(0);
    let (root, d) = setup(|| AT.load(Ordering::SeqCst)).await;
    assert!(
        control(&d, "activity-config", json!({"entries":"5001","days":"0"}))
            .await
            .is_err()
    );
    control(&d, "activity-config", json!({"entries":"2","days":"1"})).await?;
    d.call(req("one", "pause-all", json!({}))).await?;
    d.call(req("one", "resume", json!({}))).await?;
    let history = d.call(req("one", "history", json!({}))).await?;
    assert_eq!(history.as_array().unwrap().len(), 2);
    assert_eq!(history[0]["action"], "resume");
    let older = d
        .call(req(
            "one",
            "history",
            json!({"before":history[0]["version"]}),
        ))
        .await?;
    assert_eq!(older.as_array().unwrap().len(), 1);
    let db = sqlx::SqlitePool::connect_with(
        sqlx::sqlite::SqliteConnectOptions::new().filename(root.path().join("desk.sqlite")),
    )
    .await
    .unwrap();
    sqlx::query("UPDATE audit SET delivered=0")
        .execute(&db)
        .await
        .unwrap();
    assert_eq!(d.call(req("one", "history", json!({}))).await?, history);
    AT.store(86400, Ordering::SeqCst);
    assert_eq!(d.call(req("one", "history", json!({}))).await?, json!([]));
    let count: i64 = sqlx::query_scalar("SELECT count(*) FROM activity WHERE slug='one'")
        .fetch_one(&db)
        .await
        .unwrap();
    assert_eq!(count, 0);
    let count: i64 = sqlx::query_scalar("SELECT count(*) FROM audit WHERE slug='one'")
        .fetch_one(&db)
        .await
        .unwrap();
    assert_eq!(count, 4);
    db.close().await;
    Ok(())
}

#[tokio::test]
async fn activity_masks_legacy_metadata_without_rewriting_audit_or_losing_ids() -> Answer<()> {
    let (root, d) = setup(|| 100).await;
    d.call(req("one", "pause-all", json!({}))).await?;
    let db = sqlx::SqlitePool::connect_with(
        sqlx::sqlite::SqliteConnectOptions::new().filename(root.path().join("desk.sqlite")),
    )
    .await
    .unwrap();
    sqlx::query("UPDATE audit SET actor=?,action=?,correlation=?||version WHERE slug='one'")
        .bind("Authorization: Bearer synthetic-actor")
        .bind("PASSWORD=synthetic-action")
        .bind("api_key=synthetic-link-")
        .execute(&db)
        .await
        .unwrap();
    let before = d
        .call(req("one", "state", json!({"view":"dashboard"})))
        .await?;
    let visible = &before["events"];
    assert_eq!(visible.as_array().unwrap().len(), 2);
    for (i, version) in ["2", "1"].iter().enumerate() {
        assert_eq!(visible[i]["actor"], "[redacted credential]");
        assert_eq!(visible[i]["action"], "[redacted credential]");
        assert_eq!(visible[i]["id"], format!("redacted-event-{version}"));
        assert_eq!(visible[i]["version"], *version);
    }
    // History drains the outbox. Both the materialized projection and
    // an export must match the view taken before delivery.
    let history = d.call(req("one", "history", json!({}))).await?;
    assert_eq!(history, *visible);
    assert_eq!(
        d.call(req("one", "state", json!({}))).await?["events"],
        history
    );
    let settings = d
        .call(req("one", "state", json!({"view":"settings"})))
        .await?;
    assert_eq!(settings["events"][0], history[0]);
    let export = control(&d, "activity-export", json!({})).await?;
    let raw = std::fs::read_to_string(export["path"].as_str().unwrap()).unwrap();
    assert!(!raw.contains("synthetic-"));
    let document: Value = serde_json::from_str(&raw).unwrap();
    assert_eq!(document["workspace"], "one");
    assert_eq!(document["events"], history);
    let count:i64=sqlx::query_scalar("SELECT count(*) FROM audit WHERE slug='one' AND actor=? AND action=? AND correlation=?||version")
        .bind("Authorization: Bearer synthetic-actor")
        .bind("PASSWORD=synthetic-action")
        .bind("api_key=synthetic-link-")
        .fetch_one(&db).await.unwrap();
    assert_eq!(count, 2);
    db.close().await;
    Ok(())
}

#[tokio::test]
async fn sensitive_workspace_labels_stay_out_of_export_names_and_content() -> Answer<()> {
    let (_root, d) = setup(|| 100).await;
    let w = "sk-ant-synthetic";
    d.call(req(w, "init", json!({"template":"demo"}))).await?;
    let export = d
        .call(req(
            w,
            "activity-export",
            json!({"confirm":w,"version":"1"}),
        ))
        .await?;
    assert!(!export.to_string().contains(w));
    let raw = std::fs::read_to_string(export["path"].as_str().unwrap()).unwrap();
    assert!(!raw.contains(w));
    let document: Value = serde_json::from_str(&raw).unwrap();
    assert_eq!(document["workspace"], "[redacted credential]");
    assert_eq!(document["events"][0]["action"], "init");
    for format in ["markdown", "json"] {
        let memory = d
            .call(req(
                w,
                "memory-file",
                json!({"confirm":w,"format":format,"scope":"shared"}),
            ))
            .await?;
        assert!(!memory.to_string().contains(w));
        let raw = std::fs::read_to_string(memory["path"].as_str().unwrap()).unwrap();
        assert!(!raw.contains(w));
    }
    assert_eq!(
        d.call(req(w, "history", json!({}))).await?[0]["version"],
        "2"
    );
    Ok(())
}
