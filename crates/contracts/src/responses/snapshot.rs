//! Success payloads returned from workspace queries and the team protocol.
use super::*;
#[derive(Debug, Serialize, Deserialize, TS)]
#[serde(deny_unknown_fields)]
pub struct UsageRow {
    pub label: String,
    pub requests: u32,
    pub incomplete: u32,
    pub input: String,
    pub output: String,
    pub cache_write: String,
    pub cache_read: String,
    pub tokens: String,
    pub priced: u32,
    pub estimated_usd: Option<String>,
}
#[derive(Debug, Serialize, Deserialize, TS)]
#[serde(deny_unknown_fields)]
pub struct UsageReport {
    pub total: UsageRow,
    pub rows: Vec<UsageRow>,
    pub omitted: u32,
}

#[derive(Debug, Serialize, Deserialize, TS)]
#[serde(deny_unknown_fields)]
pub struct SnapshotPage {
    pub token: String,
    pub unchanged: bool,
    pub workspace: String,
    pub version: String,
    pub index: u32,
    pub size: u32,
    pub count: u32,
    #[serde(deserialize_with = "Option::deserialize")]
    pub next: Option<String>,
}

#[derive(Debug, Serialize, Deserialize, TS)]
#[serde(deny_unknown_fields)]
pub struct WorkspaceWindow {
    #[ts(optional)]
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub more: Option<String>,
    pub token: String,
    pub scope: String,
    pub offset: u32,
    pub total: u32,
    pub open_tasks: u32,
    #[ts(optional)]
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub unread: Option<u32>,
    #[ts(optional)]
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub unread_ids: Option<Vec<String>>,
    pub unchanged: bool,
    pub blocked: Vec<String>,
    pub failures: Vec<String>,
}
#[derive(Debug, Serialize, Deserialize, TS)]
#[serde(deny_unknown_fields)]
pub struct Snapshot {
    #[ts(optional)]
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub window: Option<WorkspaceWindow>,
    #[ts(optional)]
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub page: Option<SnapshotPage>,
    pub agents: Vec<Agent>,
    pub tasks: Vec<Task>,
    pub skills: Vec<Skill>,
    pub notes: Vec<Note>,
    pub schedules: Vec<Schedule>,
    pub runs: Vec<Run>,
    pub messages: Vec<Message>,
    pub events: Vec<ActivityRow>,
    pub paused: bool,
    pub limit: u32,
    pub used: u32,
    pub grants: BTreeMap<String, String>,
    pub review_dates: BTreeMap<String, String>,
    pub retention: BTreeMap<String, Retention>,
    pub note_versions: BTreeMap<String, u32>,
    pub engineering: Engineering,
    #[serde(rename = "toolReceipts")]
    #[ts(rename = "toolReceipts")]
    pub tool_receipts: BTreeMap<String, ToolReceipt>,
    #[serde(rename = "localGrants")]
    #[ts(rename = "localGrants")]
    pub local_grants: BTreeMap<String, LocalGrant>,
    pub connections: BTreeMap<String, Connection>,
    pub transmissions: BTreeMap<String, Transmission>,
    #[serde(rename = "reviewedSkills")]
    #[ts(rename = "reviewedSkills")]
    pub reviewed_skills: BTreeMap<String, Vec<String>>,
    #[serde(rename = "snapshotPins")]
    #[ts(rename = "snapshotPins")]
    pub snapshot_pins: BTreeMap<String, String>,
    #[serde(rename = "skillChecks")]
    #[ts(rename = "skillChecks")]
    pub skill_checks: Vec<SkillCheck>,
    #[serde(rename = "skillBindings")]
    #[ts(rename = "skillBindings")]
    pub skill_bindings: BTreeMap<String, String>,
    pub manifests: BTreeMap<String, SkillManifest>,
    pub policy: Policy,
    pub attempts: Vec<Attempt>,
    pub board: Board,
    pub spend: SpendView,
}

#[derive(Debug, Serialize, Deserialize, TS)]
#[serde(deny_unknown_fields)]
pub struct ToolReceipt {
    #[ts(type = "number")]
    pub at: i64,
    pub name: String,
    pub tool: String,
    pub task: String,
    pub agent: String,
    pub fingerprint: String,
    pub outcome: String,
}

#[derive(Debug, Serialize, Deserialize, TS)]
#[serde(deny_unknown_fields)]
pub struct LocalGrant {
    pub agent: String,
    pub model: String,
    #[ts(type = "number")]
    pub due: i64,
}

#[derive(Debug, Serialize, Deserialize, TS)]
#[serde(deny_unknown_fields)]
pub struct Connection {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub path: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub effort: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub auth: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub sha256: Option<String>,
    pub provider: String,
    pub model: String,
    pub revision: String,
}

