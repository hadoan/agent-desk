//! CLI profiles and bounded structured output decoding. Desktop builds only
//! expose manual handoff until a restricted execution host can be verified.
use crate::runtime::{Draft, Error, import};
use serde_json::Value;
use std::path::Path;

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
        crate::tools::digest(path).map_err(|_| Error::Unavailable)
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
        if stdout.len() > 262144 {
            return Err(Error::TooLarge);
        }
        let raw = std::str::from_utf8(stdout).map_err(|_| Error::Invalid)?;
        let mut result = Draft::default();
        if self == Self::Codex {
            let mut complete = false;
            for line in raw.lines() {
                if complete || line.len() > 65536 {
                    return Err(Error::Invalid);
                }
                let event: Value = serde_json::from_str(line).map_err(|_| Error::Invalid)?;
                match event["type"].as_str() {
                    Some("thread.started" | "turn.started") => (),
                    Some("item.completed" | "item.started") => match event["item"]["type"].as_str()
                    {
                        Some("agent_message") if event["type"] == "item.completed" => {
                            result.text =
                                event["item"]["text"].as_str().ok_or(Error::Invalid)?.into()
                        }
                        Some("reasoning" | "agent_message") => (),
                        _ => return Err(Error::ToolDenied),
                    },
                    Some("turn.completed") => {
                        result.input_tokens = event["usage"]["input_tokens"].as_u64();
                        result.output_tokens = event["usage"]["output_tokens"].as_u64();
                        complete = true;
                    }
                    Some("error" | "turn.failed") => return Err(Error::Unavailable),
                    _ => return Err(Error::Invalid),
                }
            }
            if !complete {
                return Err(Error::Incomplete);
            }
        } else {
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
                if v["type"] != "result" || v["subtype"] != "success" {
                    return Err(Error::Incomplete);
                }
                "result"
            } else {
                "response"
            };
            result.text = v[field].as_str().ok_or(Error::Invalid)?.into();
            result.input_tokens = v["usage"]["input_tokens"].as_u64();
            result.output_tokens = v["usage"]["output_tokens"].as_u64();
        }
        import(&result.text).map_err(|_| Error::Invalid)?;
        Ok(result)
    }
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
