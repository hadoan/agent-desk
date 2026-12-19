//! A supervised draft is a separate operation on a manual handoff. The
//! scheduler has no route to this use case. Unknown outcomes are never retried.
mod subscription;
#[cfg(test)]
mod tests;
use super::*;
use adapters::restricted::Restricted;
use adapters::runtime::Draft;
use subscription::CODEX;
const NATIVE: &str = "native-v1";
const CLAUDE: &str = "claude";
const CLAUDE_DESTINATION: &str = "Anthropic / Claude Code CLI / API billing";
const CLAUDE_ACCOUNT_DESTINATION: &str = "Anthropic / Claude Code CLI / Claude account";
const SIGN_IN: &str = "sign-in";
const ANTHROPIC: &str = "anthropic";
fn claude_model(model: &str) -> bool {
    model.starts_with("claude-")
        && model.len() > 7
        && model.len() <= 128
        && model
            .bytes()
            .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || matches!(b, b'-' | b'.'))
        && !memory::contains_credential(model)
}
const ISOLATED: &str = "wasm-v1";
static SLOTS: tokio::sync::Semaphore = tokio::sync::Semaphore::const_new(2);
use adapters::{
    cli::Cli,
    runtime::{Destination, Progress, Provider},
};
use serde::{Deserialize, Serialize};
#[derive(Serialize, Deserialize, Clone)]
pub struct Connection {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    path: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    effort: Option<String>,
    /// `sign-in` uses the Claude account of the Windows user. Absent means
    /// the workspace API key.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    auth: Option<String>,
    provider: String,
    model: String,
    revision: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    sha256: Option<String>,
}
impl Connection {
    fn signed_in(&self) -> bool {
        self.provider == CLAUDE && self.auth.as_deref() == Some(SIGN_IN)
    }
    fn prepare_claude(&self) -> Answer<adapters::claude::Claude> {
        adapters::claude::Claude::prepare(
            std::path::Path::new(self.path.as_deref().ok_or("Claude Code path required")?),
            self.sha256.as_deref().ok_or("Claude Code pin required")?,
            &self.model,
            self.effort
                .as_deref()
                .ok_or("Claude Code effort required")?,
        )
    }
}

