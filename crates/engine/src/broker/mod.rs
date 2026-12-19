mod desktop;
mod identity;
use super::*;
use serde::{Deserialize, Serialize};
use std::{fs::File, sync::Arc, time::Duration};
use tokio::{
    io::{AsyncRead, AsyncReadExt, AsyncWrite, AsyncWriteExt},
    net::windows::named_pipe::{ClientOptions, NamedPipeServer},
    sync::{Mutex, Semaphore},
    time::{sleep, timeout},
};
const REQUEST: usize = 256 * 1024;
const REPLY: usize = 16 * 1024 * 1024;
#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Frame<T> {
    version: u8,
    id: String,
    body: T,
}
#[derive(Serialize, Deserialize)]
enum Operation {
    Info,
    Call(Box<CommandRequest>),
    Tick(String),
    TickAll,
    Register(String, String),
}
async fn read<T: serde::de::DeserializeOwned>(
    io: &mut (impl AsyncRead + Unpin),
    max: usize,
) -> Answer<Frame<T>> {
    let n = io.read_u32().await.map_err(err)? as usize;
    if n == 0 || n > max {
        return Err("invalid broker frame".into());
    }
    let mut bytes = vec![0; n];
    io.read_exact(&mut bytes).await.map_err(err)?;
    let frame: Frame<T> = serde_json::from_slice(&bytes).map_err(err)?;
    if frame.version != 1 || uuid::Uuid::parse_str(&frame.id).is_err() {
        return Err("invalid broker header".into());
    }
    Ok(frame)
}
async fn write<T: Serialize>(
    io: &mut (impl AsyncWrite + Unpin),
    frame: Frame<T>,
    max: usize,
) -> Answer<()> {
    let bytes = serde_json::to_vec(&frame).map_err(err)?;
    if bytes.len() > max {
        return Err("broker frame limit exceeded".into());
    }
    io.write_u32(bytes.len() as u32).await.map_err(err)?;
    io.write_all(&bytes).await.map_err(err)
}
fn allowed(action: Action) -> bool {
    matches!(
        action,
        Action::Doctor
            | Action::Workspaces
            | Action::Catalog
            | Action::TemplatePreview
            | Action::Init
            | Action::State
            | Action::TeamCall
            | Action::History
            | Action::ActivitySettings
            | Action::ActivityConfig
            | Action::ActivityClear
            | Action::ActivityExport
            | Action::ActivityRecover
            | Action::Tasks
            | Action::Reviews
            | Action::Start
            | Action::Preview
            | Action::Brief
            | Action::Next
            | Action::SchedulePreview
            | Action::Inspect
            | Action::Backup
            | Action::Restore
            | Action::ExportTemplate
            | Action::Skill
            | Action::VerifyPublisher
            | Action::PublisherKeys
            | Action::TrustPublisher
            | Action::RevokePublisher
            | Action::Discover
            | Action::ArchiveSkill
            | Action::ExportSkill
            | Action::SkillTest
            | Action::EvaluateSkill
            | Action::ReviewSkill
            | Action::RestoreSkill
            | Action::Note
            | Action::NoteHistory
            | Action::NoteSummary
            | Action::NotePropose
            | Action::NotePin
            | Action::NoteRemove
            | Action::ExportMemory
            | Action::MemoryFile
            | Action::HandbookShow
            | Action::HandbookSet
            | Action::HandbookRepository
            | Action::Agent
            | Action::Task
            | Action::Claim
            | Action::Release
            | Action::Complete
            | Action::Handoff
            | Action::HandoffsList
            | Action::HandoffsCreate
            | Action::HandoffsUpdate
            | Action::HandoffsReport
            | Action::HandoffsOpen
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
            | Action::Ack
            | Action::PauseAll
            | Action::Resume
            | Action::Emergency
            | Action::Budget
            | Action::Schedule
            | Action::Unschedule
            | Action::Cancel
            | Action::Edit
            | Action::DraftHistory
            | Action::Result
            | Action::Decide
            | Action::Receipt
            | Action::Grant
            | Action::Permission
            | Action::ApprovalMode
            | Action::GitPlan
            | Action::GitCheckout
            | Action::GitStage
            | Action::GitDiff
            | Action::GitCommit
            | Action::GitReconcile
            | Action::GitHandoff
            | Action::SpendEntry
            | Action::SpendView
            | Action::UsageReport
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
            | Action::SpendPreview
            | Action::SpendReconcile
            | Action::SpendConfig
            | Action::SpendReserve
            | Action::SpendSettle
            | Action::SpendRelease
            | Action::CodexStatus
            | Action::CodexLogin
            | Action::CodexLogout
            | Action::CodexConnect
            | Action::ClaudeLaunch
            | Action::Connect
            | Action::Disconnect
            | Action::IdentifyCli
            | Action::ProviderModels
            | Action::McpProfile
            | Action::McpPreview
            | Action::McpEcho
            | Action::LocalSlotPreview
            | Action::LocalSlotGrant
            | Action::LocalSlotRevoke
            | Action::SupervisedPreview
            | Action::Supervise
            | Action::PostList
            | Action::Revoke
            | Action::WorkerStop
            | Action::WorkerStatus
            | Action::FlowCreate
            | Action::FlowCancel
            | Action::FlowAdvance
            | Action::PostCreate
            | Action::PostConfirm
            | Action::PostEdit
            | Action::PostDecide
            | Action::PostReceipt
            | Action::PostMetrics
            | Action::PostReport
    )
}
fn lock(root: &std::path::Path, name: &str) -> Answer<Option<File>> {
    let f = File::options()
        .create(true)
        .truncate(false)
        .write(true)
        .open(root.join(name))
        .map_err(err)?;
    match f.try_lock() {
        Ok(()) => Ok(Some(f)),
        Err(std::fs::TryLockError::WouldBlock) => Ok(None),
        Err(e) => Err(err(e)),
    }
}
// The v1 success body is untagged. Select the payload type from the
// in-flight request after verifying the frame ID, never by shape guessing.
#[derive(Serialize)]
#[serde(untagged)]
enum Completion {
    Info(HostInfo),
    Command(Reply),
    Tick(responses::Tick),
    Drained,
}

