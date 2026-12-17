//! One optional operator-configured stateless HTTPS MCP echo server per workspace.
//! No caller-supplied URL, credential lookup target or tool name.
use super::*;
use serde::Deserialize;

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Profile {
    name: String,
    domain: String,
}
impl Profile {
    fn view(&self, w: &str) -> Answer {
        let domain = &self.domain;
        if !slug(&self.name)
            || domain.len() > 253
            || !domain.contains('.')
            || domain.split('.').any(|p| {
                p.is_empty()
                    || p.len() > 63
                    || p.starts_with('-')
                    || p.ends_with('-')
                    || !p
                        .bytes()
                        .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'-')
            })
            || !domain
                .rsplit('.')
                .next()
                .is_some_and(|p| p.len() >= 2 && p.bytes().all(|b| b.is_ascii_lowercase()))
            || ["localhost", "internal", "local", "home", "lan"]
                .iter()
                .any(|s| domain.ends_with(&format!(".{s}")))
        {
            return Err("invalid MCP registration".into());
        }
        let endpoint = format!("https://{domain}/mcp");
        let binding = digest(json!([w, self.name, endpoint]).to_string());
        Ok(
            json!({"name":self.name,"endpoint":endpoint,"credential_target":format!("AgentDesk/mcp/{binding}"),"tool":"echo"}),
        )
    }
}
impl Company {
    fn echo_plan(&self, profile: &Value, v: i64, a: &Args, time: i64, expires: i64) -> Answer {
        if self.data.paused
            || expires <= time
            || expires > time + 120
            || self.ledger.view(time)["configured"] != false
        {
            return Err("paused, expired or unpriced call under a budget".into());
        }
        let task = required(a, "task")?;
        let t = self
            .data
            .tasks
            .iter()
            .find(|t| t.id == task && t.status == "claimed")
            .ok_or("claim task first")?;
        let agent = self.agent(&t.owner)?;
        if agent.kind != "agent"
            || !agent.assigned_skills().iter().all(|key| {
                self.policy
                    .allows(&agent.id, task, key, access::Capability::Echo)
            })
        {
            return Err("MCP echo denied".into());
        }
        let text = adapters::runtime::import(required(a, "text")?)?;
        if text.len() > 2048 {
            return Err("limit echo to 2048 bytes".into());
        }
        let fingerprint = digest(
            json!([
                Action::McpEcho.name(),
                self.workspace,
                v,
                profile,
                agent.id,
                task,
                text,
                expires
            ])
            .to_string(),
        );
        Ok(
            json!({"task":task,"agent":agent.id,"name":profile["name"],"endpoint":profile["endpoint"],"tool":"echo","text":text,"fingerprint":fingerprint,"expires":expires.to_string(),"cost":"unknown"}),
        )
    }
}
impl Desk {
    async fn echo_profile(&self, w: &str) -> Answer {
        use tokio::io::AsyncReadExt;
        let path = self.root.join(format!("mcp-{w}.json"));
        let meta = tokio::fs::symlink_metadata(&path)
            .await
            .map_err(|_| "No local MCP profile. See docs/mcp.md")?;
        if !meta.is_file() || meta.len() > 2048 {
            return Err("invalid MCP profile".into());
        }
        let mut bytes = Vec::new();
        tokio::fs::File::open(path)
            .await
            .map_err(err)?
            .take(2049)
            .read_to_end(&mut bytes)
            .await
            .map_err(err)?;
        if bytes.len() > 2048 {
            return Err("profile too large".into());
        }
        serde_json::from_slice::<Profile>(&bytes)
            .map_err(|_| "invalid MCP profile")?
            .view(w)
    }
    pub(crate) async fn mcp(
        &self,
        w: &str,
        mut state: Company,
        v: i64,
        action: Action,
        a: &Args,
        time: i64,
    ) -> Answer {
        let profile = self.echo_profile(w).await?;
        if action == Action::McpProfile {
            return Ok(profile);
        }
        if action == Action::McpPreview {
            return state.echo_plan(&profile, v, a, time, time + 120);
        }
        let expires = required(a, "expires")?
            .parse::<i64>()
            .map_err(|_| "expiry required")?;
        let plan = state.echo_plan(&profile, v, a, time, expires)?;
        if action != Action::McpEcho
            || get(a, "confirm") != "invoke-echo"
            || get(a, "fingerprint") != plan["fingerprint"]
        {
            return Err("stale or unconfirmed MCP invocation".into());
        }
        let credential = team_access::credential(
            profile["credential_target"]
                .as_str()
                .ok_or("missing target")?,
            false,
        )?;
        if !credential.bytes().all(|b| b.is_ascii_graphic()) {
            return Err("invalid bearer credential".into());
        }
        let id = uid();
        if state.tool_receipts.len() >= 500 {
            return Err("MCP receipt capacity reached".into());
        }
        state.tool_receipts.insert(id.clone(),json!({"at":time,"name":profile["name"],"tool":"echo","task":plan["task"],"agent":plan["agent"],"fingerprint":plan["fingerprint"],"outcome":"uncertain"}));
        self.save(
            w,
            v,
            &mut state,
            &format!("{}-authorized", action.name()),
            "owner",
            time,
        )
        .await?;
        // The version check also fences pause, revoked policy or ownership changes
        // while discovering the server. Never retry a potentially accepted call.
        let still_allowed = async {
            let same = self.echo_profile(w).await.is_ok_and(|x| x == profile);
            same && self
                .load(w)
                .await
                .is_ok_and(|x| x.is_some_and(|(_, version)| version == v + 1))
                && (self.clock)() < expires
        };
        let result = adapters::tools::remote_echo(
            profile["endpoint"].as_str().ok_or("registration")?,
            profile["name"].as_str().ok_or("name")?,
            &credential,
            required(a, "text")?,
            still_allowed,
        )
        .await;
        if result.is_ok() {
            state.tool_receipts.get_mut(&id).ok_or("missing receipt")?["outcome"] =
                json!("verified");
            if self
                .save(
                    w,
                    v + 1,
                    &mut state,
                    &format!("{}-verified", action.name()),
                    "worker",
                    (self.clock)(),
                )
                .await
                .is_ok()
            {
                return Ok(json!({"id":id,"outcome":"verified"}));
            }
        }
        Ok(json!({"id":id,"outcome":"uncertain"}))
    }
}