fn provider(name: &str) -> Answer<Provider> {
    match name {
        "ollama" => Ok(Provider::Ollama),
        "llama-cpp" => Ok(Provider::LlamaCpp),
        "vllm" => Ok(Provider::Vllm),
        "lm-studio" => Ok(Provider::LmStudio),
        ANTHROPIC if cfg!(windows) => Ok(Provider::Anthropic),
        _ => Err("unsupported provider".into()),
    }
}
fn destination(name: &str) -> Answer<&'static str> {
    if name == CLAUDE {
        return Ok(CLAUDE_DESTINATION);
    }
    if name == CODEX {
        return Ok(subscription::DESTINATION);
    }
    if name == NATIVE && cfg!(windows) {
        return Ok("local / Windows LPAC / pinned stdio v1");
    }
    if name == ISOLATED {
        return Ok("local / WebAssembly draft v1 / no host imports");
    }
    Ok(provider(name)?.generation_url())
}
pub async fn discover(a: &Args) -> Answer {
    let name = required(a, "provider")?;
    if get(a, "confirm") != name {
        return Err("confirm selected provider".into());
    }
    let models = provider(name)?
        .discover()
        .await
        .map_err(|e| format!("discovery failed: {e:?}"))?;
    Ok(json!({"models":models,"destination":destination(name)?,"processing":"unknown"}))
}
pub fn identify(a: &Args) -> Answer {
    let cli = match get(a, "provider") {
        "codex" => Cli::Codex,
        "claude" => Cli::Claude,
        "gemini" => Cli::Gemini,
        _ => return Err("unknown CLI".into()),
    };
    let path = std::path::Path::new(required(a, "path")?);
    if path.to_string_lossy().starts_with(r"\\") {
        return Err("local path required".into());
    }
    let hash = cli
        .identify(path)
        .map_err(|_| "select an official native executable")?;
    Ok(
        json!({"binary":cli.binary(),"sha256":hash,"mode":"manual","auth":"unchecked","flags":cli.profile()}),
    )
}
impl Company {
    pub fn connect(&mut self, a: &Args) -> Answer<()> {
        if get(a, "provider") == CLAUDE {
            return self.connect_claude(a);
        }
        if ["path", "sha256", "effort", "auth"]
            .iter()
            .any(|key| a.contains_key(*key))
        {
            return Err("CLI settings require Claude Code".into());
        }
        let id = required(a, "agent")?;
        let agent = self.agent(id)?;
        if agent.kind != "agent" || agent.runtime != "manual" {
            return Err("choose an active Manual agent".into());
        }
        let name = required(a, "provider")?;
        let model = required(a, "model")?;
        let isolated = name == ISOLATED || name == NATIVE && cfg!(windows);
        if isolated {
            if get(a, "confirm")
                != if name == NATIVE {
                    "pin-native"
                } else {
                    "pin-local"
                }
                || model.len() != 64
                || !model
                    .bytes()
                    .all(|b| b.is_ascii_hexdigit() && !b.is_ascii_uppercase())
            {
                return Err("pin the lowercase SHA-256 of a reviewed local module".into());
            }
        } else {
            provider(name)?;
        }
        if name == ANTHROPIC && (!claude_model(model) || get(a, "confirm") != "paid-api-limit") {
            return Err("confirm Anthropic API spending limit and Claude model".into());
        }
        if (!isolated && name != ANTHROPIC && get(a, "confirm") != "unknown-destination")
            || model.len() > 128
            || model.chars().any(char::is_control)
        {
            return Err("verify model and acknowledge possible remote processing".into());
        }
        if self
            .data
            .runs
            .iter()
            .any(|r| r.agent == id && r.status == "supervising")
        {
            return Err("disconnect to cancel the current draft first".into());
        }
        self.clear_slots(id);
        self.connections.insert(
            id.into(),
            Connection {
                provider: name.into(),
                model: model.into(),
                revision: uid(),
                sha256: None,
                path: None,
                effort: None,
                auth: None,
            },
        );
        Ok(())
    }
    pub(crate) async fn launch_claude(&self, id: &str) -> Answer {
        let agent = self.agent(id)?;
        let connection = self
            .connections
            .get(id)
            .filter(|binding| {
                binding.provider == CLAUDE && agent.kind == "agent" && agent.runtime == "manual"
            })
            .ok_or("connect an active agent to Claude Code first")?
            .clone();
        let name = format!("Agent Desk / {} / {}", self.workspace, agent.id);
        tokio::task::spawn_blocking(move || connection.prepare_claude()?.launch(&name))
            .await
            .map_err(err)??;
        Ok(json!({"ok":true}))
    }

    fn connect_claude(&mut self, a: &Args) -> Answer<()> {
        if get(a, "confirm") != "claude-code" {
            return Err("confirm Claude Code connection".into());
        }
        let ids = required(a, "agent")?
            .split(',')
            .collect::<std::collections::BTreeSet<_>>();
        let path = required(a, "path")?;
        let pin = required(a, "sha256")?;
        let model = required(a, "model")?;
        let effort = required(a, "effort")?;
        let auth = match get(a, "auth") {
            "" | "api-key" => None,
            SIGN_IN => Some(SIGN_IN.to_owned()),
            _ => return Err("auth must be api-key or sign-in".into()),
        };
        for id in &ids {
            let agent = self.agent(id)?;
            if agent.kind != "agent" || !matches!(agent.runtime.as_str(), "manual" | "codex") {
                return Err("choose active Manual or Codex agents".into());
            }
            self.check_switch(id)
                .map_err(|error| format!("{id}: {error}"))?;
        }
        adapters::claude::Claude::prepare(std::path::Path::new(path), pin, model, effort)?;
        for agent in &mut self.data.agents {
            if ids.contains(agent.id.as_str()) {
                agent.runtime = "manual".into();
            }
        }
        for id in ids {
            self.clear_slots(id);
            self.connections.insert(
                id.into(),
                Connection {
                    provider: CLAUDE.into(),
                    model: model.into(),
                    sha256: Some(pin.into()),
                    effort: Some(effort.into()),
                    auth: auth.clone(),
                    path: Some(path.into()),
                    revision: uid(),
                },
            );
        }
        Ok(())
    }

