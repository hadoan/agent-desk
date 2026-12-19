//! Only substitute the external operation. Authorize and persist through the
//! real engine, including isolated databases and concurrent consumption.
use super::*;
const NOW: i64 = 1770000000;
const W: &str = "subscription";
fn fields(value: Value) -> Args {
    serde_json::from_value(value).unwrap()
}
fn request(action: &str, data: Value) -> Request {
    Request {
        workspace: W.into(),
        action: action.into(),
        args: fields(data),
    }
}
async fn sample() -> Answer<(tempfile::TempDir, Desk, String)> {
    sample_for("demo").await
}
async fn sample_for(template: &str) -> Answer<(tempfile::TempDir, Desk, String)> {
    let dir = tempfile::tempdir().unwrap();
    let d = Desk::at(dir.path().into(), || NOW).await?;
    d.call(request("init", json!({"template":template})))
        .await?;
    if template == "solo" {
        d.call(request("agent", json!({"id":"cpo","name":"Product","kind":"agent","runtime":"manual","status":"active","skills":"product-delivery,brief"}))).await?;
    }
    let (mut c, v) = d.load(W).await?.unwrap();
    c.bind_codex("cpo", &"a".repeat(64), "default");
    c.data
        .agents
        .iter_mut()
        .find(|x| x.id == "cpo")
        .unwrap()
        .runtime = CODEX.into();
    d.save(W, v, &mut c, "codex-connect", "owner", NOW).await?;
    let start = request(
        "start",
        json!({"agent":"cpo","runtime":"codex","task":"DEMO-1","key":"first"}),
    );
    let created = d.call(start.clone()).await?;
    assert_eq!(d.call(start).await?, created);
    let id = created["id"].as_str().unwrap().to_owned();
    assert_eq!(d.tick(W).await?, "idle");
    let (c, _) = d.load(W).await?.unwrap();
    assert_eq!(c.data.runs[0].status, "manual");
    assert!(c.attempts.is_empty() && c.transmissions.is_empty());
    assert!(
        d.call(request("result", json!({"id":id,"text":"not generated"})))
            .await
            .is_err()
    );
    Ok((dir, d, id))
}
#[tokio::test]
async fn supervised_model_can_choose_a_non_primary_method_without_an_extra_send() -> Answer<()> {
    let (_tmp, d, id) = sample_for("solo").await?;
    let (c, v) = d.load(W).await?.unwrap();
    let approval = consent(&c, &id)?;
    send(&d, c, v, &approval, |input, flag| {
        assert!(input.contains("Skills used:") && input.contains("product-delivery"));
        assert!(!input.contains("## Offline check"));
        let mut output = complete(input, flag)?;
        output.text = "Skills used: [\"brief\"]\nReview the calendar.".into();
        Ok(output)
    })
    .await?;
    let state = finish(&d).await?;
    let r = &state.data.runs[0];
    assert_eq!(r.text, "Review the calendar.");
    assert_eq!(r.used_skills.as_ref().unwrap(), &["brief"]);
    assert_eq!(r.skill_pins.as_ref().unwrap().len(), 2);
    assert_eq!(r.decision, "pending");
    assert_eq!(state.attempts.len(), 1);
    Ok(())
}
async fn selection_team(limit: &str) -> Answer<(tempfile::TempDir, Desk, Value)> {
    let (_tmp, d, id) = sample_for("solo").await?;
    d.call(request("cancel", json!({"id":id}))).await?;
    d.call(request("agent",json!({"id":"chief","name":"Lead","kind":"agent","runtime":"manual","status":"active","manager":"owner","skill":"brief"}))).await?;
    let (mut c, v) = d.load(W).await?.unwrap();
    c.data
        .agents
        .iter_mut()
        .find(|a| a.id == "cpo")
        .unwrap()
        .manager = "chief".into();
    d.save(W, v, &mut c, "agent", "owner", NOW).await?;
    d.call(request(
        "task",
        json!({"id":"evidence","title":"Review shared calendar usage"}),
    ))
    .await?;
    let board = d.call(request("objectives", json!({}))).await?;
    let mut args = json!({"lead":"chief","target":"2","metric":"trials","due":board["sunday"],"supervised":"true","limit":limit,"title":"Confirm demand"});
    let preview = d.call(request("objective-preview", args.clone())).await?;
    args["fingerprint"] = preview["fingerprint"].clone();
    args["confirm"] = json!("delegate");
    d.call(request("objective-launch", args)).await?;
    d.tick(W).await?;
    Ok((_tmp, d, preview))
}

#[tokio::test]
async fn supervised_choice_claims_and_messages_without_sending_the_followup() -> Answer<()> {
    let (_tmp, d, preview) = selection_team("4").await?;
    d.call(request(
        "autonomy-enable",
        json!({"objective":preview["id"],"agent":"cpo","limit":"1","confirm":"select"}),
    ))
    .await?;
    d.tick(W).await?;
    let (c, v) = d.load(W).await?.unwrap();
    let choice = c.selections(None)[0].selection.clone();
    let approval = consent(&c, &choice)?;
    send(&d,c,v,&approval,|input,flag|{
        assert!(input.contains("Eligible tasks"));
        let mut output=complete(input,flag)?;
        output.text=json!({"task":"evidence","reason":"Review usage","skills":["brief"],"messages":[{"to":"chief","text":"I will check coverage."}]}).to_string();
        Ok(output)
    }).await?;
    for _ in 0..200 {
        d.tick(W).await?;
        let (c, _) = d.load(W).await?.unwrap();
        let state = &c.selections(None)[0];
        if state.state == "claimed" {
            assert_eq!(state.task, "evidence");
            let work = c.data.runs.iter().find(|r| r.id == state.run).unwrap();
            assert_eq!(work.status, "manual");
            assert_eq!(c.transmissions.len(), 1);
            assert_eq!(
                d.call(request("message-list", json!({"objective":preview["id"]})))
                    .await?[0]["from"],
                "cpo"
            );
            return Ok(());
        }
        tokio::time::sleep(std::time::Duration::from_millis(20)).await;
    }
    Err("No selection".into())
}
async fn autonomous_turn(d: &Desk, id: &str, f: Fixture) -> Answer<()> {
    let (c, v) = d.load(W).await?.unwrap();
    assert!(c.autonomous_preview(id, NOW + 7200).is_ok());
    let now = (d.clock)();
    let preview = c.autonomous_preview(id, now)?;
    let dispatch = Dispatch {
        id: id.into(),
        preview,
        scheduled: false,
        guest: Some((SLOTS.acquire().await.unwrap(), Runner::Fixture(f))),
    };
    d.dispatch_draft(W, c, v, now, dispatch).await?;
    let (c, _) = d.load(W).await?.unwrap();
    assert!(c.autonomous_preview(id, NOW).is_err());
    Ok(())
}

async fn connected_team(
    limit: &str,
    confirm: &str,
) -> Answer<(tempfile::TempDir, Desk, Value, String)> {
    configured_team(limit, confirm, "1").await
}

async fn configured_team(
    limit: &str,
    confirm: &str,
    decisions: &str,
) -> Answer<(tempfile::TempDir, Desk, Value, String)> {
    let (_tmp, d, preview) = selection_team(limit).await?;
    let args = json!({"objective":preview["id"], "agents":"cpo,chief", "limit":decisions, "confirm":confirm});
    // A mixed group must leave no partial grant.
    assert!(
        d.call(request("autonomy-codex", args.clone()))
            .await
            .is_err()
    );
    let (mut c, v) = d.load(W).await?.unwrap();
    assert!(c.autonomy.is_empty());
    let lead = c
        .data
        .runs
        .iter()
        .find(|r| r.agent == "chief")
        .unwrap()
        .id
        .clone();
    c.data
        .runs
        .iter_mut()
        .find(|r| r.id == lead)
        .unwrap()
        .status = "cancelled".into();
    c.bind_codex("chief", &"b".repeat(64), "default");
    c.data
        .agents
        .iter_mut()
        .find(|a| a.id == "chief")
        .unwrap()
        .runtime = CODEX.into();
    d.save(W, v, &mut c, "codex-connect", "owner", NOW).await?;
    d.call(request("autonomy-codex", args)).await?;
    d.tick(W).await?;
    Ok((_tmp, d, preview, lead))
}

