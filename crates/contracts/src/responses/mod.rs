//! Success contracts. The original command determines the decoder, even
//! for structurally identical replies and empty lists. Keep v1 payloads bare.
use super::*;
use serde_json::Value;

#[derive(Debug, Serialize, Deserialize, TS)]
#[serde(deny_unknown_fields)]
pub struct BillingMatch {
    pub reference: String,
    pub run: String,
    pub agent: String,
    pub month: String,
    pub bound: String,
    pub actual: String,
    pub exceeded_bound: bool,
    pub already_matched: bool,
}
#[derive(Debug, Serialize, Deserialize, TS)]
#[serde(deny_unknown_fields)]
pub struct BillingReview {
    pub workspace: String,
    pub currency: String,
    pub fingerprint: String,
    pub total: String,
    pub rows: Vec<BillingMatch>,
}

mod snapshot;
mod tools;
pub use snapshot::*;
pub use tools::*;

#[derive(Debug, Serialize, Deserialize, TS)]
#[serde(deny_unknown_fields)]
pub struct ObjectiveBoard {
    pub leads: Vec<String>,
    pub today: String,
    pub sunday: String,
    pub objectives: Vec<ObjectiveView>,
}
#[derive(Clone, Debug, Default, Serialize, Deserialize, TS)]
#[serde(deny_unknown_fields)]
pub struct Autonomy {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub decision_lead: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub can_create: Option<bool>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional, type = "number")]
    pub codex_until: Option<i64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub codex_budget: Option<u32>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub until_budget: Option<bool>,
    pub objective: String,
    pub agent: String,
    pub enabled: bool,
    pub remaining: u32,
    pub state: String,
    pub reason: String,
    pub selection: String,
    pub task: String,
    pub run: String,
}
#[derive(Clone, Debug, Serialize, Deserialize, TS)]
#[serde(deny_unknown_fields)]
pub struct AgentMessage {
    // The lead's final plan for the objective group chat.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub plan: Option<bool>,
    pub id: String,
    pub from: String,
    pub to: String,
    pub text: String,
    pub reply: String,
    pub run: String,
    #[ts(type = "number")]
    pub at: i64,
}
#[derive(Clone, Debug, Serialize, Deserialize, TS)]
#[serde(deny_unknown_fields)]
pub struct HarnessGrantView {
    pub id: String,
    pub agent: String,
    pub objective: String,
    pub description: String,
    pub capability: String,
    pub recipe: String,
    pub remaining: u32,
    pub complete: bool,
    pub active: bool,
}
#[derive(Clone, Debug, Serialize, Deserialize, TS)]
#[serde(deny_unknown_fields)]
pub struct ExecutionRecord {
    pub id: String,
    pub run: String,
    pub task: String,
    pub agent: String,
    pub objective: String,
    pub tool: String,
    pub capability: String,
    pub status: String,
    pub hypothesis: String,
    pub metric: String,
    pub baseline: String,
    pub observed: String,
    pub expected: String,
    pub evidence: String,
    pub lesson: String,
    pub completed: bool,
    #[ts(type = "number")]
    pub at: i64,
}
#[derive(Debug, Serialize, Deserialize, TS)]
#[serde(deny_unknown_fields)]
pub struct HarnessView {
    pub paused: bool,
    pub grants: Vec<HarnessGrantView>,
    pub executions: Vec<ExecutionRecord>,
}
#[derive(Debug, Serialize, Deserialize, TS)]
#[serde(deny_unknown_fields)]
pub struct ObjectiveActivity {
    pub selection_runs: u32,
    pub planning_runs: u32,
    pub work_runs: u32,
    pub work_tasks: u32,
    pub completed_tasks: u32,
}
#[derive(Debug, Serialize, Deserialize, TS)]
#[serde(deny_unknown_fields)]
pub struct ObjectiveView {
    pub activity: ObjectiveActivity,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub messages: Option<Vec<AgentMessage>>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub plan: Option<AgentMessage>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub eligible: Option<Vec<String>>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub autonomy: Option<Vec<Autonomy>>,
    pub base: String,
    pub days_left: u32,
    #[serde(deserialize_with = "Option::deserialize")]
    pub daily_target: Option<u32>,
    pub id: String,
    pub title: String,
    pub metric: String,
    pub target: u32,
    pub lead: String,
    pub due: String,
    pub limit: u32,
    pub supervised: bool,
    pub status: String,
    #[serde(deserialize_with = "Option::deserialize")]
    pub progress: Option<u32>,
    pub sample: u32,
    pub used: u32,
    pub fingerprint: String,
    pub steps: Vec<ObjectiveStep>,
    pub observations: Vec<Observation>,
    pub advice: String,
    pub proposed: Vec<Task>,
    pub can_delegate: bool,
    pub invalid_plan: bool,
    pub usage: UsageRow,
}
#[derive(Debug, Serialize, Deserialize, TS)]
#[serde(deny_unknown_fields)]
pub struct ObjectiveStep {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub selection: Option<bool>,
    pub assigned: String,
    pub planning: bool,
    pub report: String,
    pub task: Task,
    pub runtime: String,
    pub stage: String,
    pub run_id: String,
    pub decision: String,
}
#[derive(Debug, Clone, Serialize, Deserialize, TS)]
#[serde(deny_unknown_fields)]
pub struct Observation {
    pub channel: String,
    pub count: u32,
    pub sample: u32,
    pub evidence: String,
    #[ts(type = "number")]
    pub at: i64,
}