#[derive(Debug, Serialize, Deserialize, TS)]
#[serde(deny_unknown_fields)]
pub struct Transmission {
    pub scheduled: bool,
    pub fingerprint: String,
    pub provider: String,
    pub model: String,
    pub destination: String,
    #[ts(type = "number")]
    pub at: i64,
    pub outcome: String,
    #[serde(
        default,
        skip_serializing_if = "Option::is_none",
        deserialize_with = "received_bytes"
    )]
    #[ts(optional)]
    pub received_bytes: Option<u32>,
    // Set when the approval mode sent the request without a separate click.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub approval: Option<ApprovalMode>,
}
// Omitted before a response arrives. Explicit null is not a byte count.
fn received_bytes<'de, D: serde::Deserializer<'de>>(d: D) -> Result<Option<u32>, D::Error> {
    u32::deserialize(d).map(Some)
}

#[derive(Debug, Serialize, Deserialize, TS)]
#[serde(deny_unknown_fields)]
pub struct SkillEvaluation {
    pub output: String,
    pub reason: String,
    pub passed: bool,
    pub fingerprint: String,
}

#[derive(Debug, Serialize, Deserialize, TS)]
#[serde(deny_unknown_fields)]
pub struct SkillCheck {
    pub id: String,
    pub digest: String,
    pub run: String,
    pub base: String,
    pub input: String,
    pub expected: String,
    pub passed: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub outcome: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub evaluation: Option<SkillEvaluation>,
}

#[derive(Debug, Serialize, Deserialize, TS)]
#[serde(deny_unknown_fields)]
pub struct Policy {
    pub restrictions: Vec<Restriction>,
    pub version: u32,
    pub capabilities: Vec<PermissionCapability>,
    pub mode: ApprovalMode,
}

/// How much of a run proceeds without a click, ordered from strict to relaxed.
/// No mode covers publication, external writes or trust decisions.
#[derive(
    Clone, Copy, Debug, Default, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize, TS,
)]
#[serde(rename_all = "snake_case")]
#[ts(rename_all = "snake_case")]
pub enum ApprovalMode {
    #[default]
    Manual,
    Plan,
    Auto,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(deny_unknown_fields)]
pub struct Restriction {
    pub scope: PermissionScope,
    pub id: String,
    pub capability: PermissionCapability,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "snake_case")]
#[ts(rename_all = "snake_case")]
pub enum PermissionScope {
    Workspace,
    Agent,
    Task,
    Skill,
}

#[derive(Debug, Serialize, Deserialize, TS)]
#[serde(deny_unknown_fields)]
pub struct Attempt {
    pub run: String,
    pub number: u32,
    #[ts(type = "number")]
    pub started: i64,
    #[serde(deserialize_with = "Option::deserialize")]
    #[ts(type = "number | null")]
    pub ended: Option<i64>,
    pub outcome: AttemptOutcome,
    pub runtime: String,
    pub skill_digest: String,
    #[serde(
        serialize_with = "serialize_tokens",
        deserialize_with = "deserialize_tokens"
    )]
    #[ts(type = "number | string | null")]
    pub tokens: Option<u64>,
    #[serde(
        default,
        skip_serializing_if = "Option::is_none",
        serialize_with = "serialize_tokens",
        deserialize_with = "deserialize_tokens"
    )]
    #[ts(optional, type = "number | string")]
    pub input_tokens: Option<u64>,
    #[serde(
        default,
        skip_serializing_if = "Option::is_none",
        serialize_with = "serialize_tokens",
        deserialize_with = "deserialize_tokens"
    )]
    #[ts(optional, type = "number | string")]
    pub output_tokens: Option<u64>,
    #[serde(
        default,
        skip_serializing_if = "Option::is_none",
        serialize_with = "serialize_tokens",
        deserialize_with = "deserialize_tokens"
    )]
    #[ts(optional, type = "number | string")]
    pub cache_write: Option<u64>,
    #[serde(
        default,
        skip_serializing_if = "Option::is_none",
        serialize_with = "serialize_tokens",
        deserialize_with = "deserialize_tokens"
    )]
    #[ts(optional, type = "number | string")]
    pub cache_read: Option<u64>,
    #[serde(deserialize_with = "Option::deserialize")]
    pub cost: Option<String>,
}

const MAX_SAFE_INTEGER: u64 = (1 << 53) - 1;

// Keep native counters numeric in storage. The UI can display a large
// counter verbatim without first losing precision to a JS number.
fn serialize_tokens<S: serde::Serializer>(
    count: &Option<u64>,
    serializer: S,
) -> Result<S::Ok, S::Error> {
    match count {
        Some(n) if *n > MAX_SAFE_INTEGER => serializer.serialize_str(&n.to_string()),
        other => other.serialize(serializer),
    }
}

