//! Closed response shapes for local tools and provider operations.
use super::*;

// A ticket may omit its handoff. If the key exists, its value must be a
// journal. Other nullable fields require a key even when its value is null.
fn present<'de, T: Deserialize<'de>, D: serde::Deserializer<'de>>(
    d: D,
) -> Result<Option<T>, D::Error> {
    T::deserialize(d).map(Some)
}

#[derive(Debug, Serialize, Deserialize, TS)]
#[serde(deny_unknown_fields)]
pub struct SkillMetadata {
    pub name: String,
    pub description: String,
    #[serde(deserialize_with = "Option::deserialize")]
    pub tools: Option<String>,
    #[serde(deserialize_with = "Option::deserialize")]
    pub license: Option<String>,
    #[serde(deserialize_with = "Option::deserialize")]
    pub compatibility: Option<String>,
    pub metadata: BTreeMap<String, String>,
    pub trust: SkillTrust,
}

#[derive(Debug, Serialize, Deserialize, TS)]
#[serde(deny_unknown_fields, rename_all = "kebab-case")]
#[ts(rename_all = "kebab-case")]
pub enum SkillTrust {
    Unreviewed,
    BuiltIn,
}

#[derive(Debug, Serialize, Deserialize, TS)]
#[serde(deny_unknown_fields, untagged)]
#[ts(untagged)]
pub enum SkillDiscovery {
    Found {
        path: String,
        manifest: SkillMetadata,
    },
    Unavailable {
        path: String,
        error: String,
    },
}

#[derive(Debug, Serialize, Deserialize, TS)]
#[serde(deny_unknown_fields)]
pub struct SkillFile {
    pub path: String,
    pub bytes: u32,
    pub sha256: String,
}

#[derive(Debug, Serialize, Deserialize, TS)]
#[serde(deny_unknown_fields, untagged)]
#[ts(untagged)]
pub enum SkillOrigin {
    Preset {
        preset: String,
        version: u32,
    },
    Imported {
        git: String,
        revision: String,
        subdir: String,
        archive: String,
        folder: String,
    },
}

#[derive(Debug, Serialize, Deserialize, TS)]
#[serde(deny_unknown_fields, rename_all = "lowercase")]
#[ts(rename_all = "lowercase")]
pub enum SkillMode {
    Adapted,
    Incompatible,
}

#[derive(Debug, Serialize, Deserialize, TS)]
#[serde(deny_unknown_fields)]
pub struct SkillSource {
    pub trust: SkillTrust,
    pub origin: SkillOrigin,
}

#[derive(Debug, Serialize, Deserialize, TS)]
#[serde(deny_unknown_fields)]
pub struct SkillManifest {
    pub schema: u32,
    pub name: String,
    pub description: String,
    pub digest: String,
    #[serde(deserialize_with = "Option::deserialize")]
    pub license: Option<String>,
    #[serde(deserialize_with = "Option::deserialize")]
    pub compatibility: Option<String>,
    pub metadata: BTreeMap<String, String>,
    #[serde(deserialize_with = "Option::deserialize")]
    pub tools: Option<String>,
    pub files: Vec<SkillFile>,
    pub mode: SkillMode,
    pub trust: SkillTrust,
    pub origin: SkillOrigin,
    // Present on shared digests, including an empty map for ambiguous
    // legacy records. The digest-wide fields are neutral in either case.
    #[serde(
        default,
        deserialize_with = "present",
        skip_serializing_if = "Option::is_none"
    )]
    #[ts(optional)]
    pub sources: Option<BTreeMap<String, SkillSource>>,
}

#[derive(Debug, Serialize, Deserialize, TS)]
#[serde(deny_unknown_fields)]
pub struct SkillFiles {
    #[serde(rename = "SKILL.md")]
    #[ts(rename = "SKILL.md")]
    pub skill: String,
}

#[derive(Debug, Serialize, Deserialize, TS)]
#[serde(deny_unknown_fields)]
pub struct SkillExport {
    pub version: u32,
    pub id: String,
    pub source_digest: String,
    pub files: SkillFiles,
    pub mode: String,
}

#[derive(Debug, Serialize, Deserialize, TS)]
#[serde(deny_unknown_fields)]
pub struct FileExport {
    pub path: String,
    pub privacy: String,
}

