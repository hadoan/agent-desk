use contracts::Request;
use engine::{Answer, Desk};
use serde_json::{Value, json};

const W: &str = "lab";
const NOW: i64 = 1770000000;
fn req(action: &str, fields: Value) -> Request {
    Request {
        workspace: W.into(),
        action: action.into(),
        args: serde_json::from_value(fields).unwrap(),
    }
}
async fn call(d: &Desk, name: &str, fields: Value) -> Answer {
    d.call(req(name, fields)).await
}
async fn setup() -> (tempfile::TempDir, Desk, String) {
    let tmp = tempfile::tempdir().unwrap();
    let d = Desk::at(tmp.path().into(), || NOW).await.unwrap();
    call(&d, "init", json!({"template":"solo","seed":"false"}))
        .await
        .unwrap();
    for (id, m) in [
        ("chief", "owner"),
        ("a", "chief"),
        ("b", "chief"),
        ("outside", "owner"),
    ] {
        call(&d,"agent",json!({"id":id,"name":id,"kind":"agent","status":"active","manager":m,"runtime":"manual","skills":"brief,qa-plan"})).await.unwrap();
    }
    let board = call(&d, "objectives", json!({})).await.unwrap();
    let mut goal = json!({"title":"Reduce waiting time","target":"11","metric":"cases","lead":"chief","due":board["sunday"],"limit":"9","supervised":"false","context":"Use the evidence"});
    let preview = call(&d, "objective-preview", goal.clone()).await.unwrap();
    goal["fingerprint"] = preview["fingerprint"].clone();
    goal["confirm"] = json!("delegate");
    call(&d, "objective-launch", goal).await.unwrap();
    d.tick(W).await.unwrap();
    for task in [
        json!({"id":"T1","title":"Review facts","priority":"urgent"}),
        json!({"id":"T2","title":"Compare evidence","priority":"low"}),
        json!({"id":"T3","title":"Blocked task","dependencies":"T1"}),
        json!({"id":"T4","title":"Reserved task","owner":"outside"}),
    ] {
        call(&d, "task", task).await.unwrap();
    }
    (tmp, d, preview["id"].as_str().unwrap().into())
}
async fn enable(d: &Desk, g: &str, id: &str, limit: &str) -> Answer {
    call(
        d,
        "autonomy-enable",
        json!({"objective":g,"agent":id,"confirm":"select","limit":limit}),
    )
    .await
}
async fn status(d: &Desk, id: &str) -> Value {
    call(d, "autonomy-status", json!({}))
        .await
        .unwrap()
        .as_array()
        .unwrap()
        .iter()
        .find(|r| r["agent"] == id)
        .unwrap()
        .clone()
}
async fn choose(d: &Desk, id: &str, decision: Value) -> Answer {
    let pick = status(d, id).await;
    call(
        d,
        "result",
        json!({"id":pick["selection"],"text":decision.to_string()}),
    )
    .await
}
#[tokio::test]
async fn manual_post_defaults_to_destination_or_allows_no_link() -> Answer<()> {
    let (_tmp, d, goal) = setup().await;
    for (title, destination, field, expected) in [
        (
            "One",
            "https://example.org/thread",
            None,
            "https://example.org/thread",
        ),
        (
            "Two",
            "https://example.org/thread",
            Some("  "),
            "https://example.org/thread",
        ),
        ("Three", "Local channel", None, ""),
        ("Four", "", Some(""), ""),
        (
            "Five",
            "https://example.org/thread",
            Some("https://example.org/comment"),
            "https://example.org/comment",
        ),
    ] {
        let card = call(
            &d,
            "handoffs-create",
            json!({"title":title,"text":title,"destination":destination}),
        )
        .await?;
        let mut report =
            json!({"id":card["id"],"revision":"1","objective":goal,"confirm":"posted"});
        if let Some(value) = field {
            report["permalink"] = json!(value);
        }
        let receipt = call(&d, "handoffs-report", report.clone()).await?;
        assert_eq!(receipt["posted"]["permalink"], expected);
        assert!(call(&d, "handoffs-report", report).await.is_err());
    }
    let messages = call(&d, "message-list", json!({"objective":goal})).await?;
    assert_eq!(messages.as_array().unwrap().len(), 5);
    assert!(
        messages[0]["text"]
            .as_str()
            .unwrap()
            .contains("Saved destination https://example.org/thread")
    );
    assert!(
        messages[2]["text"]
            .as_str()
            .unwrap()
            .contains("No public link")
    );
    Ok(())
}
#[tokio::test]
async fn owner_post_reaches_lead_and_author_and_wakes_an_idle_lead_once() -> Answer<()> {
    let (_tmp, d, g) = setup().await;
    // The fixture leaves the lead's first manual planning run open.
    let planning =
        call(&d, "objectives", json!({})).await?["objectives"][0]["steps"][0]["run_id"].clone();
    call(&d, "cancel", json!({"id":planning})).await?;
    enable(&d, &g, "a", "1").await?;
    d.tick(W).await?;
    d.tick(W).await?;
    choose(
        &d,
        "a",
        json!({"task":"T2","reason":"Prepare reply","skills":["qa-plan"]}),
    )
    .await?;
    assert_eq!(d.tick(W).await?, "selection");
    assert_eq!(status(&d, "a").await["state"], "claimed");
    let run = status(&d, "a").await["run"].clone();
    d.tick(W).await?;
    call(&d, "result", json!({"id":run,"text":"First draft"})).await?;
    let card = call(
        &d,
        "handoffs-create",
        json!({"run":run,"title":"Reply","destination":"https://example.org/thread"}),
    )
    .await?;
    enable(&d, &g, "chief", "2").await?;
    assert_eq!(d.tick(W).await?, "selection");
    assert_eq!(d.tick(W).await?["status"], "manual");
    choose(
        &d,
        "chief",
        json!({"task":null,"reason":"Waiting for a public link"}),
    )
    .await?;
    d.tick(W).await?;
    assert_eq!(d.tick(W).await?, "idle");
    let mut report = json!({"id":card["id"],"revision":"1","permalink":"file:///bad","confirm":"posted","text":"Actual wording","note":"Watch replies"});
    assert!(call(&d, "handoffs-report", report.clone()).await.is_err());
    report["permalink"] = json!("https://example.org/reply/9");
    let mut wrong = report.clone();
    wrong["objective"] = json!("unrelated");
    assert!(call(&d, "handoffs-report", wrong).await.is_err());
    let saved = call(&d, "handoffs-report", report.clone()).await?;
    assert_eq!(saved["posted"]["recipients"], json!(["chief", "a"]));
    assert_eq!(saved["posted"]["text"], "Actual wording");
    assert_eq!(saved["text"], "First draft");
    assert!(call(&d, "handoffs-report", report).await.is_err());
    assert!(
        call(
            &d,
            "handoffs-update",
            json!({"id":card["id"],"revision":"2","status":"pending"})
        )
        .await
        .is_err()
    );
    let messages = call(&d, "message-list", json!({"objective":g})).await?;
    assert_eq!(messages.as_array().unwrap().len(), 2);
    assert_eq!(messages[0]["from"], "owner");
    assert_eq!(
        call(&d, "objectives", json!({})).await?["objectives"][0]["progress"],
        Value::Null
    );
    assert_eq!(d.tick(W).await?, "selection");
    let selection = status(&d, "chief").await["selection"].clone();
    let next = call(&d, "state", json!({"view":"run","record":selection})).await?;
    assert!(
        next["runs"][0]["input"]
            .as_str()
            .unwrap()
            .contains("https://example.org/reply/9")
    );
    Ok(())
}
#[tokio::test]
async fn manual_quota_cannot_block_a_decision_or_its_agent_messages() -> Answer<()> {
    let (_tmp, d, g) = setup().await;
    let msg = json!({"objective":g,"from":"b","to":"a","text":"Evidence available"});
    for _ in 0..64 {
        call(&d, "message-send", msg.clone()).await?;
    }
    assert!(call(&d, "message-send", msg).await.is_err());
    enable(&d, &g, "a", "1").await?;
    d.tick(W).await?;
    d.tick(W).await?;
    choose(&d,"a",json!({"task":"T1","reason":"Review it","messages":[{"to":"b","text":"Checking this now."}]})).await?;
    d.tick(W).await?;
    assert_eq!(status(&d, "a").await["state"], "claimed");
    let thread = call(&d, "message-list", json!({"objective":g})).await?;
    assert_eq!(thread[64]["from"], "a");
    Ok(())
}
#[tokio::test]
async fn idle_agent_selects_a_lower_priority_task_and_skills_once() -> Answer<()> {
    let (tmp, d, g) = setup().await;
    assert!(enable(&d, &g, "outside", "1").await.is_err());
    assert!(enable(&d, &g, "a", "0").await.is_err());
    assert!(
        d.as_member(req("autonomy-status", json!({})), "a")
            .await
            .is_err()
    );
    assert_eq!(d.tick(W).await?, "idle");
    enable(&d, &g, "a", "1").await?;
    assert_eq!(d.tick(W).await?, "selection");
    assert_eq!(d.tick(W).await?["status"], "manual");
    let pick = status(&d, "a").await;
    let r = call(
        &d,
        "state",
        json!({"view":"run","record":pick["selection"]}),
    )
    .await?["runs"][0]
        .clone();
    assert_eq!(r["picking"], g);
    let prompt = r["input"].as_str().unwrap();
    assert!(
        prompt.contains("Compare evidence")
            && prompt.contains("Review facts")
            && !prompt.contains("Blocked task")
            && !prompt.contains("Reserved task")
    );
    choose(
        &d,
        "a",
        json!({"task":"T2","reason":"Useful comparison","skills":["qa-plan"]}),
    )
    .await?;
    drop(d);
    let d = Desk::at(tmp.path().into(), || NOW).await?;
    assert_eq!(d.tick(W).await?, "selection");
    let picked = status(&d, "a").await;
    assert_eq!(picked["state"], "claimed");
    assert_eq!(picked["enabled"], false);
    assert_eq!(picked["task"], "T2");
    let work =
        call(&d, "state", json!({"view":"run","record":picked["run"]})).await?["runs"][0].clone();
    assert_eq!(work["task"], "T2");
    assert!(work["skill_pins"]["brief"].is_null());
    assert!(
        work["input"]
            .as_str()
            .unwrap()
            .contains("Reduce waiting time")
    );
    assert_eq!(d.tick(W).await?["status"], "manual");
    assert!(
        call(&d, "complete", json!({"agent":"a","task":"T2"}))
            .await
            .is_err()
    );
    call(
        &d,
        "result",
        json!({"id":picked["run"],"text":"Evidence reviewed."}),
    )
    .await?;
    assert_eq!(
        call(&d, "reviews", json!({}))
            .await?
            .as_array()
            .unwrap()
            .len(),
        1
    );
    let board = call(&d, "objectives", json!({})).await?;
    assert_eq!(board["objectives"][0]["used"], 3);
    assert_eq!(board["objectives"][0]["progress"], Value::Null);
    assert_eq!(d.tick(W).await?, "idle");
    Ok(())
}
#[tokio::test]
async fn wait_rechecks_only_when_the_offer_changes_and_disable_cancels_the_choice() -> Answer<()> {
    let (_tmp, d, g) = setup().await;
    enable(&d, &g, "a", "2").await?;
    d.tick(W).await?;
    d.tick(W).await?;
    choose(
        &d,
        "a",
        json!({"task":null,"reason":"Need different evidence"}),
    )
    .await?;
    d.tick(W).await?;
    assert_eq!(status(&d, "a").await["state"], "idle");
    assert_eq!(d.tick(W).await?, "idle");
    call(
        &d,
        "task",
        json!({"id":"T5","title":"Inspect the updated report"}),
    )
    .await?;
    assert_eq!(d.tick(W).await?, "selection");
    let next = status(&d, "a").await;
    assert_eq!(next["remaining"], 0);
    call(&d, "autonomy-disable", json!({"agent":"a","objective":g})).await?;
    assert!(
        choose(&d, "a", json!({"task":"T5","reason":"new evidence"}))
            .await
            .is_err()
    );
    assert_eq!(d.tick(W).await?, "idle");
    Ok(())
}
#[tokio::test]
async fn two_agents_cannot_take_the_same_task() -> Answer<()> {
    let (_tmp, d, g) = setup().await;
    for id in ["a", "b"] {
        enable(&d, &g, id, "1").await?;
    }
    for _ in 0..4 {
        d.tick(W).await?;
    }
    for id in ["a", "b"] {
        choose(&d, id, json!({"task":"T2","reason":"Relevant"})).await?;
    }
    d.tick(W).await?;
    d.tick(W).await?;
    let s = call(&d, "state", json!({})).await?;
    assert_eq!(
        s["runs"]
            .as_array()
            .unwrap()
            .iter()
            .filter(|r| r["task"] == "T2")
            .count(),
        1
    );
    assert_eq!(status(&d, "a").await["state"], "claimed");
    assert_eq!(status(&d, "b").await["state"], "blocked");
    Ok(())
}
#[tokio::test]
async fn invalid_stale_and_forbidden_decisions_leave_no_claim() -> Answer<()> {
    for decision in [
        json!({"task":"T2","reason":"Good","agent":"b"}),
        json!({"task":"T2","reason":"Good","skills":["missing"]}),
        json!({"task":"T3","reason":"Bypass dependency"}),
        json!({"task":"T4","reason":"Steal reserved work"}),
        json!({"task":"T1","reason":"Earlier evidence"}),
    ] {
        let (_tmp, d, g) = setup().await;
        enable(&d, &g, "a", "1").await?;
        d.tick(W).await?;
        d.tick(W).await?;
        choose(&d, "a", decision).await?;
        call(&d, "task", json!({"id":"T1","title":"Replaced"})).await?;
        call(&d, "pause-all", json!({})).await?;
        assert_eq!(d.tick(W).await?, "paused");
        call(&d, "resume", json!({})).await?;
        d.tick(W).await?;
        assert_eq!(status(&d, "a").await["state"], "blocked");
        let s = call(&d, "state", json!({})).await?;
        assert!(
            s["tasks"]
                .as_array()
                .unwrap()
                .iter()
                .filter(|t| t["id"].as_str().unwrap().starts_with('T'))
                .all(|t| t["status"] == "open")
        );
        assert_eq!(s["runs"].as_array().unwrap().len(), 2);
    }
    Ok(())
}

