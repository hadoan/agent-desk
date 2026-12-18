use contracts::Request;
use engine::{Answer, Desk};
use serde_json::{Value, json};
const NOW: i64 = 1_770_000_000;
fn req(action: &str, args: Value) -> Request {
    Request {
        workspace: "goals".into(),
        action: action.into(),
        args: serde_json::from_value(args).unwrap(),
    }
}
async fn call(d: &Desk, action: &str, args: Value) -> Answer {
    d.call(req(action, args)).await
}
async fn setup() -> (tempfile::TempDir, Desk) {
    let tmp = tempfile::tempdir().unwrap();
    let d = Desk::at(tmp.path().into(), || NOW).await.unwrap();
    call(&d, "init", json!({"template":"solo","seed":"false"}))
        .await
        .unwrap();
    for (id, manager) in [
        ("director", "owner"),
        ("research", "director"),
        ("editor", "director"),
        ("other", "owner"),
    ] {
        call(&d,"agent",json!({"id":id,"name":id,"role":id,"manager":manager,"status":"active","kind":"agent","runtime":"manual","skill":"brief"})).await.unwrap();
    }
    (tmp, d)
}
async fn launch(d: &Desk, limit: &str) -> Answer {
    let b = call(d, "objectives", json!({})).await?;
    let mut args = json!({"title":"Weekly signups","target":"5","metric":"signups","base":"visitors","due":b["sunday"],"lead":"director","supervised":"false","limit":limit});
    let before = call(d, "tasks", json!({})).await?;
    let preview = call(d, "objective-preview", args.clone()).await?;
    assert_eq!(preview["steps"].as_array().unwrap().len(), 1);
    assert_eq!(call(d, "tasks", json!({})).await?, before);
    args["confirm"] = json!("delegate");
    args["fingerprint"] = preview["fingerprint"].clone();
    call(d, "objective-launch", args.clone()).await?;
    assert!(call(d, "objective-launch", args).await.is_err());
    goal(d).await
}
async fn goal(d: &Desk) -> Answer {
    Ok(call(d, "objectives", json!({})).await?["objectives"][0].clone())
}
fn step<'a>(g: &'a Value, agent: &str) -> &'a Value {
    g["steps"]
        .as_array()
        .unwrap()
        .iter()
        .find(|s| s["task"]["owner"] == agent)
        .unwrap()
}
fn update(g: &Value, op: &str) -> Value {
    json!({"id":g["id"],"fingerprint":g["fingerprint"],"operation":op})
}
fn record(g: &Value, source: &str, n: &str) -> Value {
    let mut args = update(g, "record");
    args["channel"] = json!(source);
    args["count"] = json!(n);
    args["sample"] = json!("25");
    args["evidence"] = json!("Verified aggregate export");
    args
}
async fn proposal(d: &Desk, g: &Value, decision: Value) -> Answer {
    let id = &step(g, "director")["run_id"];
    d.tick("goals").await?;
    call(d, "result", json!({"id":id,"text":decision.to_string()})).await?;
    let pending = goal(d).await?;
    assert_eq!(pending["can_delegate"], false);
    let mut invalid = update(&pending, "delegate");
    invalid["confirm"] = json!("delegate");
    assert!(call(d, "objective-update", invalid).await.is_err());
    let state = call(d, "state", json!({})).await?;
    let run = state["runs"]
        .as_array()
        .unwrap()
        .iter()
        .find(|r| r["id"] == *id)
        .unwrap();
    assert!(run["input"].as_str().unwrap().contains("Eligible people"));
    call(
        d,
        "decide",
        json!({"id":id,"decision":"approved","fingerprint":run["fingerprint"]}),
    )
    .await?;
    goal(d).await
}
#[tokio::test]
async fn launch_accepts_a_budget_beyond_one_hundred_runs() -> Answer<()> {
    let (_tmp, d) = setup().await;
    let goal = launch(&d, "200").await?;
    assert_eq!(goal["limit"], 200);
    assert_eq!(goal["used"], 1);
    Ok(())
}
#[tokio::test]
async fn increasing_a_full_run_limit_requires_current_owner_intent_and_preserves_history()
-> Answer<()> {
    let (_tmp, d) = setup().await;
    let first = launch(&d, "1").await?;
    call(&d, "objective-update", record(&first, "a", "1")).await?;
    let before = goal(&d).await?;
    assert_eq!(before["used"], before["limit"]);
    let mut args = update(&before, "increase-limit");
    args["limit"] = json!("6");
    assert!(call(&d, "objective-update", args.clone()).await.is_err());
    args["confirm"] = json!("increase-limit");
    for bad in ["0", "1", "4294967296", "-1", "bad"] {
        args["limit"] = json!(bad);
        assert!(call(&d, "objective-update", args.clone()).await.is_err());
    }
    args["limit"] = json!("200");
    call(&d, "objective-update", args.clone()).await?;
    let after = goal(&d).await?;
    assert_eq!(after["limit"], 200);
    for field in [
        "used",
        "id",
        "observations",
        "steps",
        "progress",
        "autonomy",
        "usage",
    ] {
        assert_eq!(before[field], after[field], "{field}");
    }
    args["limit"] = json!("201");
    assert!(call(&d, "objective-update", args.clone()).await.is_err());
    call(&d, "objective-update", record(&after, "a", "5")).await?;
    args["fingerprint"] = goal(&d).await?["fingerprint"].clone();
    assert!(call(&d, "objective-update", args).await.is_err());
    Ok(())
}
#[tokio::test]
async fn long_objectives_use_run_budget_for_delegation_selection_and_reassessment() -> Answer<()> {
    let (_tmp, d) = setup().await;
    let g = launch(&d, "32").await?;
    let work: Vec<_> = (0..32)
        .map(|i| {
            let after = if i == 0 {
                vec![]
            } else {
                vec![format!("part-{}", i - 1)]
            };
            json!({"id":format!("part-{i}"), "agent":"research", "title":format!("Part {i}"),
               "criteria":"Check evidence", "after":after})
        })
        .collect();
    let g = proposal(&d, &g, json!({"advice":"Review in sequence","work":work})).await?;
    assert_eq!(g["proposed"].as_array().unwrap().len(), 32);
    assert_eq!(g["can_delegate"], false);
    let mut raise = update(&g, "increase-limit");
    raise["limit"] = json!("40");
    raise["confirm"] = json!("increase-limit");
    call(&d, "objective-update", raise).await?;
    let g = goal(&d).await?;
    assert_eq!(g["can_delegate"], true);
    let brief = call(&d, "brief", json!({})).await?;
    assert_eq!(brief["actions"][0]["kind"], "delegate");
    assert_eq!(brief["actions"][0]["id"], g["id"]);
    let mut delegate = update(&g, "delegate");
    delegate["confirm"] = json!("delegate");
    call(&d, "objective-update", delegate).await?;
    let g = goal(&d).await?;
    assert_eq!(g["steps"].as_array().unwrap().len(), 33);
    assert_eq!(call(&d, "brief", json!({})).await?["actions"], json!([]));
    assert_eq!(g["used"], 2);
    d.tick("goals").await?;
    call(&d, "task", json!({"id":"T","title":"Prepare comparison"})).await?;
    call(
        &d,
        "autonomy-enable",
        json!({"agent":"editor","objective":g["id"],"limit":"1","confirm":"select"}),
    )
    .await?;
    assert_eq!(d.tick("goals").await?, "selection");
    d.tick("goals").await?;
    let pick = call(&d, "autonomy-status", json!({})).await?[0]["selection"].clone();
    call(
        &d,
        "result",
        json!({"id":pick,"text":json!({"task":"T","reason":"Compare data"}).to_string()}),
    )
    .await?;
    assert_eq!(d.tick("goals").await?, "selection");
    let g = goal(&d).await?;
    assert_eq!(g["steps"][34]["task"]["id"], "T");
    assert_eq!(g["used"], 4);
    let mut next = update(&g, "reassess");
    next["confirm"] = json!("prepare");
    next["evidence"] = json!("A new comparison is available");
    call(&d, "objective-update", next).await?;
    let g = goal(&d).await?;
    assert_eq!(g["steps"][35]["planning"], true);
    assert_eq!(g["used"], 5);
    Ok(())
}
#[tokio::test]
async fn reviewed_proposal_drives_assignments_and_shared_results_in_large_workspace() -> Answer<()>
{
    let (tmp, d) = setup().await;
    for i in 0..130 {
        call(
            &d,
            "task",
            json!({"id":format!("seed-{i}"),"title":"Filler"}),
        )
        .await?;
    }
    let g = launch(&d, "8").await?;
    assert_eq!(g["used"], 1);
    assert!(g["progress"].is_null());
    assert!(g["daily_target"].is_null());
    let g=proposal(&d,&g,json!({"advice":"Something is missing. Test the assumption first.","work":[
        {"id":"find","agent":"research","title":"Check demand","criteria":"Compare opt-in cohorts."},
        {"id":"write","agent":"editor","title":"Draft update","criteria":"Use approved findings.","after":["find"]}
    ]})).await?;
    assert_eq!(g["can_delegate"], true);
    let mut args = update(&g, "delegate");
    args["confirm"] = json!("delegate");
    call(&d, "objective-update", args.clone()).await?;
    assert!(call(&d, "objective-update", args).await.is_err());
    let g = goal(&d).await?;
    assert_eq!(g["steps"].as_array().unwrap().len(), 3);
    assert_eq!(g["used"], 2);
    assert_eq!(step(&g, "editor")["stage"], "waiting");
    let find = step(&g, "research");
    d.tick("goals").await?;
    call(
        &d,
        "result",
        json!({"id":find["run_id"],"text":"Do not copy this private draft."}),
    )
    .await?;
    let g = goal(&d).await?;
    let mut share = update(&g, "report");
    share["task"] = find["task"]["id"].clone();
    share["confirm"] = json!("complete");
    share["evidence"] = json!("Confirmed a gap in attribution");
    call(&d, "objective-update", share).await?;
    let g = goal(&d).await?;
    assert_eq!(g["used"], 3);
    let s = call(&d, "state", json!({})).await?;
    let downstream = s["runs"].as_array().unwrap().last().unwrap()["input"]
        .as_str()
        .unwrap();
    assert!(downstream.contains("Confirmed a gap in attribution"));
    assert!(!downstream.contains("Do not copy this private draft."));
    assert!(!downstream.contains("Test the assumption first."));
    let args = record(&g, "Referral", "1");
    call(&d, "objective-update", args.clone()).await?;
    assert!(call(&d, "objective-update", args).await.is_err());
    call(
        &d,
        "objective-update",
        record(&goal(&d).await?, "Referral", "3"),
    )
    .await?;
    drop(d);
    let d = Desk::at(tmp.path().into(), || NOW + 1).await?;
    let g = goal(&d).await?;
    assert_eq!(g["progress"], 3);
    let edit = step(&g, "editor");
    d.tick("goals").await?;
    call(
        &d,
        "result",
        json!({"id":edit["run_id"],"text":"Prepared."}),
    )
    .await?;
    call(
        &d,
        "complete",
        json!({"agent":"editor","task":edit["task"]["id"]}),
    )
    .await?;
    let g = goal(&d).await?;
    assert_eq!(g["used"], 4);
    assert_eq!(g["steps"][3]["planning"], true);
    let updated = call(&d, "state", json!({})).await?;
    let reassessment = updated["runs"][3]["input"].as_str().unwrap();
    assert!(reassessment.contains("Test the assumption first."));
    assert!(reassessment.contains("Confirmed a gap in attribution"));
    assert!(reassessment.contains("3 of 5 signups"));
    assert!(!reassessment.contains("Do not copy this private draft."));
    assert!(!reassessment.contains("Verified aggregate export"));
    assert_eq!(g["progress"], 3);
    call(&d, "objective-update", record(&g, "Newsletter", "2")).await?;
    let g = goal(&d).await?;
    assert_eq!(g["status"], "achieved");
    assert_eq!(g["steps"][3]["stage"], "cancelled");
    Ok(())
}
#[tokio::test]
async fn lead_can_ask_for_clarification_without_any_delegation() -> Answer<()> {
    let (_tmp, d) = setup().await;
    let g = launch(&d, "4").await?;
    let g = proposal(&d, &g, json!({"advice":"Which outcome counts?"})).await?;
    assert_eq!(g["advice"], "Which outcome counts?");
    assert_eq!(g["proposed"], json!([]));
    let mut next = update(&g, "reassess");
    next["confirm"] = json!("prepare");
    next["evidence"] = json!("Only verified registrations count");
    call(&d, "objective-update", next).await?;
    let s = call(&d, "state", json!({})).await?;
    assert_eq!(s["runs"][1]["agent"], "director");
    assert!(
        s["runs"][1]["input"]
            .as_str()
            .unwrap()
            .contains("Only verified registrations count")
    );
    Ok(())
}
#[tokio::test]
async fn limits_pause_expiry_and_permission_gates() -> Answer<()> {
    let (tmp, d) = setup().await;
    let g = launch(&d, "1").await?;
    assert_eq!(g["used"], 1);
    assert!(
        d.as_member(req("objectives", json!({})), "director")
            .await
            .is_err()
    );
    let g = proposal(
        &d,
        &g,
        json!({"advice":"Try","work":[{"id":"a","agent":"other","title":"Try","criteria":"Test"}]}),
    )
    .await?;
    assert_eq!(g["invalid_plan"], true);
    assert_eq!(g["can_delegate"], false);
    assert!(
        call(
            &d,
            "start",
            json!({"agent":"director","task":step(&g,"director")["task"]["id"],"key":"bypass"})
        )
        .await
        .is_err()
    );
    call(&d, "pause-all", json!({})).await?;
    assert!(
        call(&d, "objective-update", record(&g, "Referral", "1"))
            .await
            .is_err()
    );
    call(&d, "resume", json!({})).await?;
    drop(d);
    let later = Desk::at(tmp.path().into(), || NOW + 8 * 86400).await?;
    let g = goal(&later).await?;
    assert_eq!(g["status"], "expired");
    assert!(
        call(&later, "objective-update", record(&g, "Referral", "5"))
            .await
            .is_err()
    );
    Ok(())
}