#[derive(Debug, Serialize, Deserialize, TS)]
#[serde(deny_unknown_fields)]
pub struct SkillTestReport {
    pub mode: String,
    pub matched: bool,
    pub input: String,
    pub expected: String,
    pub revision: String,
}

#[derive(Debug, Serialize, Deserialize, TS)]
#[serde(deny_unknown_fields)]
pub struct Retention {
    pub days: u32,
    #[ts(type = "number")]
    pub until: i64,
}

#[derive(Debug, Serialize, Deserialize, TS)]
#[serde(deny_unknown_fields)]
pub struct NoteUpdated {
    pub ok: bool,
    pub id: String,
    pub version: u32,
}

#[derive(Debug, Serialize, Deserialize, TS)]
#[serde(deny_unknown_fields)]
pub struct NotePinned {
    pub ok: bool,
    pub version: u32,
}

#[derive(Debug, Serialize, Deserialize, TS)]
#[serde(deny_unknown_fields)]
pub struct NoteRemoved {
    pub removed: String,
    pub backup: Backup,
}

#[derive(Debug, Serialize, Deserialize, TS)]
#[serde(deny_unknown_fields, untagged)]
#[ts(untagged)]
pub enum NoteResult {
    Updated(NoteUpdated),
    Removed(NoteRemoved),
}

/// The owner's local AGENTS.md for one workspace. `text` and `digest` are
/// empty while the file is missing, empty or rejected with a `problem`.
/// `repository` is the optional linked source repository, with the names of
/// the guides that open every agent's input.
#[derive(Debug, Serialize, Deserialize, TS)]
#[serde(deny_unknown_fields)]
pub struct HandbookView {
    pub path: String,
    pub exists: bool,
    pub text: String,
    pub digest: String,
    pub bytes: u32,
    pub limit: u32,
    /// Empty, too_large, not_text, credential or unreadable.
    pub problem: String,
    pub repository: String,
    pub guides: Vec<String>,
    /// Empty, unavailable, uncommitted, sensitive or invalid.
    pub repository_problem: String,
}
#[derive(Debug, Serialize, Deserialize, TS)]
#[serde(deny_unknown_fields)]
pub struct NoteSummary {
    pub scope: String,
    pub source: String,
    pub text: String,
    pub digest: String,
}

#[derive(Debug, Serialize, Deserialize, TS)]
#[serde(deny_unknown_fields)]
pub struct ExportedNote {
    pub id: String,
    pub text: String,
    pub scope: String,
    pub source: String,
    pub confidence: String,
    pub status: String,
    pub pinned: bool,
    pub version: u32,
    #[serde(deserialize_with = "Option::deserialize")]
    pub review_date: Option<String>,
    #[serde(deserialize_with = "Option::deserialize")]
    pub retention: Option<Retention>,
}

#[derive(Debug, Serialize, Deserialize, TS)]
#[serde(deny_unknown_fields, untagged)]
#[ts(untagged)]
pub enum MemoryExport {
    Markdown(String),
    Json(Vec<ExportedNote>),
}

#[derive(Debug, Serialize, Deserialize, TS)]
#[serde(deny_unknown_fields)]
pub struct GitInspection {
    pub branch: String,
    pub head: String,
    pub dirty: bool,
    pub remotes: Vec<String>,
    pub instructions: bool,
    #[serde(rename = "writeAccess")]
    #[ts(rename = "writeAccess")]
    pub write_access: String,
}

#[derive(Debug, Serialize, Deserialize, TS)]
#[serde(deny_unknown_fields)]
pub struct GitProject {
    pub number: String,
    pub node: String,
}

#[derive(Debug, Serialize, Deserialize, TS)]
#[serde(deny_unknown_fields)]
pub struct GitTarget {
    pub account: String,
    pub repository: String,
    pub repository_id: String,
    pub issue: String,
    pub branch: String,
    pub head: String,
    pub base_branch: String,
    pub base: String,
    #[serde(deserialize_with = "Option::deserialize")]
    pub project: Option<GitProject>,
}

#[derive(Debug, Serialize, Deserialize, TS)]
#[serde(deny_unknown_fields, rename_all = "snake_case")]
#[ts(rename_all = "snake_case")]
pub enum GitFollowUp {
    Draft,
    LinkProject,
    AddIssue,
}

#[derive(Debug, Serialize, Deserialize, TS)]
#[serde(deny_unknown_fields, rename_all = "snake_case")]
#[ts(rename_all = "snake_case")]
pub enum GitHandoffStatus {
    Check,
    Preview,
    Pending,
    Recorded,
    Escalate,
}

