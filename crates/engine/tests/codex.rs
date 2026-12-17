//! No login, inference, or credentials. The optional CLI status check only
//! sees a fresh workspace-specific home below a disposable data directory.
use contracts::Request;
use engine::{Answer, Desk};
use serde_json::{Value, json};
use sqlx::{SqlitePool, sqlite::SqliteConnectOptions};
use tempfile::TempDir;

fn req(workspace: &str, action: &str, fields: Value) -> Request {
    Request {
        workspace: workspace.into(),
        action: action.into(),
        args: serde_json::from_value(fields).unwrap(),
    }
}

async fn fixture() -> Answer<(TempDir, Desk)> {
    let root = tempfile::tempdir().unwrap();
    let desk = Desk::at(root.path().to_owned(), || 1770000000).await?;
    for w in ["one", "two"] {
        desk.call(req(w, "init", json!({"template":"demo"})))
            .await?;
    }
    Ok((root, desk))
}

async fn state(d: &Desk, w: &str) -> Answer {
    d.call(req(w, "state", json!({}))).await
}

fn member(id: &str, runtime: &str) -> Value {
    json!({"id":id,"kind":"agent","status":"active","name":"Writer","skill":"brief","runtime":runtime})
}

fn connect(model: &str, pin: &str) -> Request {
    req(
        "one",
        "codex-connect",
        json!({"agent":"cpo","model":model,"sha256":pin}),
    )
}

#[tokio::test]
async fn empty_codex_home_cannot_authenticate_or_bind_a_runtime() -> Answer<()> {
    let (root, d) = fixture().await?;
    let before = state(&d, "one").await?;
    let other = state(&d, "two").await?;
    assert!(
        d.call(req("missing", "codex-status", json!({})))
            .await
            .is_err()
    );
    assert!(!root.path().join("codex-missing.local").exists());
    let status = d.call(req("one", "codex-status", json!({}))).await?;
    assert_eq!(status["authenticated"], false);
    assert!(status["available"].is_boolean());
    for field in ["path", "version", "sha256", "login_command"] {
        assert!(status[field].is_string(), "{field}");
    }
    assert!(!root.path().join("codex-two.local").exists());
    if status["available"] == true {
        let pin = status["sha256"].as_str().unwrap();
        assert_eq!(pin.len(), 64);
        assert!(
            pin.bytes()
                .all(|b| b.is_ascii_hexdigit() && !b.is_ascii_uppercase())
        );
        assert!(!status["version"].as_str().unwrap().is_empty());
        assert!(
            status["login_command"]
                .as_str()
                .unwrap()
                .contains("codex-one.local")
        );
        // Even the exact local executable is insufficient without sign-in.
        assert!(d.call(connect("default", pin)).await.is_err());
    }
    let forged = "0".repeat(64);
    for model in ["default", "explicit-model"] {
        assert!(d.call(connect(model, &forged)).await.is_err());
    }
    assert_eq!(state(&d, "one").await?, before);
    assert_eq!(state(&d, "two").await?, other);
    assert!(
        !root
            .path()
            .join("codex-one.local")
            .join("auth.json")
            .exists()
    );
    Ok(())
}

