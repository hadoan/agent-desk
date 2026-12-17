//! Portable templates carry structure and denials. Runtime evidence and
//! authority remain in the originating workspace.
use contracts::Request;
use engine::{Answer, Desk};
use serde_json::{Value, json};
use tempfile::TempDir;

fn req(workspace: &str, action: &str, args: Value) -> Request {
    Request {
        workspace: workspace.into(),
        action: action.into(),
        args: serde_json::from_value(args).unwrap(),
    }
}

async fn open(root: &TempDir) -> Answer<Desk> {
    Desk::at(root.path().to_owned(), || 1770000000).await
}

async fn state(d: &Desk, workspace: &str) -> Answer {
    d.call(req(workspace, "state", json!({}))).await
}

fn import(workspace: &str, definition: &Value) -> Request {
    req(
        workspace,
        "init",
        json!({"definition":definition.to_string()}),
    )
}

fn both() -> Value {
    json!({"workflows":"true","restrictions":"true"})
}

async fn export(d: &Desk, options: Value) -> Answer {
    let response = d.call(req("source", "export-template", options)).await?;
    let raw = response.as_str().unwrap();
    for private in [
        "private-marker",
        "sensitive-reviewer",
        "confidential-task",
        "source_digest",
        "recorded_by",
        "grants",
        "evidence",
        "failures",
        "fingerprint",
        "api_key=",
    ] {
        assert!(!raw.contains(private), "export contains {private}");
    }
    Ok(serde_json::from_str(raw).unwrap())
}

async fn claim(d: &Desk, workspace: &str, task: &str, agent: &str) -> Answer<()> {
    d.call(req(
        workspace,
        "task",
        json!({"id":task,"title":"Review synthetic records"}),
    ))
    .await?;
    d.call(req(workspace, "claim", json!({"task":task,"agent":agent})))
        .await?;
    Ok(())
}

async fn deny(d: &Desk, workspace: &str, scope: &str, id: &str, capability: &str) -> Answer<()> {
    let version = state(d, workspace).await?["policy"]["version"].to_string();
    d.call(req(
        workspace,
        "permission",
        json!({
            "scope":scope,"id":id,"capability":capability,"version":version,"allow":"false"
        }),
    ))
    .await?;
    Ok(())
}

async fn source(root: &TempDir) -> Answer<Desk> {
    let d = open(root).await?;
    for (action, args) in [
        ("init", json!({"template":"software"})),
        (
            "agent",
            json!({"id":"sensitive-reviewer","kind":"human","status":"active",
            "name":"private-marker name","goal":"api_key=private-marker"}),
        ),
        (
            "grant",
            json!({"id":"sensitive-reviewer","role":"reviewer"}),
        ),
        (
            "note",
            json!({"id":"internal","text":"private-marker note","scope":"private","status":"active"}),
        ),
    ] {
        d.call(req("source", action, args)).await?;
    }
    claim(&d, "source", "confidential-task", "cto").await?;
    let run = d
        .call(req(
            "source",
            "start",
            json!({
                "task":"confidential-task","agent":"cto","key":"private-marker-run"
            }),
        ))
        .await?;
    assert_eq!(d.tick("source").await?["status"], "succeeded");
    let graph = json!([
        {"id":"private-marker-review","title":"Private evidence","actor":"sensitive-reviewer"},
        {"id":"private-marker-work","title":"private-marker title","actor":"cto",
            "automation":"task_done","task":"confidential-task","after":["private-marker-review"]},
        {"id":"private-marker-result","title":"private-marker result","actor":"cto",
            "automation":"approved_run","task":"confidential-task","run":run["id"]},
        {"id":"private-marker-gate","title":"private-marker gate","actor":"owner","gate":true,
            "after":["private-marker-work","private-marker-result"]},
        {"id":"private-marker-branch","title":"private-marker branch","actor":"cpo",
            "when":"rejected","after":["private-marker-gate"]}
    ]);
    d.call(req(
        "source",
        "flow_create",
        json!({"name":"private-marker graph","steps":graph.to_string()}),
    ))
    .await?;
    d.call(req("source","flow_advance",json!({
        "id":"flow-1","revision":"1","step":"private-marker-review","decision":"done","evidence":"private-marker proof"
    }))).await?;
    deny(&d, "source", "workspace", "*", "Manual handoff").await?;
    deny(&d, "source", "agent", "cto", "Draft offline").await?;
    deny(&d, "source", "skill", "product-delivery", "Draft offline").await?;
    Ok(d)
}

