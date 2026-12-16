use contracts::Request;
use engine::{Answer, Desk};
use serde_json::{Value, json};
use sqlx::{SqlitePool, sqlite::SqliteConnectOptions};

fn req(action: &str, fields: Value) -> Request {
    Request {
        workspace: "lab".into(),
        action: action.into(),
        args: serde_json::from_value(fields).unwrap(),
    }
}
fn line(run: &str, actual: &str) -> Value {
    json!({"run":run,"agent":"cpo","reference":format!("charge-{run}"),"month":"1970-01","actual":actual})
}
fn statement(rows: Value) -> String {
    json!({"workspace":"lab","currency":"EUR","rows":rows}).to_string()
}
fn preview(raw: &str) -> Request {
    req("spend-preview", json!({"statement":raw}))
}
fn apply(raw: &str, review: &Value) -> Request {
    req(
        "spend-reconcile",
        json!({"statement":raw,"fingerprint":review["fingerprint"],"confirm":"lab"}),
    )
}
async fn setup(root: &tempfile::TempDir) -> Answer<Desk> {
    let d = Desk::at(root.path().to_owned(), || 1).await?;
    d.call(req("init", json!({"template":"demo"}))).await?;
    d.call(req(
        "spend-config",
        json!({"currency":"EUR","per_run":"100","monthly":"500"}),
    ))
    .await?;
    for run in ["a", "b", "c"] {
        d.call(req(
            "spend-reserve",
            json!({"agent":"cpo","currency":"EUR","run":run,"bound":"100"}),
        ))
        .await?;
    }
    d.call(req(
        "spend-settle",
        json!({"currency":"EUR","run":"a","actual":"unknown"}),
    ))
    .await?;
    Ok(d)
}

#[tokio::test]
async fn statement_is_atomic_reviewed_once_and_retains_missing_holds() -> Answer<()> {
    let root = tempfile::tempdir().unwrap();
    let desk = setup(&root).await?;
    let db = SqlitePool::connect_with(
        SqliteConnectOptions::new().filename(root.path().join("desk.sqlite")),
    )
    .await
    .unwrap();
    let raw = statement(json!([line("a", "110"), line("b", "0")]));
    let review = desk.call(preview(&raw)).await?;
    assert_eq!(review["total"], "110");
    assert_eq!(review["rows"][0]["exceeded_bound"], true);
    assert!(desk.as_member(preview(&raw), "cpo").await.is_err());
    assert!(desk.as_member(apply(&raw, &review), "cpo").await.is_err());
    let mut wrong = apply(&raw, &review);
    wrong.args.insert("confirm".into(), "elsewhere".into());
    assert!(desk.call(wrong).await.is_err());
    assert!(
        desk.call(apply(&raw.replace("110", "99"), &review))
            .await
            .is_err()
    );
    let backup = desk.call(req("backup", json!({}))).await?;
    let peer = Desk::at(root.path().into(), || 1).await?;
    peer.call(req("pause-all", json!({}))).await?;
    assert!(desk.call(apply(&raw, &review)).await.is_err());
    let review = desk.call(preview(&raw)).await?;
    let before = desk.call(req("spend-view", json!({}))).await?;
    assert_eq!(before["workspace"]["held"], "300");
    assert!(before["workspace"]["spent"].is_null());
    sqlx::query("CREATE TRIGGER stop_billing BEFORE INSERT ON audit WHEN NEW.action='spend-reconcile' BEGIN SELECT RAISE(ABORT,'test'); END").execute(&db).await.unwrap();
    assert!(desk.call(apply(&raw, &review)).await.is_err());
    assert_eq!(peer.call(req("spend-view", json!({}))).await?, before);
    sqlx::query("DROP TRIGGER stop_billing")
        .execute(&db)
        .await
        .unwrap();
    assert_eq!(desk.call(apply(&raw, &review)).await?, review);
    let replay = peer.call(preview(&raw)).await?;
    assert_eq!(replay["rows"][0]["already_matched"], true);
    peer.call(apply(&raw, &replay)).await?;
    assert_eq!(
        sqlx::query_scalar::<_, i64>("SELECT count(*) FROM audit WHERE action='spend-reconcile'")
            .fetch_one(&db)
            .await
            .unwrap(),
        1
    );
    let totals = peer.call(req("spend-view", json!({}))).await?;
    assert_eq!(totals["workspace"]["known"], "110");
    assert_eq!(totals["workspace"]["held"], "100");
    assert_eq!(totals["workspace"]["paused"], true);
    let mut duplicate = line("c", "110");
    duplicate["reference"] = json!("charge-a");
    assert!(
        desk.call(preview(&statement(json!([duplicate]))))
            .await
            .is_err()
    );
    desk.call(req("restore", json!({"id":backup["id"],"confirm":"lab"})))
        .await?;
    assert_eq!(
        desk.call(preview(&raw)).await?["rows"][1]["already_matched"],
        true
    );
    let later = Desk::at(root.path().into(), || 32 * 86400).await?;
    let feb = later.call(req("spend-view", json!({}))).await?;
    assert_eq!(feb["workspace"]["known"], "0");
    assert_eq!(feb["workspace"]["held"], "100");
    Ok(())
}

