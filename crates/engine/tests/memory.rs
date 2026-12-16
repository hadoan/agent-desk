use contracts::Request;
use engine::{Answer, Desk};
use serde_json::{Value, json};
use std::sync::atomic::{AtomicI64, Ordering};

fn request(workspace: &str, action: &str, args: Value) -> Request {
    Request {
        workspace: workspace.into(),
        action: action.into(),
        args: serde_json::from_value(args).unwrap(),
    }
}
async fn setup(now: fn() -> i64) -> (tempfile::TempDir, Desk) {
    let root = tempfile::tempdir().unwrap();
    let desk = Desk::at(root.path().to_owned(), now).await.unwrap();
    for w in ["one", "two"] {
        desk.call(request(w, "init", json!({"template":"demo"})))
            .await
            .unwrap();
    }
    (root, desk)
}
fn note(id: &str, scope: &str, text: &str) -> Value {
    json!({"id":id,"text":text,"scope":scope,"source":"Check 42","status":"active"})
}

#[tokio::test]
async fn summary_does_not_cross_scope_or_workspace_and_requires_review() -> Answer<()> {
    let (_root, d) = setup(|| 100).await;
    for (id, scope, text) in [
        ("a", "private", "Unshared"),
        ("b", "shared", "Group"),
        ("c", "cpo", "Product"),
        ("d", "cto", "Engineering"),
    ] {
        d.call(request("one", "note", note(id, scope, text)))
            .await?;
    }
    let scope = json!({"scope":"cpo"});
    let preview = d
        .call(request("one", "note-summary", scope.clone()))
        .await?;
    assert_eq!(preview["text"], "• Product");
    let proposal = json!({"scope":"cpo","id":"digest","digest":preview["digest"]});
    d.call(request("two", "note", note("c", "cpo", "Product")))
        .await?;
    assert!(
        d.call(request("two", "note-propose", proposal.clone()))
            .await
            .is_err()
    );
    d.call(request(
        "one",
        "note-pin",
        json!({"id":"c","pinned":"true","version":"1"}),
    ))
    .await?;
    assert!(
        d.call(request("one", "note-propose", proposal))
            .await
            .is_err()
    );
    let new = d.call(request("one", "note-summary", scope)).await?;
    d.call(request(
        "one",
        "note-propose",
        json!({"scope":"cpo","id":"digest","digest":new["digest"]}),
    ))
    .await?;
    let plan = json!({"task":"DEMO-1","agent":"cpo"});
    let before = d.call(request("one", "preview", plan.clone())).await?;
    assert!(!before["input"].as_str().unwrap().contains("• Product"));
    let mut approve = note("digest", "cpo", "• Product");
    approve["version"] = json!("1");
    approve["source"] = new["source"].clone();
    d.call(request("one", "note", approve)).await?;
    let after = d.call(request("one", "preview", plan)).await?;
    assert!(after["input"].as_str().unwrap().contains("• Product"));
    Ok(())
}

#[tokio::test]
async fn elapsed_retention_excludes_pinned_notes_and_cancels_pending_context() -> Answer<()> {
    static AT: AtomicI64 = AtomicI64::new(0);
    let (_root, d) = setup(|| AT.load(Ordering::SeqCst)).await;
    let mut draft = note("a", "shared", "Retained sentence");
    draft["retention_days"] = json!("2");
    d.call(request("one", "note", draft)).await?;
    AT.store(86400, Ordering::SeqCst);
    d.call(request(
        "one",
        "note-pin",
        json!({"id":"a","version":"1","pinned":"true"}),
    ))
    .await?;
    d.call(request(
        "one",
        "start",
        json!({"agent":"cpo","task":"DEMO-1","key":"demo"}),
    ))
    .await?;
    AT.store(2 * 86400, Ordering::SeqCst);
    let plan = d
        .call(request(
            "one",
            "preview",
            json!({"agent":"cpo","task":"DEMO-1"}),
        ))
        .await?;
    assert!(
        !plan["input"]
            .as_str()
            .unwrap()
            .contains("Retained sentence")
    );
    assert_eq!(d.tick("one").await?, "archived");
    let state = d.call(request("one", "state", json!({}))).await?;
    assert_eq!(state["runs"][0]["status"], "cancelled");
    assert_eq!(state["notes"][0]["status"], "archived");
    Ok(())
}

#[tokio::test]
async fn files_and_confirmed_removal_stay_local() -> Answer<()> {
    let (root, d) = setup(|| 0).await;
    d.call(request(
        "one",
        "note",
        note("a", "shared", "Grüße\n![link](example)"),
    ))
    .await?;
    d.call(request("one", "note", note("b", "private", "Personal")))
        .await?;
    d.call(request("two", "note", note("a", "shared", "Foreign")))
        .await?;
    for format in ["markdown", "json"] {
        let response = d
            .call(request(
                "one",
                "memory-file",
                json!({"scope":"shared","format":format,"confirm":"one"}),
            ))
            .await?;
        let path = std::path::Path::new(response["path"].as_str().unwrap());
        assert_eq!(path.parent(), Some(root.path()));
        let content = std::fs::read_to_string(path).unwrap();
        assert!(
            content.contains("Grüße")
                && !content.contains("Personal")
                && !content.contains("Foreign")
        );
        if format == "markdown" {
            assert!(content.contains("\n    ![link]"))
        }
    }
    assert!(
        d.call(request(
            "one",
            "note-remove",
            json!({"id":"a","version":"1"})
        ))
        .await
        .is_err()
    );
    let removal = d
        .call(request(
            "one",
            "note-remove",
            json!({"id":"a","version":"1","confirm":"a"}),
        ))
        .await?;
    assert!(std::path::Path::new(removal["backup"]["path"].as_str().unwrap()).is_file());
    assert_eq!(
        d.call(request("one", "note-history", json!({"id":"a"})))
            .await?,
        json!([])
    );
    assert!(
        d.call(request("one", "note", note("a", "shared", "stale")))
            .await
            .is_err()
    );
    assert_eq!(
        d.call(request("two", "note-history", json!({"id":"a"})))
            .await?[0]["text"],
        "Foreign"
    );
    Ok(())
}
