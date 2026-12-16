//! Owner state windows. These tests run on every supported OS.
mod history;
mod inbox;
mod ledger_windows;
mod run_windows;
use contracts::{Note, Request, Run, Task};
use engine::{Answer, Desk};
use serde_json::{Value, json};
use std::collections::BTreeSet;

fn request(workspace: &str, action: &str, fields: Value) -> Request {
    Request {
        workspace: workspace.into(),
        action: action.into(),
        args: serde_json::from_value(fields).unwrap(),
    }
}

async fn state(d: &Desk, fields: Value) -> Answer {
    d.call(request("lab", "state", fields)).await
}

fn rows<'a>(page: &'a Value, field: &str) -> &'a [Value] {
    page[field].as_array().unwrap()
}

const TASKS: usize = 2203;

// Load synthetic records before the first projection. Subsequent changes
// always use the real command path so edits advance the SQLite generation.
async fn seed(root: &tempfile::TempDir, populate: impl FnOnce(&mut Value)) {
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
    drop(raw);
    populate(&mut snapshot);
    sqlx::query("UPDATE spaces SET snapshot=? WHERE slug='lab'")
        .bind(snapshot.to_string())
        .execute(&db)
        .await
        .unwrap();
    db.close().await;
}

async fn fixture() -> Answer<(tempfile::TempDir, Desk)> {
    let root = tempfile::tempdir().unwrap();
    let d = Desk::at(root.path().to_owned(), || 1770000000).await?;
    d.call(request("lab", "init", json!({"template":"existing"})))
        .await?;
    d.call(request(
        "lab",
        "grant",
        json!({"id":"dev-1","role":"worker"}),
    ))
    .await?;
    seed(&root, populate_workspace).await;
    Ok((root, d))
}

fn populate_workspace(snapshot: &mut Value) {
    let tasks = (0..TASKS)
        .map(|i| Task {
            id: format!("ticket-{i}"),
            title: match i {
                0 => "BÜRO und ĐIỆN λQZ".into(),
                1 => "literal 5%_done".into(),
                2 => "literal 5XXdone".into(),
                3 => "cross-window".into(),
                4..=52 => format!("shared-boundary {i}"),
                _ if i >= TASKS - 103 => format!("intraNeedleCase {i}"),
                _ => format!("work item {i}"),
            },
            status: if i == 0 { "done" } else { "open" }.into(),
            dependencies: match i {
                75 => "ticket-1",
                76 => "ticket-0",
                _ => "",
            }
            .into(),
            criteria: if i == 53 {
                format!("{}EndOfLongField", "x".repeat(9000))
            } else {
                "synthetic criteria ".repeat(24)
            },
            ..Default::default()
        })
        .collect::<Vec<_>>();
    snapshot["data"]["tasks"] = json!(tasks);
    snapshot["data"]["runs"] = json!(
        (0..103)
            .map(|i| Run {
                id: format!("run-{i}"),
                task: format!("ticket-{}", if i == 81 { 80 } else { i }),
                agent: "dev-1".into(),
                text: match i {
                    0 => "cross-window",
                    1..=2 => "shared-boundary",
                    _ => "draft",
                }
                .into(),
                status: if matches!(i, 75 | 80) {
                    "failed"
                } else {
                    "succeeded"
                }
                .into(),
                decision: if matches!(i, 75 | 80) { "" } else { "approved" }.into(),
                runtime: "demo".into(),
                created: 100 + i,
                ..Default::default()
            })
            .collect::<Vec<_>>()
    );
    snapshot["data"]["notes"] = json!(
        (0..103)
            .map(|i| Note {
                id: format!("observation-{i}"),
                text: match i {
                    0 => "Authorization: Bearer synthetic marker",
                    1 => "cross-window",
                    2..=3 => "shared-boundary",
                    _ => "Routine observation",
                }
                .into(),
                scope: "shared".into(),
                status: "active".into(),
                pinned: i == 102,
                ..Default::default()
            })
            .collect::<Vec<_>>()
    );
    snapshot["data"]["notes"]
        .as_array_mut()
        .unwrap()
        .push(json!(Note {
            id: "retired".into(),
            status: "deleted".into(),
            text: "retired-marker".into(),
            ..Default::default()
        }));
    snapshot["note_versions"] = json!({"observation-0":2,"observation-1":1,"retired":3});
    snapshot["review_dates"] = json!({"observation-0":"2030-01-01","observation-1":"2030-01-02"});
    snapshot["retention"] = json!({"observation-0":{"days":30,"until":1772592000},"observation-1":{"days":30,"until":1772592000}});
}

