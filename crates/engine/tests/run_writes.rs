//! Run writes must remain equivalent to an inline workspace. All fixtures
//! use local synthetic records and the deterministic offline runtime.
use contracts::{Agent, Message, Request, Run, Task};
use engine::{Answer, Desk};
use serde_json::{Value, json};
use sqlx::{SqlitePool, sqlite::SqliteConnectOptions};
use tempfile::TempDir;

const NOW: i64 = 1770000000;

fn req(action: &str, fields: Value) -> Request {
    Request {
        workspace: "lab".into(),
        action: action.into(),
        args: serde_json::from_value(fields).unwrap(),
    }
}
fn start(key: &str) -> Request {
    req("start", json!({"task":"DEMO-1","agent":"cpo","key":key}))
}
fn decide(row: &Value, decision: &str) -> Request {
    req(
        "decide",
        json!({"id":row["id"],"fingerprint":row["fingerprint"],"decision":decision}),
    )
}

struct Lab {
    desk: Desk,
    db: SqlitePool,
    root: TempDir,
}

impl Lab {
    // Seed a legacy inline workspace. The first grant promotes only the
    // padded variant. All run transitions go through the public commands.
    async fn new(rows: bool, setup: impl FnOnce(&mut Value)) -> Answer<Self> {
        let root = tempfile::tempdir().unwrap();
        let desk = Desk::at(root.path().into(), || NOW).await?;
        desk.call(req("init", json!({"template":"demo"}))).await?;
        let db = sqlx::sqlite::SqlitePoolOptions::new()
            .max_connections(1)
            .connect_with(SqliteConnectOptions::new().filename(root.path().join("desk.sqlite")))
            .await
            .unwrap();
        let raw: String = sqlx::query_scalar("SELECT snapshot FROM spaces WHERE slug='lab'")
            .fetch_one(&db)
            .await
            .unwrap();
        let mut state: Value = serde_json::from_str(&raw).unwrap();
        state["data"]["agents"]
            .as_array_mut()
            .unwrap()
            .push(json!(Agent {
                id: "judge".into(),
                name: "Reviewer".into(),
                kind: "human".into(),
                status: "active".into(),
                ..Default::default()
            }));
        if rows {
            state["data"]["messages"] = json!(
                (0..130)
                    .map(|i| Message {
                        id: format!("archive-{i}"),
                        ack: true,
                        ..Default::default()
                    })
                    .collect::<Vec<_>>()
            );
        }
        setup(&mut state);
        sqlx::query("UPDATE spaces SET snapshot=? WHERE slug='lab'")
            .bind(state.to_string())
            .execute(&db)
            .await
            .unwrap();
        desk.call(req("grant", json!({"id":"judge","role":"reviewer"})))
            .await?;
        let lab = Self { desk, db, root };
        assert_eq!(lab.normalized().await, rows);
        Ok(lab)
    }
    async fn normalized(&self) -> bool {
        sqlx::query_scalar("SELECT EXISTS(SELECT 1 FROM workspace_layout WHERE slug='lab')")
            .fetch_one(&self.db)
            .await
            .unwrap()
    }
    async fn reopen(&self, clock: fn() -> i64) -> Answer<Desk> {
        Desk::at(self.root.path().into(), clock).await
    }
    async fn state(&self) -> Answer {
        self.desk.call(req("state", json!({}))).await
    }
    async fn version(&self) -> i64 {
        sqlx::query_scalar("SELECT version FROM spaces WHERE slug='lab'")
            .fetch_one(&self.db)
            .await
            .unwrap()
    }
    async fn audit(&self) -> Vec<(i64, String, String)> {
        sqlx::query_as("SELECT version,actor,action FROM audit WHERE slug='lab' ORDER BY version")
            .fetch_all(&self.db)
            .await
            .unwrap()
    }
}

// Row storage reads a run request through its own scoped loader. It must
// attach the same local handbook as a full workspace read.
#[tokio::test]
async fn scoped_run_requests_carry_the_workspace_handbook() -> Answer<()> {
    for rows in [false, true] {
        let lab = Lab::new(rows, |_| {}).await?;
        let folder = lab.root.path().join("workspaces/lab");
        std::fs::create_dir_all(&folder).unwrap();
        std::fs::write(folder.join("AGENTS.md"), "We sell trail maps.").unwrap();
        lab.desk.call(start("book")).await?;
        let state = lab.state().await?;
        let run = state["runs"]
            .as_array()
            .unwrap()
            .iter()
            .find(|r| r["task"] == "DEMO-1")
            .unwrap();
        assert!(
            run["input"]
                .as_str()
                .unwrap()
                .contains("We sell trail maps.")
        );
        std::fs::write(folder.join("AGENTS.md"), "password=fixture").unwrap();
        assert_eq!(
            lab.desk.call(start("blocked")).await.unwrap_err(),
            "workspace handbook unusable"
        );
    }
    Ok(())
}