#[tokio::test]
async fn budget_mode_reconsiders_only_evidence_visible_to_the_idle_agent() -> Answer<()> {
    let (_tmp, d, preview, _) = configured_team("6", "codex-team-create", "budget").await?;
    d.call(request(
        "autonomy-disable",
        json!({"objective":preview["id"],"agent":"chief"}),
    ))
    .await?;
    let (c, _) = d.load(W).await?.unwrap();
    let first = c
        .selections(None)
        .into_iter()
        .find(|s| s.agent == "cpo")
        .unwrap()
        .selection;
    autonomous_turn(&d, &first, |_, _| {
        Ok(Draft {
            text: json!({"task":null,"reason":"Need observations"}).to_string(),
            ..Default::default()
        })
    })
    .await?;
    d.tick(W).await?;
    assert_eq!(d.tick(W).await?, "idle");
    for scope in ["private", "chief"] {
        d.call(request(
            "note",
            json!({"id":scope,"scope":scope,"text":"Unrelated","status":"active"}),
        ))
        .await?;
        assert_eq!(d.tick(W).await?, "idle");
    }
    d.call(request("note",json!({"id":"product-source","scope":"cpo","text":"Relevant observation","status":"active"}))).await?;
    assert_eq!(d.tick(W).await?, "selection");
    let (c, _) = d.load(W).await?.unwrap();
    let next = c
        .selections(None)
        .into_iter()
        .find(|s| s.agent == "cpo")
        .unwrap();
    assert_eq!(next.state, "choosing");
    assert_ne!(next.selection, first);
    let input = &c
        .data
        .runs
        .iter()
        .find(|r| r.id == next.selection)
        .unwrap()
        .input;
    assert!(input.contains("Relevant observation") && !input.contains("Unrelated"));
    autonomous_turn(&d, &next.selection, |_, _| {
        Ok(Draft {
            text: json!({"task":null,"reason":"No change in outcomes"}).to_string(),
            ..Default::default()
        })
    })
    .await?;
    d.tick(W).await?;
    d.call(request("note",json!({"id":"product-source","scope":"cpo","text":"Relevant observation","status":"active","version":"1"}))).await?;
    assert_eq!(d.tick(W).await?, "idle");
    d.call(request("note",json!({"id":"product-source","scope":"cpo","text":"Material change","status":"active","version":"2"}))).await?;
    assert_eq!(d.tick(W).await?, "selection");
    Ok(())
}

#[tokio::test]
async fn budget_grant_survives_restart_and_stops_at_its_original_ceiling() -> Answer<()> {
    let (dir, d, preview, _) = configured_team("4", "codex-team-create", "budget").await?;
    drop(d);
    let d = Desk::at(dir.path().into(), || NOW + 7200).await?;
    let (mut c, _) = d.load(W).await?.unwrap();
    let state = c
        .selections(None)
        .into_iter()
        .find(|s| s.agent == "cpo")
        .unwrap();
    assert_eq!(state.codex_budget, Some(4));
    assert_eq!(state.codex_until, None);
    assert_eq!(state.remaining, 2);
    assert!(c.autonomous_preview(&state.selection, NOW + 7200).is_ok());
    // A grant persisted by an older client cannot be silently extended.
    let mut legacy = json!(&c.autonomy["cpo"]);
    let info = legacy["status"].as_object_mut().unwrap();
    info.remove("codex_budget");
    info.remove("until_budget");
    info.insert("codex_until".into(), json!(NOW + 3600));
    c.autonomy
        .insert("cpo".into(), serde_json::from_value(legacy).unwrap());
    assert!(c.autonomous_preview(&state.selection, NOW + 7200).is_err());
    let board = d.call(request("objectives", json!({}))).await?;
    d.call(request("objective-update",json!({"id":preview["id"],"fingerprint":board["objectives"][0]["fingerprint"],"operation":"increase-limit","limit":"9","confirm":"increase-limit"}))).await?;
    autonomous_turn(&d, &state.selection, |_, _| {
        Ok(Draft {
            text: json!({"task":"evidence","reason":"Review now"}).to_string(),
            ..Default::default()
        })
    })
    .await?;
    d.tick(W).await?;
    let (c, _) = d.load(W).await?.unwrap();
    let work = c
        .selections(None)
        .into_iter()
        .find(|s| s.agent == "cpo")
        .unwrap()
        .run;
    autonomous_turn(&d, &work, |_, _| {
        Ok(Draft {
            text: "Pending review".into(),
            ..Default::default()
        })
    })
    .await?;
    d.tick(W).await?;
    d.tick(W).await?;
    // One unused run cannot fund a task and no teammate asked a question.
    for _ in 0..3 {
        d.tick(W).await?;
    }
    let (c, _) = d.load(W).await?.unwrap();
    assert!(
        c.selections(None)
            .iter()
            .all(|s| !s.enabled && s.remaining == 0)
    );
    assert_eq!(c.transmissions.len(), 2);
    assert_eq!(
        c.data.runs.iter().find(|r| r.id == work).unwrap().decision,
        "pending"
    );
    assert_eq!(
        d.call(request("objectives", json!({}))).await?["objectives"][0]["used"],
        3
    );
    Ok(())
}

#[tokio::test]
async fn follow_up_is_opt_in_atomic_and_limited_to_local_drafts() -> Answer<()> {
    for (mode, outcome) in [
        ("codex-team", "forbidden"),
        ("codex-team-create", "stale"),
        ("codex-team-create", "duplicate"),
        ("codex-team-create", "ok"),
    ] {
        let (_tmp, d, preview, _) = connected_team("4", mode).await?;
        let (c, _) = d.load(W).await?.unwrap();
        let selector = c
            .selections(None)
            .into_iter()
            .find(|s| s.agent == "cpo")
            .unwrap();
        let input = &c
            .data
            .runs
            .iter()
            .find(|r| r.id == selector.selection)
            .unwrap()
            .input;
        assert_eq!(input.contains("new_task"), outcome != "forbidden");
        let before = c.data.tasks.len();
        let answer: Fixture = if outcome == "duplicate" {
            |_, _| {
                Ok(Draft {text:json!({"task":null,"reason":"New task","new_task":{"title":" REVIEW  shared calendar usage ","criteria":"Check coverage."}}).to_string(), ..Default::default()})
            }
        } else {
            |_, _| {
                Ok(Draft {text:json!({"task":null,"reason":"Address missing evidence","new_task":{"title":"Map missing observations","criteria":"List independent checks for missing data."},"messages":[{"to":"chief","text":"I will map the gaps."}]}).to_string(), ..Default::default()})
            }
        };
        autonomous_turn(&d, &selector.selection, answer).await?;
        if outcome == "stale" {
            d.call(request(
                "task",
                json!({"id":"evidence","title":"Changed evidence"}),
            ))
            .await?;
        }
        d.tick(W).await?;
        let (c, _) = d.load(W).await?.unwrap();
        let state = c
            .selections(None)
            .into_iter()
            .find(|s| s.agent == "cpo")
            .unwrap();
        let messages = d
            .call(request("message-list", json!({"objective":preview["id"]})))
            .await?;
        if outcome != "ok" {
            assert_eq!(state.state, "blocked");
            assert_eq!(c.data.tasks.len(), before);
            assert_eq!(messages, json!([]));
            continue;
        }
        assert_eq!(state.state, "claimed");
        assert_eq!(messages[0]["from"], "cpo");
        let task = c.data.tasks.iter().find(|t| t.id == state.task).unwrap();
        assert_eq!(task.owner, "cpo");
        assert_eq!(task.title, "Map missing observations");
        assert!(task.link.is_empty() && task.branch.is_empty() && task.dependencies.is_empty());
        autonomous_turn(&d, &state.run, |input, _| {
            assert!(input.contains("List independent checks"));
            Ok(Draft {
                text: "Only a draft".into(),
                ..Default::default()
            })
        })
        .await?;
        let (c, _) = d.load(W).await?.unwrap();
        assert_eq!(
            c.data
                .runs
                .iter()
                .find(|r| r.id == state.run)
                .unwrap()
                .decision,
            "pending"
        );
    }
    Ok(())
}

