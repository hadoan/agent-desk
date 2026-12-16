use super::*;

// Keep this fixture free of workflows and open attempts so that both edits
// and acknowledgements can advance an existing projection by row position.
async fn search_fixture() -> Answer<(tempfile::TempDir, Desk)> {
    let root = tempfile::tempdir().unwrap();
    let writer = open(&root).await?;
    writer
        .call(request("lab", "init", json!({"template":"demo"})))
        .await?;
    seed(&root, |snapshot| {
        populate(snapshot);
        let data = &mut snapshot["data"];
        for i in 0..50 {
            data["messages"][i]["due"] = json!("Straße");
        }
        let draft = data["runs"]
            .as_array_mut()
            .unwrap()
            .iter_mut()
            .find(|r| r["id"] == "draft")
            .unwrap();
        draft["text"] = json!("Straße · ΟΣ · ĐIỆN · 5%_done");
        data["messages"][COUNT - 1]["text"] =
            json!(format!("{} number 520. Deep-end", "λ".repeat(9000)));
        data["notes"] = json!([
            Note {
                id: "visible".into(),
                status: "active".into(),
                text: "Authorization: Bearer fixture-mask-body".into(),
                source: "Authorization: Bearer fixture-mask-source".into(),
                ..Default::default()
            },
            Note {
                id: "Authorization: Bearer fixture-mask-id".into(),
                status: "active".into(),
                text: "omitted-record".into(),
                ..Default::default()
            },
            Note {
                id: "retired".into(),
                status: "deleted".into(),
                text: "retired-record".into(),
                ..Default::default()
            },
        ]);
        snapshot["bindings"]["draft"] = json!("brief");
    })
    .await;
    writer.call(request("lab", "pause-all", json!({}))).await?;
    Ok((root, writer))
}

async fn open(root: &tempfile::TempDir) -> Answer<Desk> {
    Desk::at(root.path().to_owned(), || 1770000000).await
}

fn query(term: &str, offset: usize) -> Value {
    json!({"view":"search","query":term,"offset":offset.to_string()})
}

// Build the reference from a fresh, complete snapshot at every revision.
// Neither a previously patched index nor a second narrow read is an oracle.
async fn full_snapshot(root: &tempfile::TempDir) -> Answer<Desk> {
    let full = open(root).await?;
    state(&full, json!({"page_size":"100"})).await?;
    Ok(full)
}

#[tokio::test]
async fn search_reorders_acknowledgements_across_task_appends_and_edits() -> Answer<()> {
    let (root, writer) = search_fixture().await?;
    let cached = open(&root).await?;
    let retained = full_snapshot(&root).await?;
    let mut acknowledged = (0..COUNT).map(|i| i % 9 != 0).collect::<Vec<_>>();
    for (round, changed) in [vec![], vec![0], vec![9, 513], vec![450, 18]]
        .into_iter()
        .enumerate()
    {
        if round >= 2 {
            writer
                .call(request(
                    "lab",
                    "task",
                    json!({
                        "id":"tail","title":format!("tail-revision-{round}")
                    }),
                ))
                .await?;
        }
        for i in changed {
            writer
                .call(request("lab", "ack", json!({"id":format!("m-{i}")})))
                .await?;
            acknowledged[i] = true;
        }
        let full = full_snapshot(&root).await?;
        let cold = open(&root).await?;
        let mut order = (0..COUNT).collect::<Vec<_>>();
        order.sort_by_key(|&i| acknowledged[i]);
        let unread = order.iter().filter(|&&i| !acknowledged[i]).count();
        for (term, offset) in [
            ("number ", 0),
            ("number ", 50),
            ("number ", 500),
            ("false", 0),
            ("false", 50),
            ("true", 0),
            ("true", 450),
            ("tail-revision-2", 0),
            ("tail-revision-3", 0),
            ("DEEP-END", 0),
        ] {
            let fields = query(term, offset);
            let expected = state(&full, fields.clone()).await?;
            for reader in [&cached, &cold, &retained] {
                assert_eq!(
                    state(reader, fields.clone()).await?,
                    expected,
                    "round {round}, {fields}"
                );
            }
            if term.starts_with("tail-") {
                assert_eq!(
                    expected["window"]["total"],
                    usize::from(term == format!("tail-revision-{round}"))
                );
            } else if term == "DEEP-END" {
                assert_eq!(ids(&expected, "messages"), ["m-520"]);
            } else {
                let expected_ids = order
                    .iter()
                    .filter(|&&i| term == "number " || acknowledged[i] == (term == "true"))
                    .skip(offset)
                    .take(50)
                    .map(|i| format!("m-{i}"))
                    .collect::<Vec<_>>();
                assert_eq!(ids(&expected, "messages"), expected_ids);
            }
        }
        for view in ["overview", "dashboard", "dashboard_alerts", "handoffs"] {
            let fields = json!({"view":view});
            let expected = state(&full, fields.clone()).await?;
            if view.starts_with("dashboard") {
                assert_eq!(expected["window"]["unread"], unread);
            }
            for reader in [&cached, &retained] {
                assert_eq!(
                    state(reader, fields.clone()).await?,
                    expected,
                    "round {round}, {fields}"
                );
            }
        }
    }
    Ok(())
}