fn manager_history(state: &mut Value) {
    let data = &mut state["data"];
    data["tasks"][0]["dependencies"] = json!(" first, second ");
    for (id, status) in [("first", "done"), ("second", "claimed")] {
        data["tasks"].as_array_mut().unwrap().push(json!(Task {
            id: id.into(),
            status: status.into(),
            owner: "cpo".into(),
            ..Default::default()
        }));
    }
    for id in ["report", "no-evidence"] {
        data["agents"].as_array_mut().unwrap().push(json!(Agent {
            id: id.into(),
            kind: "agent".into(),
            manager: "cpo".into(),
            status: "active".into(),
            ..Default::default()
        }));
    }
    // A tie must favor the later stored success, never a later failure
    // or a future success. The manager gets references only.
    for (id, created, status) in [
        ("tie-a", NOW - 10, "succeeded"),
        ("tie-b", NOW - 10, "succeeded"),
        ("older", NOW - 100000, "succeeded"),
        ("failed", NOW, "failed"),
        ("future", NOW + 1, "succeeded"),
    ] {
        data["runs"].as_array_mut().unwrap().push(json!(Run {
            id: id.into(),
            agent: "report".into(),
            runtime: "demo".into(),
            decision: "approved".into(),
            created,
            status: status.into(),
            input: "private prompt".into(),
            text: "private result".into(),
            ..Default::default()
        }));
    }
}

async fn exercise(rows: bool) -> Answer<(String, Vec<(i64, String, String)>)> {
    let lab = Lab::new(rows, manager_history).await?;
    let d = &lab.desk;
    assert_eq!(
        d.call(start("first")).await.unwrap_err(),
        "unfinished dependency"
    );
    d.call(req("complete", json!({"task":"second","agent":"cpo"})))
        .await?;
    d.call(req("budget", json!({"limit":"1"}))).await?;
    d.call(req(
        "spend-config",
        json!({"currency":"EUR","monthly":"100","per_run":"100"}),
    ))
    .await?;
    d.call(req(
        "spend-reserve",
        json!({"run":"hold","agent":"cpo","bound":"90","currency":"EUR"}),
    ))
    .await?;
    let hold = d.call(req("spend-entry", json!({"run":"hold"}))).await?;
    let mut request = start("first");
    let preview = || req("preview", json!({"task":"DEMO-1","agent":"cpo"}));
    let old = d.call(preview()).await?;
    request
        .args
        .insert("plan".into(), old["plan"].as_str().unwrap().into());
    for (id, scope) in [
        ("shared-data", "shared"),
        ("role-data", "cpo"),
        ("private-data", "private"),
    ] {
        d.call(req(
            "note",
            json!({"id":id,"text":id,"scope":scope,"status":"active"}),
        ))
        .await?;
    }
    assert_eq!(
        d.call(request.clone()).await.unwrap_err(),
        "context changed, preview again"
    );
    let plan = d.call(preview()).await?;
    request
        .args
        .insert("plan".into(), plan["plan"].as_str().unwrap().into());
    let receipt = d.call(request.clone()).await?;
    let id = receipt["id"].as_str().unwrap();
    let peer = lab.reopen(|| NOW).await?;
    assert_eq!(peer.call(request.clone()).await?, receipt);
    assert_eq!(
        peer.call(start("first")).await.unwrap_err(),
        "request key conflict"
    );
    assert_eq!(
        peer.call(start("over-budget")).await.unwrap_err(),
        "monthly limit reached"
    );
    let before = lab.state().await?;
    let queued = before["runs"].as_array().unwrap().last().unwrap();
    assert_eq!(queued["input"], plan["input"]);
    let input = queued["input"].as_str().unwrap();
    assert!(input.contains("report: recent result tie-b (demo, approved)"));
    assert!(input.contains("no-evidence: missing completed evidence"));
    assert!(input.contains("role-data") && input.contains("shared-data"));
    assert!(!input.contains("private"));
    assert_eq!(peer.tick("lab").await?["status"], "succeeded");
    assert_eq!(peer.tick("lab").await?, "idle");
    let after = lab.state().await?;
    assert_eq!(after["used"], 1);
    let pending = after["runs"].as_array().unwrap().last().unwrap();
    assert_eq!(pending["id"], id);
    assert_eq!(pending["decision"], "pending");
    assert_eq!(
        after["attempts"][0]["skill_digest"],
        after["skills"][0]["digest"]
    );
    let approve = decide(pending, "approved");
    assert!(d.as_member(approve.clone(), "cpo").await.is_err());
    let mut stale = approve.clone();
    stale.args.insert("fingerprint".into(), "obsolete".into());
    assert_eq!(
        d.as_member(stale, "judge").await.unwrap_err(),
        "stale or invalid review"
    );
    peer.as_member(approve.clone(), "judge").await?;
    assert!(d.call(approve).await.is_err());
    assert_eq!(d.call(request).await?, receipt);
    assert_eq!(
        d.call(req("spend-entry", json!({"run":"hold"}))).await?,
        hold
    );
    assert_eq!(lab.normalized().await, rows);
    let mut final_state = lab.state().await?;
    assert_eq!(final_state["runs"][5]["decision"], "approved");
    // Omit padding and independently generated correlation IDs. Compare
    // the audit trail separately, including reviewer identity and versions.
    final_state["messages"] = json!([]);
    final_state["events"] = json!([]);
    let fp = pending["fingerprint"].as_str().unwrap();
    assert!(!fp.is_empty());
    assert_eq!(final_state["runs"][5]["fingerprint"], fp);
    let canonical = final_state
        .to_string()
        .replace(id, "RUN-ID")
        .replace(fp, "FINGERPRINT");
    let audit = lab.audit().await;
    assert_eq!(
        audit.last().unwrap(),
        &(lab.version().await, "judge".into(), "decide".into())
    );
    d.call(req("revoke", json!({"id":"judge"}))).await?;
    assert_eq!(lab.state().await?["runs"][5]["decision"], "changes");
    Ok((canonical, audit))
}

