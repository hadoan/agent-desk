//! Only substitute the external operation. Authorize and persist through the
//! real engine, including isolated databases and concurrent consumption.
use super::*;
const NOW: i64 = 1770000000;
const W: &str = "subscription";
fn fields(value: Value) -> Args {
    serde_json::from_value(value).unwrap()
}
fn request(action: &str, data: Value) -> Request {
    Request {
        workspace: W.into(),
        action: action.into(),
        args: fields(data),
    }
}
async fn sample() -> Answer<(tempfile::TempDir, Desk, String)> {
    let dir = tempfile::tempdir().unwrap();
    let d = Desk::at(dir.path().into(), || NOW).await?;
    d.call(request("init", json!({"template":"demo"}))).await?;
    let (mut c, v) = d.load(W).await?.unwrap();
    c.bind_codex("cpo", &"a".repeat(64), "default");
    c.data
        .agents
        .iter_mut()
        .find(|x| x.id == "cpo")
        .unwrap()
        .runtime = CODEX.into();
    d.save(W, v, &mut c, "codex-connect", "owner", NOW).await?;
    let start = request(
        "start",
        json!({"agent":"cpo","runtime":"codex","task":"DEMO-1","key":"first"}),
    );
    let created = d.call(start.clone()).await?;
    assert_eq!(d.call(start).await?, created);
    let id = created["id"].as_str().unwrap().to_owned();
    assert_eq!(d.tick(W).await?, "idle");
    let (c, _) = d.load(W).await?.unwrap();
    assert_eq!(c.data.runs[0].status, "manual");
    assert!(c.attempts.is_empty() && c.transmissions.is_empty());
    assert!(
        d.call(request("result", json!({"id":id,"text":"not generated"})))
            .await
            .is_err()
    );
    Ok((dir, d, id))
}
fn consent(c: &Company, id: &str) -> Answer<Args> {
    let preview = c.preview_supervised(id, NOW)?;
    assert_eq!(preview["destination"], subscription::DESTINATION);
    assert_eq!(preview["provider"], CODEX);
    assert_eq!(preview["tools"], json!([]));
    assert_eq!(preview["processing"], "remote");
    Ok(fields(
        json!({"id":id,"expires":preview["expires"],"fingerprint":preview["fingerprint"],"confirm":"send-once"}),
    ))
}
async fn send(d: &Desk, c: Company, v: i64, a: &Args, f: Fixture) -> Answer {
    let preview = c.authorize_supervised(a, NOW)?;
    let dispatch = Dispatch {
        id: get(a, "id").into(),
        preview,
        scheduled: false,
        guest: Some((SLOTS.acquire().await.unwrap(), Runner::Fixture(f))),
    };
    d.dispatch_draft(W, c, v, NOW, dispatch).await
}
async fn finish(d: &Desk) -> Answer<Company> {
    for _ in 0..250 {
        let (c, _) = d.load(W).await?.unwrap();
        if c.data.runs[0].status != "supervising" {
            return Ok(c);
        }
        tokio::time::sleep(std::time::Duration::from_millis(20)).await;
    }
    Err("still supervising".into())
}
fn complete(input: &str, _: &std::sync::atomic::AtomicBool) -> Answer<Draft> {
    assert!(input.contains("shared calendar"));
    adapters::cli::Cli::Codex
        .decode(
            true,
            br#"{"type":"thread.started","thread_id":"test"}
{"type":"turn.started"}
{"type":"item.completed","item":{"type":"agent_message","text":"Review the calendar."}}
{"type":"turn.completed","usage":{"input_tokens":125,"output_tokens":7}}"#,
        )
        .map_err(|_| "protocol".into())
}

