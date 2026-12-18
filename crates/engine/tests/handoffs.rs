use contracts::Request;
use engine::{Answer, Desk};
use serde_json::{Value, json};

fn request(action: &str, fields: Value) -> Request {
    Request {
        workspace: "sample".into(),
        action: action.into(),
        args: serde_json::from_value(fields).unwrap(),
    }
}

#[tokio::test]
async fn working_copy_survives_restart_without_deciding_the_source() -> Answer<()> {
    let root = tempfile::tempdir().unwrap();
    let d = Desk::at(root.path().to_owned(), || 100).await?;
    d.call(request("init", json!({"template":"demo"}))).await?;
    let run = d
        .call(request(
            "start",
            json!({"task":"DEMO-1","agent":"cpo","runtime":"demo","key":"demo"}),
        ))
        .await?["id"]
        .clone();
    let create = json!({"run":run,"title":"Review copy"});
    assert!(
        d.call(request("handoffs-create", create.clone()))
            .await
            .is_err()
    );
    d.tick("sample").await?;
    let source = || request("state", json!({"view":"run","record":run}));
    let before = d.call(source()).await?["runs"][0].clone();
    assert!(
        d.call(request(
            "handoffs-create",
            json!({"title":"Wrong revision","run":run,"fingerprint":"stale"})
        ))
        .await
        .is_err()
    );
    let card = d.call(request("handoffs-create", create)).await?;
    assert_eq!(card["text"], before["text"]);
    assert_eq!(card["fingerprint"], before["fingerprint"]);
    assert_eq!(card["agent"], "cpo");
    let id = &card["id"];
    let change = json!({"id":id,"revision":"1","status":"ready","text":"Revised","destination":"Local desk","reference":"Check guidelines"});
    let next = d.call(request("handoffs-update", change.clone())).await?;
    assert_eq!(next["revision"], 2);
    assert!(d.call(request("handoffs-update", change)).await.is_err());
    assert_eq!(d.call(source()).await?["runs"][0], before);
    drop(d);
    let desk = Desk::at(root.path().to_owned(), || 110).await?;
    let list = desk
        .call(request("handoffs-list", json!({"status":"ready"})))
        .await?;
    assert_eq!(list["items"][0], next);
    let brief = desk.call(request("brief", json!({}))).await?;
    assert_eq!(brief["actions"][0]["id"], *id);
    assert!(!brief.to_string().contains("Revised"));
    let linked = desk
        .call(request("handoffs-list", json!({"id":id})))
        .await?;
    assert_eq!(linked["items"][0], next);
    let changed = desk
        .call(request(
            "handoffs-update",
            json!({"id":id,"revision":"2","text":"Another edit"}),
        ))
        .await?;
    assert_eq!(changed["status"], "pending");
    assert_eq!(
        desk.call(request("brief", json!({}))).await?["actions"],
        json!([])
    );
    assert_eq!(desk.call(source()).await?["runs"][0], before);
    Ok(())
}

#[tokio::test]
async fn holds_and_skips_are_explicit_and_never_grant_approval() -> Answer<()> {
    let root = tempfile::tempdir().unwrap();
    let d = Desk::at(root.path().to_owned(), || 100).await?;
    d.call(request("init", json!({"template":"blank"}))).await?;
    let c = d
        .call(request(
            "handoffs-create",
            json!({"title":"Manual review","text":"Draft"}),
        ))
        .await?;
    for status in ["ready", "hold", "skipped", "approved", "delivered"] {
        assert!(
            d.call(request(
                "handoffs-update",
                json!({"id":c["id"],"revision":"1","status":status})
            ))
            .await
            .is_err()
        );
    }
    for (revision, status) in [("1", "hold"), ("2", "skipped")] {
        let v = d
            .call(request(
                "handoffs-update",
                json!({"id":c["id"],"revision":revision,"status":status,"reason":"Closed"}),
            ))
            .await?;
        assert_eq!(v["status"], status);
    }
    assert_eq!(
        d.call(request("handoffs-list", json!({"status":"pending"})))
            .await?["total"],
        0
    );
    assert_eq!(
        d.call(request("handoffs-list", json!({"status":"skipped"})))
            .await?["total"],
        1
    );
    Ok(())
}

#[tokio::test]
async fn paged_cards_survive_normalized_storage_and_workspace_reopen() -> Answer<()> {
    let root = tempfile::tempdir().unwrap();
    let desk = Desk::at(root.path().to_owned(), || 100).await?;
    desk.call(request("init", json!({"template":"blank"})))
        .await?;
    for n in 0..21 {
        desk.call(request(
            "handoffs-create",
            json!({"title":format!("Review {n}"),"text":"a ".repeat(6600)}),
        ))
        .await?;
    }
    let first = desk.call(request("handoffs-list", json!({}))).await?;
    assert_eq!(first["total"], 21);
    assert_eq!(first["items"].as_array().unwrap().len(), 20);
    drop(desk);
    let desk = Desk::at(root.path().to_owned(), || 110).await?;
    let last = desk
        .call(request("handoffs-list", json!({"offset":"20"})))
        .await?;
    assert_eq!(last["items"].as_array().unwrap().len(), 1);
    let id = &last["items"][0]["id"];
    assert!(
        first["items"]
            .as_array()
            .unwrap()
            .iter()
            .all(|c| &c["id"] != id)
    );
    desk.call(request(
        "handoffs-update",
        json!({"id":id,"revision":"1","text":"Local correction"}),
    ))
    .await?;
    assert_eq!(
        desk.call(request("handoffs-list", json!({}))).await?["items"][0]["text"],
        "Local correction"
    );
    Ok(())
}
