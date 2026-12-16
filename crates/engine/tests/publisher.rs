use adapters::skills::author;
use contracts::{Action, CommandRequest, FaultCode, responses::Reply};
use engine::Desk;
use serde_json::{Value, json};

const TEXT: &str = "---\nname: proof\ndescription: Check evidence.\n---\nRead the notes.\n";
const KEY: &str = "e3c5ed598a0078da8de942d188adee1e1b09d7a9ce15a4932d87541828197183";
const MANIFEST: &str = r#"{"digest":"175c14589afb8f0bac5a5e3c54e8179dcd5abc59b4fa632a31a9c7b66d98ce6f","name":"proof","publisher":"demo-press","schema":1,"signature":"d1035fdf84ac970df63c6cc4d1388c12576adabe2e609ab1af8b2bae806db1e3547d76252eeb19f54c294862c61bc1ddab4bdb4404814512127fe021fe4c1e04","version":"1.2.3"}"#;

fn command(action: Action, fields: Value) -> CommandRequest {
    CommandRequest::parse(
        "lab".into(),
        action,
        serde_json::from_value(fields).unwrap(),
    )
    .unwrap()
}

#[tokio::test]
async fn proof_is_read_only_and_pinned_import_still_needs_review() {
    let root = tempfile::tempdir().unwrap();
    let db = Desk::at(root.path().join("data"), || 123).await.unwrap();
    let package = author(TEXT).unwrap();
    let archive = package.archive(root.path()).unwrap();
    let verify = command(
        Action::VerifyPublisher,
        json!({"archive":archive,"manifest":MANIFEST,"public_key":KEY}),
    );
    assert_eq!(
        db.submit(verify.clone()).await.unwrap_err().code,
        FaultCode::NotFound
    );
    db.submit(command(Action::Init, json!({"template":"blank"})))
        .await
        .unwrap();
    assert_eq!(
        db.submit_member(verify.clone(), "reviewer")
            .await
            .unwrap_err()
            .code,
        FaultCode::Denied
    );
    let read = || db.submit(command(Action::State, json!({})));
    let before = serde_json::to_value(read().await.unwrap()).unwrap();
    let Reply::VerifyPublisher(proof) = db.submit(verify.clone()).await.unwrap() else {
        panic!("wrong projection")
    };
    assert_eq!(proof.digest, package.digest);
    assert_eq!(
        proof.key_fingerprint,
        "23d6e04f25ecc68e2ac5ea114957f44552fdf0bf93dd7e618187490c65ae6c33"
    );
    assert_eq!(before, serde_json::to_value(read().await.unwrap()).unwrap());
    let import = command(
        Action::Skill,
        json!({"id":"example","archive":archive,"expected_digest":proof.digest}),
    );
    let original = std::fs::read(&archive).unwrap();
    let altered = author(&TEXT.replace("notes", "changes"))
        .unwrap()
        .archive(root.path())
        .unwrap();
    std::fs::copy(altered, &archive).unwrap();
    assert_eq!(
        db.submit(verify).await.unwrap_err().code,
        FaultCode::InvalidPublisher
    );
    assert_eq!(
        db.submit(import.clone()).await.unwrap_err().code,
        FaultCode::RefreshRequired
    );
    assert_eq!(before, serde_json::to_value(read().await.unwrap()).unwrap());
    std::fs::write(&archive, original).unwrap();
    db.submit(import).await.unwrap();
    let Reply::State(after) = read().await.unwrap() else {
        panic!("wrong projection")
    };
    assert_eq!(after.skills.len(), 1);
    assert_eq!(after.skills[0].digest, proof.digest);
    assert!(!after.skills[0].reviewed);
    assert!(after.grants.is_empty());
    assert!(after.runs.is_empty());
    assert!(!serde_json::to_string(&after).unwrap().contains(KEY));
}

const PIN: &str = "23d6e04f25ecc68e2ac5ea114957f44552fdf0bf93dd7e618187490c65ae6c33";

