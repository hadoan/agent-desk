//! Rank the same actionable records as Today. Reference evidence by ID so
//! private draft contents never appear in a CLI summary.
use super::*;
use planning::{FlowStatus, PostStatus, StepStatus};
use std::collections::{HashMap, HashSet};

fn label(value: &str) -> &str {
    if memory::contains_credential(value) {
        memory::MASK
    } else {
        value
    }
}

impl Company {
    pub fn brief(&self, now: i64, events: &Value) -> Value {
        let d = &self.data;
        let mut count = 0;
        let mut best = None;
        let mut decision = String::new();
        let mut offer = |expires: i64, describe: &dyn Fn() -> String| {
            count += 1;
            let rank = if expires == 0 {
                (2, 0)
            } else if expires <= now {
                (1, 0)
            } else {
                (0, expires)
            };
            if best.is_none_or(|old| rank < old) {
                best = Some(rank);
                decision = describe();
                if rank.0 == 1 {
                    decision.push_str(" (expired)");
                }
            }
        };
        let mut last = HashMap::new();
        for r in &d.runs {
            last.insert(&r.task, &r.id);
            if r.status == "manual" || r.decision == "pending" {
                offer(r.expires, &|| {
                    let action = if r.status == "manual" {
                        "Submit result for"
                    } else {
                        "Review"
                    };
                    format!(
                        "{action} {} from {} · run {}",
                        label(&r.task),
                        label(&r.agent),
                        label(&r.id)
                    )
                });
            }
        }
        for p in &self.board.posts {
            if p.status == PostStatus::Pending {
                offer(p.expires, &|| {
                    format!(
                        "Review publication · post {} · {}",
                        label(&p.id),
                        p.team.as_ref().map_or("owner", |t| label(&t.submitted_by))
                    )
                });
            }
        }
        for f in &self.board.flows {
            if f.status == FlowStatus::Active
                && f.blocked.is_empty()
                && let Some(s) = f
                    .steps
                    .iter()
                    .find(|s| s.def.gate && s.status == StepStatus::Ready)
            {
                offer(0, &|| {
                    format!(
                        "Review workflow {} · step {} · {}",
                        label(&f.id),
                        label(&s.def.id),
                        label(&s.def.actor)
                    )
                });
            }
        }
        if count == 0
            && let Some(m) = d.messages.iter().find(|m| !m.ack)
        {
            decision = format!(
                "Hand off {} to {} · message {}",
                label(&m.task),
                label(&m.agent),
                label(&m.id)
            );
        }
        let done: HashSet<_> = d
            .tasks
            .iter()
            .filter(|t| t.status == "done")
            .map(|t| t.id.as_str())
            .collect();
        let mut risks = vec![];
        for t in &d.tasks {
            if t.status != "done"
                && t.dependencies
                    .split(',')
                    .map(str::trim)
                    .any(|dep| !dep.is_empty() && !done.contains(dep))
            {
                let owner = if t.owner.is_empty() {
                    "unassigned"
                } else {
                    label(&t.owner)
                };
                risks.push(format!("{} blocked · {owner}", label(&t.id)));
            }
        }
        for r in &d.runs {
            if r.status == "failed"
                && !done.contains(r.task.as_str())
                && last.get(&r.task) == Some(&&r.id)
            {
                risks.push(format!(
                    "{} failed for {} · run {}",
                    label(&r.task),
                    label(&r.agent),
                    label(&r.id)
                ));
            }
        }
        let recent = events
            .as_array()
            .into_iter()
            .flatten()
            .filter(|e| {
                e["at"]
                    .as_i64()
                    .is_some_and(|at| at > now.saturating_sub(86400))
            })
            .count();
        let more = if recent >= 250 { "+" } else { "" };
        let open = d.tasks.len() - done.len();
        let enabled = d.schedules.iter().filter(|s| s.enabled).count();
        json!({"summary":format!("{open} open tasks · {count} decisions · {enabled} scheduled starts enabled · changes in 24 h · {recent}{more}"),"decision":decision,"risks":risks})
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn run(id: &str, status: &str, expires: i64) -> Run {
        Run {
            id: id.into(),
            status: status.into(),
            expires,
            task: "task".into(),
            agent: "producer".into(),
            text: "private material".into(),
            decision: if status == "draft" {
                "pending".into()
            } else {
                String::new()
            },
            ..Default::default()
        }
    }
    #[test]
    fn stable_priority_keeps_live_decisions_first_and_omits_contents() {
        let mut c = Company::default();
        c.data.runs = vec![
            run("expired", "draft", 1),
            run("later", "draft", 22),
            run("first", "draft", 15),
            run("second", "draft", 15),
            run("manual", "manual", 0),
        ];
        let b = c.brief(10, &json!([{"at":5},{"at":-86400}]));
        assert!(b["decision"].as_str().unwrap().ends_with("run first"));
        assert!(
            b["summary"]
                .as_str()
                .unwrap()
                .ends_with("changes in 24 h · 1")
        );
        assert!(!b.to_string().contains("private material"));
        assert!(
            c.brief(30, &Value::Null)["decision"]
                .as_str()
                .unwrap()
                .ends_with("run expired (expired)")
        );
        c.data.runs.drain(..4);
        assert!(
            c.brief(30, &Value::Null)["decision"]
                .as_str()
                .unwrap()
                .starts_with("Submit result")
        );
    }
    #[test]
    fn resolved_failures_and_dependencies_disappear() {
        let mut c = Company::default();
        c.data.tasks.push(Task {
            id: "task".into(),
            dependencies: " other ".into(),
            ..Default::default()
        });
        c.data.runs.push(run("old", "failed", 0));
        assert_eq!(
            c.brief(1, &Value::Null)["risks"].as_array().unwrap().len(),
            2
        );
        c.data.runs.push(run("new", "succeeded", 0));
        c.data.tasks.push(Task {
            id: "other".into(),
            status: "done".into(),
            ..Default::default()
        });
        assert_eq!(c.brief(1, &Value::Null)["risks"], json!([]));
    }
}
