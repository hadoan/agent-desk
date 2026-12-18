//! Explicit local coding jobs, separate from the supervised text-only profile.
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::{
    io::{BufRead, BufReader, Read, Write},
    path::Path,
    process::{Command, Stdio},
    sync::atomic::AtomicBool,
    time::Duration,
};
pub mod checks;

/// Run a second copy of this CLI with no inherited console or chat pipes.
pub fn detach(input: &[u8]) -> Result<u32, String> {
    let mut command = Command::new(std::env::current_exe().map_err(|_| "cli_path")?);
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        command.creation_flags(0x08000200); // CREATE_NO_WINDOW | CREATE_NEW_PROCESS_GROUP
    }
    let mut child = command
        .args(["coding", "serve"])
        .stdin(Stdio::piped())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn()
        .map_err(|_| "worker_spawn")?;
    child
        .stdin
        .take()
        .ok_or("stdin")?
        .write_all(input)
        .map_err(|_| "worker_input")?;
    Ok(child.id())
}

/// Read-only metadata probes, with Git hooks, optional locks and network disabled.
pub fn revision(root: &Path) -> Result<(String, String), String> {
    if !root.is_absolute()
        || root.to_string_lossy().starts_with('\\')
        || !root.join(".git").exists()
    {
        return Err("checkout_required".into());
    }
    let top = crate::git::raw(root, &["rev-parse", "--show-toplevel"])?;
    if root.canonicalize().map_err(|_| "checkout")?
        != Path::new(top.trim_end())
            .canonicalize()
            .map_err(|_| "checkout")?
    {
        return Err("checkout_root".into());
    }
    Ok((
        crate::git::raw(root, &["branch", "--show-current"])?
            .trim()
            .into(),
        crate::git::raw(root, &["rev-parse", "--verify", "HEAD"])?
            .trim()
            .into(),
    ))
}

#[derive(Deserialize, Serialize, Debug)]
#[serde(deny_unknown_fields)]
pub struct Report {
    pub outcome: Outcome,
    pub summary: String,
    pub checks: String,
    pub instructions: Vec<String>,
    pub compliance: String,
}

#[derive(Deserialize, Serialize, Debug, PartialEq)]
#[serde(rename_all = "lowercase")]
pub enum Outcome {
    Complete,
    Verify,
    Blocked,
    Failed,
}

pub struct Turn {
    pub report: Report,
    pub input: Option<u64>,
    pub output: Option<u64>,
}

#[cfg(any(windows, test))]
fn decode(stdout: impl Read) -> Result<Turn, String> {
    let mut reader = BufReader::new(stdout);
    let mut line = Vec::new();
    let mut started = false;
    let mut message = None;
    let mut usage = None;
    let mut executed = false;
    loop {
        line.clear();
        let size = (&mut reader)
            .take(4_194_305)
            .read_until(b'\n', &mut line)
            .map_err(|_| "stream")?;
        if size == 0 {
            break;
        }
        if size > 4_194_304 || usage.is_some() {
            return Err("invalid_stream".into());
        }
        let v: Value = serde_json::from_slice(&line).map_err(|_| "invalid_event")?;
        match v["type"].as_str() {
            Some("turn.started") if !started => started = true,
            Some("item.completed") if started => {
                let item = &v["item"];
                match item["type"].as_str() {
                    Some("agent_message") => message = item["text"].as_str().map(String::from),
                    Some("command_execution") if item["exit_code"] == 0 => executed = true,
                    _ => {}
                }
            }
            Some("turn.completed") if started => usage = Some(v["usage"].clone()),
            Some("turn.failed" | "error") => return Err("codex_turn_failed".into()),
            Some(
                "thread.started" | "item.started" | "item.updated" | "item.completed" | "warning",
            ) => {}
            _ => return Err("invalid_event".into()),
        }
    }
    let usage = usage.ok_or("incomplete_turn")?;
    let report: Report =
        serde_json::from_str(&message.ok_or("missing_report")?).map_err(|_| "invalid_report")?;
    crate::runtime::import(&report.summary)?;
    crate::runtime::import(&report.checks)?;
    crate::runtime::import(&report.compliance)?;
    if report.summary.len() + report.checks.len() + report.compliance.len() > 16000
        || report.instructions.len() > 64
        || report.instructions.iter().any(|name| name.len() > 512)
        || (matches!(report.outcome, Outcome::Complete | Outcome::Verify) && !executed)
    {
        return Err("missing_execution_or_oversize".into());
    }
    Ok(Turn {
        report,
        input: usage["input_tokens"].as_u64(),
        output: usage["output_tokens"].as_u64(),
    })
}