#[derive(Clone, Copy)]
enum Pending {
    Info,
    Command(Expected),
    Tick,
    Drained,
}
impl Pending {
    fn for_operation(op: &Operation) -> Self {
        match op {
            Operation::Info => Self::Info,
            Operation::Call(q) => Self::Command(Expected::for_command(&q.command)),
            Operation::Register(_, _) => {
                Self::Command(Expected::for_command(&DeskCommand::WorkerStart {
                    id: String::new(),
                }))
            }
            Operation::Tick(_) => Self::Tick,
            Operation::TickAll => Self::Drained,
        }
    }
    fn receive(self, id: &str, frame: Frame<Result<Value, Fault>>) -> Result<Completion, Fault> {
        if frame.version != 1 || frame.id != id {
            return Err(Fault::new(FaultCode::InvalidResponse));
        }
        let value = frame.body?;
        let typed = self.decode(value.clone())?;
        // Serde supports positional struct arrays. The broker wire format
        // requires named objects and preserves absence vs explicit null.
        if serde_json::to_value(&typed).ok().as_ref() != Some(&value) {
            return Err(Fault::new(FaultCode::InvalidResponse));
        }
        Ok(typed)
    }
    fn decode(self, value: Value) -> Result<Completion, Fault> {
        match self {
            Self::Info => serde_json::from_value(value)
                .map(Completion::Info)
                .map_err(|_| Fault::new(FaultCode::InvalidResponse)),
            Self::Command(expected) => expected.decode(value).map(Completion::Command),
            Self::Tick => serde_json::from_value(value)
                .map(Completion::Tick)
                .map_err(|_| Fault::new(FaultCode::InvalidResponse)),
            Self::Drained if value.is_null() => Ok(Completion::Drained),
            _ => Err(Fault::new(FaultCode::InvalidResponse)),
        }
    }
}
#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct HostInfo {
    pid: u32,
    version: String,
    contract: String,
}
fn info() -> HostInfo {
    HostInfo {
        pid: std::process::id(),
        version: env!("CARGO_PKG_VERSION").into(),
        contract: digest(contracts::bindings()),
    }
}
async fn dispatch(d: &Desk, op: Operation) -> Result<Completion, Fault> {
    match op {
        Operation::Info => Ok(Completion::Info(info())),
        Operation::Call(q) if allowed(q.command.action()) => {
            let w = q.workspace.clone();
            let mut result = d.submit(*q).await?;
            if let Reply::WorkerStatus(status) = &mut result {
                if lock(&d.root, &format!("headless-{w}.local"))?.is_some() {
                    status.worker = None;
                }
                status.broker_pid = Some(std::process::id());
                status.protocol = Some(1);
            }
            Ok(Completion::Command(result))
        }
        Operation::Register(w, id)
            if uuid::Uuid::parse_str(&id).is_ok()
                && slug(&w)
                && lock(&d.root, &format!("headless-{w}.local"))?.is_none() =>
        {
            d.submit(CommandRequest::new(w, DeskCommand::WorkerStart { id }))
                .await
                .map(Completion::Command)
        }
        Operation::Tick(w) => Pending::Tick.decode(d.tick(&w).await?),
        Operation::TickAll => {
            d.tick_all().await;
            Ok(Completion::Drained)
        }
        _ => Err(Fault::new(FaultCode::UnknownAction)),
    }
}
async fn serve(mut pipe: NamedPipeServer, d: Desk) -> Answer<()> {
    let frame: Frame<Operation> = timeout(Duration::from_secs(3), read(&mut pipe, REQUEST))
        .await
        .map_err(|_| "read timeout")??;
    let result = dispatch(&d, frame.body).await;
    timeout(
        Duration::from_secs(5),
        write(
            &mut pipe,
            Frame {
                version: 1,
                id: frame.id,
                body: result,
            },
            REPLY,
        ),
    )
    .await
    .map_err(|_| "write timeout")??;
    // Retain the pipe until the peer has consumed the reply.
    let _ = timeout(Duration::from_secs(2), pipe.read_u8()).await;
    Ok(())
}
async fn listen(
    mut pipe: NamedPipeServer,
    name: String,
    user: String,
    d: Desk,
    _lock: File,
) -> Answer<()> {
    let limit = Arc::new(Semaphore::new(12));
    loop {
        let permit = limit.clone().acquire_owned().await.map_err(err)?;
        pipe.connect().await.map_err(err)?;
        let next = identity::bind(&name, &user, false).map_err(err)?;
        if identity::verify(&pipe, true, &user).is_ok() {
            let service = d.clone();
            tokio::spawn(async move {
                let _permit = permit;
                let _ = serve(pipe, service).await;
            });
        }
        pipe = next;
    }
}
type Host = (Desk, tokio::task::JoinHandle<Answer<()>>);
#[derive(Clone)]
pub struct Local {
    root: PathBuf,
    user: String,
    name: String,
    leader: Arc<Mutex<Option<Host>>>,
    persistent: bool,
}
impl Local {
    pub async fn open() -> Answer<Self> {
        let root = Desk::location()?;
        if !root.is_absolute() || root.to_string_lossy().starts_with(r"\\") {
            return Err("local absolute data root required".into());
        }
        std::fs::create_dir_all(&root).map_err(err)?;
        let user = identity::sid(std::process::id()).map_err(err)?;
        let canonical = root.canonicalize().map_err(err)?;
        let name = format!(
            r"\\.\pipe\AgentDesk-v1-{}",
            digest(format!(
                "{}:{}",
                user,
                canonical.to_string_lossy().to_lowercase()
            ))
        );
        Ok(Self {
            root,
            user,
            name,
            leader: Default::default(),
            persistent: true,
        })
    }
    pub async fn client() -> Answer<Self> {
        let mut local = Self::open().await?;
        local.persistent = false;
        Ok(local)
    }
    async fn route(&self, op: Operation) -> Result<Completion, Fault> {
        for _ in 0..100 {
            let mut guard = self.leader.lock().await;
            if guard.as_ref().is_some_and(|(_, h)| h.is_finished()) {
                *guard = None
            }
            if guard.is_none()
                && let Some(file) = lock(&self.root, "broker.local")?
            {
                if !self.persistent {
                    if matches!(op, Operation::Info) {
                        return Ok(Completion::Info(info()));
                    }
                    if matches!(&op,Operation::Call(q) if q.command.action()==Action::Supervise) {
                        return Err(Fault::new(FaultCode::WorkerRequired));
                    }
                    let service = Desk::at(self.root.clone(), now).await?;
                    // A one-shot process cannot keep a browser tab alive.
                    service.browser_transient();
                    return dispatch(&service, op).await;
                }
                let pipe = identity::bind(&self.name, &self.user, true)
                    .map_err(|_| "broker bind denied")?;
                let d = Desk::at(self.root.clone(), now).await?;
                let handle = tokio::spawn(listen(
                    pipe,
                    self.name.clone(),
                    self.user.clone(),
                    d.clone(),
                    file,
                ));
                *guard = Some((d, handle));
            }
            if let Some((desk, _)) = &*guard {
                let service = desk.clone();
                drop(guard);
                return dispatch(&service, op).await;
            }
            drop(guard);
            let mut pipe = match ClientOptions::new().security_qos_flags(0).open(&self.name) {
                Ok(p) => p,
                Err(e) if matches!(e.raw_os_error(), Some(2 | 231)) => {
                    sleep(Duration::from_millis(30)).await;
                    continue;
                }
                Err(_) => return Err("broker connection refused".into()),
            };
            identity::verify(&pipe, false, &self.user).map_err(|_| "broker identity rejected")?;
            let pending = Pending::for_operation(&op);
            let id = uid();
            // A standalone worker tick may wait for one bounded Codex turn.
            let deadline = if matches!(op, Operation::Tick(_) | Operation::TickAll) {
                120
            } else {
                30
            };
            return timeout(Duration::from_secs(deadline), async {
                write(
                    &mut pipe,
                    Frame {
                        version: 1,
                        id: id.clone(),
                        body: op,
                    },
                    REQUEST,
                )
                .await?;
                let reply: Frame<Result<Value, Fault>> = read(&mut pipe, REPLY)
                    .await
                    .map_err(|_| Fault::new(FaultCode::InvalidResponse))?;
                pending.receive(&id, reply)
            })
            .await
            .map_err(|_| "broker timeout, inspect state before retrying")?;
        }
        Err("broker unavailable".into())
    }
    /// Probe only. An older host may close the connection on an unknown frame.
    /// Never replay a command or acquire a second writer in response.
    pub async fn host_status(&self) -> Result<Value, Fault> {
        let current = info();
        let mut report =
            json!({"protocol":1,"cli_version":current.version,"cli_contract":current.contract});
        match self.route(Operation::Info).await {
            Ok(Completion::Info(host)) => {
                report["mode"] = json!(if host.pid == current.pid {
                    "standalone"
                } else {
                    "broker"
                });
                report["compatible"] = json!(current.contract == host.contract);
                report["host"] = json!(host);
            }
            Err(e) if e.code == FaultCode::InvalidResponse => {
                report["mode"] = json!("unverified");
                report["compatible"] = json!(false);
            }
            Err(e) => return Err(e),
            _ => return Err(Fault::new(FaultCode::InvalidResponse)),
        }
        if report["compatible"] != true {
            report["notice"] = json!(FaultCode::HostMismatch.message());
        }
        Ok(report)
    }
    pub async fn call(&self, q: Request) -> Answer {
        let reply = self.submit(q.try_into()?).await.map_err(|e| e.message)?;
        serde_json::to_value(reply).map_err(err)
    }
    pub async fn submit(&self, q: CommandRequest) -> Result<Reply, Fault> {
        match self.route(Operation::Call(Box::new(q))).await {
            Ok(Completion::Command(reply)) => Ok(reply),
            Err(e)
                if !self.persistent
                    && e.code == FaultCode::InvalidResponse
                    && self
                        .host_status()
                        .await
                        .is_ok_and(|s| s["compatible"] == false) =>
            {
                Err(Fault::new(FaultCode::HostMismatch))
            }
            Err(e) => Err(e),
            _ => Err(Fault::new(FaultCode::InvalidResponse)),
        }
    }
    pub async fn tick(&self, w: &str) -> Result<Value, Fault> {
        match self.route(Operation::Tick(w.into())).await? {
            Completion::Tick(tick) => Ok(json!(tick)),
            _ => Err(Fault::new(FaultCode::InvalidResponse)),
        }
    }
    pub async fn tick_all(&self) {
        let _ = self.route(Operation::TickAll).await;
    }
    pub async fn worker(&self, w: &str) -> Result<Value, Fault> {
        if !self.persistent {
            return Err("worker needs a persistent host".into());
        }
        if !slug(w) {
            return Err("workspace required".into());
        }
        let _lease =
            lock(&self.root, &format!("headless-{w}.local"))?.ok_or("worker already running")?;
        let id = uid();
        self.route(Operation::Register(w.into(), id.clone()))
            .await?;
        loop {
            let status = self
                .submit(CommandRequest::new(w.into(), DeskCommand::WorkerStatus {}))
                .await?;
            if !matches!(status,Reply::WorkerStatus(s) if s.worker.as_ref()==Some(&id)) {
                return Ok(json!("stopped"));
            }
            let _ = self.tick(w).await;
            sleep(Duration::from_secs(2)).await;
        }
    }
}

#[cfg(test)]
mod tests;
