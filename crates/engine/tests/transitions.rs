//! Compare the public lifecycle against both storage layouts. A backup
//! exposes internal keys and leases that are intentionally absent from UI reads.
use contracts::{Message, Request};
use engine::{Answer, Desk};
use serde_json::{Value, json};
use sqlx::{SqlitePool, sqlite::SqliteConnectOptions};
use tempfile::TempDir;

fn req(action: &str, fields: Value) -> Request {
    Request {
        workspace: "lab".into(),
        action: action.into(),
        args: serde_json::from_value(fields).unwrap(),
    }
}

fn start(key: &str) -> Request {
    req("start", json!({"key":key,"agent":"cpo","task":"DEMO-1"}))
}

fn daily(task: &str) -> Request {
    req(
        "schedule",
        json!({
            "id":"daily","agent":"cpo","task":task,"rule":"daily",
            "time":"00:01","zone":"UTC","enabled":"true"
        }),
    )
}

struct Lab {
    db: SqlitePool,
    root: TempDir,
}

impl Lab {
    async fn new(rows: bool) -> Answer<Self> {
        let root = tempfile::tempdir().unwrap();
        let d = Desk::at(root.path().into(), || 1).await?;
        d.call(req("init", json!({"template":"demo"}))).await?;
        let db = SqlitePool::connect_with(
            SqliteConnectOptions::new().filename(root.path().join("desk.sqlite")),
        )
        .await
        .unwrap();
        // Only the archived messages differ between the two initial states.
        if rows {
            let raw: String = sqlx::query_scalar("SELECT snapshot FROM spaces WHERE slug='lab'")
                .fetch_one(&db)
                .await
                .unwrap();
            let mut s: Value = serde_json::from_str(&raw).unwrap();
            s["data"]["messages"] = json!(
                (0..130)
                    .map(|i| Message {
                        id: format!("old-{i}"),
                        ack: true,
                        ..Default::default()
                    })
                    .collect::<Vec<_>>()
            );
            sqlx::query("UPDATE spaces SET snapshot=? WHERE slug='lab'")
                .bind(s.to_string())
                .execute(&db)
                .await
                .unwrap();
        }
        d.call(req("budget", json!({"limit":"1000"}))).await?;
        let normalized: bool =
            sqlx::query_scalar("SELECT EXISTS(SELECT 1 FROM workspace_layout WHERE slug='lab')")
                .fetch_one(&db)
                .await
                .unwrap();
        assert_eq!(normalized, rows);
        sqlx::raw_sql(
            "CREATE TABLE blocked_audit (action TEXT);
             INSERT INTO blocked_audit VALUES ('');
             CREATE TRIGGER refuse_audit BEFORE INSERT ON audit
             WHEN NEW.action=(SELECT action FROM blocked_audit)
             BEGIN SELECT RAISE(ABORT,'audit fixture'); END;",
        )
        .execute(&db)
        .await
        .unwrap();
        Ok(Self { db, root })
    }

    async fn at(&self, clock: fn() -> i64) -> Answer<Desk> {
        Desk::at(self.root.path().into(), clock).await
    }

    async fn block(&self, action: &str) {
        sqlx::query("UPDATE blocked_audit SET action=?")
            .bind(action)
            .execute(&self.db)
            .await
            .unwrap();
    }

    async fn audit(&self) -> Vec<(String, String, i64)> {
        sqlx::query_as("SELECT actor,action,at FROM audit WHERE slug='lab' ORDER BY version")
            .fetch_all(&self.db)
            .await
            .unwrap()
    }

    async fn rollback(&self, d: &Desk, command: Request) -> Answer<()> {
        let prior = checkpoint(d).await?;
        let audit = self.audit().await;
        self.block(&command.action).await;
        assert!(d.call(command.clone()).await.is_err());
        assert_eq!(checkpoint(d).await?, prior);
        assert_eq!(self.audit().await, audit);
        self.block("").await;
        d.call(command).await?;
        Ok(())
    }
}

async fn checkpoint(d: &Desk) -> Answer {
    let b = d.call(req("backup", json!({}))).await?;
    let raw = std::fs::read(b["path"].as_str().unwrap()).unwrap();
    let mut backup: Value = serde_json::from_slice(&raw).unwrap();
    Ok(backup[2].take())
}

