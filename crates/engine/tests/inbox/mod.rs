mod handoff;
mod search;

use super::*;
use contracts::Message;

// Fifty-eight unread messages interleaved with more than nine archive pages.
const COUNT: usize = 521;

fn messages(acknowledged: impl Fn(usize) -> bool) -> Value {
    json!(
        (0..COUNT)
            .map(|i| Message {
                id: format!("m-{i}"),
                text: format!("{} number {i}.", if i % 2 == 0 { "Büro" } else { "Office" }),
                ack: acknowledged(i),
                ..Default::default()
            })
            .collect::<Vec<_>>()
    )
}

fn populate(snapshot: &mut Value) {
    let data = &mut snapshot["data"];
    data["messages"] = messages(|i| i % 9 != 0);
    data["tasks"].as_array_mut().unwrap().push(json!(Task {
        id: "finished".into(),
        status: "done".into(),
        ..Default::default()
    }));
    // A retried pending failure still needs review. Other failures only
    // appear if they are the latest run for an unfinished task.
    let mut runs = vec![];
    let mut attempts = vec![];
    for (id, task, status, decision) in [
        ("pending", "retry", "failed", "pending"),
        ("hidden", "retry", "succeeded", "approved"),
        ("done", "finished", "failed", ""),
        ("earlier", "repeat", "failed", ""),
        ("draft", "DEMO-1", "succeeded", "pending"),
        ("manual", "other", "manual", ""),
        ("latest", "repeat", "failed", ""),
    ] {
        runs.push(Run {
            id: id.into(),
            task: task.into(),
            status: status.into(),
            decision: decision.into(),
            agent: "cto".into(),
            runtime: "demo".into(),
            text: if id == "draft" || id == "hidden" {
                "Büro"
            } else {
                ""
            }
            .into(),
            fingerprint: format!("proof-{id}"),
            attempt: 2,
            ..Default::default()
        });
        for number in [1, 2] {
            attempts.push(json!({
                "run":id,"number":number,"started":number,"ended":number+1,
                "outcome":if status == "manual" { "handoff" } else { status },
                "runtime":"demo","skill_digest":"pinned","tokens":31,"cost":"12"
            }));
        }
        snapshot["transmissions"][id] = json!({
            "scheduled":false,"fingerprint":id,"provider":"ollama","model":"offline",
            "destination":"local fixture","at":100,"outcome":"succeeded","received_bytes":81
        });
    }
    snapshot["data"]["runs"] = json!(runs);
    snapshot["attempts"] = json!(attempts);
}

async fn inbox_fixture() -> Answer<(tempfile::TempDir, Desk)> {
    let root = tempfile::tempdir().unwrap();
    let warm = Desk::at(root.path().to_owned(), || 1770000000).await?;
    warm.call(request("lab", "init", json!({"template":"demo"})))
        .await?;
    for gate in [true, false] {
        let steps = json!([{"id":"check","title":"Review","actor":"owner","gate":gate}]);
        warm.call(request(
            "lab",
            "flow_create",
            json!({
                "name":format!("Büro gate {gate}"),"steps":steps.to_string()
            }),
        ))
        .await?;
        let post = warm
            .call(request(
                "lab",
                "post_create",
                json!({
                    "title":format!("Büro draft {gate}"),"copy":"Draft",
                    "destination":"Manual","evidence":"Synthetic"
                }),
            ))
            .await?;
        if gate {
            warm.call(request(
                "lab",
                "post_confirm",
                json!({"id":post["id"],"live":"Owner checked"}),
            ))
            .await?;
        }
    }
    seed(&root, populate).await;
    warm.call(request("lab", "pause-all", json!({}))).await?;
    Ok((root, warm))
}

fn ids<'a>(page: &'a Value, field: &str) -> Vec<&'a str> {
    rows(page, field)
        .iter()
        .map(|row| row["id"].as_str().unwrap())
        .collect()
}

const DASHBOARDS: [&str; 2] = ["dashboard", "dashboard_alerts"];