    fn proposal(&self, id: &str, time: i64) -> Answer<Value> {
        let r = self
            .data
            .runs
            .iter()
            .find(|r| r.id == id && r.status == "manual")
            .ok_or("manual handoff required")?;
        if self.data.paused
            || self.scheduled.contains(id)
            || !matches!(r.runtime.as_str(), "manual" | "codex")
            || self.agent(&r.agent)?.runtime != r.runtime
            || !self
                .data
                .tasks
                .iter()
                .any(|t| t.id == r.task && t.status == "claimed" && t.owner == r.agent)
        {
            return Err("manual run invalidated".into());
        }
        self.verify_run_methods(r)?;
        let binding = self.bindings.get(id).ok_or("skill binding changed")?;
        if !skill_set::run_ids(r, binding).all(|key| {
            self.policy
                .allows(&r.agent, &r.task, key, access::Capability::Supervised)
        }) {
            return Err("supervised drafting disabled".into());
        }
        let connection = self
            .connections
            .get(&r.agent)
            .ok_or("register a connection first")?;
        let subscription = r.runtime == CODEX;
        self.objective_send(&r.task, time)?;
        if subscription != (connection.provider == CODEX) {
            return Err("runtime mismatch".into());
        }
        if subscription {
            self.codex_binding(&r.agent)?;
            if memory::contains_credential(&r.input) {
                return Err("credential detected in Codex input".into());
            }
        }
        let endpoint = if connection.signed_in() {
            CLAUDE_ACCOUNT_DESTINATION
        } else {
            destination(&connection.provider)?
        };
        let local = connection.provider == ISOLATED;
        let native = connection.provider == NATIVE;
        let fingerprint = digest(
            json!([
                self.workspace,
                id,
                connection,
                endpoint,
                r.input,
                self.policy.view()
            ])
            .to_string(),
        );
        let (processing, cost, isolation) = if connection.provider == ANTHROPIC {
            if !claude_model(&connection.model) || memory::contains_credential(&r.input) {
                return Err("invalid Claude model or sensitive input".into());
            }
            (
                "remote",
                "Anthropic API billing. Up to 1024 output tokens.",
                "Messages API, no tools",
            )
        } else if connection.provider == CLAUDE {
            if memory::contains_credential(&r.input) {
                return Err("sensitive input".into());
            }
            if connection.signed_in() {
                (
                    "remote",
                    "Claude plan usage. Limits or extra usage charges may apply.",
                    "Claude Code print mode with your Claude sign-in. Customizations, built-in tools and MCP disabled. No session persistence. No API key.",
                )
            } else {
                (
                    "remote",
                    "Anthropic API billing. Final cost is unknown.",
                    "Claude Code bare mode. Built-in tools and MCP disabled. No session persistence.",
                )
            }
        } else if subscription {
            (
                "remote",
                "ChatGPT plan usage. Limits or credits may apply.",
                "Codex CLI with ChatGPT sign-in. Ephemeral read-only draft, no enabled agent tools. No API key fallback.",
            )
        } else if local {
            (
                "local only",
                "no provider fee",
                "no filesystem, network, processes or environment",
            )
        } else if native {
            (
                "local only",
                "unknown",
                "Windows LPAC. No network capabilities or child processes. OS resources and private package storage may be available.",
            )
        } else {
            ("unknown", "unknown", "external endpoint")
        };
        let mut preview = json!({
            "fingerprint":fingerprint, "input":r.input, "destination":endpoint,
            "provider":connection.provider, "model":connection.model,
            "processing":processing, "cost":cost, "tools":[], "isolation":isolation
        });
        if let Some(effort) = &connection.effort {
            preview["effort"] = json!(effort);
        }
        Ok(preview)
    }
    // A WebAssembly request needs module bytes that only the owner supplies.
    pub(crate) fn sends_unattended(&self, agent: &str) -> bool {
        self.connections
            .get(agent)
            .is_some_and(|c| c.provider != ISOLATED)
    }
    pub fn preview_supervised(&self, id: &str, time: i64) -> Answer {
        self.preview_until(id, time, time + 300)
    }
    fn preview_until(&self, id: &str, time: i64, expires: i64) -> Answer {
        if !self.context_valid(id, time) {
            return Err("context expired, request a new run".into());
        }
        let mut plan = self.proposal(id, time)?;
        if plan["provider"] != ISOLATED && self.ledger.view(time)["configured"] != false {
            return Err("unknown provider cost cannot satisfy a hard budget".into());
        }
        plan["fingerprint"] = json!(digest(json!([plan["fingerprint"], expires]).to_string()));
        plan["expires"] = json!(expires.to_string());
        Ok(plan)
    }
    pub fn authorize_supervised(&self, a: &Args, time: i64) -> Answer {
        let expires = required(a, "expires")?
            .parse::<i64>()
            .map_err(|_| "expiry required")?;
        if expires <= time || expires > time + 300 || get(a, "confirm") != "send-once" {
            return Err("expired or unconfirmed".into());
        }
        let id = required(a, "id")?;
        let plan = self.preview_until(id, time, expires)?;
        if a.contains_key("module") != (plan["provider"] == ISOLATED) {
            return Err("only WebAssembly requests require a module".into());
        }
        if plan["fingerprint"] != required(a, "fingerprint")? {
            return Err("stale authorization".into());
        }
        Ok(plan)
    }
}
impl Desk {
    pub(crate) async fn prepare_autonomous(&self, state: &Company, id: &str) -> Answer<Dispatch> {
        state.autonomous_preview(id, (self.clock)())?;
        let run = state
            .data
            .runs
            .iter()
            .find(|r| r.id == id)
            .ok_or("unknown run")?;
        let binding = state.codex_binding(&run.agent)?;
        let permit = SLOTS.try_acquire().map_err(|_| "restricted host busy")?;
        let pin = binding.sha256.as_deref().ok_or("codex unavailable")?;
        let codex = self
            .prepare_codex(&state.workspace, pin, &binding.model)
            .await?;
        let preview = state.autonomous_preview(id, (self.clock)())?;
        Ok(Dispatch {
            id: id.into(),
            preview,
            scheduled: false,
            guest: Some((permit, Runner::Codex(codex))),
        })
    }