fn deserialize_tokens<'de, D: serde::Deserializer<'de>>(d: D) -> Result<Option<u64>, D::Error> {
    #[derive(Deserialize)]
    #[serde(untagged)]
    enum Count {
        Native(u64),
        Decimal(String),
    }
    match Option::<Count>::deserialize(d)? {
        None => Ok(None),
        Some(Count::Native(n)) => Ok(Some(n)),
        Some(Count::Decimal(s)) => s
            .parse::<u64>()
            .ok()
            .filter(|n| *n > MAX_SAFE_INTEGER && n.to_string() == s)
            .map(Some)
            .ok_or_else(|| serde::de::Error::custom("invalid decimal token count")),
    }
}

#[derive(Debug, Serialize, Deserialize, TS)]
#[serde(rename_all = "snake_case")]
#[ts(rename_all = "snake_case")]
pub enum AttemptOutcome {
    Running,
    Failed,
    Succeeded,
    Handoff,
    Interrupted,
    Cancelled,
}

#[derive(Debug, Serialize, Deserialize, TS)]
#[serde(deny_unknown_fields)]
pub struct ActivityRow {
    #[ts(type = "number")]
    pub at: i64,
    pub action: String,
    pub actor: String,
    pub id: String,
    pub version: String,
}

#[derive(Debug, Serialize, Deserialize, TS)]
#[serde(deny_unknown_fields)]
pub struct ActivitySettings {
    pub days: u32,
    pub entries: u32,
    pub cleared_through: String,
    pub version: String,
}

#[derive(Debug, Serialize, Deserialize, TS)]
#[serde(deny_unknown_fields)]
pub struct Template {
    pub agents: Vec<Agent>,
    pub schedules: Vec<Schedule>,
    pub skills: Vec<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub workflows: Option<Vec<Flow>>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub restrictions: Option<Vec<Restriction>>,
}

#[derive(Debug, Serialize, Deserialize, TS)]
#[serde(deny_unknown_fields)]
pub struct Start {
    #[ts(type = "number")]
    pub utc: i64,
    pub local: String,
    pub brief: bool,
}

#[derive(Debug, Serialize, Deserialize, TS)]
#[serde(deny_unknown_fields)]
pub struct ScheduleSlot {
    #[ts(type = "number")]
    pub utc: i64,
    pub local: String,
    pub brief: bool,
    pub agent: String,
    pub enabled: bool,
}

#[derive(Debug, Serialize, Deserialize, TS)]
#[serde(deny_unknown_fields)]
pub struct Board {
    pub workspace: String,
    pub flows: Vec<Flow>,
    pub posts: Vec<Post>,
}

#[derive(Debug, Serialize, Deserialize, TS)]
#[serde(deny_unknown_fields)]
pub struct Flow {
    pub id: String,
    pub name: String,
    pub steps: Vec<Step>,
    pub status: FlowStatus,
    pub revision: u32,
    pub blocked: String,
}

#[derive(Debug, Serialize, Deserialize, TS)]
#[serde(rename_all = "snake_case")]
#[ts(rename_all = "snake_case")]
pub enum FlowStatus {
    Draft,
    Active,
    Completed,
    Cancelled,
    Rejected,
}

#[derive(Debug, Serialize, Deserialize, TS)]
#[serde(deny_unknown_fields)]
pub struct Step {
    pub id: String,
    pub title: String,
    pub actor: String,
    pub after: Vec<String>,
    pub gate: bool,
    pub when: StepWhen,
    pub automation: StepAutomation,
    pub task: String,
    pub run: String,
    pub status: StepStatus,
    pub evidence: String,
    pub failures: Vec<String>,
    #[ts(type = "number")]
    pub updated: i64,
    pub source_digest: String,
    pub recorded_by: String,
}

#[derive(Debug, Serialize, Deserialize, TS)]
#[serde(rename_all = "snake_case")]
#[ts(rename_all = "snake_case")]
pub enum StepWhen {
    Success,
    Rejected,
    Always,
}

#[derive(Debug, Serialize, Deserialize, TS)]
#[serde(rename_all = "snake_case")]
#[ts(rename_all = "snake_case")]
pub enum StepAutomation {
    Manual,
    TaskDone,
    ApprovedRun,
    Collect,
}

#[derive(Debug, Serialize, Deserialize, TS)]
#[serde(rename_all = "snake_case")]
#[ts(rename_all = "snake_case")]
pub enum StepStatus {
    Ready,
    Waiting,
    Done,
    Rejected,
    Skipped,
}

#[derive(Debug, Serialize, Deserialize, TS)]
#[serde(deny_unknown_fields)]
pub struct FlowCreated {
    pub id: String,
    pub revision: u32,
}

#[derive(Debug, Serialize, Deserialize, TS)]
#[serde(deny_unknown_fields)]
pub struct FlowChanged {
    pub id: String,
    pub revision: u32,
    pub status: FlowStatus,
}