#[tokio::test]
async fn failed_creation_and_switch_preserve_the_manual_connection() -> Answer<()> {
    let (_root, d) = fixture().await?;
    d.call(req("one", "agent", member("cpo", "manual"))).await?;
    d.call(req(
        "one",
        "connect",
        json!({
            "agent":"cpo","provider":"wasm-v1","model":"a".repeat(64),"confirm":"pin-local"
        }),
    ))
    .await?;
    let prior = state(&d, "one").await?;
    assert_eq!(prior["connections"]["cpo"]["provider"], "wasm-v1");
    let mut unrelated = member("cpo", "manual");
    unrelated["codex_sha256"] = json!("0".repeat(64));
    unrelated["codex_model"] = json!("default");
    assert!(d.call(req("one", "agent", unrelated)).await.is_err());
    for id in ["new-writer", "cpo"] {
        let mut fields = member(id, "codex");
        fields["status"] = json!("paused");
        assert!(d.call(req("one", "agent", fields.clone())).await.is_err());
        fields["status"] = json!("active");
        assert!(d.call(req("one", "agent", fields.clone())).await.is_err());
        fields["codex_model"] = json!("default");
        assert!(d.call(req("one", "agent", fields.clone())).await.is_err());
        fields["codex_sha256"] = json!("0".repeat(64));
        assert!(d.call(req("one", "agent", fields)).await.is_err());
    }
    for provider in ["codex", "codex-cli"] {
        assert!(d.call(req("one","connect",json!({
            "agent":"cpo","provider":provider,"model":"default","confirm":"unknown-destination"
        }))).await.is_err());
    }
    assert!(
        d.call(req(
            "one",
            "start",
            json!({
                "agent":"cpo","runtime":"codex","task":"DEMO-1","key":"wrong-runtime"
            })
        ))
        .await
        .is_err()
    );
    assert_eq!(state(&d, "one").await?, prior);
    let run = d
        .call(req(
            "one",
            "start",
            json!({
                "agent":"cpo","runtime":"manual","task":"DEMO-1","key":"ordinary"
            }),
        ))
        .await?;
    d.tick("one").await?;
    let plan = d.call(req("one", "supervised-preview", run)).await?;
    assert_eq!(plan["provider"], "wasm-v1");
    assert_eq!(state(&d, "one").await?["transmissions"], json!({}));
    assert_eq!(state(&d, "two").await?["connections"], json!({}));
    Ok(())
}

#[tokio::test]
async fn live_work_and_enabled_schedules_block_switch_before_any_profile_probe() -> Answer<()> {
    let (root, d) = fixture().await?;
    d.call(req(
        "one",
        "start",
        json!({
            "agent":"cpo","task":"DEMO-1","key":"pending"
        }),
    ))
    .await?;
    d.call(req(
        "two",
        "schedule",
        json!({
            "id":"everyday","task":"DEMO-1","agent":"cpo","rule":"daily",
            "time":"12:30","zone":"UTC","enabled":"true"
        }),
    ))
    .await?;
    for w in ["one", "two"] {
        let before = state(&d, w).await?;
        let mut role = member("cpo", "codex");
        role["codex_model"] = json!("default");
        role["codex_sha256"] = json!("0".repeat(64));
        for command in [
            req(w, "agent", role),
            req(
                w,
                "codex-connect",
                json!({
                    "agent":"cpo","model":"default","sha256":"0".repeat(64)
                }),
            ),
        ] {
            assert_eq!(d.call(command).await.unwrap_err(), "runtime in use");
        }
        assert!(!root.path().join(format!("codex-{w}.local")).exists());
        assert_eq!(state(&d, w).await?, before);
    }
    Ok(())
}

#[tokio::test]
async fn unusable_workspace_home_cannot_fall_back_to_another_profile() -> Answer<()> {
    let (root, d) = fixture().await?;
    let occupied = root.path().join("codex-one.local");
    let marker = b"unrelated file";
    std::fs::write(&occupied, marker).unwrap();
    let before = state(&d, "one").await?;
    if let Ok(status) = d.call(req("one", "codex-status", json!({}))).await {
        assert_eq!(status["authenticated"], false);
        assert_eq!(status["available"], false);
    }
    assert!(d.call(connect("default", &"1".repeat(64))).await.is_err());
    assert_eq!(std::fs::read(&occupied).unwrap(), marker);
    assert!(!root.path().join("codex-two.local").exists());
    assert_eq!(state(&d, "one").await?, before);
    Ok(())
}