// Derive the entire expected reply from the original owner view, including
// event order, badge inputs, failures, deadlines and the pinned generation.
fn compact(mut overview: Value, scope: &str) -> Value {
    let unread = ids(&overview, "messages");
    let count = unread.len();
    let alert_ids = (scope == "dashboard_alerts").then(|| json!(unread));
    overview["messages"].as_array_mut().unwrap().truncate(1);
    let meta = &mut overview["window"];
    meta["scope"] = json!(scope);
    meta["unread"] = json!(count);
    meta["total"] = json!(meta["total"].as_u64().unwrap() - count.saturating_sub(1) as u64);
    if let Some(ids) = alert_ids {
        meta["unread_ids"] = ids;
    }
    overview
}

#[tokio::test]
async fn compact_dashboards_keep_decisions_events_and_scoped_alert_ids() -> Answer<()> {
    let (root, warm) = inbox_fixture().await?;
    let overview = cold_window(&root, &warm, json!({"view":"overview"})).await?;
    let token = &overview["window"]["token"];
    assert_eq!(rows(&overview, "messages").len(), 58);
    assert_eq!(
        ids(&overview, "runs"),
        ["pending", "draft", "manual", "latest"]
    );
    assert_eq!(overview["window"]["failures"], json!(["latest"]));
    assert_eq!(rows(&overview["board"], "posts").len(), 1);
    assert_eq!(rows(&overview["board"], "flows").len(), 1);
    assert!(!rows(&overview, "events").is_empty());
    for view in DASHBOARDS {
        let current = cold_window(&root, &warm, json!({"view":view})).await?;
        assert_eq!(current, compact(overview.clone(), view));
        let poll = cold_window(&root, &warm, json!({"view":view,"known":token})).await?;
        assert_eq!(poll["window"]["unchanged"], true);
        assert_eq!(poll["window"]["unread"], 58);
        assert!(poll["window"].get("unread_ids").is_none());
        assert_eq!(poll["events"], current["events"]);
        assert!(rows(&poll, "messages").is_empty());
        for invalid in [
            json!({"view":view,"offset":"0"}),
            json!({"view":view,"record":"draft"}),
            json!({"view":view,"query":""}),
            json!({"view":view,"known":token,"part":"invalid"}),
        ] {
            assert!(state(&warm, invalid).await.is_err());
        }
    }

    // Neither a compact projection nor a retained search index can substitute
    // for the original overview or a detail that needs complete evidence.
    let reader = Desk::at(root.path().to_owned(), || 1770000000).await?;
    for fields in [
        json!({"view":"dashboard"}),
        json!({"view":"dashboard_alerts"}),
        json!({"view":"overview"}),
        json!({"view":"dashboard"}),
        json!({"view":"handoffs","offset":"57","known":token}),
        json!({"view":"search","query":"Büro number 520."}),
        json!({"view":"dashboard_alerts"}),
        json!({"view":"run","record":"draft","known":token}),
        json!({"view":"inbox"}),
        json!({"view":"dashboard"}),
    ] {
        assert_eq!(
            state(&reader, fields.clone()).await?,
            state(&warm, fields.clone()).await?,
            "{fields}"
        );
    }
    Ok(())
}

#[tokio::test]
async fn dashboard_refresh_tracks_replacement_and_last_acknowledgement() -> Answer<()> {
    let root = tempfile::tempdir().unwrap();
    let writer = Desk::at(root.path().to_owned(), || 1770000000).await?;
    writer
        .call(request("lab", "init", json!({"template":"demo"})))
        .await?;
    seed(&root, |snapshot| {
        snapshot["data"]["messages"] = messages(|i| i < COUNT - 2);
    })
    .await;
    writer.call(request("lab", "pause-all", json!({}))).await?;
    let reader = Desk::at(root.path().to_owned(), || 1770000000).await?;
    let mut previous = state(&reader, json!({"view":"dashboard_alerts"})).await?;
    assert_eq!(previous["window"]["unread_ids"], json!(["m-519", "m-520"]));
    for (index, remaining) in [(1, 2), (0, 1), (0, 0)] {
        let id = &previous["window"]["unread_ids"][index];
        writer.call(request("lab", "ack", json!({"id":id}))).await?;
        if remaining == 2 {
            // Same count and same first message, but a new notification is due.
            writer
                .call(request(
                    "lab",
                    "handoff",
                    json!({
                        "task":"DEMO-1","agent":"cto","text":"New handoff"
                    }),
                ))
                .await?;
        }
        let overview = cold_window(&root, &writer, json!({"view":"overview"})).await?;
        assert_eq!(rows(&overview, "messages").len(), remaining);
        assert!(!rows(&overview, "messages").iter().any(|m| m["id"] == *id));
        if remaining == 2 {
            assert_eq!(overview["messages"][0], previous["messages"][0]);
        }
        let token = &previous["window"]["token"];
        for view in DASHBOARDS {
            let refreshed = state(&reader, json!({"view":view,"known":token})).await?;
            assert_eq!(refreshed["window"]["unchanged"], false);
            assert_ne!(refreshed["window"]["token"], *token);
            assert_eq!(refreshed, compact(overview.clone(), view));
        }
        previous = compact(overview, "dashboard_alerts");
    }
    Ok(())
}

