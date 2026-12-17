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
    let mut proposed = note("b", "shared", "Proposal");
    proposed["status"] = json!("proposed");
    proposed["review_date"] = json!("1970-01-03");
    d.call(request("one", "note", proposed)).await?;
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
    assert_eq!(state["notes"][1]["status"], "archived");
    assert_eq!(state["note_versions"], json!({"a":3,"b":2}));
    let mut stale = note("a", "shared", "stale edit");
    stale["version"] = json!("2");
    assert!(d.call(request("one", "note", stale)).await.is_err());
    assert!(
        d.call(request(
            "one",
            "note-remove",
            json!({"id":"b","version":"1","confirm":"b"})
        ))
        .await
        .is_err()
    );
    assert_eq!(d.tick("one").await?, "idle");
    for (id, count, previous) in [("a", 3, "active"), ("b", 2, "proposed")] {
        let history = d
            .call(request("one", "note-history", json!({"id":id})))
            .await?;
        assert_eq!(history.as_array().unwrap().len(), count);
        assert_eq!(history[count - 2]["status"], previous);
        assert_eq!(history[count - 1]["status"], "archived");
        assert_eq!(history[count - 2]["pinned"], history[count - 1]["pinned"]);
    }
    Ok(())
}

#[tokio::test]
async fn invalidated_supervised_context_ends_the_attempt_without_replaying_it() -> Answer<()> {
    for (action, provider, normalized) in [
        ("edit", "native-v1", false),
        ("pin", "fixture", true),
        ("remove", "wasm-v1", true),
        ("expire", "fixture", true),
    ] {
        let (root, d) = setup(|| 86380).await;
        let mut current = note("context", "shared", "Review before use");
        current["review_date"] = json!("1970-01-02");
        d.call(request("one", "note", current.clone())).await?;
        let started = d
            .call(request(
                "one",
                "start",
                json!({"agent":"cpo","task":"DEMO-1","key":"demo"}),
            ))
            .await?;
        let id = started["id"].as_str().unwrap();

        // Model a committed in-flight attempt without dispatching a provider.
        let db = sqlx::SqlitePool::connect_with(
            sqlx::sqlite::SqliteConnectOptions::new().filename(root.path().join("desk.sqlite")),
        )
        .await
        .unwrap();
        let raw: String = sqlx::query_scalar("SELECT snapshot FROM spaces WHERE slug='one'")
            .fetch_one(&db)
            .await
            .unwrap();
        let mut stored: Value = serde_json::from_str(&raw).unwrap();
        stored["data"]["runs"][0]["status"] = json!("supervising");
        stored["data"]["runs"][0]["attempt"] = json!(1);
        stored["leases"][id] = json!(86485);
        let local = provider != "fixture";
        stored["transmissions"][id] = json!({
            "scheduled":false, "fingerprint":"plan", "provider":provider, "model":"offline",
            "destination":"fixture", "at":86380, "outcome": if local {"no external effects"} else {"uncertain"}
        });
        stored["attempts"] = json!([{
            "run":id,"number":1,"started":86380,"ended":null,"outcome":"running",
            "runtime":provider,"skill_digest":stored["pins"][id],"tokens":null,"cost":null
        }]);
        if normalized {
            stored["data"]["messages"] = json!(
                (0..128)
                    .map(|i| contracts::Message {
                        id: format!("archived-{i}"),
                        ack: true,
                        ..Default::default()
                    })
                    .collect::<Vec<_>>()
            );
        }
        sqlx::query("UPDATE spaces SET snapshot=? WHERE slug='one'")
            .bind(stored.to_string())
            .execute(&db)
            .await
            .unwrap();
        if normalized {
            d.call(request("one", "budget", json!({"limit":"1000"})))
                .await?;
        }
        let time = Desk::at(root.path().to_owned(), || 86400).await?;
        match action {
            "edit" => {
                current["text"] = json!("Updated");
                current["version"] = json!("1");
                time.call(request("one", "note", current)).await?;
            }
            "pin" => {
                time.call(request(
                    "one",
                    "note-pin",
                    json!({"id":"context","version":"1","pinned":"true"}),
                ))
                .await?;
            }
            "remove" => {
                time.call(request(
                    "one",
                    "note-remove",
                    json!({"id":"context","version":"1","confirm":"context"}),
                ))
                .await?;
            }
            "expire" => {
                sqlx::query(
                    "CREATE TRIGGER reject_archive BEFORE INSERT ON audit
                             BEGIN SELECT RAISE(ABORT,'rollback'); END",
                )
                .execute(&db)
                .await
                .unwrap();
                assert!(time.tick("one").await.is_err());
                sqlx::query("DROP TRIGGER reject_archive")
                    .execute(&db)
                    .await
                    .unwrap();
                let before = time.call(request("one", "state", json!({}))).await?;
                assert_eq!(before["note_versions"]["context"], 1);
                assert_eq!(before["notes"][0]["status"], "active");
                assert_eq!(before["runs"][0]["status"], "supervising");
                assert_eq!(before["attempts"][0]["outcome"], "running");
                assert_eq!(time.tick("one").await?, "archived");
                let history = time
                    .call(request("one", "note-history", json!({"id":"context"})))
                    .await?;
                assert_eq!(history.as_array().unwrap().len(), 2);
            }
            _ => unreachable!(),
        }
        let reopened = Desk::at(root.path().to_owned(), || 86600).await?;
        let state = reopened.call(request("one", "state", json!({}))).await?;
        assert_eq!(state["note_versions"]["context"], 2);
        assert_eq!(state["attempts"][0]["outcome"], "interrupted");
        assert_eq!(state["attempts"][0]["ended"], 86400);
        assert_eq!(
            state["runs"][0]["status"],
            if local {
                "failed"
            } else {
                "needs_reconciliation"
            }
        );
        assert_eq!(
            state["transmissions"][id]["outcome"],
            if local {
                "interrupted locally"
            } else {
                "uncertain"
            }
        );
        if normalized {
            let safe: bool =
                sqlx::query_scalar("SELECT task_safe FROM workspace_layout WHERE slug='one'")
                    .fetch_one(&db)
                    .await
                    .unwrap();
            assert!(safe);
        }
        reopened.tick("one").await?;
        let after = reopened.call(request("one", "state", json!({}))).await?;
        assert_eq!(after["attempts"], state["attempts"]);
        assert_eq!(after["transmissions"], state["transmissions"]);
    }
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

#[tokio::test]
async fn legacy_memory_is_masked_in_projections_and_new_backups_without_rewriting_source()
-> Answer<()> {
    let (root, d) = setup(|| 100).await;
    d.call(request("one", "note", note("legacy", "shared", "old")))
        .await?;
    let mut revision = note("legacy", "shared", "new");
    revision["version"] = json!("1");
    d.call(request("one", "note", revision)).await?;
    d.call(request(
        "one",
        "note",
        note("safe", "shared", "Public example"),
    ))
    .await?;
    // Simulate records created before credential checks were introduced.
    let db = sqlx::SqlitePool::connect_with(
        sqlx::sqlite::SqliteConnectOptions::new().filename(root.path().join("desk.sqlite")),
    )
    .await
    .unwrap();
    let raw: String = sqlx::query_scalar("SELECT snapshot FROM spaces WHERE slug='one'")
        .fetch_one(&db)
        .await
        .unwrap();
    let mut state: Value = serde_json::from_str(&raw).unwrap();
    state["history"][0]["source"] = json!("PASSWORD=fixture-secret");
    state["history"][0]["confidence"] = json!("api_key=fixture-secret");
    state["data"]["notes"][0]["text"] = json!("Authorization: Bearer fixture-secret");
    state["skill_checks"] = json!([{"id":"method","digest":"candidate","run":"run","base":"initial","input":"api_key=fixture-secret","expected":"Use citations","passed":true}]);
    let stored = state.to_string();
    sqlx::query("UPDATE spaces SET snapshot=? WHERE slug='one'")
        .bind(&stored)
        .execute(&db)
        .await
        .unwrap();

    let view = d.call(request("one", "state", json!({}))).await?;
    assert!(!view.to_string().contains("fixture-secret"));
    assert_eq!(view["skillChecks"][0]["expected"], "Use citations");
    assert_eq!(view["skillChecks"][0]["input"], "[redacted credential]");
    let history = d
        .call(request("one", "note-history", json!({"id":"legacy"})))
        .await?;
    assert!(!history.to_string().contains("fixture-secret"));
    assert_eq!(history[0]["text"], "old");
    assert_eq!(history[1]["text"], "[redacted credential]");
    assert_eq!(view["note_versions"]["legacy"], 2);
    for (action, args) in [
        (
            "export-memory",
            json!({"scope":"shared","format":"markdown"}),
        ),
        ("export-memory", json!({"scope":"shared","format":"json"})),
        ("note-summary", json!({"scope":"shared"})),
        ("preview", json!({"agent":"cpo","task":"DEMO-1"})),
    ] {
        let response = d.call(request("one", action, args)).await?.to_string();
        assert!(!response.contains("fixture-secret"));
        assert!(response.contains("Public example"));
        if matches!(action, "note-summary" | "preview") {
            assert!(!response.contains("[redacted credential]"));
        }
    }
    let backup = d.call(request("one", "backup", json!({}))).await?;
    let contents = std::fs::read_to_string(backup["path"].as_str().unwrap()).unwrap();
    assert!(!contents.contains("fixture-secret"));
    assert!(contents.contains("Public example"));
    assert!(backup["privacy"].as_str().unwrap().contains("omitted"));
    let after: String = sqlx::query_scalar("SELECT snapshot FROM spaces WHERE slug='one'")
        .fetch_one(&db)
        .await
        .unwrap();
    assert_eq!(stored, after);
    db.close().await;
    d.call(request(
        "one",
        "restore",
        json!({"id":backup["id"],"confirm":"one"}),
    ))
    .await?;
    let summary = d
        .call(request("one", "note-summary", json!({"scope":"shared"})))
        .await?;
    assert_eq!(summary["text"], "• Public example");
    Ok(())
}

#[tokio::test]
async fn structured_values_are_rejected_or_masked_in_both_memory_files() -> Answer<()> {
    let (root, d) = setup(|| 100).await;
    let secret = r#"{"credentials":[{"Client\u0053ecret": "fixture-value"}]}"#;
    for marker in [
        secret,
        "access-token = fixture-value",
        "Proxy-Authorization:\tBasic fixture-value",
    ] {
        assert_eq!(
            d.call(request("one", "note", note("blocked", "shared", marker)))
                .await
                .unwrap_err(),
            "remove credentials before saving"
        );
    }
    let public = "Straße · Hà Nội · Password rotation: quarterly";
    d.call(request("one", "note", note("visible", "shared", public)))
        .await?;
    d.call(request("one", "note", note("prior", "shared", "old")))
        .await?;
    let db = sqlx::SqlitePool::connect_with(
        sqlx::sqlite::SqliteConnectOptions::new().filename(root.path().join("desk.sqlite")),
    )
    .await
    .unwrap();
    let raw: String = sqlx::query_scalar("SELECT snapshot FROM spaces WHERE slug='one'")
        .fetch_one(&db)
        .await
        .unwrap();
    let mut previous: Value = serde_json::from_str(&raw).unwrap();
    previous["data"]["notes"][1]["text"] = json!(secret);
    previous["review_dates"]["access_token=fixture-id"] = json!("2030-01-01");
    previous["context_notes"]["past-run"] = json!({"CLIENT_SECRET = fixture-context":1});
    let stored = previous.to_string();
    sqlx::query("UPDATE spaces SET snapshot=? WHERE slug='one'")
        .bind(&stored)
        .execute(&db)
        .await
        .unwrap();
    for format in ["markdown", "json"] {
        let record = d
            .call(request(
                "one",
                "memory-file",
                json!({"format":format,"scope":"shared","confirm":"one"}),
            ))
            .await?;
        let body = std::fs::read_to_string(record["path"].as_str().unwrap()).unwrap();
        assert!(body.contains(public));
        assert!(body.contains("[redacted credential]"));
        assert!(!body.contains("fixture-"));
    }
    // Even when the original note is gone, its auxiliary keys must
    // trigger masking when saving a new private backup.
    previous["data"]["notes"].as_array_mut().unwrap().pop();
    let stored = previous.to_string();
    sqlx::query("UPDATE spaces SET snapshot=? WHERE slug='one'")
        .bind(&stored)
        .execute(&db)
        .await
        .unwrap();
    let backup = d.call(request("one", "backup", json!({}))).await?;
    let body = std::fs::read_to_string(backup["path"].as_str().unwrap()).unwrap();
    assert!(body.contains(public));
    assert!(!body.contains("fixture-"));
    let after: String = sqlx::query_scalar("SELECT snapshot FROM spaces WHERE slug='one'")
        .fetch_one(&db)
        .await
        .unwrap();
    assert_eq!(stored, after);
    Ok(())
}