async fn due(rows: bool, task: &str) -> Answer<(String, Vec<(String, String, i64)>)> {
    let lab = Lab::new(rows).await?;
    let d = lab.at(|| 1).await?;
    lab.rollback(&d, daily(task)).await?;
    let before = checkpoint(&d).await?;
    assert_eq!(before["due"]["daily"], 60);
    assert_eq!(lab.at(|| 59).await?.tick("lab").await?, "idle");
    let worker = lab.at(|| 60).await?;
    lab.block("scheduled").await;
    assert!(worker.tick("lab").await.is_err());
    assert_eq!(checkpoint(&d).await?, before);
    lab.block("").await;
    assert_eq!(worker.tick("lab").await?, "scheduled");
    let queued = checkpoint(&d).await?;
    let run = &queued["data"]["runs"][0];
    let id = run["id"].as_str().unwrap();
    let expected = if task.is_empty() {
        "routine-daily"
    } else {
        task
    };
    assert_eq!(run["task"], expected);
    assert_eq!(run["status"], "queued");
    assert_eq!(queued["scheduled"], json!([id]));
    let rev = queued["data"]["schedules"]
        .as_array()
        .unwrap()
        .iter()
        .find(|s| s["id"] == "daily")
        .unwrap()["revision"]
        .as_u64()
        .unwrap();
    assert_eq!(queued["keys"][format!("schedule:daily:{rev}:60")][1], id);
    assert_eq!(queued["due"]["daily"], 86460);
    assert_eq!(queued["data"]["used"], 1);
    let tasks = queued["data"]["tasks"].as_array().unwrap();
    assert_eq!(tasks.len(), if task.is_empty() { 2 } else { 1 });
    let target = tasks.iter().find(|t| t["id"] == expected).unwrap();
    assert_eq!(target["owner"], "cpo");
    assert_eq!(target["status"], "claimed");
    let peer = lab.at(|| 61).await?;
    assert_eq!(peer.tick("lab").await?["status"], "succeeded");
    assert_eq!(worker.tick("lab").await?, "idle");
    let mut done = checkpoint(&worker).await?;
    assert_eq!(done["leases"][id], 91);
    assert_eq!(done["attempts"][0]["outcome"], "succeeded");
    assert_eq!(done["attempts"][0]["skill_digest"], done["pins"][id]);
    assert_eq!(done["data"]["runs"][0]["decision"], "pending");
    assert_eq!(
        done["data"]["messages"].as_array().unwrap().len(),
        if rows { 130 } else { 0 }
    );
    done["data"]["messages"] = json!([]);
    // Ignore the independent run UUID and the generated review fingerprint.
    done["data"]["runs"][0]["fingerprint"] = Value::Null;
    let audit = lab.audit().await;
    assert_eq!(
        &audit[3..],
        &[
            ("scheduler".into(), "scheduled".into(), 60),
            ("worker".into(), "running".into(), 61),
            ("worker".into(), "succeeded".into(), 61)
        ]
    );
    Ok((done.to_string().replace(id, "RUN-ID"), audit))
}

#[tokio::test]
async fn scheduled_start_and_completion_match_for_existing_and_generated_tasks() -> Answer<()> {
    for task in ["", "DEMO-1"] {
        assert_eq!(due(false, task).await?, due(true, task).await?);
    }
    Ok(())
}

#[tokio::test]
async fn denied_and_missed_slots_advance_once_without_charging_the_budget() -> Answer<()> {
    for rows in [false, true] {
        let lab = Lab::new(rows).await?;
        let d = lab.at(|| 1).await?;
        d.call(daily("")).await?;
        d.call(req(
            "permission",
            json!({
                "scope":"agent","id":"cpo","capability":"Scheduled runs","version":"0","allow":"false"
            }),
        ))
        .await?;
        // A 299-second delay is within the dispatch grace period, 300 is outside.
        for (clock, action, due) in [
            ((|| 359) as fn() -> i64, "blocked", 86460),
            (|| 86760, "missed", 172860),
        ] {
            let worker = lab.at(clock).await?;
            let before = checkpoint(&d).await?;
            lab.block(action).await;
            assert!(worker.tick("lab").await.is_err());
            assert_eq!(checkpoint(&d).await?, before);
            lab.block("").await;
            assert_eq!(worker.tick("lab").await?, action);
            let after = checkpoint(&worker).await?;
            assert_eq!(after["due"]["daily"], due);
            assert_eq!(after["data"]["tasks"].as_array().unwrap().len(), 2);
            assert_eq!(after["data"]["used"], 0);
            assert_eq!(after["keys"], json!({}));
            assert_eq!(after["scheduled"], json!([]));
            assert_eq!(after["data"]["runs"], json!([]));
            assert_eq!(worker.tick("lab").await?, "idle");
            assert_eq!(
                lab.audit().await.last().unwrap(),
                &("scheduler".into(), action.into(), clock())
            );
        }
    }
    Ok(())
}

