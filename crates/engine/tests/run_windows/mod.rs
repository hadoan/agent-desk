use super::*;
use contracts::Skill;

const COUNT: usize = 513;

fn populate(snapshot: &mut Value) {
    let runs = (0..COUNT)
        .map(|i| Run {
            id: format!("r-{i}"),
            task: "DEMO-1".into(),
            agent: if i == 7 { "cpo" } else { "cto" }.into(),
            runtime: "manual".into(),
            text: if matches!(i, 7 | 510) {
                "Büro draft"
            } else {
                "Other draft"
            }
            .into(),
            status: "succeeded".into(),
            decision: if i == 7 { "pending" } else { "delivered" }.into(),
            fingerprint: format!("proof-{i}"),
            receipt: if i == 7 {
                String::new()
            } else {
                format!("receipt-{i}")
            },
            // Tied timestamps force list order to follow storage positions.
            created: 100,
            expires: 1770000100,
            attempt: 2,
            ..Default::default()
        })
        .collect::<Vec<_>>();
    // Interleave first attempts and retries to detect accidental sorting
    // by run ID or a join on run alone when choosing Activity evidence.
    let mut attempts = Vec::new();
    for number in [1, 2] {
        for r in &runs {
            attempts.push(json!({
                "run":r.id,"number":number,"started":number,"ended":number+1,
                "outcome":if number==1 {"failed"} else {"succeeded"},
                "runtime":r.runtime,"skill_digest":"pinned","tokens":31,"cost":"12"
            }));
        }
    }
    snapshot["attempts"] = json!(attempts);
    snapshot["data"]["runs"] = json!(runs);
    let skill = |id: &str, digest: &str, reviewed| Skill {
        id: id.into(),
        digest: digest.into(),
        reviewed,
        ..Default::default()
    };
    snapshot["data"]["skills"] = json!([
        skill("guide", "unreviewed", false),
        skill("other", "unrelated", true),
        skill("guide", "pinned", true),
        skill("guide", "another-reviewed-revision", true),
    ]);
    snapshot["bindings"] = json!({"r-7":"guide","r-510":"other"});
    for (run, agent) in [("r-7", "cpo"), ("r-510", "cto")] {
        snapshot["connections"][agent] = json!({"provider":"ollama","model":agent,"revision":"1"});
        snapshot["transmissions"][run] = json!({
            "scheduled":false,"fingerprint":run,"provider":"ollama","model":agent,
            "destination":"local fixture","at":100,"outcome":"succeeded","received_bytes":81
        });
    }
    let limits = json!({"monthly":1000,"per_run":150,"alert_percent":80});
    snapshot["ledger"] = json!({
        "currency":"EUR","workspace":limits,"roles":{"cpo":limits,"cto":limits},
        "entries":{
            "r-7":{"agent":"cpo","bound":30,"month":"2026-02","charge":{"Settled":12}},
            "r-510":{"agent":"cto","bound":70,"month":"2026-01","charge":"Unknown"}
        }
    });
}

async fn history_fixture() -> Answer<(tempfile::TempDir, Desk)> {
    let root = tempfile::tempdir().unwrap();
    let warm = Desk::at(root.path().to_owned(), || 1770000000).await?;
    warm.call(request("lab", "init", json!({"template":"demo"})))
        .await?;
    seed(&root, populate).await;
    warm.call(request("lab", "pause-all", json!({}))).await?;
    // A complete owner page is the reference even when search is selective.
    state(&warm, json!({"page_size":"100"})).await?;
    let full = state(&warm, json!({"view":"search","query":"BÜRO"})).await?;
    assert_eq!(full["window"]["total"], 2);
    Ok((root, warm))
}

