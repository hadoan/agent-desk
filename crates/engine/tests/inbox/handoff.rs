use super::*;
use contracts::Agent;

async fn open(root: &tempfile::TempDir) -> Answer<Desk> {
    Desk::at(root.path().to_owned(), || 1770000000).await
}

fn search(term: &str, offset: usize) -> Value {
    json!({"view":"search","query":term,"offset":offset.to_string()})
}

fn transfer(task: &str, agent: &str, text: &str) -> Request {
    request(
        "lab",
        "handoff",
        json!({
            "task":task,"agent":agent,"text":text,"due":"nächster Montag"
        }),
    )
}

struct Fixture {
    root: tempfile::TempDir,
    writer: Desk,
    indexed: Desk,
    retained: Desk,
}

impl Fixture {
    async fn new(count: usize) -> Answer<Self> {
        let root = tempfile::tempdir().unwrap();
        let writer = open(&root).await?;
        writer
            .call(request("lab", "init", json!({"template":"demo"})))
            .await?;
        seed(&root, |snapshot| {
            populate(snapshot);
            let data = &mut snapshot["data"];
            let agents = data["agents"].as_array_mut().unwrap();
            for id in ["sender", "recipient", "offline"] {
                agents.push(json!(Agent {
                    id: id.into(),
                    kind: "agent".into(),
                    status: if id == "offline" {
                        "inactive"
                    } else {
                        "active"
                    }
                    .into(),
                    ..Default::default()
                }));
            }
            // Stay in normalized storage even when the first message has yet to arrive.
            data["tasks"]
                .as_array_mut()
                .unwrap()
                .extend((0..130).map(|i| {
                    json!(Task {
                        id: format!("ticket-{i}"),
                        title: format!("Synthetic ticket {i}"),
                        owner: if i == 0 { "sender" } else { "" }.into(),
                        status: "open".into(),
                        ..Default::default()
                    })
                }));
            data["messages"] = json!(
                (0..count)
                    .map(|i| Message {
                        id: format!("old-{i}"),
                        task: format!("ticket-{}", 1 + i / 12),
                        text: format!("Straße {i}"),
                        ack: i == 0,
                        ..Default::default()
                    })
                    .collect::<Vec<_>>()
            );
            let runs = data["runs"].as_array_mut().unwrap();
            runs.iter_mut().find(|r| r["id"] == "draft").unwrap()["text"] = json!("Straße");
            data["notes"] = json!([Note {
                id: "masked".into(),
                status: "active".into(),
                text: "Authorization: Bearer fixture-mask".into(),
                ..Default::default()
            }]);
            snapshot["bindings"]["draft"] = json!("brief");
        })
        .await;
        writer.call(request("lab", "pause-all", json!({}))).await?;
        let db = sqlx::SqlitePool::connect_with(
            sqlx::sqlite::SqliteConnectOptions::new()
                .filename(root.path().join("desk.sqlite"))
                .read_only(true),
        )
        .await
        .unwrap();
        let safe: bool =
            sqlx::query_scalar("SELECT task_safe FROM workspace_layout WHERE slug='lab'")
                .fetch_one(&db)
                .await
                .unwrap();
        db.close().await;
        assert!(safe);
        let indexed = open(&root).await?;
        let retained = open(&root).await?;
        state(&retained, json!({"page_size":"100"})).await?;
        let fixture = Self {
            root,
            writer,
            indexed,
            retained,
        };
        let before = fixture.compare(search("sender", 0)).await?;
        assert_eq!(ids(&before, "tasks"), ["ticket-0"]);
        Ok(fixture)
    }

    // Prime the reference from a complete snapshot at this exact revision.
    // The retained full projection must also update indexes for later collections.
    async fn compare(&self, fields: Value) -> Answer {
        let full = open(&self.root).await?;
        state(&full, json!({"page_size":"100"})).await?;
        let expected = state(&full, fields.clone()).await?;
        let cold = open(&self.root).await?;
        for reader in [&self.indexed, &self.retained, &cold] {
            assert_eq!(state(reader, fields.clone()).await?, expected, "{fields}");
        }
        Ok(expected)
    }

    // Appended messages precede notes, skills and review links in storage.
    // Verify every page boundary, including the last page of shifted links.
    async fn compare_pages(&self) -> Answer<()> {
        let fresh = open(&self.root).await?;
        let mut fields = json!({"page_size":"100"});
        loop {
            let expected = state(&fresh, fields.clone()).await?;
            assert_eq!(state(&self.retained, fields.clone()).await?, expected);
            let Some(cursor) = expected["page"]["next"].as_str() else {
                return Ok(());
            };
            fields["cursor"] = json!(cursor);
        }
    }
}

#[tokio::test]
async fn first_handoff_moves_ownership_and_adds_one_searchable_message() -> Answer<()> {
    let f = Fixture::new(0).await?;
    let before = state(&f.indexed, search("recipient", 0)).await?;
    assert!(rows(&before, "messages").is_empty());
    f.writer
        .call(transfer("ticket-0", "recipient", "Straße ΛΟΣ ĐIỆN 5%_done"))
        .await?;
    let stale = json!({"view":"search","query":"recipient","known":before["window"]["token"]});
    assert_eq!(state(&f.indexed, stale).await.unwrap_err(), "stale version");
    let after = f.compare(search("recipient", 0)).await?;
    assert_eq!(ids(&after, "tasks"), ["ticket-0"]);
    assert_eq!(after["tasks"][0]["owner"], "recipient");
    assert_eq!(after["tasks"][0]["status"], "claimed");
    assert_eq!(rows(&after, "messages").len(), 1);
    let m = &after["messages"][0];
    assert_eq!(m["agent"], "recipient");
    assert_eq!(m["task"], "ticket-0");
    assert_eq!(m["ack"], false);
    assert!(rows(&f.compare(search("sender", 0)).await?, "tasks").is_empty());
    for term in ["STRASSE", "λος", "λοσ", "điện", "5%_done", "NÄCHSTER"] {
        let hit = f.compare(search(term, 0)).await?;
        assert_eq!(hit["messages"], after["messages"], "{term}");
    }
    assert_eq!(f.compare(search("5XXdone", 0)).await?["window"]["total"], 0);
    let dashboard = f.compare(json!({"view":"dashboard_alerts"})).await?;
    assert_eq!(dashboard["window"]["unread_ids"], json!([m["id"]]));
    assert_eq!(dashboard["messages"], after["messages"]);
    f.compare_pages().await
}

