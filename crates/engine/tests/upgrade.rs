use contracts::Request;
use engine::{Answer, Args, Desk};
use serde_json::{Value, json};
use sqlx::{SqlitePool, sqlite::SqliteConnectOptions};
use std::{
    path::Path,
    sync::atomic::{AtomicI64, Ordering},
};

async fn v1_pool(root: &Path) -> SqlitePool {
    let old = root.join("old");
    std::fs::create_dir(&old).unwrap();
    std::fs::write(
        old.join("0001_workspace.sql"),
        include_bytes!("../migrations/0001_workspace.sql"),
    )
    .unwrap();
    let pool = SqlitePool::connect_with(
        SqliteConnectOptions::new()
            .filename(root.join("desk.sqlite"))
            .create_if_missing(true),
    )
    .await
    .unwrap();
    sqlx::migrate::Migrator::new(old)
        .await
        .unwrap()
        .run(&pool)
        .await
        .unwrap();
    pool
}

#[tokio::test]
async fn upgrade_v1_and_redeliver() -> Answer<()> {
    let dir = tempfile::tempdir().unwrap();
    let pool = v1_pool(dir.path()).await;
    sqlx::query("INSERT INTO spaces VALUES('one',1,'{\"workspace\":\"one\"}')")
        .execute(&pool)
        .await
        .unwrap();
    sqlx::query("INSERT INTO audit VALUES('first','one','owner','init',1,1,1)")
        .execute(&pool)
        .await
        .unwrap();
    pool.close().await;
    let d = Desk::at(dir.path().into(), || 10).await?;
    let query = || Request {
        workspace: "one".into(),
        action: "history".into(),
        args: Args::new(),
    };
    let log = d.call(query()).await?;
    assert_eq!(log[0]["id"], "first");
    let pool = SqlitePool::connect_with(
        SqliteConnectOptions::new().filename(dir.path().join("desk.sqlite")),
    )
    .await
    .unwrap();
    sqlx::query("UPDATE audit SET delivered=0")
        .execute(&pool)
        .await
        .unwrap();
    assert_eq!(log, d.call(query()).await?);
    Ok(())
}

fn request(action: &str, args: Value) -> Request {
    Request {
        workspace: "one".into(),
        action: action.into(),
        args: serde_json::from_value(args).unwrap(),
    }
}

async fn call(d: &Desk, action: &str, args: Value) -> Answer {
    d.call(request(action, args)).await
}

/// A pre-board snapshot and corresponding v1 backup. Keep the fixture
/// independent of today's serializers and templates.
async fn legacy_backup(root: &Path) -> String {
    let member = |id: &str, kind: &str| {
        json!({
            "id":id,"name":id,"kind":kind,"manager":if id=="owner"{""}else{"owner"},
            "runtime":if kind=="agent"{"demo"}else{"manual"},"role":id,"goal":"Verify evidence",
            "skill":if kind=="agent"{"brief"}else{""},"status":"active","department":"Synthetic"
        })
    };
    let snapshot = json!({
        "workspace":"one",
        "data":{
            "agents":[member("owner","human"),member("reviewer","human"),member("writer","agent")],
            "tasks":[{"id":"OLD-1","title":"Prepare a brief","owner":"writer","criteria":"Report gaps",
                "status":"claimed","priority":"normal","due":"","dependencies":"","branch":"","link":"","collaborators":""}],
            "skills":[{"id":"brief","name":"brief","description":"Draft fixture","text":"Review supplied evidence.",
                "path":"","digest":"87a9eee0c290ff918db1246bd50bceab1d0e0f0fa36518c4fe0ac79559e79400","reviewed":true}],
            "notes":[],"schedules":[],"runs":[],"messages":[],"events":[],"paused":false,"limit":10,"used":0
        }
    });
    let pool = v1_pool(root).await;
    sqlx::query("INSERT INTO spaces VALUES ('one',1,?)")
        .bind(snapshot.to_string())
        .execute(&pool)
        .await
        .unwrap();
    sqlx::query("INSERT INTO audit VALUES ('legacy-event','one','owner','init',1,1,1)")
        .execute(&pool)
        .await
        .unwrap();
    pool.close().await;
    let backup = engine::correlation();
    std::fs::write(
        root.join(format!("one-{backup}.local")),
        serde_json::to_vec(&(1, "one", snapshot)).unwrap(),
    )
    .unwrap();
    backup
}

fn schedule(agent: &str, task: &str) -> Value {
    json!({"agent":agent,"task":task,"id":"daily","time":"00:01","zone":"UTC","rule":"daily","enabled":"true"})
}

#[tokio::test]
async fn migration_does_not_relabel_foreign_board() -> Answer<()> {
    let root = tempfile::tempdir().unwrap();
    let old = legacy_backup(root.path()).await;
    let path = root.path().join(format!("one-{old}.local"));
    let mut backup: Value = serde_json::from_slice(&std::fs::read(&path).unwrap()).unwrap();
    backup[2]["board"] = json!({"workspace":"other"});
    std::fs::write(path, backup.to_string()).unwrap();
    let d = Desk::at(root.path().to_owned(), || 1).await?;
    let before = call(&d, "state", json!({})).await?;
    let result = call(&d, "restore", json!({"id":old,"confirm":"one"})).await;
    assert_eq!(result.unwrap_err(), "board workspace mismatch");
    assert_eq!(before, call(&d, "state", json!({})).await?);
    Ok(())
}

