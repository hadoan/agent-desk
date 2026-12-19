//! Version 1. Keep action spellings and string-valued fields stable across
//! IPC, CLI and the local broker. The domain validates values and grants.
use super::{BTreeMap, Deserialize, Request, Serialize, TS};

use crate::team::TeamOperation;
type Fields = BTreeMap<String, String>;

/// Read-only command metadata. The typed parser remains the final authority.
#[derive(Debug, Serialize)]
pub struct CommandSpec {
    pub name: &'static str,
    pub required: &'static [&'static str],
    pub optional: &'static [&'static str],
}

// Every entry defines required fields followed by optional fields. Derive
// both the tagged payload and the routing key from the same declaration.
macro_rules! commands {
    ($($variant:ident $wire:literal [$($key:ident),*] [$($opt:ident),*];)*) => {
        #[derive(Clone, Copy, Debug, Eq, PartialEq, Deserialize, Serialize)]
        pub enum Action {
            #[serde(rename = "team-call")] TeamCall,
            $(#[serde(rename = $wire)] $variant,)*
        }
        impl Action {
            pub const SPECS: &'static [CommandSpec] = &[
                CommandSpec {name:"team-call",required:&["device","operation"],optional:&[]},
                $(CommandSpec {name:$wire, required:&[$(stringify!($key)),*], optional:&[$(stringify!($opt)),*]},)*
            ];
            pub const fn desktop_only(self) -> bool {
                matches!(self, Self::Quit | Self::DesktopSettings | Self::DesktopStartup | Self::DesktopShortcut)
            }
            /// Live pixels and human input. Desktop only, never logged or stored.
            pub const fn live_view(self) -> bool {
                matches!(self, Self::BrowserFrame | Self::BrowserInput)
            }
            pub const fn name(self) -> &'static str {
                match self { Self::TeamCall => "team-call", $(Self::$variant => $wire,)* }
            }
        }
        impl std::str::FromStr for Action {
            type Err = &'static str;
            fn from_str(name: &str) -> Result<Self, Self::Err> {
                match name { "team-call" => Ok(Self::TeamCall), $($wire => Ok(Self::$variant),)* _ => Err("unknown action") }
            }
        }

        #[derive(Clone, Debug, Eq, PartialEq, Serialize, TS)]
        #[serde(tag = "action", content = "args", deny_unknown_fields)]
        #[ts(tag = "action", content = "args")]
        pub enum DeskCommand {
            #[serde(rename = "team-call")] #[ts(rename = "team-call")]
            TeamCall {
                device: String,
                #[serde(flatten)] #[ts(flatten)]
                operation: TeamOperation,
            },
            $(#[serde(rename = $wire)] #[ts(rename = $wire)]
            $variant {
                $($key: String,)*
                $(#[ts(optional)]
                #[serde(skip_serializing_if = "Option::is_none")]
                $opt: Option<String>,)*
            },)*
        }
        impl DeskCommand {
            pub fn action(&self) -> Action {
                match self { Self::TeamCall{..} => Action::TeamCall, $(Self::$variant { .. } => Action::$variant,)* }
            }
            pub fn parse(action: Action, mut fields: Fields) -> Result<Self, &'static str> {
                let cmd = match action {
                    Action::TeamCall => {
                        let device = fields.remove("device").ok_or("missing device")?;
                        let operation = fields.remove("operation").ok_or("missing operation")?;
                        return Ok(Self::TeamCall { device, operation: TeamOperation::parse(&operation, fields)? });
                    }
                    $(Action::$variant => Self::$variant {
                        $($key: fields.remove(stringify!($key)).ok_or(concat!("missing ", stringify!($key)))?,)*
                        $($opt: fields.remove(stringify!($opt)),)*
                    },)*
                };
                if !fields.is_empty() { return Err("unsupported command fields"); }
                Ok(cmd)
            }
            pub fn into_fields(self) -> Fields {
                match self {
                    Self::TeamCall { device, operation } => {
                        let mut fields = operation.into_args();
                        fields.insert("device".into(), device);
                        fields
                    }
                    $(Self::$variant { $($key,)* $($opt,)* } => {
                        #[allow(unused_mut)]
                        let mut fields = Fields::new();
                        $(fields.insert(stringify!($key).into(), $key);)*
                        $(if let Some(value) = $opt { fields.insert(stringify!($opt).into(), value); })*
                        fields
                    },)*
                }
            }
        }
        #[cfg(test)]
        #[test]
        fn every_command_round_trips_and_rejects_extraneous_fields() {
            $({
                let action: Action = $wire.parse().unwrap();
                assert_eq!(action.name(), $wire);
                let mut fields = Fields::new();
                $(fields.insert(stringify!($key).into(), stringify!($key).into());)*
                let minimal = DeskCommand::parse(action, fields.clone()).unwrap();
                assert_eq!(minimal.into_fields(), fields);
                $(let mut incomplete = fields.clone();
                  incomplete.remove(stringify!($key));
                  assert!(DeskCommand::parse(action, incomplete).is_err());)*
                $(fields.insert(stringify!($opt).into(), stringify!($opt).into());)*
                let cmd = DeskCommand::parse(action, fields.clone()).unwrap();
                assert_eq!(cmd.action(), action);
                let wire = serde_json::json!({"action":$wire,"args":fields});
                assert_eq!(serde_json::to_value(&cmd).unwrap(), wire);
                assert_eq!(serde_json::from_value::<DeskCommand>(wire).unwrap(), cmd);
                assert_eq!(cmd.into_fields(), fields);
                fields.insert("unexpected".into(), "x".into());
                assert!(DeskCommand::parse(action, fields).is_err());
            })*
        }
    };
}