#[tokio::test]
async fn one_confirmed_send_records_usage_and_reopens_for_exact_review() -> Answer<()> {
    let (dir, d, id) = sample().await?;
    let (c, v) = d.load(W).await?.unwrap();
    let (racing, _) = d.load(W).await?.unwrap();
    let a = consent(&c, &id)?;
    assert!(c.authorize_supervised(&a, NOW + 300).is_err());
    send(&d, c, v, &a, complete).await?;
    assert!(
        send(&d, racing, v, &a, |_, _| panic!("replay"))
            .await
            .is_err()
    );
    let saved = finish(&d).await?;
    assert_eq!(saved.attempts.len(), 1);
    let attempt = &saved.attempts[0];
    assert_eq!(attempt.runtime, "codex / default");
    assert_eq!(attempt.tokens, Some(132));
    assert_eq!(saved.transmissions[&id]["outcome"], "draft");
    assert!(saved.authorize_supervised(&a, NOW).is_err());
    drop(d);
    let d = Desk::at(dir.path().into(), || NOW + 1).await?;
    let report = d
        .call(request("usage-report", json!({"group":"agent","days":"7"})))
        .await?;
    assert_eq!(report["rows"][0]["label"], "cpo");
    assert_eq!(report["total"]["tokens"], "132");
    assert_eq!(report["total"]["priced"], 0);
    assert!(report["total"]["estimated_usd"].is_null());
    let state = d
        .call(request("state", json!({"view":"run","record":id})))
        .await?;
    let run = &state["runs"][0];
    assert_eq!(run["decision"], "pending");
    assert_eq!(run["text"], "Review the calendar.");
    assert_eq!(run["runtime"], "codex");
    d.call(request(
        "decide",
        json!({"id":id,"decision":"approved","fingerprint":run["fingerprint"]}),
    ))
    .await?;
    Ok(())
}

#[tokio::test]
async fn usage_keeps_cache_rates_unknowns_and_time_windows_separate() -> Answer<()> {
    let (_dir, d, _id) = sample().await?;
    assert!(
        d.as_member(request("usage-report", json!({})), "member")
            .await
            .is_err()
    );
    let (mut c, _) = d.load(W).await?.unwrap();
    for (model, time) in [
        ("claude-sonnet-4-6", NOW),
        ("claude-unknown", NOW),
        ("claude-sonnet-4-6", NOW - 7 * 86400),
    ] {
        let mut a = execution::Attempt::start(&c.data.runs[0], time, String::new());
        a.runtime = format!("anthropic / {model}");
        a.record_usage(Some(100), Some(20));
        a.cache_write = Some(4);
        a.cache_read = Some(11);
        c.attempts.push(a);
    }
    let mut legacy = execution::Attempt::start(&c.data.runs[0], NOW, String::new());
    legacy.runtime = "anthropic / claude-sonnet-4-6".into();
    legacy.record_usage(Some(u64::MAX), None);
    c.attempts.push(legacy);
    let report = usage::report(&c, &fields(json!({"days":"7","group":"task"})), NOW)?;
    assert_eq!(report["rows"][0]["label"], "DEMO-1");
    let t = &report["total"];
    assert_eq!(t["requests"], 3);
    assert_eq!(t["priced"], 1);
    assert_eq!(t["incomplete"], 1);
    assert_eq!(t["tokens"], (u128::from(u64::MAX) + 270).to_string());
    assert_eq!(t["estimated_usd"], "0.00061830");
    let all = usage::report(&c, &fields(json!({"group":"day"})), NOW)?;
    assert_eq!(all["rows"].as_array().unwrap().len(), 2);
    assert_eq!(all["total"]["estimated_usd"], "0.00123660");
    assert!(usage::report(&c, &fields(json!({"group":"input"})), NOW).is_err());
    Ok(())
}
#[tokio::test]
async fn failed_subscription_does_not_retry_or_fall_back() -> Answer<()> {
    let (_dir, d, id) = sample().await?;
    let (c, v) = d.load(W).await?.unwrap();
    let a = consent(&c, &id)?;
    send(&d, c, v, &a, |_, _| Err("not for persistence".into())).await?;
    let saved = finish(&d).await?;
    assert_eq!(saved.data.runs[0].status, "needs_reconciliation");
    assert_eq!(saved.transmissions[&id]["outcome"], "uncertain");
    assert!(!saved.view()?.to_string().contains("not for persistence"));
    assert_eq!(d.tick(W).await?, "idle");
    assert!(saved.authorize_supervised(&a, NOW).is_err());
    Ok(())
}

