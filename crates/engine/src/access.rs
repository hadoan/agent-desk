//! Offline authority. Additional runtimes and tools must declare their own ceilings.
use crate::{Answer, Args, Company, Run, get, live, required};
use contracts::Action;
use contracts::responses::ApprovalMode;
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum Capability {
    #[serde(rename = "Draft offline")]
    Demo,
    #[serde(rename = "Manual handoff")]
    Manual,
    #[serde(rename = "Scheduled runs")]
    Schedule,
    #[serde(rename = "Shared memory")]
    Shared,
    #[serde(rename = "Role memory")]
    Role,
    #[serde(rename = "Approve draft")]
    Approve,
    #[serde(rename = "Record delivery")]
    Receipt,
    #[serde(rename = "Local Git")]
    Git,
    #[serde(rename = "Supervised drafting")]
    Supervised,
    #[serde(rename = "MCP echo")]
    Echo,
}
use Capability::*;
const ALL: [Capability; 10] = [
    Demo, Manual, Schedule, Shared, Role, Approve, Receipt, Git, Supervised, Echo,
];

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
enum Scope {
    Workspace,
    Agent,
    Task,
    Skill,
}
#[derive(Serialize, Deserialize, PartialEq)]
struct Restriction {
    scope: Scope,
    id: String,
    capability: Capability,
}
#[derive(Default, Serialize, Deserialize)]
pub struct Policy {
    restrictions: Vec<Restriction>,
    version: u32,
    // Absent in earlier snapshots and whenever every step asks.
    #[serde(default, skip_serializing_if = "manual")]
    mode: ApprovalMode,
}
fn manual(mode: &ApprovalMode) -> bool {
    *mode == ApprovalMode::Manual
}
impl Policy {
    pub fn mode(&self) -> ApprovalMode {
        self.mode
    }
    // Relaxing repeats the mode as its confirmation. Tightening never
    // needs one, so a single command always returns to manual review.
    fn change_mode(&mut self, a: &Args) -> Answer<()> {
        let name = required(a, "mode")?;
        let mode: ApprovalMode =
            serde_json::from_value(json!(name)).map_err(|_| "invalid approval mode")?;
        if get(a, "version") != self.version.to_string() {
            return Err("refresh access policy".into());
        }
        if mode > self.mode && get(a, "confirm") != name {
            return Err("confirm approval mode".into());
        }
        if mode != self.mode {
            self.mode = mode;
            self.version = self
                .version
                .checked_add(1)
                .ok_or("policy revision exhausted")?;
        }
        Ok(())
    }
    // An emergency stop also withdraws standing approval.
    pub fn require_review(&mut self) {
        if self.mode != ApprovalMode::Manual {
            self.mode = ApprovalMode::Manual;
            self.version = self.version.saturating_add(1);
        }
    }

    // Restore may add restrictions. Only a fresh explicit policy change
    // can remove a denial recorded since the snapshot. Neither the backup
    // nor the replaced workspace carries a relaxed approval mode forward.
    pub fn reconcile_restore(&mut self, current: Self) -> Answer<()> {
        self.mode = ApprovalMode::Manual;
        self.version = self
            .version
            .max(current.version)
            .checked_add(1)
            .ok_or("policy revision exhausted")?;
        for rule in current.restrictions {
            if !self.restrictions.contains(&rule) {
                self.restrictions.push(rule);
            }
        }
        Ok(())
    }

    pub fn template_rules(&self) -> Answer<Vec<contracts::responses::Restriction>> {
        serde_json::from_value(json!(self.restrictions))
            .map_err(|_| "invalid template restriction".into())
    }

    pub fn view(&self) -> Value {
        json!({"restrictions":self.restrictions,"version":self.version,"capabilities":ALL,"mode":self.mode})
    }
    pub fn allows(&self, agent: &str, task: &str, skill: &str, c: Capability) -> bool {
        !self.restrictions.iter().any(|r| {
            r.capability == c
                && match r.scope {
                    Scope::Workspace => true,
                    Scope::Agent => r.id == agent,
                    Scope::Task => r.id == task,
                    Scope::Skill => r.id == skill,
                }
        })
    }
    pub fn require(
        &self,
        agent: &str,
        task: &str,
        skill: &str,
        runtime: &str,
        scheduled: bool,
    ) -> Answer<()> {
        let mode = match runtime {
            "codex" if !scheduled && self.allows(agent, task, skill, Supervised) => Manual,
            "codex" => return Err("run permission denied".into()),
            "manual" => Manual,
            "demo" | "demo-local" | "demo-cli" | "demo-failure" | "demo-malformed"
            | "demo-timeout" | "demo-partial" | "demo-tool" => Demo,
            _ => return Err("runtime not registered".into()),
        };
        if !self.allows(agent, task, skill, mode)
            || scheduled && !self.allows(agent, task, skill, Schedule)
        {
            return Err("run permission denied".into());
        }
        Ok(())
    }
}
impl Company {
    // Import only denials. Use the same target and capability checks as an
    // interactive policy edit, after the destination seats have been chosen.
    pub(crate) fn apply_template_rules(
        &mut self,
        rules: Vec<contracts::responses::Restriction>,
    ) -> Answer<()> {
        for rule in rules {
            let mut fields: Args =
                serde_json::from_value(json!(rule)).map_err(|_| "invalid template restriction")?;
            fields.insert("allow".into(), "false".into());
            fields.insert("version".into(), self.policy.version.to_string());
            self.change_access(&fields)?;
        }
        Ok(())
    }