commands! {
    Doctor "doctor" [] [];
    Workspaces "workspaces" [] [];
    Catalog "catalog" [] [];
    State "state" [] [page_size,cursor,known,view,query,offset,record,part];
    Brief "brief" [] [];
    Backup "backup" [] [];
    Restore "restore" [id, confirm] [];
    WorkerStart "worker-start" [id] [];
    WorkerStatus "worker-status" [] [];
    WorkerStop "worker-stop" [] [];
    Next "next" [id] [];
    SchedulePreview "schedule-preview" [date] [];
    Agent "agent" [id, name, kind, status] [manager, runtime, role, goal, department, skill, skills, codex_model, codex_sha256];
    Task "task" [id, title] [owner, criteria, priority, due, dependencies, branch, link, collaborators];
    Release "release" [task, agent] [];
    Handoff "handoff" [task, agent, text] [due, previous, parent, evidence, criteria];
    HandoffsList "handoffs-list" [] [status, offset, id];
    HandoffsCreate "handoffs-create" [title] [run, fingerprint, text, destination, reference, reason];
    HandoffsUpdate "handoffs-update" [id, revision] [title, text, destination, reference, reason, status];
    HandoffsOpen "handoffs-open" [id, revision, field] [];
    HandoffsReport "handoffs-report" [id, revision, confirm] [permalink, objective, note, text];
    BrowserEngine "browser-engine" [] [path, confirm];
    BrowserProfiles "browser-profiles" [] [];
    BrowserProfile "browser-profile" [name, origins] [id, revision, account, check_url, check_selector, check_pointer, start];
    BrowserProfileRemove "browser-profile-remove" [id, revision, confirm] [];
    BrowserOpen "browser-open" [profile] [url];
    BrowserStatus "browser-status" [profile] [];
    BrowserNavigate "browser-navigate" [profile, url] [];
    BrowserVerify "browser-verify" [profile] [];
    BrowserControl "browser-control" [profile, to] [confirm];
    BrowserStop "browser-stop" [profile] [];
    BrowserClear "browser-clear" [profile, confirm] [];
    BrowserGrant "browser-grant" [id, profile, agent, objective, scope, confirm] [uses, minutes, description, text, destination, field, submit, receipt];
    BrowserRevoke "browser-revoke" [profile] [];
    BrowserFrame "browser-frame" [profile] [after];
    BrowserInput "browser-input" [profile, generation, events] [];
    Ack "ack" [id] [];
    PauseAll "pause-all" [] [];
    Resume "resume" [] [];
    Emergency "emergency" [] [];
    Budget "budget" [limit] [];
    Preview "preview" [agent, task] [runtime, key, plan, skills];
    Start "start" [agent, task, key] [runtime, plan, skills];
    Schedule "schedule" [id, agent, task, time, zone, rule] [enabled];
    Unschedule "unschedule" [id] [];
    Cancel "cancel" [id] [];
    Edit "edit" [id, destination, text] [fingerprint];
    DraftHistory "draft-history" [id, fingerprint] [];
    Result "result" [id, text] [format, skills];
    Receipt "receipt" [id, fingerprint, text] [];
    Quit "quit" [] [];
    DesktopSettings "desktop-settings" [] [];
    DesktopShortcut "desktop-shortcut" [key] [];
    DesktopStartup "desktop-startup" [enabled, language] [];
    Init "init" [] [template, definition, seats, seed];
    ExportTemplate "export-template" [] [workflows, restrictions];
    TemplatePreview "template-preview" [template] [definition];
    FlowCreate "flow_create" [name, steps] [];
    FlowAdvance "flow_advance" [id, step, evidence, decision] [revision];
    FlowCancel "flow_cancel" [id] [revision];
    PostList "post_list" [] [];
    PostCreate "post_create" [title, copy, destination, evidence] [];
    PostConfirm "post_confirm" [id, live] [revision];
    PostEdit "post_edit" [id, copy, destination] [revision, fingerprint];
    PostDecide "post_decide" [id, fingerprint, decision] [revision];
    PostReceipt "post_receipt" [id, fingerprint, receipt] [revision, qualified, prepared_minutes, review_minutes, corrections];
    PostMetrics "post_metrics" [id, fingerprint, measurement_version] [revision, qualified, prepared_minutes, review_minutes, corrections];
    PostReport "post_report" [] [];
    Grant "grant" [id, role] [];
    Revoke "revoke" [id] [];
    Tasks "tasks" [] [version];
    Reviews "reviews" [] [];
    Claim "claim" [task, agent] [];
    Complete "complete" [task, agent] [version];
    Decide "decide" [id, fingerprint, decision] [];
    Skill "skill" [id] [text, path, archive, repo, revision, subdir, run, base, input, expected, outcome, expected_digest, manifest, public_key];
    VerifyPublisher "verify-publisher" [archive, manifest, public_key] [];
    PublisherKeys "publisher-keys" [] [];
    TrustPublisher "trust-publisher" [archive, manifest, public_key, publisher, fingerprint, revision, confirm] [];
    RevokePublisher "revoke-publisher" [fingerprint, revision, confirm] [];
    Discover "discover" [path] [];
    ArchiveSkill "archive-skill" [id, digest, parent] [];
    ExportSkill "export-skill" [id] [digest];
    SkillTest "skill-test" [id, input, expected] [digest];
    EvaluateSkill "evaluate-skill" [id, digest, run, base, input, outcome, output, verdict, reason] [];
    ReviewSkill "review-skill" [id, digest] [evaluation];
    RestoreSkill "restore-skill" [id, digest, confirm] [];
    Note "note" [id, status] [scope, text, source, confidence, pinned, review_date, retention_days, version, confirm];
    NoteHistory "note-history" [id] [];
    NoteSummary "note-summary" [scope] [];
    NotePropose "note-propose" [id, scope, digest] [version, review_date, retention_days];
    NotePin "note-pin" [id, pinned] [version];
    NoteRemove "note-remove" [id, version, confirm] [];
    ExportMemory "export-memory" [scope] [format];
    MemoryFile "memory-file" [scope, format, confirm] [];
    HandbookShow "handbook-show" [] [];
    HandbookSet "handbook-set" [text, confirm] [digest];
    HandbookRepository "handbook-repository" [confirm] [path];
    Inspect "inspect" [path] [];
    GitPlan "git-plan" [task, path, parent, issue, tests] [];
    GitCheckout "git-checkout" [task, fingerprint] [];
    GitStage "git-stage" [task, file, evidence] [];
    GitDiff "git-diff" [task] [list];
    GitCommit "git-commit" [task, fingerprint] [];
    GitReconcile "git-reconcile" [task] [];
    GitHandoff "git-handoff" [task, head, version, phase] [account, repository, repository_id, project, project_id, observation, fingerprint];
    SpendEntry "spend-entry" [run] [];
    SpendView "spend-view" [] [];
    UsageReport "usage-report" [] [group, days];
    Objectives "objectives" [] [];
    HarnessStatus "harness-status" [] [objective, agent];
    HarnessCapabilities "harness-capabilities" [agent] [objective];
    HarnessPolicy "harness-policy" [agent] [objective];
    HarnessGrant "harness-grant" [id, agent, objective, description, recipe, confirm] [uses, complete];
    HarnessLearn "harness-learn" [id, scope, confirm] [];
    HarnessRevoke "harness-revoke" [id] [];
    ExecutionList "execution-list" [] [objective, agent];
    ExecutionInspect "execution-inspect" [id] [];
    ExecutionRecover "execution-recover" [id] [];
    ExperimentList "experiment-list" [] [objective, agent];
    ExperimentResults "experiment-results" [id] [];
    ObjectiveRun "objective-run" [id] [];
    ObjectiveWatch "objective-watch" [id] [];
    AutonomyStatus "autonomy-status" [] [];
    AutonomyEnable "autonomy-enable" [objective, agent, limit, confirm] [];
    AutonomyCodex "autonomy-codex" [objective, agents, limit, confirm] [];
    AutonomyDisable "autonomy-disable" [objective, agent] [];
    MessageList "message-list" [objective] [agent];
    MessageSend "message-send" [objective, from, to, text] [reply, plan];
    ObjectivePreview "objective-preview" [title, metric, target, lead, due, limit, supervised] [base, context];
    ObjectiveLaunch "objective-launch" [title, metric, target, lead, due, limit, supervised, fingerprint, confirm] [base, context];
    ObjectiveUpdate "objective-update" [id, fingerprint, operation] [channel, count, sample, evidence, confirm, task, limit];
    SpendPreview "spend-preview" [statement] [];
    SpendReconcile "spend-reconcile" [statement, fingerprint, confirm] [];
    SpendConfig "spend-config" [currency, monthly, per_run] [alert_percent, agent];
    SpendReserve "spend-reserve" [run, agent, currency, bound] [];
    SpendSettle "spend-settle" [run, currency, actual] [];
    SpendRelease "spend-release" [run, reason] [];
    History "history" [] [before];
    ActivitySettings "activity-settings" [] [];
    ActivityConfig "activity-config" [confirm, version, days, entries] [];
    ActivityClear "activity-clear" [confirm, version] [];
    ActivityExport "activity-export" [confirm, version] [];
    ActivityRecover "activity-recover" [confirm, version] [];
    CodexStatus "codex-status" [] [];
    CodexLogin "codex-login" [sha256, confirm] [];
    CodexLogout "codex-logout" [sha256, confirm] [];
    CodexConnect "codex-connect" [agent, model, sha256] [];
    ClaudeLaunch "claude-launch" [agent] [];
    Connect "connect" [agent, provider, model, confirm] [path, sha256, effort, auth];
    Disconnect "disconnect" [agent] [];
    ProviderModels "provider-models" [provider, confirm] [];
    IdentifyCli "identify-cli" [provider, path] [];
    SupervisedPreview "supervised-preview" [id] [];
    Supervise "supervise" [id, expires, fingerprint, confirm] [module];
    LocalSlotPreview "local-slot-preview" [id] [];
    LocalSlotGrant "local-slot-grant" [id, expires, fingerprint, confirm, module] [];
    LocalSlotRevoke "local-slot-revoke" [id] [];
    McpProfile "mcp-profile" [] [];
    McpPreview "mcp-preview" [task, text] [];
    McpEcho "mcp-echo" [task, text, expires, fingerprint, confirm] [];
    Permission "permission" [scope, id, capability, allow, version] [];
    ApprovalMode "approval-mode" [mode, version] [confirm];
}