#[derive(Clone, Debug, Serialize, Deserialize, TS)]
#[serde(deny_unknown_fields)]
pub struct DraftDecision {
    pub actor: String,
    #[ts(type = "number")]
    pub at: i64,
    pub decision: String,
}

#[derive(Clone, Debug, Serialize, Deserialize, TS)]
#[serde(deny_unknown_fields)]
pub struct DraftRevision {
    pub fingerprint: String,
    pub text: String,
    pub destination: String,
    pub editor: String,
    #[ts(type = "number")]
    pub edited_at: i64,
    pub decision: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub review: Option<DraftDecision>,
}

#[derive(Clone, Debug, Serialize, Deserialize, TS)]
#[serde(deny_unknown_fields)]
pub struct HandoffCard {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub posted: Option<ManualPost>,
    pub id: String,
    pub revision: u32,
    pub title: String,
    pub text: String,
    pub destination: String,
    pub reference: String,
    pub reason: String,
    pub status: String,
    pub run: String,
    pub agent: String,
    pub fingerprint: String,
    #[ts(type = "number")]
    pub updated: i64,
}

#[derive(Clone, Debug, Serialize, Deserialize, TS)]
#[serde(deny_unknown_fields)]
pub struct ManualPost {
    pub objective: String,
    pub recipients: Vec<String>,
    pub permalink: String,
    pub text: String,
    pub note: String,
    #[ts(type = "number")]
    pub at: i64,
}

#[derive(Debug, Serialize, Deserialize, TS)]
#[serde(deny_unknown_fields)]
pub struct HandoffQueue {
    pub items: Vec<HandoffCard>,
    pub total: u32,
    #[serde(default)]
    pub composers: std::collections::BTreeMap<String, String>,
}

/// Pinned embedded browser engine on this computer.
#[derive(Clone, Debug, Default, Serialize, Deserialize, TS)]
#[serde(deny_unknown_fields)]
pub struct BrowserEngineView {
    pub pinned: bool,
    pub available: bool,
    pub path: String,
    pub sha256: String,
}

#[derive(Clone, Debug, Default, Serialize, Deserialize, TS)]
#[serde(deny_unknown_fields)]
pub struct BrowserEvent {
    #[ts(type = "number")]
    pub at: i64,
    pub text: String,
}

