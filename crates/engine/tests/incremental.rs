//! The observable snapshot must agree with the committed row storage, even
//! after a second Desk edits the workspace or a transaction fails.
use contracts::{Request, Task};
use engine::{Answer, Desk};
use serde_json::{Value, json};
use sqlx::{SqlitePool, sqlite::SqliteConnectOptions};
use tempfile::TempDir;

fn request(workspace: &str, action: &str, args: Value) -> Request {
    Request {
        workspace: workspace.into(),
        action: action.into(),
        args: serde_json::from_value(args).unwrap(),
    }
}

async fn call(d: &Desk, action: &str, args: Value) -> Answer {
    d.call(request("lab", action, args)).await
}

async fn open(root: &TempDir) -> Answer<Desk> {
    Desk::at(root.path().to_owned(), || 1770000000).await
}

async fn fixture() -> Answer<(TempDir, Desk, SqlitePool)> {
    let root = tempfile::tempdir().unwrap();
    let desk = open(&root).await?;
    let db = SqlitePool::connect_with(
        SqliteConnectOptions::new().filename(root.path().join("desk.sqlite")),
    )
    .await
    .unwrap();
    Ok((root, desk, db))
}

async fn stored(db: &SqlitePool, slug: &str) -> (i64, String) {
    sqlx::query_as("SELECT version,snapshot FROM spaces WHERE slug=?")
        .bind(slug)
        .fetch_one(db)
        .await
        .unwrap()
}

#[derive(sqlx::FromRow, Debug, PartialEq)]
struct Record {
    kind: String,
    position: i64,
    record_id: String,
    revision: i64,
    payload: String,
}

async fn records(db: &SqlitePool, slug: &str, kind: &str) -> Vec<Record> {
    sqlx::query_as(
        "SELECT kind,position,record_id,revision,payload FROM workspace_records
        WHERE slug=? AND (kind=? OR ?='') ORDER BY kind,position",
    )
    .bind(slug)
    .bind(kind)
    .bind(kind)
    .fetch_all(db)
    .await
    .unwrap()
}

#[derive(sqlx::FromRow, Debug, PartialEq)]
struct MapEntry {
    kind: String,
    field: String,
    revision: i64,
    payload: String,
}

async fn summary(db: &SqlitePool) -> Vec<(String, bool, String)> {
    sqlx::query_as(
        "SELECT record_id,done,dependencies FROM task_summary WHERE slug='lab' ORDER BY position",
    )
    .fetch_all(db)
    .await
    .unwrap()
}

async fn fields(db: &SqlitePool) -> Vec<MapEntry> {
    sqlx::query_as("SELECT kind,field,revision,payload FROM workspace_fields WHERE slug='lab' ORDER BY kind,field")
        .fetch_all(db).await.unwrap()
}

async fn layout(db: &SqlitePool) -> Option<(String, i64, i64, i64, i64)> {
    sqlx::query_as(
        "SELECT counts,task_base,task_safe,idle,paused FROM workspace_layout WHERE slug='lab'",
    )
    .fetch_optional(db)
    .await
    .unwrap()
}

// Model an existing install: write a legacy snapshot before the first read.
// All subsequent edits, including threshold crossings, go through commands.
async fn legacy(
    d: &Desk,
    db: &SqlitePool,
    slug: &str,
    template: &str,
    count: usize,
    target_bytes: Option<usize>,
) -> Answer<()> {
    d.call(request(slug, "init", json!({"template":template})))
        .await?;
    let (_, raw) = stored(db, slug).await;
    let mut snapshot: Value = serde_json::from_str(&raw).unwrap();
    snapshot["data"]["tasks"] = Value::Array(
        (0..count)
            .map(|i| {
                json!(Task {
                    id: format!("item-{i}"),
                    title: format!("Original {slug} {i}"),
                    status: "open".into(),
                    ..Default::default()
                })
            })
            .collect(),
    );
    if let Some(size) = target_bytes {
        let padding = size.checked_sub(snapshot.to_string().len()).unwrap();
        for i in 0..count {
            snapshot["data"]["tasks"][i]["criteria"] =
                json!("x".repeat(padding / count + usize::from(i < padding % count)));
        }
        assert_eq!(snapshot.to_string().len(), size);
    }
    sqlx::query("UPDATE spaces SET snapshot=? WHERE slug=?")
        .bind(snapshot.to_string())
        .bind(slug)
        .execute(db)
        .await
        .unwrap();
    assert!(records(db, slug, "").await.is_empty());
    Ok(())
}