#[tokio::test]
async fn simultaneous_slots_keep_queue_order_and_respect_live_capacity() -> Answer<()> {
    for rows in [false, true] {
        let lab = Lab::new(rows).await?;
        let d = lab.at(|| 1).await?;
        let mut last = daily("");
        last.args.insert("id".into(), "zulu".into());
        // Schedule insertion order differs from the order of the due map.
        d.call(last).await?;
        d.call(daily("DEMO-1")).await?;
        let worker = lab.at(|| 60).await?;
        assert_eq!(worker.tick("lab").await?, "scheduled");
        let first = checkpoint(&worker).await?;
        assert_eq!(first["data"]["runs"][0]["task"], "DEMO-1");
        assert_eq!(first["due"], json!({"daily":86460,"zulu":60}));
        let peer = lab.at(|| 61).await?;
        assert_eq!(peer.tick("lab").await?, "blocked");
        let second = checkpoint(&peer).await?;
        assert_eq!(second["due"], json!({"daily":86460,"zulu":86460}));
        assert_eq!(second["data"]["tasks"][1]["id"], "routine-zulu");
        assert_eq!(second["data"]["runs"], first["data"]["runs"]);
        assert_eq!(second["data"]["used"], 1);
        assert_eq!(second["scheduled"], first["scheduled"]);
        assert_eq!(second["keys"], first["keys"]);
        assert_eq!(peer.tick("lab").await?["status"], "succeeded");
        assert_eq!(peer.tick("lab").await?, "idle");
    }
    Ok(())
}

#[tokio::test]
async fn recurring_slots_reuse_a_task_and_unscheduling_cancels_only_its_live_run() -> Answer<()> {
    for rows in [false, true] {
        let lab = Lab::new(rows).await?;
        let d = lab.at(|| 1).await?;
        d.call(daily("")).await?;
        let first = lab.at(|| 60).await?;
        assert_eq!(first.tick("lab").await?, "scheduled");
        assert_eq!(first.tick("lab").await?["status"], "succeeded");
        let next = lab.at(|| 86460).await?;
        assert_eq!(next.tick("lab").await?, "scheduled");
        lab.rollback(&next, req("unschedule", json!({"id":"daily"})))
            .await?;
        let state = checkpoint(&d).await?;
        assert_eq!(state["data"]["tasks"].as_array().unwrap().len(), 2);
        let runs = state["data"]["runs"].as_array().unwrap();
        assert_eq!(runs.len(), 2);
        assert_eq!(runs[0]["status"], "succeeded");
        assert_eq!(runs[1]["status"], "cancelled");
        assert_eq!(state["scheduled"].as_array().unwrap().len(), 2);
        for run in runs {
            assert!(state["scheduled"].as_array().unwrap().contains(&run["id"]));
            assert_eq!(run["task"], "routine-daily");
        }
        assert_eq!(state["keys"].as_object().unwrap().len(), 2);
        assert!(state["due"].get("daily").is_none());
        assert_eq!(lab.at(|| 172860).await?.tick("lab").await?, "idle");
    }
    Ok(())
}

#[tokio::test]
async fn queued_and_running_cancellations_persist_and_fence_expired_leases() -> Answer<()> {
    for rows in [false, true] {
        let lab = Lab::new(rows).await?;
        let d = lab.at(|| 1).await?;
        let queued = d.call(start("first")).await?;
        lab.rollback(&d, req("cancel", queued.clone())).await?;
        assert_eq!(d.tick("lab").await?, "idle");
        assert_eq!(checkpoint(&d).await?["attempts"], json!([]));
        assert_eq!(d.call(start("first")).await?, queued);

        let second = d.call(start("second")).await?;
        let id = second["id"].as_str().unwrap();
        // Keep the worker's committed lease but fail completion.
        lab.block("succeeded").await;
        assert!(d.tick("lab").await.is_err());
        let running = checkpoint(&d).await?;
        assert_eq!(running["data"]["runs"][1]["status"], "running");
        assert_eq!(running["leases"][id], 31);
        assert!(running["attempts"][0]["ended"].is_null());
        let other = lab.at(|| 9).await?;
        lab.rollback(&other, req("cancel", second.clone())).await?;
        assert_eq!(lab.at(|| 40).await?.tick("lab").await?, "idle");
        assert!(d.call(req("cancel", second)).await.is_err());
        let final_state = checkpoint(&d).await?;
        assert_eq!(final_state["data"]["used"], 2);
        assert_eq!(final_state["data"]["runs"][1]["status"], "cancelled");
        assert_eq!(final_state["attempts"].as_array().unwrap().len(), 1);
        assert_eq!(final_state["attempts"][0]["ended"], 9);
        assert_eq!(final_state["attempts"][0]["outcome"], "cancelled");
    }
    Ok(())
}