#[tokio::test]
async fn coalesced_handoffs_move_the_archive_boundary_and_keep_run_evidence() -> Answer<()> {
    let f = Fixture::new(50).await?;
    let old = f.compare(search("strasse", 0)).await?;
    assert_eq!(old["messages"][49]["id"], "old-0");
    f.writer
        .call(transfer("ticket-0", "recipient", "Straße first-transfer"))
        .await?;
    let first = f.compare(search("strasse", 0)).await?;
    assert_eq!(first["window"]["total"], 52);
    assert_eq!(first["messages"][49]["text"], "Straße first-transfer");
    assert!(rows(&first, "attempts").is_empty());
    let second = f.compare(search("strasse", 50)).await?;
    assert_eq!(ids(&second, "messages"), ["old-0"]);
    assert_eq!(ids(&second, "runs"), ["draft"]);
    assert_eq!(rows(&second, "attempts").len(), 1);
    assert_eq!(second["attempts"][0]["number"], 2);
    assert_eq!(second["transmissions"]["draft"]["fingerprint"], "draft");

    // Acknowledge one newly appended message before either retained reader
    // sees it. Interleave a task append, edit and a second ownership transfer.
    f.writer
        .call(request(
            "lab",
            "task",
            json!({"id":"tail","title":"obsolete-marker"}),
        ))
        .await?;
    f.writer
        .call(transfer("tail", "sender", "Straße instant-archive"))
        .await?;
    let new_id = state(&f.writer, search("instant-archive", 0)).await?["messages"][0]["id"].clone();
    f.writer
        .call(request("lab", "ack", json!({"id":new_id})))
        .await?;
    f.writer
        .call(request(
            "lab",
            "task",
            json!({"id":"tail","owner":"sender","title":"final-marker"}),
        ))
        .await?;
    f.writer
        .call(transfer("ticket-0", "sender", "Straße second-transfer"))
        .await?;
    f.writer
        .call(request("lab", "ack", json!({"id":"old-1"})))
        .await?;
    let final_page = f.compare(search("strasse", 50)).await?;
    assert_eq!(final_page["window"]["total"], 54);
    assert_eq!(
        ids(&final_page, "messages"),
        ["old-0", "old-1", new_id.as_str().unwrap()]
    );
    assert!(
        rows(&final_page, "messages")
            .iter()
            .all(|m| m["ack"] == true)
    );
    for field in ["runs", "attempts", "transmissions"] {
        assert_eq!(final_page[field], second[field]);
    }
    let owner = f.compare(search("sender", 0)).await?;
    assert_eq!(ids(&owner, "tasks"), ["ticket-0", "tail"]);
    assert_eq!(owner["tasks"][1]["title"], "final-marker");
    assert_eq!(owner["messages"][0]["text"], "Straße first-transfer");
    assert_eq!(owner["messages"][0]["sender"], "sender");
    assert_eq!(owner["messages"][1]["text"], "Straße second-transfer");
    assert_eq!(owner["messages"][1]["agent"], "sender");
    assert_eq!(owner["messages"][2]["id"], new_id);
    let handoffs = f.compare(json!({"view":"handoffs","offset":"48"})).await?;
    assert_eq!(handoffs["messages"][0]["text"], "Straße first-transfer");
    assert_eq!(handoffs["messages"][1]["text"], "Straße second-transfer");
    assert_eq!(handoffs["messages"][2]["id"], "old-0");
    let alerts = f.compare(json!({"view":"dashboard_alerts"})).await?;
    assert_eq!(alerts["window"]["unread"], 50);
    for term in ["obsolete-marker", "fixture-mask"] {
        assert_eq!(f.compare(search(term, 0)).await?["window"]["total"], 0);
    }
    assert_eq!(
        ids(&f.compare(search("redacted credential", 0)).await?, "notes"),
        ["masked"]
    );
    let draft = f.compare(json!({"view":"run","record":"draft"})).await?;
    assert_eq!(rows(&draft, "attempts").len(), 2);
    assert_eq!(draft["skillBindings"]["draft"], "brief");
    assert_eq!(draft["runs"][0]["decision"], "pending");
    f.compare_pages().await
}

#[tokio::test]
async fn rejected_handoffs_preserve_the_search_generation_and_assignment() -> Answer<()> {
    let f = Fixture::new(12).await?;
    let before = f.compare(search("sender", 0)).await?;
    for (task, agent, error) in [
        ("ticket-0", "offline", "inactive or unknown member"),
        ("missing", "recipient", "unknown task"),
        ("finished", "recipient", "handoff blocked"),
        // The twelve-message ceiling includes the acknowledged row.
        ("ticket-1", "recipient", "handoff blocked"),
    ] {
        assert_eq!(
            f.writer
                .call(transfer(task, agent, "blocked-marker"))
                .await
                .unwrap_err(),
            error
        );
    }
    assert_eq!(f.compare(search("sender", 0)).await?, before);
    assert_eq!(
        f.compare(search("blocked-marker", 0)).await?["window"]["total"],
        0
    );
    Ok(())
}