#[tokio::test]
async fn portability_is_owner_only_opt_in_and_does_not_change_the_source() -> Answer<()> {
    let root = tempfile::tempdir().unwrap();
    let d = source(&root).await?;
    let before = state(&d, "source").await?;
    assert_eq!(
        before["board"]["flows"][0]["steps"][0]["evidence"],
        "private-marker proof"
    );
    for options in [json!({}), both()] {
        assert!(
            d.as_member(
                req("source", "export-template", options),
                "sensitive-reviewer"
            )
            .await
            .is_err()
        );
    }
    let v1 = export(&d, json!({})).await?;
    assert_eq!(v1["version"], 1);
    assert_eq!(
        export(&d, json!({"workflows":"false","restrictions":"false"})).await?,
        v1
    );
    for options in [json!({"workflows":"yes"}), json!({"restrictions":"1"})] {
        assert!(
            d.call(req("source", "export-template", options))
                .await
                .is_err()
        );
    }
    assert!(v1.get("workflows").is_none());
    assert!(v1.get("restrictions").is_none());
    d.call(import("plain", &v1)).await?;
    let plain = state(&d, "plain").await?;
    assert_eq!(plain["board"]["flows"], json!([]));
    assert_eq!(plain["policy"]["restrictions"], json!([]));

    for (target, options, flows, denials) in [
        ("shapes", json!({"workflows":"true"}), 1, 0),
        ("limits", json!({"restrictions":"true"}), 0, 3),
        ("combined", both(), 1, 3),
    ] {
        let definition = export(&d, options).await?;
        assert_eq!(definition["version"], 2);
        assert!(
            !definition
                .to_string()
                .contains(before["runs"][0]["id"].as_str().unwrap())
        );
        let preview = d
            .call(req(
                target,
                "template-preview",
                json!({
                    "template":"personal","definition":definition.to_string()
                }),
            ))
            .await?;
        assert!(state(&d, target).await.is_err());
        d.call(import(target, &definition)).await?;
        let copy = state(&d, target).await?;
        if flows > 0 {
            assert_eq!(preview["workflows"], copy["board"]["flows"]);
        }
        if denials > 0 {
            assert_eq!(preview["restrictions"], copy["policy"]["restrictions"]);
        }
        assert_eq!(copy["board"]["flows"].as_array().unwrap().len(), flows);
        assert_eq!(
            copy["policy"]["restrictions"].as_array().unwrap().len(),
            denials
        );
        assert_eq!(copy["board"]["workspace"], target);
        for field in ["notes", "tasks", "runs", "messages", "attempts"] {
            assert_eq!(copy[field], json!([]), "{field}");
        }
        for map in ["grants", "connections", "skillBindings"] {
            assert_eq!(copy[map], json!({}), "{map}");
        }
        assert!(
            copy["schedules"]
                .as_array()
                .unwrap()
                .iter()
                .all(|s| s["enabled"] == false && s["task"] == "")
        );
    }
    assert_eq!(state(&d, "source").await?, before);
    Ok(())
}

fn assert_draft(flow: &Value) {
    assert_eq!(flow["status"], "draft");
    assert_eq!(flow["name"], "Workflow 1");
    let steps = flow["steps"].as_array().unwrap();
    assert_eq!(steps.len(), 5);
    for (index, step) in steps.iter().enumerate() {
        assert_eq!(step["title"], format!("Step {}", index + 1));
        assert_eq!(step["status"], "waiting");
        for field in ["evidence", "task", "run", "source_digest", "recorded_by"] {
            assert_eq!(step[field], "", "{field}");
        }
        assert_eq!(step["failures"], json!([]));
        assert_eq!(step["updated"], 0);
    }
    assert_eq!(steps[0]["actor"], "seat-3");
    assert_eq!(steps[1]["actor"], "seat-1");
    assert_eq!(steps[1]["automation"], "task_done");
    assert_eq!(steps[1]["after"], json!([steps[0]["id"]]));
    assert_eq!(steps[2]["automation"], "approved_run");
    assert_eq!(steps[3]["after"], json!([steps[1]["id"], steps[2]["id"]]));
    assert_eq!(steps[3]["actor"], "owner");
    assert_eq!(steps[3]["gate"], true);
    assert_eq!(steps[4]["after"], json!([steps[3]["id"]]));
    assert_eq!(steps[4]["when"], "rejected");
    assert_eq!(steps[4]["actor"], "seat-2");
}

