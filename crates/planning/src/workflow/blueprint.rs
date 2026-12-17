//! Portable graphs carry no execution state. An imported graph is a draft
//! until an owner creates a separate instance with fresh evidence bindings.
use super::*;

const MAX_WORKFLOWS: usize = 128;

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct WorkflowTemplate {
    pub name: String,
    pub steps: Vec<StepDefinition>,
}

pub fn export_workflows(
    flows: &[Flow],
    aliases: &BTreeMap<&str, String>,
) -> Result<Vec<WorkflowTemplate>, String> {
    if flows.len() > MAX_WORKFLOWS {
        return Err("too many workflow definitions".into());
    }
    let mut seats = BTreeSet::new();
    for (&actor, seat) in aliases {
        if actor != "owner"
            && (!valid_id(seat)
                || seat.eq_ignore_ascii_case("owner")
                || !seats.insert(seat.to_ascii_lowercase()))
        {
            return Err("invalid workflow alias".into());
        }
    }
    let mut result = Vec::with_capacity(flows.len());
    for (index, flow) in flows.iter().enumerate() {
        if !(1..=64).contains(&flow.steps.len()) {
            return Err("select 1 to 64 steps".into());
        }
        let mut ids = BTreeMap::<&str, String>::new();
        let mut steps = Vec::with_capacity(flow.steps.len());
        for (i, step) in flow.steps.iter().enumerate() {
            let source = &step.def;
            let actor = if source.actor == "owner" {
                "owner".to_owned()
            } else {
                aliases
                    .get(source.actor.as_str())
                    .ok_or("missing workflow actor")?
                    .clone()
            };
            // Stored steps are topologically ordered. Never carry a raw
            // prerequisite ID into a portable definition, even on failure.
            let after = source
                .after
                .iter()
                .map(|key| {
                    ids.get(key.as_str())
                        .cloned()
                        .ok_or("missing workflow prerequisite")
                })
                .collect::<Result<Vec<_>, _>>()?;
            let id = format!("s{}", i + 1);
            if ids.insert(&source.id, id.clone()).is_some() {
                return Err("duplicate workflow step".into());
            }
            let def = StepDefinition {
                id,
                title: format!("Step {}", i + 1),
                actor,
                after,
                gate: source.gate,
                when: source.when.clone(),
                automation: source.automation,
                task: String::new(),
                run: String::new(),
            };
            if !def.valid_shape() {
                return Err("invalid workflow step".into());
            }
            def.check_rule(DefinitionKind::Blueprint)?;
            steps.push(def);
        }
        result.push(WorkflowTemplate {
            name: format!("Workflow {}", index + 1),
            steps,
        });
    }
    Ok(result)
}

pub fn import_workflows(
    defs: Vec<WorkflowTemplate>,
    agents: &[Agent],
) -> Result<Vec<Flow>, String> {
    if defs.len() > MAX_WORKFLOWS {
        return Err("too many workflow definitions".into());
    }
    defs.into_iter()
        .enumerate()
        .map(|(index, def)| {
            Flow::build(
                format!("flow-{}", index + 1),
                def.name,
                def.steps,
                agents,
                DefinitionKind::Blueprint,
            )
        })
        .collect()
}

