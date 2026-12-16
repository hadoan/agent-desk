//! Search from a resident reader across real writes by a second local client.
use contracts::{Message, Note, Request};
use engine::{Answer, Desk};
use serde_json::{Value, json};
use tempfile::TempDir;

fn request(action: &str, args: Value) -> Request {
    Request {
        workspace: "lab".into(),
        action: action.into(),
        args: serde_json::from_value(args).unwrap(),
    }
}

async fn open(root: &TempDir) -> Answer<Desk> {
    Desk::at(root.path().to_owned(), || 1770000000).await
}

fn search(query: &str) -> Value {
    json!({"view":"search","query":query})
}

fn review(run: &Value, decision: &str) -> Request {
    request(
        "decide",
        json!({"id":run["id"],"fingerprint":run["fingerprint"],"decision":decision}),
    )
}

struct Fixture {
    writer: Desk,
    indexed: Desk,
    retained: Desk,
    root: TempDir,
}

impl Fixture {
    async fn new() -> Answer<Self> {
        let root = tempfile::tempdir().unwrap();
        let writer = open(&root).await?;
        writer
            .call(request("init", json!({"template":"demo"})))
            .await?;
        // Simulate legacy notes before indexing. Keep enough messages for
        // normalized storage and a full page of hits ahead of matching runs.
        let db = sqlx::SqlitePool::connect_with(
            sqlx::sqlite::SqliteConnectOptions::new().filename(root.path().join("desk.sqlite")),
        )
        .await
        .unwrap();
        let raw: String = sqlx::query_scalar("SELECT snapshot FROM spaces WHERE slug='lab'")
            .fetch_one(&db)
            .await
            .unwrap();
        let mut snapshot: Value = serde_json::from_str(&raw).unwrap();
        snapshot["data"]["messages"] = json!(
            (0..130)
                .map(|i| Message {
                    id: format!("archive-{i}"),
                    task: format!("legacy-{i}"),
                    text: if i < 50 { "Straße" } else { "old message" }.into(),
                    ..Default::default()
                })
                .collect::<Vec<_>>()
        );
        snapshot["data"]["notes"] = json!([
            Note {
                id: "masked".into(),
                status: "active".into(),
                scope: "shared".into(),
                text: "Authorization: Bearer synthetic-marker".into(),
                ..Default::default()
            },
            Note {
                id: "Authorization: Bearer synthetic-id".into(),
                status: "active".into(),
                text: "hidden-by-id".into(),
                ..Default::default()
            },
            Note {
                id: "deleted".into(),
                status: "deleted".into(),
                text: "retired-evidence".into(),
                ..Default::default()
            }
        ]);
        sqlx::query("UPDATE spaces SET snapshot=? WHERE slug='lab'")
            .bind(snapshot.to_string())
            .execute(&db)
            .await
            .unwrap();
        writer
            .call(request(
                "agent",
                json!({
                    "id":"judge","name":"Human","kind":"human","status":"active","manager":"owner"
                }),
            ))
            .await?;
        writer
            .call(request("grant", json!({"id":"judge","role":"reviewer"})))
            .await?;
        let normalized: bool =
            sqlx::query_scalar("SELECT EXISTS(SELECT 1 FROM workspace_layout WHERE slug='lab')")
                .fetch_one(&db)
                .await
                .unwrap();
        assert!(normalized);
        db.close().await;
        let indexed = open(&root).await?;
        let retained = open(&root).await?;
        retained
            .call(request("state", json!({"page_size":"100"})))
            .await?;
        let f = Self {
            writer,
            indexed,
            retained,
            root,
        };
        assert_eq!(f.compare(search("STRASSE")).await?["window"]["total"], 50);
        Ok(f)
    }

    // The oracle is a fresh complete projection, bypassing narrow SQL reads.
    // Exercise both the scoped index and a previously warmed full projection.
    async fn compare(&self, fields: Value) -> Answer {
        let full = open(&self.root).await?;
        full.call(request("state", json!({"page_size":"100"})))
            .await?;
        let expected = full.call(request("state", fields.clone())).await?;
        for reader in [&self.indexed, &self.retained, &open(&self.root).await?] {
            assert_eq!(
                reader.call(request("state", fields.clone())).await?,
                expected,
                "{fields}"
            );
        }
        let rendered = expected.to_string();
        for hidden in [
            "synthetic-marker",
            "synthetic-id",
            "hidden-by-id",
            "retired-evidence",
        ] {
            assert!(!rendered.contains(hidden));
        }
        Ok(expected)
    }

    async fn start(&self, key: &str) -> Answer {
        let started = self
            .writer
            .call(request(
                "start",
                json!({"agent":"cpo","task":"DEMO-1","runtime":"demo","key":key}),
            ))
            .await?;
        Ok(started["id"].clone())
    }
}