/// What is happening in one profile's tab right now. Held in memory only.
#[derive(Clone, Debug, Default, Serialize, Deserialize, TS)]
#[serde(deny_unknown_fields)]
pub struct BrowserLive {
    pub open: bool,
    /// none, human, agent or paused.
    pub owner: String,
    pub generation: u32,
    pub private: bool,
    pub verified: bool,
    pub account: String,
    pub origin: String,
    pub url: String,
    pub title: String,
    pub attention: String,
    pub activity: Vec<BrowserEvent>,
}

#[derive(Clone, Debug, Default, Serialize, Deserialize, TS)]
#[serde(deny_unknown_fields)]
pub struct BrowserProfileView {
    pub id: String,
    pub name: String,
    pub origins: Vec<String>,
    pub account: String,
    pub check_url: String,
    pub check_selector: String,
    pub check_pointer: String,
    pub start: String,
    pub revision: u32,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional, type = "number")]
    pub verified_at: Option<i64>,
    #[serde(default)]
    pub live: BrowserLive,
}

#[derive(Debug, Default, Serialize, Deserialize, TS)]
#[serde(deny_unknown_fields)]
pub struct BrowserBoard {
    pub engine: BrowserEngineView,
    pub profiles: Vec<BrowserProfileView>,
    pub grants: Vec<HarnessGrantView>,
}

/// Newest viewport image. `data` is empty when nothing newer exists.
#[derive(Debug, Default, Serialize, Deserialize, TS)]
#[serde(deny_unknown_fields)]
pub struct BrowserFrameView {
    pub sequence: u32,
    pub data: String,
    pub width: u32,
    pub height: u32,
    pub owner: String,
    pub generation: u32,
    pub open: bool,
}

#[derive(Clone, Debug, Default, Serialize, Deserialize, TS)]
#[serde(deny_unknown_fields)]
pub struct DraftHistory {
    pub id: String,
    pub fingerprint: String,
    pub revisions: Vec<DraftRevision>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub review: Option<DraftDecision>,
}

