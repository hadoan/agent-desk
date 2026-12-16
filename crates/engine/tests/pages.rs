use contracts::Request;
use engine::{Answer, Desk};
use serde_json::{Value, json};

fn request(w: &str, action: &str, fields: Value) -> Request {
    Request {
        workspace: w.into(),
        action: action.into(),
        args: serde_json::from_value(fields).unwrap(),
    }
}

#[tokio::test]
async fn cross_broker_limit_without_gaps_or_duplicate_rows() -> Answer<()> {
    let dir = tempfile::tempdir().unwrap();
    let desk = Desk::at(dir.path().into(), || 100).await?;
    desk.call(request("big", "init", json!({"template":"demo"})))
        .await?;
    let db = sqlx::SqlitePool::connect_with(
        sqlx::sqlite::SqliteConnectOptions::new().filename(dir.path().join("desk.sqlite")),
    )
    .await
    .unwrap();
    let raw: String = sqlx::query_scalar("SELECT snapshot FROM spaces WHERE slug='big'")
        .fetch_one(&db)
        .await
        .unwrap();
    let mut snapshot: Value = serde_json::from_str(&raw).unwrap();
    let task = snapshot["data"]["tasks"][0].clone();
    snapshot["data"]["tasks"] = Value::Array(
        (0..2203)
            .map(|i| {
                let mut row = task.clone();
                row["id"] = json!(format!("item-{i}"));
                row["criteria"] = json!("x".repeat(8000));
                row
            })
            .collect(),
    );
    let raw = snapshot.to_string();
    assert!(raw.len() > 16 * 1024 * 1024);
    sqlx::query("UPDATE spaces SET snapshot=? WHERE slug='big'")
        .bind(raw)
        .execute(&db)
        .await
        .unwrap();
    drop(snapshot);
    let mut fields = json!({"page_size":"100"});
    let mut ids = vec![];
    let mut pages = 0;
    loop {
        let data = desk.call(request("big", "state", fields.clone())).await?;
        assert_eq!(data["page"]["index"], pages);
        assert!(serde_json::to_vec(&data).unwrap().len() < 1024 * 1024);
        let tasks = data["tasks"].as_array().unwrap();
        assert!(tasks.len() <= 100);
        for task in tasks {
            ids.push(task["id"].as_str().unwrap().to_owned());
        }
        pages += 1;
        if data["page"]["next"].is_null() {
            assert_eq!(data["page"]["count"], pages);
            break;
        }
        fields["cursor"] = data["page"]["next"].clone();
        assert!(data["page"]["count"].as_u64().unwrap() >= pages);
    }
    assert_eq!(
        ids,
        (0..2203).map(|i| format!("item-{i}")).collect::<Vec<_>>()
    );
    Ok(())
}

#[tokio::test]
async fn cursor_requires_owner_workspace_size_and_generation() -> Answer<()> {
    let dir = tempfile::tempdir().unwrap();
    let desk = Desk::at(dir.path().into(), || 100).await?;
    for w in ["a", "b"] {
        desk.call(request(w, "init", json!({"template":"demo"})))
            .await?;
    }
    let page = |w, fields| request(w, "state", fields);
    let full = desk.call(page("a", json!({}))).await?;
    assert!(full.get("page").is_none());
    let first = desk.call(page("a", json!({"page_size":"1"}))).await?;
    let poll = desk
        .call(page(
            "a",
            json!({"page_size":"1","known":first["page"]["token"]}),
        ))
        .await?;
    assert_eq!(poll["page"]["unchanged"], true);
    assert_eq!(poll["tasks"], json!([]));
    assert_eq!(poll["events"], first["events"]);
    let next = first["page"]["next"].clone();
    assert!(next.is_string());
    let args = json!({"page_size":"1","cursor":next});
    assert!(
        desk.as_member(page("a", args.clone()), "cpo")
            .await
            .is_err()
    );
    assert!(desk.call(page("b", args.clone())).await.is_err());
    for fields in [
        json!({"cursor":next}),
        json!({"page_size":"2","cursor":next}),
        json!({"page_size":"0"}),
        json!({"page_size":"101"}),
        json!({"page_size":"1","cursor":"bad"}),
    ] {
        assert!(desk.call(page("a", fields)).await.is_err());
    }
    let second = desk.call(page("a", args.clone())).await?;
    assert_eq!(second["page"]["index"], 1);
    assert_eq!(second["events"], json!([]));
    let writer = Desk::at(dir.path().into(), || 100).await?;
    writer
        .call(request(
            "a",
            "note",
            json!({"id":"n","text":"hello","status":"active","source":"fixture","scope":"private"}),
        ))
        .await?;
    assert_eq!(
        desk.call(page("a", args)).await.unwrap_err(),
        "stale version"
    );
    let changed = desk.call(page("a", json!({"page_size":"100"}))).await?;
    assert_eq!(changed["notes"][0]["id"], "n");
    Ok(())
}