#[tokio::test]
async fn normalized_commands_match_inline_context_usage_review_and_audit() -> Answer<()> {
    assert_eq!(exercise(false).await?, exercise(true).await?);
    Ok(())
}

// Compare all mutable storage involved in a run, including maps hidden by
// owner views. A rejected audit must not consume a key or leave an orphan.
async fn storage(db: &SqlitePool) -> Vec<String> {
    sqlx::query_scalar("SELECT json_array('head',version,snapshot) FROM spaces
        UNION ALL SELECT json_array('layout',counts,task_base,task_safe,idle,paused) FROM workspace_layout
        UNION ALL SELECT json_array('row',kind,position,record_id,revision,payload) FROM workspace_records
        UNION ALL SELECT json_array('map',kind,field,revision,payload) FROM workspace_fields
        UNION ALL SELECT json_array('event',version,actor,action) FROM audit
        ORDER BY 1").fetch_all(db).await.unwrap()
}

async fn block(db: &SqlitePool, action: &str) {
    sqlx::query("DROP TRIGGER IF EXISTS fail_audit")
        .execute(db)
        .await
        .unwrap();
    sqlx::query(&format!(
        "CREATE TRIGGER fail_audit BEFORE INSERT ON audit
        WHEN NEW.action='{action}' BEGIN SELECT RAISE(ABORT,'audit fixture'); END"
    ))
    .execute(db)
    .await
    .unwrap();
}

#[tokio::test]
async fn audit_failures_roll_back_each_transition_and_running_leases_recover() -> Answer<()> {
    let lab = Lab::new(true, |_| {}).await?;
    let d = &lab.desk;
    block(&lab.db, "start").await;
    let before = storage(&lab.db).await;
    assert!(d.call(start("retry")).await.is_err());
    assert_eq!(storage(&lab.db).await, before);
    block(&lab.db, "running").await;
    let receipt = d.call(start("retry")).await?;
    let queued = storage(&lab.db).await;
    assert!(d.tick("lab").await.is_err());
    assert_eq!(storage(&lab.db).await, queued);

    block(&lab.db, "succeeded").await;
    assert!(d.tick("lab").await.is_err());
    assert_eq!(
        lab.audit()
            .await
            .iter()
            .map(|(_, _, a)| a.as_str())
            .collect::<Vec<_>>(),
        ["init", "grant", "start", "running"]
    );
    let state = lab.state().await?;
    assert_eq!(state["runs"][0]["status"], "running");
    assert_eq!(state["attempts"][0]["outcome"], "running");
    assert!(state["attempts"][0]["ended"].is_null());
    let active = storage(&lab.db).await;
    assert_eq!(lab.reopen(|| NOW + 29).await?.tick("lab").await?, "idle");
    assert_eq!(storage(&lab.db).await, active);

    block(&lab.db, "decide").await;
    let peer = lab.reopen(|| NOW + 30).await?;
    assert_eq!(peer.tick("lab").await?["status"], "succeeded");
    let result = lab.state().await?;
    assert_eq!(result["used"], 1);
    assert_eq!(result["runs"][0]["attempt"], 2);
    assert_eq!(result["attempts"][0]["outcome"], "interrupted");
    assert_eq!(result["attempts"][1]["outcome"], "succeeded");
    assert_eq!(result["attempts"][0]["ended"], NOW + 30);
    let approve = decide(&result["runs"][0], "approved");
    let completed = storage(&lab.db).await;
    assert!(peer.as_member(approve.clone(), "judge").await.is_err());
    assert_eq!(storage(&lab.db).await, completed);
    sqlx::query("DROP TRIGGER fail_audit")
        .execute(&lab.db)
        .await
        .unwrap();
    peer.as_member(approve, "judge").await?;
    assert_eq!(d.call(start("retry")).await?, receipt);
    assert_eq!(lab.audit().await.len(), 7);
    Ok(())
}

#[tokio::test]
async fn retries_remain_due_after_reopen_and_early_polls_are_read_only() -> Answer<()> {
    let lab = Lab::new(true, |s| {
        let cpo = s["data"]["agents"]
            .as_array_mut()
            .unwrap()
            .iter_mut()
            .find(|a| a["id"] == "cpo")
            .unwrap();
        cpo["runtime"] = json!("demo-timeout");
    })
    .await?;
    let receipt = lab.desk.call(start("timeout")).await?;
    assert_eq!(lab.desk.tick("lab").await?["status"], "retry_wait");
    let waiting = storage(&lab.db).await;
    assert_eq!(lab.reopen(|| NOW + 9).await?.tick("lab").await?, "idle");
    assert_eq!(storage(&lab.db).await, waiting);
    assert_eq!(
        lab.reopen(|| NOW + 10).await?.tick("lab").await?["status"],
        "retry_wait"
    );
    assert_eq!(lab.reopen(|| NOW + 29).await?.tick("lab").await?, "idle");
    let peer = lab.reopen(|| NOW + 30).await?;
    assert_eq!(peer.tick("lab").await?["status"], "failed");
    assert_eq!(peer.tick("lab").await?, "idle");
    assert_eq!(peer.call(start("timeout")).await?, receipt);
    let state = lab.state().await?;
    assert_eq!(state["used"], 1);
    assert_eq!(state["attempts"].as_array().unwrap().len(), 3);
    for (n, at) in [NOW, NOW + 10, NOW + 30].into_iter().enumerate() {
        assert_eq!(state["attempts"][n]["started"], at);
        assert_eq!(state["attempts"][n]["number"], n + 1);
        assert_eq!(state["attempts"][n]["outcome"], "failed");
    }
    Ok(())
}

#[tokio::test]
async fn competing_clients_share_a_receipt_and_only_one_review_wins() -> Answer<()> {
    let lab = Lab::new(true, |_| {}).await?;
    let peer = lab.reopen(|| NOW).await?;
    let owner = &lab.desk;
    let (a, b) = tokio::join!(owner.call(start("shared")), peer.call(start("shared")));
    assert_eq!(a?, b?);
    assert_eq!(lab.version().await, 3);
    assert_eq!(
        peer.call(start("second")).await.unwrap_err(),
        "capacity reached"
    );
    owner.tick("lab").await?;
    let state = lab.state().await?;
    assert_eq!(state["runs"].as_array().unwrap().len(), 1);
    let pending = &state["runs"][0];
    let (a, b) = tokio::join!(
        owner.call(decide(pending, "changes")),
        peer.as_member(decide(pending, "approved"), "judge")
    );
    assert_ne!(a.is_ok(), b.is_ok());
    let actor = if a.is_ok() { "owner" } else { "judge" };
    assert_eq!(
        lab.audit().await.last().unwrap(),
        &(6, actor.into(), "decide".into())
    );
    assert_eq!(
        lab.state().await?["runs"][0]["decision"],
        if a.is_ok() { "changes" } else { "approved" }
    );
    Ok(())
}

#[tokio::test]
async fn queued_capacity_includes_manual_and_supervising_work() -> Answer<()> {
    let lab = Lab::new(true, |s| {
        let mut history = Vec::new();
        for (i, status) in [
            "manual",
            "manual",
            "queued",
            "running",
            "retry_wait",
            "supervising",
            "manual",
            "queued",
        ]
        .into_iter()
        .enumerate()
        {
            history.push(Run {
                id: format!("live-{i}"),
                agent: format!("other-{i}"),
                status: status.into(),
                ..Default::default()
            });
        }
        s["data"]["runs"] = json!(history);
    })
    .await?;
    assert_eq!(
        lab.desk.call(start("eighth")).await.unwrap_err(),
        "capacity reached"
    );
    lab.desk.call(req("cancel", json!({"id":"live-0"}))).await?;
    lab.desk.call(start("eighth")).await?;
    assert_eq!(lab.state().await?["used"], 1);
    Ok(())
}

#[tokio::test]
async fn review_checks_current_authority_scope_and_expiration() -> Answer<()> {
    let lab = Lab::new(true, |_| {}).await?;
    let d = &lab.desk;
    d.call(req(
        "permission",
        json!({
            "scope":"agent","id":"cpo","capability":"Approve draft","version":"0","allow":"false"
        }),
    ))
    .await?;
    d.call(start("denied")).await?;
    d.tick("lab").await?;
    let state = lab.state().await?;
    let pending = &state["runs"][0];
    let approve = decide(pending, "approved");
    let before = storage(&lab.db).await;
    assert_eq!(d.call(approve.clone()).await.unwrap_err(), "review denied");
    assert_eq!(
        d.as_member(approve, "judge").await.unwrap_err(),
        "review denied"
    );
    assert_eq!(storage(&lab.db).await, before);
    let reject = decide(pending, "rejected");
    assert_eq!(
        lab.reopen(|| NOW + 86400)
            .await?
            .call(reject.clone())
            .await
            .unwrap_err(),
        "stale or invalid review"
    );
    d.call(req("revoke", json!({"id":"judge"}))).await?;
    assert!(d.as_member(reject.clone(), "judge").await.is_err());
    d.call(reject).await?;
    assert_eq!(lab.state().await?["runs"][0]["decision"], "rejected");
    Ok(())
}

#[tokio::test]
async fn scheduled_restrictions_follow_the_run_even_after_the_schedule_is_gone() -> Answer<()> {
    // A prior client persisted a queue and a pending review. Both were
    // scheduled. Check permission using the origin, not current schedules.
    let lab = Lab::new(true, |s| {
        let pin = s["data"]["skills"][0]["digest"].clone();
        for (id, status) in [("queued", "queued"), ("completed", "succeeded")] {
            let run = Run {
                id: id.into(),
                agent: "cpo".into(),
                task: "DEMO-1".into(),
                runtime: "demo".into(),
                status: status.into(),
                decision: if status == "succeeded" {
                    "pending".into()
                } else {
                    String::new()
                },
                expires: NOW + 60,
                fingerprint: "review".into(),
                ..Default::default()
            };
            s["data"]["runs"].as_array_mut().unwrap().push(json!(run));
            s["context_notes"][id] = json!({});
            s["bindings"][id] = json!("brief");
            s["pins"][id] = pin.clone();
        }
        s["scheduled"] = json!(["queued", "completed"]);
        s["policy"]["restrictions"] =
            json!([{"scope":"agent","id":"cpo","capability":"Scheduled runs"}]);
    })
    .await?;
    let d = &lab.desk;
    assert_eq!(d.tick("lab").await?, "failed");
    let state = lab.state().await?;
    assert_eq!(state["runs"][0]["status"], "failed");
    assert_eq!(state["attempts"], json!([]));
    let approve = decide(&state["runs"][1], "approved");
    assert_eq!(d.call(approve).await.unwrap_err(), "run permission denied");
    d.call(start("ordinary")).await?;
    assert_eq!(d.tick("lab").await?["status"], "succeeded");
    Ok(())
}

#[tokio::test]
async fn due_notes_still_cancel_the_queued_run_before_dispatch() -> Answer<()> {
    let lab = Lab::new(true, |_| {}).await?;
    let d = &lab.desk;
    let tomorrow = chrono::DateTime::from_timestamp(NOW + 86400, 0)
        .unwrap()
        .date_naive()
        .to_string();
    d.call(req(
        "note",
        json!({
            "id":"n","text":"old context","scope":"shared","status":"active","review_date":tomorrow
        }),
    ))
    .await?;
    d.call(start("due")).await?;
    let peer = lab.reopen(|| NOW + 86400).await?;
    assert_eq!(peer.tick("lab").await?, "archived");
    assert_eq!(peer.tick("lab").await?, "idle");
    let state = lab.state().await?;
    assert_eq!(state["runs"][0]["status"], "cancelled");
    assert_eq!(state["notes"][0]["status"], "archived");
    assert_eq!(state["attempts"], json!([]));
    Ok(())
}
