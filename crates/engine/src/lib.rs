mod access;
mod activity;
#[cfg(windows)]
mod broker;
mod connections;
mod domain;
mod engineering;
mod execution;
mod knowledge;
mod mcp;
mod memory;
mod skill_review;
mod spend;
mod store;
mod team_access;
pub mod team_client;
mod worker;
#[cfg(windows)]
pub use broker::Local;
#[cfg(not(windows))]
pub type Local = Desk;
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
    pool: SqlitePool,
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
        let Request {
            workspace: w,
            action: a,
            mut args,
        } = q;
        if args.len() > 40
            || args.iter().map(|(k, v)| k.len() + v.len()).sum::<usize>() > 131072
            || a.len() > 48
        {
            return Err("request too large".into());
        }
        if actor == "owner" {
            match a.as_str() {
                "doctor" => {
                    return Ok(
                        json!({"version":env!("CARGO_PKG_VERSION"),"root":self.root,"schema":4,"native_cleanup":{"startup":self.startup_cleanup,"current":Self::cleanup_native(&self.root).await},"health":self.integrity().await?,"warning":"Optional providers disabled. Select Manual or Demo."}),
                    );
                }
                "workspaces" => return Ok(json!(self.spaces().await?)),
                "catalog" => return Ok(adapters::runtime::catalog()),
                "template-preview" => {
                    return Ok(json!(planning::template(required(&args, "template")?)?));
                }
                _ => {}
            }
        }
        if !slug(&w) {
            return Err("select a valid workspace".into());
        }
        if matches!(
            a.as_str(),
            "connect"
                | "disconnect"
                | "provider-models"
                | "identify-cli"
                | "supervised-preview"
                | "supervise"
                | "local-slot-preview"
                | "local-slot-grant"
                | "local-slot-revoke"
                | "mcp-profile"
                | "mcp-preview"
                | "mcp-echo"
                | "permission"
        ) {
            if actor != "owner" {
                return Err("permission denied".into());
            }
            ProviderCommand::parse(&a, &args)?;
        }
        if a == "start" {
            let ctx = execution::Context {
                workspace: &w,
                actor,
                now: (self.clock)(),
            };
            return execution::RequestRun { fields: &args }
                .execute(ctx, self)
                .await;
        }
        let mut record = self.load(&w).await?;
        let (mut state, v) = match (record.take(), a.as_str()) {
            (None, "init") if actor == "owner" => (Company::create(&w, &args)?, 0),
            (Some(_), "init") => return Err("already exists".into()),
            (Some(x), _) => x,
            _ => return Err("workspace not found".into()),
        };
        let time = (self.clock)();
        if actor != "owner" {
            state.authorize(actor, &a, &args)?;
            if a == "complete" && get(&args, "version") != v.to_string() {
                return Err("stale version".into());
            }
            if a == "tasks" && get(&args, "version") == "true" {
                return Ok(json!({"tasks":state.data.tasks,"version":v.to_string()}));
            }
        }
        match a.as_str() {
            "note-history" => {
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
            "export-memory" => return state.export_memory(&args),
            "memory-file" => {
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
                let path = self.root.join(format!("memory-{w}-{}.{extension}", uid()));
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
            "note-summary" => return state.summary(&args, time),
            "note-remove" | "note" if a == "note-remove" || get(&args, "status") == "deleted" => {
                state.check_removal(&args)?;
                let backup = self.backup(&w, &state).await?;
                state.remove_note(&args)?;
                self.save(&w, v, &mut state, "note-remove", actor, time)
                    .await?;
                return Ok(json!({"removed":required(&args,"id")?,"backup":backup}));
            }
            "export-skill" => {
                let s = state.revision(required(&args, "id")?)?;
                return Ok(
                    json!({"version":1,"id":s.id,"source_digest":s.digest,"files":{"SKILL.md":s.text},"mode":"text-only"}),
                );
            }
            "skill-test" => return state.skill_test(&args),
            "restore-skill" => {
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
            "inspect" => {
                let path = PathBuf::from(required(&args, "path")?);
                return tokio::task::spawn_blocking(move || adapters::git::inspect(&path))
                    .await
                    .map_err(err)?;
            }
            "backup" => return self.backup(&w, &state).await,
            "restore" => {
                if get(&args, "confirm") != w {
                    return Err("confirm workspace slug".into());
                }
                let restored = self.restore(&w, required(&args, "id")?).await?;
                self.backup(&w, &state).await?;
                state = restored;
                state.freeze();
            }
            "activity-settings" | "activity-config" | "activity-clear" | "activity-export"
            | "activity-recover"
                if actor == "owner" =>
            {
                return self.activity(&w, v, &a, &args, time).await;
            }
            "history" => {
                return self
                    .history(&w, get(&args, "before").parse().unwrap_or(i64::MAX))
                    .await;
            }
            "git-plan" | "git-checkout" | "git-stage" | "git-diff" | "git-commit"
            | "git-reconcile" | "git-handoff"
                if actor == "owner" =>
            {
                return self.engineering(&w, state, v, &a, &args, time).await;
            }
            "spend-entry" => return state.ledger.entry(required(&args, "run")?),
            "spend-view" => return Ok(state.ledger.view(time)),
            "provider-models" => return connections::discover(&args).await,
            "identify-cli" => {
                return tokio::task::spawn_blocking(move || connections::identify(&args))
                    .await
                    .map_err(err)?;
            }
            "mcp-profile" | "mcp-preview" | "mcp-echo" if actor == "owner" => {
                return self.mcp(&w, state, v, &a, &args, time).await;
            }
            "local-slot-preview" => return state.slot_preview(&args, time),
            "local-slot-grant" | "local-slot-revoke" if actor == "owner" => {
                state
                    .slot_change(&args, time, a == "local-slot-revoke")
                    .await?;
                self.save(&w, v, &mut state, &a, actor, time).await?;
                return Ok(json!({"updated":true}));
            }
            "supervised-preview" => return state.preview_supervised(required(&args, "id")?, time),
            "supervise" => return self.supervise(&w, state, v, &args, time).await,
            "state" => {
                let mut data = state.view()?;
                data["events"] = self.activity_rows(&w, v.saturating_add(1), 250).await?;
                data["spend"] = state.ledger.view(time);
                return Ok(data);
            }
            "team-call" if actor == "owner" => return self.team_call(args).await,
            "post_list" => return Ok(state.board.post_list()),
            "post_report" if actor == "owner" => return Ok(state.board.pilot(time)),
            "worker-status" => return Ok(json!({"worker":state.worker})),
            "tasks" => return Ok(json!(state.data.tasks)),
            "reviews" => {
                return Ok(json!(
                    state
                        .data
                        .runs
                        .iter()
                        .filter(|x| x.decision == "pending")
                        .collect::<Vec<_>>()
                ));
            }
            "brief" => return Ok(state.brief()),
            "export-template" => {
                return Ok(json!(planning::export_template(
                    &state.data.agents,
                    &state.data.schedules
                )?));
            }
            "next" => {
                return Ok(json!(planning::next(
                    state.schedule(required(&args, "id")?)?,
                    time
                )?));
            }
            "schedule-preview" => {
                let mut slots = vec![];
                for s in &state.data.schedules {
                    for t in planning::preview(s, required(&args, "date")?)? {
                        slots.push(json!({"agent":s.agent,"utc":t.utc,"local":t.local,"brief":t.brief,"enabled":s.enabled}))
                    }
                }
                slots.sort_by_key(|x| x["utc"].as_i64());
                return Ok(json!(slots));
            }
            "skill" => {
                let fields = args.clone();
                let package = tokio::task::spawn_blocking(move || knowledge::package(&fields))
                    .await
                    .map_err(err)??;
                state.import_package(&args, package)?;
            }
            "discover" => {
                let folder = PathBuf::from(required(&args, "path")?);
                return tokio::task::spawn_blocking(move || adapters::skills::discover(&folder))
                    .await
                    .map_err(err)?;
            }
            "archive-skill" => {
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
                let path = tokio::task::spawn_blocking(move || package.archive(&folder))
                    .await
                    .map_err(err)??;
                return Ok(
                    json!({"path":path,"privacy":"Unencrypted package, includes all selected assets"}),
                );
            }
            "preview" => {
                state.verify_source(&args)?;
            }
            "claim" if actor != "owner" => {
                args.insert("agent".into(), actor.into());
            }
            _ => {}
        }
        let result = state.apply(&a, &args, time, actor)?;
        if a != "preview" {
            self.save(&w, v, &mut state, &a, actor, time).await?;
        }
        Ok(result)
    }
}
pub fn correlation() -> String {
    uid()
}
