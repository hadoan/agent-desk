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
async fn note_privacy_and_stale_edits() -> Answer<()> {
    let (_tmp, d) = office().await;
    assert!(call(&d,"agent",json!({"id":"private","name":"Unsafe","role":"Test","status":"active","kind":"agent","runtime":"demo"})).await.is_err());
    let mut note = json!({"id":"n","scope":"shared","status":"active","text":"old context","review_date":"2025-01-01","version":"0"});
    call(&d, "note", note.clone()).await?;
    assert!(
        !call(&d, "preview", plan())
            .await?
            .to_string()
            .contains("old context")
    );
    assert_eq!(d.tick("one").await?, "archived");
    note["review_date"] = json!("");
    assert!(call(&d, "note", note.clone()).await.is_err());
    note["version"] = json!("1");
    assert!(call(&d, "note", note.clone()).await.is_err());
    note["version"] = json!("2");
    call(&d, "note", note.clone()).await?;
    call(&d, "start", plan()).await?;
    note["version"] = json!("3");
    note["scope"] = json!("private");
    call(&d, "note", note).await?;
    assert_eq!(
        call(&d, "state", json!({})).await?["runs"][0]["status"],
        "cancelled"
    );
    Ok(())
}
#[tokio::test]
async fn bounded_backoff_reuses_receipt() -> Answer<()> {
    static AT: AtomicI64 = AtomicI64::new(1770000000);
    let (tmp, _d) = office().await;
    let d = Desk::at(tmp.path().into(), || AT.load(Ordering::SeqCst)).await?;
    let mut role = call(&d, "state", json!({})).await?["agents"]
        .as_array()
        .unwrap()
        .iter()
        .find(|r| r["id"] == "cpo")
        .unwrap()
        .clone();
    role["runtime"] = json!("demo-timeout");
    call(&d, "agent", role).await?;
    let mut cmd = plan();
    cmd["runtime"] = json!("demo-timeout");
    let start = call(&d, "start", cmd.clone()).await?;
    for delay in [10, 20] {
        assert_eq!(d.tick("one").await?["status"], "retry_wait");
        assert_eq!(d.tick("one").await?, "idle");
        AT.fetch_add(delay, Ordering::SeqCst);
    }
    assert_eq!(d.tick("one").await?["status"], "failed");
    assert_eq!(call(&d, "start", cmd).await?, start);
    let v = call(&d, "state", json!({})).await?;
    assert_eq!(v["used"], 1);
    assert_eq!(v["attempts"].as_array().unwrap().len(), 3);
    Ok(())
}
#[tokio::test]
async fn claude_handoff_imports_only_completed_text_for_review() -> Answer<()> {
    let (_tmp, d) = office().await;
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
    let mut cmd = plan();
    cmd["runtime"] = json!("manual");
    let id = call(&d, "start", cmd).await?;
    d.tick("one").await?;
    let mut output =
        json!({"type":"result","subtype":"success","result":"Draft ✓","session_id":"discard-me"});
    for stop in ["tool_use", "max_tokens", "end_turn"] {
        output["stop_reason"] = json!(stop);
        let args = json!({"id":id["id"],"format":"claude-json","text":output.to_string()});
        let result = call(&d, "result", args).await;
        if stop == "end_turn" {
            result?;
        } else {
            assert!(result.is_err());
        }
    }
    let state = call(&d, "state", json!({})).await?;
    assert_eq!(state["runs"][0]["text"], "Draft ✓");
    assert_eq!(state["runs"][0]["decision"], "pending");
    assert!(!state.to_string().contains("discard-me"));
    Ok(())
}
#[tokio::test]
async fn no_supervised_send_without_exact_context() -> Answer<()> {
    let (_tmp, d) = office().await;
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
    let mut cmd = plan();
    cmd["runtime"] = json!("manual");
    let id = call(&d, "start", cmd).await?;
    d.tick("one").await?;
    assert!(call(&d, "supervised-preview", id.clone()).await.is_err());
    let mut connection = json!({"agent":"cpo","provider":"ollama","model":"offline-fixture","confirm":"unknown-destination"});
    #[cfg(windows)]
    {
        let mut api = json!({"agent":"cpo","provider":"anthropic","model":"claude-fixture","confirm":"unknown-destination"});
        assert!(call(&d, "connect", api.clone()).await.is_err());
        api["confirm"] = json!("paid-api-limit");
        call(&d, "connect", api.clone()).await?;
        let plan = call(&d, "supervised-preview", id.clone()).await?;
        assert_eq!(plan["destination"], "https://api.anthropic.com/v1/messages");
        assert_eq!(plan["processing"], "remote");
        assert_eq!(plan["model"], "claude-fixture");
        api["model"] = json!("https://example.invalid");
        assert!(call(&d, "connect", api).await.is_err());
        assert!(
            call(
                &d,
                "provider-models",
                json!({"provider":"anthropic","confirm":"anthropic"})
            )
            .await
            .is_err()
        );
    }
    for (name, port) in [("llama-cpp", 8080), ("vllm", 8000)] {
        let mut local = connection.clone();
        local["provider"] = json!(name);
        call(&d, "connect", local).await?;
        let preview = call(&d, "supervised-preview", id.clone()).await?;
        assert_eq!(
            preview["destination"],
            format!("http://127.0.0.1:{port}/v1/chat/completions")
        );
        assert_eq!(preview["provider"], name);
    }
    call(&d, "connect", connection.clone()).await?;
    let p = call(&d, "supervised-preview", id.clone()).await?;
    let approve = json!({"id":id["id"],"fingerprint":p["fingerprint"],"expires":p["expires"],"confirm":"send-once"});
    connection["model"] = json!("replaced");
    call(&d, "connect", connection).await?;
    assert!(call(&d, "supervise", approve).await.is_err());
    call(
        &d,
        "spend-config",
        json!({"monthly":"200","per_run":"100","currency":"EUR","agent":""}),
    )
    .await?;
    assert!(call(&d, "supervised-preview", id).await.is_err());
    assert_eq!(
        call(&d, "state", json!({})).await?["runs"][0]["status"],
        "manual"
    );
    Ok(())
}
#[tokio::test]
async fn immutable_assets_survive_source_edits_and_restore() -> Answer<()> {
    let (tmp, d) = office().await;
    let path = tmp.path().join("evidence");
    std::fs::create_dir(&path).unwrap();
    std::fs::write(
        path.join("SKILL.md"),
        "---\nname: evidence\ndescription: Check supplied records\n---\nCompare sources.",
    )
    .unwrap();
    std::fs::write(path.join("sample.bin"), [1, 2, 255]).unwrap();
    call(&d, "skill", json!({"id":"source","path":path})).await?;
    let v = call(&d, "state", json!({})).await?;
    let hash = &v["skills"][1]["digest"];
    call(&d, "review-skill", json!({"id":"source","digest":hash})).await?;
    let b = call(&d, "backup", json!({})).await?;
    std::fs::write(path.join("sample.bin"), [9]).unwrap();
    call(&d, "restore", json!({"id":b["id"],"confirm":"one"})).await?;
    let saved = call(
        &d,
        "archive-skill",
        json!({"id":"source","digest":hash,"parent":tmp.path()}),
    )
    .await?;
    let original =
        adapters::skills::from_archive(std::path::Path::new(saved["path"].as_str().unwrap()))?;
    assert_eq!(original.files["sample.bin"], [1, 2, 255]);
    call(&d, "skill", json!({"id":"copy","archive":saved["path"]})).await?;
    let state = call(&d, "state", json!({})).await?;
    assert_eq!(state["skills"][2]["reviewed"], false);
    assert_eq!(state["skills"][2]["digest"], *hash);
    Ok(())
}
#[tokio::test]
async fn capabilities_intersect_and_fence() -> Answer<()> {
    let (_tmp, d) = office().await;
    let set = |scope: &str, id: &str, cap: &str, version: &str, allow: &str| json!({"scope":scope,"id":id,"capability":cap,"version":version,"allow":allow});
    call(
        &d,
        "note",
        json!({"id":"n","scope":"shared","status":"active","text":"shared-evidence"}),
    )
    .await?;
    assert!(
        call(&d, "preview", plan())
            .await?
            .to_string()
            .contains("shared-evidence")
    );
    call(
        &d,
        "permission",
        set("task", "DEMO-1", "Shared memory", "0", "false"),
    )
    .await?;
    assert!(
        !call(&d, "preview", plan())
            .await?
            .to_string()
            .contains("shared-evidence")
    );
    assert!(
        call(
            &d,
            "permission",
            set("agent", "cpo", "Draft offline", "0", "false")
        )
        .await
        .is_err()
    );
    assert!(
        call(&d, "permission", set("agent", "cpo", "Shell", "1", "true"))
            .await
            .is_err()
    );
    call(&d, "start", plan()).await?;
    call(
        &d,
        "permission",
        set("skill", "brief", "Draft offline", "1", "false"),
    )
    .await?;
    call(
        &d,
        "permission",
        set("workspace", "*", "Draft offline", "2", "true"),
    )
    .await?;
    assert!(call(&d, "preview", plan()).await.is_err());
    assert_eq!(d.tick("one").await?, "idle");
    call(
        &d,
        "permission",
        set("skill", "brief", "Draft offline", "3", "true"),
    )
    .await?;
    let mut second = plan();
    second["key"] = json!("two");
    call(&d, "start", second).await?;
    d.tick("one").await?;
    let v = call(&d, "state", json!({})).await?;
    assert_eq!(v["runs"][0]["status"], "cancelled");
    let r = &v["runs"][1];
    call(
        &d,
        "decide",
        json!({"id":r["id"],"fingerprint":r["fingerprint"],"decision":"approved"}),
    )
    .await?;
    call(
        &d,
        "permission",
        set("agent", "cpo", "Record delivery", "4", "false"),
    )
    .await?;
    assert!(
        call(
            &d,
            "receipt",
            json!({"id":r["id"],"fingerprint":r["fingerprint"],"text":"test"})
        )
        .await
        .is_err()
    );
    assert!(
        d.as_member(
            request(
                "one",
                "permission",
                set("workspace", "*", "Draft offline", "5", "true")
            ),
            "cto"
        )
        .await
        .is_err()
    );
    Ok(())
}
#[tokio::test]
async fn parallel_request_cannot_authorize_itself() -> Answer<()> {
    let (_tmp, d) = office().await;
    for k in ["actor", "workspace", "credentials", "grant"] {
        let mut bad = plan();
        bad[k] = json!("owner");
        assert!(call(&d, "start", bad).await.is_err());
    }
    let (a, b) = tokio::join!(call(&d, "start", plan()), call(&d, "start", plan()));
    assert_eq!(a?, b?);
    assert_eq!(call(&d, "state", json!({})).await?["used"], 1);
    Ok(())
}
#[tokio::test]
async fn expiry_and_clock_jump() -> Answer<()> {
    let (tmp, d) = office().await;
    call(&d, "start", plan()).await?;
    d.tick("one").await?;
    let r = &call(&d, "state", json!({})).await?["runs"][0];
    let future = Desk::at(tmp.path().into(), || 1770100000).await?;
    assert!(
        call(
            &future,
            "decide",
            json!({"id":r["id"],"fingerprint":r["fingerprint"],"decision":"approved"})
        )
        .await
        .is_err()
    );
    Ok(())
}
#[tokio::test]
async fn cycle_and_scheduled_edit() -> Answer<()> {
    let (tmp, d) = office().await;
    let state = call(&d, "state", json!({})).await?;
    let mut m = state["agents"]
        .as_array()
        .unwrap()
        .iter()
        .find(|r| r["id"] == "cmo")
        .unwrap()
        .clone();
    m["manager"] = json!("seo");
    assert!(call(&d, "agent", m).await.is_err());
    let mut definition = json!({"id":"once","time":"09:45","zone":"UTC","rule":"daily","agent":"cpo","task":"DEMO-1","enabled":"true"});
    call(&d, "schedule", definition.clone()).await?;
    let next = call(&d, "next", json!({"id":"once"})).await?;
    static AT: AtomicI64 = AtomicI64::new(0);
    AT.store(next[0]["utc"].as_i64().unwrap(), Ordering::SeqCst);
    let future = Desk::at(tmp.path().into(), || AT.load(Ordering::SeqCst)).await?;
    future.tick("one").await?;
    definition["enabled"] = json!("false");
    call(&future, "schedule", definition).await?;
    future.tick("one").await?;
    assert_eq!(
        call(&future, "state", json!({})).await?["runs"][0]["status"],
        "cancelled"
    );
    Ok(())
}
#[tokio::test]
async fn replace_runtime_pin_context_and_revoke() -> Answer<()> {
    let (_tmp, d) = office().await;
    let first = call(&d, "state", json!({})).await?;
    let mut role = first["agents"]
        .as_array()
        .unwrap()
        .iter()
        .find(|r| r["id"] == "cpo")
        .unwrap()
        .clone();
    let mut cmd = plan();
    for (i, runtime) in ["demo-cli", "demo-local"].into_iter().enumerate() {
        role["runtime"] = json!(runtime);
        call(&d, "agent", role.clone()).await?;
        cmd["runtime"] = json!(runtime);
        cmd["key"] = json!(format!("run-{i}"));
        let preview = call(&d, "preview", cmd.clone()).await?;
        cmd["plan"] = preview["plan"].clone();
        call(&d, "start", cmd.clone()).await?;
        d.tick("one").await?;
    }
    let current = call(&d, "state", json!({})).await?;
    assert_eq!(current["runs"][0]["agent"], current["runs"][1]["agent"]);
    assert_eq!(
        current["attempts"][0]["skill_digest"],
        current["attempts"][1]["skill_digest"]
    );
    assert_eq!(current["schedules"], first["schedules"]);
    assert_eq!(current["tasks"], first["tasks"]);
    let r = &current["runs"][0];
    call(
        &d,
        "agent",
        json!({"id":"review","kind":"human","name":"Reviewer","status":"active","manager":"owner"}),
    )
    .await?;
    call(&d, "grant", json!({"id":"review","role":"reviewer"})).await?;
    d.as_member(
        request(
            "one",
            "decide",
            json!({"id":r["id"],"fingerprint":r["fingerprint"],"decision":"approved"}),
        ),
        "review",
    )
    .await?;
    call(&d, "revoke", json!({"id":"review"})).await?;
    assert!(
        call(
            &d,
            "receipt",
            json!({"id":r["id"],"fingerprint":r["fingerprint"],"text":"synthetic"})
        )
        .await
        .is_err()
    );
    call(
        &d,
        "note",
        json!({"id":"change","scope":"shared","text":"revised","status":"active"}),
    )
    .await?;
    cmd["key"] = json!("new");
    assert!(call(&d, "start", cmd).await.is_err());
    Ok(())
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

#[tokio::test]
async fn restore_cannot_refund_spend_or_revive_permissions() -> Answer<()> {
    let (_tmp, d) = office().await;
    let deny = |capability: &str, version: &str| json!({"scope":"agent","id":"cto","capability":capability,"version":version,"allow":"false"});
    call(&d, "permission", deny("Shared memory", "0")).await?;
    let backup = call(&d, "backup", json!({})).await?;
    call(&d, "permission", deny("Scheduled runs", "1")).await?;
    call(&d, "budget", json!({"limit":"1"})).await?;
    call(&d, "start", plan()).await?;
    call(
        &d,
        "spend-config",
        json!({"currency":"EUR","monthly":"100","per_run":"100"}),
    )
    .await?;
    let hold = |run: &str| json!({"currency":"EUR","bound":"90","agent":"cpo","run":run});
    call(&d, "spend-reserve", hold("existing")).await?;
    call(&d, "restore", json!({"id":backup["id"],"confirm":"one"})).await?;
    let view = call(&d, "state", json!({})).await?;
    assert_eq!(view["policy"]["restrictions"].as_array().unwrap().len(), 2);
    assert_eq!(view["policy"]["version"], 3);
    assert!(
        call(&d, "permission", deny("Local Git", "2"))
            .await
            .is_err()
    );
    call(&d, "resume", json!({})).await?;
    let mut next = plan();
    next["key"] = json!("second");
    assert_eq!(
        call(&d, "start", next).await.unwrap_err(),
        "monthly limit reached"
    );
    assert_eq!(
        call(&d, "spend-entry", json!({"run":"existing"})).await?["status"],
        "reserved"
    );
    assert!(call(&d, "spend-reserve", hold("second")).await.is_err());
    Ok(())
}