#[tokio::test]
async fn members_and_untrusted_fields_cannot_select_credentials_or_executables() -> Answer<()> {
    let (root, d) = fixture().await?;
    d.call(req(
        "one",
        "agent",
        json!({
            "id":"visitor","kind":"human","status":"active","name":"Reviewer"
        }),
    ))
    .await?;
    d.call(req(
        "one",
        "grant",
        json!({"id":"visitor","role":"reviewer"}),
    ))
    .await?;
    let prior = state(&d, "one").await?;
    let pin = "f".repeat(64);
    // Login commands always use a fabricated pin, never a detected binary pin.
    let login = req(
        "one",
        "codex-login",
        json!({"sha256":pin,"confirm":"sign-in"}),
    );
    let logout = req(
        "one",
        "codex-logout",
        json!({"sha256":pin,"confirm":"sign-out"}),
    );
    for command in [
        logout.clone(),
        req("one", "codex-status", json!({})),
        login.clone(),
        connect("default", &pin),
        req("one", "agent", member("cpo", "codex")),
    ] {
        assert_eq!(
            d.as_member(command, "visitor").await.unwrap_err(),
            "permission denied"
        );
    }
    for field in ["path", "home", "codex_home", "token", "args"] {
        for mut command in [
            req("one", "codex-status", json!({})),
            login.clone(),
            connect("default", &pin),
        ] {
            command.args.insert(field.into(), "fixture".into());
            assert!(d.call(command).await.is_err(), "{field}");
        }
    }
    assert!(!root.path().join("codex-one.local").exists());
    assert!(!root.path().join("codex-two.local").exists());
    assert!(
        d.call(req("one", "codex-login", json!({"sha256":pin})))
            .await
            .is_err()
    );
    assert!(
        d.call(req(
            "one",
            "codex-login",
            json!({"sha256":pin,"confirm":"invalid"})
        ))
        .await
        .is_err()
    );
    assert!(d.call(login).await.is_err());
    assert!(d.call(logout).await.is_err());
    assert_eq!(
        d.call(req(
            "one",
            "codex-logout",
            json!({"sha256":pin,"confirm":"sign-in"})
        ))
        .await
        .unwrap_err(),
        "approval required"
    );
    for model in ["", "--help", "a b", "a\nb", "../model"] {
        assert!(d.call(connect(model, &pin)).await.is_err());
    }
    assert!(d.call(connect("default", "invalid")).await.is_err());
    assert_eq!(state(&d, "one").await?, prior);
    Ok(())
}

#[tokio::test]
async fn restoring_a_snapshot_does_not_restore_codex_authority() -> Answer<()> {
    let (root, d) = fixture().await?;
    let other = state(&d, "two").await?;
    let backup = d.call(req("one", "backup", json!({}))).await?;
    let path = std::path::Path::new(backup["path"].as_str().unwrap());
    assert_eq!(path.parent(), Some(root.path()));
    // Simulate a backup from another installation without ever enrolling.
    let mut archive: Value = serde_json::from_slice(&std::fs::read(path).unwrap()).unwrap();
    let snapshot = &mut archive[2];
    let role = snapshot["data"]["agents"]
        .as_array_mut()
        .unwrap()
        .iter_mut()
        .find(|row| row["id"] == "cpo")
        .unwrap();
    role["runtime"] = json!("codex");
    snapshot["connections"]["cpo"] = json!({
        "provider":"codex","model":"default","sha256":"0".repeat(64),"revision":"foreign"
    });
    std::fs::write(path, serde_json::to_vec(&archive).unwrap()).unwrap();
    d.call(req(
        "one",
        "restore",
        json!({"id":backup["id"],"confirm":"one"}),
    ))
    .await?;
    drop(d);
    let reopened = Desk::at(root.path().to_owned(), || 1770000001).await?;
    let restored = state(&reopened, "one").await?;
    assert_eq!(restored["paused"], true);
    assert_eq!(restored["connections"], json!({}));
    assert_eq!(restored["transmissions"], json!({}));
    assert!(
        restored["agents"]
            .as_array()
            .unwrap()
            .iter()
            .any(|a| a["id"] == "cpo" && a["runtime"] == "manual")
    );
    assert!(!root.path().join("codex-one.local").exists());
    assert_eq!(state(&reopened, "two").await?, other);
    let exported = reopened
        .call(req("one", "export-template", json!({})))
        .await?;
    assert!(!exported.as_str().unwrap().contains("codex"));
    Ok(())
}

