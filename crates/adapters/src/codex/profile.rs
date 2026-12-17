use crate::{
    cli::codex_output,
    process::{exchange, exchange_for, read_limited},
    runtime::{Draft, import},
};
use std::{
    io::{Read, Write},
    path::{Path, PathBuf},
    process::Command,
    sync::atomic::AtomicBool,
    time::Duration,
};
use tempfile::TempDir;

const AUTH: &[&str] = &[
    "-c",
    r#"forced_login_method="chatgpt""#,
    "-c",
    r#"cli_auth_credentials_store="keyring""#,
];
const DISABLED: &[&str] = &[
    "shell_tool",
    "unified_exec_tty",
    "hooks",
    "plugins",
    "apps",
    "multi_agent",
    "computer_use",
    "view_image",
    "image_generation",
    "shell_snapshot",
    "remote_plugin",
    "skill_mcp_dependency_install",
    "browser_use",
    "browser_use_external",
    "browser_use_full_cdp_access",
    "in_app_browser",
    "code_mode",
    "code_mode_host",
    "daemon_auto_start",
    "goals",
    "api_key_model_discovery",
    "tool_suggest",
    "sleep_tool",
    "tool_call_mcp_elicitation",
    "auth_elicitation",
    "memories",
    "plugin_sharing",
    "workspace_dependencies",
    "system_proxy_fallback",
    "standalone_web_search",
    "unbounded_connection_retries",
];

pub(super) struct Profile {
    home: PathBuf,
    system: PathBuf,
    scratch: TempDir,
}

impl Profile {
    pub fn new(home: &Path, system: PathBuf) -> Result<Self, String> {
        if !home.is_absolute() || !home.is_dir() || home.is_symlink() || system.parent().is_none() {
            return Err("invalid Codex home".into());
        }
        #[cfg(windows)]
        {
            use std::os::windows::fs::MetadataExt;
            if home
                .symlink_metadata()
                .map_err(|_| "invalid Codex home")?
                .file_attributes()
                & windows_sys::Win32::Storage::FileSystem::FILE_ATTRIBUTE_REPARSE_POINT
                != 0
            {
                return Err("invalid Codex home".into());
            }
        }
        let scratch = tempfile::Builder::new()
            .prefix("agentdesk-codex-")
            .tempdir()
            .map_err(|_| "temporary directory unavailable")?;
        Ok(Self {
            home: home.to_owned(),
            system,
            scratch,
        })
    }

    fn command(&self, exe: &Path) -> Result<Command, String> {
        // Login status has no --ignore-user-config. Never let a workspace
        // config, fallback API key file, or custom instruction file take effect.
        for file in [
            ".env",
            "config.toml",
            "auth.json",
            "AGENTS.md",
            "AGENTS.override.md",
            "hooks.json",
            "rules",
        ] {
            match self.home.join(file).symlink_metadata() {
                Err(e) if e.kind() == std::io::ErrorKind::NotFound => (),
                _ => return Err("unexpected Codex home configuration".into()),
            }
        }
        let mut cmd = Command::new(exe);
        let dir = self.scratch.path();
        cmd.env_clear()
            .current_dir(dir)
            .env(
                "SystemRoot",
                self.system.parent().ok_or("system directory")?,
            )
            .env("PATH", &self.system)
            .env("CODEX_HOME", &self.home)
            .env("NO_COLOR", "1")
            .env("TERM", "dumb");
        for key in [
            "TEMP",
            "TMP",
            "HOME",
            "USERPROFILE",
            "LOCALAPPDATA",
            "APPDATA",
            "XDG_CONFIG_HOME",
            "XDG_CACHE_HOME",
        ] {
            cmd.env(key, dir);
        }
        Ok(cmd)
    }

    pub fn version(&self, exe: &Path) -> Result<String, String> {
        let output = exchange(
            self.command(exe)?.arg("--version"),
            &AtomicBool::new(false),
            |stdin, stdout| {
                drop(stdin);
                read_limited(stdout)
            },
        )?;
        let version = output
            .trim()
            .strip_prefix("codex-cli ")
            .ok_or("invalid Codex version")?;
        if !matches!(version, "0.177.4" | "0.178.0-alpha.5") {
            return Err("unsupported Codex version".into());
        }
        Ok(version.into())
    }

    pub fn login(&self, exe: &Path) -> Result<Command, String> {
        let mut cmd = self.command(exe)?;
        cmd.args(AUTH).arg("login");
        Ok(cmd)
    }

    pub fn logout(&self, exe: &Path) -> Result<(), String> {
        // Keep the same home and credential store used by login and dispatch.
        // Another client might have signed out since the last status check.
        if !self.authenticated(exe)? {
            return Ok(());
        }
        exchange(
            self.command(exe)?.args(AUTH).arg("logout"),
            &AtomicBool::new(false),
            |stdin, stdout| {
                drop(stdin);
                read_limited(stdout).map(|_| ())
            },
        )?;
        if self.authenticated(exe)? {
            return Err("Codex session still active".into());
        }
        Ok(())
    }