async fn denied_runs(d: &Desk) -> Answer<()> {
    for agent in ["seat-1", "seat-2"] {
        let command = req(
            "copy",
            "start",
            json!({"task":agent,"agent":agent,"key":agent}),
        );
        assert_eq!(d.call(command).await.unwrap_err(), "run permission denied");
    }
    assert_eq!(state(d, "copy").await?["runs"], json!([]));
    Ok(())
}

#[tokio::test]
async fn restart_and_restore_preserve_waiting_drafts_and_effective_denials() -> Answer<()> {
    let root = tempfile::tempdir().unwrap();
    let d = source(&root).await?;
    let definition = export(&d, both()).await?;
    d.call(import("copy", &definition)).await?;
    for agent in ["seat-1", "seat-2"] {
        claim(&d, "copy", agent, agent).await?;
    }
    drop(d);
    let d = open(&root).await?;
    let copy = state(&d, "copy").await?;
    let draft = &copy["board"]["flows"][0];
    assert_draft(draft);
    assert_eq!(copy["policy"]["restrictions"], definition["restrictions"]);
    assert!(
        copy["policy"]["restrictions"]
            .as_array()
            .unwrap()
            .contains(&json!({"scope":"agent","id":"seat-1","capability":"Draft offline"}))
    );
    denied_runs(&d).await?;
    assert_eq!(
        d.call(req("copy", "brief", json!({}))).await?["decision"],
        ""
    );
    for (i, decision) in [(0, "done"), (3, "approve")] {
        let command = req(
            "copy",
            "flow_advance",
            json!({
                "id":draft["id"],"revision":draft["revision"].to_string(),"step":draft["steps"][i]["id"],
                "decision":decision,"evidence":"No recycled authority"
            }),
        );
        assert!(d.call(command).await.is_err());
    }
    let backup = d.call(req("copy", "backup", json!({}))).await?;
    deny(&d, "copy", "workspace", "*", "Shared memory").await?;
    d.call(req(
        "copy",
        "restore",
        json!({"id":backup["id"],"confirm":"copy"}),
    ))
    .await?;
    d.call(req("copy", "resume", json!({}))).await?;
    d.tick("copy").await?;
    denied_runs(&d).await?;
    let restored = state(&d, "copy").await?;
    assert_eq!(
        restored["policy"]["restrictions"].as_array().unwrap().len(),
        4
    );
    assert_draft(&restored["board"]["flows"][0]);
    let steps = json!([{"id":"check","actor":"owner","title":"New local decision","gate":true}]);
    d.call(req(
        "copy",
        "flow_create",
        json!({"name":"Fresh review","steps":steps.to_string()}),
    ))
    .await?;
    let active = state(&d, "copy").await?;
    assert_draft(&active["board"]["flows"][0]);
    let local = &active["board"]["flows"][1];
    assert_ne!(draft["id"], local["id"]);
    assert_eq!(local["steps"][0]["status"], "ready");
    d.call(req(
        "copy",
        "flow_advance",
        json!({
            "id":local["id"],"revision":local["revision"].to_string(),"step":"check",
            "decision":"approve","evidence":"Fresh owner review"
        }),
    ))
    .await?;
    let completed = state(&d, "copy").await?;
    assert_draft(&completed["board"]["flows"][0]);
    assert_eq!(completed["board"]["flows"][1]["status"], "completed");
    Ok(())
}

#[tokio::test]
async fn unsupported_private_restrictions_fail_closed_only_when_selected() -> Answer<()> {
    for (scope, id) in [
        ("task", "confidential-task"),
        ("skill", "private-marker-method"),
    ] {
        let root = tempfile::tempdir().unwrap();
        let d = source(&root).await?;
        if scope == "skill" {
            d.call(req("source","skill",json!({
                "id":id,"text":"---\nname: evidence\ndescription: Check files\n---\nprivate-marker body"
            }))).await?;
        }
        deny(&d, "source", scope, id, "Manual handoff").await?;
        assert!(
            d.call(req("source", "export-template", both()))
                .await
                .is_err()
        );
        assert!(
            d.call(req(
                "source",
                "export-template",
                json!({"restrictions":"true"})
            ))
            .await
            .is_err()
        );
        assert_eq!(export(&d, json!({})).await?["version"], 1);
        assert_eq!(export(&d, json!({"workflows":"true"})).await?["version"], 2);
    }
    Ok(())
}