#[derive(Clone, Debug, Deserialize, Serialize)]
#[serde(try_from = "Request")]
pub struct CommandRequest {
    pub workspace: String,
    #[serde(flatten)]
    pub command: DeskCommand,
}
impl CommandRequest {
    pub fn new(workspace: String, command: DeskCommand) -> Self {
        Self { workspace, command }
    }
    pub fn parse(workspace: String, action: Action, fields: Fields) -> Result<Self, &'static str> {
        Self::check_size(&fields)?;
        Ok(Self::new(workspace, DeskCommand::parse(action, fields)?))
    }
    pub fn check_size(fields: &Fields) -> Result<(), &'static str> {
        if fields.len() > 40
            || fields.iter().map(|(k, v)| k.len() + v.len()).sum::<usize>() > 131072
        {
            return Err("request too large");
        }
        Ok(())
    }
}
impl TryFrom<Request> for CommandRequest {
    type Error = &'static str;
    fn try_from(raw: Request) -> Result<Self, Self::Error> {
        Self::parse(raw.workspace, raw.action.parse()?, raw.args)
    }
}

impl<'de> Deserialize<'de> for DeskCommand {
    fn deserialize<D: serde::Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        #[derive(Deserialize)]
        #[serde(deny_unknown_fields)]
        struct Payload {
            action: Action,
            #[serde(deserialize_with = "crate::fields::decode")]
            args: Fields,
        }
        let payload = Payload::deserialize(deserializer)?;
        Self::parse(payload.action, payload.args).map_err(serde::de::Error::custom)
    }
}