#[derive(Debug, Serialize, Deserialize, TS)]
#[serde(deny_unknown_fields)]
pub struct GitHandoff {
    pub target: GitTarget,
    pub version: u32,
    pub status: GitHandoffStatus,
    #[serde(deserialize_with = "Option::deserialize")]
    pub next: Option<GitFollowUp>,
    #[serde(deserialize_with = "Option::deserialize")]
    pub pending: Option<GitFollowUp>,
    pub reason: String,
    pub pull: String,
    pub linked: bool,
    pub item: String,
    #[ts(type = "number")]
    pub checked_at: i64,
    #[ts(type = "number")]
    pub expires: i64,
    pub fingerprint: String,
    pub restored: bool,
}

#[derive(Debug, Serialize, Deserialize, TS)]
#[serde(deny_unknown_fields, rename_all = "kebab-case")]
#[ts(rename_all = "kebab-case")]
pub enum GitTicketStatus {
    Planned,
    CheckingOut,
    Ready,
    Staging,
    Staged,
    Committing,
    Committed,
}

#[derive(Debug, Serialize, Deserialize, TS)]
#[serde(deny_unknown_fields)]
pub struct GitTicket {
    pub task: String,
    pub agent: String,
    pub path: String,
    pub parent: String,
    pub issue: String,
    pub base: String,
    pub branch: String,
    pub worktree: String,
    pub tests: String,
    pub file: String,
    pub evidence: String,
    pub tree: String,
    pub fingerprint: String,
    #[ts(type = "number")]
    pub expires: i64,
    pub status: GitTicketStatus,
    pub receipt: String,
    pub target: String,
    pub scope: String,
    pub revision: String,
    #[ts(type = "number")]
    pub started: i64,
    pub reviewer: String,
    #[serde(
        default,
        skip_serializing_if = "Option::is_none",
        deserialize_with = "present"
    )]
    #[ts(optional)]
    pub handoff: Option<GitHandoff>,
}

#[derive(Debug, Serialize, Deserialize, TS)]
#[serde(deny_unknown_fields)]
pub struct Engineering {
    pub tickets: Vec<GitTicket>,
}

#[derive(Debug, Serialize, Deserialize, TS)]
#[serde(deny_unknown_fields)]
pub struct GitPatch {
    pub ticket: GitTicket,
    pub diff: String,
}

#[derive(Debug, Serialize, Deserialize, TS)]
#[serde(deny_unknown_fields, rename_all = "lowercase")]
#[ts(rename_all = "lowercase")]
pub enum GitChangeKind {
    Added,
    Modified,
}

#[derive(Debug, Serialize, Deserialize, TS)]
#[serde(deny_unknown_fields)]
pub struct GitChange {
    pub path: String,
    pub kind: GitChangeKind,
    pub staged: bool,
}

#[derive(Debug, Serialize, Deserialize, TS)]
#[serde(deny_unknown_fields)]
pub struct GitChanges {
    pub files: Vec<GitChange>,
    pub unsupported: u32,
}

#[derive(Debug, Serialize, Deserialize, TS)]
#[serde(deny_unknown_fields, untagged)]
#[ts(untagged)]
pub enum GitDiffResult {
    Patch(Box<GitPatch>),
    Changes(GitChanges),
}

#[derive(Debug, Serialize, Deserialize, TS)]
#[serde(deny_unknown_fields, rename_all = "lowercase")]
#[ts(rename_all = "lowercase")]
pub enum RuntimeMode {
    Handoff,
    Offline,
    Supervised,
    Disabled,
}

#[derive(Debug, Serialize, Deserialize, TS)]
#[serde(deny_unknown_fields)]
pub struct RuntimeEntry {
    pub id: String,
    pub label: String,
    pub mode: RuntimeMode,
    pub detail: String,
}

#[derive(Debug, Serialize, Deserialize, TS)]
#[serde(deny_unknown_fields)]
pub struct ProviderModels {
    pub models: Vec<String>,
    pub destination: String,
    pub processing: String,
}

#[derive(Debug, Serialize, Deserialize, TS)]
#[serde(deny_unknown_fields)]
pub struct CodexStatus {
    pub available: bool,
    pub path: String,
    pub version: String,
    pub sha256: String,
    pub authenticated: bool,
    pub login_command: String,
}