#[derive(Debug, Serialize, Deserialize, TS)]
#[serde(deny_unknown_fields)]
pub struct Post {
    pub id: String,
    pub title: String,
    pub copy: String,
    pub destination: String,
    pub evidence: String,
    pub live: String,
    pub receipt: String,
    pub status: PostStatus,
    pub fingerprint: String,
    pub revision: u32,
    #[ts(type = "number")]
    pub expires: i64,
    #[serde(deserialize_with = "Option::deserialize")]
    pub qualified: Option<u32>,
    #[serde(deserialize_with = "Option::deserialize")]
    pub prepared_minutes: Option<u32>,
    #[serde(deserialize_with = "Option::deserialize")]
    pub review_minutes: Option<u32>,
    #[serde(deserialize_with = "Option::deserialize")]
    pub corrections: Option<u32>,
    #[serde(deserialize_with = "Option::deserialize")]
    #[ts(type = "number | null")]
    pub submitted: Option<i64>,
    #[serde(deserialize_with = "Option::deserialize")]
    #[ts(type = "number | null")]
    pub decided: Option<i64>,
    #[serde(deserialize_with = "Option::deserialize")]
    #[ts(type = "number | null")]
    pub delivered: Option<i64>,
    pub measurements: Vec<MeasurementChange>,
    pub history: Vec<PostDecision>,
    pub revisions: Vec<CopyRevision>,
    #[serde(deserialize_with = "Option::deserialize")]
    pub team: Option<ReleaseRecord>,
}

#[derive(Debug, Serialize, Deserialize, TS)]
#[serde(rename_all = "snake_case")]
#[ts(rename_all = "snake_case")]
pub enum PostStatus {
    Draft,
    Pending,
    Approved,
    Rejected,
    Changes,
    Delivered,
}

#[derive(Debug, Serialize, Deserialize, TS)]
#[serde(deny_unknown_fields)]
pub struct PostDecision {
    pub actor: String,
    #[ts(type = "number")]
    pub at: i64,
    pub revision: u32,
    pub fingerprint: String,
    pub status: PostStatus,
}

#[derive(Debug, Serialize, Deserialize, TS)]
#[serde(deny_unknown_fields)]
pub struct CopyRevision {
    pub revision: u32,
    pub copy: String,
    pub destination: String,
    pub live: String,
    #[ts(type = "number")]
    pub expires: i64,
    pub fingerprint: String,
    #[serde(deserialize_with = "Option::deserialize")]
    pub team: Option<ReleaseRecord>,
}

#[derive(Debug, Serialize, Deserialize, TS)]
#[serde(deny_unknown_fields)]
pub struct MeasurementChange {
    pub actor: String,
    #[ts(type = "number")]
    pub at: i64,
    pub previous: PostMeasurements,
}

#[derive(Debug, Serialize, Deserialize, TS)]
#[serde(deny_unknown_fields)]
pub struct PostMeasurements {
    #[serde(deserialize_with = "Option::deserialize")]
    pub qualified: Option<u32>,
    #[serde(deserialize_with = "Option::deserialize")]
    pub prepared_minutes: Option<u32>,
    #[serde(deserialize_with = "Option::deserialize")]
    pub review_minutes: Option<u32>,
    #[serde(deserialize_with = "Option::deserialize")]
    pub corrections: Option<u32>,
}

#[derive(Debug, Serialize, Deserialize, TS)]
#[serde(deny_unknown_fields)]
pub struct ReleaseRecord {
    pub submitted_by: String,
    #[ts(type = "number")]
    pub submitted_at: i64,
    pub confirmed_by: String,
    #[serde(deserialize_with = "Option::deserialize")]
    #[ts(type = "number | null")]
    pub confirmed_at: Option<i64>,
    pub edited_by: String,
    pub recorded_by: String,
    pub withdrawn: bool,
}

#[derive(Debug, Serialize, Deserialize, TS)]
#[serde(deny_unknown_fields)]
pub struct PostChanged {
    pub id: String,
    pub status: PostStatus,
    pub revision: u32,
    pub fingerprint: String,
}

#[derive(Debug, Serialize, Deserialize, TS)]
#[serde(deny_unknown_fields)]
pub struct PilotReport {
    pub previous: PilotWindow,
    pub current: PilotWindow,
    pub delta: PilotDelta,
    pub mean_delta: PilotMean,
}

