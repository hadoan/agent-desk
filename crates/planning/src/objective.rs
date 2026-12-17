//! A proposed decision is untrusted data. Only the selected lead's active
//! team can receive work, and dependencies refer to earlier items in this proposal.
use contracts::{Agent, Task};
use serde::Deserialize;
use std::collections::{BTreeMap, BTreeSet};

pub fn team<'a>(agents: &'a [Agent], lead: &str, supervised: bool) -> Vec<&'a Agent> {
    let mut ids = BTreeSet::from([lead]);
    loop {
        let n = ids.len();
        for a in agents
            .iter()
            .filter(|a| a.status == "active" && a.id != "owner")
        {
            if ids.contains(a.manager.as_str()) {
                ids.insert(&a.id);
            }
        }
        if ids.len() == n {
            break;
        }
    }
    agents
        .iter()
        .filter(|a| {
            ids.contains(a.id.as_str())
                && a.status == "active"
                && a.id != "owner"
                && (a.kind == "human"
                    || a.runtime == "manual"
                    || (a.runtime == "codex" && supervised))
        })
        .collect()
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Decision {
    advice: String,
    #[serde(default)]
    work: Vec<Work>,
}
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Work {
    id: String,
    agent: String,
    title: String,
    criteria: String,
    #[serde(default)]
    after: Vec<String>,
}

pub fn proposal(
    raw: &str,
    team: &[&Agent],
    goal: &str,
    offset: usize,
    due: &str,
) -> Option<(String, Vec<Task>)> {
    let response: Decision = serde_json::from_str(raw).ok()?;
    if response.advice.trim().is_empty() || response.advice.len() > 4096 {
        return None;
    }
    let mut by_key = BTreeMap::<String, String>::new();
    let mut tasks = Vec::new();
    for w in response.work {
        if !team.iter().any(|a| a.id == w.agent)
            || w.id.trim().is_empty()
            || w.id.len() > 64
            || by_key.contains_key(&w.id)
            || w.title.trim().is_empty()
            || w.title.len() > 512
            || w.criteria.trim().is_empty()
            || w.criteria.len() > 4096
            || w.title.chars().any(char::is_control)
            || w.criteria.contains('\0')
            || w.after.iter().collect::<BTreeSet<_>>().len() != w.after.len()
        {
            return None;
        }
        let dependencies = w
            .after
            .iter()
            .map(|id| by_key.get(id).cloned())
            .collect::<Option<Vec<_>>>()?
            .join(",");
        let sequence = offset.checked_add(tasks.len())?.checked_add(1)?;
        let id = format!("{goal}-{sequence}");
        by_key.insert(w.id, id.clone());
        tasks.push(Task {
            id,
            title: w.title,
            owner: w.agent,
            due: due.into(),
            dependencies,
            criteria: w.criteria,
            status: "claimed".into(),
            ..Default::default()
        });
    }
    Some((response.advice, tasks))
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;
    #[test]
    fn only_a_valid_scoped_proposal_can_define_the_assignments() {
        let mut agents = crate::template("solo").unwrap().agents;
        for a in &mut agents {
            a.runtime = "manual".into();
        }
        let team = team(&agents, "cmo", false);
        let mut p = json!({"advice":"Measure before deciding","work":[
            {"id":"a","agent":"seo","title":"Audit","criteria":"Report gaps"},
            {"id":"b","agent":"email","title":"Interview","criteria":"Draft questions","after":["a"]}]});
        let parse =
            |v: &serde_json::Value| proposal(&v.to_string(), &team, "obj-1", 1, "2027-01-01");
        let (_, tasks) = parse(&p).unwrap();
        assert_eq!(tasks.len(), 2);
        assert_eq!(tasks[1].dependencies, tasks[0].id);
        let (_, later) = proposal(&p.to_string(), &team, "obj-1", 42, "2027-01-01").unwrap();
        assert_eq!(later[0].id, "obj-1-43");
        assert_eq!(later[1].dependencies, later[0].id);
        assert!(proposal(&p.to_string(), &team, "obj-1", usize::MAX, "2027-01-01").is_none());
        assert!(
            parse(&json!({"advice":"Ask the owner for a baseline."}))
                .unwrap()
                .1
                .is_empty()
        );
        for (field, value) in [
            ("agent", json!("cto")),
            ("after", json!(["b"])),
            ("id", json!("a")),
            ("command", json!("send")),
        ] {
            let mut bad = p.clone();
            bad["work"][1][field] = value;
            assert!(parse(&bad).is_none());
        }
        p["work"][0]["after"] = json!(["b"]);
        assert!(parse(&p).is_none());
    }
}