async fn keys(d: &Desk) -> Value {
    serde_json::to_value(
        d.submit(command(Action::PublisherKeys, json!({})))
            .await
            .unwrap(),
    )
    .unwrap()
}

fn trust(archive: &std::path::Path, revision: &str) -> CommandRequest {
    command(
        Action::TrustPublisher,
        json!({"archive":archive,"manifest":MANIFEST,"public_key":KEY,
        "confirm":"lab","revision":revision,"publisher":"demo-press","fingerprint":PIN}),
    )
}

fn revoke(revision: &str) -> CommandRequest {
    command(
        Action::RevokePublisher,
        json!({"confirm":"lab","revision":revision,"fingerprint":PIN}),
    )
}

#[tokio::test]
async fn managed_import_rechecks_proof_and_revocation_survives_restore_and_restart() {
    let root = tempfile::tempdir().unwrap();
    let data = root.path().join("data");
    let d = Desk::at(data.clone(), || 123).await.unwrap();
    let package = author(TEXT).unwrap();
    let archive = package.archive(root.path()).unwrap();
    let verify = command(
        Action::VerifyPublisher,
        json!({"archive":archive,"manifest":MANIFEST,"public_key":KEY}),
    );
    let import = |id: &str| {
        command(
            Action::Skill,
            json!({"id":id,"archive":archive,"manifest":MANIFEST,"public_key":KEY,"expected_digest":package.digest}),
        )
    };
    d.submit(command(Action::Init, json!({"template":"blank"})))
        .await
        .unwrap();
    let mut other = command(Action::Init, json!({"template":"blank"}));
    other.workspace = "second".into();
    d.submit(other).await.unwrap();
    let before = keys(&d).await;
    assert_eq!(before, json!({"trusted":{},"revoked":[],"revision":0}));
    for action in [
        command(Action::PublisherKeys, json!({})),
        trust(&archive, "0"),
        revoke("0"),
        import("new"),
    ] {
        assert_eq!(
            d.submit_member(action, "reviewer").await.unwrap_err().code,
            FaultCode::Denied
        );
    }
    assert_eq!(keys(&d).await, before);
    let Reply::Backup(prior) = d.submit(command(Action::Backup, json!({}))).await.unwrap() else {
        panic!("backup")
    };
    d.submit(trust(&archive, "0")).await.unwrap();
    assert_eq!(
        keys(&d).await,
        json!({"trusted":{"demo-press":PIN},"revoked":[],"revision":1})
    );
    assert_eq!(
        d.submit(revoke("0")).await.unwrap_err().code,
        FaultCode::RefreshRequired
    );
    d.submit(verify.clone()).await.unwrap();
    for incomplete in [
        json!({"id":"missing","archive":archive}),
        json!({"id":"digest-only","archive":archive,"expected_digest":package.digest}),
        json!({"id":"no-key","archive":archive,"manifest":MANIFEST,"expected_digest":package.digest}),
        json!({"id":"no-manifest","archive":archive,"public_key":KEY,"expected_digest":package.digest}),
        json!({"id":"changed","archive":archive,"public_key":KEY,"manifest":MANIFEST.replace("1.2.3","1.2.4"),"expected_digest":package.digest}),
        json!({"id":"spoof","text":TEXT,"manifest":MANIFEST,"public_key":KEY}),
    ] {
        assert!(d.submit(command(Action::Skill, incomplete)).await.is_err());
    }
    d.submit(import("accepted")).await.unwrap();
    let Reply::State(s) = d.submit(command(Action::State, json!({}))).await.unwrap() else {
        panic!("state")
    };
    assert_eq!(s.skills.len(), 1);
    assert!(!s.skills[0].reviewed);
    assert_eq!(s.skills[0].digest, package.digest);
    let Reply::Backup(pinned) = d.submit(command(Action::Backup, json!({}))).await.unwrap() else {
        panic!("backup")
    };
    let other_client = Desk::at(data.clone(), || 124).await.unwrap();
    other_client.submit(revoke("1")).await.unwrap();
    assert_eq!(
        d.submit(verify.clone()).await.unwrap_err().code,
        FaultCode::Denied
    );
    assert_eq!(
        d.submit(import("late")).await.unwrap_err().code,
        FaultCode::Denied
    );
    let Reply::State(after) = d.submit(command(Action::State, json!({}))).await.unwrap() else {
        panic!("state")
    };
    assert_eq!(after.skills[0].digest, package.digest);
    assert_eq!(after.skills[0].text, TEXT);
    assert_eq!(after.skills.len(), 1);
    assert!(!serde_json::to_string(&after).unwrap().contains(KEY));
    drop(other_client);
    drop(d);
    let d = Desk::at(data, || 125).await.unwrap();
    for backup in [pinned.id, prior.id] {
        d.submit(command(
            Action::Restore,
            json!({"id":backup,"confirm":"lab"}),
        ))
        .await
        .unwrap();
        assert_eq!(
            keys(&d).await,
            json!({"trusted":{},"revoked":[PIN],"revision":2})
        );
        assert_eq!(
            d.submit(verify.clone()).await.unwrap_err().code,
            FaultCode::Denied
        );
        assert_eq!(
            d.submit(import("late")).await.unwrap_err().code,
            FaultCode::Denied
        );
        assert_eq!(
            d.submit(trust(&archive, "2")).await.unwrap_err().code,
            FaultCode::Denied
        );
    }
    let mut second = verify;
    second.workspace = "second".into();
    d.submit(second).await.unwrap();
    let mut other = command(Action::Skill, json!({"id":"unsigned","archive":archive}));
    other.workspace = "second".into();
    d.submit(other).await.unwrap();
}

