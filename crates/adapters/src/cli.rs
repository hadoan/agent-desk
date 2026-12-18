//! CLI profiles and bounded structured output decoding. The supervised
//! Microsoft Store profile is implemented separately in `codex`.
use crate::runtime::{Draft, Error, import};
use serde_json::Value;
use std::{
    io::{BufRead, BufReader, Read},
    path::Path,
};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Cli {
    Codex,
    Claude,
    Gemini,
}

impl Cli {
    pub fn binary(self) -> &'static str {
        match self {
            Self::Codex => "codex",
            Self::Claude => "claude",
            Self::Gemini => "gemini",
        }
    }
    /// Explicit path only. Never resolves package-manager scripts or runs
    /// login and version probes as a side effect of discovery.
    pub fn identify(self, path: &Path) -> Result<String, Error> {
        if !path.is_absolute()
            || path.file_name().and_then(|v| v.to_str())
                != Some(&format!(
                    "{}{}",
                    self.binary(),
                    std::env::consts::EXE_SUFFIX
                ))
        {
            return Err(Error::Destination);
        }
        let hash = if self == Self::Claude {
            crate::tools::digest_bounded(path, 512 * 1024 * 1024)
        } else {
            crate::tools::digest(path)
        };
        hash.map_err(|_| Error::Unavailable)
    }
    /// Preview only. Each profile expects reviewed text on stdin. The flags
    /// are insufficient evidence of isolation or credential authorization.
    pub fn profile(self) -> &'static [&'static str] {
        match self {
            Self::Codex => &[
                "exec",
                "--json",
                "--ephemeral",
                "--sandbox",
                "read-only",
                "-",
            ],
            Self::Claude => &[
                "-p",
                "--bare",
                "--output-format",
                "json",
                "--tools",
                "",
                "--strict-mcp-config",
                "--disallowedTools",
                "mcp__*",
                "--no-session-persistence",
            ],
            Self::Gemini => &["--output-format", "json"],
        }
    }

    pub fn decode(self, successful_exit: bool, stdout: &[u8]) -> Result<Draft, Error> {
        if !successful_exit {
            return Err(Error::Unavailable);
        }
        self.decode_output(stdout)
    }

    fn decode_output(self, stdout: &[u8]) -> Result<Draft, Error> {
        if stdout.len() > 262144 {
            return Err(Error::TooLarge);
        }
        if self == Self::Codex {
            return codex_output(stdout, false);
        }
        let raw = std::str::from_utf8(stdout).map_err(|_| Error::Invalid)?;
        let mut result = Draft::default();
        let v: Value = serde_json::from_str(raw).map_err(|_| Error::Invalid)?;
        if !v["error"].is_null() || v["is_error"] == true {
            return Err(Error::Unavailable);
        }
        if v["stats"]["tools"]["totalCalls"]
            .as_u64()
            .unwrap_or_default()
            > 0
            || v["stop_reason"] == "tool_use"
        {
            return Err(Error::ToolDenied);
        }
        let field = if self == Self::Claude {
            if v["type"] != "result"
                || v["subtype"] != "success"
                || !matches!(v.get("is_error"), None | Some(Value::Bool(false)))
                || !matches!(v.get("stop_reason"), None | Some(Value::Null))
                    && v["stop_reason"] != "end_turn"
            {
                return Err(Error::Incomplete);
            }
            "result"
        } else {
            "response"
        };
        result.text = v[field].as_str().ok_or(Error::Invalid)?.into();
        result.input_tokens = v["usage"]["input_tokens"].as_u64();
        result.output_tokens = v["usage"]["output_tokens"].as_u64();
        import(&result.text).map_err(|_| Error::Invalid)?;
        Ok(result)
    }
}

/// User-supplied output has no trusted process status or usage evidence.
pub fn import_claude_json(raw: &str) -> Result<String, String> {
    Cli::Claude
        .decode_output(raw.as_bytes())
        .map(|draft| draft.text)
        .map_err(|_| "expected a completed Claude Code JSON result".into())
}

#[derive(serde::Deserialize)]
struct Event {
    #[serde(rename = "type")]
    kind: String,
    item: Option<Item>,
    usage: Option<Usage>,
}

#[derive(serde::Deserialize)]
struct Item {
    #[serde(rename = "type")]
    kind: String,
    text: Option<String>,
    message: Option<String>,
}

