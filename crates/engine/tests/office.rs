use contracts::Request;
use engine::{Answer, Desk};
use serde_json::{Value, json};
use std::sync::atomic::{AtomicI64, Ordering};
fn request(w: &str, action: &str, a: Value) -> Request {
    Request {
        workspace: w.into(),
        action: action.into(),
        args: serde_json::from_value(a).unwrap(),
    }
}
async fn call(d: &Desk, a: &str, m: Value) -> Answer {
    d.call(request("one", a, m)).await
}
async fn office() -> (tempfile::TempDir, Desk) {
    let tmp = tempfile::Builder::new()
        .prefix("Đ office ")
        .tempdir()
        .unwrap();
    let d = Desk::at(tmp.path().into(), || 1770000000).await.unwrap();
    call(&d, "init", json!({"template":"demo"})).await.unwrap();
    (tmp, d)
}
fn plan() -> Value {
    json!({"task":"DEMO-1","agent":"cpo","runtime":"demo","key":"first"})
}
#[tokio::test]
async fn offline_review_restore() -> Answer<()> {
    let (tmp, d) = office().await;
    let id = call(&d, "start", plan()).await?;
    assert_eq!(id, call(&d, "start", plan()).await?);
    let mut bad = plan();
    bad["task"] = json!("else");
    assert!(call(&d, "start", bad).await.is_err());
    drop(d);
    let d = Desk::at(tmp.path().into(), || 1770000001).await?;
    let _ = tokio::join!(d.tick("one"), d.tick("one"));
    let state = call(&d, "state", json!({})).await?;
    let r = &state["runs"][0];
    assert_eq!(r["status"], "succeeded");
    assert_eq!(r["attempt"], 1);
    let review = json!({"id":r["id"],"fingerprint":r["fingerprint"],"decision":"approved"});
    assert!(
        d.as_member(request("one", "decide", review.clone()), "cpo")
            .await
            .is_err()
    );
    call(
        &d,
        "edit",
        json!({"id":r["id"],"text":"edited","destination":"other"}),
    )
    .await?;
    assert!(call(&d, "decide", review).await.is_err());
    let b = call(&d, "backup", json!({})).await?;
    call(&d, "restore", json!({"id":b["id"],"confirm":"one"})).await?;
    let restored = call(&d, "state", json!({})).await?;
    assert_eq!(restored["runs"][0]["id"], id["id"]);
    assert_eq!(restored["paused"], true);
    Ok(())
}
#[tokio::test]
async fn exclusive_claim_and_budget() -> Answer<()> {
    let (_tmp, d) = office().await;
    call(&d, "task", json!({"id":"T","title":"Test"})).await?;
    let (a, b) = tokio::join!(
        call(&d, "claim", json!({"task":"T","agent":"cto"})),
        call(&d, "claim", json!({"task":"T","agent":"seo"}))
    );
    assert_ne!(a.is_ok(), b.is_ok());
    let who = if a.is_ok() { "cto" } else { "seo" };
    call(&d, "budget", json!({"limit":"1"})).await?;
    let (a, b) = tokio::join!(
        call(&d, "start", plan()),
        call(&d, "start", json!({"task":"T","agent":who,"key":"other"}))
    );
    assert_ne!(a.is_ok(), b.is_ok());
    call(&d, "emergency", json!({})).await?;
    d.tick("one").await?;
    assert_eq!(
        call(&d, "state", json!({})).await?["runs"][0]["status"],
        "cancelled"
    );
    Ok(())
}
#[tokio::test]
async fn source_binding_and_private_memory() -> Answer<()> {
    let (tmp, d) = office().await;
    let path = tmp.path().join("brief");
    std::fs::create_dir(&path).unwrap();
    std::fs::write(
        path.join("SKILL.md"),
        "---\r\nname: brief\r\ndescription: Check facts\r\n---\r\nVerify",
    )
    .unwrap();
    std::fs::write(path.join("helper.txt"), "initial").unwrap();
    call(&d, "skill", json!({"id":"other","path":path})).await?;
    let s = call(&d, "state", json!({})).await?;
    let skill = &s["skills"][1];
    assert_eq!(skill["name"], s["skills"][0]["name"]);
    call(
        &d,
        "review-skill",
        json!({"id":"other","digest":skill["digest"]}),
    )
    .await?;
    let mut agent = s["agents"]
        .as_array()
        .unwrap()
        .iter()
        .find(|x| x["id"] == "cpo")
        .unwrap()
        .clone();
    agent["skill"] = json!("other");
    call(&d, "agent", agent).await?;
    call(
        &d,
        "note",
        json!({"id":"n","text":"private-text","scope":"private","status":"active"}),
    )
    .await?;
    assert!(
        !call(&d, "preview", plan())
            .await?
            .to_string()
            .contains("private-text")
    );
    d.call(request("two", "init", json!({"template":"existing"})))
        .await?;
    assert!(
        !d.call(request("two", "state", json!({})))
            .await?
            .to_string()
            .contains("private-text")
    );
    call(&d, "start", plan()).await?;
    std::fs::write(path.join("helper.txt"), "changed").unwrap();
    d.tick("one").await?;
    assert_eq!(
        call(&d, "state", json!({})).await?["runs"][0]["status"],
        "failed"
    );
    Ok(())
}
#[tokio::test]
async fn overnight() -> Answer<()> {
    static CLOCK: AtomicI64 = AtomicI64::new(1770000000);
    let (tmp, d) = office().await;
    call(&d,"schedule",json!({"id":"morning","task":"DEMO-1","agent":"cpo","enabled":"true","rule":"daily","zone":"Europe/Berlin","time":"09:45"})).await?;
    let n = call(&d, "next", json!({"id":"morning"})).await?;
    drop(d);
    CLOCK.store(n[0]["utc"].as_i64().unwrap(), Ordering::SeqCst);
    let d = Desk::at(tmp.path().into(), || CLOCK.load(Ordering::SeqCst)).await?;
    let _ = tokio::join!(d.tick("one"), d.tick("one"));
    d.tick("one").await?;
    CLOCK.fetch_add(86400 * 5 + 500, Ordering::SeqCst);
    d.tick("one").await?;
    let state = call(&d, "state", json!({})).await?;
    assert_eq!(state["runs"].as_array().unwrap().len(), 1);
    assert_eq!(state["runs"][0]["status"], "succeeded");
    Ok(())
}