#[tokio::test]
async fn dashboard_alerts_send_ids_once_even_when_the_preview_is_on_a_later_part() -> Answer<()> {
    let root = tempfile::tempdir().unwrap();
    let d = Desk::at(root.path().to_owned(), || 1770000000).await?;
    d.call(request("lab", "init", json!({"template":"blank"})))
        .await?;
    // Enough blocked tasks to put messages on the second transport part.
    seed(&root, |snapshot| {
        let data = &mut snapshot["data"];
        data["tasks"] = json!(
            (0..COUNT)
                .map(|i| Task {
                    id: format!("blocked-{i}"),
                    status: "open".into(),
                    dependencies: "missing".into(),
                    criteria: "x".repeat(16384),
                    ..Default::default()
                })
                .collect::<Vec<_>>()
        );
        data["messages"] = messages(|_| false);
    })
    .await;
    let first = state(&d, json!({"view":"dashboard_alerts"})).await?;
    let meta = &first["window"];
    assert_eq!(meta["unread"], COUNT);
    assert_eq!(meta["total"], COUNT + 2); // Blocked tasks, owner and preview.
    assert_eq!(
        meta["unread_ids"],
        json!((0..COUNT).map(|i| format!("m-{i}")).collect::<Vec<_>>())
    );
    assert!(rows(&first, "messages").is_empty());
    assert!(meta["more"].is_string());
    let next = json!({"view":"dashboard_alerts","known":meta["token"],"part":meta["more"]});
    let tail = state(&d, next.clone()).await?;
    assert_eq!(ids(&tail, "agents"), ["owner"]);
    assert_eq!(ids(&tail, "messages"), ["m-0"]);
    assert_eq!(tail["window"]["unread"], COUNT);
    assert!(tail["window"].get("unread_ids").is_none());
    assert!(tail["window"].get("more").is_none());
    assert!(rows(&tail, "events").is_empty());
    assert_eq!(
        rows(&first, "tasks").len() + rows(&tail, "tasks").len(),
        COUNT
    );
    let mut wrong_scope = next;
    wrong_scope["view"] = json!("dashboard");
    assert!(state(&d, wrong_scope).await.is_err());
    Ok(())
}

#[tokio::test]
async fn handoffs_page_unread_first_with_stable_offsets_and_scoped_search() -> Answer<()> {
    let (root, warm) = inbox_fixture().await?;
    for (query, offset, start) in [
        ("", 0, 0),
        ("", 50, 50),
        ("", 57, 57),
        ("", 9999, 500),
        ("BÜRO", 0, 0),
        ("BÜRO", 9999, 250),
        ("no-such-item", 9999, 0),
    ] {
        let fields = json!({"view":"handoffs","query":query,"offset":offset.to_string()});
        let page = cold_window(&root, &warm, fields).await?;
        let mut positions: Vec<_> = (0..COUNT)
            .filter(|i| match query {
                "" => true,
                "BÜRO" => i % 2 == 0,
                _ => false,
            })
            .collect();
        positions.sort_by_key(|i| i % 9 != 0);
        assert_eq!(page["window"]["scope"], "handoffs");
        assert_eq!(page["window"]["total"], positions.len());
        assert_eq!(page["window"]["offset"], start);
        let expected = positions
            .iter()
            .skip(start)
            .take(50)
            .map(|i| format!("m-{i}"))
            .collect::<Vec<_>>();
        assert_eq!(ids(&page, "messages"), expected);
        for path in ["/runs", "/attempts", "/board/flows", "/board/posts"] {
            assert_eq!(page.pointer(path).unwrap(), &json!([]));
        }
        assert_eq!(page["transmissions"], json!({}));
    }
    Ok(())
}