#[tokio::test]
async fn agents_exchange_evidence_and_wake_a_waiting_colleague_without_transferring_custody()
-> Answer<()> {
    let (_tmp, d, g) = setup().await;
    enable(&d, &g, "a", "2").await?;
    d.tick(W).await?;
    d.tick(W).await?;
    choose(&d,"a",json!({"task":null,"reason":"Need coverage","messages":[{"to":"b","text":"Which dates have coverage?"}]})).await?;
    d.tick(W).await?;
    let messages = call(&d, "message-list", json!({"objective":g})).await?;
    assert_eq!(messages[0]["from"], "a");
    assert_eq!(messages[0]["run"], status(&d, "a").await["selection"]);
    assert_eq!(d.tick(W).await?, "idle");
    enable(&d, &g, "b", "1").await?;
    d.tick(W).await?;
    d.tick(W).await?;
    let picking = status(&d, "b").await["selection"].clone();
    let input = call(&d, "state", json!({"view":"run","record":picking})).await?;
    assert!(
        input["runs"][0]["input"]
            .as_str()
            .unwrap()
            .contains("Which dates have coverage?")
    );
    choose(&d,"b",json!({"task":null,"reason":"Sent evidence","messages":[{"to":"a","text":"Only yesterday","reply":messages[0]["id"]}]})).await?;
    d.tick(W).await?;
    assert_eq!(d.tick(W).await?, "selection");
    let followup = status(&d, "a").await;
    let input = call(
        &d,
        "state",
        json!({"view":"run","record":followup["selection"]}),
    )
    .await?;
    assert!(
        input["runs"][0]["input"]
            .as_str()
            .unwrap()
            .contains("Only yesterday")
    );
    let thread = call(&d, "message-list", json!({"objective":g,"agent":"a"})).await?;
    assert_eq!(thread[1]["reply"], thread[0]["id"]);
    let state = call(&d, "state", json!({})).await?;
    assert!(
        state["tasks"]
            .as_array()
            .unwrap()
            .iter()
            .filter(|t| t["id"].as_str().unwrap().starts_with('T'))
            .all(|t| t["status"] == "open")
    );
    assert_eq!(
        call(&d, "objectives", json!({})).await?["objectives"][0]["progress"],
        Value::Null
    );
    Ok(())
}