#[derive(Debug, Serialize, Deserialize, TS)]
#[serde(deny_unknown_fields)]
pub struct PilotWindow {
    #[ts(type = "number")]
    pub from_exclusive: i64,
    #[ts(type = "number")]
    pub through: i64,
    pub deliveries: u32,
    pub ids: Vec<String>,
    pub coverage: PilotCoverage,
    pub mean: PilotMean,
    #[serde(deserialize_with = "Option::deserialize")]
    #[ts(type = "number | null")]
    pub qualified: Option<u64>,
    #[serde(deserialize_with = "Option::deserialize")]
    #[ts(type = "number | null")]
    pub prepared_minutes: Option<u64>,
    #[serde(deserialize_with = "Option::deserialize")]
    #[ts(type = "number | null")]
    pub review_minutes: Option<u64>,
    #[serde(deserialize_with = "Option::deserialize")]
    #[ts(type = "number | null")]
    pub corrections: Option<u64>,
    #[serde(deserialize_with = "Option::deserialize")]
    #[ts(type = "number | null")]
    pub approval_seconds: Option<u64>,
}

#[derive(Debug, Serialize, Deserialize, TS)]
#[serde(deny_unknown_fields)]
pub struct PilotCoverage {
    pub qualified: u32,
    pub prepared_minutes: u32,
    pub review_minutes: u32,
    pub corrections: u32,
    pub approval_seconds: u32,
}

#[derive(Debug, Serialize, Deserialize, TS)]
#[serde(deny_unknown_fields)]
pub struct PilotDelta {
    #[serde(deserialize_with = "Option::deserialize")]
    #[ts(type = "number | null")]
    pub qualified: Option<i64>,
    #[serde(deserialize_with = "Option::deserialize")]
    #[ts(type = "number | null")]
    pub prepared_minutes: Option<i64>,
    #[serde(deserialize_with = "Option::deserialize")]
    #[ts(type = "number | null")]
    pub review_minutes: Option<i64>,
    #[serde(deserialize_with = "Option::deserialize")]
    #[ts(type = "number | null")]
    pub corrections: Option<i64>,
    #[serde(deserialize_with = "Option::deserialize")]
    #[ts(type = "number | null")]
    pub approval_seconds: Option<i64>,
}

#[derive(Debug, Serialize, Deserialize, TS)]
#[serde(deny_unknown_fields)]
pub struct PilotMean {
    #[serde(deserialize_with = "Option::deserialize")]
    pub qualified: Option<f64>,
    #[serde(deserialize_with = "Option::deserialize")]
    pub prepared_minutes: Option<f64>,
    #[serde(deserialize_with = "Option::deserialize")]
    pub review_minutes: Option<f64>,
    #[serde(deserialize_with = "Option::deserialize")]
    pub corrections: Option<f64>,
    #[serde(deserialize_with = "Option::deserialize")]
    pub approval_seconds: Option<f64>,
}

#[derive(Debug, Serialize, Deserialize, TS)]
#[serde(deny_unknown_fields)]
pub struct SpendEntry {
    pub run: String,
    pub agent: String,
    pub month: String,
    pub status: ChargeStatus,
    pub currency: String,
    pub bound: String,
    #[serde(deserialize_with = "Option::deserialize")]
    pub actual: Option<String>,
    pub exceeded_bound: bool,
}

#[derive(Debug, Serialize, Deserialize, TS)]
#[serde(rename_all = "snake_case")]
#[ts(rename_all = "snake_case")]
pub enum ChargeStatus {
    Reserved,
    Unknown,
    Settled,
    Released,
}

#[derive(Debug, Serialize, Deserialize, TS)]
#[serde(deny_unknown_fields)]
pub struct SpendTotals {
    pub monthly: String,
    pub per_run: String,
    pub alert_percent: u8,
    pub alert: bool,
    pub known: String,
    #[serde(deserialize_with = "Option::deserialize")]
    pub spent: Option<String>,
    pub unknown: String,
    pub held: String,
    pub remaining: String,
    pub exceeded_bound: bool,
    pub paused: bool,
}

#[derive(Debug, Serialize, Deserialize, TS)]
#[serde(deny_unknown_fields)]
pub struct SpendRole {
    pub monthly: String,
    pub per_run: String,
    pub alert_percent: u8,
    pub alert: bool,
    pub known: String,
    #[serde(deserialize_with = "Option::deserialize")]
    pub spent: Option<String>,
    pub unknown: String,
    pub held: String,
    pub remaining: String,
    pub exceeded_bound: bool,
    pub paused: bool,
    pub effective_remaining: String,
    pub effective_per_run: String,
}

#[derive(Debug, Serialize, Deserialize, TS)]
#[serde(deny_unknown_fields)]
pub struct TeamHealth {
    #[ts(type = "1")]
    #[serde(deserialize_with = "version_one")]
    pub version: u8,
    pub transport: TeamTransport,
    pub capabilities: Vec<String>,
}
fn version_one<'de, D: serde::Deserializer<'de>>(d: D) -> Result<u8, D::Error> {
    match u8::deserialize(d)? {
        1 => Ok(1),
        _ => Err(serde::de::Error::custom("expected team protocol v1")),
    }
}