#[tokio::test]
async fn activity_clamps_reverses_and_links_only_matching_attempts() -> Answer<()> {
    let (root, warm) = history_fixture().await?;
    for (offset, start) in [(0, 0), (49, 49), (450, 450), (500, 500), (99999, 500)] {
        let page = cold_window(
            &root,
            &warm,
            json!({"view":"activity","offset":offset.to_string()}),
        )
        .await?;
        assert_eq!(page["window"]["total"], COUNT);
        assert_eq!(page["window"]["offset"], start);
        let runs = rows(&page, "runs");
        let attempts = rows(&page, "attempts");
        assert_eq!(runs.len(), 50.min(COUNT - start));
        assert_eq!(attempts.len(), runs.len());
        for (i, run) in runs.iter().enumerate() {
            assert_eq!(run["id"], format!("r-{}", COUNT - 1 - start - i));
            let attempt = &attempts[attempts.len() - 1 - i];
            assert_eq!(attempt["run"], run["id"]);
            assert_eq!(attempt["number"], 2);
        }
        assert_eq!(page["spend"]["workspace"]["held"], "70");
        assert_eq!(page["spend"]["roles"], json!({}));
        assert_eq!(page["connections"], json!({}));
        assert_eq!(page["skillBindings"], json!({}));
        let receipts = page["transmissions"].as_object().unwrap();
        assert_eq!(receipts.contains_key("r-510"), start == 0);
        assert_eq!(receipts.contains_key("r-7"), start == 500);
    }
    Ok(())
}

#[tokio::test]
async fn exact_run_retains_review_evidence_and_rejects_stale_requests() -> Answer<()> {
    let (root, warm) = history_fixture().await?;
    let detail = json!({"view":"run","record":"r-7"});
    let page = cold_window(&root, &warm, detail.clone()).await?;
    assert_eq!(rows(&page, "runs").len(), 1);
    assert_eq!(page["runs"][0]["decision"], "pending");
    assert_eq!(page["runs"][0]["fingerprint"], "proof-7");
    assert_eq!(page["runs"][0]["receipt"], "");
    assert_eq!(rows(&page, "attempts").len(), 2);
    assert_eq!(page["attempts"][0]["outcome"], "failed");
    assert_eq!(page["attempts"][1]["outcome"], "succeeded");
    assert_eq!(page["skillBindings"], json!({"r-7":"guide"}));
    assert_eq!(rows(&page, "skills").len(), 2);
    assert_eq!(page["skills"][0]["digest"], "pinned");
    assert_eq!(page["skills"][1]["digest"], "another-reviewed-revision");
    for (field, key) in [("connections", "cpo"), ("transmissions", "r-7")] {
        assert_eq!(page[field].as_object().unwrap().len(), 1);
        assert_eq!(page[field][key]["model"], "cpo");
    }
    assert_eq!(page["spend"]["roles"].as_object().unwrap().len(), 1);
    assert_eq!(page["spend"]["roles"]["cpo"]["known"], "12");
    assert_eq!(page["spend"]["workspace"]["held"], "70");

    let reader = Desk::at(root.path().to_owned(), || 1770000000).await?;
    assert_eq!(state(&reader, detail.clone()).await?, page);
    let token = &page["window"]["token"];
    let other = json!({"view":"run","record":"r-510","known":token});
    let second = state(&reader, other.clone()).await?;
    assert_eq!(second, state(&warm, other).await?);
    assert_eq!(second["skills"][0]["digest"], "unrelated");
    assert_eq!(second["runs"][0]["receipt"], "receipt-510");
    assert_eq!(
        state(&reader, json!({"view":"run","record":"r-unknown"}))
            .await
            .unwrap_err(),
        "unknown run"
    );
    warm.call(request(
        "lab",
        "decide",
        json!({"id":"r-7","fingerprint":page["runs"][0]["fingerprint"],"decision":"rejected"}),
    ))
    .await?;
    for fields in [
        json!({"view":"activity","known":token}),
        json!({"view":"run","record":"r-7","known":token}),
    ] {
        assert_eq!(state(&reader, fields).await.unwrap_err(), "stale version");
    }
    let updated = state(&reader, detail).await?;
    assert_eq!(updated["runs"][0]["decision"], "rejected");
    assert_ne!(updated["window"]["token"], *token);
    assert_eq!(updated["attempts"], page["attempts"]);
    Ok(())
}

