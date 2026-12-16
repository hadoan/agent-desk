use contracts::Request;
use engine::{Answer, Desk};
use serde_json::{Value, json};
async fn call(d: &Desk, action: &str, args: Value) -> Answer {
    d.call(Request {
        workspace: "one".into(),
        action: action.into(),
        args: serde_json::from_value(args).unwrap(),
    })
    .await
}
// Import-free memory.copy provider. See docs/restricted.md
const MODULE: &str = "0061736d0100000001060160017f017f030201000503010002071502066d656d6f727902000864726166745f763100000a120110004180800441002000fc0a000020000b";
const PIN: &str = "d85620344aaf46af09c7574f939de8a743c2c390de7a05d2e02e3d233901a99b";

#[tokio::test]
async fn supervised_local_module_is_pinned_single_use_and_reviewed() -> Answer<()> {
    let tmp = tempfile::tempdir().unwrap();
    let d = Desk::at(tmp.path().into(), || 1770000000).await?;
    call(&d, "init", json!({"template":"demo"})).await?;
    let v = call(&d, "state", json!({})).await?;
    let mut role = v["agents"]
        .as_array()
        .unwrap()
        .iter()
        .find(|r| r["id"] == "cpo")
        .unwrap()
        .clone();
    role["runtime"] = json!("manual");
    call(&d, "agent", role).await?;
    let id = call(
        &d,
        "start",
        json!({"task":"DEMO-1","agent":"cpo","runtime":"manual","key":"first"}),
    )
    .await?;
    d.tick("one").await?;
    let connection = json!({"agent":"cpo","provider":"wasm-v1","model":PIN,"confirm":"pin-local"});
    call(&d, "connect", connection.clone()).await?;
    call(
        &d,
        "spend-config",
        json!({"monthly":"200","per_run":"100","currency":"EUR","agent":""}),
    )
    .await?;
    let p = call(&d, "supervised-preview", id.clone()).await?;
    assert_eq!(p["processing"], "local only");
    let mut approve = json!({"id":id["id"],"fingerprint":p["fingerprint"],"expires":p["expires"],"confirm":"send-once","module":"00"});
    assert_eq!(
        call(&d, "supervise", approve.clone()).await.unwrap_err(),
        "module digest mismatch"
    );
    approve["module"] = json!(MODULE);
    call(&d, "connect", connection).await?;
    assert_eq!(
        call(&d, "supervise", approve.clone()).await.unwrap_err(),
        "stale authorization"
    );
    let p = call(&d, "supervised-preview", id).await?;
    approve["fingerprint"] = p["fingerprint"].clone();
    call(&d, "supervise", approve.clone()).await?;
    assert!(call(&d, "supervise", approve).await.is_err());
    for _ in 0..100 {
        let s = call(&d, "state", json!({})).await?;
        let r = &s["runs"][0];
        if r["status"] != "supervising" {
            assert_eq!(r["status"], "succeeded", "{r}");
            assert_eq!(r["decision"], "pending");
            assert_eq!(r["text"], p["input"]);
            assert!(!s.to_string().contains(MODULE));
            return Ok(());
        }
        tokio::time::sleep(std::time::Duration::from_millis(20)).await;
    }
    Err("draft timed out".into())
}
