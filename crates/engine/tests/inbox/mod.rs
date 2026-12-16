use super::*;
use contracts::Message;

// Fifty-eight unread messages interleaved with more than nine archive pages.
const COUNT: usize = 521;

fn populate(snapshot: &mut Value) {
    let data = &mut snapshot["data"];
    data["messages"] = json!(
        (0..COUNT)
            .map(|i| Message {
                id: format!("m-{i}"),
                text: format!("{} number {i}.", if i % 2 == 0 { "Büro" } else { "Office" }),
                ack: i % 9 != 0,
                ..Default::default()
            })
            .collect::<Vec<_>>()
    );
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
