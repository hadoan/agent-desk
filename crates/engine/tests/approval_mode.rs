//! Approval mode through the public command surface with the offline runtime.
use contracts::Request;
use engine::{Answer, Desk};
use serde_json::{Value, json};

const W: &str = "sample";
fn request(action: &str, fields: Value) -> Request {
    Request {
        workspace: W.into(),
        action: action.into(),
        args: serde_json::from_value(fields).unwrap(),
    }
}
async fn desk() -> Answer<(tempfile::TempDir, Desk)> {
    let root = tempfile::tempdir().unwrap();
    let d = Desk::at(root.path().to_owned(), || 100).await?;
    d.call(request("init", json!({"template":"demo"}))).await?;
    Ok((root, d))
}
async fn policy(d: &Desk) -> Answer {
    Ok(d.call(request("state", json!({}))).await?["policy"].clone())
}
async fn change(d: &Desk, mode: &str, confirm: Option<&str>) -> Answer {
    let mut args = json!({"mode":mode,"version":policy(d).await?["version"].to_string()});
    if let Some(confirm) = confirm {
        args["confirm"] = json!(confirm);
    }
    d.call(request("approval-mode", args)).await
}
async fn relax(d: &Desk, mode: &str) -> Answer<()> {
    change(d, mode, Some(mode)).await?;
    assert_eq!(policy(d).await?["mode"], mode);
    Ok(())
}
async fn start(d: &Desk, key: &str, reviewed: bool) -> Answer {
    let mut args = json!({"task":"DEMO-1","agent":"cpo","runtime":"demo","key":key});
    if reviewed {
        args["plan"] = d.call(request("preview", args.clone())).await?["plan"].clone();
    }
    d.call(request("start", args)).await
}
async fn draft(d: &Desk, id: &Value) -> Answer {
    Ok(d.call(request("state", json!({"view":"run","record":id})))
        .await?["runs"][0]
        .clone())
}
// One worker pass drafts the queued offline run.
async fn drafted(d: &Desk, receipt: &Value) -> Answer {
    d.tick(W).await?;
    let run = draft(d, &receipt["id"]).await?;
    assert_eq!(run["status"], "succeeded");
    Ok(run)
}
async fn edit(d: &Desk, id: &Value, text: &str) -> Answer {
    let before = draft(d, id).await?;
    d.call(request(
        "edit",
        json!({"id":id,"text":text,"destination":"Desk","fingerprint":before["fingerprint"]}),
    ))
    .await?;
    draft(d, id).await
}

#[tokio::test]
async fn relaxing_needs_the_current_policy_and_a_matching_confirmation() -> Answer<()> {
    let (_root, d) = desk().await?;
    let before = policy(&d).await?;
    assert_eq!(before["mode"], "manual");
    for (mode, confirm) in [
        ("auto", None),
        ("auto", Some("plan")),
        ("plan", Some("yes")),
        ("yolo", Some("yolo")),
    ] {
        assert!(change(&d, mode, confirm).await.is_err(), "{mode}");
    }
    let stale = json!({"mode":"plan","version":"7","confirm":"plan"});
    assert!(d.call(request("approval-mode", stale)).await.is_err());
    let member = json!({"mode":"plan","version":before["version"].to_string(),"confirm":"plan"});
    assert!(
        d.as_member(request("approval-mode", member), "cpo")
            .await
            .is_err()
    );
    assert_eq!(policy(&d).await?, before);

    relax(&d, "plan").await?;
    relax(&d, "auto").await?;
    let relaxed = policy(&d).await?;
    assert_eq!(relaxed["version"], before["version"].as_u64().unwrap() + 2);
    // Returning to a stricter mode never needs a confirmation.
    change(&d, "plan", None).await?;
    change(&d, "manual", None).await?;
    assert_eq!(policy(&d).await?["mode"], "manual");

    relax(&d, "auto").await?;
    d.call(request("emergency", json!({}))).await?;
    assert_eq!(policy(&d).await?["mode"], "manual");
    Ok(())
}

#[tokio::test]
async fn auto_settles_review_only_for_runs_started_under_it() -> Answer<()> {
    let (_root, d) = desk().await?;
    let earlier = start(&d, "manual", false).await?;
    assert!(earlier.get("approval").is_none());
    assert_eq!(drafted(&d, &earlier).await?["decision"], "pending");

    // Relaxing the mode does not reach back to the earlier draft.
    relax(&d, "auto").await?;
    assert_eq!(draft(&d, &earlier["id"]).await?["decision"], "pending");
    assert_eq!(
        edit(&d, &earlier["id"], "Edited").await?["decision"],
        "pending"
    );

    let receipt = start(&d, "auto", false).await?;
    assert_eq!(receipt["approval"], "auto");
    // A replayed request reports the run without renewing its authority.
    assert!(start(&d, "auto", false).await?.get("approval").is_none());
    let run = drafted(&d, &receipt).await?;
    assert_eq!(
        (&run["approval"], &run["decision"]),
        (&json!("auto"), &json!("approved"))
    );
    let history = d
        .call(request(
            "draft-history",
            json!({"id":receipt["id"],"fingerprint":run["fingerprint"]}),
        ))
        .await?;
    assert_eq!(
        history["review"],
        json!({"at":100,"actor":"mode:auto","decision":"approved"})
    );
    let events = d.call(request("state", json!({}))).await?["events"].clone();
    assert!(
        events
            .as_array()
            .unwrap()
            .iter()
            .any(|e| { e["action"] == "approval-mode-approved" && e["actor"] == "mode:auto" })
    );

    // The owner's own edit settles at once, until the mode is tightened.
    assert_eq!(
        edit(&d, &receipt["id"], "Revised").await?["decision"],
        "approved"
    );
    change(&d, "manual", None).await?;
    assert_eq!(
        edit(&d, &receipt["id"], "Again").await?["decision"],
        "pending"
    );
    Ok(())
}

#[tokio::test]
async fn plan_needs_the_reviewed_plan_and_leaves_the_draft_for_review() -> Answer<()> {
    let (_root, d) = desk().await?;
    relax(&d, "plan").await?;
    let unreviewed = start(&d, "direct", false).await?;
    assert!(unreviewed.get("approval").is_none());
    let run = drafted(&d, &unreviewed).await?;
    assert!(run.get("approval").is_none());

    let receipt = start(&d, "reviewed", true).await?;
    assert_eq!(receipt["approval"], "plan");
    let run = drafted(&d, &receipt).await?;
    assert_eq!(
        (&run["approval"], &run["decision"]),
        (&json!("plan"), &json!("pending"))
    );
    Ok(())
}

#[tokio::test]
async fn a_restricted_review_capability_outranks_auto() -> Answer<()> {
    let (_root, d) = desk().await?;
    relax(&d, "auto").await?;
    d.call(request(
        "permission",
        json!({"scope":"workspace","id":"*","capability":"Approve draft","allow":"false",
            "version":policy(&d).await?["version"].to_string()}),
    ))
    .await?;
    let receipt = start(&d, "denied", false).await?;
    assert_eq!(receipt["approval"], "auto");
    assert_eq!(drafted(&d, &receipt).await?["decision"], "pending");
    Ok(())
}

#[tokio::test]
async fn a_restore_returns_to_manual_review() -> Answer<()> {
    let (_root, d) = desk().await?;
    relax(&d, "auto").await?;
    let backup = d.call(request("backup", json!({}))).await?;
    d.call(request("restore", json!({"id":backup["id"],"confirm":W})))
        .await?;
    assert_eq!(policy(&d).await?["mode"], "manual");
    Ok(())
}
