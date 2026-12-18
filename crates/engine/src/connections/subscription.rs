//! Subscription access is scoped to the current workspace and Windows user.
//! The official CLI owns authentication. No token is exposed to Agent Desk.
use super::*;
use adapters::codex::{self, Codex};
use std::path::Path;

pub(super) const CODEX: &str = "codex";
pub(crate) const DESTINATION: &str = "OpenAI / Codex CLI / ChatGPT subscription";

fn valid_pin(pin: &str) -> bool {
    pin.len() == 64
        && pin
            .bytes()
            .all(|b| b.is_ascii_hexdigit() && !b.is_ascii_uppercase())
}

fn login_command(path: &str, home: &Path) -> Answer<String> {
    let literal = |s: &str| -> Answer<String> {
        if s.chars()
            .any(|c| c.is_control() || matches!(c, '\u{2018}'..='\u{201f}'))
        {
            return Err("invalid Codex directory".into());
        }
        Ok(format!("'{}'", s.replace('\'', "''")))
    };
    let executable = literal(path)?;
    let dir = literal(home.to_str().ok_or("invalid Codex directory")?)?;
    Ok(format!(
        r#"& {{
    $previous = $env:CODEX_HOME
    try {{
        $env:CODEX_HOME = {dir}
        & {executable} -c 'forced_login_method="chatgpt"' -c 'cli_auth_credentials_store="keyring"' login
    }} finally {{
        $env:CODEX_HOME = $previous
    }}
}}"#
    ))
}

impl Desk {
    fn codex_home(&self, workspace: &str) -> Answer<PathBuf> {
        if !slug(workspace) {
            return Err("select a valid workspace".into());
        }
        let dir = self.root.join(format!("codex-{workspace}.local"));
        match std::fs::create_dir(&dir) {
            Ok(()) => {}
            Err(e) if e.kind() == std::io::ErrorKind::AlreadyExists => {}
            Err(_) => return Err("codex unavailable".into()),
        }
        let meta = dir.symlink_metadata().map_err(|_| "codex unavailable")?;
        if !meta.is_dir() || meta.is_symlink() {
            return Err("codex unavailable".into());
        }
        #[cfg(windows)]
        {
            use std::os::windows::fs::MetadataExt;
            if meta.file_attributes() & 0x400 != 0 {
                return Err("codex unavailable".into());
            }
        }
        Ok(dir)
    }

    pub(crate) async fn codex_status(&self, w: &str) -> Answer {
        let home = self.codex_home(w)?;
        tokio::task::spawn_blocking(move || {
            let Ok(s) = codex::status(&home) else {
                return Ok(json!({"available":false,"authenticated":false,"path":"","version":"","sha256":"","login_command":""}));
            };
            let command = if s.authenticated { String::new() } else { login_command(&s.path, &home)? };
            Ok(json!({"available":true,"authenticated":s.authenticated,"path":s.path,"version":s.version,"sha256":s.sha256,"login_command":command}))
        }).await.map_err(err)?
    }

    pub(crate) async fn codex_login(&self, w: &str, a: &Args) -> Answer {
        let pin = required(a, "sha256")?.to_owned();
        if get(a, "confirm") != "sign-in" || !valid_pin(&pin) {
            return Err("approval required".into());
        }
        let home = self.codex_home(w)?;
        tokio::task::spawn_blocking(move || codex::login(&home, &pin))
            .await
            .map_err(err)?
            .map_err(|_| "codex unavailable")?;
        Ok(json!({"ok":true}))
    }

    pub(crate) async fn codex_logout(
        &self,
        w: &str,
        mut state: Company,
        version: i64,
        a: &Args,
    ) -> Answer {
        let pin = required(a, "sha256")?.to_owned();
        if get(a, "confirm") != "sign-out" || !valid_pin(&pin) {
            return Err("approval required".into());
        }
        if state
            .data
            .runs
            .iter()
            .any(|r| r.runtime == CODEX && r.status == "supervising")
        {
            return Err("worker already running".into());
        }
        let home = self.codex_home(w)?;
        let logout = tokio::task::spawn_blocking(move || codex::prepare_logout(&home, &pin))
            .await
            .map_err(err)?
            .map_err(|_| "codex unavailable")?;
        // Expire existing send decisions before changing the credential. Even
        // if logout is interrupted an old preview must not survive an account switch.
        if state.invalidate_codex_previews() {
            self.save(
                w,
                version,
                &mut state,
                "codex-signout-requested",
                "owner",
                (self.clock)(),
            )
            .await?;
        }
        tokio::task::spawn_blocking(logout)
            .await
            .map_err(err)?
            .map_err(|_| "codex unavailable")?;
        Ok(json!({"ok":true}))
    }