#[tokio::test]
async fn legacy_inbox_keeps_all_messages_and_only_actionable_reviews_with_links() -> Answer<()> {
    let (root, warm) = inbox_fixture().await?;
    for query in ["", "BÜRO"] {
        let page = cold_window(&root, &warm, json!({"view":"inbox","query":query})).await?;
        let runs = if query.is_empty() {
            vec!["pending", "draft", "manual", "latest"]
        } else {
            vec!["draft"]
        };
        let messages: Vec<_> = (0..COUNT)
            .filter(|i| query.is_empty() || i % 2 == 0)
            .map(|i| format!("m-{i}"))
            .collect();
        assert_eq!(page["window"]["total"], messages.len() + runs.len() + 2);
        assert_eq!(ids(&page, "messages"), messages);
        assert_eq!(ids(&page, "runs"), runs);
        assert_eq!(rows(&page["board"], "flows").len(), 1);
        assert_eq!(page["board"]["flows"][0]["steps"][0]["gate"], true);
        assert_eq!(rows(&page["board"], "posts").len(), 1);
        assert_eq!(page["board"]["posts"][0]["status"], "pending");
        assert_eq!(rows(&page, "attempts").len(), runs.len());
        assert_eq!(page["transmissions"].as_object().unwrap().len(), runs.len());
        for (i, id) in runs.iter().enumerate() {
            assert_eq!(page["attempts"][i]["run"], *id);
            assert_eq!(page["attempts"][i]["number"], 2);
            assert_eq!(page["transmissions"][*id]["fingerprint"], *id);
        }
    }
    Ok(())
}

#[tokio::test]
async fn ack_invalidates_pages_and_preserves_archive_search_and_run_detail() -> Answer<()> {
    let (root, warm) = inbox_fixture().await?;
    let reader = Desk::at(root.path().to_owned(), || 1770000000).await?;
    let handoffs = json!({"view":"handoffs"});
    let page = state(&reader, handoffs.clone()).await?;
    let token = &page["window"]["token"];
    assert_eq!(page["messages"][0]["id"], "m-0");
    warm.call(request("lab", "ack", json!({"id":"m-0"})))
        .await?;
    state(&warm, json!({"page_size":"100"})).await?;
    for view in ["handoffs", "inbox"] {
        assert_eq!(
            state(&reader, json!({"view":view,"known":token}))
                .await
                .unwrap_err(),
            "stale version"
        );
    }
    let updated = state(&reader, handoffs.clone()).await?;
    assert_eq!(updated, state(&warm, handoffs).await?);
    assert_ne!(updated["window"]["token"], *token);
    assert_eq!(updated["messages"][0]["id"], "m-9");
    let next = state(&reader, json!({"view":"handoffs","offset":"57"})).await?;
    assert_eq!(next["messages"][0]["id"], "m-0");
    assert_eq!(next["messages"][0]["ack"], true);
    for view in ["inbox", "handoffs", "search"] {
        let fields = json!({"view":view,"query":"Büro number 0."});
        let archived = state(&reader, fields.clone()).await?;
        assert_eq!(archived, state(&warm, fields).await?);
        assert_eq!(ids(&archived, "messages"), ["m-0"]);
        assert_eq!(archived["messages"][0]["ack"], true);
    }
    let fields = json!({"view":"run","record":"draft"});
    let detail = state(&reader, fields.clone()).await?;
    assert_eq!(detail, state(&warm, fields).await?);
    assert_eq!(detail["runs"][0]["fingerprint"], "proof-draft");
    assert_eq!(rows(&detail, "attempts").len(), 2);
    assert_eq!(detail["transmissions"]["draft"]["fingerprint"], "draft");
    Ok(())
}