#[tokio::test]
async fn oversized_overview_parts_are_lossless_and_bound_to_the_initial_snapshot() -> Answer<()> {
    let root = tempfile::tempdir().unwrap();
    let d = Desk::at(root.path().to_owned(), || 100).await?;
    for w in ["lab", "other"] {
        d.call(request(w, "init", json!({"template":"blank"})))
            .await?;
    }
    // Long identifiers are also returned in the blocked-work summary.
    // They must count against each part's byte budget.
    let task_id = |i: usize| format!("blocked-{i}-{}", "x".repeat(9000));
    const COUNT: usize = 1100;
    seed(&root, |snapshot| {
        let rows = (0..COUNT)
            .map(|i| {
                json!(Task {
                    id: task_id(i),
                    title: format!("Blocked item {i}"),
                    status: "open".into(),
                    dependencies: "unresolved".into(),
                    criteria: "x".repeat(8192),
                    ..Default::default()
                })
            })
            .collect();
        snapshot["data"]["tasks"] = Value::Array(rows);
    })
    .await;

    let mut page = state(&d, json!({"view":"overview"})).await?;
    let token = page["window"]["token"].clone();
    let first = page["window"]["more"].clone();
    assert!(first.as_str().is_some_and(|s| !s.is_empty()));
    let mut ids = Vec::new();
    let mut seen = BTreeSet::new();
    loop {
        assert_eq!(page["window"]["scope"], "overview");
        assert_eq!(page["window"]["token"], token);
        assert_eq!(page["window"]["unchanged"], false);
        assert!(serde_json::to_vec(&page).unwrap().len() < 16 * 1024 * 1024);
        assert_eq!(
            page["window"]["blocked"],
            Value::Array(
                rows(&page, "tasks")
                    .iter()
                    .map(|t| t["id"].clone())
                    .collect()
            )
        );
        for task in rows(&page, "tasks") {
            assert_eq!(task["criteria"].as_str().unwrap().len(), 8192);
            ids.push(task["id"].as_str().unwrap().to_owned());
        }
        let Some(next) = page["window"].get("more") else {
            break;
        };
        let part = next.as_str().unwrap().to_owned();
        assert!(
            !part.is_empty() && seen.insert(part.clone()),
            "continuation loop"
        );
        assert!(seen.len() <= COUNT);
        page = state(&d, json!({"view":"overview","known":token,"part":part})).await?;
    }
    assert_eq!(ids, (0..COUNT).map(task_id).collect::<Vec<_>>());
    let poll = state(&d, json!({"view":"overview","known":token})).await?;
    assert_eq!(poll["window"]["unchanged"], true);
    assert!(poll["window"].get("more").is_none());
    let continuation = json!({"view":"overview","known":token,"part":first});
    for invalid in [
        json!({"view":"overview","known":token,"part":first,"query":"blocked"}),
        json!({"view":"work","known":token,"part":first}),
        json!({"view":"overview","known":token,"part":"invalid"}),
    ] {
        assert!(state(&d, invalid).await.is_err());
    }
    assert!(
        d.call(request("other", "state", continuation.clone()))
            .await
            .is_err()
    );
    d.call(request(
        "lab",
        "task",
        json!({"id":task_id(0),"title":"Edited"}),
    ))
    .await?;
    assert!(state(&d, continuation).await.is_err());
    Ok(())
}