    pub fn authenticated(&self, exe: &Path) -> Result<bool, String> {
        let result = exchange_for(
            self.command(exe)?.args(AUTH).args(["login", "status"]),
            &AtomicBool::new(false),
            Duration::from_secs(8),
            true,
            |stdin, stdout, stderr| {
                drop(stdin);
                let stderr = stderr.ok_or("status")?;
                let other = std::thread::spawn(move || read_limited(stderr));
                let out = read_limited(stdout)?;
                let err = other.join().map_err(|_| "status")??;
                Ok((out, err))
            },
        );
        let ((out, err), ok) = result?;
        chatgpt_login(&out, &err, ok)
    }

    fn restricted(&self, exe: &Path) -> Result<Command, String> {
        let mut cmd = self.command(exe)?;
        cmd.args(AUTH)
            .args([
                "--ask-for-approval",
                "never",
                "--enable",
                "skip_host_skill_discovery",
            ])
            .args([
                "-c",
                r#"web_search="disabled""#,
                "-c",
                r#"model_provider="openai""#,
                "-c",
                "project_doc_max_bytes=0",
                "-c",
                "mcp_servers={}",
                "-c",
                "analytics.enabled=false",
                "-c",
                "check_for_update_on_startup=false",
                "-c",
                "history.persistence=none",
            ]);
        for feature in DISABLED {
            cmd.args(["--disable", feature]);
        }
        // 0.177.4 keeps these implementation preferences enabled. The
        // registration gates above are shell_tool and daemon_auto_start.
        cmd.args(["--disable", "unified_exec", "--disable", "daemon_updates"]);
        Ok(cmd)
    }

    fn execution(&self, exe: &Path, model: &str) -> Result<Command, String> {
        let mut cmd = self.restricted(exe)?;
        cmd.args([
            "exec",
            "--ignore-user-config",
            "--ignore-rules",
            "--ephemeral",
            "--sandbox",
            "read-only",
            "--skip-git-repo-check",
            "--json",
            "--color",
            "never",
        ]);
        if model != "default" {
            cmd.args(["--model", model]);
        }
        cmd.arg("-");
        Ok(cmd)
    }

    pub fn draft(
        &self,
        exe: &Path,
        model: &str,
        input: &str,
        cancel: &AtomicBool,
    ) -> Result<Draft, String> {
        let input = import(input)?;
        let mut cmd = self.execution(exe, model)?;
        exchange_for(
            &mut cmd,
            cancel,
            Duration::from_secs(85),
            false,
            move |mut stdin, stdout, _| {
                stdin
                    .write_all(input.as_bytes())
                    .map_err(|_| "Codex input")?;
                drop(stdin);
                decode(stdout)
            },
        )
        .and_then(|(draft, ok)| {
            if ok {
                Ok(draft)
            } else {
                Err("process_failed".into())
            }
        })
    }
}

// Never expose untrusted status output or API-key hints to callers.
fn chatgpt_login(out: &str, err: &str, ok: bool) -> Result<bool, String> {
    match (out.trim(), err.trim(), ok) {
        ("Logged in using ChatGPT", "", true) | ("", "Logged in using ChatGPT", true) => Ok(true),
        ("Not logged in", "", false) | ("", "Not logged in", false) => Ok(false),
        _ => Err("unsupported Codex authentication".into()),
    }
}

fn decode(stdout: impl Read) -> Result<Draft, String> {
    use crate::runtime::Error;
    codex_output(stdout, true).map_err(|error| {
        match error {
            Error::ToolDenied => "codex tool event",
            Error::Unavailable => "codex turn failed",
            Error::TooLarge => "codex response too large",
            Error::Incomplete => "codex incomplete turn",
            _ => "invalid Codex response",
        }
        .into()
    })
}

#[cfg(all(test, windows))]
#[test]
#[ignore = "opt-in local check of the Microsoft Store CLI with an empty disposable home"]
fn installed_status_only() {
    let tmp = tempfile::tempdir().unwrap();
    let binary = super::windows::Binary::open().unwrap();
    let profile = Profile::new(tmp.path(), super::windows::system().unwrap()).unwrap();
    let version = profile.version(&binary.path).unwrap();
    eprintln!("codex-cli {version}");
    for args in [&["exec", "--help"][..], &["features", "list"][..]] {
        let result = exchange(
            profile.restricted(&binary.path).unwrap().args(args),
            &AtomicBool::new(false),
            |stdin, stdout| {
                drop(stdin);
                read_limited(stdout)
            },
        )
        .unwrap();
        if args[0] == "features" {
            for name in DISABLED {
                assert!(
                    result
                        .lines()
                        .any(|line| line.split_whitespace().next() == Some(name)
                            && line.trim().ends_with("false")),
                    "unsupported disable: {name}"
                );
            }
            assert!(
                result
                    .lines()
                    .any(|line| line.starts_with("skip_host_skill_discovery ")
                        && line.trim().ends_with("true"))
            );
        } else {
            assert!(result.contains("--ignore-user-config") && result.contains("--ignore-rules"));
        }
    }
    assert!(!profile.authenticated(&binary.path).unwrap());
}

#[cfg(test)]
mod tests;