#[tokio::test]
async fn manual_messages_require_the_same_team_and_replies_must_reverse_participants() -> Answer<()>
{
    let (_tmp, d, g) = setup().await;
    let m = json!({"objective":g,"from":"a","to":"b","text":"Need evidence"});
    let first = call(&d, "message-send", m.clone()).await?;
    assert!(d.as_member(req("message-send", m), "a").await.is_err());
    for id in ["outside", "a", "owner", "missing"] {
        assert!(
            call(
                &d,
                "message-send",
                json!({"objective":g,"from":"a","to":id,"text":"no"})
            )
            .await
            .is_err()
        );
    }
    assert!(
        call(
            &d,
            "message-send",
            json!({"objective":g,"from":"chief","to":"a","reply":first["id"],"text":"no"})
        )
        .await
        .is_err()
    );
    call(
        &d,
        "message-send",
        json!({"objective":g,"from":"b","to":"a","reply":first["id"],"text":"No data"}),
    )
    .await?;
    let history = call(&d, "message-list", json!({"objective":g,"agent":"chief"})).await?;
    assert_eq!(history, json!([]));
    call(
        &d,
        "permission",
        json!({"scope":"agent","id":"a","capability":"Role memory","allow":"false","version":"0"}),
    )
    .await?;
    assert!(
        call(
            &d,
            "message-send",
            json!({"objective":g,"from":"b","to":"a","text":"no"})
        )
        .await
        .is_err()
    );
    Ok(())
}