#[tokio::test]
async fn secondary_windows_only_return_matches_in_the_requested_collection() -> Answer<()> {
    let root = tempfile::tempdir().unwrap();
    let d = Desk::at(root.path().to_owned(), || 100).await?;
    let steps = json!([{"id":"check","title":"Review","actor":"owner"}]);
    for (action, args) in [
        ("init", json!({"template":"demo"})),
        (
            "handoff",
            json!({"task":"DEMO-1","agent":"cto","text":"Read the brief"}),
        ),
        (
            "flow_create",
            json!({"name":"Check brief","steps":steps.to_string()}),
        ),
        (
            "post_create",
            json!({"title":"Share brief","copy":"Draft","destination":"Manual","evidence":"Synthetic"}),
        ),
    ] {
        d.call(request("lab", action, args)).await?;
    }
    let scopes = [
        ("inbox", "/messages"),
        ("skills", "/skills"),
        ("workflows", "/board/flows"),
        ("outbox", "/board/posts"),
    ];
    let full = state(&d, json!({})).await?;
    for (scope, path) in scopes {
        let page = state(&d, json!({"view":scope,"query":"BrIeF"})).await?;
        assert_eq!(page["window"]["scope"], scope);
        assert_eq!(page["window"]["total"], 1, "{scope}");
        assert_eq!(page.pointer(path), full.pointer(path));
        for (_, other) in scopes {
            if other != path {
                assert!(
                    page.pointer(other).unwrap().as_array().unwrap().is_empty(),
                    "{scope} leaked {other}"
                );
            }
        }
        let empty = state(&d, json!({"view":scope,"query":"no-such-record"})).await?;
        assert_eq!(empty["window"]["total"], 0);
    }
    Ok(())
}

#[tokio::test]
async fn work_pages_cover_every_row_once_and_filter_before_slicing() -> Answer<()> {
    let (_root, d) = fixture().await?;
    let overview = state(&d, json!({"view":"overview"})).await?;
    let window = &overview["window"];
    assert_eq!(window["scope"], "overview");
    assert_eq!(window["open_tasks"], TASKS - 1);
    assert_eq!(window["blocked"], json!(["ticket-75"]));
    // The failed attempt on ticket-80 has a newer successful run.
    assert_eq!(window["failures"], json!(["run-75"]));
    assert_eq!(window["unchanged"], false);
    let token = window["token"].as_str().unwrap();
    assert!(!token.is_empty());
    assert!(rows(&overview, "tasks").len() <= 50);
    assert!(!overview.to_string().contains("synthetic marker"));
    let poll = state(&d, json!({"view":"overview","known":token})).await?;
    assert_eq!(poll["window"]["unchanged"], true);
    assert_eq!(poll["window"]["token"], token);
    let legacy = state(&d, json!({"page_size":"100"})).await?;
    assert_eq!(legacy["page"]["token"], token);
    assert!(legacy.get("window").is_none());
    let mut ids = Vec::new();
    for offset in (0..TASKS).step_by(50) {
        let page = state(
            &d,
            json!({"view":"work","offset":offset.to_string(),"known":token}),
        )
        .await?;
        assert_eq!(page["window"]["total"], TASKS);
        assert_eq!(page["window"]["offset"], offset);
        assert_eq!(page["window"]["scope"], "work");
        assert_eq!(page["window"]["token"], token);
        let tasks = rows(&page, "tasks");
        assert_eq!(tasks.len(), 50.min(TASKS - offset));
        ids.extend(tasks.iter().map(|t| t["id"].as_str().unwrap().to_owned()));
    }
    assert_eq!(
        ids,
        (0..TASKS)
            .map(|i| format!("ticket-{i}"))
            .collect::<Vec<_>>()
    );
    for (offset, start, count) in [
        (1, 1, 50),
        (50, 50, 50),
        (100, 100, 3),
        (103, 100, 3),
        (9000, 100, 3),
    ] {
        let page = state(
            &d,
            json!({"view":"work","query":"nEeDlEc","offset":offset.to_string()}),
        )
        .await?;
        assert_eq!(page["window"]["total"], 103);
        assert_eq!(page["window"]["offset"], start);
        assert_eq!(rows(&page, "tasks").len(), count);
        assert_eq!(
            page["tasks"][0]["id"],
            format!("ticket-{}", TASKS - 103 + start)
        );
    }
    Ok(())
}