#[derive(Debug, Serialize, Deserialize, TS)]
#[serde(rename_all = "snake_case")]
#[ts(rename_all = "snake_case")]
pub enum TeamTransport {
    Loopback,
}

#[derive(Debug, Serialize, Deserialize, TS)]
#[serde(deny_unknown_fields)]
pub struct TeamLease {
    pub lease: String,
    #[serde(deserialize_with = "lease_ttl")]
    pub expires_in: u8,
}
fn lease_ttl<'de, D: serde::Deserializer<'de>>(d: D) -> Result<u8, D::Error> {
    match u8::deserialize(d)? {
        n @ 1..=90 => Ok(n),
        _ => Err(serde::de::Error::custom("invalid lease duration")),
    }
}

#[derive(Debug, Serialize, Deserialize, TS)]
#[serde(deny_unknown_fields)]
pub struct TeamRelinquished {
    #[ts(type = "true")]
    #[serde(deserialize_with = "is_true")]
    pub revoked: bool,
}

#[derive(Debug, Serialize, Deserialize, TS)]
#[serde(deny_unknown_fields)]
pub struct TeamReview {
    pub id: String,
    pub agent: String,
    pub task: String,
    pub text: String,
    pub destination: String,
    pub fingerprint: String,
    #[ts(type = "number")]
    pub expires: i64,
    pub runtime: String,
}

