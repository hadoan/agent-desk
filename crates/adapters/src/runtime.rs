//! Text-only runtime port. No account discovery or fallback. Approval and budget
//! checks belong to the caller, before it creates an authorized session.
use serde_json::{Value, json};
use std::time::Duration;
use tokio::sync::watch;

#[cfg(test)]
mod http_fixtures;

const LIMIT: usize = 65536;
pub fn catalog() -> Value {
    Value::Array([
        ("manual","Manual","handoff","Copy reviewed context and return a plain-text draft."),
        ("demo","Demo","offline","Deterministic local fixture. No inference."),
        ("demo-cli","Demo CLI","offline","Simulated CLI. No processes."),
        ("demo-local","Demo local","offline","Simulated local model."),
        ("demo-failure","Demo failure","offline","Simulated provider error."),
        ("demo-timeout","Demo timeout","offline","Simulated timeout."),
        ("demo-partial","Demo partial","offline","Interrupted fixture stream."),
        ("demo-malformed","Demo malformed","offline","Invalid response fixture."),
        ("demo-tool","Demo tool","offline","Denied tool fixture."),
        ("codex","Codex CLI / ChatGPT",if cfg!(windows){"supervised"}else{"disabled"},"Windows Store Codex. Sign in with ChatGPT per workspace. Approve a single send or a bounded objective team. Plan limits apply. No API keys."),
        ("claude","Claude Code",if cfg!(windows){"supervised"}else{"handoff"},"Pinned Windows CLI, with a workspace Anthropic API key and one-time send approval."),
        ("gemini","Gemini CLI","handoff","Use your own terminal. Tool isolation is unverified."),
        ("ollama","Ollama","supervised","Manual agent only. Confirm each send. Processing location unknown."),
        ("lm-studio","LM Studio","supervised","Manual agent only. Confirm each send. Processing location unknown."),
        ("llama-cpp","llama.cpp","supervised","Manual agent only. Confirm each send. Processing location unknown."),
        ("vllm","vLLM","supervised","Manual agent only. Confirm each send. Processing location unknown."),
        ("openai","OpenAI API","disabled","Separate billing. Requires approved API account and cost bound."),
        ("anthropic","Claude API · Anthropic",if cfg!(windows){"supervised"}else{"disabled"},"Windows Credential Manager. Separate API billing. Confirm each send."),
        ("wasm-v1","Restricted local module","supervised","Manual agent only. Digest pinned. No filesystem, network, tools or processes."),
        ("native-v1","Windows stdio v1",if cfg!(windows){"supervised"}else{"disabled"},"Administrator-provisioned binary. Windows LPAC required. Confirm each run."),
    ].map(|(id,label,mode,detail)|json!({ "id":id,"label":label,"mode":mode,"detail":detail })).to_vec())
}