#[tokio::test]
async fn search_matches_literal_unicode_substrings_and_never_indexes_unmasked_values() -> Answer<()>
{
    let (_root, d) = fixture().await?;
    for (query, id) in [
        ("büro", 0),
        ("điệ", 0),
        ("λ", 0),
        ("qz", 0),
        ("%_", 1),
        ("endoflongfield", 53),
    ] {
        let page = state(&d, json!({"view":"search","query":query,"offset":"0"})).await?;
        assert_eq!(page["window"]["total"], 1, "query {query}");
        assert_eq!(page["tasks"][0]["id"], format!("ticket-{id}"));
    }
    let page = state(&d, json!({"view":"search","query":"ROSS-wiN"})).await?;
    assert_eq!(page["window"]["total"], 3);
    assert_eq!(page["tasks"][0]["id"], "ticket-3");
    assert_eq!(page["notes"][0]["id"], "observation-1");
    assert_eq!(page["runs"][0]["id"], "run-0");
    // The fifty-item budget is shared across categories.
    let mut matched = BTreeSet::new();
    for (offset, expected) in [("0", 50), ("50", 3)] {
        let page = state(
            &d,
            json!({"view":"search","query":"SHARED-BOUNDARY","offset":offset}),
        )
        .await?;
        assert_eq!(page["window"]["total"], 53);
        let results = ["tasks", "runs", "notes"]
            .into_iter()
            .flat_map(|key| rows(&page, key))
            .collect::<Vec<_>>();
        assert_eq!(results.len(), expected);
        for result in results {
            assert!(matched.insert(result["id"].as_str().unwrap().to_owned()));
        }
    }
    assert_eq!(matched.len(), 53);
    for scope in ["memory", "search"] {
        let none = state(
            &d,
            json!({"view":scope,"query":"synthetic marker","offset":"200"}),
        )
        .await?;
        assert_eq!(none["window"]["total"], 0);
        assert_eq!(none["window"]["offset"], 0);
        assert!(rows(&none, "notes").is_empty());
        assert!(!none.to_string().contains("synthetic marker"));
        let deleted = state(&d, json!({"view":scope,"query":"retired-marker"})).await?;
        assert_eq!(deleted["window"]["total"], 0);
    }
    let full = state(&d, json!({})).await?;
    assert!(full.get("window").is_none());
    assert_eq!(rows(&full, "tasks").len(), TASKS);
    assert_eq!(full["notes"][0]["text"], "[redacted credential]");
    Ok(())
}

#[tokio::test]
async fn detail_windows_select_exact_ids_and_only_their_related_rows() -> Answer<()> {
    let (_root, d) = fixture().await?;
    let overview = state(&d, json!({"view":"overview"})).await?;
    let token = &overview["window"]["token"];
    let task = state(
        &d,
        json!({"view":"task","record":"ticket-80","known":token}),
    )
    .await?;
    assert_eq!(task["window"]["total"], 1);
    assert_eq!(rows(&task, "tasks").len(), 1);
    assert_eq!(task["tasks"][0]["id"], "ticket-80");
    assert_eq!(rows(&task, "runs").len(), 2);
    assert!(rows(&task, "runs").iter().all(|r| r["task"] == "ticket-80"));
    assert!(rows(&task, "notes").is_empty());
    let note = state(
        &d,
        json!({"view":"note","record":"observation-0","known":token}),
    )
    .await?;
    assert_eq!(rows(&note, "notes").len(), 1);
    assert_eq!(note["notes"][0]["text"], "[redacted credential]");
    assert_eq!(note["note_versions"], json!({"observation-0":2}));
    assert_eq!(note["review_dates"], json!({"observation-0":"2030-01-01"}));
    assert_eq!(
        note["retention"],
        json!({"observation-0":{"days":30,"until":1772592000}})
    );
    assert!(rows(&note, "tasks").is_empty());
    assert!(rows(&note, "runs").is_empty());
    for fields in [
        json!({"view":"note","record":"retired"}),
        json!({"view":"note","record":"unknown"}),
        json!({"view":"task","record":"unknown"}),
        json!({"view":"task","record":"ticket-80","offset":"1"}),
        json!({"view":"note","record":"observation-0","query":"text"}),
        json!({"view":"work","record":"ticket-80"}),
    ] {
        assert!(state(&d, fields.clone()).await.is_err(), "{fields}");
    }
    Ok(())
}

#[tokio::test]
async fn activity_and_memory_keep_their_own_order_across_windows() -> Answer<()> {
    let (_root, d) = fixture().await?;
    for (view, field, first) in [
        ("activity", "runs", "run-102"),
        ("memory", "notes", "observation-102"),
    ] {
        let mut ids = BTreeSet::new();
        for offset in [0, 50, 100] {
            let page = state(&d, json!({"view":view,"offset":offset.to_string()})).await?;
            assert_eq!(page["window"]["total"], 103);
            assert_eq!(page["window"]["scope"], view);
            let rows = rows(&page, field);
            assert_eq!(rows.len(), 50.min(103 - offset));
            if offset == 0 {
                assert_eq!(rows[0]["id"], first);
            }
            for row in rows {
                assert!(ids.insert(row["id"].as_str().unwrap().to_owned()));
                if row["id"] == "observation-0" {
                    assert_eq!(row["text"], "[redacted credential]");
                }
            }
        }
        assert_eq!(ids.len(), 103);
    }
    Ok(())
}