#[cfg(windows)]
pub struct Client(super::windows::Binary);
#[cfg(not(windows))]
pub struct Client;

impl Client {
    #[cfg(windows)]
    pub fn open() -> Result<Self, String> {
        Ok(Self(super::windows::Binary::open()?))
    }
    #[cfg(not(windows))]
    pub fn open() -> Result<Self, String> {
        Err("Windows Store Codex required".into())
    }

    #[cfg(not(windows))]
    pub fn execute(
        &self,
        _: &Path,
        _: String,
        _: bool,
        _: bool,
        _: &AtomicBool,
    ) -> Result<Turn, String> {
        Err("unsupported".into())
    }

    #[cfg(windows)]
    pub fn execute(
        &self,
        root: &Path,
        prompt: String,
        testing: bool,
        checks: bool,
        cancel: &AtomicBool,
    ) -> Result<Turn, String> {
        let schema = tempfile::NamedTempFile::new().map_err(|_| "schema")?;
        let mut outcomes = vec!["complete", "blocked", "failed"];
        if checks {
            outcomes[0] = "verify";
        }
        serde_json::to_writer(
            schema.as_file(),
            &serde_json::json!({
                "type":"object","additionalProperties":false,
                "properties":{"outcome":{"type":"string","enum":outcomes},
                    "summary":{"type":"string"},"checks":{"type":"string"},
                    "instructions":{"type":"array","items":{"type":"string"}},
                    "compliance":{"type":"string"}},
                "required":["outcome","summary","checks","instructions","compliance"]
            }),
        )
        .map_err(|_| "schema")?;
        let mut cmd = Command::new(&self.0.path);
        cmd.current_dir(root).env_clear();
        for name in [
            "SystemRoot",
            "WINDIR",
            "USERPROFILE",
            "LOCALAPPDATA",
            "APPDATA",
            "ProgramData",
            "ProgramFiles",
            "ProgramFiles(x86)",
            "ProgramW6432",
            "COMSPEC",
            "TEMP",
            "TMP",
            "PATH",
            "PATHEXT",
            "HOMEDRIVE",
            "HOMEPATH",
            "USERNAME",
            "USERDOMAIN",
            "PSModulePath",
            "PNPM_HOME",
        ] {
            if let Some(value) = std::env::var_os(name) {
                cmd.env(name, value);
            }
        }
        cmd.args([
            "--ask-for-approval",
            "never",
            "-c",
            "forced_login_method=\"chatgpt\"",
            "-c",
            "model_provider=\"openai\"",
            "-c",
            "windows.sandbox=\"elevated\"",
            "-c",
            "web_search=\"disabled\"",
            "-c",
            "mcp_servers={}",
            "-c",
            "analytics.enabled=false",
            "--disable",
            "hooks",
            "--disable",
            "apps",
            "--disable",
            "plugins",
            "--disable",
            "multi_agent",
            "--disable",
            "computer_use",
            "--disable",
            "browser_use",
            "exec",
            "--ephemeral",
            "--ignore-user-config",
            "--sandbox",
            if testing {
                "read-only"
            } else {
                "workspace-write"
            },
            "--json",
            "--color",
            "never",
            "--output-schema",
        ])
        .arg(schema.path())
        .arg("-");
        let (turn, _) = crate::process::exchange_for(
            &mut cmd,
            cancel,
            Duration::from_secs(7200),
            false,
            move |mut stdin, stdout, _| {
                stdin
                    .write_all(prompt.as_bytes())
                    .map_err(|_| "codex_input")?;
                drop(stdin);
                decode(stdout)
            },
        )?;
        Ok(turn)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;
    #[test]
    fn completion_requires_an_executed_command_final_report_and_clean_end() {
        let events = [
            json!({"type":"turn.started"}),
            json!({"type":"item.completed","item":{"type":"command_execution","exit_code":0}}),
            json!({"type":"item.completed","item":{"type":"agent_message","text":json!({"outcome":"complete","summary":"ok","checks":"3 passed","instructions":["AGENTS.md"],"compliance":"Used the documented test command."}).to_string()}}),
            json!({"type":"turn.completed","usage":{"input_tokens":42}})
        ].map(|v|v.to_string());
        assert_eq!(
            decode(events.join("\n").as_bytes()).unwrap().input,
            Some(42)
        );
        for i in 0..4 {
            let mut partial = events.to_vec();
            partial.remove(i);
            assert!(decode(partial.join("\n").as_bytes()).is_err());
        }
        assert!(decode(format!("{}\n{}", events.join("\n"), events[3]).as_bytes()).is_err());
    }
}