#[tokio::test]
async fn switching_between_partial_views_keeps_the_entire_archive_searchable() -> Answer<()> {
    let (root, warm) = history_fixture().await?;
    for view in ["activity", "search"] {
        let reader = Desk::at(root.path().to_owned(), || 1770000000).await?;
        for fields in [
            json!({"view":"activity","offset":"500"}),
            json!({"view":"run","record":"r-33"}),
            json!({"view":"activity","offset":"100","query":""}),
            json!({"view":view,"query":"BÜRO"}),
        ] {
            let actual = state(&reader, fields.clone()).await?;
            assert_eq!(actual, state(&warm, fields.clone()).await?);
            if fields["query"] == "BÜRO" {
                assert_eq!(actual["window"]["total"], 2);
                assert_eq!(actual["runs"][0]["id"], "r-510");
                assert_eq!(actual["runs"][1]["id"], "r-7");
                assert_eq!(rows(&actual, "attempts").len(), 2);
            }
        }
    }
    Ok(())
}

#[tokio::test]
async fn search_links_preserve_multipart_order_and_do_not_leak_into_the_index() -> Answer<()> {
    let root = tempfile::tempdir().unwrap();
    let open = || Desk::at(root.path().to_owned(), || 1770000000);
    let full = open().await?;
    full.call(request("lab", "init", json!({"template":"demo"})))
        .await?;
    seed(&root, |snapshot| {
        populate(snapshot);
        for i in [7, 510] {
            snapshot["data"]["runs"][i]["text"] =
                json!(format!("Straße {}", "x".repeat(4_200_000)));
        }
        snapshot["transmissions"]["r-7"]["destination"] = json!("receipt-only-marker");
        snapshot["data"]["skills"][2]["description"] = json!("Straße");
        snapshot["snapshot_pins"]["guide"] = json!("stored-pin");
        snapshot["data"]["notes"] = json!([
            Note {
                id: "removed".into(),
                status: "deleted".into(),
                text: "Straße".into(),
                ..Default::default()
            },
            Note {
                id: "private".into(),
                status: "active".into(),
                text: "Authorization: Bearer synthetic marker".into(),
                ..Default::default()
            }
        ]);
    })
    .await;
    full.call(request("lab", "pause-all", json!({}))).await?;
    state(&full, json!({"page_size":"100"})).await?;
    for view in ["activity", "search"] {
        let reader = open().await?;
        for needle in ["receipt-only-marker", "synthetic marker"] {
            let args = json!({"view":view,"query":needle});
            let page = state(&reader, args.clone()).await?;
            assert_eq!(page, state(&full, args).await?);
            assert_eq!(page["window"]["total"], 0);
        }
        let args = json!({"view":view,"query":"STRASSE"});
        let first = state(&reader, args.clone()).await?;
        assert_eq!(first, state(&full, args).await?);
        assert_eq!(
            first["window"]["total"],
            if view == "activity" { 2 } else { 3 }
        );
        assert!(first["window"]["more"].is_string());
        assert_eq!(first["runs"][0]["id"], "r-510");
        let next = json!({"view":view, "query":"STRASSE", "known":first["window"]["token"],
                          "part":first["window"]["more"]});
        let second = state(&reader, next.clone()).await?;
        assert_eq!(second, state(&full, next.clone()).await?);
        assert_eq!(second["runs"][0]["id"], "r-7");
        assert_eq!(second["attempts"][0]["run"], "r-7");
        assert_eq!(second["attempts"][1]["run"], "r-510");
        assert_eq!(second["transmissions"].as_object().unwrap().len(), 2);
        if view == "search" {
            assert_eq!(second["snapshotPins"]["guide"], "stored-pin");
            assert!(second["reviewedSkills"]["guide"].is_array());
        }
        let mut wrong = next;
        wrong["query"] = json!("Straße");
        assert_eq!(state(&reader, wrong).await.unwrap_err(), "invalid part");
    }
    Ok(())
}