#[tokio::test]
async fn owner_windows_reject_foreign_tokens_and_refresh_after_another_writer_commits() -> Answer<()>
{
    let root = tempfile::tempdir().unwrap();
    let d = Desk::at(root.path().to_owned(), || 100).await?;
    for w in ["lab", "other"] {
        d.call(request(w, "init", json!({"template":"existing"})))
            .await?;
        d.call(request(w, "grant", json!({"id":"dev-1","role":"worker"})))
            .await?;
        d.call(request(
            w,
            "task",
            json!({"id":"shared-id","title":format!("marker-{w}")}),
        ))
        .await?;
    }
    let overview = state(&d, json!({"view":"overview"})).await?;
    let token = &overview["window"]["token"];
    for scope in ["overview", "work", "activity", "memory", "search"] {
        let fields = if scope == "overview" {
            json!({"view":scope})
        } else {
            json!({"view":scope,"query":"marker"})
        };
        assert!(
            d.as_member(request("lab", "state", fields), "dev-1")
                .await
                .is_err()
        );
    }
    let foreign = json!({"view":"search","query":"marker","known":token});
    assert!(d.call(request("other", "state", foreign)).await.is_err());
    let other = d
        .call(request(
            "other",
            "state",
            json!({"view":"search","query":"marker"}),
        ))
        .await?;
    assert_eq!(other["tasks"][0]["title"], "marker-other");
    assert!(!other.to_string().contains("marker-lab"));
    let query = |view| json!({"view":view,"known":token,"query":"marker","offset":"0"});
    let before = state(&d, query("work")).await?;
    assert_eq!(before["tasks"][0]["title"], "marker-lab");
    let writer = Desk::at(root.path().to_owned(), || 100).await?;
    writer
        .call(request(
            "lab",
            "task",
            json!({"id":"shared-id","title":"changed title"}),
        ))
        .await?;
    for view in ["work", "search", "memory", "activity"] {
        assert!(state(&d, query(view)).await.is_err(), "stale {view}");
    }
    assert!(
        state(
            &d,
            json!({"view":"task","record":"shared-id","known":token})
        )
        .await
        .is_err()
    );
    let changed = state(&d, json!({"view":"overview","known":token})).await?;
    assert_eq!(changed["window"]["unchanged"], false);
    assert_ne!(changed["window"]["token"], *token);
    let refreshed = state(
        &d,
        json!({"view":"work","known":changed["window"]["token"],"query":"changed"}),
    )
    .await?;
    assert_eq!(refreshed["tasks"][0]["title"], "changed title");
    assert_eq!(
        state(&d, json!({"view":"search","query":"marker"})).await?["window"]["total"],
        0
    );
    for fields in [
        json!({"view":"unknown"}),
        json!({"view":"work","offset":"-1"}),
        json!({"view":"work","offset":"bad"}),
        json!({"view":"work","page_size":"100"}),
        json!({"view":"work","cursor":"other"}),
        json!({"page_size":"100","query":"marker"}),
    ] {
        assert!(state(&d, fields).await.is_err());
    }
    Ok(())
}

// Prime a complete owner page explicitly. Compare every field (including
// totals, event ordering and the generation) against a newly opened reader.
async fn cold_window(root: &tempfile::TempDir, warm: &Desk, fields: Value) -> Answer {
    let cold = Desk::at(root.path().to_owned(), || 1770000000).await?;
    state(warm, json!({"page_size":"100"})).await?;
    let actual = state(&cold, fields.clone()).await?;
    assert_eq!(actual, state(warm, fields.clone()).await?, "{fields}");
    assert!(rows(&actual, "notes").is_empty());
    assert!(!actual.to_string().contains("synthetic marker"));
    Ok(actual)
}