    pub(crate) async fn supervise(
        &self,
        w: &str,
        state: Company,
        v: i64,
        a: &Args,
        time: i64,
        approval: Option<contracts::responses::ApprovalMode>,
    ) -> Answer {
        let mut preview = state.authorize_supervised(a, time)?;
        if let Some(mode) = approval {
            preview["approval"] = json!(mode);
        }
        let id = required(a, "id")?.to_owned();
        let r = state
            .data
            .runs
            .iter()
            .find(|r| r.id == id)
            .ok_or("unknown run")?;
        let connection = state.connections[&r.agent].clone();

        // Acquire capacity before accepting the decision. Verify the actual bytes
        // without executing any guest code before committing the attempt.
        let local = connection.provider == ISOLATED;
        let guest = if connection.provider == CODEX {
            let permit = SLOTS.try_acquire().map_err(|_| "restricted host busy")?;
            let pin = connection.sha256.as_deref().ok_or("codex unavailable")?;
            let codex = self.prepare_codex(w, pin, &connection.model).await?;
            state.authorize_supervised(a, (self.clock)())?;
            Some((permit, Runner::Codex(codex)))
        } else if connection.provider == CLAUDE {
            let permit = SLOTS.try_acquire().map_err(|_| "restricted host busy")?;
            let cli = tokio::task::spawn_blocking(move || connection.prepare_claude())
                .await
                .map_err(err)??;
            state.authorize_supervised(a, (self.clock)())?;
            Some((permit, Runner::Claude(cli)))
        } else if cfg!(windows) && connection.provider == NATIVE {
            let permit = SLOTS.try_acquire().map_err(|_| "restricted host busy")?;
            let pin = connection.model.clone();
            if pin.len() != 64 || !pin.bytes().all(|b| b.is_ascii_hexdigit()) {
                return Err("invalid pin".into());
            }
            let path = self.root.join(format!("native-{w}-{pin}.exe"));
            let provider = tokio::task::spawn_blocking(move || {
                adapters::tools::Registration::trusted(&path, &pin)
            })
            .await
            .map_err(err)??;
            state.authorize_supervised(a, (self.clock)())?;
            Some((permit, Runner::Native(provider)))
        } else if local {
            let guest =
                load_guest(required(a, "module")?.to_owned(), connection.model.clone()).await?;
            state.authorize_supervised(a, (self.clock)())?;
            Some(guest)
        } else {
            None
        };
        self.dispatch_draft(
            w,
            state,
            v,
            time,
            Dispatch {
                id,
                preview,
                guest,
                scheduled: false,
            },
        )
        .await
    }
    pub(crate) async fn dispatch_draft(
        &self,
        w: &str,
        mut state: Company,
        v: i64,
        time: i64,
        dispatch: Dispatch,
    ) -> Answer {
        let Dispatch {
            id,
            preview,
            guest,
            scheduled,
        } = dispatch;
        let autonomous = preview.get("autonomous").is_some();
        let approval = preview.get("approval").cloned();
        if autonomous {
            state.autonomous_preview(&id, (self.clock)())?;
        }
        // A local CLI can make a remote request. Preserve uncertainty if
        // interrupted, even if the operating system killed its process.
        let local = matches!(&guest, Some((_, Runner::Native(_) | Runner::Portable(_))));
        if !scheduled
            && preview["expires"]
                .as_str()
                .and_then(|s| s.parse::<i64>().ok())
                .is_none_or(|expires| expires <= (self.clock)())
        {
            return Err("expired or unconfirmed".into());
        }
        let r = state
            .data
            .runs
            .iter_mut()
            .find(|r| r.id == id)
            .ok_or("unknown run")?;
        let input = r.input.clone();
        let connection = state.connections[&r.agent].clone();
        if scheduled
            && (!local
                || connection.provider != ISOLATED
                || !state.scheduled.contains(&id)
                || r.status != "queued")
        {
            return Err("invalid local dispatch".into());
        }
        let signed_in = connection.signed_in();
        let key = if matches!(connection.provider.as_str(), ANTHROPIC | CLAUDE) && !signed_in {
            let key = team_access::credential(&format!("AgentDesk/anthropic/{w}"), false)?;
            if !key.starts_with("sk-ant-api") {
                return Err("Anthropic API key required".into());
            }
            Some(key)
        } else {
            None
        };
        if guest.is_none() {
            provider(&connection.provider)?
                .authorize(
                    &connection.model,
                    key.as_ref().map(|k| k.as_str()),
                    Destination::RemoteAllowed,
                )
                .map_err(|_| "invalid session")?;
        }
        r.status = "supervising".into();
        r.attempt += 1;
        let number = r.attempt;
        let mut attempt = execution::Attempt::start(r, time, state.pins[&id].clone());
        attempt.runtime = format!("{} / {}", connection.provider, connection.model);
        state.attempts.push(attempt);
        let lease = if connection.provider == CODEX {
            // Leave time for process teardown and the final durable result.
            adapters::codex::draft_timeout().as_secs() as i64 + 20
        } else if connection.provider == CLAUDE {
            adapters::claude::TIMEOUT.as_secs() as i64 + 20
        } else {
            105
        };
        state.leases.insert(id.clone(), time + lease);
        state.transmissions.insert(id.clone(),json!({"scheduled":scheduled,"fingerprint":preview["fingerprint"],"provider":connection.provider,"model":connection.model,"destination":preview["destination"],"at":time,"outcome":if local{"no external effects"}else{"uncertain"}}));
        if let Some(mode) = &approval {
            state.transmissions.get_mut(&id).unwrap()["approval"] = mode.clone();
        }
        self.save(
            w,
            v,
            &mut state,
            if scheduled {
                "local-slot-consumed"
            } else if autonomous {
                "autonomy-codex-sent"
            } else if approval.is_some() {
                "approval-mode-sent"
            } else {
                "supervised-authorized"
            },
            if scheduled {
                "scheduler"
            } else if autonomous || approval.is_some() {
                "worker"
            } else {
                "owner"
            },
            time,
        )
        .await?;
        let service = self.clone();
        let workspace = w.to_owned();
        let run_id = id.clone();
        let job = tokio::spawn(async move {
            let w = &workspace;
            let (cancel, rx) = tokio::sync::watch::channel(false);
            let signal = StopOnDrop(Default::default());
            let stop = signal.0.clone();
            let mut received = 0;
            let result = {
                let work = async {
                    if let Some((permit, host)) = guest {
                        let cli_key = key;
                        let output = tokio::task::spawn_blocking(move || {
                            let _permit = permit;
                            let text = match host {
                                Runner::Codex(cli) => return cli.draft(&input, &stop),
                                Runner::Claude(cli) => {
                                    let key = match cli_key.as_ref().map(|key| key.as_str()) {
                                        None if !signed_in => {
                                            return Err("Anthropic API key required".into());
                                        }
                                        key => key,
                                    };
                                    return cli.draft(&input, key, &stop);
                                }
                                #[cfg(test)]
                                Runner::Fixture(f) => return f(&input, &stop),
                                Runner::Portable(module) => module
                                    .draft(&input, || *rx.borrow() || rx.has_changed().is_err()),
                                Runner::Native(program) => program.draft(&input, &stop),
                            }?;
                            Ok(Draft {
                                text,
                                input_tokens: None,
                                output_tokens: None,
                                ..Draft::default()
                            })
                        })
                        .await
                        .map_err(|_| "restricted host stopped".to_string())??;
                        received = output.text.len();
                        if matches!(connection.provider.as_str(), CODEX | CLAUDE)
                            && memory::contains_credential(&output.text)
                        {
                            return Err("invalid draft".into());
                        }
                        return Ok::<Draft, String>(output);
                    }
                    let session = provider(&connection.provider)?
                        .authorize(
                            &connection.model,
                            key.as_ref().map(|k| k.as_str()),
                            Destination::RemoteAllowed,
                        )
                        .map_err(|_| "invalid session")?;
                    let output = session
                        .generate(&input, rx, |progress| {
                            if let Progress::Received(n) = progress {
                                received = n
                            }
                        })
                        .await
                        .map_err(|_| "provider interrupted".to_string())?;
                    if key.is_some() && memory::contains_credential(&output.text) {
                        return Err("invalid draft".into());
                    }
                    Ok(output)
                };
                tokio::pin!(work);
                loop {
                    tokio::select! {
                    output=&mut work=>break output,
                    _=tokio::time::sleep(std::time::Duration::from_millis(if local {50}else{300}))=>{
                    let active=service.load(w).await.ok().flatten().is_some_and(|(c,_)|c.data.runs.iter().any(|r|r.id==id&&r.status=="supervising"&&r.attempt==number));
                    if !active{let _=cancel.send(true);return}
                    }
                    }
                }
            };
            // The provider ran exactly once. Retry only the local result save
            // against a fresh snapshot after an unrelated concurrent edit.
            for _ in 0..4 {
                let Ok(Some((mut state, v))) = service.load(w).await else {
                    return;
                };
                let now = (service.clock)();
                let valid = state.context_valid(&id, now);
                let Some(r) = state
                    .data
                    .runs
                    .iter_mut()
                    .find(|x| x.id == id && x.status == "supervising" && x.attempt == number)
                else {
                    return;
                };

                let Some(attempt) = state
                    .attempts
                    .iter_mut()
                    .find(|x| x.run.0 == id && x.number == number)
                else {
                    return;
                };
                if let Ok(output) = &result {
                    attempt.record_usage(output.input_tokens, output.output_tokens);
                    attempt.cache_write = output.cache_write;
                    attempt.cache_read = output.cache_read;
                    for count in [output.cache_write, output.cache_read]
                        .into_iter()
                        .flatten()
                    {
                        attempt.tokens = attempt.tokens.and_then(|total| total.checked_add(count));
                    }
                }
                match &result {
                    // Accept a completed result for as long as the lease runs.
                    // A fixed window discarded slower Claude Code drafts.
                    Ok(output) if valid && now < time + lease => {
                        let text = skill_set::reported(r, output.text.clone(), None)
                            .unwrap_or_else(|_| output.text.clone());
                        draft(w, r, text, now);

                        let _ = attempt.finish(now, execution::Outcome::Succeeded);
                        state.transmissions.get_mut(&id).unwrap()["outcome"] = json!("draft");
                    }
                    failure if local => {
                        r.status = "failed".into();
                        let _ = attempt.finish(now, execution::Outcome::Failed);
                        state.transmissions.get_mut(&id).unwrap()["outcome"] = json!(
                            failure
                                .as_ref()
                                .err()
                                .map(String::as_str)
                                .unwrap_or("expired context")
                        );
                    }
                    _ => {
                        r.status = "needs_reconciliation".into();
                        // Keep provider output and stderr out of the failure
                        // record. A failed local read cannot prove non-delivery.
                        if connection.provider == CODEX {
                            r.text = match result.as_ref().err().map(String::as_str) {
                                Some("codex tool event") => {
                                    "Codex returned a tool event in a text-only turn."
                                }
                                Some("codex turn failed") => "Codex reported a turn failure.",
                                Some("codex response too large") => {
                                    "Codex exceeded the response size limit."
                                }
                                Some("codex incomplete turn") => {
                                    "The Codex stream ended before completion."
                                }
                                Some("invalid Codex response") => {
                                    "Unexpected Codex event or response format."
                                }
                                Some("invalid draft") => {
                                    "The draft failed the sensitive content check."
                                }
                                Some("timeout") => "Codex exceeded the time limit.",
                                Some(_) => "The Codex process was interrupted.",
                                None => "The request context expired or changed during the turn.",
                            }
                            .into();
                        }
                        let _ = attempt.finish(now, execution::Outcome::Interrupted);
                    }
                }
                state.transmissions.get_mut(&id).unwrap()["received_bytes"] = json!(received);
                match service
                    .save(w, v, &mut state, "supervised-result", "worker", now)
                    .await
                {
                    Err(e) if e == "version conflict, refresh and retry" => continue,
                    Ok(()) => {
                        let _ = Box::pin(service.approve_draft(w, &id)).await;
                        return;
                    }
                    _ => return,
                }
            }
        });
        if scheduled || autonomous {
            job.await.map_err(err)?;
            return Ok(json!(if autonomous { "selection" } else { "scheduled" }));
        }
        Ok(json!({"id":run_id,"status":"supervising"}))
    }
}