#[tokio::test]
async fn new_run_and_review_refresh_the_index_and_keep_attempt_evidence() -> Answer<()> {
    let f = Fixture::new().await?;
    let id = f.start("first").await?;
    let queued = f.compare(search("queued")).await?;
    assert_eq!(queued["runs"][0]["id"], id);
    assert_eq!(queued["used"], 1);
    assert_eq!(queued["attempts"], json!([]));
    f.writer.tick("lab").await?;
    let stale = json!({"view":"search","query":"queued","known":queued["window"]["token"]});
    assert_eq!(
        f.indexed.call(request("state", stale)).await.unwrap_err(),
        "stale version"
    );
    let pending = f.compare(search("pending")).await?;
    let draft = &pending["runs"][0];
    assert_eq!(draft["id"], id);
    assert_eq!(draft["status"], "succeeded");
    assert_eq!(draft["decision"], "pending");
    assert_eq!(pending["attempts"][0]["run"], id);
    assert_eq!(pending["attempts"][0]["number"], 1);
    assert_eq!(f.compare(search("queued")).await?["runs"], json!([]));
    let old = json!({"view":"run","record":id,"known":pending["window"]["token"]});
    let before = f.compare(old.clone()).await?;
    assert_eq!(before["skillBindings"][id.as_str().unwrap()], "brief");
    assert_eq!(
        before["skills"][0]["digest"],
        pending["attempts"][0]["skill_digest"]
    );
    assert!(
        f.indexed
            .as_member(request("state", search("pending")), "judge")
            .await
            .is_err()
    );
    f.writer
        .as_member(review(draft, "approved"), "judge")
        .await?;
    assert_eq!(
        f.indexed.call(request("state", old)).await.unwrap_err(),
        "stale version"
    );
    let approved = f.compare(search("approved")).await?;
    let mut expected = draft.clone();
    expected["decision"] = json!("approved");
    assert_eq!(approved["runs"], json!([expected]));
    assert_eq!(approved["attempts"], pending["attempts"]);
    let detail = f
        .compare(json!({"view":"run","record":id,"known":approved["window"]["token"]}))
        .await?;
    assert_eq!(detail["attempts"], before["attempts"]);
    assert_eq!(detail["skills"], before["skills"]);
    assert_eq!(detail["runs"], approved["runs"]);
    for fields in [
        search("pending"),
        json!({"view":"inbox"}),
        json!({"view":"dashboard"}),
    ] {
        assert_eq!(f.compare(fields).await?["runs"], json!([]));
    }
    Ok(())
}

#[tokio::test]
async fn coalesced_edits_and_decisions_shift_only_page_visible_evidence() -> Answer<()> {
    let f = Fixture::new().await?;
    let mut ids = Vec::new();
    for (key, decision) in [("older", "changes"), ("newer", "rejected")] {
        let id = f.start(key).await?;
        f.writer.tick("lab").await?;
        let lookup = || request("state", json!({"view":"run","record":id}));
        let old = f.writer.call(lookup()).await?;
        f.writer
            .call(request(
                "edit",
                json!({
                    "id":id,"destination":"review desk","text":format!("Straße ĐIỆN {key} 5%_done")
                }),
            ))
            .await?;
        assert!(
            f.writer
                .call(review(&old["runs"][0], "approved"))
                .await
                .is_err()
        );
        let edited = f.writer.call(lookup()).await?;
        f.writer.call(review(&edited["runs"][0], decision)).await?;
        ids.push(id);
    }
    // The readers have missed both run appends and every intervening revision.
    let page = f.compare(search("STRASSE")).await?;
    assert_eq!(page["window"]["total"], 52);
    assert_eq!(page["messages"].as_array().unwrap().len(), 50);
    assert_eq!(page["attempts"], json!([]));
    let tail = f
        .compare(json!({"view":"search","query":"STRASSE","offset":"50"}))
        .await?;
    assert_eq!(tail["runs"][0]["id"], ids[1]);
    assert_eq!(tail["runs"][1]["id"], ids[0]);
    assert_eq!(tail["runs"][0]["decision"], "rejected");
    assert_eq!(tail["runs"][1]["decision"], "changes");
    assert_eq!(tail["attempts"][0]["run"], ids[0]);
    assert_eq!(tail["attempts"][1]["run"], ids[1]);
    for term in ["điện", "5%_done"] {
        assert_eq!(f.compare(search(term)).await?["runs"], tail["runs"]);
    }
    f.writer
        .call(request(
            "edit",
            json!({"id":ids[0],"destination":"review desk","text":"Revised answer"}),
        ))
        .await?;
    let revised = f.compare(search("STRASSE")).await?;
    assert_eq!(revised["window"]["total"], 51);
    let one = f.compare(search("điện")).await?;
    assert_eq!(one["runs"], json!([tail["runs"][0]]));
    assert_eq!(one["attempts"], json!([tail["attempts"][1]]));
    assert_eq!(f.compare(search("pending")).await?["runs"][0]["id"], ids[0]);
    Ok(())
}