#[tokio::test]
async fn revision_disconnect_and_permission_revocation_fence_the_preview() -> Answer<()> {
    let (_dir, d, id) = sample().await?;
    let (mut c, _) = d.load(W).await?.unwrap();
    let a = consent(&c, &id)?;
    assert!(c.invalidate_codex_previews());
    assert!(c.authorize_supervised(&a, NOW).is_err());
    assert_eq!(c.codex_binding("cpo")?.model, "default");
    assert_eq!(c.agent("cpo")?.runtime, CODEX);
    let a = consent(&c, &id)?;
    c.bind_codex("cpo", &"b".repeat(64), "other");
    assert!(c.authorize_supervised(&a, NOW).is_err());
    for capability in ["Manual handoff", "Supervised drafting"] {
        let (mut c, _) = d.load(W).await?.unwrap();
        c.change_access(&fields(json!({"scope":"agent","id":"cpo","capability":capability,"version":"0","allow":"false"})))?;
        assert!(c.authorize_supervised(&a, NOW).is_err());
        assert_eq!(c.data.runs[0].status, "cancelled");
    }
    assert!(d.call(request("schedule",json!({"id":"daily","task":"DEMO-1","agent":"cpo","enabled":"true","rule":"daily","zone":"UTC","time":"09:45"}))).await.is_err());
    d.call(request("disconnect", json!({"agent":"cpo"})))
        .await?;
    let (c, _) = d.load(W).await?.unwrap();
    assert_eq!(c.agent("cpo")?.runtime, "manual");
    assert_eq!(c.data.runs[0].status, "cancelled");
    assert!(c.connections.is_empty());
    Ok(())
}

#[tokio::test]
async fn late_subscription_result_cannot_undo_disconnect() -> Answer<()> {
    use std::sync::atomic::{AtomicBool, Ordering};
    static STARTED: AtomicBool = AtomicBool::new(false);
    static STOPPED: AtomicBool = AtomicBool::new(false);
    let (_dir, d, id) = sample().await?;
    let (c, v) = d.load(W).await?.unwrap();
    let a = consent(&c, &id)?;
    send(&d, c, v, &a, |input, stop| {
        STARTED.store(true, Ordering::Release);
        for _ in 0..600 {
            if stop.load(Ordering::Acquire) {
                STOPPED.store(true, Ordering::Release);
                return complete(input, stop);
            }
            std::thread::sleep(std::time::Duration::from_millis(10));
        }
        Err("cancellation timed out".into())
    })
    .await?;
    for _ in 0..100 {
        if STARTED.load(Ordering::Acquire) {
            break;
        }
        tokio::time::sleep(std::time::Duration::from_millis(20)).await;
    }
    assert!(STARTED.load(Ordering::Acquire));
    d.call(request("disconnect", json!({"agent":"cpo"})))
        .await?;
    for _ in 0..200 {
        if STOPPED.load(Ordering::Acquire) {
            break;
        }
        tokio::time::sleep(std::time::Duration::from_millis(20)).await;
    }
    assert!(STOPPED.load(Ordering::Acquire));
    let (state, _) = d.load(W).await?.unwrap();
    assert_eq!(state.data.runs[0].status, "cancelled");
    assert!(state.data.runs[0].text.is_empty());
    assert_eq!(state.transmissions[&id]["outcome"], "uncertain");
    assert!(state.attempts[0].ended.is_some());
    Ok(())
}

#[tokio::test]
async fn hard_budget_blocks_even_a_previously_authorized_preview() -> Answer<()> {
    let (_dir, d, id) = sample().await?;
    let (c, _) = d.load(W).await?.unwrap();
    let a = consent(&c, &id)?;
    d.call(request(
        "spend-config",
        json!({"currency":"EUR","monthly":"100","per_run":"100"}),
    ))
    .await?;
    let (state, _) = d.load(W).await?.unwrap();
    assert_eq!(
        state.authorize_supervised(&a, NOW).unwrap_err(),
        "unknown provider cost cannot satisfy a hard budget"
    );
    assert!(state.transmissions.is_empty());
    Ok(())
}