fn approve(run: &Value) -> Request {
    req(
        "decide",
        json!({"id":run["id"],"fingerprint":run["fingerprint"],"decision":"approved"}),
    )
}

fn edit(run: &Value) -> Request {
    req(
        "edit",
        json!({
            "id":run["id"],"fingerprint":run["fingerprint"],"destination":"Review board","text":"Hà Nội · Straße"
        }),
    )
}

fn receipt(run: &Value) -> Request {
    req(
        "receipt",
        json!({"id":run["id"],"fingerprint":run["fingerprint"],"text":"Offline confirmation"}),
    )
}

#[tokio::test]
async fn manual_import_edit_and_receipt_recheck_fingerprint_and_permissions() -> Answer<()> {
    for rows in [false, true] {
        let lab = Lab::new(rows).await?;
        let d = lab.at(|| 1).await?;
        let initial = checkpoint(&d).await?;
        let mut cpo = initial["data"]["agents"]
            .as_array()
            .unwrap()
            .iter()
            .find(|a| a["id"] == "cpo")
            .unwrap()
            .clone();
        cpo["runtime"] = json!("manual");
        d.call(req("agent", cpo)).await?;
        let response = d.call(start("manual")).await?;
        assert_eq!(d.tick("lab").await?["status"], "manual");
        let imported = req(
            "result",
            json!({"id":response["id"],"text":"Submitted offline"}),
        );
        lab.rollback(&d, imported.clone()).await?;
        assert!(d.call(imported).await.is_err());
        let state = checkpoint(&d).await?;
        let submitted = &state["data"]["runs"][0];
        assert_eq!(submitted["decision"], "pending");
        assert_eq!(submitted["text"], "Submitted offline");
        assert_eq!(state["attempts"][0]["outcome"], "handoff");
        d.call(approve(submitted)).await?;
        lab.rollback(&d, edit(submitted)).await?;
        let peer = lab.at(|| 2).await?;
        let updated = checkpoint(&peer).await?;
        let revised = &updated["data"]["runs"][0];
        assert_eq!(revised["decision"], "pending");
        assert_eq!(revised["destination"], "Review board");
        assert_eq!(revised["text"], "Hà Nội · Straße");
        assert_ne!(revised["fingerprint"], submitted["fingerprint"]);
        assert!(peer.call(edit(submitted)).await.is_err());
        assert!(peer.call(approve(submitted)).await.is_err());
        assert!(peer.call(receipt(revised)).await.is_err());
        peer.call(approve(revised)).await?;
        assert!(peer.call(receipt(submitted)).await.is_err());
        assert!(peer.as_member(receipt(revised), "cpo").await.is_err());
        lab.rollback(&peer, receipt(revised)).await?;
        assert!(peer.call(receipt(revised)).await.is_err());
        assert!(d.call(edit(revised)).await.is_err());
        let delivered = checkpoint(&d).await?;
        assert_eq!(delivered["attempts"], state["attempts"]);
        assert_eq!(delivered["data"]["runs"][0]["decision"], "delivered");
        assert_eq!(
            delivered["data"]["runs"][0]["receipt"],
            "Offline confirmation"
        );
    }
    Ok(())
}

fn evidence_flow(run: &Value) -> Request {
    let steps = json!([
        {"id":"source","actor":"cpo","automation":"approved_run","title":"Review result",
         "task":"DEMO-1","run":run["id"]},
        {"id":"gate","actor":"owner","title":"Human decision","gate":true,"after":["source"]},
        {"id":"join","actor":"owner","title":"Collect proof","automation":"collect","after":["gate"]}
    ]);
    req(
        "flow_create",
        json!({"name":"Delivery","steps":steps.to_string()}),
    )
}