#[derive(Debug, Serialize, Deserialize, TS)]
#[serde(deny_unknown_fields)]
pub struct CliIdentity {
    pub binary: String,
    pub sha256: String,
    pub mode: String,
    pub auth: String,
    pub flags: Vec<String>,
}

#[derive(Debug, Serialize, Deserialize, TS)]
#[serde(deny_unknown_fields)]
pub struct SupervisedPreview {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub effort: Option<String>,
    pub fingerprint: String,
    pub input: String,
    pub destination: String,
    pub provider: String,
    pub model: String,
    pub processing: String,
    pub cost: String,
    pub tools: [String; 0],
    pub isolation: String,
    pub expires: String,
}

#[derive(Debug, Serialize, Deserialize, TS)]
#[serde(deny_unknown_fields)]
pub struct SupervisedRun {
    pub id: String,
    pub status: String,
}

#[derive(Debug, Serialize, Deserialize, TS)]
#[serde(deny_unknown_fields)]
pub struct LocalSlotPreview {
    pub input: String,
    pub fingerprint: String,
    pub expires: String,
    pub agent: String,
    pub task: String,
    pub model: String,
    pub provider: String,
    pub destination: String,
    #[ts(type = "number")]
    pub due: i64,
    pub tools: [String; 0],
    pub runs: u32,
}

#[derive(Debug, Serialize, Deserialize, TS)]
#[serde(deny_unknown_fields)]
pub struct SlotUpdated {
    pub updated: bool,
}

#[derive(Debug, Serialize, Deserialize, TS)]
#[serde(deny_unknown_fields)]
pub struct McpProfile {
    pub name: String,
    pub endpoint: String,
    pub credential_target: String,
    pub tool: String,
}

#[derive(Debug, Serialize, Deserialize, TS)]
#[serde(deny_unknown_fields)]
pub struct McpPreview {
    pub task: String,
    pub agent: String,
    pub name: String,
    pub endpoint: String,
    pub tool: String,
    pub text: String,
    pub fingerprint: String,
    pub expires: String,
    pub cost: String,
}

#[derive(Debug, Serialize, Deserialize, TS)]
#[serde(deny_unknown_fields, rename_all = "lowercase")]
#[ts(rename_all = "lowercase")]
pub enum McpStatus {
    Verified,
    Uncertain,
}

#[derive(Debug, Serialize, Deserialize, TS)]
#[serde(deny_unknown_fields)]
pub struct McpOutcome {
    pub id: String,
    pub outcome: McpStatus,
}