#[tokio::test]
async fn restoring_pre_slot_backup_does_not_repeat_a_completed_slot() -> Answer<()> {
    static AT: AtomicI64 = AtomicI64::new(1);
    let root = tempfile::tempdir().unwrap();
    let d = Desk::at(root.path().to_owned(), || AT.load(Ordering::SeqCst)).await?;
    call(&d, "init", json!({"template":"demo"})).await?;
    call(&d, "schedule", schedule("cpo", "DEMO-1")).await?;
    let backup = call(&d, "backup", json!({})).await?;
    AT.store(60, Ordering::SeqCst);
    assert_eq!(d.tick("one").await?, "scheduled");
    assert_eq!(d.tick("one").await?["status"], "succeeded");
    call(&d, "restore", json!({"id":backup["id"],"confirm":"one"})).await?;
    assert_eq!(d.tick("one").await?, "paused");
    call(&d, "resume", json!({})).await?;
    assert_eq!(
        d.tick("one").await?,
        "idle",
        "elapsed slot cannot be replayed by a restore"
    );
    AT.store(1, Ordering::SeqCst);
    call(&d, "restore", json!({"id":backup["id"],"confirm":"one"})).await?;
    call(&d, "resume", json!({})).await?;
    AT.store(60, Ordering::SeqCst);
    assert_eq!(
        d.tick("one").await?,
        "idle",
        "clock rollback cannot replay a slot"
    );
    AT.store(86460, Ordering::SeqCst);
    assert_eq!(d.tick("one").await?, "scheduled");
    assert_eq!(d.tick("one").await?["status"], "succeeded");
    assert_eq!(d.tick("one").await?, "idle");
    let history = call(&d, "history", json!({})).await?;
    let mut dispatched = history
        .as_array()
        .unwrap()
        .iter()
        .filter(|e| e["action"] == "scheduled")
        .map(|e| e["at"].as_i64().unwrap());
    assert_eq!(dispatched.next(), Some(86460));
    assert_eq!(dispatched.next(), Some(60));
    assert_eq!(dispatched.next(), None);
    Ok(())
}

