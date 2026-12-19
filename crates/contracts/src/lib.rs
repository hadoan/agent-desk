use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use ts_rs::TS;
#[derive(Clone, Debug, Default, Deserialize, Serialize, TS)]
#[serde(deny_unknown_fields)]
pub struct Agent {
    pub id: String,
    pub name: String,
    pub manager: String,
    pub role: String,
    pub goal: String,
    pub runtime: String,
    pub skill: String,
    // Full ordered assignment for multi-skill profiles. Legacy profiles use skill.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub skills: Option<Vec<String>>,
    pub status: String,
    pub kind: String,
    pub department: String,
}
impl Agent {
    pub fn assigned_skills(&self) -> &[String] {
        self.skills
            .as_deref()
            .unwrap_or_else(|| std::slice::from_ref(&self.skill))
    }
}
#[derive(Clone, Debug, Default, Deserialize, Serialize, TS)]
#[serde(deny_unknown_fields)]
pub struct Task {
    pub id: String,
    pub title: String,
    pub owner: String,
    pub priority: String,
    pub due: String,
    pub criteria: String,
    pub dependencies: String,
    pub branch: String,
    pub link: String,
    pub collaborators: String,
    pub status: String,
}
#[derive(Clone, Debug, Default, Deserialize, Serialize, TS)]
#[serde(deny_unknown_fields)]
pub struct Skill {
    pub id: String,
    pub text: String,
    pub path: String,
    pub digest: String,
    pub name: String,
    pub description: String,
    pub reviewed: bool,
}
#[derive(Clone, Debug, Default, Deserialize, Serialize, TS)]
#[serde(deny_unknown_fields)]
pub struct Note {
    pub id: String,
    pub text: String,
    pub scope: String,
    pub source: String,
    pub confidence: String,
    pub status: String,
    pub pinned: bool,
}
#[derive(Clone, Debug, Default, Deserialize, Serialize, TS)]
#[serde(deny_unknown_fields)]
pub struct Schedule {
    pub id: String,
    pub agent: String,
    pub time: String,
    pub zone: String,
    pub rule: String,
    pub task: String,
    pub enabled: bool,
    pub revision: u32,
}
#[derive(Clone, Debug, Default, Deserialize, Serialize, TS)]
#[serde(deny_unknown_fields)]
pub struct Run {
    pub id: String,
    pub agent: String,
    pub task: String,
    pub runtime: String,
    pub status: String,
    pub input: String,
    pub text: String,
    pub destination: String,
    pub fingerprint: String,
    pub decision: String,
    pub receipt: String,
    #[ts(type = "number")]
    pub created: i64,
    #[ts(type = "number")]
    pub expires: i64,
    pub attempt: u32,
    // Exact reviewed revisions made available in a multi-skill run.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub skill_pins: Option<BTreeMap<String, String>>,
    // Reported by the agent, never inferred from the task or list of available skills.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub used_skills: Option<Vec<String>>,
    // Internal task-selection run for this objective, never a delivery draft.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub picking: Option<String>,
    // Authority the owner's approval mode gave this run when it started.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub approval: Option<responses::ApprovalMode>,
}
#[derive(Clone, Debug, Default, Deserialize, Serialize, TS)]
#[serde(deny_unknown_fields)]
pub struct Message {
    pub id: String,
    pub task: String,
    pub agent: String,
    pub text: String,
    pub due: String,
    pub ack: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub sender: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub evidence: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub criteria: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub parent: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub correlation: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub depth: Option<u8>,
}
#[derive(Clone, Debug, Default, Deserialize, Serialize, TS)]
pub struct EventRow {
    #[ts(type = "number")]
    pub at: i64,
    pub action: String,
    pub actor: String,
    pub id: String,
}
#[derive(Clone, Debug, Default, Deserialize, Serialize, TS)]
pub struct State {
    pub agents: Vec<Agent>,
    pub tasks: Vec<Task>,
    pub skills: Vec<Skill>,
    pub notes: Vec<Note>,
    pub schedules: Vec<Schedule>,
    pub runs: Vec<Run>,
    pub messages: Vec<Message>,
    pub events: Vec<EventRow>,
    pub paused: bool,
    pub limit: u32,
    pub used: u32,
}
/// Compatibility input for string-map clients. Converted before dispatch.
#[derive(Clone, Debug, Default, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct Request {
    pub workspace: String,
    pub action: String,
    #[serde(deserialize_with = "fields::decode")]
    pub args: BTreeMap<String, String>,
}
mod fault;
pub mod responses;
pub use fault::{Fault, FaultCode};
mod commands;
mod fields;
pub use fields::{CommandFields, DistinctFields};
pub mod team;
pub use commands::{Action, CommandRequest, CommandSpec, DeskCommand};
pub fn bindings() -> String {
    [
        format!("export {}\n", Agent::decl()),
        format!("export {}\n", Task::decl()),
        format!("export {}\n", Skill::decl()),
        format!("export {}\n", Note::decl()),
        format!("export {}\n", Schedule::decl()),
        format!("export {}\n", Run::decl()),
        format!("export {}\n", Message::decl()),
        format!("export {}\n", EventRow::decl()),
        format!("export {}\n", State::decl()),
        format!("export {}\n", team::TeamOperation::decl()),
        format!("export {}\n", DeskCommand::decl()),
        "export type Request = { workspace: string } & DeskCommand;\n".into(),
        Fault::bindings(),
        responses::declarations(),
    ]
    .concat()
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn provider_requests_have_closed_shapes() {
        let mut args = BTreeMap::from([("id".into(), "task-1".into())]);
        assert!(DeskCommand::parse(Action::SupervisedPreview, args.clone()).is_ok());
        assert!(DeskCommand::parse(Action::Supervise, args.clone()).is_err());
        assert!(DeskCommand::parse(Action::McpProfile, args.clone()).is_err());
        for key in [
            "path", "command", "identity", "secret", "url", "flags", "module",
        ] {
            args.insert(key.into(), "unused".into());
            assert!(DeskCommand::parse(Action::SupervisedPreview, args.clone()).is_err());
            args.remove(key);
        }
        assert!("shell".parse::<Action>().is_err());
    }

    #[test]
    fn subscription_registration_cannot_carry_credentials_or_command_lines() {
        let binding = BTreeMap::from([
            ("agent".into(), "writer".into()),
            ("model".into(), "default".into()),
            ("sha256".into(), "a".repeat(64)),
        ]);
        assert!(DeskCommand::parse(Action::CodexConnect, binding.clone()).is_ok());
        assert!(DeskCommand::parse(Action::CodexStatus, BTreeMap::new()).is_ok());
        for key in [
            "path", "api_key", "endpoint", "command", "args", "home", "login", "billing",
        ] {
            let fields = BTreeMap::from([(key.into(), "untrusted".into())]);
            let mut login = BTreeMap::from([
                ("sha256".into(), "a".repeat(64)),
                ("confirm".into(), "sign-in".into()),
            ]);
            assert!(DeskCommand::parse(Action::CodexLogin, login.clone()).is_ok());
            assert!(DeskCommand::parse(Action::CodexLogout, login.clone()).is_ok());
            login.extend(fields.clone());
            assert!(DeskCommand::parse(Action::CodexLogout, login.clone()).is_err());
            assert!(DeskCommand::parse(Action::CodexLogin, login).is_err());
            let mut other = binding.clone();
            other.extend(fields.clone());
            assert!(DeskCommand::parse(Action::CodexStatus, fields).is_err());
            assert!(DeskCommand::parse(Action::CodexConnect, other).is_err());
        }
    }
}
