use crate::{Schedule, ScheduleRules};
pub use contracts::Agent;
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Template {
    pub agents: Vec<Agent>,
    pub schedules: Vec<Schedule>,
    #[serde(default)]
    pub skills: Vec<String>,
}

#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Definition {
    version: u32,
    roles: Vec<Role>,
    #[serde(default)]
    skills: Vec<String>,
}

#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Role {
    id: String,
    role: String,
    manager: String,
    department: String,
    goal: String,
    times: Vec<String>,
    kind: String,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    skill: String,
    #[serde(default)]
    schedules: Vec<Start>,
}

/// Built-in methods are sealed at compile time. Never interpret an imported
/// template identifier as a path or as instructions supplied by a publisher.
macro_rules! methods {
    ($($name:literal),+ $(,)?) => {
        pub fn bundled_skill(id:&str) -> Option<&'static str>{
            match id {
                $($name => Some(include_str!(concat!("../../../templates/skills/",$name,"/SKILL.md"))),)+
                _=>None,
            }
        }
    };
}
methods!(
    "decision-brief",
    "engineering-delivery",
    "product-delivery",
    "demand-review",
    "search-review",
    "community-response",
    "social-update",
    "requested-email",
    "release-copy",
    "engineering-support",
    "executive-support",
    "qa-plan",
    "documentation",
    "business-analysis",
    "content-review",
    "lead-research",
    "analytics"
);

#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Start {
    time: String,
    zone: String,
    rule: String,
}

pub(crate) fn valid_id(id: &str) -> bool {
    !id.is_empty()
        && id.len() <= 64
        && id
            .bytes()
            .all(|c| c.is_ascii_alphanumeric() || matches!(c, b'-' | b'_'))
}

pub fn template(name: &str) -> Result<Template, String> {
    match name {
        "blank" => Ok(Template {
            agents: vec![],
            schedules: vec![],
            skills: vec![],
        }),
        "solo" => import_template(include_str!("../../../templates/solo.json")),
        "demo" => {
            let mut demo = template("solo")?;
            demo.skills.clear();
            for a in &mut demo.agents {
                a.skill = "brief".into();
            }
            Ok(demo)
        }
        "existing" | "team" => import_template(include_str!("../../../templates/existing.json")),
        "software" | "marketing" => {
            let mut def: Definition =
                serde_json::from_str(include_str!("../../../templates/solo.json"))
                    .map_err(|e| e.to_string())?;
            def.roles.retain(|r| {
                if name == "marketing" {
                    r.department == "Marketing"
                } else {
                    matches!(r.id.as_str(), "cto" | "cpo")
                }
            });
            def.skills = if name == "marketing" {
                [
                    "content-review",
                    "lead-research",
                    "analytics",
                    "release-copy",
                ]
                .map(String::from)
                .to_vec()
            } else {
                [
                    "qa-plan",
                    "documentation",
                    "business-analysis",
                    "engineering-support",
                ]
                .map(String::from)
                .to_vec()
            };
            for role in &mut def.roles {
                if role.manager == "co-ceo" {
                    role.manager = "owner".into();
                }
            }
            def.instantiate()
        }
        "personal" => import_template(include_str!("../../../templates/personal.json")),
        _ => Err("unknown template".into()),
    }
}

pub fn import_template(json: &str) -> Result<Template, String> {
    if json.len() > 262144 {
        return Err("template exceeds 256 KiB".into());
    }
    serde_json::from_str::<Definition>(json)
        .map_err(|e| e.to_string())?
        .instantiate()
}

impl Definition {
    fn instantiate(self) -> Result<Template, String> {
        if self.version != 1 || self.roles.len() > 128 {
            return Err("unsupported version or too many roles".into());
        }
        let mut agents = vec![];
        let mut schedules = vec![];
        let mut skills = BTreeSet::new();
        for id in self.skills {
            if bundled_skill(&id).is_none() || !skills.insert(id) {
                return Err("unsupported or duplicate preset skill".into());
            }
        }
        let mut managers = BTreeMap::new();
        let mut folded = BTreeSet::new();
        for r in self.roles {
            if !valid_id(&r.id)
                || !folded.insert(r.id.to_ascii_lowercase())
                || r.id.eq_ignore_ascii_case("owner")
                || r.role.trim().is_empty()
                || r.role.len() > 120
                || r.goal.len() > 2048
                || r.department.len() > 128
                || !matches!(r.kind.as_str(), "agent" | "human")
                || managers.insert(r.id.clone(), r.manager.clone()).is_some()
            {
                return Err("duplicate or invalid role".into());
            }
            let human = r.kind == "human";
            let skill = if human {
                if !r.skill.is_empty() {
                    return Err("human seats cannot run agent skills".into());
                }
                String::new()
            } else if r.skill.is_empty() || r.skill == "brief" {
                "brief".into()
            } else {
                if bundled_skill(&r.skill).is_none() {
                    return Err("unknown built-in skill".into());
                }
                skills.insert(r.skill.clone());
                r.skill
            };
            let mut keys = BTreeSet::new();
            for entry in r
                .times
                .into_iter()
                .map(|time| Start {
                    time,
                    zone: "Europe/Berlin".into(),
                    rule: "daily".into(),
                })
                .chain(r.schedules)
            {
                if human
                    || schedules.len() >= 512
                    || !keys.insert((entry.time.clone(), entry.zone.clone(), entry.rule.clone()))
                {
                    return Err("invalid or duplicate schedule".into());
                }
                let schedule = Schedule {
                    id: format!("slot-{}", schedules.len() + 1),
                    agent: r.id.clone(),
                    time: entry.time,
                    zone: entry.zone,
                    rule: entry.rule,
                    task: String::new(),
                    enabled: false,
                    revision: 1,
                };
                schedule.validate()?;
                schedules.push(schedule);
            }
            agents.push(Agent {
                id: r.id,
                name: r.role.clone(),
                manager: r.manager,
                role: r.role,
                goal: r.goal,
                runtime: if human { "manual" } else { "demo" }.into(),
                skill,
                status: "active".into(),
                kind: r.kind,
                department: r.department,
            });
        }
        for start in managers.keys() {
            let mut visited = BTreeSet::new();
            let mut id = start;
            while id != "owner" {
                if !visited.insert(id) {
                    return Err("reporting cycle".into());
                }
                id = managers.get(id).ok_or("manager outside template")?;
            }
        }
        Ok(Template {
            agents,
            schedules,
            skills: skills.into_iter().collect(),
        })
    }
}