#[tokio::test]
async fn normalized_planning_checks_the_current_binding_and_never_dispatches_from_a_timer()
-> Answer<()> {
    let (root, d) = fixture().await?;
    // Seed two generations before migration without authenticating or running
    // the adapter. Only the binding revision changes between the two plans.
    let db = SqlitePool::connect_with(
        SqliteConnectOptions::new().filename(root.path().join("desk.sqlite")),
    )
    .await
    .unwrap();
    let raw: String = sqlx::query_scalar("SELECT snapshot FROM spaces WHERE slug='one'")
        .fetch_one(&db)
        .await
        .unwrap();
    let mut snapshot: Value = serde_json::from_str(&raw).unwrap();
    let role = snapshot["data"]["agents"]
        .as_array_mut()
        .unwrap()
        .iter_mut()
        .find(|row| row["id"] == "cpo")
        .unwrap();
    role["runtime"] = json!("codex");
    snapshot["connections"]["cpo"] = json!({
        "provider":"codex","model":"offline-fixture","sha256":"0".repeat(64),"revision":"initial"
    });
    let preview = req(
        "one",
        "preview",
        json!({"task":"DEMO-1","agent":"cpo","runtime":"codex"}),
    );
    sqlx::query("UPDATE spaces SET snapshot=? WHERE slug='one'")
        .bind(snapshot.to_string())
        .execute(&db)
        .await
        .unwrap();
    let old = d.call(preview.clone()).await?;
    snapshot["connections"]["cpo"]["revision"] = json!("replacement");
    snapshot["data"]["messages"] = json!(
        (0..130)
            .map(|i| contracts::Message {
                id: format!("archive-{i}"),
                ack: true,
                ..Default::default()
            })
            .collect::<Vec<_>>()
    );
    sqlx::query("UPDATE spaces SET snapshot=? WHERE slug='one'")
        .bind(snapshot.to_string())
        .execute(&db)
        .await
        .unwrap();
    d.call(req("one", "budget", json!({"limit":"500"}))).await?;
    let normalized: bool =
        sqlx::query_scalar("SELECT EXISTS(SELECT 1 FROM workspace_layout WHERE slug='one')")
            .fetch_one(&db)
            .await
            .unwrap();
    assert!(normalized);
    db.close().await;
    let current = d.call(preview).await?;
    assert_eq!(current["runtime"], "codex");
    assert_eq!(current["input"], old["input"]);
    assert_ne!(current["plan"], old["plan"]);
    let start = |plan: &Value| {
        req(
            "one",
            "start",
            json!({
                "task":"DEMO-1","agent":"cpo","runtime":"codex","key":"plan-only","plan":plan
            }),
        )
    };
    assert_eq!(
        d.call(start(&old["plan"])).await.unwrap_err(),
        "context changed, preview again"
    );
    let run = d.call(start(&current["plan"])).await?;
    assert_eq!(d.call(start(&current["plan"])).await?, run);
    let delivery = d
        .call(req("one", "supervised-preview", run.clone()))
        .await?;
    assert_eq!(delivery["provider"], "codex");
    assert_eq!(delivery["model"], "offline-fixture");
    assert_eq!(delivery["processing"], "remote");
    assert_eq!(delivery["input"], current["input"]);
    assert_eq!(delivery["tools"], json!([]));
    assert!(
        d.call(req(
            "one",
            "result",
            json!({"id":run["id"],"text":"Manual replacement"})
        ))
        .await
        .is_err()
    );
    assert!(
        d.call(req(
            "one",
            "schedule",
            json!({
                "id":"everyday","task":"DEMO-1","agent":"cpo","rule":"daily",
                "time":"12:30","zone":"UTC","enabled":"true"
            })
        ))
        .await
        .is_err()
    );
    drop(d);
    let reopened = Desk::at(root.path().to_owned(), || 1770000001).await?;
    reopened.tick("one").await?;
    let after = state(&reopened, "one").await?;
    assert_eq!(after["runs"].as_array().unwrap().len(), 1);
    assert_eq!(after["runs"][0]["id"], run["id"]);
    assert_eq!(after["runs"][0]["status"], "manual");
    assert_eq!(after["runs"][0]["attempt"], 0);
    assert_eq!(after["attempts"], json!([]));
    assert_eq!(after["transmissions"], json!({}));
    assert!(!root.path().join("codex-one.local").exists());
    Ok(())
}