#[tokio::test]
async fn group_chat_reaches_every_teammate_and_only_the_lead_posts_the_final_plan() -> Answer<()> {
    let (_tmp, d, g) = setup().await;
    let post =
        |from: &str, to: &str, text: &str| json!({"objective":g,"from":from,"to":to,"text":text});
    let opened = call(
        &d,
        "message-send",
        post("owner", "team", "What should we test first?"),
    )
    .await?;
    for (from, to) in [("owner", "a"), ("outside", "team"), ("team", "a")] {
        assert!(
            call(&d, "message-send", post(from, to, "no"))
                .await
                .is_err()
        );
    }
    let mut reply = post("a", "team", "Compare last week's cases.");
    reply["reply"] = opened["id"].clone();
    let idea = call(&d, "message-send", reply.clone()).await?;
    // Nobody answers their own group message. A direct reply cannot cite it
    // unless it goes to the author.
    reply["reply"] = idea["id"].clone();
    assert!(call(&d, "message-send", reply).await.is_err());
    let mut aside = post("b", "chief", "Which week?");
    aside["reply"] = idea["id"].clone();
    assert!(call(&d, "message-send", aside.clone()).await.is_err());
    aside["to"] = json!("a");
    call(&d, "message-send", aside).await?;

    let agreed = format!(
        "A reviews facts, then B compares evidence. {}",
        "x".repeat(2000)
    );
    let mut plan = post("a", "team", &agreed);
    plan["plan"] = json!("true");
    assert!(call(&d, "message-send", plan.clone()).await.is_err());
    plan["from"] = json!("chief");
    plan["to"] = json!("a");
    assert!(call(&d, "message-send", plan.clone()).await.is_err());
    plan["to"] = json!("team");
    plan["text"] = json!("x".repeat(4001));
    assert!(call(&d, "message-send", plan.clone()).await.is_err());
    plan["plan"] = json!("yes");
    assert!(call(&d, "message-send", plan.clone()).await.is_err());
    plan["plan"] = json!("true");
    plan["text"] = json!(agreed);
    let settled = call(&d, "message-send", plan).await?;
    assert!(
        call(&d, "message-send", post("chief", "team", &"y".repeat(1201)))
            .await
            .is_err()
    );
    let view = call(&d, "objectives", json!({})).await?["objectives"][0].clone();
    assert_eq!(view["plan"]["id"], settled["id"]);
    assert_eq!(view["plan"]["from"], "chief");
    assert_eq!(view["messages"][0].get("plan"), None);
    let seen = call(&d, "message-list", json!({"objective":g,"agent":"b"})).await?;
    assert_eq!(seen.as_array().unwrap().len(), 4);

    // A teammate who never took part reads the whole discussion and plan.
    enable(&d, &g, "b", "2").await?;
    d.tick(W).await?;
    d.tick(W).await?;
    let picking = status(&d, "b").await["selection"].clone();
    let run = call(&d, "state", json!({"view":"run","record":picking})).await?;
    let input = run["runs"][0]["input"].as_str().unwrap();
    for expected in [
        "What should we test first?",
        "Compare last week's cases.",
        "A reviews facts, then B compares evidence.",
        "current final plan",
        "Only the lead chief posts the final plan",
    ] {
        assert!(input.contains(expected), "{expected}");
    }
    choose(&d,"b",json!({"task":null,"reason":"The plan covers my part","messages":[{"to":"team","text":"I can start on the evidence.","reply":settled["id"]}]})).await?;
    d.tick(W).await?;
    let thread = call(&d, "message-list", json!({"objective":g})).await?;
    assert_eq!(thread[4]["from"], "b");
    assert_eq!(thread[4]["to"], "team");
    assert_eq!(thread[4]["reply"], settled["id"]);
    assert_eq!(thread[4]["run"], picking);
    assert_eq!(d.tick(W).await?, "idle");

    // An owner question wakes the idle teammate. A teammate's own decision
    // cannot replace the lead's plan.
    call(
        &d,
        "message-send",
        post("owner", "team", "Anything missing?"),
    )
    .await?;
    assert_eq!(d.tick(W).await?, "selection");
    d.tick(W).await?;
    choose(&d,"b",json!({"task":null,"reason":"Override","messages":[{"to":"team","text":"B decides everything.","plan":true}]})).await?;
    d.tick(W).await?;
    assert_eq!(status(&d, "b").await["state"], "blocked");
    assert_eq!(
        call(&d, "message-list", json!({"objective":g}))
            .await?
            .as_array()
            .unwrap()
            .len(),
        6
    );

    // The lead revises the plan from its own decision.
    let planning =
        call(&d, "objectives", json!({})).await?["objectives"][0]["steps"][0]["run_id"].clone();
    call(&d, "cancel", json!({"id":planning})).await?;
    enable(&d, &g, "chief", "1").await?;
    d.tick(W).await?;
    d.tick(W).await?;
    let deciding = status(&d, "chief").await["selection"].clone();
    let run = call(&d, "state", json!({"view":"run","record":deciding})).await?;
    let input = run["runs"][0]["input"].as_str().unwrap();
    assert!(input.contains("You are the lead") && input.contains("Anything missing?"));
    choose(&d,"chief",json!({"task":null,"reason":"Evidence first","messages":[{"to":"team","text":"Revised: B compares evidence first.","plan":true}]})).await?;
    d.tick(W).await?;
    let view = call(&d, "objectives", json!({})).await?["objectives"][0].clone();
    assert_eq!(view["plan"]["text"], "Revised: B compares evidence first.");
    assert_eq!(view["plan"]["run"], deciding);
    assert_eq!(view["progress"], Value::Null);
    let state = call(&d, "state", json!({})).await?;
    assert!(
        state["tasks"]
            .as_array()
            .unwrap()
            .iter()
            .filter(|t| t["id"].as_str().unwrap().starts_with('T'))
            .all(|t| t["status"] == "open")
    );
    Ok(())
}

