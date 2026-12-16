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