    pub(super) async fn prepare_codex(&self, w: &str, pin: &str, model: &str) -> Answer<Codex> {
        if !valid_pin(pin) || !codex::valid_model(model) || memory::contains_credential(model) {
            return Err("invalid Codex settings".into());
        }
        let home = self.codex_home(w)?;
        let pin = pin.to_owned();
        let model = model.to_owned();
        tokio::task::spawn_blocking(move || Codex::prepare(&home, &pin, &model))
            .await
            .map_err(err)?
            .map_err(|_| "codex unavailable".into())
    }

    // Only the owner path calls this. Apply the member edit and binding in a
    // single fenced save. A failed check cannot erase an earlier registration.
    pub(crate) async fn codex_registration(
        &self,
        state: &mut Company,
        action: Action,
        a: &Args,
    ) -> Answer<()> {
        let edit = action == Action::Agent;
        let id = required(a, if edit { "id" } else { "agent" })?;
        let model = get(a, if edit { "codex_model" } else { "model" });
        let pin = get(a, if edit { "codex_sha256" } else { "sha256" });
        let explicit = a.contains_key("codex_model") || a.contains_key("codex_sha256");
        if edit && get(a, "runtime") != CODEX {
            if explicit {
                return Err("invalid Codex settings".into());
            }
            return Ok(());
        }
        if edit {
            if get(a, "kind") != "agent" {
                return Err("invalid Codex agent".into());
            }
            if get(a, "status") != "active" {
                if !state.agent(id).is_ok_and(|x| x.runtime == CODEX) {
                    return Err("invalid Codex agent".into());
                }
                return Ok(());
            }
            if !explicit && state.agent(id).is_ok_and(|x| x.runtime == CODEX) {
                state.codex_binding(id)?;
                return Ok(());
            }
        } else if state.agent(id)?.kind != "agent" {
            return Err("invalid Codex agent".into());
        }
        state.check_switch(id)?;
        let _verified = self.prepare_codex(&state.workspace, pin, model).await?;
        state.bind_codex(id, pin, model);
        if !edit {
            state
                .data
                .agents
                .iter_mut()
                .find(|x| x.id == id)
                .ok_or("unknown agent")?
                .runtime = CODEX.into();
        }
        Ok(())
    }
}

impl Company {
    pub(super) fn invalidate_codex_previews(&mut self) -> bool {
        let mut changed = false;
        for binding in self
            .connections
            .values_mut()
            .filter(|c| c.provider == CODEX)
        {
            binding.revision = uid();
            changed = true;
        }
        changed
    }

    pub(crate) fn check_switch(&self, id: &str) -> Answer<()> {
        if self.data.runs.iter().any(|r| r.agent == id && live(r))
            || self
                .data
                .schedules
                .iter()
                .any(|s| s.agent == id && s.enabled)
        {
            return Err("runtime in use".into());
        }
        Ok(())
    }
    pub(super) fn bind_codex(&mut self, id: &str, pin: &str, model: &str) {
        self.clear_slots(id);
        self.connections.insert(
            id.into(),
            Connection {
                provider: CODEX.into(),
                model: model.into(),
                revision: uid(),
                sha256: Some(pin.into()),
                path: None,
                effort: None,
                auth: None,
            },
        );
    }
    pub(crate) fn codex_binding(&self, id: &str) -> Answer<&Connection> {
        self.connections
            .get(id)
            .filter(|c| {
                c.provider == CODEX
                    && c.sha256.as_deref().is_some_and(valid_pin)
                    && codex::valid_model(&c.model)
            })
            .ok_or_else(|| "codex unavailable".into())
    }
}
