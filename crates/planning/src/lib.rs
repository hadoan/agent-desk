//! Pure recurrence, workflow and template rules. All timestamps are UTC seconds.
mod marketing;
pub mod objective;
mod recurrence;
mod template;
mod workflow;
pub use marketing::*;
pub use recurrence::*;
pub use template::*;
pub use workflow::*;

/// Supply references to evidence without copying another role's private
/// context, prompts or draft text into this run.
pub fn manager_evidence(state: &contracts::State, manager: &str, now: i64) -> String {
    let mut lines = vec![];
    for member in state
        .agents
        .iter()
        .filter(|a| a.manager == manager && a.status == "active")
        .take(24)
    {
        let last = state
            .runs
            .iter()
            .filter(|r| r.agent == member.id && r.status == "succeeded" && r.created <= now)
            .max_by_key(|r| r.created);
        let label = member.id.chars().take(64).collect::<String>();
        lines.push(match last {
            None => format!("{label}: missing completed evidence"),
            Some(run) => {
                let age = if now.saturating_sub(run.created) > 86400 {
                    "stale"
                } else {
                    "recent"
                };
                format!(
                    "{label}: {age} result {} ({}, {})",
                    run.id, run.runtime, run.decision
                )
            }
        });
    }
    lines.join("\n")
}

#[test]
fn report_missing_and_stale_without_leaking_inputs() {
    use contracts::{Run, State};
    let state = State {
        agents: template("solo").unwrap().agents,
        runs: vec![Run {
            agent: "seo".into(),
            id: "sample".into(),
            status: "succeeded".into(),
            input: "private".into(),
            text: "sensitive".into(),
            ..Run::default()
        }],
        ..State::default()
    };
    let report = manager_evidence(&state, "cmo", 100000);
    assert!(report.contains("seo: stale") && report.contains("email: missing"));
    assert!(!report.contains("private") && !report.contains("sensitive"));
}
