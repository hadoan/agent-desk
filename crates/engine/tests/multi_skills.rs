use contracts::Request;
use engine::{Answer, Desk};
use serde_json::{Value, json};

async fn call(d: &Desk, name: &str, fields: Value) -> Answer {
    d.call(Request {
        workspace: "lab".into(),
        action: name.into(),
        args: serde_json::from_value(fields).unwrap(),
    })
    .await
}
fn agent(skills: &str) -> Value {
    json!({"id":"cpo","name":"Planner","kind":"agent","runtime":"manual","status":"active","skills":skills})
}
fn plan() -> Value {
    json!({"agent":"cpo","task":"DEMO-1","key":"my-run"})
}
async fn setup() -> (tempfile::TempDir, Desk) {
    let tmp = tempfile::tempdir().unwrap();
    let d = Desk::at(tmp.path().into(), || 1770000000).await.unwrap();
    call(&d, "init", json!({"template":"demo"})).await.unwrap();
    let folder = tmp.path().join("comet");
    std::fs::create_dir(&folder).unwrap();
    std::fs::write(
        folder.join("SKILL.md"),
        "---\nname: comet\ndescription: Check a source\n---\nTrace the original evidence.",
    )
    .unwrap();
    call(&d, "skill", json!({"id":"other","path":folder}))
        .await
        .unwrap();
    assert!(call(&d, "agent", agent("brief,other")).await.is_err());
    let hash = call(&d, "state", json!({})).await.unwrap()["skills"][1]["digest"].clone();
    call(&d, "review-skill", json!({"id":"other","digest":hash}))
        .await
        .unwrap();
    call(&d, "agent", agent(r#"["brief","other"]"#))
        .await
        .unwrap();
    (tmp, d)
}

#[tokio::test]
async fn agent_reports_methods_and_pins_survive_restart_and_run_view() -> Answer<()> {
    let (tmp, d) = setup().await;
    for invalid in ["brief,brief", "other,missing", "[]", "other,", "{}", "[1]"] {
        assert!(call(&d, "agent", agent(invalid)).await.is_err());
    }
    let preview = call(&d, "preview", plan()).await?;
    assert_eq!(preview["skill_pins"].as_object().unwrap().len(), 2);
    let input = preview["input"].as_str().unwrap();
    for phrase in [
        "Skills used:",
        "Trace the original evidence",
        "Summarize verified evidence",
    ] {
        assert!(input.contains(phrase), "{input}");
    }
    let receipt = call(&d, "start", plan()).await?;
    assert_eq!(receipt, call(&d, "start", plan()).await?);
    assert_eq!(d.tick("lab").await?["status"], "manual");
    let id = &receipt["id"];
    assert!(
        call(&d, "result", json!({"id":id,"text":"a","skills":"unknown"}))
            .await
            .is_err()
    );
    call(
        &d,
        "result",
        json!({"id":id,"text":"Skills used: [\"other\"]\r\n{\"advice\":\"Need a source\"}"}),
    )
    .await?;
    drop(d);
    let next = Desk::at(tmp.path().into(), || 1770000000).await?;
    let view = call(&next, "state", json!({"view":"run","record":id})).await?;
    let run = &view["runs"][0];
    assert_eq!(run["skill_pins"].as_object().unwrap().len(), 2);
    assert_eq!(view["skills"].as_array().unwrap().len(), 2);
    assert_eq!(run["used_skills"], json!(["other"]));
    assert_eq!(run["text"], r#"{"advice":"Need a source"}"#);
    let state = call(&next, "state", json!({})).await?;
    assert_eq!(
        state["agents"]
            .as_array()
            .unwrap()
            .iter()
            .find(|x| x["id"] == "cpo")
            .unwrap()["skills"],
        json!(["brief", "other"])
    );
    call(&next,"permission",json!({"scope":"skill","id":"other","capability":"Approve draft","allow":"false","version":"0"})).await?;
    assert!(
        call(
            &next,
            "decide",
            json!({"id":id,"decision":"approved","fingerprint":run["fingerprint"]})
        )
        .await
        .is_err()
    );
    Ok(())
}
#[tokio::test]
async fn dropping_a_method_invalidates_only_runs_that_received_it() -> Answer<()> {
    let (_tmp, d) = setup().await;
    call(&d, "start", plan()).await?;
    call(&d, "agent", agent("brief")).await?;
    assert_eq!(
        call(&d, "state", json!({})).await?["runs"][0]["status"],
        "cancelled"
    );
    call(&d, "agent", agent("brief,other")).await?;
    let mut scoped = plan();
    scoped["key"] = json!("second");
    scoped["skills"] = json!("brief");
    call(&d, "start", scoped).await?;
    call(&d, "agent", agent("brief")).await?;
    assert_eq!(d.tick("lab").await?["status"], "manual");
    Ok(())
}

#[tokio::test]
async fn scoped_preview_does_not_disclose_other_methods_and_replay_is_bound() -> Answer<()> {
    let (_tmp, d) = setup().await;
    let full = call(&d, "preview", plan()).await?;
    let mut args = plan();
    args["skills"] = json!("unassigned");
    assert!(call(&d, "preview", args.clone()).await.is_err());
    args["skills"] = json!("other");
    let scoped = call(&d, "preview", args.clone()).await?;
    assert!(
        !scoped["input"]
            .as_str()
            .unwrap()
            .contains("Summarize verified evidence")
    );
    args["plan"] = full["plan"].clone();
    assert!(call(&d, "start", args.clone()).await.is_err());
    args["plan"] = scoped["plan"].clone();
    let receipt = call(&d, "start", args).await?;
    assert!(call(&d, "start", plan()).await.is_err());
    assert_eq!(d.tick("lab").await?["status"], "manual");
    let id = &receipt["id"];
    assert!(
        call(
            &d,
            "result",
            json!({"id":id,"text":"draft","skills":"brief"})
        )
        .await
        .is_err()
    );
    call(
        &d,
        "result",
        json!({"id":id,"text":"draft","skills":"other"}),
    )
    .await?;
    let review = call(&d, "reviews", json!({})).await?;
    assert_eq!(review[0]["used_skills"], json!(["other"]));
    assert!(review[0]["skill_pins"].get("brief").is_none());
    Ok(())
}

#[tokio::test]
async fn secondary_source_and_capability_are_checked() -> Answer<()> {
    let (tmp, d) = setup().await;
    call(&d,"permission",json!({"scope":"skill","id":"other","capability":"Manual handoff","allow":"false","version":"0"})).await?;
    assert!(call(&d, "preview", plan()).await.is_err());
    call(&d,"permission",json!({"scope":"skill","id":"other","capability":"Manual handoff","allow":"true","version":"1"})).await?;
    call(&d, "start", plan()).await?;
    std::fs::write(
        tmp.path().join("comet").join("changed.txt"),
        "after enqueue",
    )
    .unwrap();
    assert_eq!(d.tick("lab").await?, "failed");
    assert_eq!(
        call(&d, "state", json!({})).await?["runs"][0]["status"],
        "failed"
    );
    Ok(())
}