#[tokio::test]
async fn withdrawn_work_costs_no_run_and_reopening_it_is_actionable() -> Answer<()> {
    let (_tmp, d, g) = setup().await;
    enable(&d, &g, "a", "3").await?;
    d.tick(W).await?;
    d.tick(W).await?;
    choose(&d, "a", json!({"task":null,"reason":"Blocked"})).await?;
    d.tick(W).await?;
    let prior = status(&d, "a").await;
    let claim = json!({"task":"T2","agent":"b"});
    call(&d, "claim", claim.clone()).await?;
    d.tick(W).await?;
    assert_eq!(d.tick(W).await?, "idle");
    assert_eq!(status(&d, "a").await, prior);
    call(&d, "release", claim).await?;
    assert_eq!(d.tick(W).await?, "selection");
    assert_ne!(status(&d, "a").await["selection"], prior["selection"]);
    Ok(())
}

async fn measure_setup() -> (tempfile::TempDir, Desk, String, Value) {
    let (dir, d, g) = setup().await;
    let path = dir.path().join("aggregate.json");
    std::fs::write(&path, r#"{"completed":9,"private":"never copy this"}"#).unwrap();
    let grant = json!({"id":"conversion","objective":g,"agent":"a","description":"Measure completions",
        "confirm":"local","complete":"true","recipe":json!({"metric":"completed","baseline":4,"target":8,"comparison":"gte","tool":{"kind":"measure","path":path,"pointer":"/completed"}}).to_string()});
    (dir, d, g, grant)
}

async fn selected_run(d: &Desk, g: &str) -> Answer<Value> {
    enable(d, g, "a", "1").await?;
    d.tick(W).await?;
    d.tick(W).await?;
    choose(d, "a", json!({"task":"T2","reason":"Compare completion"})).await?;
    d.tick(W).await?;
    d.tick(W).await?;
    let run = status(d, "a").await["run"].clone();
    let view = call(d, "state", json!({"view":"run","record":run})).await?;
    let input = view["runs"][0]["input"].as_str().unwrap();
    assert!(
        input.contains("conversion")
            && !input.contains("aggregate.json")
            && !input.contains("never copy this")
    );
    Ok(run)
}

#[tokio::test]
async fn harness_measures_completes_and_learns_once_across_restart() -> Answer<()> {
    let (dir, d, g, grant) = measure_setup().await;
    assert!(
        d.as_member(req("harness-grant", grant.clone()), "a")
            .await
            .is_err()
    );
    call(&d, "harness-grant", grant.clone()).await?;
    assert!(call(&d, "harness-grant", grant).await.is_err());
    let run = selected_run(&d, &g).await?;
    call(&d,"result",json!({"id":run,"text":json!({"tool":"conversion","hypothesis":"Higher completion"}).to_string()})).await?;
    drop(d);
    let d = Desk::at(dir.path().into(), || NOW + 5).await?;
    d.tick(W).await?;
    d.tick(W).await?;
    let list = call(&d, "experiment-list", json!({"objective":g})).await?;
    assert_eq!(list.as_array().unwrap().len(), 1);
    let record = &list[0];
    assert_eq!(record["status"], "passed", "{list}");
    assert_eq!(record["observed"], "9");
    assert_eq!(record["baseline"], "4");
    assert_eq!(record["completed"], true);
    assert_eq!(record["run"], run);
    let remember = json!({"id":record["id"],"scope":"shared","confirm":"remember"});
    call(&d, "harness-learn", remember.clone()).await?;
    assert!(call(&d, "harness-learn", remember).await.is_err());
    let notes = call(&d, "state", json!({})).await?["notes"].clone();
    assert!(
        notes
            .as_array()
            .unwrap()
            .iter()
            .any(|n| n["scope"] == "shared" && n["text"] == record["lesson"])
    );
    assert!(
        call(&d, "execution-recover", json!({"id":record["id"]}))
            .await
            .is_err()
    );
    assert_eq!(
        call(&d, "experiment-results", json!({"id":record["id"]})).await?,
        *record
    );
    assert_eq!(
        call(&d, "harness-capabilities", json!({"agent":"a"})).await?,
        json!([])
    );
    let watch = call(&d, "objective-watch", json!({"id":g})).await?;
    assert_eq!(watch["activity"]["completed_tasks"], 1);
    assert!(watch["progress"].is_null());
    enable(&d, &g, "a", "1").await?;
    d.tick(W).await?;
    let next = status(&d, "a").await;
    let input = call(
        &d,
        "state",
        json!({"view":"run","record":next["selection"]}),
    )
    .await?;
    assert!(
        input["runs"][0]["input"]
            .as_str()
            .unwrap()
            .contains("completed measured 9")
    );
    Ok(())
}

#[tokio::test]
async fn harness_missing_driver_holds_one_receipt_across_restart() -> Answer<()> {
    use sha2::{Digest, Sha256};
    let (dir, d, g, mut grant) = measure_setup().await;
    let path = dir.path().join("offline.exe");
    // The pinned file disappears before dispatch. No subprocess may run.
    let bytes = b"offline fixture";
    std::fs::write(&path, bytes).unwrap();
    let hash = format!("{:x}", Sha256::digest(bytes));
    let recipe = json!({
        "metric":"completed","comparison":"gte","target":8,
        "tool":{"kind":"bridge","capability":"test","target":"local-suite",
            "executable":path,"sha256":hash,"artifact":hash}
    });
    grant["recipe"] = Value::String(recipe.to_string());
    call(&d, "harness-grant", grant).await?;
    let run = selected_run(&d, &g).await?;
    std::fs::remove_file(path).unwrap();
    let text = json!({"tool":"conversion","hypothesis":"Higher completion"}).to_string();
    call(&d, "result", json!({"id":run,"text":text})).await?;
    d.tick(W).await?;
    let first = call(&d, "execution-list", json!({})).await?;
    assert_eq!(first[0]["status"], "checking");
    let id = json!({"id":first[0]["id"]});
    drop(d);
    let d = Desk::at(dir.path().into(), || NOW + 5).await?;
    for attempt in 0..2 {
        if attempt == 1 {
            call(&d, "execution-recover", id.clone()).await?;
        }
        d.tick(W).await?;
        let held = call(&d, "execution-list", json!({})).await?;
        assert_eq!(held.as_array().unwrap().len(), 1);
        assert_eq!(held[0]["id"], id["id"]);
        assert_eq!(held[0]["status"], "needs_reconciliation");
        assert_eq!(held[0]["completed"], false);
        assert_eq!(held[0]["evidence"], "");
    }
    call(&d, "harness-revoke", json!({"id":"conversion"})).await?;
    assert!(call(&d, "execution-recover", id).await.is_err());
    Ok(())
}

#[tokio::test]
async fn harness_rejects_replaced_grants_and_injected_fields() -> Answer<()> {
    for replace in [true, false] {
        let (_dir, d, g, grant) = measure_setup().await;
        call(&d, "harness-grant", grant.clone()).await?;
        let run = selected_run(&d, &g).await?;
        let mut proposal = json!({"tool":"conversion","hypothesis":"More"});
        if replace {
            call(&d, "harness-revoke", json!({"id":"conversion"})).await?;
            call(&d, "harness-grant", grant).await?;
        } else {
            proposal["command"] = json!("untrusted")
        }
        call(&d, "result", json!({"id":run,"text":proposal.to_string()})).await?;
        d.tick(W).await?;
        let status = call(&d, "harness-status", json!({})).await?;
        assert_eq!(status["grants"][0]["remaining"], 1);
        assert_eq!(status["executions"][0]["status"], "denied");
        assert_eq!(status["executions"][0]["completed"], false);
    }
    Ok(())
}

#[tokio::test]
async fn harness_failure_isolated_to_granted_agent_and_never_credits_progress() -> Answer<()> {
    let (dir, d, g, grant) = measure_setup().await;
    call(&d, "harness-grant", grant).await?;
    let run = selected_run(&d, &g).await?;
    std::fs::write(dir.path().join("aggregate.json"), r#"{"completed":2}"#).unwrap();
    call(&d,"result",json!({"id":run,"text":json!({"tool":"conversion","hypothesis":"Higher uptake"}).to_string()})).await?;
    call(&d, "pause-all", json!({})).await?;
    d.tick(W).await?;
    assert_eq!(call(&d, "execution-list", json!({})).await?, json!([]));
    call(&d, "resume", json!({})).await?;
    d.tick(W).await?;
    let result = call(&d, "execution-list", json!({"agent":"a"})).await?;
    assert_eq!(result[0]["status"], "failed");
    assert_eq!(result[0]["observed"], "2");
    assert_eq!(result[0]["completed"], false);
    assert_eq!(
        call(&d, "harness-capabilities", json!({"agent":"b"})).await?,
        json!([])
    );
    assert!(
        d.as_member(req("execution-inspect", json!({"id":result[0]["id"]})), "b")
            .await
            .is_err()
    );
    let board = call(&d, "objective-watch", json!({"id":g})).await?;
    assert!(board["progress"].is_null());
    assert_eq!(board["activity"]["completed_tasks"], 0);
    Ok(())
}

#[tokio::test]
async fn requested_wake_respects_existing_authorization() -> Answer<()> {
    let (_dir, d, g) = setup().await;
    assert!(call(&d, "objective-run", json!({"id":g})).await.is_err());
    enable(&d, &g, "a", "2").await?;
    d.tick(W).await?;
    d.tick(W).await?;
    choose(&d, "a", json!({"task":null,"reason":"Waiting on evidence"})).await?;
    d.tick(W).await?;
    assert_eq!(d.tick(W).await?, "idle");
    call(&d, "objective-run", json!({"id":g})).await?;
    assert!(call(&d, "objective-run", json!({"id":g})).await.is_err());
    d.tick(W).await?;
    assert_eq!(status(&d, "a").await["remaining"], 0);
    Ok(())
}