#[tokio::test]
async fn cold_normalized_windows_match_search_projection_across_writer_changes() -> Answer<()> {
    let (root, warm) = fixture().await?;
    warm.call(request("lab", "pause-all", json!({}))).await?;
    let prime = json!({"view":"search","query":"ticket-80"});
    let token = state(&warm, prime.clone()).await?["window"]["token"].clone();
    let overview = cold_window(&root, &warm, json!({"view":"overview"})).await?;
    assert_eq!(overview["paused"], true);
    assert_eq!(overview["window"]["token"], token);
    assert_eq!(overview["window"]["open_tasks"], TASKS - 1);
    // ticket-76 depends on a completed task. The newer run on ticket-80 succeeded.
    assert_eq!(overview["window"]["blocked"], json!(["ticket-75"]));
    assert_eq!(overview["window"]["failures"], json!(["run-75"]));
    assert_eq!(rows(&overview, "tasks").len(), 7);
    let poll = cold_window(&root, &warm, json!({"view":"overview","known":token})).await?;
    assert_eq!(poll["window"]["unchanged"], true);
    assert_eq!(poll["window"]["total"], overview["window"]["total"]);
    assert!(rows(&poll, "tasks").is_empty());

    let detail = json!({"view":"task","record":"ticket-80","known":token});
    let task = cold_window(&root, &warm, detail.clone()).await?;
    assert_eq!(task["window"]["total"], 1);
    assert_eq!(task["runs"][0]["id"], "run-80");
    assert_eq!(task["runs"][1]["id"], "run-81");
    assert!(rows(&task, "agents").iter().any(|a| a["id"] == "owner"));
    let work = |offset: usize| json!({"view":"work","known":token,"offset":offset.to_string()});
    for (offset, start) in [(0, 0), (47, 47), (500, 500), (2200, 2200), (9999, 2200)] {
        let page = cold_window(&root, &warm, work(offset)).await?;
        assert_eq!(page["window"]["offset"], start);
        assert_eq!(page["window"]["total"], TASKS);
        assert_eq!(page["window"]["open_tasks"], TASKS - 1);
        assert_eq!(rows(&page, "tasks").len(), 50.min(TASKS - start));
        assert_eq!(page["tasks"][0]["id"], format!("ticket-{start}"));
        assert!(rows(&page, "runs").is_empty());
    }
    let writer = Desk::at(root.path().to_owned(), || 1770000000).await?;
    for fields in [json!({"view":"overview"}), detail.clone(), work(0)] {
        assert!(
            writer
                .as_member(request("lab", "state", fields), "dev-1")
                .await
                .is_err()
        );
    }
    assert!(
        state(&writer, json!({"view":"task","record":"unknown"}))
            .await
            .is_err()
    );
    for id in ["ticket-1", "ticket-75"] {
        for action in ["claim", "complete"] {
            writer
                .call(request("lab", action, json!({"task":id, "agent":"dev-1"})))
                .await?;
        }
        if id == "ticket-1" {
            // Completing its dependency unblocks ticket-75 without suppressing
            // its failure. Completing ticket-75 itself clears that failure.
            state(&warm, prime.clone()).await?;
            let unblocked = cold_window(&root, &warm, json!({"view":"overview"})).await?;
            assert_eq!(unblocked["window"]["blocked"], json!([]));
            assert_eq!(unblocked["window"]["failures"], json!(["run-75"]));
        }
    }
    writer
        .call(request(
            "lab",
            "task",
            json!({"id":"tail","title":"New task"}),
        ))
        .await?;
    for fields in [detail, work(9999)] {
        assert_eq!(state(&writer, fields).await.unwrap_err(), "stale version");
    }
    let fresh = state(&warm, prime).await?["window"]["token"].clone();
    assert_ne!(fresh, token);
    let updated = cold_window(&root, &warm, json!({"view":"overview","known":token})).await?;
    assert_eq!(updated["window"]["token"], fresh);
    assert_eq!(updated["window"]["unchanged"], false);
    assert_eq!(updated["window"]["open_tasks"], TASKS - 2);
    assert_eq!(updated["window"]["blocked"], json!([]));
    assert_eq!(updated["window"]["failures"], json!([]));
    let tail = cold_window(
        &root,
        &warm,
        json!({"view":"work","known":fresh,"offset":"9999"}),
    )
    .await?;
    assert_eq!(tail["window"]["total"], TASKS + 1);
    assert_eq!(tail["tasks"][3]["id"], "tail");
    Ok(())
}
