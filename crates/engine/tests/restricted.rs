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
#[tokio::test]
async fn local_slot_is_one_use_and_rechecked_after_restart() -> Answer<()> {
    use std::sync::atomic::{AtomicI64, Ordering};
    static CLOCK: AtomicI64 = AtomicI64::new(1770000000);
    for case in ["success", "changed", "revoked", "missed", "permission"] {
        CLOCK.store(1770000000, Ordering::SeqCst);
        let tmp = tempfile::tempdir().unwrap();
        let d = Desk::at(tmp.path().into(), || CLOCK.load(Ordering::SeqCst)).await?;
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
        call(&d,"schedule",json!({"id":"once","time":"09:45","zone":"UTC","rule":"daily","agent":"cpo","task":"DEMO-1","enabled":"true"})).await?;
        let slot = json!({"id":"once"});
        call(&d,"connect",json!({"agent":"cpo","provider":"ollama","model":"offline","confirm":"unknown-destination"})).await?;
        assert!(call(&d, "local-slot-preview", slot.clone()).await.is_err());
        call(
            &d,
            "connect",
            json!({"agent":"cpo","provider":"wasm-v1","model":PIN,"confirm":"pin-local"}),
        )
        .await?;
        let p = call(&d, "local-slot-preview", slot.clone()).await?;
        let approve = json!({"id":"once","fingerprint":p["fingerprint"],"expires":p["expires"],"confirm":"allow-next-slot","module":MODULE});
        call(&d, "local-slot-grant", approve.clone()).await?;
        let snapshot = call(&d, "state", json!({})).await?;
        assert_eq!(snapshot["localGrants"]["once"]["model"], PIN);
        assert!(!snapshot.to_string().contains(MODULE));
        match case {
            "changed" => {
                call(&d,"note",json!({"id":"n","scope":"shared","status":"active","text":"new context","version":"0"})).await?;
            }
            "revoked" => {
                call(&d, "local-slot-revoke", slot).await?;
                assert!(call(&d, "local-slot-grant", approve.clone()).await.is_err());
            }
            "permission" => {
                call(&d,"permission",json!({"scope":"agent","id":"cpo","capability":"Supervised drafting","version":"0","allow":"false"})).await?;
            }
            _ => (),
        }
        drop(d);
        let due = p["due"].as_i64().unwrap();
        CLOCK.store(
            if case == "missed" { due + 300 } else { due },
            Ordering::SeqCst,
        );
        let d = Desk::at(tmp.path().into(), || CLOCK.load(Ordering::SeqCst)).await?;
        d.tick("one").await?;
        d.tick("one").await?;
        let state = call(&d, "state", json!({})).await?;
        assert_eq!(state["localGrants"], json!({}));
        if case == "success" {
            assert_eq!(state["runs"][0]["decision"], "pending", "{}", state["runs"]);
            assert_eq!(state["runs"][0]["text"], p["input"]);
            assert_eq!(state["runs"].as_array().unwrap().len(), 1);
        } else {
            assert_eq!(state["transmissions"], json!({}), "{case}");
        }
        assert!(call(&d, "local-slot-grant", approve).await.is_err());
    }
    Ok(())
}
