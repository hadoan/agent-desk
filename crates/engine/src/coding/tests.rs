use super::*;

#[test]
fn host_results_gate_every_requested_verification() {
    for passed in [false, true] {
        let mut turn = Turn {
            report: adapter::Report {
                outcome: adapter::Outcome::Verify,
                summary: "prepared".into(),
                checks: "requested".into(),
                instructions: vec![],
                compliance: "No guides".into(),
            },
            input: None,
            output: None,
        };
        let receipt = || adapter::checks::Receipt {
            passed,
            summary: "local evidence".into(),
        };
        apply_receipt(&mut turn, receipt()).unwrap();
        assert_eq!(turn.report.outcome == adapter::Outcome::Complete, passed);
        assert!(turn.report.checks.contains("local evidence"));
        assert!(apply_receipt(&mut turn, receipt()).is_err());
    }
}

fn fixture() -> (Company, String) {
    let mut c =
        Company::create("lab", &Args::from([("template".into(), "software".into())])).unwrap();
    for agent in &mut c.data.agents {
        agent.runtime = "manual".into();
    }
    for (id, owner, dep) in [("fix", "cto", ""), ("test", "cpo", "fix")] {
        c.data.tasks.push(Task {
            id: id.into(),
            title: id.into(),
            owner: owner.into(),
            branch: "topic".into(),
            dependencies: dep.into(),
            status: if dep.is_empty() { "claimed" } else { "open" }.into(),
            ..Default::default()
        });
    }
    let started = c
        .apply(
            Action::Start,
            &Args::from([
                ("agent".into(), "cto".into()),
                ("task".into(), "fix".into()),
                ("key".into(), "first".into()),
            ]),
            now(),
            "owner",
        )
        .unwrap();
    let id = started["id"].as_str().unwrap().to_owned();
    c.data.runs[0].status = "manual".into();
    (c, id)
}

#[test]
fn successful_handoff_is_scoped_counted_and_never_approved() {
    let (mut c, id) = fixture();
    plan(&c, &id, Some("test"), "topic", now()).unwrap();
    let qa = settle(
        &mut c,
        &id,
        "implementation checked",
        true,
        Some("test"),
        now(),
    )
    .unwrap()
    .unwrap();
    assert_eq!(c.data.tasks[0].status, "done");
    assert_eq!(c.data.tasks[1].status, "claimed");
    assert_eq!(c.data.runs[0].decision, "pending");
    assert_eq!(c.data.messages[0].sender.as_deref(), Some("owner"));
    assert_eq!(c.data.messages[0].agent, "cpo");
    assert_eq!(c.data.used, 2);
    assert!(plan(&c, &id, Some("test"), "topic", now()).is_err());
    plan(&c, &qa, None, "topic", now()).unwrap();
    settle(&mut c, &qa, "verification passed", true, None, now()).unwrap();
    assert_eq!(c.data.tasks[1].status, "done");
    assert_eq!(c.data.runs[1].decision, "pending");
}

#[test]
fn blocked_results_do_not_release_qa() {
    let (mut c, id) = fixture();
    assert!(
        settle(&mut c, &id, "blocked", false, Some("test"), now())
            .unwrap()
            .is_none()
    );
    assert_eq!(c.data.tasks[0].status, "claimed");
    assert_eq!(c.data.tasks[1].status, "open");
    assert_eq!(c.data.runs.len(), 1);
    assert!(c.data.messages.is_empty());
}

#[test]
fn changed_assignment_missing_dependency_and_cancellation_stop_execution() {
    let (mut c, id) = fixture();
    let p = plan(&c, &id, Some("test"), "topic", now()).unwrap();
    let valid = |state: &Company| p.matches(state, &id, Some("test"), "topic");
    assert!(valid(&c));
    assert!(!p.matches(&c, &id, Some("test"), "main"));
    c.data.paused = true;
    assert!(!valid(&c));
    c.data.paused = false;
    c.data.tasks[1].dependencies.clear();
    assert!(plan(&c, &id, Some("test"), "topic", now()).is_err());
    c.data.tasks[1].dependencies = "fix".into();
    c.data.tasks[1].criteria = "changed".into();
    assert!(!valid(&c));
    c.data.tasks[1].criteria.clear();
    assert!(valid(&c));
    c.data.runs[0].status = "cancelled".into();
    assert!(!valid(&c));
}

#[tokio::test]
async fn rejected_qa_budget_cannot_commit_partial_handoff() {
    let dir = tempfile::tempdir().unwrap();
    let desk = Desk::at(dir.path().into(), now).await.unwrap();
    let (mut c, id) = fixture();
    c.data.limit = 1;
    desk.save("lab", 0, &mut c, "init", "owner", now())
        .await
        .unwrap();
    assert!(settle(&mut c, &id, "implementation", true, Some("test"), now()).is_err());
    let saved = desk.load("lab").await.unwrap().unwrap().0;
    assert_eq!(saved.data.runs[0].status, "manual");
    assert_eq!(saved.data.tasks[0].status, "claimed");
    assert!(saved.data.messages.is_empty());
}