#[tokio::test]
async fn visibility_changes_between_run_writes_cannot_resurrect_removed_content() -> Answer<()> {
    let f = Fixture::new().await?;
    f.writer
        .call(request(
            "note",
            json!({"id":"personal","text":"private-evidence","scope":"private","status":"active"}),
        ))
        .await?;
    let owner = f.compare(search("private-evidence")).await?;
    assert_eq!(owner["notes"][0]["id"], "personal");
    let id = f.start("personal").await?;
    f.writer
        .call(request(
            "note-remove",
            json!({"id":"personal","version":"1","confirm":"personal"}),
        ))
        .await?;
    f.writer.tick("lab").await?;
    let pending = f
        .writer
        .call(request("state", json!({"view":"run","record":id})))
        .await?;
    f.writer
        .call(review(&pending["runs"][0], "approved"))
        .await?;
    for term in [
        "private-evidence",
        "synthetic-marker",
        "hidden-by-id",
        "retired-evidence",
    ] {
        assert_eq!(f.compare(search(term)).await?["window"]["total"], 0);
    }
    let visible = f.compare(search("[redacted credential]")).await?;
    assert_eq!(visible["window"]["total"], 1);
    assert_eq!(visible["notes"][0]["id"], "masked");
    let approved = f.compare(search("approved")).await?;
    assert_eq!(approved["runs"][0]["id"], id);
    let mut other = request("init", json!({"template":"blank"}));
    other.workspace = "other".into();
    f.writer.call(other).await?;
    let mut foreign = request(
        "state",
        json!({"view":"search","query":"approved","known":approved["window"]["token"]}),
    );
    foreign.workspace = "other".into();
    assert_eq!(
        f.indexed.call(foreign.clone()).await.unwrap_err(),
        "stale version"
    );
    foreign.args.remove("known");
    assert_eq!(f.indexed.call(foreign).await?["window"]["total"], 0);
    assert_eq!(f.compare(search("approved")).await?, approved);
    Ok(())
}

#[tokio::test]
async fn mixed_appends_keep_links_until_a_restore_removes_the_new_rows() -> Answer<()> {
    let f = Fixture::new().await?;
    let backup = f.writer.call(request("backup", json!({}))).await?;
    f.writer
        .call(request(
            "task",
            json!({"id":"relayprobe","title":"Draft estimates"}),
        ))
        .await?;
    f.writer
        .call(request(
            "handoff",
            json!({"agent":"cpo","task":"relayprobe","text":"Check totals"}),
        ))
        .await?;
    let started = f
        .writer
        .call(request(
            "start",
            json!({"agent":"cpo","task":"relayprobe","key":"relay"}),
        ))
        .await?;
    f.writer.tick("lab").await?;
    let pending = f
        .writer
        .call(request("state", search("relayprobe")))
        .await?;
    f.writer
        .call(review(&pending["runs"][0], "approved"))
        .await?;
    f.writer
        .call(request("ack", json!({"id":pending["messages"][0]["id"]})))
        .await?;

    // A dashboard poll can observe the new generation before the active query.
    let dashboard = f.compare(json!({"view":"dashboard"})).await?;
    assert_eq!(dashboard["window"]["unread"], 130);
    let page = f.compare(search("relayprobe")).await?;
    assert_eq!(page["window"]["total"], 3);
    assert_eq!(page["tasks"][0]["owner"], "cpo");
    assert_eq!(page["messages"][0]["ack"], true);
    assert_eq!(page["runs"][0]["decision"], "approved");
    assert_eq!(page["attempts"][0]["run"], started["id"]);
    assert_eq!(f.compare(search("relayprobe")).await?, page);

    f.writer
        .call(request(
            "restore",
            json!({"id":backup["id"],"confirm":"lab"}),
        ))
        .await?;
    let after = f.compare(search("relayprobe")).await?;
    assert_eq!(after["window"]["total"], 0);
    assert_eq!(after["attempts"], json!([]));
    assert_eq!(after["paused"], true);
    let stale = json!({"view":"run","record":started["id"],"known":page["window"]["token"]});
    assert_eq!(
        f.indexed.call(request("state", stale)).await.unwrap_err(),
        "stale version"
    );
    Ok(())
}