async fn save_header(d: &Desk, slug: &str) -> Answer {
    // Same four-digit limit as a new workspace, preserving the byte boundary.
    d.call(request(slug, "budget", json!({"limit":"1000"})))
        .await
}

async fn add_note(d: &Desk, id: &str, text: &str) -> Answer {
    call(
        d,
        "note",
        json!({
            "id":id, "text":text, "scope":"private", "status":"active", "source":"fixture"
        }),
    )
    .await
}

#[tokio::test]
async fn normalization_is_lazy_at_the_record_and_byte_boundaries() -> Answer<()> {
    let (_root, d, db) = fixture().await?;
    // A blank workspace has an owner and no additional preset records.
    legacy(&d, &db, "lab", "blank", 126, None).await?;
    save_header(&d, "lab").await?;
    assert!(records(&db, "lab", "").await.is_empty());
    call(&d, "task", json!({"id":"item-126","title":"Crossing row"})).await?;
    assert_eq!(records(&db, "lab", "tasks").await.len(), 127);
    assert_eq!(records(&db, "lab", "agents").await.len(), 1);

    for (slug, size, promote) in [
        ("below", 256 * 1024 - 1, false),
        ("exact", 256 * 1024, true),
    ] {
        legacy(&d, &db, slug, "blank", 32, Some(size)).await?;
        let before = stored(&db, slug).await;
        let original = d.call(request(slug, "state", json!({}))).await?;
        assert_eq!(stored(&db, slug).await, before);
        assert!(
            records(&db, slug, "").await.is_empty(),
            "a read promoted {slug}"
        );
        save_header(&d, slug).await?;
        let (version, body) = stored(&db, slug).await;
        assert_eq!(version, before.0 + 1);
        assert_eq!(
            records(&db, slug, "tasks").await.len(),
            if promote { 32 } else { 0 },
            "{slug}"
        );
        if promote {
            assert!(!body.contains("Original exact"));
        } else {
            assert_eq!(body.len(), size);
        }
        let after = d.call(request(slug, "state", json!({}))).await?;
        assert_eq!(after["tasks"], original["tasks"]);
    }
    Ok(())
}

#[track_caller]
fn assert_same_rows(before: &[Record], after: &[Record]) {
    assert_eq!(before.len(), after.len());
    for (a, b) in before.iter().zip(after) {
        assert_eq!(
            a, b,
            "unexpected write to {} at position {}",
            a.kind, a.position
        );
    }
}

fn changed_only(before: &[Record], after: &[Record], position: usize, revision: i64) -> Value {
    assert_eq!(before.len(), after.len());
    for (i, (a, b)) in before.iter().zip(after).enumerate() {
        if i == position {
            assert_eq!(a.record_id, b.record_id);
            assert_eq!(b.position, i as i64);
            assert_ne!(a.payload, b.payload);
            assert_eq!(b.revision, revision);
        } else {
            assert_eq!(a, b, "unexpected write at {i}");
        }
    }
    serde_json::from_str(&after[position].payload).unwrap()
}