pub(super) fn declarations() -> String {
    [
        format!("export {}\n", SkillMetadata::decl()),
        format!("export {}\n", SkillTrust::decl()),
        format!("export {}\n", SkillDiscovery::decl()),
        format!("export {}\n", SkillFile::decl()),
        format!("export {}\n", SkillOrigin::decl()),
        format!("export {}\n", SkillMode::decl()),
        format!("export {}\n", SkillSource::decl()),
        format!("export {}\n", SkillManifest::decl()),
        format!("export {}\n", SkillFiles::decl()),
        format!("export {}\n", SkillExport::decl()),
        format!("export {}\n", FileExport::decl()),
        format!("export {}\n", SkillTestReport::decl()),
        format!("export {}\n", Retention::decl()),
        format!("export {}\n", NoteUpdated::decl()),
        format!("export {}\n", NotePinned::decl()),
        format!("export {}\n", NoteRemoved::decl()),
        format!("export {}\n", NoteResult::decl()),
        format!("export {}\n", NoteSummary::decl()),
        format!("export {}\n", HandbookView::decl()),
        format!("export {}\n", ExportedNote::decl()),
        format!("export {}\n", MemoryExport::decl()),
        format!("export {}\n", GitInspection::decl()),
        format!("export {}\n", GitProject::decl()),
        format!("export {}\n", GitTarget::decl()),
        format!("export {}\n", GitFollowUp::decl()),
        format!("export {}\n", GitHandoffStatus::decl()),
        format!("export {}\n", GitHandoff::decl()),
        format!("export {}\n", GitTicketStatus::decl()),
        format!("export {}\n", GitTicket::decl()),
        format!("export {}\n", Engineering::decl()),
        format!("export {}\n", GitPatch::decl()),
        format!("export {}\n", GitChangeKind::decl()),
        format!("export {}\n", GitChange::decl()),
        format!("export {}\n", GitChanges::decl()),
        format!("export {}\n", GitDiffResult::decl()),
        format!("export {}\n", RuntimeMode::decl()),
        format!("export {}\n", RuntimeEntry::decl()),
        format!("export {}\n", ProviderModels::decl()),
        format!("export {}\n", CodexStatus::decl()),
        format!("export {}\n", CliIdentity::decl()),
        format!("export {}\n", SupervisedPreview::decl()),
        format!("export {}\n", SupervisedRun::decl()),
        format!("export {}\n", LocalSlotPreview::decl()),
        format!("export {}\n", SlotUpdated::decl()),
        format!("export {}\n", McpProfile::decl()),
        format!("export {}\n", McpPreview::decl()),
        format!("export {}\n", McpStatus::decl()),
        format!("export {}\n", McpOutcome::decl()),
    ]
    .concat()
}
#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::{from_str, to_string};

    #[test]
    fn memory_export_distinguishes_explicit_nulls_and_missing_fields() {
        let row = r#"[{"id":"a","text":"memo","scope":"private","source":"owner","confidence":"high","status":"active","pinned":true,"version":1,"review_date":null,"retention":null}]"#;
        let parsed = from_str::<MemoryExport>(row).unwrap();
        assert_eq!(to_string(&parsed).unwrap(), row);
        assert!(from_str::<MemoryExport>(&row.replace(r#","retention":null"#, "")).is_err());
        assert!(
            from_str::<MemoryExport>(&row.replace(r#""version":1"#, r#""version":4294967296"#))
                .is_err()
        );
        assert!(matches!(
            from_str::<MemoryExport>(r##""# Notes""##),
            Ok(MemoryExport::Markdown(_))
        ));
    }

    #[test]
    fn ticket_omits_absent_handoff_and_rejects_mixed_diff_shapes() {
        let ticket = r#"{"task":"task","agent":"agent","path":"","parent":"","issue":"1","base":"","branch":"","worktree":"","tests":"","file":"","evidence":"","tree":"","fingerprint":"","expires":0,"status":"checking-out","receipt":"","target":"","scope":"","revision":"","started":1,"reviewer":"owner"}"#;
        let parsed = from_str::<GitTicket>(ticket).unwrap();
        assert_eq!(to_string(&parsed).unwrap(), ticket);
        assert!(from_str::<GitTicket>(&ticket.replace('}', r#","handoff":null}"#)).is_err());
        let patch = format!(r#"{{"ticket":{ticket},"diff":"summary"}}"#);
        assert!(matches!(
            from_str::<GitDiffResult>(&patch),
            Ok(GitDiffResult::Patch(_))
        ));
        let changes = r#"{"files":[],"unsupported":0}"#;
        assert!(matches!(
            from_str::<GitDiffResult>(changes),
            Ok(GitDiffResult::Changes(_))
        ));
        let mixed = format!(r#"{{"ticket":{ticket},"diff":"summary","files":[],"unsupported":0}}"#);
        assert!(from_str::<GitDiffResult>(&mixed).is_err());
    }

    #[test]
    fn skill_and_tool_contracts_reject_unexpected_fields() {
        let discovery = r#"{"path":"fixture","manifest":{"name":"skill","description":"Example","tools":null,"license":null,"compatibility":null,"metadata":{},"trust":"unreviewed"}}"#;
        assert!(from_str::<SkillDiscovery>(discovery).is_ok());
        assert!(
            from_str::<SkillDiscovery>(
                &discovery.replace(r#""path":"fixture""#, r#""path":"fixture","error":"bad""#)
            )
            .is_err()
        );
        assert!(from_str::<SkillFiles>(r#"{"SKILL.md":"hello"}"#).is_ok());
        assert!(from_str::<SkillFiles>(r#"{"SKILL.md":"hello","other":"extra"}"#).is_err());
        assert!(from_str::<McpOutcome>(r#"{"id":"1","outcome":"uncertain"}"#).is_ok());
        assert!(from_str::<McpOutcome>(r#"{"id":"1","outcome":"unknown"}"#).is_err());
        assert!(from_str::<CliIdentity>(r#"{"binary":"fixture","sha256":"hash","mode":"manual","auth":"unchecked","flags":[],"token":"extra"}"#).is_err());
    }
}
