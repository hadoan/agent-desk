use contracts::Request;
use engine::{Answer, Desk};
use serde_json::{Value, json};
use std::collections::BTreeSet;

fn request(workspace: &str, action: &str, args: Value) -> Request {
    Request {
        workspace: workspace.into(),
        action: action.into(),
        args: serde_json::from_value(args).unwrap(),
    }
}
#[tokio::test]
async fn builtin_methods_are_valid_snapshots_and_reach_the_offline_plan() -> Answer<()> {
    let tmp = tempfile::tempdir().unwrap();
    let desk = Desk::at(tmp.path().to_owned(), || 100).await?;
    let mut ids = BTreeSet::new();
    for template in [
        "blank",
        "solo",
        "existing",
        "marketing",
        "software",
        "personal",
        "demo",
    ] {
        desk.call(request(
            template,
            "init",
            json!({"template":template,"seed":"false"}),
        ))
        .await?;
        let state = desk.call(request(template, "state", json!({}))).await?;
        assert_eq!(state["tasks"], json!([]));
        assert_eq!(state["grants"], json!({}));
        assert!(
            state["schedules"]
                .as_array()
                .unwrap()
                .iter()
                .all(|s| s["enabled"] == false)
        );
        let skills = state["skills"].as_array().unwrap();
        if template == "blank" {
            assert!(skills.is_empty());
        }
        if template == "demo" {
            assert_eq!(skills.len(), 1);
        }
        for skill in skills.iter().filter(|s| s["id"] != "brief") {
            let id = skill["id"].as_str().unwrap();
            let bundled = planning::bundled_skill(id).unwrap();
            let validated = adapters::skills::author(bundled)?;
            assert_eq!(validated.name, id);
            assert_eq!(validated.files.len(), 1);
            assert_eq!(skill["digest"], validated.digest);
            assert_eq!(skill["path"], "");
            assert_eq!(skill["reviewed"], true);
            let meta = &state["manifests"][&validated.digest];
            assert_eq!(meta["origin"]["preset"], id);
            assert_eq!(meta["mode"], "adapted");
            assert!(meta["tools"].is_null());
            for heading in [
                "## Sources",
                "## Eligibility",
                "## Method",
                "## Verification and handoff",
                "## Offline check",
            ] {
                assert!(bundled.contains(heading), "{id} lacks {heading}");
            }
            ids.insert(id.to_owned());
        }
        for member in state["agents"].as_array().unwrap() {
            if member["kind"] == "human" {
                assert_eq!(member["skill"], "");
                continue;
            }
            assert_eq!(member["runtime"], "demo");
            let agent = member["id"].as_str().unwrap();
            let skill = skills.iter().find(|s| s["id"] == member["skill"]).unwrap();
            desk.call(request(
                template,
                "task",
                json!({"id":agent,"title":"Review synthetic evidence"}),
            ))
            .await?;
            desk.call(request(
                template,
                "claim",
                json!({"task":agent,"agent":agent}),
            ))
            .await?;
            let preview = desk
                .call(request(
                    template,
                    "preview",
                    json!({"agent":agent,"task":agent}),
                ))
                .await?;
            let input = preview["input"].as_str().unwrap();
            assert!(input.contains(skill["digest"].as_str().unwrap()));
            if skill["id"] == "brief" {
                assert!(input.contains(skill["text"].as_str().unwrap()));
                continue;
            }
            let (method, example) = skill["text"]
                .as_str()
                .unwrap()
                .split_once("\n## Offline check")
                .unwrap();
            assert!(input.contains(method.trim_end()));
            assert!(!input.contains("## Offline check"));
            assert!(!input.contains(example.trim()));
        }
    }
    assert_eq!(ids.len(), 17);
    Ok(())
}

#[tokio::test]
async fn optional_seats_and_exports_exclude_workspace_data() -> Answer<()> {
    let tmp = tempfile::tempdir().unwrap();
    let desk = Desk::at(tmp.path().to_owned(), || 100).await?;
    let mut team: Value =
        serde_json::from_str(include_str!("../../../templates/existing.json")).unwrap();
    let optional: Vec<Value> =
        serde_json::from_str(include_str!("../../../templates/optional-roles.json")).unwrap();
    team["roles"].as_array_mut().unwrap().extend(optional);
    desk.call(request(
        "expanded",
        "init",
        json!({"definition":team.to_string()}),
    ))
    .await?;
    let state = desk.call(request("expanded", "state", json!({}))).await?;
    assert_eq!(state["agents"].as_array().unwrap().len(), 18);
    assert_eq!(state["schedules"], json!([]));
    desk.call(request(
        "expanded",
        "note",
        json!({"id":"n","text":"Local private detail","scope":"private","status":"active"}),
    ))
    .await?;
    let exported = desk
        .call(request("expanded", "export-template", json!({})))
        .await?;
    let text = exported.as_str().unwrap();
    assert!(text.contains("engineering-support"));
    assert!(!text.contains("Local private detail"));
    assert!(!text.contains("eng-assistant"));
    assert!(!text.contains("reviewed"));
    desk.call(request("copy", "init", json!({"definition":text})))
        .await?;
    let copy = desk.call(request("copy", "state", json!({}))).await?;
    assert_eq!(copy["notes"], json!([]));
    assert_eq!(copy["grants"], json!({}));
    assert_eq!(copy["connections"], json!({}));
    assert!(
        copy["agents"]
            .as_array()
            .unwrap()
            .iter()
            .any(|a| a["skill"] == "qa-plan")
    );
    Ok(())
}