#[tokio::test]
async fn codex_team_short_discussion_preserves_reply_and_stops_at_budget() -> Answer<()> {
    let (_tmp, d, _, _) = connected_team("3", "codex-team").await?;
    let (c, _) = d.load(W).await?.unwrap();
    let id = c
        .selections(None)
        .into_iter()
        .find(|s| s.agent == "cpo")
        .unwrap()
        .selection;
    autonomous_turn(&d,&id,|input,_| {
        assert!(input.contains("Review shared calendar usage") && !input.contains("two-person exchange"));
        Ok(Draft {text:json!({"task":null,"reason":"Need review","messages":[{"to":"chief","text":"Review this approach."}]}).to_string(), ..Default::default()})
    }).await?;
    d.tick(W).await?;
    d.tick(W).await?;
    let (c, _) = d.load(W).await?.unwrap();
    let reply = c
        .selections(None)
        .into_iter()
        .find(|s| s.agent == "chief")
        .unwrap()
        .selection;
    autonomous_turn(&d, &reply, |input, _| {
        assert!(input.contains("Review this approach.") && input.contains("Final discussion turn"));
        Err("interrupted".to_owned())
    })
    .await?;
    d.tick(W).await?;
    let (c, _) = d.load(W).await?.unwrap();
    assert!(
        !c.selections(None)
            .iter()
            .find(|s| s.agent == "chief")
            .unwrap()
            .enabled
    );
    assert_eq!(c.transmissions[&reply]["outcome"], "uncertain");
    d.tick(W).await?;
    assert_eq!(d.tick(W).await?, "idle");
    Ok(())
}