// The Store CLI emits these configuration diagnostics as error items
// before turn.started when host skills and code execution are disabled.
fn restricted_startup_warning(item: &Item) -> bool {
    let Some(message) = item.message.as_deref() else {
        return false;
    };
    item.kind == "error" && item.text.is_none() && (
        message == "Code Mode is unavailable because code-mode host is disabled. Code mode will fail closed; enable `features.code_mode_host` and install `codex-code-mode-host`."
        || (message.starts_with("Under-development features enabled: skip_host_skill_discovery. Under-development features are incomplete and may behave unpredictably. To suppress this warning, set `suppress_unstable_features_warning = true` in ")
            && message.ends_with(r"\config.toml.") && !message.chars().any(char::is_control))
    )
}

#[derive(serde::Deserialize)]
struct Usage {
    input_tokens: Option<u64>,
    output_tokens: Option<u64>,
}

// The live stream requires a full single turn. Older saved CLI excerpts
// can omit the two preamble lines. Tool events fail as soon as they arrive.
pub(crate) fn codex_output(input: impl Read, live: bool) -> Result<Draft, Error> {
    let mut reader = BufReader::new(input.take(262145));
    let mut bytes = 0;
    let mut result = Draft::default();
    let (mut thread, mut started, mut complete) = (false, false, false);
    let mut line = String::new();
    loop {
        line.clear();
        let n = reader.read_line(&mut line).map_err(|_| Error::Invalid)?;
        if n == 0 {
            break;
        }
        bytes += n;
        if bytes > 262144 || line.trim_end_matches(['\r', '\n']).len() > 65536 {
            return Err(Error::TooLarge);
        }
        if complete {
            return Err(Error::Invalid);
        }
        let event: Event = serde_json::from_str(&line).map_err(|_| Error::Invalid)?;
        if event.item.is_some() != matches!(event.kind.as_str(), "item.started" | "item.completed")
        {
            return Err(Error::Invalid);
        }
        match event.kind.as_str() {
            "thread.started" if !thread && !started => thread = true,
            "item.completed"
                if live
                    && thread
                    && !started
                    && event.item.as_ref().is_some_and(restricted_startup_warning) => {}
            "turn.started" if !started && (thread || !live) => started = true,
            "item.completed" | "item.started" if started || !live => {
                let item = event.item.ok_or(Error::Invalid)?;
                match item.kind.as_str() {
                    "agent_message" if event.kind == "item.completed" => {
                        result.text = item.text.ok_or(Error::Invalid)?
                    }
                    "reasoning" | "agent_message" => (),
                    _ => return Err(Error::ToolDenied),
                }
            }
            "turn.completed" if started || !live => {
                if let Some(usage) = event.usage {
                    result.input_tokens = usage.input_tokens;
                    result.output_tokens = usage.output_tokens;
                }
                complete = true;
            }
            "error" | "turn.failed" => return Err(Error::Unavailable),
            _ => return Err(Error::Invalid),
        }
    }
    if !complete {
        return Err(Error::Incomplete);
    }
    import(&result.text).map_err(|_| Error::Invalid)?;
    Ok(result)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn offline_cli_profiles() {
        for (cli, output) in [
            (Cli::Gemini, r#"{"response":"demo","stats":{}}"#),
            (
                Cli::Claude,
                r#"{"type":"result","subtype":"success","result":"demo"}"#,
            ),
            (
                Cli::Codex,
                "{\"type\":\"item.completed\",\"item\":{\"type\":\"agent_message\",\"text\":\"demo\"}}\r\n{\"type\":\"turn.completed\"}",
            ),
        ] {
            assert_eq!(cli.decode(true, output.as_bytes()).unwrap().text, "demo");
            assert!(cli.decode(false, output.as_bytes()).is_err());
            assert!(
                cli.decode(true, &output.as_bytes()[..output.len() - 1])
                    .is_err()
            );
            assert!(cli.decode(true, &vec![0; 262145]).is_err());
        }
        let profile = Cli::Claude.profile();
        assert!(profile.windows(2).any(|p| p == ["--tools", ""]));
        assert_eq!(
            Cli::Codex
                .decode(
                    true,
                    br#"{"type":"item.started","item":{"type":"command_execution"}}"#
                )
                .unwrap_err(),
            Error::ToolDenied
        )
    }
}
