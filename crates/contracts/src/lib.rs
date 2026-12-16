use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use ts_rs::TS;
#[derive(Clone, Debug, Default, Deserialize, Serialize, TS)]
pub struct Agent {
    pub id: String,
    pub name: String,
    pub manager: String,
    pub role: String,
    pub goal: String,
    pub runtime: String,
    pub skill: String,
    pub status: String,
    pub kind: String,
    pub department: String,
}
#[derive(Clone, Debug, Default, Deserialize, Serialize, TS)]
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
}
#[derive(Clone, Debug, Default, Deserialize, Serialize, TS)]
pub struct Message {
    pub id: String,
    pub task: String,
    pub agent: String,
    pub text: String,
    pub due: String,
    pub ack: bool,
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
#[derive(Clone, Debug, Default, Deserialize, Serialize, TS)]
#[serde(deny_unknown_fields)]
pub struct Request {
    pub workspace: String,
    pub action: String,
    pub args: BTreeMap<String, String>,
}
#[derive(Clone, Debug, Default, Deserialize, Serialize, TS)]
pub struct Fault {
    pub code: String,
    pub message: String,
    pub correlation: String,
    pub version: u32,
}
/// Version-one provider operations keep the existing string-map wire format.
/// Resolve only server-side registrations. No operation accepts arbitrary
/// endpoints, bearer tokens, executable flags or delegated identities.
#[derive(Deserialize, Serialize, TS)]
#[serde(tag = "action", content = "args", rename_all = "kebab-case")]
#[ts(tag = "action", content = "args", rename_all = "kebab-case")]
#[serde(deny_unknown_fields)]
pub enum ProviderCommand {
    Connect {
        agent: String,
        provider: String,
        model: String,
        confirm: String,
    },
    Disconnect {
        agent: String,
    },
    ProviderModels {
        provider: String,
        confirm: String,
    },
    IdentifyCli {
        provider: String,
        path: String,
    },
    SupervisedPreview {
        id: String,
    },
    Supervise {
        id: String,
        expires: String,
        fingerprint: String,
        confirm: String,
        #[ts(optional)]
        #[serde(skip_serializing_if = "Option::is_none")]
        module: Option<String>,
    },
    LocalSlotPreview {
        id: String,
    },
    LocalSlotGrant {
        id: String,
        expires: String,
        fingerprint: String,
        confirm: String,
        module: String,
    },
    LocalSlotRevoke {
        id: String,
    },
    McpProfile {},
    McpPreview {
        task: String,
        text: String,
    },
    McpEcho {
        task: String,
        text: String,
        expires: String,
        fingerprint: String,
        confirm: String,
    },
    Permission {
        scope: String,
        id: String,
        capability: String,
        allow: String,
        version: String,
    },
}
impl ProviderCommand {
    pub fn parse(action: &str, args: &BTreeMap<String, String>) -> Result<Self, &'static str> {
        serde_json::from_value(serde_json::json!({"action":action,"args":args}))
            .map_err(|_| "invalid provider command fields")
    }
}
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
        format!("export {}\n", Request::decl()),
        format!("export {}\n", ProviderCommand::decl()),
        format!("export {}\n", Fault::decl()),
    ]
    .concat()
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn provider_requests_have_closed_shapes() {
        let mut args = BTreeMap::from([("id".into(), "task-1".into())]);
        assert!(ProviderCommand::parse("supervised-preview", &args).is_ok());
        assert!(ProviderCommand::parse("supervise", &args).is_err());
        assert!(ProviderCommand::parse("mcp-profile", &args).is_err());
        for key in [
            "path", "command", "identity", "secret", "url", "flags", "module",
        ] {
            args.insert(key.into(), "unused".into());
            assert!(ProviderCommand::parse("supervised-preview", &args).is_err());
            args.remove(key);
        }
        assert!(ProviderCommand::parse("shell", &args).is_err());
    }
}