#[tokio::test]
async fn untrusted_template_cannot_install_live_state_or_foreign_targets() -> Answer<()> {
    let root = tempfile::tempdir().unwrap();
    let d = source(&root).await?;
    let valid = export(&d, both()).await?;
    // Replacing an agent by a human must not silently discard its denial.
    let mut converted = import("blocked", &valid);
    converted
        .args
        .insert("seats".into(), json!({"seat-1":"human"}).to_string());
    assert!(d.call(converted).await.is_err());
    for (i, rule) in [
        json!({"scope":"task","id":"confidential-task","capability":"Draft offline"}),
        json!({"scope":"agent","id":"cto","capability":"Draft offline"}),
        json!({"scope":"skill","id":"private-method","capability":"Shared memory"}),
        json!({"scope":"workspace","id":"*","capability":"unknown"}),
        json!({"scope":"workspace","id":"*","capability":"Draft offline","allow":true}),
    ]
    .into_iter()
    .enumerate()
    {
        let mut bad = valid.clone();
        bad["restrictions"] = json!([rule]);
        assert!(d.call(import("blocked", &bad)).await.is_err(), "rule {i}");
    }
    for (field, value) in [
        ("actor", json!("foreign-user")),
        ("task", json!("confidential-task")),
        ("run", json!("foreign-run")),
        ("status", json!("done")),
        ("evidence", json!("forged")),
        ("after", json!(["unknown"])),
        ("gate", json!(true)),
    ] {
        let mut bad = valid.clone();
        bad["workflows"][0]["steps"][0][field] = value;
        assert!(d.call(import("blocked", &bad)).await.is_err(), "{field}");
    }
    let mut bad = valid.clone();
    bad["grants"] = json!({"seat-3":"reviewer"});
    assert!(d.call(import("blocked", &bad)).await.is_err());
    let mut smuggled = valid.clone();
    smuggled["version"] = json!(1);
    assert!(
        d.call(req(
            "blocked",
            "template-preview",
            json!({
                "template":"personal","definition":smuggled.to_string()
            })
        ))
        .await
        .is_err()
    );
    assert!(d.call(import("blocked", &smuggled)).await.is_err());
    assert!(state(&d, "blocked").await.is_err());
    d.call(import("blocked", &valid)).await?;
    assert_draft(&state(&d, "blocked").await?["board"]["flows"][0]);
    Ok(())
}

#[tokio::test]
async fn normalized_draft_stays_inert_while_a_separate_instance_advances() -> Answer<()> {
    let root = tempfile::tempdir().unwrap();
    let d = open(&root).await?;
    let roles: Vec<_> = (0..128)
        .map(|i| {
            json!({
                "id":format!("role-{i}"), "kind":"agent","role":"Assistant","times":[],
                "manager":"owner","goal":"","department":""
            })
        })
        .collect();
    let steps = json!([
        {"id":"review","title":"Review","actor":"owner","gate":true}
    ]);
    let template = json!({
        "version":2,"roles":roles,
        "workflows":[{"name":"Reusable review","steps":steps}],
        "restrictions":[{"scope":"agent","id":"role-127","capability":"Scheduled runs"}]
    });
    d.call(import("team", &template)).await?;
    let window = |view: &str| req("team", "state", json!({"view":view}));
    let before = d.call(window("workflows")).await?;
    let draft = &before["board"]["flows"][0];
    assert_eq!(draft["status"], "draft");
    assert_eq!(
        d.call(window("dashboard")).await?["board"]["flows"],
        json!([])
    );
    let created = d
        .call(req(
            "team",
            "flow_create",
            json!({"name":"Local decision","steps":steps.to_string()}),
        ))
        .await?;
    assert_eq!(created["id"], "flow-2");
    drop(d);
    let reopened = open(&root).await?;
    let dashboard = reopened.call(window("dashboard")).await?;
    assert_eq!(dashboard["board"]["flows"].as_array().unwrap().len(), 1);
    assert_eq!(dashboard["board"]["flows"][0]["id"], "flow-2");
    reopened.call(req("team","flow_advance",json!({
        "id":"flow-2","step":"review","revision":"1","decision":"approve","evidence":"Checked in destination"
    }))).await?;
    let after = reopened.call(window("workflows")).await?;
    assert_eq!(&after["board"]["flows"][0], draft);
    assert_eq!(after["board"]["flows"][1]["status"], "completed");
    assert_eq!(
        reopened.call(window("settings")).await?["policy"]["restrictions"],
        template["restrictions"]
    );
    let exported = reopened
        .call(req("team", "export-template", both()))
        .await?;
    assert!(
        !exported
            .as_str()
            .unwrap()
            .contains("Checked in destination")
    );
    Ok(())
}