#[derive(Debug, Deserialize, Serialize, TS)]
#[serde(deny_unknown_fields)]
pub struct Ack {
    #[serde(deserialize_with = "affirmative")]
    #[ts(type = "true")]
    pub ok: bool,
}
fn affirmative<'de, D: serde::Deserializer<'de>>(d: D) -> Result<bool, D::Error> {
    if bool::deserialize(d)? {
        Ok(true)
    } else {
        Err(serde::de::Error::custom("expected acknowledgement"))
    }
}
#[derive(Debug, Deserialize, Serialize, TS)]
#[serde(deny_unknown_fields)]
pub struct Receipt {
    pub id: String,
    // Present when the approval mode lets this run continue without a click.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub approval: Option<ApprovalMode>,
}
#[derive(Debug, Deserialize, Serialize, TS)]
#[serde(deny_unknown_fields)]
pub struct Backup {
    pub id: String,
    pub path: String,
    pub privacy: String,
}
#[derive(Debug, Deserialize, Serialize, TS)]
#[serde(deny_unknown_fields)]
pub struct OwnerAction {
    pub kind: String,
    pub id: String,
    pub agent: String,
    pub subject: String,
    pub objective: String,
}
#[derive(Debug, Deserialize, Serialize, TS)]
#[serde(deny_unknown_fields)]
pub struct TeamStatus {
    pub agent: String,
    pub state: String,
    pub task: String,
    pub run: String,
    pub remaining: u32,
    pub blockers: Vec<String>,
}
#[derive(Debug, Deserialize, Serialize, TS)]
#[serde(deny_unknown_fields)]
pub struct Brief {
    pub actions: Vec<OwnerAction>,
    pub team: Vec<TeamStatus>,
    pub summary: String,
    pub decision: String,
    pub risks: Vec<String>,
}
#[derive(Debug, Deserialize, Serialize, TS)]
#[serde(deny_unknown_fields)]
pub struct Preview {
    pub input: String,
    pub runtime: String,
    pub plan: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub skill_pins: Option<std::collections::BTreeMap<String, String>>,
}
#[derive(Debug, Deserialize, Serialize, TS)]
#[serde(deny_unknown_fields)]
pub struct WorkerStatus {
    #[serde(deserialize_with = "Option::deserialize")]
    pub worker: Option<String>,
    #[ts(optional)]
    #[serde(skip_serializing_if = "Option::is_none")]
    pub broker_pid: Option<u32>,
    #[ts(optional)]
    #[serde(skip_serializing_if = "Option::is_none")]
    pub protocol: Option<u8>,
}
#[derive(Debug, Deserialize, Serialize, TS)]
#[serde(deny_unknown_fields)]
pub struct CleanupReport {
    pub pending: u32,
    #[ts(optional)]
    #[serde(skip_serializing_if = "Option::is_none")]
    pub recovered: Option<u32>,
    #[ts(optional)]
    #[serde(skip_serializing_if = "Option::is_none")]
    pub busy: Option<u32>,
}
#[derive(Debug, Deserialize, Serialize, TS)]
#[serde(deny_unknown_fields)]
pub struct NativeCleanup {
    #[serde(deserialize_with = "Option::deserialize")]
    pub startup: Option<CleanupReport>,
    #[serde(deserialize_with = "Option::deserialize")]
    pub current: Option<CleanupReport>,
}
#[derive(Debug, Deserialize, Serialize, TS)]
#[serde(deny_unknown_fields)]
pub struct Doctor {
    pub version: String,
    pub root: String,
    pub schema: u32,
    pub native_cleanup: NativeCleanup,
    pub health: String,
    pub warning: String,
}
#[derive(Debug, Deserialize, Serialize, TS)]
#[serde(rename_all = "lowercase")]
#[ts(rename_all = "lowercase")]
pub enum Startup {
    Registered,
    Off,
    Conflict,
    Unavailable,
}
#[derive(Debug, Deserialize, Serialize, TS)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
#[ts(rename_all = "camelCase")]
pub struct DesktopSettings {
    pub shortcut: String,
    pub active: bool,
    pub shortcut_available: bool,
    pub startup: Startup,
    pub cancelled: bool,
}
#[derive(Debug, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct VersionedTasks {
    pub tasks: Vec<Task>,
    pub version: String,
}