pub fn import(input: &str) -> Result<String, String> {
    if input.trim().is_empty()
        || input.len() > LIMIT
        || input
            .chars()
            .any(|c| c.is_control() && !matches!(c, '\n' | '\r' | '\t'))
    {
        return Err("invalid_draft".into());
    }
    Ok(input.to_owned())
}
pub fn handoff(input: &str) -> Result<String, String> {
    Ok(
        json!({"version":1,"task":import(input)?,"response":"plain text draft only","tools":[]})
            .to_string(),
    )
}
pub fn demo(runtime: &str, input: &str) -> Result<String, String> {
    match runtime {
        "demo" | "demo-cli" | "demo-local" => Ok(format!(
            "[Demo • {runtime}] Proposed next step\n{}\n\nConfirm the acceptance criteria and review the evidence before handing off. No external actions taken.",
            import(input)?.chars().take(2000).collect::<String>()
        )),
        "demo-failure" => Err("provider_failed".into()),
        "demo-timeout" => Err("timeout".into()),
        "demo-partial" => Err("incomplete_stream".into()),
        "demo-malformed" => Err("invalid_response".into()),
        "demo-tool" => Err("tool_forbidden".into()),
        _ => Err("runtime_unavailable".into()),
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Provider {
    Ollama,
    LmStudio,
    LlamaCpp,
    Vllm,
    OpenAi,
    Anthropic,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Error {
    Authorization,
    Destination,
    Invalid,
    Timeout,
    Cancelled,
    Unavailable,
    TooLarge,
    ToolDenied,
    Incomplete,
    RateLimited,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Destination {
    LocalOnly,
    RemoteAllowed,
}
#[derive(Debug, Default)]
pub struct Draft {
    pub text: String,
    pub input_tokens: Option<u64>,
    pub output_tokens: Option<u64>,
    pub cache_write: Option<u64>,
    pub cache_read: Option<u64>,
}
#[derive(Clone, Copy, Debug)]
pub enum Progress {
    Started,
    Received(usize),
    Finished,
}
type ResultOf<T> = Result<T, Error>;
pub struct Session<'a> {
    provider: Provider,
    model: &'a str,
    token: Option<&'a str>,
    client: reqwest::Client,
}
impl Provider {
    pub fn generation_url(self) -> &'static str {
        self.endpoints().0
    }

    fn endpoints(self) -> (&'static str, Option<&'static str>) {
        match self {
            Self::Ollama => (
                "http://127.0.0.1:11434/api/chat",
                Some("http://127.0.0.1:11434/api/tags"),
            ),
            Self::LmStudio => (
                "http://127.0.0.1:1234/v1/chat/completions",
                Some("http://127.0.0.1:1234/v1/models"),
            ),
            Self::LlamaCpp => (
                "http://127.0.0.1:8080/v1/chat/completions",
                Some("http://127.0.0.1:8080/v1/models"),
            ),
            Self::Vllm => (
                "http://127.0.0.1:8000/v1/chat/completions",
                Some("http://127.0.0.1:8000/v1/models"),
            ),
            Self::OpenAi => ("https://api.openai.com/v1/responses", None),
            Self::Anthropic => ("https://api.anthropic.com/v1/messages", None),
        }
    }
    /// Explicit opt-in only. Loopback services may proxy cloud models. This
    /// adapter has no attestation mechanism, so it rejects local-only inference.
    pub fn authorize<'a>(
        self,
        model: &'a str,
        token: Option<&'a str>,
        destination: Destination,
    ) -> ResultOf<Session<'a>> {
        if destination == Destination::LocalOnly {
            return Err(Error::Destination);
        }
        if model.trim().is_empty() || model.len() > 256 || model.chars().any(char::is_control) {
            return Err(Error::Invalid);
        }
        if self.endpoints().1.is_none()
            && token.is_none_or(|k| {
                k.is_empty() || k.len() > 8192 || !k.bytes().all(|b| b.is_ascii_graphic())
            })
        {
            return Err(Error::Authorization);
        }
        if self.endpoints().1.is_some() && token.is_some() {
            return Err(Error::Authorization);
        }
        Ok(Session {
            provider: self,
            model,
            token,
            client: client()?,
        })
    }
    /// The caller must grant local discovery separately from generation.
    pub async fn discover(self) -> ResultOf<Vec<String>> {
        let url = self.endpoints().1.ok_or(Error::Destination)?;
        #[cfg(test)]
        let url = http_fixtures::endpoint(url);
        let mut response = checked(client()?.get(url).send().await.map_err(network)?)?;
        let mut data = Vec::new();
        while let Some(bytes) = response.chunk().await.map_err(network)? {
            if data.len() + bytes.len() > LIMIT * 4 {
                return Err(Error::TooLarge);
            }
            data.extend_from_slice(&bytes);
        }
        let list: Value = serde_json::from_slice(&data).map_err(|_| Error::Invalid)?;
        let (key, id) = if self == Self::Ollama {
            ("models", "name")
        } else {
            ("data", "id")
        };
        list[key]
            .as_array()
            .ok_or(Error::Invalid)?
            .iter()
            .take(256)
            .map(|v| {
                v[id]
                    .as_str()
                    .filter(|s| {
                        !s.trim().is_empty() && s.len() <= 256 && !s.chars().any(char::is_control)
                    })
                    .map(String::from)
                    .ok_or(Error::Invalid)
            })
            .collect()
    }
}
fn client() -> ResultOf<reqwest::Client> {
    reqwest::Client::builder()
        .no_proxy()
        .retry(reqwest::retry::never())
        .redirect(reqwest::redirect::Policy::none())
        .connect_timeout(Duration::from_secs(5))
        .timeout(Duration::from_secs(90))
        .build()
        .map_err(network)
}
fn network(err: reqwest::Error) -> Error {
    if err.is_timeout() {
        Error::Timeout
    } else {
        Error::Unavailable
    }
}
fn checked(r: reqwest::Response) -> ResultOf<reqwest::Response> {
    match r.status().as_u16() {
        200 => Ok(r),
        401 | 403 => Err(Error::Authorization),
        408 | 504 => Err(Error::Timeout),
        413 => Err(Error::TooLarge),
        429 => Err(Error::RateLimited),
        500..=599 => Err(Error::Unavailable),
        _ => Err(Error::Invalid),
    }
}
impl Session<'_> {
    fn body(&self, input: &str) -> ResultOf<Value> {
        if import(input).is_err() {
            return Err(Error::Invalid);
        }
        let message = json!([{"role":"user","content":input}]);
        Ok(match self.provider {
            Provider::OpenAi => {
                json!({"model":self.model,"input":input,"max_output_tokens":1024,"stream":true,"store":false,"tools":[]})
            }
            Provider::Ollama => {
                json!({"model":self.model,"messages":message,"options":{"num_predict":1024},"stream":true})
            }
            Provider::LmStudio | Provider::LlamaCpp | Provider::Vllm => {
                json!({"model":self.model,"messages":message,"max_tokens":1024,"stream":true,"stream_options":{"include_usage":true}})
            }
            Provider::Anthropic => {
                json!({"model":self.model,"messages":message,"max_tokens":1024,"stream":true})
            }
        })
    }

    /// One draft, no tool loop and no automatic retry after uncertain delivery.
    pub async fn generate(
        self,
        input: &str,
        mut cancel: watch::Receiver<bool>,
        mut progress: impl FnMut(Progress),
    ) -> ResultOf<Draft> {
        let endpoint = self.provider.endpoints().0;
        #[cfg(test)]
        let endpoint = http_fixtures::endpoint(endpoint);
        let mut request = self.client.post(endpoint).json(&self.body(input)?);
        if let Some(key) = self.token {
            let mut secret =
                reqwest::header::HeaderValue::from_str(key).map_err(|_| Error::Authorization)?;
            secret.set_sensitive(true);
            request = if self.provider == Provider::Anthropic {
                request
                    .header("anthropic-version", "2023-06-01")
                    .header("x-api-key", secret)
            } else {
                request.bearer_auth(key)
            }
        }
        if *cancel.borrow() || cancel.has_changed().is_err() {
            return Err(Error::Cancelled);
        }
        progress(Progress::Started);
        let mut response = tokio::select! {
            biased;
            _ = cancel.wait_for(|v| *v) => return Err(Error::Cancelled),
            sent = request.send() => checked(sent.map_err(network)?)?,
        };
        let mut stream = Stream::new(self.provider);
        let mut next = 1024;
        loop {
            // Buffered chunks and EOF may all resolve in one poll. Check
            // cancellation again after each progress callback, even then.
            let chunk = tokio::select! {
                biased;
                _ = cancel.wait_for(|v| *v) => return Err(Error::Cancelled),
                received = response.chunk() => received.map_err(network)?,
            };
            let Some(chunk) = chunk else { break };
            stream.push(&chunk)?;
            if stream.bytes >= next {
                progress(Progress::Received(stream.bytes));
                next = stream.bytes + 1024;
            }
        }
        let draft = stream.finish()?;
        progress(Progress::Finished);
        Ok(draft)
    }
}

