use contracts::Request;
use engine::Desk;
use serde_json::json;

fn action(action: &str, fields: &[(&str, &str)]) -> Request {
    Request {
        workspace: "practice".into(),
        action: action.into(),
        args: fields
            .iter()
            .map(|(k, v)| (k.to_string(), v.to_string()))
            .collect(),
    }
}

#[tokio::test]
async fn local_task_event_releases_gate_once_without_inference() {
    let directory = tempfile::tempdir().unwrap();
    let db = Desk::at(directory.path().into(), || 1_800_000_000)
        .await
        .unwrap();
    db.call(action("init", &[("template", "demo")]))
        .await
        .unwrap();
    let spec=json!([
        {"id":"work","title":"Wait for completion","automation":"task_done","actor":"cpo","task":"DEMO-1"},
        {"id":"review","title":"Assess evidence","actor":"owner","after":["work"],"gate":true},
        {"id":"join","title":"Collect approved evidence","actor":"owner","after":["review"],"automation":"collect"}
    ]).to_string();
    db.call(action(
        "flow_create",
        &[("name", "Offline review"), ("steps", &spec)],
    ))
    .await
    .unwrap();
    db.call(action("complete", &[("task", "DEMO-1"), ("agent", "cpo")]))
        .await
        .unwrap();
    drop(db);
    let db = Desk::at(directory.path().into(), || 1_800_000_001)
        .await
        .unwrap();
    let snapshot = db.call(action("state", &[])).await.unwrap();
    let flow = &snapshot["board"]["flows"][0];
    assert_eq!(flow["revision"], 2);
    assert_eq!(flow["steps"][0]["recorded_by"], "local-rule");
    assert_eq!(flow["steps"][1]["status"], "ready");
    assert_eq!(flow["steps"][2]["status"], "waiting");
    let decision = action(
        "flow_advance",
        &[
            ("id", "flow-1"),
            ("revision", "2"),
            ("step", "review"),
            ("decision", "approve"),
            ("evidence", "Validated by owner"),
        ],
    );
    assert!(db.as_member(decision.clone(), "cpo").await.is_err());
    db.call(decision.clone()).await.unwrap();
    assert!(db.call(decision).await.is_err());
    let snapshot = db.call(action("state", &[])).await.unwrap();
    let flow = &snapshot["board"]["flows"][0];
    assert_eq!(flow["status"], "completed");
    assert_eq!(flow["steps"][1]["recorded_by"], "owner");
    assert_eq!(flow["steps"][2]["status"], "done");
    assert_eq!(snapshot["runs"], json!([]));
}