/// Keep the original operation and any arguments that select a wire shape.
/// Identical-looking results (notably empty lists) are never guessed.
#[derive(Clone, Copy, Debug)]
pub struct Expected {
    pub action: Action,
    shape: Shape,
}
#[derive(Clone, Copy, Debug)]
enum Shape {
    Default,
    Team(&'static str),
    VersionedTasks,
    Snapshot(bool),
    Window(Option<&'static str>),
    FileList(bool),
    Markdown(bool),
    Removal(bool),
}
impl Expected {
    pub fn for_command(command: &DeskCommand) -> Self {
        let shape = match command {
            DeskCommand::TeamCall { operation, .. } => Shape::Team(operation.name()),
            DeskCommand::State {
                page_size,
                cursor,
                known,
                view,
                ..
            } => {
                if let Some(scope) = view {
                    Shape::Window(
                        [
                            "overview",
                            "dashboard",
                            "dashboard_alerts",
                            "search",
                            "work",
                            "activity",
                            "memory",
                            "task",
                            "note",
                            "run",
                            "inbox",
                            "handoffs",
                            "skills",
                            "outbox",
                            "workflows",
                            "settings",
                            "roster",
                            "schedule_options",
                        ]
                        .into_iter()
                        .find(|k| k == scope),
                    )
                } else {
                    Shape::Snapshot(page_size.is_some() || cursor.is_some() || known.is_some())
                }
            }
            DeskCommand::GitDiff { list, .. } => Shape::FileList(list.as_deref() == Some("true")),
            DeskCommand::ExportMemory { format, .. } => {
                Shape::Markdown(format.as_deref() == Some("markdown"))
            }
            DeskCommand::Note { status, .. } => Shape::Removal(status == "deleted"),
            _ => Shape::Default,
        };
        Self {
            action: command.action(),
            shape,
        }
    }
    pub fn for_member(command: &DeskCommand) -> Self {
        if matches!(command, DeskCommand::Tasks{version:Some(v)} if v=="true") {
            Self {
                action: Action::Tasks,
                shape: Shape::VersionedTasks,
            }
        } else {
            Self::for_command(command)
        }
    }
    fn matches(self, reply: &Reply) -> bool {
        match (self.shape, reply) {
            (Shape::Snapshot(paged), Reply::State(v)) => {
                paged == v.page.is_some() && v.window.is_none()
            }
            (Shape::Window(scope), Reply::State(v)) => {
                v.page.is_none()
                    && v.window.as_ref().is_some_and(|meta| {
                        Some(meta.scope.as_str()) == scope
                            && !meta.token.is_empty()
                            && meta.offset <= meta.total
                            && (matches!(meta.scope.as_str(), "dashboard" | "dashboard_alerts")
                                == meta.unread.is_some())
                            && meta.unread_ids.as_ref().is_none_or(|ids| {
                                meta.scope == "dashboard_alerts"
                                    && !meta.unchanged
                                    && Some(ids.len()) == meta.unread.map(|n| n as usize)
                            })
                            && (!meta.unchanged
                                || matches!(
                                    meta.scope.as_str(),
                                    "overview" | "dashboard" | "dashboard_alerts"
                                ))
                    })
            }
            (Shape::FileList(list), Reply::GitDiff(v)) => {
                list == matches!(**v, GitDiffResult::Changes(_))
            }
            (Shape::Markdown(md), Reply::ExportMemory(v)) => {
                md == matches!(**v, MemoryExport::Markdown(_))
            }
            (Shape::Removal(deleted), Reply::Note(v)) => {
                deleted == matches!(**v, NoteResult::Removed(_))
            }
            _ => true,
        }
    }
}

macro_rules! replies {
    ($($tag:ident => $payload:ty,)*) => {
        #[derive(Debug,Serialize)]
        #[serde(untagged)]
        pub enum Reply {
            VersionedTasks(Box<VersionedTasks>),
            TeamCall(Box<TeamResult>),
            $($tag(Box<$payload>),)*
        }
        impl Reply {
            pub fn action(&self) -> Action {
                match self {
                    Self::VersionedTasks(_) => Action::Tasks,
                    Self::TeamCall(_) => Action::TeamCall,
                    $(Self::$tag(_) => Action::$tag,)*
                }
            }
        }
        impl Expected {
            pub fn decode(self, value:Value)->Result<Reply,Fault>{
                let result = match self.action {
                    Action::Tasks if matches!(self.shape,Shape::VersionedTasks) => serde_json::from_value(value).map(Reply::VersionedTasks),
                    Action::TeamCall => TeamResult::decode(match self.shape {Shape::Team(op)=>op,_=>return Err(Fault::new(FaultCode::InvalidResponse))},value).map(Box::new).map(Reply::TeamCall),
                    $(Action::$tag=>serde_json::from_value(value).map(Reply::$tag),)*
                };
                let reply=result.map_err(|_| Fault::new(FaultCode::InvalidResponse))?;
                if !self.matches(&reply) {return Err(Fault::new(FaultCode::InvalidResponse));}
                Ok(reply)
            }
        }
        fn response_map()->String {
            let mut s=String::from("export type Responses = {\n  \"team-call\": TeamResult;\n");
            $(s.push_str(&format!("  \"{}\": {};\n",Action::$tag.name(),<$payload as TS>::name()));)*
            s.push_str("};\nexport type Success = { [A in keyof Responses]: { version: 1; correlation: string; action: A; result: Responses[A] } }[keyof Responses];\n");
            s
        }
    };
}

replies! {
    Doctor => Doctor,
    Workspaces => Vec<String>,
    Catalog => Vec<RuntimeEntry>,
    State => Snapshot,
    Brief => Brief,
    Backup => Backup,
    Restore => Ack,
    WorkerStart => Ack,
    WorkerStatus => WorkerStatus,
    WorkerStop => Ack,
    Next => Vec<Start>,
    SchedulePreview => Vec<ScheduleSlot>,
    Agent => Ack,
    Task => Ack,
    Release => Ack,
    Handoff => Ack,
    HandoffsList => HandoffQueue,
    BrowserEngine => BrowserEngineView,
    BrowserProfiles => BrowserBoard,
    BrowserProfile => BrowserProfileView,
    BrowserProfileRemove => Ack,
    BrowserOpen => BrowserProfileView,
    BrowserStatus => BrowserProfileView,
    BrowserNavigate => BrowserProfileView,
    BrowserVerify => BrowserProfileView,
    BrowserControl => BrowserProfileView,
    BrowserStop => BrowserProfileView,
    BrowserClear => BrowserProfileView,
    BrowserGrant => Ack,
    BrowserRevoke => BrowserProfileView,
    BrowserFrame => BrowserFrameView,
    BrowserInput => Ack,
    HandoffsCreate => HandoffCard,
    HandoffsUpdate => HandoffCard,
    HandoffsOpen => Ack,
    HandoffsReport => HandoffCard,
    Ack => Ack,
    PauseAll => Ack,
    Resume => Ack,
    Emergency => Ack,
    Budget => Ack,
    Preview => Preview,
    Start => Receipt,
    Schedule => Ack,
    Unschedule => Ack,
    Cancel => Ack,
    Edit => Ack,
    DraftHistory => DraftHistory,
    Result => Ack,
    Receipt => Ack,
    Quit => (),
    DesktopSettings => DesktopSettings,
    DesktopShortcut => DesktopSettings,
    DesktopStartup => DesktopSettings,
    Init => Ack,
    ExportTemplate => String,
    TemplatePreview => Template,
    FlowCreate => FlowCreated,
    FlowAdvance => FlowChanged,
    FlowCancel => FlowChanged,
    PostList => Vec<TeamPost>,
    PostCreate => Receipt,
    PostConfirm => PostChanged,
    PostEdit => PostChanged,
    PostDecide => PostChanged,
    PostReceipt => PostChanged,
    PostMetrics => PostChanged,
    PostReport => PilotReport,
    Grant => Ack,
    Revoke => Ack,
    Tasks => Vec<Task>,
    Reviews => Vec<Run>,
    Claim => Ack,
    Complete => Ack,
    Decide => Ack,
    Skill => Ack,
    VerifyPublisher => PublisherProof,
    PublisherKeys => PublisherKeys,
    TrustPublisher => Ack,
    RevokePublisher => Ack,
    Discover => Vec<SkillDiscovery>,
    ArchiveSkill => FileExport,
    ExportSkill => SkillExport,
    SkillTest => SkillTestReport,
    EvaluateSkill => Ack,
    ReviewSkill => Ack,
    RestoreSkill => Ack,
    Note => NoteResult,
    NoteHistory => Vec<Note>,
    NoteSummary => NoteSummary,
    NotePropose => NoteUpdated,
    NotePin => NotePinned,
    NoteRemove => NoteRemoved,
    ExportMemory => MemoryExport,
    MemoryFile => FileExport,
    HandbookShow => HandbookView,
    HandbookSet => HandbookView,
    HandbookRepository => HandbookView,
    Inspect => GitInspection,
    GitPlan => GitTicket,
    GitCheckout => GitTicket,
    GitStage => GitPatch,
    GitDiff => GitDiffResult,
    GitCommit => GitTicket,
    GitReconcile => GitTicket,
    GitHandoff => Option<GitHandoff>,
    SpendEntry => SpendEntry,
    SpendView => SpendView,
    UsageReport => UsageReport,
    Objectives => ObjectiveBoard,
    HarnessStatus => HarnessView,
    HarnessPolicy => Vec<HarnessGrantView>,
    HarnessCapabilities => Vec<HarnessGrantView>,
    HarnessGrant => Ack,
    HarnessLearn => Ack,
    HarnessRevoke => Ack,
    ExecutionList => Vec<ExecutionRecord>,
    ExecutionInspect => ExecutionRecord,
    ExecutionRecover => ExecutionRecord,
    ExperimentList => Vec<ExecutionRecord>,
    ExperimentResults => ExecutionRecord,
    ObjectiveRun => Ack,
    ObjectiveWatch => ObjectiveView,
    AutonomyStatus => Vec<Autonomy>,
    AutonomyEnable => Ack,
    AutonomyCodex => Ack,
    AutonomyDisable => Ack,
    MessageList => Vec<AgentMessage>,
    MessageSend => Receipt,
    ObjectivePreview => ObjectiveView,
    ObjectiveLaunch => Ack,
    ObjectiveUpdate => Ack,
    SpendPreview => BillingReview,
    SpendReconcile => BillingReview,
    SpendConfig => SpendView,
    SpendReserve => SpendEntry,
    SpendSettle => SpendEntry,
    SpendRelease => SpendEntry,
    History => Vec<ActivityRow>,
    ActivitySettings => ActivitySettings,
    ActivityConfig => ActivitySettings,
    ActivityClear => ActivitySettings,
    ActivityExport => Backup,
    ActivityRecover => ActivitySettings,
    CodexStatus => CodexStatus,
    CodexLogin => Ack,
    CodexLogout => Ack,
    CodexConnect => Ack,
    ClaudeLaunch => Ack,
    Connect => Ack,
    Disconnect => Ack,
    ProviderModels => ProviderModels,
    IdentifyCli => CliIdentity,
    SupervisedPreview => SupervisedPreview,
    Supervise => SupervisedRun,
    LocalSlotPreview => LocalSlotPreview,
    LocalSlotGrant => SlotUpdated,
    LocalSlotRevoke => SlotUpdated,
    McpProfile => McpProfile,
    McpPreview => McpPreview,
    McpEcho => McpOutcome,
    Permission => Ack,
    ApprovalMode => Ack,
}

pub(super) fn declarations() -> String {
    [
        PublisherProof::decl(),
        PublisherKeys::decl(),
        BillingMatch::decl(),
        BillingReview::decl(),
        ObjectiveBoard::decl(),
        Autonomy::decl(),
        AgentMessage::decl(),
        HarnessGrantView::decl(),
        BrowserEngineView::decl(),
        BrowserEvent::decl(),
        BrowserLive::decl(),
        BrowserProfileView::decl(),
        BrowserBoard::decl(),
        BrowserFrameView::decl(),
        ExecutionRecord::decl(),
        HarnessView::decl(),
        ObjectiveActivity::decl(),
        ObjectiveView::decl(),
        ObjectiveStep::decl(),
        Observation::decl(),
        DraftHistory::decl(),
        HandoffCard::decl(),
        HandoffQueue::decl(),
        ManualPost::decl(),
        DraftDecision::decl(),
        DraftRevision::decl(),
        Ack::decl(),
        Receipt::decl(),
        Backup::decl(),
        OwnerAction::decl(),
        TeamStatus::decl(),
        Brief::decl(),
        Preview::decl(),
        WorkerStatus::decl(),
        CleanupReport::decl(),
        NativeCleanup::decl(),
        Doctor::decl(),
        Startup::decl(),
        DesktopSettings::decl(),
    ]
    .into_iter()
    .map(|s| format!("export {s}\n"))
    .collect::<String>()
        + &tools::declarations()
        + &snapshot::declarations()
        + &response_map()
}

#[derive(Debug, Serialize, Deserialize)]
#[serde(untagged, deny_unknown_fields)]
pub enum Tick {
    Idle(TickOutcome),
    Attempt { id: String, status: TickStatus },
}
#[derive(Debug, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum TickStatus {
    Manual,
    Succeeded,
    Failed,
    RetryWait,
}
#[derive(Debug, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum TickOutcome {
    Selection,
    Busy,
    Idle,
    Paused,
    Archived,
    Missed,
    Scheduled,
    Blocked,
    Failed,
    NeedsReconciliation,
    #[serde(rename = "local-slot-blocked")]
    LocalSlotBlocked,
}