#[tokio::test]
async fn edits_update_one_row_and_invalidate_a_different_desks_search() -> Answer<()> {
    let (root, reader, db) = fixture().await?;
    legacy(&reader, &db, "lab", "blank", 150, None).await?;
    save_header(&reader, "lab").await?;
    let initial = records(&db, "lab", "tasks").await;
    let (version, body) = stored(&db, "lab").await;
    assert!(!body.contains("Original lab"));
    assert_eq!(initial.len(), 150);
    for (i, row) in initial.iter().enumerate() {
        assert_eq!(row.revision, version);
        assert_eq!(row.position, i as i64);
        assert_eq!(row.record_id, format!("item-{i}"));
    }
    let search = |q: &str| json!({"view":"search","query":q});
    let old = call(&reader, "state", search("original lab 149")).await?;
    assert_eq!(old["window"]["total"], 1);
    let token = &old["window"]["token"];
    let writer = open(&root).await?;
    call(
        &writer,
        "task",
        json!({"id":"item-149","title":"Revised needle"}),
    )
    .await?;
    let edited = records(&db, "lab", "tasks").await;
    let row = changed_only(&initial, &edited, 149, version + 1);
    assert_eq!(row["title"], "Revised needle");
    assert!(
        call(&reader, "state", json!({"view":"work","known":token}))
            .await
            .is_err()
    );
    assert_eq!(
        call(&reader, "state", search("original lab 149")).await?["window"]["total"],
        0
    );
    let refreshed = call(&reader, "state", search("NEEDLE")).await?;
    assert_eq!(refreshed["tasks"][0], row);
    assert_ne!(refreshed["window"]["token"], *token);
    call(&writer, "claim", json!({"task":"item-149","agent":"owner"})).await?;
    let claimed = records(&db, "lab", "tasks").await;
    let row = changed_only(&edited, &claimed, 149, version + 2);
    assert_eq!(row["owner"], "owner");
    assert_eq!(row["status"], "claimed");
    add_note(&writer, "n", "Scoped observation").await?;
    assert_same_rows(&claimed, &records(&db, "lab", "tasks").await);
    let notes = records(&db, "lab", "notes").await;
    assert_eq!(notes.len(), 1);
    assert_eq!(notes[0].revision, version + 3);
    // Warm the new search generation after a general write so the append
    // below must appear even if this reader only applies task deltas.
    let warm = call(&reader, "state", search("needle")).await?;
    assert_eq!(warm["window"]["total"], 1);
    call(
        &writer,
        "task",
        json!({"id":"tail","title":"Second needle"}),
    )
    .await?;
    let appended = records(&db, "lab", "tasks").await;
    assert_same_rows(&claimed, &appended[..150]);
    assert_eq!(appended[150].position, 150);
    assert_eq!(appended[150].revision, version + 4);
    assert_eq!(records(&db, "lab", "notes").await, notes);
    let hits = call(&reader, "state", search("needle")).await?;
    assert_eq!(hits["window"]["total"], 2);
    assert_eq!(hits["tasks"][0], row);
    assert_eq!(hits["tasks"][1]["id"], "tail");
    // Rewriting the same record must not change its last-modified revision.
    call(
        &writer,
        "task",
        json!({"id":"item-0","title":"Original lab 0"}),
    )
    .await?;
    assert_same_rows(&appended, &records(&db, "lab", "tasks").await);
    Ok(())
}

#[tokio::test]
async fn backup_rehydrates_normalized_rows_and_restore_removes_only_newer_data() -> Answer<()> {
    let (root, d, db) = fixture().await?;
    for slug in ["lab", "other"] {
        legacy(&d, &db, slug, "demo", 135, None).await?;
        save_header(&d, slug).await?;
    }
    let unrelated = records(&db, "other", "").await;
    call(&d, "claim", json!({"task":"item-3","agent":"cpo"})).await?;
    let tasks = records(&db, "lab", "tasks").await;
    let run = call(
        &d,
        "start",
        json!({"task":"item-3","agent":"cpo","key":"demo-once","runtime":"demo"}),
    )
    .await?;
    assert_eq!(d.tick("lab").await?["status"], "succeeded");
    assert_same_rows(&tasks, &records(&db, "lab", "tasks").await);
    assert_eq!(records(&db, "lab", "runs").await.len(), 1);
    let before = call(&d, "state", json!({})).await?;
    let saved = call(&d, "backup", json!({})).await?;
    let bytes = std::fs::read(saved["path"].as_str().unwrap()).unwrap();
    let backup: Value = serde_json::from_slice(&bytes).unwrap();
    assert_eq!(backup[2]["data"]["tasks"], before["tasks"]);
    assert_eq!(backup[2]["data"]["runs"], before["runs"]);
    call(&d, "task", json!({"id":"item-4","title":"Replaced"})).await?;
    call(&d, "task", json!({"id":"after","title":"Discarded"})).await?;
    add_note(&d, "extra", "Discarded").await?;
    assert_eq!(records(&db, "lab", "tasks").await.len(), 136);
    assert_eq!(records(&db, "lab", "notes").await.len(), 1);
    drop(d);
    let d = open(&root).await?;
    call(&d, "restore", json!({"id":saved["id"],"confirm":"lab"})).await?;
    drop(d);
    let d = open(&root).await?;
    let restored = call(&d, "state", json!({})).await?;
    assert_eq!(restored["tasks"], before["tasks"]);
    assert_eq!(restored["attempts"], before["attempts"]);
    assert_eq!(restored["runs"][0]["id"], run["id"]);
    assert_eq!(restored["runs"][0]["decision"], "changes");
    assert_eq!(restored["paused"], true);
    assert_eq!(records(&db, "lab", "tasks").await.len(), 135);
    assert!(records(&db, "lab", "notes").await.is_empty());
    assert_same_rows(&unrelated, &records(&db, "other", "").await);
    assert_eq!(
        call(&d, "state", json!({"view":"search","query":"discarded"})).await?["window"]["total"],
        0
    );
    Ok(())
}

