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
async fn draft(d: &Desk, id: &Value) -> Answer {
    Ok(d.call(request("state", json!({"view":"run","record":id})))
        .await?["runs"][0]
        .clone())
}
async fn edit(d: &Desk, id: &Value, text: &str, destination: &str) -> Answer {
    let before = draft(d, id).await?;
    d.call(request(
        "edit",
        json!({"id":id,"text":text,"destination":destination,"fingerprint":before["fingerprint"]}),
    ))
    .await?;
    draft(d, id).await
}

#[tokio::test]
async fn scoped_owner_evidence_keeps_prior_review_private_across_backup_and_restart() -> Answer<()>
{
    let root = tempfile::tempdir().unwrap();
    let d = Desk::at(root.path().to_owned(), || 100).await?;
    d.call(request("init", json!({"template":"demo"}))).await?;
    let id = d
        .call(request(
            "start",
            json!({"task":"DEMO-1","agent":"cpo","runtime":"demo","key":"demo"}),
        ))
        .await?["id"]
        .clone();
    d.tick("sample").await?;
    let old = edit(&d, &id, "prior-only-marker", "Reviewer A").await?;
    d.call(request(
        "decide",
        json!({"id":id,"fingerprint":old["fingerprint"],"decision":"approved"}),
    ))
    .await?;
    let current = edit(&d, &id, "Revised document", "Reviewer B").await?;
    assert_eq!(current["decision"], "pending");
    let args = json!({"id":id,"fingerprint":current["fingerprint"]});
    assert!(
        d.call(request(
            "draft-history",
            json!({"id":id,"fingerprint":old["fingerprint"]})
        ))
        .await
        .is_err()
    );
    assert!(
        d.as_member(request("draft-history", args.clone()), "cpo")
            .await
            .is_err()
    );
    let history = d.call(request("draft-history", args.clone())).await?;
    let prior = &history["revisions"][1];
    assert_eq!(prior["text"], "prior-only-marker");
    assert_eq!(prior["destination"], "Reviewer A");
    assert_eq!(prior["fingerprint"], old["fingerprint"]);
    assert_eq!(
        prior["review"],
        json!({"at":100,"actor":"owner","decision":"approved"})
    );
    assert!(history.get("review").is_none());
    for fields in [
        json!({}),
        json!({"view":"run","record":id}),
        json!({"view":"dashboard"}),
        json!({"view":"activity"}),
        json!({"view":"search","query":"prior-only-marker"}),
    ] {
        let view = d.call(request("state", fields)).await?;
        assert!(!view.to_string().contains("prior-only-marker"));
    }
    assert!(
        !d.call(request("reviews", json!({})))
            .await?
            .to_string()
            .contains("prior-only-marker")
    );
    let backup = d.call(request("backup", json!({}))).await?;
    let tampered = d.call(request("backup", json!({}))).await?;
    let path = tampered["path"].as_str().unwrap();
    let mut body: Value = serde_json::from_slice(&std::fs::read(path).unwrap()).unwrap();
    body[2]["draft_history"][id.as_str().unwrap()]["fingerprint"] = json!("foreign");
    std::fs::write(path, body.to_string()).unwrap();
    assert!(
        d.call(request(
            "restore",
            json!({"id":tampered["id"],"confirm":"sample"})
        ))
        .await
        .is_err()
    );
    edit(&d, &id, "api_key=fixture-secret", "password=fixture-secret").await?;
    let mut latest = edit(&d, &id, "Safe text", "Desk").await?;
    let masked = d.call(request("backup", json!({}))).await?;
    assert!(
        !std::fs::read_to_string(masked["path"].as_str().unwrap())
            .unwrap()
            .contains("fixture-secret")
    );
    for i in 0..7 {
        latest = edit(&d, &id, &format!("New draft {i}"), "Desk").await?;
    }
    let limited = d
        .call(request(
            "draft-history",
            json!({"id":id,"fingerprint":latest["fingerprint"]}),
        ))
        .await?;
    assert_eq!(limited["revisions"].as_array().unwrap().len(), 8);
    assert_eq!(limited["revisions"][0]["text"], "[redacted credential]");
    assert_eq!(
        limited["revisions"][0]["destination"],
        "[redacted credential]"
    );
    d.call(request(
        "restore",
        json!({"id":backup["id"],"confirm":"sample"}),
    ))
    .await?;
    drop(d);
    let d = Desk::at(root.path().to_owned(), || 101).await?;
    assert_eq!(draft(&d, &id).await?["decision"], "changes");
    assert_eq!(d.call(request("draft-history", args)).await?, history);
    Ok(())
}