#[tokio::test]
async fn v1_upgrade_restore_resume_and_reapprove_once() -> Answer<()> {
    static AT: AtomicI64 = AtomicI64::new(1);
    let root = tempfile::Builder::new()
        .prefix("Upgrade Büro ")
        .tempdir()
        .unwrap();
    let old = legacy_backup(root.path()).await;
    let open = || Desk::at(root.path().to_owned(), || AT.load(Ordering::SeqCst));
    let d = open().await?;
    let doctor = call(&d, "doctor", json!({})).await?;
    assert_eq!(doctor["health"], "ok");
    assert!(doctor["schema"].as_i64().unwrap() >= 4);
    let initial = call(&d, "state", json!({})).await?;
    assert_eq!(initial["tasks"][0]["id"], "OLD-1");
    assert_eq!(initial["events"][0]["id"], "legacy-event");
    assert_eq!(initial["board"]["workspace"], "one");
    call(&d, "restore", json!({"id":old,"confirm":"one"})).await?;
    assert_eq!(
        call(&d, "state", json!({})).await?["board"]["workspace"],
        "one"
    );
    call(&d, "resume", json!({})).await?;
    call(
        &d,
        "permission",
        json!({
            "scope":"agent","id":"writer","capability":"Shared memory",
            "allow":"false","version":call(&d,"state",json!({})).await?["policy"]["version"].to_string()
        }),
    )
    .await?;
    call(&d, "grant", json!({"id":"reviewer","role":"reviewer"})).await?;
    call(&d, "schedule", schedule("writer", "OLD-1")).await?;
    let plan = json!({"agent":"writer","task":"OLD-1","key":"stable"});
    let original = call(&d, "start", plan.clone()).await?;
    let id = original["id"].clone();
    assert!(id.is_string());
    assert_eq!(d.tick("one").await?["status"], "succeeded");
    let first = call(&d, "state", json!({})).await?;
    let fingerprint = first["runs"][0]["fingerprint"].clone();
    let approve = request(
        "decide",
        json!({"id":id,"fingerprint":fingerprint,"decision":"approved"}),
    );
    d.as_member(approve.clone(), "reviewer").await?;
    let graph = json!([
        {"id":"source","actor":"writer","title":"Check legacy evidence"},
        {"id":"review","actor":"owner","title":"Review result","gate":true,"after":["source"]},
        {"id":"join","actor":"owner","title":"Gather evidence","automation":"collect","after":["review"]}
    ]);
    call(
        &d,
        "flow_create",
        json!({"name":"Upgrade review","steps":graph.to_string()}),
    )
    .await?;
    call(
        &d,
        "flow_advance",
        json!({
            "id":"flow-1","step":"source","revision":"1",
            "decision":"done","evidence":"Source checked"
        }),
    )
    .await?;
    let waiting = call(&d, "state", json!({})).await?;
    let flow = &waiting["board"]["flows"][0];
    assert_eq!(flow["steps"][1]["status"], "ready");
    assert_eq!(flow["steps"][2]["status"], "waiting");
    assert_eq!(waiting["runs"][0]["decision"], "approved");
    assert_eq!(waiting["grants"]["reviewer"], "reviewer");
    assert_eq!(waiting["attempts"].as_array().unwrap().len(), 1);
    assert_eq!(waiting["policy"]["restrictions"][0]["id"], "writer");
    let saved = call(&d, "backup", json!({})).await?;
    let prior = call(&d, "history", json!({})).await?;
    call(&d, "flow_cancel", json!({"id":"flow-1","revision":"2"})).await?;
    call(&d, "unschedule", json!({"id":"daily"})).await?;
    call(&d, "revoke", json!({"id":"reviewer"})).await?;
    drop(d);
    let d = open().await?;
    call(&d, "restore", json!({"id":saved["id"],"confirm":"one"})).await?;
    drop(d);
    let d = open().await?;
    let restored = call(&d, "state", json!({})).await?;
    for key in [
        "agents",
        "tasks",
        "skills",
        "schedules",
        "attempts",
        "board",
    ] {
        assert_eq!(restored[key], waiting[key], "restored {key}");
    }
    assert_eq!(
        restored["policy"]["restrictions"],
        waiting["policy"]["restrictions"]
    );
    assert!(
        restored["policy"]["version"].as_u64().unwrap()
            > waiting["policy"]["version"].as_u64().unwrap()
    );
    assert_eq!(restored["paused"], true);
    assert_eq!(restored["grants"], json!({}));
    assert_eq!(restored["runs"][0]["id"], id);
    assert_eq!(restored["runs"][0]["decision"], "changes");
    assert!(
        d.as_member(request("reviews", json!({})), "reviewer")
            .await
            .is_err()
    );
    assert!(
        call(
            &d,
            "receipt",
            json!({"id":id,"text":"stale","fingerprint":fingerprint})
        )
        .await
        .is_err()
    );
    let gate = request(
        "flow_advance",
        json!({
            "id":flow["id"],"step":"review","revision":flow["revision"].to_string(),
            "decision":"approve","evidence":"Owner verified"
        }),
    );
    assert!(d.call(gate.clone()).await.is_err());
    call(&d, "resume", json!({})).await?;
    assert_eq!(call(&d, "start", plan).await?, original);
    assert_eq!(d.tick("one").await?, "idle");
    call(
        &d,
        "edit",
        json!({
            "id":id,"text":"Rechecked draft",
            "destination":"Manual handoff","fingerprint":fingerprint
        }),
    )
    .await?;
    let revised = call(&d, "state", json!({})).await?["runs"][0]["fingerprint"].clone();
    assert_ne!(revised, fingerprint);
    assert!(d.as_member(approve.clone(), "reviewer").await.is_err());
    call(&d, "grant", json!({"id":"reviewer","role":"reviewer"})).await?;
    assert!(d.as_member(approve, "reviewer").await.is_err());
    d.as_member(
        request(
            "decide",
            json!({"id":id,"decision":"approved","fingerprint":revised}),
        ),
        "reviewer",
    )
    .await?;
    d.call(gate.clone()).await?;
    drop(d);
    let d = open().await?;
    assert!(d.call(gate).await.is_err());
    let finished = call(&d, "state", json!({})).await?;
    assert_eq!(finished["board"]["flows"][0]["status"], "completed");
    assert_eq!(
        finished["board"]["flows"][0]["steps"][2]["recorded_by"],
        "local-rule"
    );
    assert_eq!(finished["runs"][0]["decision"], "approved");
    AT.store(60, Ordering::SeqCst);
    let (a, b) = tokio::join!(d.tick("one"), d.tick("one"));
    let results = [a?, b?];
    assert_eq!(results.iter().filter(|v| **v == "scheduled").count(), 1);
    drop(d);
    let d = open().await?;
    d.tick("one").await?;
    assert_eq!(d.tick("one").await?, "idle");
    let final_state = call(&d, "state", json!({})).await?;
    assert_eq!(final_state["runs"].as_array().unwrap().len(), 2);
    assert_eq!(final_state["runs"][1]["status"], "succeeded");
    assert_eq!(final_state["runs"][1]["attempt"], 1);
    assert_eq!(final_state["board"]["flows"], finished["board"]["flows"]);
    let log = call(&d, "history", json!({})).await?;
    let events = log.as_array().unwrap();
    for row in prior.as_array().unwrap() {
        assert_eq!(events.iter().filter(|e| *e == row).count(), 1);
    }
    assert_eq!(
        events.iter().filter(|e| e["action"] == "scheduled").count(),
        1
    );
    assert_eq!(
        events
            .iter()
            .filter(|e| e["action"] == "flow_advance")
            .count(),
        2
    );
    assert_eq!(
        events
            .iter()
            .filter(|e| e["action"] == "decide" && e["actor"] == "reviewer")
            .count(),
        2
    );
    Ok(())
}