#[tokio::test]
async fn stale_notes_cannot_overwrite_normalized_maps_and_restore_recovers_removed_entries()
-> Answer<()> {
    let (root, reader, db) = fixture().await?;
    legacy(&reader, &db, "lab", "blank", 130, None).await?;
    call(
        &reader,
        "note",
        json!({
            "id":"a","text":"Original observation","scope":"private","status":"active",
            "source":"fixture","retention_days":"14","review_date":"2030-01-02"
        }),
    )
    .await?;
    add_note(&reader, "b", "Unrelated observation").await?;
    let initial = call(&reader, "state", json!({})).await?;
    let backup = call(&reader, "backup", json!({})).await?;
    let previous = fields(&db).await;
    for kind in ["note_versions", "review_dates", "retention"] {
        let entry = previous
            .iter()
            .find(|f| f.kind == kind && f.field == "a")
            .unwrap();
        assert_eq!(
            serde_json::from_str::<Value>(&entry.payload).unwrap(),
            initial[kind]["a"]
        );
    }

    let writer = open(&root).await?;
    call(
        &writer,
        "note-pin",
        json!({"id":"a","pinned":"true","version":"1"}),
    )
    .await?;
    let pinned = stored(&db, "lab").await;
    let updated = fields(&db).await;
    let version = updated
        .iter()
        .find(|f| f.kind == "note_versions" && f.field == "a")
        .unwrap();
    assert_eq!(version.payload, "2");
    assert_eq!(version.revision, pinned.0);
    for entry in &previous {
        if entry.kind != "note_versions" || entry.field != "a" {
            assert!(
                updated.contains(entry),
                "unrelated field changed: {entry:?}"
            );
        }
    }
    let stale = json!({"id":"a","version":"1","text":"Stale overwrite","scope":"private",
        "status":"active","source":"fixture","retention_days":"0"});
    assert!(call(&reader, "note", stale).await.is_err());
    assert_eq!(stored(&db, "lab").await, pinned);
    assert_eq!(fields(&db).await, updated);
    let current = call(&reader, "state", json!({"view":"note","record":"a"})).await?;
    assert_eq!(current["notes"][0]["pinned"], true);
    assert_eq!(current["note_versions"]["a"], 2);

    call(
        &writer,
        "note-remove",
        json!({"id":"a","version":"2","confirm":"a"}),
    )
    .await?;
    add_note(&writer, "later", "Only after backup").await?;
    let remaining = fields(&db).await;
    assert!(
        !remaining
            .iter()
            .any(|f| f.field == "a" && matches!(f.kind.as_str(), "review_dates" | "retention"))
    );
    assert!(
        remaining
            .iter()
            .any(|f| f.field == "later" && f.kind == "note_versions")
    );
    call(
        &reader,
        "restore",
        json!({"id":backup["id"],"confirm":"lab"}),
    )
    .await?;
    drop(writer);
    drop(reader);
    let desk = open(&root).await?;
    let restored = call(&desk, "state", json!({})).await?;
    for key in ["notes", "note_versions", "retention", "review_dates"] {
        assert_eq!(restored[key], initial[key], "{key}");
    }
    assert!(!fields(&db).await.iter().any(|f| f.field == "later"));
    Ok(())
}

