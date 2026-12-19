mod access;
mod activity;
mod approval;
#[cfg(windows)]
mod broker;
mod browser;
pub mod coding;
mod connections;
mod domain;
mod draft_history;
mod engineering;
mod handbook;
mod handoffs;
use objectives::harness;
mod execution;
mod knowledge;
mod mcp;
mod memory;
mod objectives;
mod pages;
mod publishers;
mod selection;
mod skill_review;
mod skill_set;
mod spend;
mod store;
mod team_access;
pub mod team_client;
mod usage;
mod worker;
#[cfg(windows)]
pub use broker::Local;
#[cfg(not(windows))]
pub type Local = Desk;
use contracts::responses::{Expected, Reply};
use contracts::*;
use domain::*;
use serde_json::{Value, json};
use sqlx::SqlitePool;
use std::collections::BTreeMap;
use std::path::PathBuf;
pub type Answer<T = Value> = Result<T, String>;
pub type Args = BTreeMap<String, String>;
#[derive(Clone)]
pub struct Desk {
    browser: std::sync::Arc<browser::Host>,
    selection_seen: std::sync::Arc<std::sync::Mutex<BTreeMap<String, (i64, i64)>>>,
    pool: SqlitePool,
    pages: pages::Cache,
    basis: store::BasisCache,
    startup_cleanup: Value,
    root: PathBuf,
    clock: fn() -> i64,
}
fn err(e: impl std::fmt::Display) -> String {
    tracing::warn!(
        error_type = std::any::type_name_of_val(&e),
        "storage or decoding failure"
    );
    "storage or format error".into()
}
fn now() -> i64 {
    chrono::Utc::now().timestamp()
}
fn uid() -> String {
    uuid::Uuid::new_v4().to_string()
}
pub fn slug(s: &str) -> bool {
    !s.is_empty()
        && s.len() <= 48
        && s.bytes()
            .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'-')
}
impl Desk {
    #[cfg(not(windows))]
    pub async fn client() -> Answer<Self> {
        Self::open().await
    }
    fn location() -> Answer<PathBuf> {
        std::env::var_os("AGENTDESK_DATA_DIR")
            .map(PathBuf::from)
            .or_else(|| directories::BaseDirs::new().map(|b| b.data_local_dir().join("AgentDesk")))
            .ok_or("no data directory".into())
    }
    pub async fn open() -> Answer<Self> {
        Self::at(Self::location()?, now).await
    }
    pub async fn call(&self, q: Request) -> Answer {
        self.as_member(q, "owner").await
    }
    pub async fn as_member(&self, q: Request, actor: &str) -> Answer {
        let request: CommandRequest = q.try_into()?;
        if request.command.action() == Action::TeamCall {
            let reply = self
                .submit_member(request, actor)
                .await
                .map_err(|e| e.message)?;
            return serde_json::to_value(reply).map_err(err);
        }
        let expected = Self::expected(&request, actor);
        let raw = Box::pin(self.execute(request, actor)).await?;
        let result = expected
            .decode(raw)
            .map_err(|_| format!("invalid {:?} response", expected.action))?;
        serde_json::to_value(result).map_err(err)
    }
    fn expected(q: &CommandRequest, actor: &str) -> Expected {
        if actor == "owner" {
            Expected::for_command(&q.command)
        } else {
            Expected::for_member(&q.command)
        }
    }
    pub async fn submit(&self, q: CommandRequest) -> Result<Reply, Fault> {
        self.submit_member(q, "owner").await
    }
    pub async fn submit_member(&self, q: CommandRequest, actor: &str) -> Result<Reply, Fault> {
        let expected = Self::expected(&q, actor);
        if q.command.action() == Action::TeamCall {
            if actor != "owner" {
                return Err(Fault::new(FaultCode::Denied));
            }
            if !slug(&q.workspace) {
                return Err(Fault::new(FaultCode::InvalidWorkspace));
            }
            if self.load(&q.workspace).await?.is_none() {
                return Err(Fault::new(FaultCode::NotFound));
            }
            let args = q.command.into_fields();
            CommandRequest::check_size(&args)?;
            return expected.decode(self.team_call(&q.workspace, args).await?);
        }
        let result = Box::pin(self.execute(q, actor)).await?;
        expected.decode(result)
    }
    async fn execute(&self, q: CommandRequest, actor: &str) -> Answer {
        let w = q.workspace;
        let a = q.command.action();
        let mut args = q.command.into_fields();
        CommandRequest::check_size(&args)?;
        if actor == "owner" {
            match a {
                Action::Doctor => {
                    return Ok(
                        json!({"version":env!("CARGO_PKG_VERSION"),"root":self.root,"schema":12,"native_cleanup":{"startup":self.startup_cleanup,"current":Self::cleanup_native(&self.root).await},"health":self.integrity().await?,"warning":"Optional providers disabled. Select Manual or Demo."}),
                    );
                }
                Action::Workspaces => return Ok(json!(self.spaces().await?)),
                Action::BrowserEngine => return self.browser_engine_reply(&args).await,
                Action::Catalog => return Ok(adapters::runtime::catalog()),
                Action::TemplatePreview => {
                    let name = required(&args, "template")?;
                    let definition = if let Some(raw) = args.get("definition") {
                        planning::import_template(raw)?
                    } else {
                        planning::template(name)?
                    };
                    return Ok(json!(definition));
                }
                _ => {}
            }
        }
        if !slug(&w) {
            return Err("select a valid workspace".into());
        }
        if matches!(
            a,
            Action::VerifyPublisher
                | Action::PublisherKeys
                | Action::TrustPublisher
                | Action::RevokePublisher
        ) {
            if actor != "owner" {
                return Err("permission denied".into());
            }
            return self.publisher_action(&w, a, args).await;
        }
        if actor != "owner"
            && matches!(
                a,
                Action::CodexStatus
                    | Action::UsageReport
                    | Action::Brief
                    | Action::HandbookShow
                    | Action::HandbookSet
                    | Action::HandbookRepository
                    | Action::Objectives
                    | Action::HarnessStatus
                    | Action::HarnessPolicy
                    | Action::HarnessCapabilities
                    | Action::HarnessGrant
                    | Action::HarnessLearn
                    | Action::HarnessRevoke
                    | Action::ExecutionList
                    | Action::ExecutionInspect
                    | Action::ExecutionRecover
                    | Action::ExperimentList
                    | Action::ExperimentResults
                    | Action::ObjectiveRun
                    | Action::ObjectiveWatch
                    | Action::AutonomyStatus
                    | Action::MessageList
                    | Action::MessageSend
                    | Action::AutonomyEnable
                    | Action::AutonomyCodex
                    | Action::AutonomyDisable
                    | Action::ObjectivePreview
                    | Action::ObjectiveLaunch
                    | Action::ObjectiveUpdate
                    | Action::CodexLogin
                    | Action::CodexLogout
                    | Action::CodexConnect
                    | Action::ClaudeLaunch
                    | Action::Connect
                    | Action::Disconnect
                    | Action::ProviderModels
                    | Action::IdentifyCli
                    | Action::SupervisedPreview
                    | Action::Supervise
                    | Action::LocalSlotPreview
                    | Action::LocalSlotGrant
                    | Action::LocalSlotRevoke
                    | Action::McpProfile
                    | Action::McpPreview
                    | Action::McpEcho
                    | Action::Permission
                    | Action::ApprovalMode
                    | Action::BrowserEngine
                    | Action::BrowserProfiles
                    | Action::BrowserProfile
                    | Action::BrowserProfileRemove
                    | Action::BrowserOpen
                    | Action::BrowserStatus
                    | Action::BrowserNavigate
                    | Action::BrowserVerify
                    | Action::BrowserControl
                    | Action::BrowserStop
                    | Action::BrowserClear
                    | Action::BrowserGrant
                    | Action::BrowserRevoke
                    | Action::BrowserFrame
                    | Action::BrowserInput
            )
        {
            return Err("permission denied".into());
        }
        // Pixels and human input bypass the workspace record entirely.
        if a.live_view() {
            return self.browser_stream(&w, a, &args).await;
        }
        if a == Action::State && actor == "owner" && !args.is_empty() {
            return self.snapshot_page(&w, &args).await;
        }
        if actor == "owner" {
            if a == Action::DraftHistory {
                return self.draft_history(&w, &args).await;
            }
            if a == Action::Ack
                && let Some(result) = self.acknowledge(&w, &args).await?
            {
                return Ok(result);
            }
            if matches!(
                a,
                Action::Task | Action::Claim | Action::Complete | Action::Release | Action::Handoff
            ) && !(a == Action::Complete && get(&args, "task").starts_with("obj-"))
                && let Some(result) = self.update_task(&w, a, &args).await?
            {
                return Ok(result);
            }
            if matches!(
                a,
                Action::PauseAll
                    | Action::Resume
                    | Action::WorkerStart
                    | Action::WorkerStop
                    | Action::Budget
            ) && let Some(result) = self.update_header(&w, a, &args).await?
            {
                return Ok(result);
            }
            if a == Action::WorkerStatus
                && let Some(status) = self.row_worker_status(&w).await?
            {
                return Ok(status);
            }
        }
        if a == Action::Start {
            let ctx = execution::Context {
                workspace: &w,
                actor,
                now: (self.clock)(),
            };
            let receipt = execution::RequestRun { fields: &args }
                .execute(ctx, self)
                .await?;
            // A replayed request carries no stamp and never sends again. When
            // the send cannot start, the run waits for a manual review.
            if receipt.get("approval").is_some()
                && let Some(id) = receipt["id"].as_str()
            {
                let _ = Box::pin(self.send_approved(&w, id)).await;
            }
            return Ok(receipt);
        }
        if matches!(a, Action::SpendPreview | Action::SpendReconcile) {
            if actor != "owner" {
                return Err("permission denied".into());
            }
            let input = spend::Statement::parse(required(&args, "statement")?)?;
            let (mut state, basis) = if let Some(scoped) = self
                .run_scope(&w, store::RunRead::Statement(&input))
                .await?
            {
                scoped
            } else {
                let (full, version) = self.load(&w).await?.ok_or("workspace not found")?;
                (full, store::RunVersion::full(version))
            };
            let review = state.ledger.match_statement(&w, basis.version(), input)?;
            if a == Action::SpendReconcile {
                if required(&args, "confirm")? != w {
                    return Err("confirm workspace slug".into());
                }
                if required(&args, "fingerprint")? != review.fingerprint {
                    return Err("stale version".into());
                }
                if state.ledger.reconcile(&review)? {
                    self.save_run(basis, &mut state, a.name(), actor, (self.clock)())
                        .await?;
                }
            }
            return Ok(json!(review));
        }
        let scope = match a {
            Action::Decide | Action::Cancel | Action::Edit | Action::Result | Action::Receipt => {
                Some(store::RunRead::Record(a, get(&args, "id")))
            }
            Action::FlowCreate | Action::FlowAdvance | Action::FlowCancel if actor == "owner" => {
                Some(store::RunRead::Flow(&args))
            }
            Action::Complete if get(&args, "task").starts_with("obj-") => None,
            Action::Task | Action::Claim | Action::Complete | Action::Release | Action::Handoff
                if actor == "owner" =>
            {
                Some(store::RunRead::Task(
                    a,
                    get(&args, if a == Action::Task { "id" } else { "task" }),
                ))
            }
            _ => None,
        };
        if let Some(scope) = scope
            && let Some((mut state, basis)) = self.run_scope(&w, scope).await?
        {
            let time = (self.clock)();
            if actor != "owner" {
                state.authorize(actor, a, &args)?;
            }
            let result = state.apply(a, &args, time, actor)?;
            self.save_run(basis, &mut state, a.name(), actor, time)
                .await?;
            Box::pin(self.review_draft(&w, a, &args)).await;
            return Ok(result);
        }
        let mut record = self.load(&w).await?;
        let (mut state, v) = match (record.take(), a) {
            (None, Action::Init) if actor == "owner" => (Company::create(&w, &args)?, 0),
            (Some(_), Action::Init) => return Err("already exists".into()),
            (Some(x), _) => x,
            _ => return Err("workspace not found".into()),
        };
        let time = (self.clock)();
        if actor != "owner" {
            state.authorize(actor, a, &args)?;
            if a == Action::Complete && get(&args, "version") != v.to_string() {
                return Err("stale version".into());
            }
            if a == Action::Tasks && get(&args, "version") == "true" {
                return Ok(json!({"tasks":state.data.tasks,"version":v.to_string()}));
            }
        }
        if matches!(
            a,
            Action::State | Action::NoteHistory | Action::ExportMemory | Action::MemoryFile
        ) {
            // Only scan revisions that can appear in the requested projection.
            if a == Action::NoteHistory {
                state.history.retain(|n| n.id == get(&args, "id"));
            } else {
                state.history.clear();
            }
            state.context_notes.clear();
            state.mask_knowledge_view();
        }
        match a {
            Action::NoteHistory => {
                let id = required(&args, "id")?;
                return Ok(json!(
                    state
                        .history
                        .iter()
                        .chain(&state.data.notes)
                        .filter(|n| n.id == id)
                        .collect::<Vec<_>>()
                ));
            }
            Action::ExportMemory => return state.export_memory(&args),
            Action::MemoryFile => {
                if required(&args, "confirm")? != w {
                    return Err("confirm workspace before exporting".into());
                }
                let result = state.export_memory(&args)?;
                let (extension, bytes) = match required(&args, "format")? {
                    "markdown" => (
                        "md",
                        result
                            .as_str()
                            .ok_or("invalid Markdown")?
                            .as_bytes()
                            .to_vec(),
                    ),
                    "json" => ("json", serde_json::to_vec_pretty(&result).map_err(err)?),
                    _ => return Err("select json or markdown".into()),
                };
                let label = if memory::contains_credential(&w) {
                    "redacted"
                } else {
                    &w
                };
                let path = self
                    .root
                    .join(format!("memory-{label}-{}.{extension}", uid()));
                let mut options = tokio::fs::OpenOptions::new();
                options.write(true).create_new(true);
                #[cfg(unix)]
                options.mode(0o600);
                let mut file = options.open(&path).await.map_err(err)?;
                tokio::io::AsyncWriteExt::write_all(&mut file, &bytes)
                    .await
                    .map_err(err)?;
                file.sync_all().await.map_err(err)?;
                return Ok(json!({"path":path,"privacy":"Private plaintext, keep on this device"}));
            }
            Action::NoteSummary => return state.summary(&args, time),
            Action::HandbookShow => return self.handbook_view(&w),
            Action::HandbookSet => {
                if required(&args, "confirm")? != w {
                    return Err("confirm workspace slug".into());
                }
                let (text, expected) = (get(&args, "text"), get(&args, "digest"));
                // Reject before recording the change. The save is the audit
                // entry and makes open previews and cached reads stale.
                self.handbook_check(&w, text, expected)?;
                self.save(&w, v, &mut state, a.name(), actor, time).await?;
                return self.handbook_replace(&w, text, expected, time);
            }
            Action::HandbookRepository => {
                if required(&args, "confirm")? != w {
                    return Err("confirm workspace slug".into());
                }
                let path = get(&args, "path").trim();
                self.repository_check(&w, path)?;
                self.save(&w, v, &mut state, a.name(), actor, time).await?;
                return self.repository_link(&w, path);
            }
            Action::NoteRemove | Action::Note
                if a == Action::NoteRemove || get(&args, "status") == "deleted" =>
            {
                state.check_removal(&args)?;
                let backup = self.backup(&w, &state).await?;
                state.remove_note(&args)?;
                self.save(&w, v, &mut state, "note-remove", actor, time)
                    .await?;
                return Ok(json!({"removed":required(&args,"id")?,"backup":backup}));
            }
            Action::ExportSkill => {
                let s = state.revision(required(&args, "id")?)?;
                if args.contains_key("digest") && required(&args, "digest")? != s.digest {
                    return Err("reviewed revision changed".into());
                }
                skill_review::check_export(&s.id)?;
                skill_review::check_export(&s.text)?;
                skill_review::check_export(&s.digest)?;
                return Ok(
                    json!({"version":1,"id":s.id,"source_digest":s.digest,"files":{"SKILL.md":s.text},"mode":"text-only"}),
                );
            }
            Action::SkillTest => return state.skill_test(&args),
            Action::RestoreSkill => {
                let hash = required(&args, "digest")?;
                let skill = state.selected_skill(&args)?;
                if state.manifests.contains_key(hash) {
                    let package = self.package(&w, hash).await?;
                    if package.text != skill.text {
                        return Err("snapshot metadata mismatch".into());
                    }
                } else if !skill.path.is_empty() || digest(&skill.text) != hash {
                    return Err("unavailable legacy snapshot".into());
                }
            }
            Action::Inspect => {
                let path = PathBuf::from(required(&args, "path")?);
                return tokio::task::spawn_blocking(move || adapters::git::inspect(&path))
                    .await
                    .map_err(err)?;
            }
            Action::Backup => return self.backup(&w, &state).await,
            Action::Restore => {
                if get(&args, "confirm") != w {
                    return Err("confirm workspace slug".into());
                }
                let mut restored = self.restore(&w, required(&args, "id")?, time).await?;
                self.backup(&w, &state).await?;
                restored.retain_controls(state)?;
                state = restored;
            }
            Action::ActivitySettings
            | Action::ActivityConfig
            | Action::ActivityClear
            | Action::ActivityExport
            | Action::ActivityRecover
                if actor == "owner" =>
            {
                return self.activity(&w, v, a, &args, time).await;
            }
            Action::History => {
                return self
                    .history(&w, get(&args, "before").parse().unwrap_or(i64::MAX))
                    .await;
            }
            Action::GitPlan
            | Action::GitCheckout
            | Action::GitStage
            | Action::GitDiff
            | Action::GitCommit
            | Action::GitReconcile
            | Action::GitHandoff
                if actor == "owner" =>
            {
                return self.engineering(&w, state, v, a, &args, time).await;
            }
            Action::SpendEntry => return state.ledger.entry(required(&args, "run")?),
            Action::SpendView => return Ok(state.ledger.view(time)),
            Action::UsageReport => return usage::report(&state, &args, time),
            Action::HarnessStatus
            | Action::HarnessPolicy
            | Action::HarnessCapabilities
            | Action::HarnessGrant
            | Action::HarnessLearn
            | Action::HarnessRevoke
            | Action::ExecutionList
            | Action::ExecutionInspect
            | Action::ExecutionRecover
            | Action::ExperimentList
            | Action::ExperimentResults
            | Action::ObjectiveRun
            | Action::ObjectiveWatch => {
                return Box::pin(self.harness_action(&w, state, v, a, &args, time)).await;
            }
            Action::BrowserGrant => return self.browser_grant(&w, state, v, &args, time).await,
            Action::BrowserProfiles
            | Action::BrowserProfile
            | Action::BrowserProfileRemove
            | Action::BrowserOpen
            | Action::BrowserStatus
            | Action::BrowserNavigate
            | Action::BrowserVerify
            | Action::BrowserControl
            | Action::BrowserStop
            | Action::BrowserClear
            | Action::BrowserRevoke => {
                return self.browser_action(&w, state, v, a, &args, time).await;
            }
            Action::Objectives => return state.objective_board(time),
            Action::AutonomyStatus => return Ok(json!(state.selections(None))),
            Action::MessageList => return state.agent_messages(&args),
            Action::HandoffsList => return state.handoff_queue(&args),
            Action::HandoffsOpen => {
                let url = state.handoff_url(&args)?;
                adapters::browser::open(&self.root, &w, &url, time)?;
                return Ok(json!({"ok":true}));
            }
            Action::HandoffsCreate | Action::HandoffsUpdate | Action::HandoffsReport => {
                let result = state.review_card(a, &args, time)?;
                self.save(&w, v, &mut state, a.name(), actor, time).await?;
                return Ok(result);
            }
            Action::MessageSend => {
                let id = state.manual_message(&args, time)?;
                self.save(&w, v, &mut state, a.name(), actor, time).await?;
                return Ok(json!({"id":id}));
            }
            Action::AutonomyEnable | Action::AutonomyDisable | Action::AutonomyCodex => {
                state.configure_selection(a, &args, time)?;
                self.save(&w, v, &mut state, a.name(), actor, time).await?;
                return Ok(json!({"ok":true}));
            }
            Action::ObjectivePreview => return state.objective_preview(&args, time),
            Action::ObjectiveLaunch | Action::ObjectiveUpdate => {
                state.change_objective(a, &args, time)?;
                self.save(&w, v, &mut state, a.name(), actor, time).await?;
                return Ok(json!({"ok":true}));
            }
            Action::CodexStatus => return self.codex_status(&w).await,
            Action::CodexLogin => return self.codex_login(&w, &args).await,
            Action::CodexLogout => return self.codex_logout(&w, state, v, &args).await,
            Action::Agent | Action::CodexConnect => {
                self.codex_registration(&mut state, a, &args).await?;
                if a == Action::CodexConnect {
                    self.save(&w, v, &mut state, a.name(), actor, time).await?;
                    return Ok(json!({"ok":true}));
                }
            }
            Action::ClaudeLaunch => {
                return state.launch_claude(required(&args, "agent")?).await;
            }
            Action::ProviderModels => return connections::discover(&args).await,
            Action::IdentifyCli => {
                return tokio::task::spawn_blocking(move || connections::identify(&args))
                    .await
                    .map_err(err)?;
            }
            Action::McpProfile | Action::McpPreview | Action::McpEcho if actor == "owner" => {
                return self.mcp(&w, state, v, a, &args, time).await;
            }
            Action::LocalSlotPreview => return state.slot_preview(&args, time),
            Action::LocalSlotGrant | Action::LocalSlotRevoke if actor == "owner" => {
                state
                    .slot_change(&args, time, a == Action::LocalSlotRevoke)
                    .await?;
                self.save(&w, v, &mut state, a.name(), actor, time).await?;
                return Ok(json!({"updated":true}));
            }
            Action::SupervisedPreview => {
                return state.preview_supervised(required(&args, "id")?, time);
            }
            Action::Supervise => return self.supervise(&w, state, v, &args, time, None).await,
            Action::State => {
                let mut data = state.view()?;
                data["events"] = self.activity_rows(&w, v.saturating_add(1), 250).await?;
                data["spend"] = state.ledger.view(time);
                return Ok(data);
            }
            Action::PostList => return Ok(state.board.post_list()),
            Action::PostReport if actor == "owner" => return Ok(state.board.pilot(time)),
            Action::WorkerStatus => return Ok(json!({"worker":state.worker})),
            Action::Tasks => return Ok(json!(state.data.tasks)),
            Action::Reviews => {
                return Ok(json!(
                    state
                        .data
                        .runs
                        .iter()
                        .filter(|x| x.decision == "pending")
                        .collect::<Vec<_>>()
                ));
            }
            Action::Brief => {
                let events = self.activity_rows(&w, v.saturating_add(1), 250).await?;
                return state.brief(time, &events);
            }
            Action::ExportTemplate => return Ok(json!(state.export_template(&args)?)),
            Action::Next => {
                return Ok(json!(planning::next(
                    state.schedule(required(&args, "id")?)?,
                    time
                )?));
            }
            Action::SchedulePreview => {
                let mut slots = vec![];
                for s in &state.data.schedules {
                    for t in planning::preview(s, required(&args, "date")?)? {
                        slots.push(json!({"agent":s.agent,"utc":t.utc,"local":t.local,"brief":t.brief,"enabled":s.enabled}))
                    }
                }
                slots.sort_by_key(|x| x["utc"].as_i64());
                return Ok(json!(slots));
            }
            Action::Skill => {
                let fields = args.clone();
                let keys = state.publisher_keys.clone();
                let package = tokio::task::spawn_blocking(move || {
                    let package = knowledge::package(&fields)?;
                    publishers::check_import(&keys, &fields, &package)?;
                    Ok::<_, String>(package)
                })
                .await
                .map_err(err)??;
                state.import_package(&args, package)?;
            }
            Action::Discover => {
                let folder = PathBuf::from(required(&args, "path")?);
                return tokio::task::spawn_blocking(move || adapters::skills::discover(&folder))
                    .await
                    .map_err(err)?;
            }
            Action::ArchiveSkill => {
                let s = state.revision(required(&args, "id")?)?;
                if required(&args, "digest")? != s.digest {
                    return Err("reviewed revision changed".into());
                }
                let package = if state.manifests.contains_key(&s.digest) {
                    self.package(&w, &s.digest).await?
                } else if s.path.is_empty() {
                    adapters::skills::author(&s.text)?
                } else {
                    return Err("reimport legacy source to snapshot assets".into());
                };
                let folder = PathBuf::from(required(&args, "parent")?);
                let path = tokio::task::spawn_blocking(move || {
                    skill_review::check_archive(&package)?;
                    package.archive(&folder)
                })
                .await
                .map_err(err)??;
                return Ok(
                    json!({"path":path,"privacy":"Unencrypted package, includes all selected assets"}),
                );
            }
            Action::Preview => {
                state.verify_source(&args)?;
            }
            Action::Claim if actor != "owner" => {
                args.insert("agent".into(), actor.into());
            }
            _ => {}
        }
        let result = state.apply(a, &args, time, actor)?;
        if a == Action::Complete {
            state.objective_completed(get(&args, "task"), time)?;
        }
        if a != Action::Preview {
            self.save(&w, v, &mut state, a.name(), actor, time).await?;
            Box::pin(self.review_draft(&w, a, &args)).await;
        }
        if a == Action::Init {
            handbook::prepare(&self.root, &w);
        }
        Ok(result)
    }
}
pub fn correlation() -> String {
    uid()
}