#[tokio::test]
async fn reject_ambiguous_mismatched_unknown_and_duplicate_charges() -> Answer<()> {
    let root = tempfile::tempdir().unwrap();
    let d = setup(&root).await?;
    let one = line("a", "1");
    let valid = statement(json!([one]));
    for bad in [
        valid.replace("lab", "other"),
        valid.replace("EUR", "USD"),
        valid.replace("cpo", "cto"),
        valid.replace("1970-01", "1970-02"),
        valid.replace("charge-a", ""),
        valid.replace("\"actual\":", "\"actual\":\"2\",\"actual\":"),
        statement(json!([])),
        statement(json!([one, one])),
        statement(json!([line("a", "unknown")])),
        statement(json!([line("a", "-1")])),
        statement(json!([line("a", "1.99")])),
        statement(json!([one, line("other", "20")])),
        statement(json!([line("a", "18446744073709551616")])),
    ] {
        assert!(d.call(preview(&bad)).await.is_err(), "{bad}");
    }
    let max = u64::MAX.to_string();
    let wide = statement(json!([line("a", &max), line("b", &max)]));
    assert_eq!(
        d.call(preview(&wide)).await?["total"],
        (2 * u128::from(u64::MAX)).to_string()
    );
    d.call(req(
        "spend-release",
        json!({"run":"b","reason":"not-dispatched"}),
    ))
    .await?;
    assert!(d.call(preview(&wide)).await.is_err());
    Ok(())
}

#[tokio::test]
async fn normalized_matching_checks_other_references_but_only_changes_target_rows() -> Answer<()> {
    let root = tempfile::tempdir().unwrap();
    let desk = setup(&root).await?;
    let db = SqlitePool::connect_with(
        SqliteConnectOptions::new().filename(root.path().join("desk.sqlite")),
    )
    .await
    .unwrap();
    let raw: String = sqlx::query_scalar("SELECT snapshot FROM spaces WHERE slug='lab'")
        .fetch_one(&db)
        .await
        .unwrap();
    let mut state: Value = serde_json::from_str(&raw).unwrap();
    state["data"]["messages"] = json!(
        (0..160)
            .map(|i| contracts::Message {
                id: format!("archive-{i}"),
                ack: true,
                ..Default::default()
            })
            .collect::<Vec<_>>()
    );
    sqlx::query("UPDATE spaces SET snapshot=? WHERE slug='lab'")
        .bind(state.to_string())
        .execute(&db)
        .await
        .unwrap();
    desk.call(req("budget", json!({"limit":"500"}))).await?;
    let ledger = statement(json!([line("a", "13")]));
    let a = desk.call(preview(&ledger)).await?;
    desk.call(apply(&ledger, &a)).await?;
    let mut same = line("c", "13");
    same["reference"] = json!("charge-a");
    assert!(desk.call(preview(&statement(json!([same])))).await.is_err());
    let both = statement(json!([line("a", "13"), line("b", "27")]));
    let peer = Desk::at(root.path().into(), || 1).await?;
    let review = peer.call(preview(&both)).await?;
    assert_eq!(review["rows"][0]["already_matched"], true);
    sqlx::raw_sql("CREATE TRIGGER forbid_other BEFORE UPDATE ON workspace_fields WHEN old.field<>'b' BEGIN SELECT RAISE(ABORT,'unrelated'); END;
 CREATE TRIGGER forbid_record BEFORE UPDATE ON workspace_records BEGIN SELECT RAISE(ABORT,'unrelated'); END;").execute(&db).await.unwrap();
    let (one, two) = tokio::join!(
        peer.call(apply(&both, &review)),
        desk.call(apply(&both, &review))
    );
    assert_ne!(one.is_ok(), two.is_ok());
    let versions:Vec<(String,i64)>=sqlx::query_as("SELECT field,revision FROM workspace_fields WHERE slug='lab' AND kind='entries' ORDER BY field").fetch_all(&db).await.unwrap();
    assert_eq!(versions.len(), 3);
    assert_eq!(versions[0].1 + 1, versions[1].1);
    assert!(versions[2].1 < versions[0].1);
    let totals = peer.call(req("spend-view", json!({}))).await?;
    assert_eq!(totals["workspace"]["known"], "40");
    assert_eq!(totals["workspace"]["held"], "100");
    assert_eq!(
        desk.call(req("state", json!({"view":"dashboard"}))).await?["spend"]["workspace"],
        totals["workspace"]
    );
    assert_eq!(
        desk.call(req("state", json!({"view":"settings"}))).await?["spend"],
        totals
    );
    Ok(())
}