#[derive(Debug, Serialize, Deserialize, TS)]
#[serde(deny_unknown_fields)]
pub struct TeamPost {
    pub id: String,
    pub title: String,
    pub copy: String,
    pub destination: String,
    pub evidence: String,
    pub live: String,
    pub revision: u32,
    pub status: PostStatus,
    pub fingerprint: String,
    #[ts(type = "number")]
    pub expires: i64,
    pub team: ReleaseRecord,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
pub enum PermissionCapability {
    #[serde(rename = "Draft offline")]
    #[ts(rename = "Draft offline")]
    DraftOffline,
    #[serde(rename = "Manual handoff")]
    #[ts(rename = "Manual handoff")]
    ManualHandoff,
    #[serde(rename = "Scheduled runs")]
    #[ts(rename = "Scheduled runs")]
    ScheduledRuns,
    #[serde(rename = "Shared memory")]
    #[ts(rename = "Shared memory")]
    SharedMemory,
    #[serde(rename = "Role memory")]
    #[ts(rename = "Role memory")]
    RoleMemory,
    #[serde(rename = "Approve draft")]
    #[ts(rename = "Approve draft")]
    ApproveDraft,
    #[serde(rename = "Record delivery")]
    #[ts(rename = "Record delivery")]
    RecordDelivery,
    #[serde(rename = "Local Git")]
    #[ts(rename = "Local Git")]
    LocalGit,
    #[serde(rename = "Supervised drafting")]
    #[ts(rename = "Supervised drafting")]
    SupervisedDrafting,
    #[serde(rename = "MCP echo")]
    #[ts(rename = "MCP echo")]
    McpEcho,
}

// The workspace may be unconfigured or the clock outside of the supported range.
#[derive(Debug, Serialize, Deserialize, TS)]
#[serde(untagged, deny_unknown_fields)]
#[ts(untagged)]
pub enum SpendView {
    Configured {
        #[ts(type = "true")]
        #[serde(deserialize_with = "is_true")]
        configured: bool,
        month: String,
        currency: String,
        paused: bool,
        workspace: Box<SpendTotals>,
        roles: BTreeMap<String, SpendRole>,
    },
    Unconfigured {
        #[ts(type = "false")]
        #[serde(deserialize_with = "is_false")]
        configured: bool,
        month: String,
        #[ts(type = "true")]
        #[serde(deserialize_with = "is_true")]
        paused: bool,
    },
    ClockError {
        #[ts(type = "true")]
        #[serde(deserialize_with = "is_true")]
        paused: bool,
        error: String,
    },
}
fn is_true<'de, D: serde::Deserializer<'de>>(d: D) -> Result<bool, D::Error> {
    bool::deserialize(d)?
        .then_some(true)
        .ok_or_else(|| serde::de::Error::custom("expected true"))
}
fn is_false<'de, D: serde::Deserializer<'de>>(d: D) -> Result<bool, D::Error> {
    (!bool::deserialize(d)?)
        .then_some(false)
        .ok_or_else(|| serde::de::Error::custom("expected false"))
}

#[derive(Debug, Serialize, Deserialize, TS)]
#[serde(deny_unknown_fields)]
pub struct TeamResponses {
    pub health: TeamHealth,
    pub tasks: Vec<Task>,
    pub reviews: Vec<TeamReview>,
    pub claim: Ack,
    pub lease: TeamLease,
    pub complete: Ack,
    pub relinquish: TeamRelinquished,
    pub decide: Ack,
    pub post_list: Vec<TeamPost>,
    pub post_create: Receipt,
    pub post_confirm: PostChanged,
    pub post_edit: PostChanged,
    pub post_decide: PostChanged,
    pub post_receipt: PostChanged,
}

#[derive(Debug, Serialize, Deserialize, TS)]
#[serde(untagged)]
#[ts(untagged)]
pub enum TeamResult {
    Health(TeamHealth),
    Tasks(Vec<Task>),
    Reviews(Vec<TeamReview>),
    Acknowledged(Ack),
    Lease(TeamLease),
    Relinquish(TeamRelinquished),
    PostList(Vec<TeamPost>),
    Created(Receipt),
    Changed(PostChanged),
}
impl TeamResult {
    /// Resolve ambiguous wire values (including empty arrays) by the request.
    pub fn decode(operation: &str, value: serde_json::Value) -> Result<Self, serde_json::Error> {
        // Serde also accepts positional arrays for structs. The team wire
        // format only admits named objects, including inside list replies.
        let valid = match operation {
            "tasks" | "post_list" | "reviews" => value
                .as_array()
                .is_some_and(|rows| rows.iter().all(|v| v.is_object())),
            "claim" | "complete" | "decide" => value["ok"] == true,
            _ => value.is_object(),
        };
        if !valid {
            return Err(serde::de::Error::custom("invalid team result shape"));
        }
        match operation {
            "health" => serde_json::from_value(value).map(Self::Health),
            "tasks" => serde_json::from_value(value).map(Self::Tasks),
            "reviews" => serde_json::from_value(value).map(Self::Reviews),
            "claim" | "complete" | "decide" => {
                serde_json::from_value(value).map(Self::Acknowledged)
            }
            "lease" => serde_json::from_value(value).map(Self::Lease),
            "relinquish" => serde_json::from_value(value).map(Self::Relinquish),
            "post_list" => serde_json::from_value(value).map(Self::PostList),
            "post_create" => serde_json::from_value(value).map(Self::Created),
            "post_confirm" | "post_edit" | "post_decide" | "post_receipt" => {
                serde_json::from_value(value).map(Self::Changed)
            }
            _ => Err(serde::de::Error::custom("unknown team operation")),
        }
    }
}
pub(super) fn declarations() -> String {
    [
        format!("export {}\n", WorkspaceWindow::decl()),
        format!("export {}\n", SnapshotPage::decl()),
        format!("export {}\n", Snapshot::decl()),
        format!("export {}\n", ToolReceipt::decl()),
        format!("export {}\n", LocalGrant::decl()),
        format!("export {}\n", Connection::decl()),
        format!("export {}\n", Transmission::decl()),
        format!("export {}\n", SkillEvaluation::decl()),
        format!("export {}\n", SkillCheck::decl()),
        format!("export {}\n", Policy::decl()),
        format!("export {}\n", Restriction::decl()),
        format!("export {}\n", PermissionScope::decl()),
        format!("export {}\n", Attempt::decl()),
        format!("export {}\n", AttemptOutcome::decl()),
        format!("export {}\n", ActivityRow::decl()),
        format!("export {}\n", ActivitySettings::decl()),
        format!("export {}\n", Template::decl()),
        format!("export {}\n", Start::decl()),
        format!("export {}\n", ScheduleSlot::decl()),
        format!("export {}\n", Board::decl()),
        format!("export {}\n", Flow::decl()),
        format!("export {}\n", FlowStatus::decl()),
        format!("export {}\n", Step::decl()),
        format!("export {}\n", StepWhen::decl()),
        format!("export {}\n", StepAutomation::decl()),
        format!("export {}\n", StepStatus::decl()),
        format!("export {}\n", FlowCreated::decl()),
        format!("export {}\n", FlowChanged::decl()),
        format!("export {}\n", Post::decl()),
        format!("export {}\n", PostStatus::decl()),
        format!("export {}\n", PostDecision::decl()),
        format!("export {}\n", CopyRevision::decl()),
        format!("export {}\n", MeasurementChange::decl()),
        format!("export {}\n", PostMeasurements::decl()),
        format!("export {}\n", ReleaseRecord::decl()),
        format!("export {}\n", PostChanged::decl()),
        format!("export {}\n", PilotReport::decl()),
        format!("export {}\n", PilotWindow::decl()),
        format!("export {}\n", PilotCoverage::decl()),
        format!("export {}\n", PilotDelta::decl()),
        format!("export {}\n", PilotMean::decl()),
        format!("export {}\n", SpendEntry::decl()),
        format!("export {}\n", ChargeStatus::decl()),
        format!("export {}\n", SpendTotals::decl()),
        format!("export {}\n", SpendRole::decl()),
        format!("export {}\n", TeamHealth::decl()),
        format!("export {}\n", TeamTransport::decl()),
        format!("export {}\n", TeamLease::decl()),
        format!("export {}\n", TeamRelinquished::decl()),
        format!("export {}\n", TeamReview::decl()),
        format!("export {}\n", TeamPost::decl()),
        format!("export {}\n", PermissionCapability::decl()),
        format!("export {}\n", ApprovalMode::decl()),
        format!("export {}\n", SpendView::decl()),
        format!("export {}\n", UsageRow::decl()),
        format!("export {}\n", UsageReport::decl()),
        format!("export {}\n", TeamResponses::decl()),
        format!("export {}\n", TeamResult::decl()),
    ]
    .concat()
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn token_counts_cross_the_javascript_boundary_without_rounding() {
        let mut attempt = json!({"run":"r","number":1,"started":1,"ended":2,"outcome":"succeeded","runtime":"demo","skill_digest":"s","cost":null,"tokens":null});
        for (native, expected) in [
            (None, json!(null)),
            (Some(0), json!(0)),
            (Some(MAX_SAFE_INTEGER), json!(9007199254740991u64)),
            (Some(MAX_SAFE_INTEGER + 1), json!("9007199254740992")),
            (Some(u64::MAX), json!("18446744073709551615")),
        ] {
            attempt["tokens"] = json!(native);
            attempt["input_tokens"] = json!(native);
            attempt["output_tokens"] = json!(native);
            let decoded: Attempt = serde_json::from_value(attempt.clone()).unwrap();
            let wire = serde_json::to_value(decoded).unwrap();
            assert_eq!(wire["tokens"], expected);
            for name in ["input_tokens", "output_tokens"] {
                assert_eq!(wire[name], expected);
                assert_eq!(wire.get(name).is_some(), native.is_some());
            }
            assert_eq!(
                serde_json::from_value::<Attempt>(wire).unwrap().tokens,
                native
            );
        }
        for invalid in [
            json!(-1),
            json!(1.5),
            json!("1"),
            json!("09007199254740992"),
            json!("18446744073709551616"),
        ] {
            attempt["tokens"] = invalid;
            assert!(serde_json::from_value::<Attempt>(attempt.clone()).is_err());
        }
    }

    #[test]
    fn team_results_are_operation_scoped() {
        let changed = json!({"id":"post-1","revision":2,"status":"pending","fingerprint":"draft"});
        let ack = json!({"ok":true});
        for (op, value) in [
            (
                "health",
                json!({"version":1,"transport":"loopback","capabilities":["tasks"]}),
            ),
            ("tasks", json!([])),
            ("reviews", json!([])),
            ("claim", ack.clone()),
            (
                "lease",
                json!({"lease":"12345678-0000-4000-8000-0123456789ab","expires_in":90}),
            ),
            ("complete", ack.clone()),
            ("relinquish", json!({"revoked":true})),
            ("decide", ack),
            ("post_list", json!([])),
            ("post_create", json!({"id":"post-1"})),
            ("post_confirm", changed.clone()),
            ("post_edit", changed.clone()),
            ("post_decide", changed.clone()),
            ("post_receipt", changed),
        ] {
            let reply = TeamResult::decode(op, value.clone()).unwrap();
            assert_eq!(serde_json::to_value(reply).unwrap(), value, "{op}");
        }
        for (op, value) in [
            ("claim", json!({"ok":false})),
            ("complete", json!([true])),
            ("decide", json!({"ok":true,"actor":"owner"})),
            ("reviews", json!([Task::default()])),
            (
                "reviews",
                json!([["id", "agent", "task", "text", "dest", "key", 1, "demo"]]),
            ),
            ("post_list", json!([{"id":"post-1"}])),
            ("post_confirm", json!({"id":"post-1"})),
            ("lease", json!({"lease":"invalid","expires_in":91})),
            ("unexpected", json!([])),
        ] {
            assert!(TeamResult::decode(op, value).is_err(), "{op}");
        }
    }

    #[test]
    fn required_null_fields_and_unconfigured_budget_roundtrip() {
        let metrics =
            json!({"qualified":null,"prepared_minutes":null,"review_minutes":0,"corrections":1});
        let decoded: PostMeasurements = serde_json::from_value(metrics.clone()).unwrap();
        assert_eq!(serde_json::to_value(decoded).unwrap(), metrics);
        assert!(serde_json::from_value::<PostMeasurements>(json!({"qualified":null})).is_err());
        let budget = json!({"configured":false,"paused":true,"month":"2026-01"});
        let decoded: SpendView = serde_json::from_value(budget.clone()).unwrap();
        assert_eq!(serde_json::to_value(decoded).unwrap(), budget);
        assert!(
            serde_json::from_value::<SpendView>(
                json!({"configured":true,"paused":true,"month":"2026-01"})
            )
            .is_err()
        );
        assert!(!declarations().contains("bigint"));
    }
}
