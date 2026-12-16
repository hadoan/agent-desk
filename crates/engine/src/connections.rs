//! A supervised draft is a separate operation on a manual handoff. The
//! scheduler has no route to this use case. Unknown outcomes are never retried.
use super::*;
use adapters::restricted::Restricted;
use adapters::runtime::Draft;
const ISOLATED: &str = "wasm-v1";
static SLOTS: tokio::sync::Semaphore = tokio::sync::Semaphore::const_new(2);
use adapters::{
    cli::Cli,
    runtime::{Destination, Progress, Provider},
};
use serde::{Deserialize, Serialize};
#[derive(Serialize, Deserialize, Clone)]
pub struct Connection {
    provider: String,
    model: String,
    revision: String,
}
fn provider(name: &str) -> Answer<Provider> {
    match name {
        "ollama" => Ok(Provider::Ollama),
        "lm-studio" => Ok(Provider::LmStudio),
        _ => Err("only explicit loopback connections supported".into()),
    }
}
fn destination(name: &str) -> Answer<&'static str> {
    if name == ISOLATED {
        return Ok("local / WebAssembly draft v1 / no host imports");
    }
    match provider(name)? {
        Provider::Ollama => Ok("http://127.0.0.1:11434/api/chat"),
        Provider::LmStudio => Ok("http://127.0.0.1:1234/v1/chat/completions"),
        _ => Err("unsupported destination".into()),
    }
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
        let id = required(a, "agent")?;
        let agent = self.agent(id)?;
        if agent.kind != "agent" || agent.runtime != "manual" {
            return Err("choose an active Manual agent".into());
        }
        let name = required(a, "provider")?;
        let model = required(a, "model")?;
        let isolated = name == ISOLATED;
        if isolated {
            if get(a, "confirm") != "pin-local"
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
        if (!isolated && get(a, "confirm") != "unknown-destination")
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
        self.connections.insert(
            id.into(),
            Connection {
                provider: name.into(),
                model: model.into(),
                revision: uid(),
            },
        );
        Ok(())
    }
    fn proposal(&self, id: &str) -> Answer<Value> {
        let r = self
            .data
            .runs
            .iter()
            .find(|r| r.id == id && r.status == "manual")
            .ok_or("manual handoff required")?;
        if self.data.paused
            || self.scheduled.contains(id)
            || self.agent(&r.agent)?.runtime != "manual"
            || !self
                .data
                .tasks
                .iter()
                .any(|t| t.id == r.task && t.status == "claimed" && t.owner == r.agent)
        {
            return Err("manual run invalidated".into());
        }
        self.authorize_result(r, "result")?;
        let agent = self.agent(&r.agent)?;
        if !self.policy.allows(
            &r.agent,
            &r.task,
            &agent.skill,
            access::Capability::Supervised,
        ) {
            return Err("supervised drafting disabled".into());
        }
        self.verify_source(&Args::from([("agent".into(), r.agent.clone())]))?;
        if self.pins.get(id) != Some(&self.revision(&agent.skill)?.digest)
            || self.bindings.get(id) != Some(&agent.skill)
        {
            return Err("skill binding changed".into());
        }
        let connection = self
            .connections
            .get(&r.agent)
            .ok_or("register a connection first")?;
        let endpoint = destination(&connection.provider)?;
        let local = connection.provider == ISOLATED;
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
        Ok(
            json!({"fingerprint":fingerprint,"input":r.input,"destination":endpoint,"provider":connection.provider,"model":connection.model,"processing":if local{"local only"}else{"unknown"},"cost":if local{"no provider fee"}else{"unknown"},"tools":[],"isolation":if local{"no filesystem, network, processes or environment"}else{"external endpoint"}}),
        )
    }
    pub fn preview_supervised(&self, id: &str, time: i64) -> Answer {
        self.preview_until(id, time, time + 300)
    }
    fn preview_until(&self, id: &str, time: i64, expires: i64) -> Answer {
        if !self.context_valid(id, time) {
            return Err("context expired, request a new run".into());
        }
        let mut plan = self.proposal(id)?;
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
        if plan["fingerprint"] != required(a, "fingerprint")? {
            return Err("stale authorization".into());
        }
        Ok(plan)
    }
}
impl Desk {
    pub(crate) async fn supervise(
        &self,
        w: &str,
        mut state: Company,
        v: i64,
        a: &Args,
        time: i64,
    ) -> Answer {
        let preview = state.authorize_supervised(a, time)?;
        let id = required(a, "id")?.to_owned();
        let r = state
            .data
            .runs
            .iter()
            .find(|r| r.id == id)
            .ok_or("unknown run")?;
        let connection = state.connections[&r.agent].clone();
        let input = r.input.clone();
        // Acquire capacity before accepting the decision. Verify the actual bytes
        // without executing any guest code before committing the attempt.
        let local = connection.provider == ISOLATED;
        let guest = if local {
            let permit = SLOTS.try_acquire().map_err(|_| "restricted host busy")?;
            let bytes = required(a, "module")?.to_owned();
            let pin = connection.model.clone();
            let host = tokio::task::spawn_blocking(move || Restricted::verify(&bytes, &pin))
                .await
                .map_err(err)??;
            state.authorize_supervised(a, (self.clock)())?;
            Some((permit, host))
        } else {
            provider(&connection.provider)?
                .authorize(&connection.model, None, Destination::RemoteAllowed)
                .map_err(|_| "invalid session")?;
            None
        };
        let r = state
            .data
            .runs
            .iter_mut()
            .find(|r| r.id == id)
            .ok_or("unknown run")?;
        r.status = "supervising".into();
        r.attempt += 1;
        let number = r.attempt;
        let mut attempt = execution::Attempt::start(r, time, state.pins[&id].clone());
        attempt.runtime = format!("{} / {}", connection.provider, connection.model);
        state.attempts.push(attempt);
        state.leases.insert(id.clone(), time + 105);
        state.transmissions.insert(id.clone(),json!({"fingerprint":preview["fingerprint"],"provider":connection.provider,"model":connection.model,"destination":preview["destination"],"at":time,"outcome":if local{"no external effects"}else{"uncertain"}}));
        self.save(w, v, &mut state, "supervised-authorized", "owner", time)
            .await?;
        let service = self.clone();
        let workspace = w.to_owned();
        tokio::spawn(async move {
            let w = &workspace;
            let (cancel, rx) = tokio::sync::watch::channel(false);
            let mut received = 0;
            let result = {
                let work = async {
                    if let Some((permit, host)) = guest {
                        let text = tokio::task::spawn_blocking(move || {
                            let _permit = permit;
                            host.draft(&input, || *rx.borrow() || rx.has_changed().is_err())
                        })
                        .await
                        .map_err(|_| "restricted host stopped".to_string())??;
                        received = text.len();
                        return Ok::<Draft, String>(Draft {
                            text,
                            input_tokens: None,
                            output_tokens: None,
                        });
                    }
                    let session = provider(&connection.provider)?
                        .authorize(&connection.model, None, Destination::RemoteAllowed)
                        .map_err(|_| "invalid session")?;
                    session
                        .generate(&input, rx, |progress| {
                            if let Progress::Received(n) = progress {
                                received = n
                            }
                        })
                        .await
                        .map_err(|_| "provider interrupted".to_string())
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
            match result {
                Ok(output) if valid && now < time + 105 => {
                    draft(w, r, output.text, now);
                    attempt.tokens = output
                        .input_tokens
                        .zip(output.output_tokens)
                        .and_then(|(a, b)| a.checked_add(b));
                    let _ = attempt.finish(now, execution::Outcome::Succeeded);
                    state.transmissions.get_mut(&id).unwrap()["outcome"] = json!("draft");
                }
                failure if local => {
                    r.status = "failed".into();
                    let _ = attempt.finish(now, execution::Outcome::Failed);
                    state.transmissions.get_mut(&id).unwrap()["outcome"] =
                        json!(failure.err().unwrap_or_else(|| "expired context".into()));
                }
                _ => {
                    r.status = "needs_reconciliation".into();
                    let _ = attempt.finish(now, execution::Outcome::Interrupted);
                }
            }
            state.transmissions.get_mut(&id).unwrap()["received_bytes"] = json!(received);
            let _ = service
                .save(w, v, &mut state, "supervised-result", "worker", now)
                .await;
        });
        Ok(json!({"id":a["id"],"status":"supervising"}))
    }
}
