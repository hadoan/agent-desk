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

#[tokio::test]
async fn research_join_requires_current_owner_decision_across_restart() {
    let dir = tempfile::tempdir().unwrap();
    let open = || Desk::at(dir.path().into(), || 1_800_000_000);
    let db = open().await.unwrap();
    db.call(action("init", &[("template", "demo")]))
        .await
        .unwrap();
    let graph=json!([
        {"id":"finding","actor":"seo","title":"Research"},
        {"id":"marketing","actor":"cmo","title":"Validate demand","after":["finding"]},
        {"id":"product","actor":"cpo","title":"Define scope","after":["marketing"]},
        {"id":"engineering","actor":"cto","title":"Review risk","after":["marketing"]},
        {"id":"decision","actor":"owner","title":"Decide","gate":true,"after":["product","engineering"]}
    ]).to_string();
    db.call(action(
        "flow_create",
        &[("name", "Research"), ("steps", &graph)],
    ))
    .await
    .unwrap();
    let advance = |step: &str, evidence: &str| {
        action(
            "flow_advance",
            &[
                ("id", "flow-1"),
                ("step", step),
                (
                    "decision",
                    if step == "decision" {
                        "approve"
                    } else {
                        "done"
                    },
                ),
                ("evidence", evidence),
            ],
        )
    };
    for (step, evidence) in [
        ("finding", "Users asked to share a calendar"),
        ("marketing", "Validated the request"),
        ("product", "Limit to read-only sharing"),
        ("engineering", "Private links must expire"),
    ] {
        db.call(advance(step, evidence)).await.unwrap();
    }
    drop(db);
    let db = open().await.unwrap();
    let brief = db.call(action("brief", &[])).await.unwrap();
    assert_eq!(
        brief["decision"],
        "Review workflow flow-1 · step decision · owner"
    );
    assert!(!brief.to_string().contains("Private links"));
    let mut approve = advance("decision", "Proceed with expiry");
    assert!(db.call(approve.clone()).await.is_err());
    approve.args.insert("revision".into(), "4".into());
    assert!(db.call(approve.clone()).await.is_err());
    approve.args.insert("revision".into(), "5".into());
    assert!(db.as_member(approve.clone(), "cto").await.is_err());
    let (a, b) = tokio::join!(db.call(approve.clone()), db.call(approve.clone()));
    assert_ne!(a.is_ok(), b.is_ok());
    drop(db);
    let db = open().await.unwrap();
    assert!(db.call(approve).await.is_err());
    let settled = db.call(action("brief", &[])).await.unwrap();
    assert_eq!(settled["decision"], "");
    let state = db.call(action("state", &[])).await.unwrap();
    let flow = &state["board"]["flows"][0];
    assert_eq!(flow["revision"], 6);
    assert_eq!(flow["status"], "completed");
    assert_eq!(flow["steps"][4]["recorded_by"], "owner");
    assert_eq!(flow["steps"][3]["evidence"], "Private links must expire");
    assert_eq!(state["runs"], json!([]));
}