fn gate(revision: &Value) -> Request {
    req(
        "flow_advance",
        json!({"id":"flow-1","step":"gate","revision":revision.to_string(),
                           "decision":"approve","evidence":"Verified locally"}),
    )
}

async fn pending(d: &Desk) -> Answer {
    d.call(start("draft")).await?;
    assert_eq!(d.tick("lab").await?["status"], "succeeded");
    Ok(checkpoint(d).await?["data"]["runs"][0].take())
}

#[tokio::test]
async fn approval_settles_evidence_atomically_and_restore_requires_new_authority() -> Answer<()> {
    for rows in [false, true] {
        let lab = Lab::new(rows).await?;
        let d = lab.at(|| 1).await?;
        let run = pending(&d).await?;
        lab.rollback(&d, evidence_flow(&run)).await?;
        let waiting = checkpoint(&d).await?;
        assert_eq!(
            waiting["board"]["flows"][0]["steps"][1]["status"],
            "waiting"
        );
        assert!(d.call(gate(&json!(1))).await.is_err());
        lab.rollback(&d, approve(&run)).await?;
        let peer = lab.at(|| 2).await?;
        let ready = checkpoint(&peer).await?;
        let flow = &ready["board"]["flows"][0];
        assert_eq!(flow["revision"], 2);
        assert_eq!(flow["steps"][0]["status"], "done");
        assert_eq!(flow["steps"][0]["recorded_by"], "local-rule");
        assert!(
            flow["steps"][0]["evidence"]
                .as_str()
                .unwrap()
                .contains(run["id"].as_str().unwrap())
        );
        assert_eq!(flow["steps"][1]["status"], "ready");
        assert_eq!(flow["steps"][2]["status"], "waiting");
        let saved = peer.call(req("backup", json!({}))).await?;
        let approve_gate = gate(&flow["revision"]);
        assert!(peer.as_member(approve_gate.clone(), "cpo").await.is_err());
        assert!(peer.call(gate(&json!(1))).await.is_err());
        // A delivery receipt keeps the bound fingerprint valid.
        peer.call(receipt(&run)).await?;
        lab.rollback(&peer, approve_gate.clone()).await?;
        let complete = checkpoint(&d).await?;
        let joined = &complete["board"]["flows"][0];
        assert_eq!(joined["status"], "completed");
        assert_eq!(joined["steps"][1]["recorded_by"], "owner");
        assert_eq!(joined["steps"][2]["status"], "done");
        assert_eq!(joined["steps"][2]["recorded_by"], "local-rule");
        assert!(d.call(approve_gate.clone()).await.is_err());

        peer.call(req("restore", json!({"id":saved["id"],"confirm":"lab"})))
            .await?;
        let restored = lab.at(|| 3).await?;
        let frozen = checkpoint(&restored).await?;
        assert_eq!(frozen["board"], ready["board"]);
        assert_eq!(frozen["data"]["paused"], true);
        assert_eq!(frozen["data"]["runs"][0]["decision"], "changes");
        assert!(restored.call(approve_gate).await.is_err());
        restored.call(req("resume", json!({}))).await?;
        let checked = checkpoint(&restored).await?;
        let invalid = &checked["board"]["flows"][0];
        assert!(!invalid["blocked"].as_str().unwrap().is_empty());
        assert!(restored.call(gate(&invalid["revision"])).await.is_err());
        assert_eq!(restored.tick("lab").await?, "idle");
    }
    Ok(())
}

#[tokio::test]
async fn editing_an_approved_draft_blocks_the_pin_even_after_new_approval() -> Answer<()> {
    for rows in [false, true] {
        let lab = Lab::new(rows).await?;
        let d = lab.at(|| 1).await?;
        let run = pending(&d).await?;
        d.call(evidence_flow(&run)).await?;
        d.call(approve(&run)).await?;
        lab.rollback(&d, edit(&run)).await?;
        let peer = lab.at(|| 5).await?;
        let edited = checkpoint(&peer).await?;
        let invalid = &edited["board"]["flows"][0];
        assert!(!invalid["blocked"].as_str().unwrap().is_empty());
        peer.call(approve(&edited["data"]["runs"][0])).await?;
        let state = checkpoint(&d).await?;
        let blocked = &state["board"]["flows"][0];
        assert_eq!(blocked["status"], "active");
        assert!(!blocked["blocked"].as_str().unwrap().is_empty());
        assert!(peer.call(gate(&blocked["revision"])).await.is_err());
        assert_eq!(blocked["steps"][2]["status"], "waiting");
    }
    Ok(())
}