    pub fn change_approval(&mut self, a: &Args) -> Answer<()> {
        self.policy.change_mode(a)
    }
    pub fn change_access(&mut self, a: &Args) -> Answer<()> {
        let scope: Scope =
            serde_json::from_value(json!(required(a, "scope")?)).map_err(|_| "unknown scope")?;
        let capability: Capability = serde_json::from_value(json!(required(a, "capability")?))
            .map_err(|_| "unsupported capability")?;
        let id = required(a, "id")?;
        if !match scope {
            Scope::Workspace => id == "*",
            Scope::Agent => self
                .data
                .agents
                .iter()
                .any(|x| x.id == id && x.kind == "agent"),
            Scope::Skill => self.data.skills.iter().any(|x| x.id == id),
            Scope::Task => self.data.tasks.iter().any(|x| x.id == id),
        } {
            return Err("target not in workspace".into());
        }
        if get(a, "version") != self.policy.version.to_string() {
            return Err("refresh access policy".into());
        }
        let r = Restriction {
            scope,
            id: id.into(),
            capability,
        };
        match required(a, "allow")? {
            "true" => self.policy.restrictions.retain(|x| x != &r),
            "false" => {
                if self.policy.restrictions.contains(&r) {
                    return Err("already restricted".into());
                }
                self.policy.restrictions.push(r);
                for run in &mut self.data.runs {
                    let skill = self
                        .bindings
                        .get(&run.id)
                        .map(String::as_str)
                        .or_else(|| {
                            self.data
                                .agents
                                .iter()
                                .find(|x| x.id == run.agent)
                                .map(|x| x.skill.as_str())
                        })
                        .unwrap_or("");
                    if self.policy.allows(&run.agent, &run.task, skill, capability)
                        && run.skill_pins.as_ref().is_none_or(|pins| {
                            pins.keys()
                                .all(|id| self.policy.allows(&run.agent, &run.task, id, capability))
                        })
                    {
                        continue;
                    }
                    let affected = match capability {
                        Manual => matches!(run.runtime.as_str(), "manual" | "codex"),
                        Demo => run.runtime.starts_with("demo"),
                        Schedule => self.scheduled.contains(&run.id),
                        Git | Echo => false,
                        Supervised => {
                            run.runtime == "codex" || self.transmissions.contains_key(&run.id)
                        }
                        _ => true,
                    };
                    if !affected {
                        continue;
                    }
                    if live(run) && !matches!(capability, Approve | Receipt) {
                        run.status = "cancelled".into()
                    }
                    if matches!(run.decision.as_str(), "pending" | "approved") {
                        run.decision = "changes".into()
                    }
                }
            }
            _ => return Err("allow must be true or false".into()),
        }
        self.policy.version = self
            .policy
            .version
            .checked_add(1)
            .ok_or("policy revision exhausted")?;
        Ok(())
    }
    pub fn authorize_result(&self, r: &Run, action: Action) -> Answer<()> {
        let agent = self.agent(&r.agent)?;
        let skill = self.bindings.get(&r.id).unwrap_or(&agent.skill);
        if self.pins.get(&r.id) != Some(&self.revision(skill)?.digest) {
            return Err("skill revision changed, request a new run".into());
        }
        for skill in crate::skill_set::run_ids(r, skill) {
            if let Some(pins) = &r.skill_pins
                && (!agent.assigned_skills().contains(skill)
                    || pins.get(skill) != Some(&self.revision(skill)?.digest))
            {
                return Err("skill revision changed, request a new run".into());
            }
            self.policy.require(
                &r.agent,
                &r.task,
                skill,
                &r.runtime,
                self.scheduled.contains(&r.id),
            )?;
            if matches!(action, Action::Decide | Action::Receipt)
                && !self.policy.allows(&r.agent, &r.task, skill, Approve)
            {
                return Err("review denied".into());
            }
            if action == Action::Receipt && !self.policy.allows(&r.agent, &r.task, skill, Receipt) {
                return Err("delivery receipt denied".into());
            }
        }
        Ok(())
    }
}