#[tokio::test]
async fn codex_group_chat_resolves_short_replies_and_records_the_lead_plan() -> Answer<()> {
    let (_tmp, d, preview, _) = configured_team("8", "codex-team", "budget").await?;
    let selection = |c: &Company, who: &str| {
        c.selections(None)
            .into_iter()
            .find(|s| s.agent == who)
            .unwrap()
            .selection
    };
    let first = selection(&d.load(W).await?.unwrap().0, "cpo");
    autonomous_turn(&d, &first, |input, _| {
        assert!(input.contains("Group chat") && input.contains("Only the lead chief"));
        Ok(Draft {text:json!({"task":null,"reason":"Need a shared plan","messages":[{"to":"team","text":"Proposal: measure usage first."}]}).to_string(), ..Default::default()})
    })
    .await?;
    d.tick(W).await?;
    d.tick(W).await?;
    let reply = selection(&d.load(W).await?.unwrap().0, "chief");
    autonomous_turn(&d, &reply, |input, _| {
        assert!(
            input.contains("Proposal: measure usage first.")
                && input.contains(r#""id":"M1""#)
                && input.contains("You are the lead")
        );
        Ok(Draft {text:json!({"task":null,"reason":"Agreed","messages":[{"to":"team","text":"Final: cpo measures usage, chief reviews.","reply":"M1","plan":true}]}).to_string(), ..Default::default()})
    })
    .await?;
    d.tick(W).await?;
    let messages = d
        .call(request("message-list", json!({"objective":preview["id"]})))
        .await?;
    assert_eq!(messages[1]["reply"], messages[0]["id"]);
    assert_eq!(messages[1]["plan"], true);
    assert_eq!(messages[1]["to"], "team");
    let board = d.call(request("objectives", json!({}))).await?;
    assert_eq!(board["objectives"][0]["plan"]["id"], messages[1]["id"]);
    Ok(())
}

#[tokio::test]
async fn owner_group_message_gives_a_delegated_member_one_answer_and_keeps_it_on_standby()
-> Answer<()> {
    let (_tmp, d, g, _) = configured_team("10", "codex-team-lead", "budget").await?;
    let wait: Fixture = |_, _| {
        Ok(Draft {
            text: json!({"task":null,"reason":"Waiting for evidence"}).to_string(),
            ..Default::default()
        })
    };
    let pick = current_choice(&d, "chief").await;
    autonomous_turn(&d, &pick, wait).await?;
    d.tick(W).await?;
    d.call(request(
        "message-send",
        json!({"objective":g["id"],"from":"owner","to":"team","text":"What is the plan?"}),
    ))
    .await?;
    let mut answered = Vec::new();
    for round in 0..14 {
        d.tick(W).await?;
        let (c, _) = d.load(W).await?.unwrap();
        let Some(turn) = c
            .selections(None)
            .into_iter()
            .find(|s| s.state == "choosing")
        else {
            continue;
        };
        let fixture: Fixture = match (turn.agent.as_str(), answered.contains(&turn.agent)) {
            ("cpo", false) => |input, _| {
                assert!(
                    input.contains("Group discussion turn")
                        && input.contains("What is the plan?")
                        && input.contains("Eligible tasks: []")
                );
                Ok(Draft {text:json!({"task":null,"reason":"Answer the owner","messages":[{"to":"team","text":"Product can test onboarding first."}]}).to_string(), ..Default::default()})
            },
            ("chief", false) => |input, _| {
                assert!(input.contains("you have not answered there"));
                Ok(Draft {text:json!({"task":null,"reason":"State the plan","messages":[{"to":"team","text":"Plan: cpo tests onboarding.","plan":true}]}).to_string(), ..Default::default()})
            },
            ("chief", true) => wait,
            _ => panic!("a delegated member answered twice in round {round}"),
        };
        autonomous_turn(&d, &turn.selection, fixture).await?;
        answered.push(turn.agent);
    }
    assert!(answered.contains(&"cpo".to_owned()) && answered.contains(&"chief".to_owned()));
    let (c, _) = d.load(W).await?.unwrap();
    let member = c
        .selections(None)
        .into_iter()
        .find(|s| s.agent == "cpo")
        .unwrap();
    assert!(member.enabled && member.state == "standby");
    assert!(
        c.data
            .tasks
            .iter()
            .filter(|t| t.owner == "cpo" && t.id.contains("-select-"))
            .all(|t| t.status == "done")
    );
    let messages = d
        .call(request(
            "message-list",
            json!({"objective":g["id"],"agent":"team"}),
        ))
        .await?;
    let texts = messages
        .as_array()
        .unwrap()
        .iter()
        .map(|m| (m["from"].as_str().unwrap(), m["text"].as_str().unwrap()))
        .collect::<Vec<_>>();
    assert_eq!(texts.len(), 3);
    assert!(texts.contains(&("cpo", "Product can test onboarding first.")));
    let board = d.call(request("objectives", json!({}))).await?;
    assert_eq!(
        board["objectives"][0]["plan"]["text"],
        "Plan: cpo tests onboarding."
    );

    // An answer outside the group is discarded and the member stays available.
    d.call(request(
        "message-send",
        json!({"objective":g["id"],"from":"owner","to":"team","text":"Anything else?"}),
    ))
    .await?;
    for _ in 0..14 {
        d.tick(W).await?;
        let (c, _) = d.load(W).await?.unwrap();
        let Some(turn) = c
            .selections(None)
            .into_iter()
            .find(|s| s.state == "choosing")
        else {
            continue;
        };
        let fixture: Fixture = if turn.agent == "cpo" {
            |_, _| {
                Ok(Draft {text:json!({"task":"T1","reason":"Take work","messages":[{"to":"team","text":"Discard me"}]}).to_string(), ..Default::default()})
            }
        } else {
            wait
        };
        autonomous_turn(&d, &turn.selection, fixture).await?;
    }
    let (c, _) = d.load(W).await?.unwrap();
    let member = c
        .selections(None)
        .into_iter()
        .find(|s| s.agent == "cpo")
        .unwrap();
    assert!(member.enabled && member.state == "standby");
    let messages = d
        .call(request(
            "message-list",
            json!({"objective":g["id"],"agent":"team"}),
        ))
        .await?;
    assert!(!messages.to_string().contains("Discard me"));
    Ok(())
}

#[tokio::test]
async fn malformed_choice_recovers_once_without_replaying_messages() -> Answer<()> {
    let (_tmp, d, preview, _) = configured_team("6", "codex-team-create", "budget").await?;
    d.call(request(
        "autonomy-disable",
        json!({"objective":preview["id"],"agent":"chief"}),
    ))
    .await?;
    let selection = |c: &Company| {
        c.selections(None)
            .into_iter()
            .find(|s| s.agent == "cpo")
            .unwrap()
    };
    let first = selection(&d.load(W).await?.unwrap().0).selection;
    autonomous_turn(&d, &first, |_, _| {
        Ok(Draft {
            text: json!({"task":null,"reason":"","messages":[{"to":"chief","text":"Discard me"}]})
                .to_string(),
            ..Default::default()
        })
    })
    .await?;
    d.tick(W).await?;
    d.tick(W).await?;
    let second = selection(&d.load(W).await?.unwrap().0).selection;
    assert_ne!(first, second);
    autonomous_turn(&d, &second, |input, _| {
        assert!(input.contains("Recovery decision"));
        Ok(Draft {
            text: json!({"task":null,"reason":"Waiting for evidence"}).to_string(),
            ..Default::default()
        })
    })
    .await?;
    d.tick(W).await?;
    let (c, _) = d.load(W).await?.unwrap();
    assert_eq!(selection(&c).state, "idle");
    assert_eq!(c.transmissions.len(), 2);
    assert_eq!(
        d.call(request("message-list", json!({"objective":preview["id"]})))
            .await?,
        json!([])
    );
    assert_eq!(d.tick(W).await?, "idle");
    Ok(())
}

#[tokio::test]
async fn rejected_work_is_held_while_peer_and_owner_choose_independently() -> Answer<()> {
    let (_tmp, d, _, _) = configured_team("10", "codex-team-create", "budget").await?;
    let selection = |c: &Company, who: &str| {
        c.selections(None)
            .into_iter()
            .find(|s| s.agent == who)
            .unwrap()
    };
    let first = selection(&d.load(W).await?.unwrap().0, "cpo").selection;
    autonomous_turn(&d, &first, |_, _| {
        Ok(Draft {
            text: json!({"task":"evidence","reason":"Check records"}).to_string(),
            ..Default::default()
        })
    })
    .await?;
    d.tick(W).await?;
    let work = selection(&d.load(W).await?.unwrap().0, "cpo").run;
    const MARKER: &str = "discard-this-fixture";
    autonomous_turn(&d, &work, |_, _| {
        Ok(Draft {
            text: format!("password={MARKER}"),
            ..Default::default()
        })
    })
    .await?;
    d.tick(W).await?;
    let (c, _) = d.load(W).await?.unwrap();
    assert_eq!(selection(&c, "cpo").state, "waiting");
    assert!(selection(&c, "chief").enabled);
    let held = c.data.runs.iter().find(|r| r.id == work).unwrap();
    assert_eq!(held.status, "needs_reconciliation");
    assert!(!held.text.contains(MARKER));
    assert_eq!(c.transmissions[&work]["outcome"], "uncertain");
    d.tick(W).await?;
    let peer = selection(&d.load(W).await?.unwrap().0, "chief").selection;
    autonomous_turn(&d, &peer, |_, _| {
        Ok(Draft {
            text: json!({"task":null,"reason":"Wait"}).to_string(),
            ..Default::default()
        })
    })
    .await?;
    d.tick(W).await?;
    d.tick(W).await?;
    let next = selection(&d.load(W).await?.unwrap().0, "cpo").selection;
    assert_ne!(first, next);
    autonomous_turn(&d, &next, |input, _| {
        assert!(input.contains("Recovery decision") && input.contains("\"held\":true"));
        assert!(!input.contains("discard-this-fixture"));
        Err("interrupted".to_owned())
    })
    .await?;
    d.tick(W).await?;
    let (c, _) = d.load(W).await?.unwrap();
    assert_eq!(selection(&c, "cpo").state, "blocked");
    assert!(selection(&c, "chief").enabled);
    assert_eq!(
        c.data.runs.iter().filter(|r| r.task == "evidence").count(),
        1
    );
    assert_eq!(c.transmissions.len(), 4);
    Ok(())
}

#[tokio::test]
async fn codex_team_conserves_budget_for_draft_and_reply() -> Answer<()> {
    let (_tmp, d, preview, lead) = connected_team("4", "codex-team").await?;
    let (mut c, _) = d.load(W).await?.unwrap();
    let choice = c
        .selections(None)
        .into_iter()
        .find(|s| s.agent == "cpo")
        .unwrap()
        .selection;
    assert!(c.autonomous_preview(&lead, NOW).is_err());
    c.invalidate_codex_previews();
    assert!(c.autonomous_preview(&choice, NOW).is_err());
    autonomous_turn(&d,&choice, |input,_| {
        assert!(input.contains("Participating teammates"));
        Ok(Draft{text:json!({"task":"evidence","reason":"Review usage","messages":[{"to":"chief","text":"Which cutoff?"}]}).to_string(), ..Default::default()})
    }).await?;
    d.tick(W).await?;
    let (c, _) = d.load(W).await?.unwrap();
    let work = c
        .selections(None)
        .into_iter()
        .find(|s| s.agent == "cpo")
        .unwrap()
        .run;
    autonomous_turn(&d, &work, |input, _| {
        assert!(input.contains("text-only handoff") && input.contains("Do not use tools"));
        Ok(Draft {
            text: "Draft".into(),
            ..Default::default()
        })
    })
    .await?;
    d.tick(W).await?;
    d.tick(W).await?;
    let (c, _) = d.load(W).await?.unwrap();
    let reply = c
        .selections(None)
        .into_iter()
        .find(|s| s.agent == "chief")
        .unwrap()
        .selection;
    autonomous_turn(&d, &reply, |input, _| {
        assert!(
            input.contains("Which cutoff?")
                && input.contains(r#""id":"M1""#)
                && input.contains("Final discussion turn")
                && input.contains("Eligible tasks: []")
        );
        Ok(Draft {
            text:
                json!({"task":null,"reason":"Answered","messages":[{"to":"cpo","text":"Today.","reply":"M1"}]})
                    .to_string(),
            ..Default::default()
        })
    })
    .await?;
    d.tick(W).await?;
    let (c, _) = d.load(W).await?.unwrap();
    assert!(c.selections(None).iter().all(|s| !s.enabled));
    assert_eq!(c.transmissions.len(), 3);
    let thread = d
        .call(request("message-list", json!({"objective":preview["id"]})))
        .await?;
    assert_eq!(thread[1]["reply"], thread[0]["id"]);
    assert_ne!(thread[1]["reply"], "M1");
    assert_eq!(
        c.data.runs.iter().find(|r| r.id == work).unwrap().decision,
        "pending"
    );
    assert_eq!(
        d.call(request("message-list", json!({"objective":preview["id"]})))
            .await?[1]["from"],
        "chief"
    );
    Ok(())
}
fn consent(c: &Company, id: &str) -> Answer<Args> {
    let preview = c.preview_supervised(id, NOW)?;
    assert_eq!(preview["destination"], subscription::DESTINATION);
    assert_eq!(preview["provider"], CODEX);
    assert_eq!(preview["tools"], json!([]));
    assert_eq!(preview["processing"], "remote");
    Ok(fields(
        json!({"id":id,"expires":preview["expires"],"fingerprint":preview["fingerprint"],"confirm":"send-once"}),
    ))
}
async fn send(d: &Desk, c: Company, v: i64, a: &Args, f: Fixture) -> Answer {
    let preview = c.authorize_supervised(a, NOW)?;
    let dispatch = Dispatch {
        id: get(a, "id").into(),
        preview,
        scheduled: false,
        guest: Some((SLOTS.acquire().await.unwrap(), Runner::Fixture(f))),
    };
    d.dispatch_draft(W, c, v, NOW, dispatch).await
}
async fn finish(d: &Desk) -> Answer<Company> {
    for _ in 0..250 {
        let (c, _) = d.load(W).await?.unwrap();
        if c.data.runs[0].status != "supervising" {
            return Ok(c);
        }
        tokio::time::sleep(std::time::Duration::from_millis(20)).await;
    }
    Err("still supervising".into())
}
fn complete(input: &str, _: &std::sync::atomic::AtomicBool) -> Answer<Draft> {
    assert!(input.contains("shared calendar"));
    adapters::cli::Cli::Codex
        .decode(
            true,
            br#"{"type":"thread.started","thread_id":"test"}
{"type":"turn.started"}
{"type":"item.completed","item":{"type":"agent_message","text":"Review the calendar."}}
{"type":"turn.completed","usage":{"input_tokens":125,"output_tokens":7}}"#,
        )
        .map_err(|_| "protocol".into())
}

#[tokio::test]
async fn one_confirmed_send_records_usage_and_reopens_for_exact_review() -> Answer<()> {
    let (dir, d, id) = sample().await?;
    let (c, v) = d.load(W).await?.unwrap();
    let (racing, _) = d.load(W).await?.unwrap();
    let a = consent(&c, &id)?;
    assert!(c.authorize_supervised(&a, NOW + 300).is_err());
    send(&d, c, v, &a, complete).await?;
    assert!(
        send(&d, racing, v, &a, |_, _| panic!("replay"))
            .await
            .is_err()
    );
    let saved = finish(&d).await?;
    assert_eq!(saved.attempts.len(), 1);
    let attempt = &saved.attempts[0];
    assert_eq!(attempt.runtime, "codex / default");
    assert_eq!(attempt.tokens, Some(132));
    assert_eq!(saved.transmissions[&id]["outcome"], "draft");
    assert!(saved.authorize_supervised(&a, NOW).is_err());
    drop(d);
    let d = Desk::at(dir.path().into(), || NOW + 1).await?;
    let report = d
        .call(request("usage-report", json!({"group":"agent","days":"7"})))
        .await?;
    assert_eq!(report["rows"][0]["label"], "cpo");
    assert_eq!(report["total"]["tokens"], "132");
    assert_eq!(report["total"]["priced"], 0);
    assert!(report["total"]["estimated_usd"].is_null());
    let state = d
        .call(request("state", json!({"view":"run","record":id})))
        .await?;
    let run = &state["runs"][0];
    assert_eq!(run["decision"], "pending");
    assert_eq!(run["text"], "Review the calendar.");
    assert_eq!(run["runtime"], "codex");
    d.call(request(
        "decide",
        json!({"id":id,"decision":"approved","fingerprint":run["fingerprint"]}),
    ))
    .await?;
    Ok(())
}

#[tokio::test]
async fn usage_keeps_cache_rates_unknowns_and_time_windows_separate() -> Answer<()> {
    let (_dir, d, _id) = sample().await?;
    assert!(
        d.as_member(request("usage-report", json!({})), "member")
            .await
            .is_err()
    );
    let (mut c, _) = d.load(W).await?.unwrap();
    for (model, time) in [
        ("claude-sonnet-4-6", NOW),
        ("claude-unknown", NOW),
        ("claude-sonnet-4-6", NOW - 7 * 86400),
    ] {
        let mut a = execution::Attempt::start(&c.data.runs[0], time, String::new());
        a.runtime = format!("anthropic / {model}");
        a.record_usage(Some(100), Some(20));
        a.cache_write = Some(4);
        a.cache_read = Some(11);
        c.attempts.push(a);
    }
    let mut legacy = execution::Attempt::start(&c.data.runs[0], NOW, String::new());
    legacy.runtime = "anthropic / claude-sonnet-4-6".into();
    legacy.record_usage(Some(u64::MAX), None);
    c.attempts.push(legacy);
    let report = usage::report(&c, &fields(json!({"days":"7","group":"task"})), NOW)?;
    assert_eq!(report["rows"][0]["label"], "DEMO-1");
    let t = &report["total"];
    assert_eq!(t["requests"], 3);
    assert_eq!(t["priced"], 1);
    assert_eq!(t["incomplete"], 1);
    assert_eq!(t["tokens"], (u128::from(u64::MAX) + 270).to_string());
    assert_eq!(t["estimated_usd"], "0.00061830");
    let all = usage::report(&c, &fields(json!({"group":"day"})), NOW)?;
    assert_eq!(all["rows"].as_array().unwrap().len(), 2);
    assert_eq!(all["total"]["estimated_usd"], "0.00123660");
    assert!(usage::report(&c, &fields(json!({"group":"input"})), NOW).is_err());
    Ok(())
}
#[tokio::test]
async fn failed_subscription_does_not_retry_or_fall_back() -> Answer<()> {
    let (_dir, d, id) = sample().await?;
    let (c, v) = d.load(W).await?.unwrap();
    let a = consent(&c, &id)?;
    send(&d, c, v, &a, |_, _| Err("not for persistence".into())).await?;
    let saved = finish(&d).await?;
    assert_eq!(saved.data.runs[0].status, "needs_reconciliation");
    assert_eq!(
        saved.data.runs[0].text,
        "The Codex process was interrupted."
    );
    assert_eq!(saved.transmissions[&id]["outcome"], "uncertain");
    assert!(!saved.view()?.to_string().contains("not for persistence"));
    assert_eq!(d.tick(W).await?, "idle");
    assert!(saved.authorize_supervised(&a, NOW).is_err());
    Ok(())
}

#[tokio::test]
async fn revision_disconnect_and_permission_revocation_fence_the_preview() -> Answer<()> {
    let (_dir, d, id) = sample().await?;
    let (mut c, _) = d.load(W).await?.unwrap();
    let a = consent(&c, &id)?;
    assert!(c.invalidate_codex_previews());
    assert!(c.authorize_supervised(&a, NOW).is_err());
    assert_eq!(c.codex_binding("cpo")?.model, "default");
    assert_eq!(c.agent("cpo")?.runtime, CODEX);
    let a = consent(&c, &id)?;
    c.bind_codex("cpo", &"b".repeat(64), "other");
    assert!(c.authorize_supervised(&a, NOW).is_err());
    for capability in ["Manual handoff", "Supervised drafting"] {
        let (mut c, _) = d.load(W).await?.unwrap();
        c.change_access(&fields(json!({"scope":"agent","id":"cpo","capability":capability,"version":"0","allow":"false"})))?;
        assert!(c.authorize_supervised(&a, NOW).is_err());
        assert_eq!(c.data.runs[0].status, "cancelled");
    }
    assert!(d.call(request("schedule",json!({"id":"daily","task":"DEMO-1","agent":"cpo","enabled":"true","rule":"daily","zone":"UTC","time":"09:45"}))).await.is_err());
    d.call(request("disconnect", json!({"agent":"cpo"})))
        .await?;
    let (c, _) = d.load(W).await?.unwrap();
    assert_eq!(c.agent("cpo")?.runtime, "manual");
    assert_eq!(c.data.runs[0].status, "cancelled");
    assert!(c.connections.is_empty());
    Ok(())
}

#[tokio::test]
async fn late_subscription_result_cannot_undo_disconnect() -> Answer<()> {
    use std::sync::atomic::{AtomicBool, Ordering};
    static STARTED: AtomicBool = AtomicBool::new(false);
    static STOPPED: AtomicBool = AtomicBool::new(false);
    let (_dir, d, id) = sample().await?;
    let (c, v) = d.load(W).await?.unwrap();
    let a = consent(&c, &id)?;
    send(&d, c, v, &a, |input, stop| {
        STARTED.store(true, Ordering::Release);
        for _ in 0..600 {
            if stop.load(Ordering::Acquire) {
                STOPPED.store(true, Ordering::Release);
                return complete(input, stop);
            }
            std::thread::sleep(std::time::Duration::from_millis(10));
        }
        Err("cancellation timed out".into())
    })
    .await?;
    for _ in 0..100 {
        if STARTED.load(Ordering::Acquire) {
            break;
        }
        tokio::time::sleep(std::time::Duration::from_millis(20)).await;
    }
    assert!(STARTED.load(Ordering::Acquire));
    d.call(request("disconnect", json!({"agent":"cpo"})))
        .await?;
    for _ in 0..200 {
        if STOPPED.load(Ordering::Acquire) {
            break;
        }
        tokio::time::sleep(std::time::Duration::from_millis(20)).await;
    }
    assert!(STOPPED.load(Ordering::Acquire));
    let (state, _) = d.load(W).await?.unwrap();
    assert_eq!(state.data.runs[0].status, "cancelled");
    assert!(state.data.runs[0].text.is_empty());
    assert_eq!(state.transmissions[&id]["outcome"], "uncertain");
    assert!(state.attempts[0].ended.is_some());
    Ok(())
}

#[tokio::test]
async fn hard_budget_blocks_even_a_previously_authorized_preview() -> Answer<()> {
    let (_dir, d, id) = sample().await?;
    let (c, _) = d.load(W).await?.unwrap();
    let a = consent(&c, &id)?;
    d.call(request(
        "spend-config",
        json!({"currency":"EUR","monthly":"100","per_run":"100"}),
    ))
    .await?;
    let (state, _) = d.load(W).await?.unwrap();
    assert_eq!(
        state.authorize_supervised(&a, NOW).unwrap_err(),
        "unknown provider cost cannot satisfy a hard budget"
    );
    assert!(state.transmissions.is_empty());
    Ok(())
}

async fn current_choice(d: &Desk, who: &str) -> String {
    let (c, _) = d.load(W).await.unwrap().unwrap();
    let state = c
        .selections(None)
        .into_iter()
        .find(|s| s.agent == who)
        .unwrap();
    assert_eq!(state.state, "choosing");
    state.selection
}

async fn record_trials(d: &Desk, count: &str, source: &str) -> Answer<()> {
    let board = d.call(request("objectives", json!({}))).await?;
    let g = &board["objectives"][0];
    d.call(request(
        "objective-update",
        json!({
            "id":g["id"], "fingerprint":g["fingerprint"], "operation":"record",
            "channel":"Pilot", "count":count, "evidence":source
        }),
    ))
    .await?;
    Ok(())
}

#[tokio::test]
async fn chat_cannot_sustain_itself_and_new_measurements_restore_action() -> Answer<()> {
    let (dir, d, _, _) = configured_team("400", "codex-team-create", "budget").await?;
    // Even if both models insist on replying, their conversation settles.
    for who in ["cpo", "chief", "cpo", "chief"] {
        let id = current_choice(&d, who).await;
        autonomous_turn(&d, &id, |input, _| {
            assert!(input.contains("Default to no messages"));
            let to = if input.contains("You are cpo.") {
                "chief"
            } else {
                "cpo"
            };
            Ok(Draft {
                text: json!({"task":null,"reason":"Blocked",
                "messages":[{"to":to,"text":"Still waiting."}]})
                .to_string(),
                ..Default::default()
            })
        })
        .await?;
        d.tick(W).await?;
        d.tick(W).await?;
    }
    drop(d);
    let d = Desk::at(dir.path().into(), || NOW + 60).await?;
    assert_eq!(d.tick(W).await?, "idle");
    let (c, _) = d.load(W).await?.unwrap();
    assert_eq!(c.transmissions.len(), 4);
    assert!(
        c.selections(None)
            .iter()
            .all(|s| s.enabled && s.state == "idle")
    );
    record_trials(&d, "0", "Initial reading").await?;
    for _ in 0..2 {
        assert_eq!(d.tick(W).await?, "selection");
        let (c, _) = d.load(W).await?.unwrap();
        let id = c
            .selections(None)
            .into_iter()
            .find(|s| s.state == "choosing")
            .unwrap()
            .selection;
        autonomous_turn(&d, &id, |_, _| {
            Ok(Draft {
                text: json!({"task":null,"reason":"Need a trial"}).to_string(),
                ..Default::default()
            })
        })
        .await?;
        d.tick(W).await?;
    }
    record_trials(&d, "0", "Later check").await?;
    assert_eq!(d.tick(W).await?, "idle");
    record_trials(&d, "1", "Private reference").await?;
    assert_eq!(d.tick(W).await?, "selection");
    let id = current_choice(&d, "cpo").await;
    autonomous_turn(&d, &id, |input, _| {
        assert!(input.contains("Previous Pilot: 0 trials.") && input.contains("Pilot: 1 trials."));
        assert!(!input.contains("Private reference"));
        Ok(Draft {
            text: json!({"task":"evidence","reason":"Compare usage after the change."}).to_string(),
            ..Default::default()
        })
    })
    .await?;
    d.tick(W).await?;
    let (c, _) = d.load(W).await?.unwrap();
    let work = c
        .selections(None)
        .into_iter()
        .find(|s| s.agent == "cpo")
        .unwrap()
        .run;
    autonomous_turn(&d, &work, |input, _| {
        assert!(input.contains("Deliver the artifact") && input.contains("recorded baseline"));
        Ok(Draft {
            text: "Comparison for review".into(),
            ..Default::default()
        })
    })
    .await?;
    assert_eq!(
        d.call(request("objectives", json!({}))).await?["objectives"][0]["progress"],
        1
    );
    Ok(())
}

#[tokio::test]
async fn pending_experiment_does_not_restart_the_team_but_a_review_wakes_its_owner() -> Answer<()> {
    let (_dir, d, _, _) = configured_team("40", "codex-team-create", "budget").await?;
    let id = current_choice(&d, "cpo").await;
    autonomous_turn(&d, &id, |_, _| {
        Ok(Draft {
            text: json!({"task":null,"reason":"Waiting"}).to_string(),
            ..Default::default()
        })
    })
    .await?;
    d.tick(W).await?;
    d.tick(W).await?;
    let id = current_choice(&d, "chief").await;
    autonomous_turn(&d,&id,|_,_|Ok(Draft{text:json!({"task":null,"reason":"Measure dropoff","new_task":{"title":"Trial copy","criteria":"Compare completion by variant"}}).to_string(),..Default::default()})).await?;
    d.tick(W).await?;
    let (c, _) = d.load(W).await?.unwrap();
    let work = c
        .selections(None)
        .into_iter()
        .find(|s| s.agent == "chief")
        .unwrap()
        .run;
    autonomous_turn(&d, &work, |_, _| {
        Ok(Draft {
            text: "Variant for review".into(),
            ..Default::default()
        })
    })
    .await?;
    d.tick(W).await?;
    assert_eq!(d.tick(W).await?, "idle");
    let (c, _) = d.load(W).await?.unwrap();
    let board = d.call(request("objectives", json!({}))).await?;
    assert_eq!(
        board["objectives"][0]["activity"],
        json!({
            "work_tasks":1,"completed_tasks":0,"planning_runs":1,"selection_runs":2,"work_runs":1
        })
    );
    assert_eq!(c.transmissions.len(), 3);
    let run = c.data.runs.iter().find(|r| r.id == work).unwrap();
    d.call(request(
        "decide",
        json!({"id":work,"fingerprint":run.fingerprint,"decision":"changes"}),
    ))
    .await?;
    assert_eq!(d.tick(W).await?, "selection");
    let id = current_choice(&d, "chief").await;
    let (c, _) = d.load(W).await?.unwrap();
    let input = &c.data.runs.iter().find(|r| r.id == id).unwrap().input;
    assert!(input.contains(r#""decision":"changes""#) && !input.contains("Variant for review"));
    Ok(())
}

#[tokio::test]
async fn last_two_slots_can_fund_a_task_instead_of_mandatory_discussion() -> Answer<()> {
    let (_dir, d, _, _) = connected_team("3", "codex-team").await?;
    let id = current_choice(&d, "cpo").await;
    autonomous_turn(&d, &id, |_, _| {
        Ok(Draft {
            text: json!({"task":"evidence","reason":"Compare results"}).to_string(),
            ..Default::default()
        })
    })
    .await?;
    d.tick(W).await?;
    let (c, _) = d.load(W).await?.unwrap();
    let work = c
        .selections(None)
        .into_iter()
        .find(|s| s.agent == "cpo")
        .unwrap()
        .run;
    autonomous_turn(&d, &work, |_, _| {
        Ok(Draft {
            text: "Comparison".into(),
            ..Default::default()
        })
    })
    .await?;
    d.tick(W).await?;
    d.tick(W).await?;
    let (c, _) = d.load(W).await?.unwrap();
    assert_eq!(c.transmissions.len(), 2);
    assert!(c.selections(None).iter().all(|s| !s.enabled));
    Ok(())
}

fn assign_experiment(input: &str, _: &std::sync::atomic::AtomicBool) -> Answer<Draft> {
    assert!(input.contains("top-level delegate") && input.contains("cpo"));
    Ok(Draft {
        text: json!({"task":null,"delegate":"cpo","reason":"Test the difference in completion",
            "new_task":{"title":"Trial welcome variant","criteria":"Deliver a shorter variant and specify when to revert."}}).to_string(),
        ..Default::default()
    })
}

#[tokio::test]
async fn lead_batches_independent_work_and_rechecks_after_restart() -> Answer<()> {
    for mode in ["success", "interrupt", "revoke", "over-budget"] {
        let limit = if mode == "over-budget" { "3" } else { "8" };
        let (dir, d, g, _) = configured_team(limit, "codex-team-lead", "budget").await?;
        let pick = current_choice(&d, "chief").await;
        autonomous_turn(&d,&pick,|_,_|Ok(Draft{
            text:json!({"task":null,"reason":"Independent checks",
            "new_task":{"title":"Measure responses","criteria":"Report evidence"},
            "additional":[{"delegate":"cpo","new_task":{"title":"Check accessibility","criteria":"Check focus"}}]}).to_string(),
            ..Default::default()
        })).await?;
        d.tick(W).await?;
        let (c, _) = d.load(W).await?.unwrap();
        if mode == "over-budget" {
            assert!(!c.data.tasks.iter().any(|t| t.title == "Measure responses"));
            continue;
        }
        let first = c
            .selections(None)
            .into_iter()
            .find(|e| e.agent == "chief")
            .unwrap()
            .run;
        assert!(!first.is_empty());
        assert!(
            !c.data
                .tasks
                .iter()
                .any(|t| t.title == "Check accessibility")
        );
        let response: Fixture = if mode == "interrupt" {
            |_, _| Err("timeout".into())
        } else {
            |_, _| {
                Ok(Draft {
                    text: "Observation".into(),
                    ..Default::default()
                })
            }
        };
        autonomous_turn(&d, &first, response).await?;
        if mode == "revoke" {
            d.call(request(
                "autonomy-disable",
                json!({"objective":g["id"],"agent":"cpo"}),
            ))
            .await?;
        }
        drop(d);
        let d = Desk::at(dir.path().into(), || NOW + 5).await?;
        d.tick(W).await?;
        let (c, _) = d.load(W).await?.unwrap();
        if mode == "revoke" {
            assert!(
                !c.data
                    .tasks
                    .iter()
                    .any(|t| t.title == "Check accessibility")
            );
            continue;
        }
        let second = c
            .selections(None)
            .into_iter()
            .find(|e| e.agent == "chief")
            .unwrap()
            .run;
        assert_ne!(first, second);
        if mode == "interrupt" {
            let held = c.data.runs.iter().find(|r| r.id == first).unwrap();
            assert_eq!(held.status, "needs_reconciliation");
            assert_eq!(held.attempt, 1);
        }
        assert!(
            c.data
                .runs
                .iter()
                .any(|r| r.id == second && r.agent == "cpo")
        );
        autonomous_turn(&d, &second, |_, _| {
            Ok(Draft {
                text: "Focus checked".into(),
                ..Default::default()
            })
        })
        .await?;
        d.tick(W).await?;
        let board = d.call(request("objectives", json!({}))).await?;
        assert_eq!(board["objectives"][0]["activity"]["selection_runs"], 1);
        assert_eq!(board["objectives"][0]["activity"]["work_runs"], 2);
    }
    Ok(())
}

#[tokio::test]
async fn lead_assigns_work_without_another_selection_and_rechecks_both_grants() -> Answer<()> {
    for revoke in ["none", "recipient", "lead"] {
        let (dir, d, g, _) = configured_team("10", "codex-team-lead", "budget").await?;
        let pick = current_choice(&d, "chief").await;
        let (c, _) = d.load(W).await?.unwrap();
        let member = c
            .selections(None)
            .into_iter()
            .find(|s| s.agent == "cpo")
            .unwrap();
        assert_eq!(member.state, "standby");
        assert!(member.selection.is_empty());
        autonomous_turn(&d, &pick, assign_experiment).await?;
        d.tick(W).await?;
        drop(d);
        let d = Desk::at(dir.path().into(), || NOW + 10).await?;
        let (c, _) = d.load(W).await?.unwrap();
        let lead = c
            .selections(None)
            .into_iter()
            .find(|s| s.agent == "chief")
            .unwrap();
        assert_eq!(lead.state, "claimed");
        let work = c.data.runs.iter().find(|r| r.id == lead.run).unwrap();
        assert_eq!(work.agent, "cpo");
        assert!(work.picking.is_none());
        assert_eq!(
            c.data
                .tasks
                .iter()
                .find(|t| t.id == work.task)
                .unwrap()
                .owner,
            "cpo"
        );
        assert!(c.autonomous_preview(&work.id, NOW + 10).is_ok());
        if revoke != "none" {
            let agent = if revoke == "lead" { "chief" } else { "cpo" };
            d.call(request(
                "autonomy-disable",
                json!({"objective":g["id"],"agent":agent}),
            ))
            .await?;
            let (after, _) = d.load(W).await?.unwrap();
            assert!(after.autonomous_preview(&work.id, NOW + 10).is_err());
            assert_eq!(after.transmissions.len(), 1);
            if revoke == "lead" {
                assert!(after.selections(None).iter().all(|s| !s.enabled));
            }
            continue;
        }
        autonomous_turn(&d, &work.id, |input, _| {
            assert!(input.contains("Trial welcome variant") && input.contains("product-delivery"));
            Ok(Draft {
                text: "Shorter onboarding copy".into(),
                ..Default::default()
            })
        })
        .await?;
        d.tick(W).await?;
        assert_eq!(d.tick(W).await?, "idle");
        let board = d.call(request("objectives", json!({}))).await?;
        let goal = &board["objectives"][0];
        assert_eq!(goal["activity"]["selection_runs"], 1);
        assert_eq!(goal["activity"]["work_runs"], 1);
        assert_eq!(goal["steps"][2]["assigned"], "cpo");
        assert_eq!(goal["steps"][2]["decision"], "pending");
    }
    Ok(())
}

#[tokio::test]
async fn delegation_requires_the_exact_lead_and_recipient_authorization() -> Answer<()> {
    for mode in ["codex-team-create", "codex-team-lead"] {
        let (_dir, d, g, _) = configured_team("7", mode, "1").await?;
        let (who, other) = if mode == "codex-team-lead" {
            ("chief", "cpo")
        } else {
            ("cpo", "chief")
        };
        let id = current_choice(&d, who).await;
        if mode == "codex-team-lead" {
            d.call(request(
                "autonomy-disable",
                json!({"objective":g["id"],"agent":other}),
            ))
            .await?;
            d.call(request("autonomy-codex",json!({"objective":g["id"],"agents":other,"limit":"1","confirm":"codex-team-create"}))).await?;
            autonomous_turn(&d, &id, assign_experiment).await?;
        } else {
            autonomous_turn(&d,&id,|_,_|Ok(Draft{
                text:json!({"task":null,"delegate":"chief","reason":"Out of scope","new_task":{"title":"Unapproved","criteria":"Do work"}}).to_string(),..Default::default()
            })).await?;
        }
        d.tick(W).await?;
        let (c, _) = d.load(W).await?.unwrap();
        assert!(
            c.selections(None)
                .iter()
                .any(|s| s.agent == who && s.state == "blocked")
        );
        assert!(
            !c.data
                .tasks
                .iter()
                .any(|t| matches!(t.title.as_str(), "Unapproved" | "Trial welcome variant"))
        );
    }
    Ok(())
}

#[tokio::test]
async fn codex_tool_uses_only_offered_authority_and_verified_outcome() -> Answer<()> {
    for revoke in [true, false] {
        let (dir, d, g, _) = configured_team("8", "codex-team", "budget").await?;
        let path = dir.path().join("scores.json");
        std::fs::write(&path, r#"{"score":7}"#).unwrap();
        let recipe = json!({"tool":{"kind":"measure","path":path,"pointer":"/score"},"comparison":"gte","target":6,"metric":"score"});
        d.call(request("harness-grant",json!({"id":"score","objective":g["id"],"agent":"cpo",
            "description":"Verify score","recipe":recipe.to_string(),"complete":"true","confirm":"local"}))).await?;
        let id = current_choice(&d, "cpo").await;
        autonomous_turn(&d, &id, |_, _| {
            Ok(Draft {
                text: json!({"task":"evidence","reason":"Check verified score"}).to_string(),
                ..Default::default()
            })
        })
        .await?;
        d.tick(W).await?;
        let (c, _) = d.load(W).await?.unwrap();
        let work = c
            .selections(None)
            .into_iter()
            .find(|e| e.agent == "cpo")
            .unwrap()
            .run;
        autonomous_turn(&d, &work, |input, _| {
            assert!(input.contains("Verify score") && !input.contains("scores.json"));
            Ok(Draft {
                text: json!({"tool":"score","hypothesis":"Meets threshold"}).to_string(),
                ..Default::default()
            })
        })
        .await?;
        if revoke {
            d.call(request(
                "autonomy-disable",
                json!({"agent":"cpo","objective":g["id"]}),
            ))
            .await?;
        }
        d.tick(W).await?;
        let report = d
            .call(request("execution-list", json!({"objective":g["id"]})))
            .await?;
        assert_eq!(
            report[0]["status"],
            if revoke { "denied" } else { "passed" },
            "{report}"
        );
        assert_eq!(report[0]["completed"], !revoke);
        let (c, _) = d.load(W).await?.unwrap();
        assert_eq!(c.transmissions.len(), 2);
    }
    Ok(())
}

#[cfg(windows)]
#[tokio::test]
async fn claude_connection_switches_only_the_selected_agents_and_pins_effort() -> Answer<()> {
    let (tmp, d, run) = sample().await?;
    let path = tmp.path().join("claude.exe");
    std::fs::write(&path, b"offline pin fixture").unwrap();
    let pin = adapters::tools::digest(&path)?;
    let args = json!({
        "agent":"cpo", "provider":"claude", "path":path, "sha256":pin,
        "effort":"high", "model":"opus", "confirm":"claude-code"
    });
    assert!(d.call(request("connect", args.clone())).await.is_err());
    d.call(request("cancel", json!({"id":run}))).await?;
    let mut invalid_batch = args.clone();
    invalid_batch["agent"] = json!("cpo,owner");
    assert!(d.call(request("connect", invalid_batch)).await.is_err());
    let (c, _) = d.load(W).await?.unwrap();
    assert_eq!(c.codex_binding("cpo")?.provider, CODEX);

    d.call(request("connect", args)).await?;
    let (c, _) = d.load(W).await?.unwrap();
    assert_eq!(c.agent("cpo")?.runtime, "manual");
    let binding = &c.connections["cpo"];
    assert_eq!(binding.provider, CLAUDE);
    assert_eq!(binding.model, "opus");
    assert_eq!(binding.effort.as_deref(), Some("high"));
    let run = d
        .call(request(
            "start",
            json!({
                "agent":"cpo","runtime":"manual","task":"DEMO-1","key":"claude"
            }),
        ))
        .await?;
    let id = run["id"].as_str().unwrap();
    d.tick(W).await?;
    let (c, _) = d.load(W).await?.unwrap();
    let preview = c.preview_supervised(id, NOW)?;
    assert_eq!(preview["effort"], "high");
    assert_eq!(preview["destination"], CLAUDE_DESTINATION);
    assert!(c.transmissions.is_empty());

    // The Claude account replaces the API key only when chosen explicitly.
    d.call(request("cancel", json!({"id":id}))).await?;
    let mut account = json!({
        "agent":"cpo", "provider":"claude", "path":path, "sha256":pin,
        "effort":"high", "model":"opus", "confirm":"claude-code", "auth":"oauth"
    });
    assert!(d.call(request("connect", account.clone())).await.is_err());
    account["auth"] = json!("sign-in");
    d.call(request("connect", account)).await?;
    let run = d
        .call(request(
            "start",
            json!({
                "agent":"cpo","runtime":"manual","task":"DEMO-1","key":"claude-account"
            }),
        ))
        .await?;
    let id = run["id"].as_str().unwrap();
    d.tick(W).await?;
    let (c, _) = d.load(W).await?.unwrap();
    assert_eq!(c.connections["cpo"].auth.as_deref(), Some("sign-in"));
    let preview = c.preview_supervised(id, NOW)?;
    assert_eq!(preview["destination"], CLAUDE_ACCOUNT_DESTINATION);
    assert!(preview["cost"].as_str().unwrap().starts_with("Claude plan"));
    assert!(
        preview["isolation"]
            .as_str()
            .unwrap()
            .contains("No API key")
    );
    assert!(c.transmissions.is_empty());
    Ok(())
}

// Sets the workspace mode, then marks the prepared run as started under `stamp`.
async fn standing(
    d: &Desk,
    id: &str,
    policy: &str,
    stamp: Option<contracts::responses::ApprovalMode>,
) -> Answer<()> {
    let version = d.call(request("state", json!({}))).await?["policy"]["version"].to_string();
    d.call(request(
        "approval-mode",
        json!({"mode":policy,"version":version,"confirm":policy}),
    ))
    .await?;
    let (mut c, v) = d.load(W).await?.unwrap();
    c.data
        .runs
        .iter_mut()
        .find(|r| r.id == id)
        .unwrap()
        .approval = stamp;
    d.save(W, v, &mut c, "stamp", "owner", NOW).await
}
// The mode's own request with the provider replaced by a fixture.
async fn send_approved(d: &Desk, id: &str) -> Answer {
    let (c, v) = d.load(W).await?.unwrap();
    let (a, mode) = c.approved_send(id, NOW)?;
    let mut preview = c.authorize_supervised(&a, NOW)?;
    preview["approval"] = json!(mode);
    let dispatch = Dispatch {
        id: id.into(),
        preview,
        scheduled: false,
        guest: Some((SLOTS.acquire().await.unwrap(), Runner::Fixture(complete))),
    };
    d.dispatch_draft(W, c, v, NOW, dispatch).await
}
async fn decision(d: &Desk, expected: &str) -> Answer<Company> {
    for _ in 0..250 {
        let c = finish(d).await?;
        if c.data.runs[0].decision == expected {
            return Ok(c);
        }
        tokio::time::sleep(std::time::Duration::from_millis(20)).await;
    }
    Err("review not settled".into())
}

#[tokio::test]
async fn approval_mode_sends_only_a_run_started_under_it_and_only_once() -> Answer<()> {
    use contracts::responses::ApprovalMode::Plan;
    let (_tmp, d, id) = sample().await?;
    let refused = |c: Company| c.approved_send(&id, NOW).is_err();
    assert!(refused(d.load(W).await?.unwrap().0));
    // Relaxing the mode does not reach back to a run started before it.
    standing(&d, &id, "auto", None).await?;
    assert!(refused(d.load(W).await?.unwrap().0));
    // Tightening withdraws the authority a run was started with.
    standing(&d, &id, "manual", Some(Plan)).await?;
    assert!(refused(d.load(W).await?.unwrap().0));

    standing(&d, &id, "plan", Some(Plan)).await?;
    send_approved(&d, &id).await?;
    let saved = decision(&d, "pending").await?;
    assert_eq!(saved.transmissions[&id]["approval"], "plan");
    assert_eq!(saved.transmissions[&id]["outcome"], "draft");
    assert_eq!(saved.attempts.len(), 1);
    assert!(refused(saved));
    let events = d.call(request("state", json!({}))).await?["events"].clone();
    assert!(
        events
            .as_array()
            .unwrap()
            .iter()
            .any(|e| e["action"] == "approval-mode-sent" && e["actor"] == "worker")
    );
    // Plan leaves the draft for the owner.
    tokio::time::sleep(std::time::Duration::from_millis(100)).await;
    assert_eq!(d.load(W).await?.unwrap().0.data.runs[0].decision, "pending");
    Ok(())
}

#[tokio::test]
async fn auto_mode_sends_then_settles_the_review_as_its_own_reviewer() -> Answer<()> {
    use contracts::responses::ApprovalMode::Auto;
    let (_tmp, d, id) = sample().await?;
    standing(&d, &id, "auto", Some(Auto)).await?;
    send_approved(&d, &id).await?;
    let saved = decision(&d, "approved").await?;
    assert_eq!(saved.transmissions[&id]["approval"], "auto");
    assert_eq!(saved.data.runs[0].text, "Review the calendar.");
    let run = &saved.data.runs[0];
    let history = d
        .call(request(
            "draft-history",
            json!({"id":id,"fingerprint":run.fingerprint}),
        ))
        .await?;
    assert_eq!(history["review"]["actor"], crate::approval::REVIEWER);
    // The delivery receipt stays a separate step for the owner.
    assert!(run.receipt.is_empty());
    Ok(())
}

#[tokio::test]
async fn approval_mode_never_sends_a_module_request_or_a_selection_run() -> Answer<()> {
    use contracts::responses::ApprovalMode::Auto;
    let (_tmp, d, id) = sample().await?;
    standing(&d, &id, "auto", Some(Auto)).await?;
    let (mut c, _) = d.load(W).await?.unwrap();
    assert!(c.approved_send(&id, NOW).is_ok());
    c.data.runs[0].picking = Some("goal".into());
    assert!(c.approved_send(&id, NOW).is_err());
    c.data.runs[0].picking = None;
    c.connections.get_mut("cpo").unwrap().provider = ISOLATED.into();
    assert!(c.approved_send(&id, NOW).is_err());
    Ok(())
}