/// Strip IDs and all free text, including personal objectives. The operator can
/// add generic descriptions to the exported JSON after reviewing the file.
pub fn export_template(agents: &[Agent], schedules: &[Schedule]) -> Result<String, String> {
    let aliases = agents
        .iter()
        .filter(|a| a.id != "owner")
        .enumerate()
        .map(|(i, a)| (a.id.as_str(), format!("seat-{}", i + 1)))
        .collect::<BTreeMap<_, _>>();
    let roles = agents
        .iter()
        .filter(|a| a.id != "owner")
        .map(|a| {
            let id = aliases[a.id.as_str()].clone();
            Role {
                id: id.clone(),
                role: format!("{} {}", a.kind, id),
                manager: aliases
                    .get(a.manager.as_str())
                    .cloned()
                    .unwrap_or_else(|| "owner".into()),
                goal: String::new(),
                department: String::new(),
                times: vec![],
                kind: a.kind.clone(),
                skill: if a.kind == "agent" && bundled_skill(&a.skill).is_some() {
                    a.skill.clone()
                } else {
                    String::new()
                },
                schedules: schedules
                    .iter()
                    .filter(|s| s.agent == a.id)
                    .map(|s| Start {
                        time: s.time.clone(),
                        zone: s.zone.clone(),
                        rule: s.rule.clone(),
                    })
                    .collect(),
            }
        })
        .collect();
    let json = serde_json::to_string_pretty(&Definition {
        version: 1,
        roles,
        skills: vec![],
    })
    .map_err(|e| e.to_string())?;
    import_template(&json)?;
    Ok(json)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn allowlisted_methods_cannot_be_substituted_or_bind_human_seats() {
        let src = include_str!("../../../templates/solo.json");
        for bad in [
            "../other",
            "C:/other",
            "https://invalid.example/path",
            "unlisted",
        ] {
            assert!(import_template(&src.replace("product-delivery", bad)).is_err());
        }
        assert!(
            import_template(
                &src.replace("\"decision-brief\"", "\"decision-brief\",\"reviewed\":true")
            )
            .is_err()
        );
        let existing = include_str!("../../../templates/existing.json");
        assert!(
            import_template(&existing.replace(
                "\"id\": \"ceo\"",
                "\"id\":\"ceo\",\"skill\":\"release-copy\""
            ))
            .is_err()
        );
        let solo = template("solo").unwrap();
        assert_eq!(
            solo.agents
                .iter()
                .map(|a| &a.skill)
                .collect::<BTreeSet<_>>()
                .len(),
            8
        );
        assert_eq!(
            template("existing")
                .unwrap()
                .agents
                .iter()
                .filter(|a| a.kind == "agent")
                .count(),
            1
        );
    }
    #[test]
    fn presets_and_roundtrip() {
        for preset in [
            "blank",
            "solo",
            "existing",
            "software",
            "marketing",
            "personal",
        ] {
            let mut t = template(preset).unwrap();
            assert!(t.schedules.iter().all(|s| !s.enabled));
            for a in &mut t.agents {
                a.name = "Confidential".into();
                a.skill = "Confidential".into();
            }
            for s in &mut t.schedules {
                s.task = "Confidential".into();
                s.enabled = true;
            }
            let json = export_template(&t.agents, &t.schedules).unwrap();
            assert!(!json.contains("Confidential"));
            let copy = import_template(&json).unwrap();
            assert!(
                copy.schedules
                    .iter()
                    .all(|s| !s.enabled && s.task.is_empty())
            );
            assert_eq!(copy.agents.len(), t.agents.len());
        }
        let team = template("existing").unwrap();
        assert_eq!(team.agents.iter().filter(|a| a.kind == "human").count(), 6);
        assert_eq!(team.agents.len(), 7);
    }

    #[test]
    fn rejects_authority_injection_and_cycles() {
        let src = include_str!("../../../templates/solo.json");
        assert!(import_template(&src.replace("\"owner\"", "\"cto\"")).is_err());
        assert!(import_template(&src.replace("\"roles\"", "\"approved\":true,\"roles\"")).is_err());
    }
}