pub(super) fn validate_stored(flow: &Flow) -> Result<(), String> {
    if flow.revision != 1
        || !flow.blocked.is_empty()
        || !valid_id(&flow.id)
        || flow.name.trim().is_empty()
        || flow.name.len() > 180
        || flow.name.contains('\0')
    {
        return Err("invalid stored workflow draft".into());
    }
    for step in &flow.steps {
        step.def.check_rule(DefinitionKind::Blueprint)?;
        if !step.def.valid_shape()
            || step.status != StepStatus::Waiting
            || !step.evidence.is_empty()
            || !step.failures.is_empty()
            || step.updated != 0
            || !step.source_digest.is_empty()
            || !step.recorded_by.is_empty()
        {
            return Err("workflow draft contains execution state".into());
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use contracts::{Action, Run, Task};

    fn agent(id: &str) -> Agent {
        Agent {
            id: id.into(),
            status: "active".into(),
            kind: "agent".into(),
            ..Default::default()
        }
    }

    fn original() -> Flow {
        let steps = json!([
            {"id":"private-task","title":"Private 1","actor":"private-agent","automation":"task_done","task":"private-work"},
            {"id":"private-run","title":"Private 2","actor":"private-agent","automation":"approved_run","task":"private-work","run":"private-result"},
            {"id":"private-join","title":"Private 3","actor":"owner","automation":"collect","after":["private-task","private-run"]},
            {"id":"private-gate","title":"Private 4","actor":"owner","gate":true,"after":["private-join"]},
            {"id":"private-branch","title":"Private 5","actor":"private-agent","when":"rejected","after":["private-gate"]}
        ]);
        let mut flow = Flow::new(
            "private-id".into(),
            "Private project".into(),
            &steps.to_string(),
            &[agent("private-agent")],
        )
        .unwrap();
        flow.revision = 8;
        flow.blocked = "private-change".into();
        let first = &mut flow.steps[0];
        first.status = StepStatus::Done;
        first.source_digest = "private-hash".into();
        first.evidence = "private-evidence".into();
        first.failures.push("private-failure".into());
        first.updated = 345;
        first.recorded_by = "private-sender".into();
        flow
    }

    fn portable() -> WorkflowTemplate {
        let aliases = BTreeMap::from([
            ("private-agent", "seat-1".into()),
            ("owner", "ignored".into()),
        ]);
        export_workflows(&[original()], &aliases).unwrap().remove(0)
    }

    #[test]
    fn export_copies_only_aliased_structure_and_import_starts_inert() {
        let definition = portable();
        let wire = serde_json::to_string(&definition).unwrap();
        assert!(!wire.to_lowercase().contains("private"));
        assert_eq!(definition.name, "Workflow 1");
        assert_eq!(definition.steps[0].actor, "seat-1");
        assert_eq!(definition.steps[0].automation, Automation::TaskDone);
        assert_eq!(definition.steps[1].automation, Automation::ApprovedRun);
        assert_eq!(definition.steps[2].automation, Automation::Collect);
        assert_eq!(definition.steps[2].after, ["s1", "s2"]);
        assert_eq!(definition.steps[3].actor, "owner");
        assert!(definition.steps[3].gate);
        assert_eq!(definition.steps[4].when, When::Rejected);
        assert_eq!(definition.steps[4].after, ["s4"]);
        for (i, step) in definition.steps.iter().enumerate() {
            assert_eq!(step.title, format!("Step {}", i + 1));
            assert_eq!(step.id, format!("s{}", i + 1));
            assert!(step.task.is_empty() && step.run.is_empty());
        }
        let flows =
            import_workflows(vec![definition.clone(), definition], &[agent("seat-1")]).unwrap();
        assert_eq!(flows[1].id, "flow-2");
        for flow in flows {
            assert_eq!(flow.status, FlowStatus::Draft);
            assert_eq!(json!(flow)["status"], "draft");
            validate_stored(&flow).unwrap();
        }
        assert!(export_workflows(&[original()], &BTreeMap::new()).is_err());
        assert!(
            export_workflows(
                &[original()],
                &BTreeMap::from([("private-agent", "owner".into())])
            )
            .is_err()
        );
    }

    #[test]
    fn draft_survives_restart_but_only_a_fresh_authorized_instance_can_advance() {
        let mut definition = portable();
        let state = State {
            agents: vec![agent("seat-1")],
            tasks: vec![Task {
                id: "new-task".into(),
                owner: "seat-1".into(),
                status: "done".into(),
                ..Default::default()
            }],
            runs: vec![Run {
                id: "new-run".into(),
                agent: "seat-1".into(),
                task: "new-task".into(),
                status: "succeeded".into(),
                fingerprint: "fresh".into(),
                decision: "approved".into(),
                expires: 100,
                ..Default::default()
            }],
            ..Default::default()
        };
        let board = Board {
            workspace: "new".into(),
            flows: import_workflows(vec![definition.clone()], &state.agents).unwrap(),
            ..Default::default()
        };
        let saved = json!(board);
        let mut restored: Board = serde_json::from_value(saved.clone()).unwrap();
        let allow = |_: &str, _: &str, _: &str| true;
        restored.settle(&state, 1, &allow);
        let args = Args::from([
            ("id".into(), "flow-1".into()),
            ("step".into(), "s4".into()),
            ("decision".into(), "approve".into()),
            ("evidence".into(), "receipt".into()),
            ("revision".into(), "1".into()),
        ]);
        for action in [Action::FlowAdvance, Action::FlowCancel] {
            assert!(
                restored
                    .apply_local(action, &args, &state, 2, &allow)
                    .is_err()
            );
            assert!(restored.apply(action, &args, &state.agents, 2).is_err());
        }
        let create = |def: &WorkflowTemplate| {
            Args::from([
                ("name".into(), "Fresh".into()),
                ("steps".into(), json!(def.steps).to_string()),
            ])
        };
        assert!(
            restored
                .apply_local(Action::FlowCreate, &create(&definition), &state, 3, &allow)
                .is_err()
        );
        definition.steps[0].task = "new-task".into();
        definition.steps[1].task = "new-task".into();
        definition.steps[1].run = "new-run".into();
        assert!(
            restored
                .apply_local(
                    Action::FlowCreate,
                    &create(&definition),
                    &state,
                    3,
                    &|actor, _, _| actor == "owner"
                )
                .is_err()
        );
        assert_eq!(json!(restored), saved);
        restored
            .apply_local(Action::FlowCreate, &create(&definition), &state, 3, &allow)
            .unwrap();
        assert_eq!(restored.flows[1].id, "flow-2");
        assert_eq!(restored.flows[1].steps[3].status, StepStatus::Ready);
        assert_eq!(json!(restored.flows[0]), saved["flows"][0]);
    }

    #[test]
    fn reject_prebound_or_forged_definitions_and_invalid_graphs() {
        let agents = [agent("seat-1")];
        let def = portable();
        for (i, key, value) in [
            (0, "task", json!("binding")),
            (1, "run", json!("binding")),
            (3, "task", json!("binding")),
            (0, "actor", json!("missing")),
            (3, "actor", json!("seat-1")),
            (0, "gate", json!(true)),
            (1, "id", json!("s1")),
            (1, "after", json!(["s3"])),
            (3, "after", json!(["missing"])),
            (2, "after", json!(["s1", "s1"])),
            (2, "after", json!([])),
            (4, "status", json!("done")),
            (4, "evidence", json!("approval")),
            (0, "when", json!("always")),
        ] {
            let mut invalid = json!(def);
            invalid["steps"][i][key] = value;
            if let Ok(parsed) = serde_json::from_value(invalid) {
                assert!(
                    import_workflows(vec![parsed], &agents).is_err(),
                    "{i}: {key}"
                );
            }
        }
        let mut unknown = json!(def);
        unknown["revision"] = json!(1);
        assert!(serde_json::from_value::<WorkflowTemplate>(unknown).is_err());
        let mut inactive = agent("seat-1");
        inactive.status = "archived".into();
        assert!(import_workflows(vec![def.clone()], &[inactive]).is_err());
        assert!(import_workflows(vec![def.clone(); 129], &agents).is_err());
        assert!(export_workflows(&vec![original(); 129], &BTreeMap::new()).is_err());
        assert_eq!(
            import_workflows(vec![def; 128], &agents).unwrap().len(),
            128
        );
    }

    #[test]
    fn restore_rejects_execution_metadata_on_drafts() {
        let draft = import_workflows(vec![portable()], &[agent("seat-1")])
            .unwrap()
            .remove(0);
        for (key, value) in [
            ("task", json!("old-task")),
            ("status", json!("ready")),
            ("failures", json!(["failure"])),
            ("evidence", json!("approved")),
            ("recorded_by", json!("owner")),
            ("source_digest", json!("old")),
            ("updated", json!(10)),
        ] {
            let mut bad = json!(draft);
            bad["steps"][0][key] = value;
            assert!(serde_json::from_value::<Flow>(bad).is_err(), "{key}");
        }
        let mut bad = json!(draft);
        bad["revision"] = json!(2);
        assert!(serde_json::from_value::<Flow>(bad).is_err());
    }
}