/// A tool signal may be the only indication that an otherwise valid text
/// stream requested an action. Check both deltas and final response summaries.
fn tool_signal(v: &Value) -> bool {
    fn item(v: &Value) -> bool {
        let kind = v["type"].as_str().unwrap_or_default();
        let calls = &v["tool_calls"];
        kind.ends_with("_call")
            || kind.ends_with("tool_use")
            || kind == "input_json_delta"
            || v["role"] == "tool"
            || !v["function_call"].is_null()
            || (!calls.is_null() && calls.as_array().is_none_or(|calls| !calls.is_empty()))
    }
    fn stop(v: &Value) -> bool {
        matches!(
            v.as_str(),
            Some("tool_use" | "tool_calls" | "function_call" | "tool_call")
        )
    }
    let kind = v["type"].as_str().unwrap_or_default();
    item(v)
        || item(&v["message"])
        || item(&v["delta"])
        || item(&v["content_block"])
        || item(&v["item"])
        || stop(&v["done_reason"])
        || stop(&v["delta"]["stop_reason"])
        || kind.starts_with("response.function_call_arguments.")
        || kind.starts_with("response.custom_tool_call_input.")
        || kind.starts_with("response.mcp_call_arguments.")
        || v["choices"].as_array().is_some_and(|choices| {
            choices
                .iter()
                .any(|c| item(&c["delta"]) || item(&c["message"]) || stop(&c["finish_reason"]))
        })
        || [&v["response"]["output"], &v["message"]["content"]]
            .iter()
            .any(|list| {
                list.as_array()
                    .is_some_and(|values| values.iter().any(item))
            })
}