#[tokio::test]
async fn publisher_controls_require_exact_confirmation_and_rollback_on_audit_failure() {
    let root = tempfile::tempdir().unwrap();
    let d = Desk::at(root.path().to_owned(), || 123).await.unwrap();
    let archive = author(TEXT).unwrap().archive(root.path()).unwrap();
    d.submit(command(Action::Init, json!({"template":"blank"})))
        .await
        .unwrap();
    let mut fields = json!({"archive":archive,"manifest":MANIFEST,"public_key":KEY,
        "confirm":"lab","revision":"0","publisher":"demo-press","fingerprint":PIN});
    let original = fields.clone();
    for (field, wrong) in [
        ("publisher", "renamed".to_owned()),
        ("confirm", "other".into()),
        ("fingerprint", "a".repeat(64)),
        ("fingerprint", PIN.to_uppercase()),
        ("manifest", MANIFEST.replace("demo-press", "renamed")),
    ] {
        fields[field] = json!(wrong);
        assert!(
            d.submit(command(Action::TrustPublisher, fields.clone()))
                .await
                .is_err()
        );
        fields = original.clone();
    }
    let db = sqlx::SqlitePool::connect_with(
        sqlx::sqlite::SqliteConnectOptions::new().filename(root.path().join("desk.sqlite")),
    )
    .await
    .unwrap();
    sqlx::query("CREATE TRIGGER reject_key BEFORE INSERT ON audit WHEN NEW.action='revoke-publisher' BEGIN SELECT RAISE(ABORT,'audit failure'); END").execute(&db).await.unwrap();
    assert_eq!(
        d.submit(revoke("0")).await.unwrap_err().code,
        FaultCode::Storage
    );
    assert_eq!(
        keys(&d).await,
        json!({"trusted":{},"revoked":[],"revision":0})
    );
    sqlx::query("DROP TRIGGER reject_key")
        .execute(&db)
        .await
        .unwrap();
    d.submit(revoke("0")).await.unwrap();
    assert_eq!(
        d.submit(trust(&archive, "1")).await.unwrap_err().code,
        FaultCode::Denied
    );
    let events: Vec<(String, i64)> =
        sqlx::query_as("SELECT action,version FROM audit WHERE slug='lab' ORDER BY version")
            .fetch_all(&db)
            .await
            .unwrap();
    assert_eq!(
        events,
        vec![("init".into(), 1), ("revoke-publisher".into(), 2)]
    );
    db.close().await;
}
