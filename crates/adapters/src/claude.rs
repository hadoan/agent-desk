#[cfg(windows)]
mod console;

use crate::{
    cli::Cli,
    process::{exchange_for, read_limited},
    runtime::{Draft, import},
};
use std::{
    io::Write,
    path::{Path, PathBuf},
    process::Command,
    sync::atomic::AtomicBool,
    time::Duration,
};

pub const TIMEOUT: Duration = Duration::from_secs(180);

pub fn valid_model(model: &str) -> bool {
    matches!(model, "opus" | "sonnet" | "haiku")
        || model.starts_with("claude-")
            && model.len() <= 80
            && model
                .bytes()
                .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == b'-')
}

pub fn valid_effort(effort: &str) -> bool {
    matches!(effort, "low" | "medium" | "high" | "max")
}

pub struct Claude {
    path: PathBuf,
    pin: String,
    model: String,
    effort: String,
}

impl Claude {
    pub fn prepare(path: &Path, pin: &str, model: &str, effort: &str) -> Result<Self, String> {
        if !cfg!(windows)
            || !valid_model(model)
            || !valid_effort(effort)
            || path.to_string_lossy().starts_with(r"\\")
            || Cli::Claude.identify(path).ok().as_deref() != Some(pin)
        {
            return Err("invalid or changed Claude Code executable or settings".into());
        }
        Ok(Self {
            path: path.into(),
            pin: pin.into(),
            model: model.into(),
            effort: effort.into(),
        })
    }

    #[cfg(windows)]
    fn interactive_command(&self, name: &str, directory: &Path) -> Command {
        let mut command = Command::new(&self.path);
        command
            .current_dir(directory)
            .env_clear()
            .args([
                "--safe-mode",
                "--model",
                &self.model,
                "--effort",
                &self.effort,
                "--name",
                name,
            ])
            .args([
                "--tools",
                "",
                "--strict-mcp-config",
                "--mcp-config",
                r#"{"mcpServers":{}}"#,
                "--settings",
                r#"{"disableAllHooks":true}"#,
            ]);
        // Keep the user's Claude configuration and OS login environment. API
        // keys, OAuth token overrides and alternate provider variables stay out.
        for key in [
            "SystemRoot",
            "WINDIR",
            "USERPROFILE",
            "APPDATA",
            "LOCALAPPDATA",
            "HOMEDRIVE",
            "HOMEPATH",
            "HOME",
            "PATH",
            "PATHEXT",
            "ProgramFiles",
            "ProgramData",
            "TEMP",
            "TMP",
            "CLAUDE_CONFIG_DIR",
        ] {
            if let Some(value) = std::env::var_os(key) {
                command.env(key, value);
            }
        }
        command
    }

    #[cfg(windows)]
    pub fn launch(self, name: &str) -> Result<(), String> {
        let directory = tempfile::Builder::new()
            .prefix("agentdesk-claude-")
            .tempdir()
            .map_err(|_| "Claude Code work directory unavailable")?;
        let command = self.interactive_command(name, directory.path());
        console::spawn(&command, directory)
            .map_err(|_| "Could not open Claude Code terminal".into())
    }

    #[cfg(not(windows))]
    pub fn launch(self, _: &str) -> Result<(), String> {
        Err("Interactive Claude Code launcher requires Windows".into())
    }

    pub fn draft(self, input: &str, key: &str, stop: &AtomicBool) -> Result<Draft, String> {
        let input = import(input)?;
        let scratch = tempfile::tempdir().map_err(|_| "Claude Code work directory unavailable")?;
        let mut command = Command::new(&self.path);
        command
            .args(Cli::Claude.profile())
            .args(["--model", &self.model, "--effort", &self.effort])
            .args([
                "--setting-sources",
                "",
                "--mcp-config",
                r#"{"mcpServers":{}}"#,
                "--settings",
                r#"{"disableAllHooks":true}"#,
            ])
            .current_dir(scratch.path())
            .env_clear()
            .env("CLAUDE_CONFIG_DIR", scratch.path())
            .env("TEMP", scratch.path())
            .env("TMP", scratch.path())
            .env("DISABLE_AUTOUPDATER", "1")
            .env("DISABLE_TELEMETRY", "1")
            .env("ANTHROPIC_API_KEY", key);
        for name in ["USERPROFILE", "APPDATA", "LOCALAPPDATA", "HOME"] {
            command.env(name, scratch.path());
        }
        for name in ["SystemRoot", "WINDIR"] {
            if let Some(value) = std::env::var_os(name) {
                command.env(name, value);
            }
        }
        if Cli::Claude.identify(&self.path).ok().as_deref() != Some(&self.pin) {
            return Err("Claude Code executable changed".into());
        }
        exchange_for(
            &mut command,
            stop,
            TIMEOUT,
            false,
            move |mut stdin, stdout, _| {
                stdin
                    .write_all(input.as_bytes())
                    .map_err(|_| "Claude Code input failed")?;
                drop(stdin);
                let output = read_limited(stdout)?;
                Cli::Claude
                    .decode(true, output.as_bytes())
                    .map_err(|_| "invalid Claude Code result".into())
            },
        )
        .map(|(draft, _)| draft)
    }
}

#[cfg(all(test, windows))]
#[test]
fn interactive_session_uses_the_saved_model_and_effort_without_an_api_key() {
    use std::ffi::OsStr;
    let profile = Claude {
        path: "C:/claude.exe".into(),
        pin: "a".repeat(64),
        model: "opus".into(),
        effort: "high".into(),
    };
    let scratch = tempfile::tempdir().unwrap();
    let command = profile.interactive_command("Agent Desk / corely / cto", scratch.path());
    let args: Vec<_> = command.get_args().collect();
    for pair in [
        ["--model", "opus"],
        ["--effort", "high"],
        ["--name", "Agent Desk / corely / cto"],
        ["--tools", ""],
    ] {
        assert!(args.windows(2).any(|window| window == pair.map(OsStr::new)));
    }
    assert!(args.contains(&OsStr::new("--safe-mode")));
    assert!(
        !args
            .iter()
            .any(|arg| matches!(arg.to_str(), Some("--bare" | "-p" | "--print")))
    );
    assert!(!command.get_envs().any(|(key, _)| {
        key.to_string_lossy().starts_with("ANTHROPIC") || key == "CLAUDE_CODE_OAUTH_TOKEN"
    }));
    assert_eq!(command.get_current_dir(), Some(scratch.path()));
}
