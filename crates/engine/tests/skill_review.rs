use contracts::Request;
use engine::{Answer, Desk};
use serde_json::{Value, json};
async fn call(d: &Desk, name: &str, a: Value) -> Answer {
    d.call(Request {
        workspace: "sample".into(),
        action: name.into(),
        args: serde_json::from_value(a).unwrap(),
    })
    .await
}
const TEXT: &str = "---\nname: evidence\ndescription: Check source documents\n---\nVerify facts.";
#[tokio::test]
async fn proposals_are_bound_to_the_run_and_checked_against_body_only() -> Answer<()> {
    let root = tempfile::tempdir().unwrap();
    let desk = Desk::at(root.path().to_owned(), || 100).await?;
    let d = &desk;
    call(d, "init", json!({"template":"demo"})).await?;
    let id = call(
        d,
        "start",
        json!({"task":"DEMO-1","agent":"cpo","runtime":"demo","key":"r"}),
    )
    .await?;
    d.tick("sample").await?;
    let state = call(d, "state", json!({})).await?;
    let base = &state["skills"][0]["digest"];
    let mut patch = json!({"id":"brief","run":id["id"],"base":base,"input":"Check source documents","expected":"Check source documents","text":TEXT});
    call(d, "skill", patch.clone()).await?;
    let v = call(d, "state", json!({})).await?;
    let hash = &v["skills"][1]["digest"];
    assert_eq!(v["skillChecks"][0]["passed"], false);
    assert_eq!(v["skillBindings"][id["id"].as_str().unwrap()], "brief");
    let test=call(d,"skill-test",json!({"id":"brief","digest":hash,"input":"Check source documents","expected":"Check source documents"})).await?;
    assert_eq!(test["matched"], false);
    assert!(
        call(d, "review-skill", json!({"id":"brief","digest":hash}))
            .await
            .is_err()
    );
    assert!(
        call(
            d,
            "restore-skill",
            json!({"id":"brief","digest":hash,"confirm":"restore-snapshot"})
        )
        .await
        .is_err()
    );
    patch["text"] = json!(format!("{TEXT}\nCheck source documents"));
    patch["id"] = json!("other");
    assert!(call(d, "skill", patch.clone()).await.is_err());
    patch["id"] = json!("brief");
    call(d, "skill", patch.clone()).await?;
    let v = call(d, "state", json!({})).await?;
    assert_eq!(v["skillChecks"][1]["passed"], true);
    let good = &v["skills"][2]["digest"];
    call(d, "review-skill", json!({"id":"brief","digest":good})).await?;
    let v = call(d, "state", json!({})).await?;
    assert_eq!(v["runs"][0]["decision"], "changes");
    patch["text"] = json!(format!("{TEXT}\nCheck source documents twice"));
    assert!(call(d, "skill", patch).await.is_err());
    call(
        d,
        "restore-skill",
        json!({"id":"brief","digest":base,"confirm":"restore-snapshot"}),
    )
    .await?;
    let v = call(d, "state", json!({})).await?;
    assert_eq!(v["skills"][0]["reviewed"], true);
    assert_eq!(v["runs"][0]["decision"], "changes");
    Ok(())
}
#[tokio::test]
async fn explicit_rollback_survives_source_drift_and_restart() -> Answer<()> {
    let root = tempfile::tempdir().unwrap();
    let d = Desk::at(root.path().to_owned(), || 100).await?;
    call(&d, "init", json!({"template":"demo"})).await?;
    let folder = root.path().join("evidence");
    std::fs::create_dir(&folder).unwrap();
    std::fs::write(folder.join("SKILL.md"), TEXT).unwrap();
    call(&d, "skill", json!({"id":"brief","path":folder})).await?;
    let v = call(&d, "state", json!({})).await?;
    let hash = &v["skills"][1]["digest"];
    call(&d, "review-skill", json!({"id":"brief","digest":hash})).await?;
    let plan = json!({"agent":"cpo","task":"DEMO-1"});
    assert!(
        call(&d, "preview", plan.clone()).await?["input"]
            .as_str()
            .unwrap()
            .contains("Verify facts.")
    );
    std::fs::write(folder.join("SKILL.md"), "changed").unwrap();
    assert!(call(&d, "preview", plan.clone()).await.is_err());
    call(
        &d,
        "restore-skill",
        json!({"id":"brief","digest":hash,"confirm":"restore-snapshot"}),
    )
    .await?;
    drop(d);
    let d = Desk::at(root.path().to_owned(), || 105).await?;
    assert!(
        call(&d, "preview", plan.clone()).await?["input"]
            .as_str()
            .unwrap()
            .contains("Verify facts.")
    );
    call(&d, "review-skill", json!({"id":"brief","digest":hash})).await?;
    assert!(call(&d, "preview", plan).await.is_err());
    Ok(())
}
#[tokio::test]
async fn backup_rejects_mismatched_reviewed_text_without_changing_workspace() -> Answer<()> {
    let root = tempfile::tempdir().unwrap();
    let d = Desk::at(root.path().to_owned(), || 100).await?;
    call(&d, "init", json!({"template":"demo"})).await?;
    call(&d, "skill", json!({"id":"brief","text":TEXT})).await?;
    let v = call(&d, "state", json!({})).await?;
    let hash = &v["skills"][1]["digest"];
    call(&d, "review-skill", json!({"id":"brief","digest":hash})).await?;
    let backup = call(&d, "backup", json!({})).await?;
    let path = backup["path"].as_str().unwrap();
    let mut payload: Value = serde_json::from_slice(&std::fs::read(path).unwrap()).unwrap();
    assert_eq!(payload[2]["data"]["skills"][1]["text"], TEXT);
    payload[2]["data"]["skills"][1]["text"] = json!("unreviewed");
    std::fs::write(path, payload.to_string()).unwrap();
    assert!(
        call(&d, "restore", json!({"id":backup["id"],"confirm":"sample"}))
            .await
            .is_err()
    );
    let after = call(&d, "state", json!({})).await?;
    assert_eq!(after["skills"][1]["text"], TEXT);
    assert_eq!(after["paused"], false);
    Ok(())
}