#[tokio::test]
async fn audit_failure_rolls_back_both_promotion_and_incremental_edits() -> Answer<()> {
    let (_root, d, db) = fixture().await?;
    legacy(&d, &db, "lab", "blank", 130, None).await?;
    for title in ["first promotion", "incremental edit"] {
        let before = stored(&db, "lab").await;
        let rows = records(&db, "lab", "").await;
        let maps = fields(&db).await;
        let metadata = layout(&db).await;
        let summarized = summary(&db).await;
        let view = call(&d, "state", json!({"view":"work","query":"item-129"})).await?;
        assert_eq!(view["window"]["total"], 1);
        sqlx::query(
            "CREATE TRIGGER reject_test_audit BEFORE INSERT ON audit
            WHEN NEW.slug='lab' BEGIN SELECT RAISE(ABORT,'synthetic audit failure'); END",
        )
        .execute(&db)
        .await
        .unwrap();
        let edit = json!({"id":"item-129","title":title});
        assert!(call(&d, "task", edit.clone()).await.is_err());
        assert_eq!(stored(&db, "lab").await, before);
        assert_same_rows(&rows, &records(&db, "lab", "").await);
        assert_eq!(fields(&db).await, maps);
        assert_eq!(layout(&db).await, metadata);
        let after = call(
            &d,
            "state",
            json!({"view":"work","query":"item-129","known":view["window"]["token"]}),
        )
        .await?;
        assert_eq!(after["tasks"], view["tasks"]);
        assert_eq!(
            call(&d, "state", json!({})).await?["tasks"][129],
            view["tasks"][0]
        );
        assert_eq!(summary(&db).await, summarized);
        sqlx::query("DROP TRIGGER reject_test_audit")
            .execute(&db)
            .await
            .unwrap();
        call(&d, "task", edit).await?;
        assert_eq!(stored(&db, "lab").await.0, before.0 + 1);
        assert_eq!(records(&db, "lab", "tasks").await.len(), 130);
        let log = call(&d, "history", json!({})).await?;
        assert_eq!(log.as_array().unwrap().len(), (before.0 + 1) as usize);
        assert_eq!(log[0]["action"], "task");
    }
    Ok(())
}

#[tokio::test]
async fn controls_do_not_resubmit_collections_and_cannot_skip_audit() -> Answer<()> {
    let (root, d, db) = fixture().await?;
    legacy(&d, &db, "lab", "blank", 135, None).await?;
    save_header(&d, "lab").await?;
    let reader = open(&root).await?;
    let view = || json!({"view":"search","query":"original lab"});
    let initial = call(&reader, "state", view()).await?;
    let before = records(&db, "lab", "").await;
    for table in ["workspace_records", "workspace_fields"] {
        for op in ["INSERT", "UPDATE", "DELETE"] {
            sqlx::query(&format!("CREATE TRIGGER reject_{table}_{op} BEFORE {op} ON {table} BEGIN SELECT RAISE(ABORT,'unexpected collection write'); END")).execute(&db).await.unwrap();
        }
    }
    call(&d, "pause-all", json!({})).await?;
    assert_eq!(d.tick("lab").await?, "paused");
    call(&d, "budget", json!({"limit":"1234"})).await?;
    let changed = call(&reader, "state", view()).await?;
    assert_eq!(changed["limit"], 1234);
    assert_eq!(changed["paused"], true);
    assert_eq!(changed["tasks"], initial["tasks"]);
    assert_ne!(changed["window"]["token"], initial["window"]["token"]);
    call(&d, "worker-start", json!({"id":"one"})).await?;
    assert_eq!(
        call(&reader, "worker-status", json!({})).await?["worker"],
        "one"
    );
    call(&d, "worker-stop", json!({})).await?;
    assert!(call(&reader, "worker-status", json!({})).await?["worker"].is_null());
    call(&d, "resume", json!({})).await?;
    assert_eq!(d.tick("lab").await?, "idle");
    let last = stored(&db, "lab").await;
    assert!(call(&d, "budget", json!({"limit":"0"})).await.is_err());
    sqlx::query("CREATE TRIGGER reject_control_audit BEFORE INSERT ON audit BEGIN SELECT RAISE(ABORT,'reject'); END").execute(&db).await.unwrap();
    assert!(call(&d, "pause-all", json!({})).await.is_err());
    assert_eq!(stored(&db, "lab").await, last);
    assert_eq!(d.tick("lab").await?, "idle");
    assert_same_rows(&before, &records(&db, "lab", "").await);
    let restored = call(&open(&root).await?, "state", json!({})).await?;
    assert_eq!(restored["limit"], 1234);
    assert_eq!(restored["paused"], false);
    Ok(())
}

#[tokio::test]
async fn competing_normalized_claims_have_one_winner_and_one_audit_row() -> Answer<()> {
    let (root, d, db) = fixture().await?;
    legacy(&d, &db, "lab", "demo", 155, None).await?;
    save_header(&d, "lab").await?;
    let other = open(&root).await?;
    let claim = |agent: &str| json!({"task":"item-10","agent":agent});
    let (left, right) = tokio::join!(
        call(&d, "claim", claim("cpo")),
        call(&other, "claim", claim("cto"))
    );
    assert_ne!(left.is_ok(), right.is_ok());
    let owner = if left.is_ok() { "cpo" } else { "cto" };
    let audit: i64 =
        sqlx::query_scalar("SELECT COUNT(*) FROM audit WHERE slug='lab' AND action='claim'")
            .fetch_one(&db)
            .await
            .unwrap();
    assert_eq!(audit, 1);
    let row = call(&d, "state", json!({"view":"task","record":"item-10"})).await?;
    assert_eq!(row["tasks"][0]["owner"], owner);
    assert!(
        call(
            &d,
            "task",
            json!({"id":"item-10","title":"takeover","owner":"owner"})
        )
        .await
        .is_err()
    );
    assert!(call(&d, "release", claim("owner")).await.is_err());
    call(&other, "release", claim(owner)).await?;
    call(&d, "claim", claim("owner")).await?;
    call(&d, "complete", claim("owner")).await?;
    let after = call(&other, "state", json!({"view":"overview"})).await?;
    assert_eq!(after["window"]["open_tasks"], 154);
    Ok(())
}