#[test]
fn team_envelope_uses_the_nested_operation_schema() {
    let wire = serde_json::json!({"workspace":"sample","action":"team-call","args":{"device":"d","operation":"claim","task":"t"}});
    let typed = serde_json::from_value::<CommandRequest>(wire.clone()).unwrap();
    assert_eq!(typed.command.action(), Action::TeamCall);
    assert_eq!(serde_json::to_value(&typed).unwrap(), wire);
    let mut invalid = wire;
    invalid["args"]["operation"] = "tasks".into();
    assert!(serde_json::from_value::<CommandRequest>(invalid).is_err());
}

#[test]
fn ambiguity_and_oversize_fields_fail_before_routing() {
    for raw in [
        r#"{"workspace":"sample","action":"task","args":{"id":"a","\u0069d":"b","title":"Test"}}"#,
        r#"{"workspace":"sample","action":"quit","args":{"id":"x"}}"#,
        r#"{"workspace":"sample","action":"task","args":{"title":"Test","id":"a","owner":null}}"#,
        r#"{"workspace":"sample","action":"grant","args":{"id":"a","role":"worker"},"actor":"owner"}"#,
    ] {
        assert!(serde_json::from_str::<CommandRequest>(raw).is_err());
    }
    let large = Fields::from([("template".into(), "x".repeat(131072))]);
    assert!(CommandRequest::parse("sample".into(), Action::Init, large).is_err());
}
