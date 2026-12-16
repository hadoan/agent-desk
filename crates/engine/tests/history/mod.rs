use super::*;
use contracts::Message;

const HISTORY: usize = 1025;

fn populate(snapshot: &mut Value) {
    let data = &mut snapshot["data"];
    data["tasks"].as_array_mut().unwrap().push(json!(Task {
        id: "finished".into(),
        status: "done".into(),
        ..Default::default()
    }));
    let mut runs: Vec<_> = (0..HISTORY)
        .map(|i| Run {
            id: format!("r-{i}"),
            task: "archive".into(),
            agent: "cto".into(),
            runtime: "demo".into(),
            status: "succeeded".into(),
            decision: "approved".into(),
            text: format!("Archive draft {i}"),
            ..Default::default()
        })
        .collect();
    // Positions determine recency even with tied timestamps. A pending
    // failure remains reviewable after a retry but loses the failure flag.
    for (i, task, status, decision) in [
        (0, "retried", "failed", "pending"),
        (1, "finished", "failed", ""),
        (2, "repeat", "failed", ""),
        (3, "archive", "succeeded", "pending"),
        (4, "later", "failed", ""),
        (5, "archive", "manual", ""),
        (512, "repeat", "failed", ""),
        (900, "later", "succeeded", "approved"),
        (901, "retried", "succeeded", "approved"),
        (1024, "another", "failed", "pending"),
    ] {
        runs[i].task = task.into();
        runs[i].status = status.into();
        runs[i].decision = decision.into();
    }
    data["runs"] = json!(runs);
    data["messages"] = json!(
        (0..HISTORY)
            .map(|i| Message {
                id: format!("m-{i}"),
                text: format!("Archive note {i}"),
                ack: !matches!(i, 2 | 512 | 1024),
                ..Default::default()
            })
            .collect::<Vec<_>>()
    );
}

fn ids<'a>(page: &'a Value, path: &str) -> Vec<&'a str> {
    rows(page, path)
        .iter()
        .map(|r| r["id"].as_str().unwrap())
        .collect()
}

#[tokio::test]
async fn overview_preserves_review_order_across_ack_decide_and_edit() -> Answer<()> {
    let root = tempfile::tempdir().unwrap();
    let writer = Desk::at(root.path().to_owned(), || 1770000000).await?;
    writer
        .call(request("lab", "init", json!({"template":"demo"})))
        .await?;
    seed(&root, populate).await;
    // Promote the fixture to row storage and generate a real pinned draft.
    let start = writer
        .call(request(
            "lab",
            "start",
            json!({"agent":"cpo","task":"DEMO-1","key":"demo"}),
        ))
        .await?;
    let draft = start["id"].as_str().unwrap();
    writer.tick("lab").await?;
    let warm = Desk::at(root.path().to_owned(), || 1770000000).await?;
    let prime = json!({"view":"search","query":"Archive draft 913"});
    let first = state(&warm, prime.clone()).await?;
    assert_eq!(ids(&first, "runs"), ["r-913"]);
    let overview = cold_window(&root, &warm, json!({"view":"overview"})).await?;
    let token = &overview["window"]["token"];
    let total = overview["window"]["total"].as_u64().unwrap();
    assert_eq!(
        ids(&overview, "runs"),
        ["r-0", "r-3", "r-5", "r-512", "r-1024", draft]
    );
    assert_eq!(ids(&overview, "messages"), ["m-2", "m-512", "m-1024"]);
    assert_eq!(overview["window"]["failures"], json!(["r-512", "r-1024"]));
    let review = &overview["runs"][5];
    assert_eq!(review["decision"], "pending");

    writer
        .call(request("lab", "ack", json!({"id":"m-512"})))
        .await?;
    writer
        .call(request(
            "lab",
            "decide",
            json!({"id":draft,"fingerprint":review["fingerprint"],"decision":"approved"}),
        ))
        .await?;
    state(&warm, prime.clone()).await?;
    let after = cold_window(&root, &warm, json!({"view":"overview","known":token})).await?;
    assert_eq!(after["window"]["total"], total - 2);
    assert_eq!(ids(&after, "messages"), ["m-2", "m-1024"]);
    assert_eq!(
        ids(&after, "runs"),
        ["r-0", "r-3", "r-5", "r-512", "r-1024"]
    );
    writer
        .call(request(
            "lab",
            "edit",
            json!({"id":draft,"text":"Revised draft","destination":"Local"}),
        ))
        .await?;
    state(&warm, prime).await?;
    let updated = cold_window(&root, &warm, json!({"view":"overview"})).await?;
    assert_eq!(updated["window"]["total"], total - 1);
    assert_eq!(ids(&updated, "runs"), ids(&overview, "runs"));
    assert_eq!(updated["runs"][5]["decision"], "pending");
    assert_eq!(updated["runs"][5]["text"], "Revised draft");
    assert_ne!(updated["runs"][5]["fingerprint"], review["fingerprint"]);

    // A cold reader must rebuild the full history for subsequent searches.
    let reader = Desk::at(root.path().to_owned(), || 1770000000).await?;
    assert_eq!(state(&reader, json!({"view":"overview"})).await?, updated);
    let hits = state(&reader, json!({"view":"search","query":"Archive note 512"})).await?;
    assert_eq!(ids(&hits, "messages"), ["m-512"]);
    assert_eq!(hits["messages"][0]["ack"], true);
    let activity = state(&reader, json!({"view":"activity","offset":"1000"})).await?;
    assert_eq!(activity["window"]["total"], HISTORY + 1);
    assert_eq!(rows(&activity, "runs").last().unwrap()["id"], "r-0");
    Ok(())
}