#[tokio::test]
async fn general_write_skips_untouched_collections_before_upsert() -> Answer<()> {
    let (_root, d, db) = fixture().await?;
    legacy(&d, &db, "lab", "blank", 135, None).await?;
    save_header(&d, "lab").await?;
    sqlx::query("CREATE TRIGGER reject_resend BEFORE INSERT ON workspace_records
        WHEN NEW.kind IN ('tasks','agents') BEGIN SELECT RAISE(ABORT,'unchanged array resubmitted'); END")
        .execute(&db).await.unwrap();
    add_note(&d, "one", "Keep me").await?;
    let data = call(&d, "state", json!({})).await?;
    assert_eq!(data["tasks"].as_array().unwrap().len(), 135);
    assert_eq!(data["notes"][0]["id"], "one");
    Ok(())
}

#[tokio::test]
async fn restoring_small_backup_clears_the_promoted_layout() -> Answer<()> {
    let (root, d, db) = fixture().await?;
    legacy(&d, &db, "lab", "blank", 126, None).await?;
    let saved = call(&d, "backup", json!({})).await?;
    call(&d, "task", json!({"id":"tail","title":"extra"})).await?;
    add_note(&d, "later", "remove on restore").await?;
    assert!(layout(&db).await.is_some());
    assert!(!fields(&db).await.is_empty());
    call(&d, "restore", json!({"id":saved["id"],"confirm":"lab"})).await?;
    assert!(layout(&db).await.is_none());
    assert!(summary(&db).await.is_empty());
    assert!(fields(&db).await.is_empty());
    assert!(records(&db, "lab", "").await.is_empty());
    drop(d);
    let restored = call(&open(&root).await?, "state", json!({})).await?;
    assert_eq!(restored["tasks"].as_array().unwrap().len(), 126);
    assert_eq!(restored["notes"], json!([]));
    Ok(())
}

#[tokio::test]
async fn summary_is_transactional_and_a_missing_row_never_returns_partial_totals() -> Answer<()> {
    let (root, d, db) = fixture().await?;
    legacy(&d, &db, "lab", "blank", 132, None).await?;
    save_header(&d, "lab").await?;
    let before = summary(&db).await;
    assert_eq!(before.len(), 132);
    sqlx::query(
        "CREATE TRIGGER reject_summary BEFORE UPDATE ON task_summary
       BEGIN SELECT RAISE(ABORT,'summary update'); END",
    )
    .execute(&db)
    .await
    .unwrap();
    call(&d, "task", json!({"id":"item-98","title":"Only the title"})).await?;
    let version = stored(&db, "lab").await;
    let edit = json!({"id":"item-98","title":"Depends","dependencies":"item-5"});
    assert!(call(&d, "task", edit.clone()).await.is_err());
    assert_eq!(version, stored(&db, "lab").await);
    assert_eq!(before, summary(&db).await);
    sqlx::query("DROP TRIGGER reject_summary")
        .execute(&db)
        .await
        .unwrap();
    call(&d, "task", edit).await?;
    assert_eq!(summary(&db).await[98].2, "item-5");
    let overview = call(&d, "state", json!({"view":"overview"})).await?;
    assert_eq!(overview["window"]["blocked"], json!(["item-98"]));
    sqlx::query("DELETE FROM task_summary WHERE slug='lab' AND position=130")
        .execute(&db)
        .await
        .unwrap();
    let reader = open(&root).await?;
    for fields in [
        json!({"view":"overview"}),
        json!({"view":"task","record":"item-1"}),
        json!({"view":"work"}),
    ] {
        assert_eq!(
            call(&reader, "state", fields).await.unwrap_err(),
            "storage or format error"
        );
    }
    Ok(())
}