struct Stream {
    provider: Provider,
    line: Vec<u8>,
    draft: Draft,
    done: bool,
    bytes: usize,
}
impl Stream {
    fn new(provider: Provider) -> Self {
        Self {
            provider,
            line: vec![],
            draft: Draft::default(),
            done: false,
            bytes: 0,
        }
    }
    fn push(&mut self, chunk: &[u8]) -> ResultOf<()> {
        self.bytes += chunk.len();
        if self.bytes > LIMIT * 16 {
            return Err(Error::TooLarge);
        }
        for &b in chunk {
            if b == b'\n' {
                self.event()?
            } else if self.line.len() >= LIMIT {
                return Err(Error::TooLarge);
            } else {
                self.line.push(b)
            }
        }
        Ok(())
    }
    fn event(&mut self) -> ResultOf<()> {
        let buf = std::mem::take(&mut self.line);
        let mut row = std::str::from_utf8(&buf)
            .map_err(|_| Error::Invalid)?
            .trim();
        if row.is_empty() || row.starts_with(':') || row.starts_with("event:") {
            return Ok(());
        }
        if self.done {
            return Err(Error::Invalid);
        }
        if self.provider != Provider::Ollama {
            row = row.strip_prefix("data:").ok_or(Error::Invalid)?.trim()
        }
        if matches!(
            self.provider,
            Provider::LmStudio | Provider::LlamaCpp | Provider::Vllm
        ) && row == "[DONE]"
        {
            self.done = true;
            return Ok(());
        }
        let v: Value = serde_json::from_str(row).map_err(|_| Error::Invalid)?;
        if !v.is_object() {
            return Err(Error::Invalid);
        }
        let kind = v["type"].as_str().unwrap_or_default();
        if !v["error"].is_null()
            || matches!(kind, "error" | "response.failed" | "response.incomplete")
        {
            return Err(Error::Incomplete);
        }
        if tool_signal(&v) {
            return Err(Error::ToolDenied);
        }
        let (text, usage) = match self.provider {
            Provider::Ollama => {
                self.done = v["done"] == true;
                (&v["message"]["content"], &v)
            }
            Provider::LmStudio | Provider::LlamaCpp | Provider::Vllm => {
                (&v["choices"][0]["delta"]["content"], &v["usage"])
            }
            Provider::OpenAi => {
                self.done = kind == "response.completed";
                (
                    if kind == "response.output_text.delta" {
                        &v["delta"]
                    } else {
                        &Value::Null
                    },
                    &v["response"]["usage"],
                )
            }
            Provider::Anthropic => {
                self.done = kind == "message_stop";
                (
                    &v["delta"]["text"],
                    if kind == "message_start" {
                        &v["message"]["usage"]
                    } else {
                        &v["usage"]
                    },
                )
            }
        };
        if matches!(
            v["choices"][0]["finish_reason"].as_str(),
            Some("length" | "content_filter")
        ) || v["done_reason"] == "length"
            || v["delta"]["stop_reason"] == "max_tokens"
        {
            return Err(Error::Incomplete);
        }
        if let Some(t) = text.as_str() {
            if self.draft.text.len() + t.len() > LIMIT {
                return Err(Error::TooLarge);
            }
            self.draft.text.push_str(t)
        }
        if self.provider == Provider::Anthropic && kind == "message_start" {
            self.draft.cache_write = usage["cache_creation_input_tokens"].as_u64();
            self.draft.cache_read = usage["cache_read_input_tokens"].as_u64();
        }
        for (fields, slot) in [
            (
                ["input_tokens", "prompt_tokens", "prompt_eval_count"],
                &mut self.draft.input_tokens,
            ),
            (
                ["output_tokens", "completion_tokens", "eval_count"],
                &mut self.draft.output_tokens,
            ),
        ] {
            if let Some(n) = fields.iter().find_map(|k| usage[*k].as_u64()) {
                *slot = Some(n)
            }
        }
        Ok(())
    }
    fn finish(mut self) -> ResultOf<Draft> {
        if !self.line.is_empty() {
            self.event()?
        }
        if !self.done || import(&self.draft.text).is_err() {
            return Err(Error::Incomplete);
        }
        Ok(self.draft)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn offline() {
        assert_eq!(demo("demo", "hello"), demo("demo", "hello"));
        assert!(handoff("hello").unwrap().contains("\"version\":1"));
        assert!(import("\0").is_err());
        for case in [
            "demo-timeout",
            "demo-tool",
            "demo-failure",
            "demo-partial",
            "demo-malformed",
            "unlisted",
        ] {
            assert!(demo(case, "test").is_err())
        }
    }

    #[tokio::test]
    async fn fragmented_and_cancelled() {
        for (provider, line, last) in [
            (
                Provider::OpenAi,
                "data: {\"type\":\"response.output_text.delta\",\"delta\":\"für\"}",
                "data: {\"type\":\"response.completed\",\"response\":{\"usage\":{\"output_tokens\":2}}}",
            ),
            (
                Provider::Anthropic,
                "data: {\"type\":\"content_block_delta\",\"delta\":{\"text\":\"für\"}}",
                "data: {\"type\":\"message_stop\"}",
            ),
            (
                Provider::Ollama,
                "{\"message\":{\"content\":\"für\"},\"done\":false}",
                "{\"done\":true,\"eval_count\":2}",
            ),
            (
                Provider::LmStudio,
                "data: {\"choices\":[{\"delta\":{\"content\":\"für\"}}]}",
                "data: [DONE]",
            ),
        ] {
            let mut stream = Stream::new(provider);
            for b in format!("{line}\r\n{last}\n").bytes() {
                stream.push(&[b]).unwrap()
            }
            let draft = stream.finish().unwrap();
            assert_eq!(draft.text, "für");
            if matches!(provider, Provider::Ollama | Provider::OpenAi) {
                assert_eq!(draft.output_tokens, Some(2))
            }
            let mut broken = Stream::new(provider);
            broken.push(line.as_bytes()).unwrap();
            assert_eq!(broken.finish().unwrap_err(), Error::Incomplete);
            assert!(
                provider
                    .authorize("test", None, Destination::LocalOnly)
                    .is_err()
            );
            let session = provider
                .authorize(
                    "fixture",
                    provider.endpoints().1.is_none().then_some("placeholder"),
                    Destination::RemoteAllowed,
                )
                .unwrap();
            assert_eq!(session.body("hi").unwrap()["stream"], true);
            let (_tx, rx) = watch::channel(true);
            assert_eq!(
                session
                    .generate("hi", rx, |_| panic!("called transport"))
                    .await
                    .unwrap_err(),
                Error::Cancelled
            );
        }
    }
}