/// Optional envelope for clients that need metadata in addition to the v1
/// payload. The CLI also uses it for local list and worker projections.
#[derive(Serialize)]
pub struct Success<T> {
    version: u8,
    action: &'static str,
    correlation: String,
    result: T,
}
impl<T> Success<T> {
    pub fn new(action: &'static str, result: T) -> Self {
        Self {
            version: 1,
            action,
            correlation: uuid::Uuid::new_v4().to_string(),
            result,
        }
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;
    #[test]
    fn disambiguate_replies_using_the_request() {
        let tasks = DeskCommand::Tasks {
            version: Some("true".into()),
        };
        let versioned = json!({"tasks":[],"version":"42"});
        let owner = Expected::for_command(&tasks);
        let member = Expected::for_member(&tasks);
        assert!(owner.decode(versioned.clone()).is_err());
        assert!(member.decode(json!([])).is_err());
        assert!(matches!(
            member.decode(versioned),
            Ok(Reply::VersionedTasks(_))
        ));
        assert!(matches!(owner.decode(json!([])), Ok(Reply::Tasks(_))));
        let health = Expected::for_command(&DeskCommand::TeamCall {
            device: "sample".into(),
            operation: team::TeamOperation::Health {},
        });
        assert!(health.decode(json!([])).is_err());
        let list = json!({"files":[],"unsupported":0});
        for enabled in [true, false] {
            let diff = Expected::for_command(&DeskCommand::GitDiff {
                task: "x".into(),
                list: Some(enabled.to_string()),
            });
            assert_eq!(diff.decode(list.clone()).is_ok(), enabled);
            let export = Expected::for_command(&DeskCommand::ExportMemory {
                scope: "shared".into(),
                format: enabled.then(|| "markdown".into()),
            });
            assert_eq!(export.decode(json!("text")).is_ok(), enabled);
            assert_eq!(export.decode(json!([])).is_ok(), !enabled);
        }
    }
    #[test]
    fn acknowledgements_and_optional_fields_fail_closed() {
        let action = Expected::for_command(&DeskCommand::Resume {});
        for invalid in [
            json!({"ok":false}),
            json!({"ok":true,"secret":"x"}),
            json!(null),
            json!({"id":"receipt"}),
        ] {
            assert_eq!(
                action.decode(invalid).unwrap_err().code,
                FaultCode::InvalidResponse
            );
        }
        let status = Expected::for_command(&DeskCommand::WorkerStatus {});
        assert!(status.decode(json!({})).is_err());
        let reply = status.decode(json!({"worker":null})).unwrap();
        let body = serde_json::to_value(Success::new(reply.action().name(), reply)).unwrap();
        assert_eq!(body["version"], 1);
        assert_eq!(body["action"], "worker-status");
        assert_eq!(body["result"], json!({"worker":null}));
    }
}

#[derive(Debug, Deserialize, Serialize, TS)]
#[serde(deny_unknown_fields)]
pub struct PublisherProof {
    pub publisher: String,
    pub version: String,
    pub name: String,
    pub digest: String,
    pub key_fingerprint: String,
}

#[derive(Clone, Debug, Default, Deserialize, Serialize, TS)]
#[serde(deny_unknown_fields)]
pub struct PublisherKeys {
    pub revision: u32,
    pub trusted: BTreeMap<String, String>,
    pub revoked: Vec<String>,
}