// An unattended grant is consumed atomically with the upcoming calendar slot.
// Only the exact reviewed input can be used, never a later occurrence.
#[derive(Serialize, Deserialize)]
pub struct Slot {
    agent: String,
    model: String,
    due: i64,
    fingerprint: String,
    module: String,
    expires: i64,
}
struct StopOnDrop(std::sync::Arc<std::sync::atomic::AtomicBool>);
impl Drop for StopOnDrop {
    fn drop(&mut self) {
        self.0.store(true, std::sync::atomic::Ordering::Release);
    }
}
#[cfg(test)]
type Fixture = fn(&str, &std::sync::atomic::AtomicBool) -> Answer<Draft>;
enum Runner {
    Codex(adapters::codex::Codex),
    Claude(adapters::claude::Claude),
    #[cfg(test)]
    Fixture(Fixture),
    Portable(Box<Restricted>),
    Native(adapters::tools::Registration),
}
type Guest = (tokio::sync::SemaphorePermit<'static>, Runner);
pub(crate) struct Dispatch {
    pub id: String,
    preview: Value,
    guest: Option<Guest>,
    scheduled: bool,
}
async fn load_guest(bytes: String, pin: String) -> Answer<Guest> {
    let permit = SLOTS.try_acquire().map_err(|_| "restricted host busy")?;
    let host = tokio::task::spawn_blocking(move || Restricted::verify(&bytes, &pin))
        .await
        .map_err(err)??;
    Ok((permit, Runner::Portable(Box::new(host))))
}
impl Company {
    pub fn clear_slots(&mut self, agent: &str) {
        self.local_slots.retain(|_, g| g.agent != agent)
    }
    pub fn slot_view(&self) -> Value {
        Value::Object(
            self.local_slots
                .iter()
                .map(|(id, g)| {
                    (
                        id.clone(),
                        json!({"agent":g.agent,"model":g.model,"due":g.due}),
                    )
                })
                .collect(),
        )
    }
    fn slot_plan(&mut self, id: &str, time: i64, expires: i64) -> Answer {
        let schedule = self.schedule(id)?.clone();
        let due = *self.due.get(id).ok_or("enable schedule first")?;
        if !schedule.enabled || schedule.task.is_empty() || self.data.paused || time >= due + 300 {
            return Err("active schedule with an explicit task required".into());
        }
        let a = Args::from([
            ("agent".into(), schedule.agent.clone()),
            ("task".into(), schedule.task.clone()),
            (
                "key".into(),
                format!("schedule:{id}:{}:{due}", schedule.revision),
            ),
        ]);
        self.verify_source(&a)?;
        let plan = self.apply(contracts::Action::Preview, &a, time, "owner")?;
        let agent = self.agent(&schedule.agent)?;
        let connection = self
            .connections
            .get(&agent.id)
            .ok_or("pin a local module first")?;
        if agent.runtime != "manual"
            || connection.provider != ISOLATED
            || !agent.assigned_skills().iter().all(|key| {
                self.policy.allows(
                    &agent.id,
                    &schedule.task,
                    key,
                    access::Capability::Supervised,
                )
            })
        {
            return Err("only permitted local modules can use this slot".into());
        }
        let fingerprint = digest(
            json!([
                "allow-next-slot",
                self.workspace,
                schedule,
                due,
                connection,
                plan,
                self.policy.view(),
                expires
            ])
            .to_string(),
        );
        Ok(
            json!({"input":plan["input"],"fingerprint":fingerprint,"expires":expires.to_string(),"agent":agent.id,"task":schedule.task,"model":connection.model,"provider":ISOLATED,"destination":destination(ISOLATED)?,"due":due,"tools":[],"runs":1}),
        )
    }
    pub fn slot_preview(&mut self, a: &Args, time: i64) -> Answer {
        let id = required(a, "id")?;
        let due = *self.due.get(id).ok_or("enable schedule first")?;
        if due <= time || due > time + 7 * 86400 {
            return Err("choose a future slot within seven days".into());
        }
        let mut plan = self.slot_plan(id, time, due.min(time + 300))?;
        plan["fingerprint"] = json!(self.grant_digest(&plan));
        Ok(plan)
    }
    fn grant_digest(&self, plan: &Value) -> String {
        digest(json!([self.slot_epoch, plan["fingerprint"]]).to_string())
    }
    pub async fn slot_change(&mut self, a: &Args, time: i64, revoke: bool) -> Answer<()> {
        let id = required(a, "id")?;
        if revoke {
            self.local_slots.remove(id).ok_or("no grant")?;
            self.slot_epoch = uid();
            return Ok(());
        }
        let expires = required(a, "expires")?
            .parse::<i64>()
            .map_err(|_| "expiry required")?;
        let plan = self.slot_plan(id, time, expires)?;
        let due = self.due[id];
        if expires <= time
            || expires > due
            || expires > time + 300
            || due > time + 7 * 86400
            || get(a, "confirm") != "allow-next-slot"
            || get(a, "fingerprint") != self.grant_digest(&plan)
        {
            return Err("stale or unconfirmed grant".into());
        }
        if self.local_slots.len() >= 8 && !self.local_slots.contains_key(id) {
            return Err("eight local grants already stored".into());
        }
        let module = required(a, "module")?.to_owned();
        let model = plan["model"].as_str().ok_or("model")?.to_owned();
        drop(load_guest(module.clone(), model.clone()).await?);
        self.slot_epoch = uid();
        self.local_slots.insert(
            id.into(),
            Slot {
                agent: self.schedule(id)?.agent.clone(),
                model,
                due,
                fingerprint: plan["fingerprint"].as_str().ok_or("invalid slot")?.into(),
                module,
                expires,
            },
        );
        Ok(())
    }
    pub(crate) async fn take_slot(&mut self, id: &str, time: i64) -> Answer<Dispatch> {
        let slot = self.local_slots.remove(id).ok_or("no grant")?;
        let preview = self.slot_plan(id, time, slot.expires)?;
        if time < slot.due || preview["fingerprint"] != slot.fingerprint {
            return Err("slot changed".into());
        }
        let guest = Some(load_guest(slot.module, slot.model).await?);
        Ok(Dispatch {
            id: String::new(),
            preview,
            guest,
            scheduled: true,
        })
    }
}