#[tokio::test]
async fn search_keeps_masking_unicode_and_page_scoped_evidence_after_ack() -> Answer<()> {
    let (root, writer) = search_fixture().await?;
    let reader = open(&root).await?;
    let mut old_token = None;
    for changed in [false, true] {
        if changed {
            writer
                .call(request("lab", "ack", json!({"id":"m-0"})))
                .await?;
            let stale = json!({"view":"search","known":old_token,"query":"STRASSE"});
            assert_eq!(state(&reader, stale).await.unwrap_err(), "stale version");
        }
        let full = full_snapshot(&root).await?;
        let cold = open(&root).await?;
        for (term, offset) in [
            ("STRASSE", 0),
            ("STRAẞE", 50),
            ("ος", 0),
            ("οσ", 0),
            ("điện", 0),
            ("5%_done", 0),
            ("5XXdone", 0),
            ("[redacted credential]", 0),
            ("fixture-mask", 0),
            ("omitted-record", 0),
            ("retired-record", 0),
            ("local fixture", 0),
        ] {
            let fields = query(term, offset);
            let expected = state(&full, fields.clone()).await?;
            for source in [&reader, &cold] {
                assert_eq!(state(source, fields.clone()).await?, expected, "{fields}");
            }
            assert!(!expected.to_string().contains("fixture-mask"));
            match term {
                "STRASSE" => {
                    old_token = Some(expected["window"]["token"].clone());
                    assert_eq!(expected["window"]["total"], 51);
                    assert_eq!(rows(&expected, "messages").len(), 50);
                    assert_eq!(
                        expected["messages"][0]["id"],
                        if changed { "m-9" } else { "m-0" }
                    );
                    assert!(rows(&expected, "attempts").is_empty());
                    assert_eq!(expected["transmissions"], json!({}));
                }
                "STRAẞE" | "ος" | "οσ" | "điện" | "5%_done" => {
                    assert_eq!(ids(&expected, "runs"), ["draft"]);
                    assert_eq!(rows(&expected, "attempts").len(), 1);
                    assert_eq!(expected["attempts"][0]["number"], 2);
                    assert_eq!(expected["transmissions"]["draft"]["fingerprint"], "draft");
                }
                "[redacted credential]" => {
                    assert_eq!(ids(&expected, "notes"), ["visible"]);
                    assert_eq!(expected["notes"][0]["source"], term);
                    assert_eq!(expected["notes"][0]["text"], term);
                }
                _ => assert_eq!(expected["window"]["total"], 0, "{term}"),
            }
        }
        let fields = json!({"view":"run","record":"draft","known":old_token});
        let detail = state(&reader, fields.clone()).await?;
        assert_eq!(detail, state(&full, fields).await?);
        assert_eq!(rows(&detail, "attempts").len(), 2);
        assert_eq!(detail["runs"][0]["fingerprint"], "proof-draft");
        assert_eq!(detail["skillBindings"]["draft"], "brief");
        assert_eq!(ids(&detail, "skills"), ["brief"]);
    }
    writer
        .call(request("other", "init", json!({"template":"blank"})))
        .await?;
    let foreign = json!({"view":"search","query":"STRASSE","known":old_token});
    assert!(
        reader
            .call(request("other", "state", foreign))
            .await
            .is_err()
    );
    let other = reader
        .call(request("other", "state", query("STRASSE", 0)))
        .await?;
    assert_eq!(other["window"]["total"], 0);
    assert_eq!(
        state(&reader, query("STRASSE", 0)).await?["window"]["total"],
        51
    );
    Ok(())
}