#[tokio::test]
async fn later_schedule_cannot_substitute_a_new_run_for_expired_workflow_evidence() -> Answer<()> {
    for rows in [false, true] {
        let lab = Lab::new(rows).await?;
        let d = lab.at(|| 1).await?;
        let source = pending(&d).await?;
        d.call(evidence_flow(&source)).await?;
        d.call(approve(&source)).await?;
        d.call(daily("DEMO-1")).await?;

        // A scheduled success for the same task and role is also approved.
        // Its lifetime overlaps the next slot, but the original pin does not.
        let first = lab.at(|| 60).await?;
        assert_eq!(first.tick("lab").await?, "scheduled");
        let dispatch = lab.at(|| 61).await?;
        assert_eq!(dispatch.tick("lab").await?["status"], "succeeded");
        let newer = checkpoint(&dispatch).await?["data"]["runs"][1].clone();
        dispatch.call(approve(&newer)).await?;
        let before = checkpoint(&dispatch).await?;
        let ready = &before["board"]["flows"][0];
        assert_eq!(ready["steps"][1]["status"], "ready");
        assert_eq!(ready["blocked"], "");
        assert_eq!(before["scheduled"], json!([newer["id"]]));
        assert_eq!(source["expires"], 86401);
        assert_eq!(newer["expires"], 86461);

        let next = lab.at(|| 86460).await?;
        lab.block("scheduled").await;
        assert!(next.tick("lab").await.is_err());
        assert_eq!(checkpoint(&next).await?, before);
        lab.block("").await;
        assert_eq!(next.tick("lab").await?, "scheduled");
        let after = checkpoint(&next).await?;
        let invalid = &after["board"]["flows"][0];
        assert_eq!(invalid["revision"], 3);
        assert!(!invalid["blocked"].as_str().unwrap().is_empty());
        assert_eq!(invalid["steps"], ready["steps"]);
        assert!(next.call(gate(&invalid["revision"])).await.is_err());
        assert_eq!(after["data"]["runs"].as_array().unwrap().len(), 3);
        assert_eq!(after["scheduled"].as_array().unwrap().len(), 2);
        assert_eq!(after["due"]["daily"], 172860);
    }
    Ok(())
}

#[tokio::test]
async fn workflow_waits_for_dependency_and_preserves_simultaneous_handoffs() -> Answer<()> {
    for rows in [false, true] {
        let lab = Lab::new(rows).await?;
        let d = lab.at(|| 1).await?;
        for (id, deps) in [("prior", ""), ("target", "prior")] {
            d.call(req(
                "task",
                json!({"id":id,"title":id,"owner":"cpo","dependencies":deps}),
            ))
            .await?;
            d.call(req("claim", json!({"task":id,"agent":"cpo"})))
                .await?;
        }
        let steps = json!([
            {"id":"source","actor":"cpo","automation":"task_done","title":"Wait for work","task":"target"},
            {"id":"gate","actor":"owner","title":"Human decision","gate":true,"after":["source"]}
        ]);
        d.call(req(
            "flow_create",
            json!({"name":"Dependency test","steps":steps.to_string()}),
        ))
        .await?;
        lab.rollback(
            &d,
            req(
                "handoff",
                json!({"agent":"cpo","task":"prior","text":"Check input"}),
            ),
        )
        .await?;
        lab.rollback(&d, req("complete", json!({"agent":"cpo","task":"target"})))
            .await?;
        let before = checkpoint(&d).await?;
        assert_eq!(before["board"]["flows"][0]["revision"], 1);
        assert_eq!(
            before["data"]["messages"]
                .as_array()
                .unwrap()
                .last()
                .unwrap()["text"],
            "Check input"
        );
        lab.rollback(&d, req("complete", json!({"agent":"cpo","task":"prior"})))
            .await?;
        let peer = lab.at(|| 2).await?;
        let after = checkpoint(&peer).await?;
        let flow = &after["board"]["flows"][0];
        assert_eq!(flow["revision"], 2);
        assert_eq!(flow["steps"][1]["status"], "ready");
        assert_eq!(flow["steps"][0]["recorded_by"], "local-rule");
        assert_eq!(before["data"]["messages"], after["data"]["messages"]);
        peer.call(gate(&flow["revision"])).await?;
        assert_eq!(
            checkpoint(&d).await?["board"]["flows"][0]["status"],
            "completed"
        );
    }
    Ok(())
}
