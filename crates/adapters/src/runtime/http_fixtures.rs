//! Real HTTP/1.1 against one ephemeral loopback socket per case. The task-local
//! route is compiled only into unit tests. Test builds never use a real endpoint.
use super::*;
use std::net::Ipv4Addr;
use tokio::{
    io::{AsyncReadExt, AsyncWriteExt},
    net::{TcpListener, TcpStream},
    task::JoinHandle,
    time::timeout,
};

tokio::task_local! { static PORT:u16; }
pub(super) fn endpoint(url: &str) -> String {
    let path = reqwest::Url::parse(url).unwrap();
    // The pre-dispatch cancellation test uses no server or port.
    let port = PORT.try_with(|port| *port).unwrap_or_default();
    format!("http://127.0.0.1:{port}{}", path.path())
}

const PROVIDERS: [Provider; 6] = [
    Provider::Ollama,
    Provider::LmStudio,
    Provider::LlamaCpp,
    Provider::Vllm,
    Provider::OpenAi,
    Provider::Anthropic,
];
const INPUT: &str = "Synthetic input · Überprüfung";
const OUTPUT: &str = "Résumé · thử";
// Sixteen UTF-8 bytes per delta. 4,096 deltas fill the draft exactly.
const DELTA: &str = "é日本🚀test";
const MODEL: &str = "fixture";
const DEADLINE: Duration = Duration::from_secs(12);

#[derive(Clone, Copy, Debug)]
enum Case {
    Success,
    NoUsage,
    BrokenTransport,
    MissingTerminal,
    Cancel,
    CancelBuffered,
    Long,
    LongBroken,
    Tool,
    ToolStop,
    Status(u16),
    Malformed,
}

async fn read_request(socket: &mut TcpStream) -> (String, Value) {
    let mut buffer = Vec::new();
    while !buffer.ends_with(b"\r\n\r\n") {
        assert!(buffer.len() < 8192, "header too large");
        buffer.push(socket.read_u8().await.unwrap());
    }
    let head = String::from_utf8(buffer).unwrap().to_ascii_lowercase();
    let len = head
        .lines()
        .find_map(|line| line.strip_prefix("content-length: "))
        .map(|v| v.parse::<usize>().unwrap())
        .unwrap_or_default();
    assert!(len <= 4096);
    let mut body = vec![0; len];
    socket.read_exact(&mut body).await.unwrap();
    let request = if len == 0 {
        Value::Null
    } else {
        serde_json::from_slice(&body).unwrap()
    };
    (head, request)
}

fn credential(provider: Provider) -> Option<&'static str> {
    match provider {
        Provider::OpenAi => Some("fixture-alpha"),
        Provider::Anthropic => Some("fixture-beta"),
        _ => None,
    }
}
fn check_request(provider: Provider, headers: &str, body: &Value) {
    let path = match provider {
        Provider::Ollama => "/api/chat",
        Provider::LmStudio | Provider::LlamaCpp | Provider::Vllm => "/v1/chat/completions",
        Provider::OpenAi => "/v1/responses",
        Provider::Anthropic => "/v1/messages",
    };
    assert!(headers.starts_with(&format!("post {path} http/1.1\r\n")));
    assert!(headers.contains("content-type: application/json"));
    assert_eq!(
        headers.contains("authorization:"),
        provider == Provider::OpenAi
    );
    assert_eq!(
        headers.contains("x-api-key:"),
        provider == Provider::Anthropic
    );
    assert_eq!(
        headers.contains("fixture-alpha"),
        provider == Provider::OpenAi
    );
    assert_eq!(
        headers.contains("fixture-beta"),
        provider == Provider::Anthropic
    );
    assert!(!headers.contains("cookie:"));
    assert!(!body.to_string().contains("fixture-"));
    assert_eq!(body["model"], MODEL);
    assert_eq!(body["stream"], true);
    if provider == Provider::OpenAi {
        assert!(headers.contains("authorization: bearer fixture-alpha\r\n"));
        assert_eq!(body["tools"], json!([]));
        assert_eq!(body["store"], false);
        assert_eq!(body["input"], INPUT);
    } else {
        assert_eq!(body["messages"], json!([{"role":"user","content":INPUT}]));
        if matches!(
            provider,
            Provider::LmStudio | Provider::LlamaCpp | Provider::Vllm
        ) {
            assert_eq!(body["stream_options"]["include_usage"], true);
        }
        if provider == Provider::Anthropic {
            assert!(headers.contains("x-api-key: fixture-beta\r\n"));
            assert!(headers.contains("anthropic-version: 2023-06-01\r\n"));
        }
    }
}

fn frame(provider: Provider, object: Value) -> String {
    if provider == Provider::Ollama {
        format!("{object}\r\n")
    } else {
        format!("data: {object}\r\n\r\n")
    }
}
fn fragments(provider: Provider, case: Case) -> (String, String) {
    let include_usage = !matches!(case, Case::NoUsage);
    let mut prefix = String::new();
    if provider == Provider::Anthropic && include_usage {
        prefix += &frame(
            provider,
            json!({"type":"message_start","message":{"usage":{"input_tokens":7,"output_tokens":1,"cache_creation_input_tokens":4,"cache_read_input_tokens":11}}}),
        );
    }
    let long = matches!(case, Case::Long | Case::LongBroken);
    let text = if long { DELTA } else { OUTPUT };
    let mut delta = match provider {
        Provider::Ollama => json!({"done":false,"message":{"role":"assistant","content":text}}),
        Provider::LmStudio | Provider::LlamaCpp | Provider::Vllm => {
            json!({"choices":[{"index":0,"delta":{"content":text},"finish_reason":null}]})
        }
        Provider::OpenAi => json!({"type":"response.output_text.delta","delta":text}),
        Provider::Anthropic => {
            json!({"type":"content_block_delta","delta":{"type":"text_delta","text":text}})
        }
    };
    if long {
        prefix += &frame(provider, delta).repeat(LIMIT / DELTA.len());
    } else {
        // Ensure short fixtures still reach the progress callback.
        delta["padding"] = json!("a".repeat(1152));
        prefix += &frame(provider, delta);
    }
    let mut suffix = String::new();
    if matches!(case, Case::Tool | Case::ToolStop) {
        let tool = match (provider, matches!(case, Case::ToolStop)) {
            (Provider::Ollama, false) => {
                json!({"message":{"tool_calls":[{"function":{"name":"denied"}}]}})
            }
            (Provider::Ollama, true) => json!({"done":true,"done_reason":"tool_calls"}),
            (Provider::LmStudio | Provider::LlamaCpp | Provider::Vllm, false) => {
                json!({"choices":[{"delta":{"tool_calls":[{"index":0}]}}]})
            }
            (Provider::LmStudio | Provider::LlamaCpp | Provider::Vllm, true) => {
                json!({"choices":[{"finish_reason":"tool_calls"}]})
            }
            (Provider::OpenAi, false) => {
                json!({"type":"response.output_item.added","item":{"type":"function_call"}})
            }
            (Provider::OpenAi, true) => {
                json!({"type":"response.function_call_arguments.delta","delta":"{}"})
            }
            (Provider::Anthropic, false) => {
                json!({"type":"content_block_start","content_block":{"type":"tool_use"}})
            }
            (Provider::Anthropic, true) => {
                json!({"type":"message_delta","delta":{"stop_reason":"tool_use"}})
            }
        };
        suffix += &frame(provider, tool);
        if provider == Provider::Ollama && matches!(case, Case::ToolStop) {
            return (prefix, suffix);
        }
    }
    if matches!(case, Case::Malformed) {
        suffix += "data: {invalid}\r\n\r\n"
    }
    match provider {
        Provider::Ollama => {
            let mut last = json!({"done":true,"done_reason":"stop"});
            if include_usage {
                last["prompt_eval_count"] = json!(7);
                last["eval_count"] = json!(3)
            }
            suffix += &frame(provider, last)
        }
        Provider::LmStudio | Provider::LlamaCpp | Provider::Vllm => {
            suffix += &frame(
                provider,
                json!({"choices":[{"delta":{},"finish_reason":"stop"}]}),
            );
            if include_usage {
                suffix += &frame(
                    provider,
                    json!({"choices":[],"usage":{"prompt_tokens":7,"completion_tokens":3}}),
                )
            }
            suffix += "data: [DONE]\r\n\r\n";
        }
        Provider::OpenAi => {
            let mut last = json!({"type":"response.completed","response":{"status":"completed"}});
            if include_usage {
                last["response"]["usage"] = json!({"input_tokens":7,"output_tokens":3})
            }
            suffix += &frame(provider, last)
        }
        Provider::Anthropic => {
            if include_usage {
                suffix += &frame(
                    provider,
                    json!({"type":"message_delta","usage":{"output_tokens":3},"delta":{"stop_reason":"end_turn"}}),
                )
            }
            suffix += &frame(provider, json!({"type":"message_stop"}))
        }
    }
    (prefix, suffix)
}
fn chunk(out: &mut Vec<u8>, bytes: &[u8]) {
    out.extend_from_slice(format!("{:x}\r\n", bytes.len()).as_bytes());
    out.extend_from_slice(bytes);
    out.extend_from_slice(b"\r\n");
}
async fn one<T: Send + 'static>(listener: &TcpListener, task: JoinHandle<T>) -> T {
    tokio::select! {
        biased;
        _=listener.accept()=>panic!("automatic follow-up or redirect"),
        value=task=>value.unwrap()
    }
}
async fn exchange(provider: Provider, case: Case) -> ResultOf<Draft> {
    let listener = TcpListener::bind((Ipv4Addr::LOCALHOST, 0)).await.unwrap();
    let port = listener.local_addr().unwrap().port();
    let session = provider
        .authorize(MODEL, credential(provider), Destination::RemoteAllowed)
        .unwrap();
    let (tx, rx) = watch::channel(false);
    let task = tokio::spawn(PORT.scope(port, async move {
        let mut events = vec![];
        let result = session
            .generate(INPUT, rx, |event| {
                events.push(event);
                if matches!(case, Case::Cancel | Case::CancelBuffered)
                    && matches!(event, Progress::Received(_))
                {
                    tx.send(true).unwrap()
                }
            })
            .await;
        (result, events)
    }));
    let (mut socket, peer) = listener.accept().await.unwrap();
    assert!(peer.ip().is_loopback());
    let (headers, body) = read_request(&mut socket).await;
    check_request(provider, &headers, &body);
    if let Case::Status(code) = case {
        let redirect = format!("http://127.0.0.1:{port}/must-not-follow");
        let response = format!(
            "HTTP/1.1 {code} Test\r\nLocation: {redirect}\r\nContent-Length: 0\r\nConnection: close\r\n\r\n"
        );
        socket.write_all(response.as_bytes()).await.unwrap();
    } else if matches!(case, Case::CancelBuffered) {
        // A complete response, including its terminal marker, can be ready
        // in one poll. Cancellation from progress must still win over EOF.
        let (prefix, suffix) = fragments(provider, case);
        let len = prefix.len() + suffix.len();
        let reply = format!(
            "HTTP/1.1 200 OK\r\nContent-Length: {len}\r\nConnection: close\r\n\r\n{prefix}{suffix}"
        );
        socket.write_all(reply.as_bytes()).await.unwrap();
    } else {
        let mime = if provider == Provider::Ollama {
            "application/x-ndjson"
        } else {
            "text/event-stream"
        };
        let mut bytes=format!("HTTP/1.1 200 OK\r\nContent-Type: {mime}\r\nTransfer-Encoding: chunked\r\nConnection: close\r\n\r\n").into_bytes();
        let (prefix, suffix) = fragments(provider, case);
        let cut = prefix.find('é').unwrap() + 1;
        chunk(&mut bytes, &prefix.as_bytes()[..cut]);
        let broken = matches!(case, Case::BrokenTransport | Case::LongBroken);
        for piece in prefix.as_bytes()[cut..].chunks(4093) {
            chunk(&mut bytes, piece);
        }
        if !broken && !matches!(case, Case::Cancel | Case::MissingTerminal) {
            for piece in suffix.as_bytes().chunks(17) {
                chunk(&mut bytes, piece)
            }
        }
        if !broken && !matches!(case, Case::Cancel) {
            bytes.extend_from_slice(b"0\r\n\r\n")
        }
        socket.write_all(&bytes).await.unwrap();
        if broken {
            socket.shutdown().await.unwrap()
        }
    }
    let (result, events) = one(&listener, task).await;
    assert!(matches!(events.first(), Some(Progress::Started)));
    if matches!(case, Case::Long | Case::LongBroken) {
        let mut last = 0;
        for event in &events[1..] {
            match event {
                Progress::Received(bytes) => {
                    assert!(*bytes >= last + 1024 && *bytes <= LIMIT * 16);
                    last = *bytes;
                }
                Progress::Finished => assert!(result.is_ok()),
                Progress::Started => panic!("unexpected second request"),
            }
        }
        assert!(last >= LIMIT && events.len() <= LIMIT * 16 / 1024 + 2);
    }
    if matches!(case, Case::Cancel | Case::CancelBuffered | Case::Success) {
        assert!(
            events
                .iter()
                .any(|e| matches!(e,Progress::Received(n) if *n>=1024))
        );
    }
    assert_eq!(
        matches!(events.last(), Some(Progress::Finished)),
        result.is_ok()
    );
    result
}
async fn run(provider: Provider, case: Case) -> ResultOf<Draft> {
    timeout(DEADLINE, exchange(provider, case))
        .await
        .unwrap_or_else(|_| panic!("fixture stalled for {provider:?}/{case:?}"))
}
#[tokio::test]
async fn fragmented_streams_usage_and_isolated_credentials() {
    for provider in PROVIDERS {
        let draft = run(provider, Case::Success).await.unwrap();
        assert_eq!(draft.text, OUTPUT);
        assert_eq!(
            (draft.input_tokens, draft.output_tokens),
            (Some(7), Some(3))
        );
        if provider == Provider::Anthropic {
            assert_eq!((draft.cache_write, draft.cache_read), (Some(4), Some(11)));
        }
        let unknown = run(provider, Case::NoUsage).await.unwrap();
        assert_eq!((unknown.input_tokens, unknown.output_tokens), (None, None));
        let bad = if credential(provider).is_some() {
            None
        } else {
            Some("fixture-secret")
        };
        assert!(matches!(
            provider.authorize(MODEL, bad, Destination::RemoteAllowed),
            Err(Error::Authorization)
        ));
        assert!(matches!(
            provider.authorize(MODEL, Some("invalid\r\nheader"), Destination::RemoteAllowed),
            Err(Error::Authorization)
        ));
    }
}
#[tokio::test]
async fn loss_cancellation_and_no_retry() {
    for provider in PROVIDERS {
        for (case, error) in [
            (Case::Cancel, Error::Cancelled),
            (Case::CancelBuffered, Error::Cancelled),
            (Case::BrokenTransport, Error::Unavailable),
            (Case::MissingTerminal, Error::Incomplete),
            (Case::Malformed, Error::Invalid),
        ] {
            assert_eq!(
                run(provider, case).await.unwrap_err(),
                error,
                "{provider:?}/{case:?}"
            );
        }
    }
}
#[tokio::test]
async fn cancellation_at_start_prevents_dispatch() {
    let server = TcpListener::bind((Ipv4Addr::LOCALHOST, 0)).await.unwrap();
    let port = server.local_addr().unwrap().port();
    let session = Provider::Ollama
        .authorize(MODEL, None, Destination::RemoteAllowed)
        .unwrap();
    let (tx, rx) = watch::channel(false);
    let mut started = false;
    let task = PORT.scope(
        port,
        session.generate(INPUT, rx, |event| {
            assert!(matches!(event, Progress::Started) && !started);
            started = true;
            tx.send(true).unwrap();
        }),
    );
    tokio::select! {
        biased;
        _ = server.accept() => panic!("sent cancelled request"),
        result = timeout(DEADLINE, task) => {
            assert_eq!(result.unwrap().unwrap_err(), Error::Cancelled);
        }
    }
    assert!(started);
}

#[tokio::test]
async fn long_stream_loss_then_fresh_request_preserves_exact_unicode_and_usage() {
    let expected = DELTA.repeat(LIMIT / DELTA.len());
    assert_eq!(expected.len(), LIMIT);
    for provider in PROVIDERS {
        // An interrupted body with a full draft must not be accepted.
        assert_eq!(
            run(provider, Case::LongBroken).await.unwrap_err(),
            Error::Unavailable
        );
        let draft = run(provider, Case::Long).await.unwrap();
        assert_eq!(draft.text, expected);
        assert_eq!(
            (draft.input_tokens, draft.output_tokens),
            (Some(7), Some(3))
        );
    }
}

#[test]
fn long_stream_limits_are_independent_and_include_late_frames() {
    for provider in PROVIDERS {
        let (prefix, suffix) = fragments(provider, Case::Long);
        let mut stream = Stream::new(provider);
        for piece in prefix.as_bytes().chunks(73) {
            stream.push(piece).unwrap();
        }
        assert_eq!(stream.draft.text.len(), LIMIT);
        let (extra, _) = fragments(provider, Case::Success);
        assert_eq!(stream.push(extra.as_bytes()), Err(Error::TooLarge));
        assert_eq!(stream.draft.text.len(), LIMIT);

        let mut stream = Stream::new(provider);
        stream.push(prefix.as_bytes()).unwrap();
        let (_, tool) = fragments(provider, Case::ToolStop);
        assert_eq!(stream.push(tool.as_bytes()), Err(Error::ToolDenied));

        // The wire limit counts all framing, including empty lines.
        let mut stream = Stream::new(provider);
        stream.push(prefix.as_bytes()).unwrap();
        let padding = LIMIT * 16 - prefix.len() - suffix.len();
        stream.push(&vec![b'\n'; padding]).unwrap();
        stream.push(suffix.as_bytes()).unwrap();
        assert_eq!(stream.bytes, LIMIT * 16);
        assert_eq!(stream.push(b"\n"), Err(Error::TooLarge));

        // An unterminated record cannot keep growing to the wire limit.
        let mut stream = Stream::new(provider);
        stream.push(&vec![b'x'; LIMIT]).unwrap();
        assert_eq!(stream.push(b"x"), Err(Error::TooLarge));
        assert_eq!(stream.line.len(), LIMIT);
    }
}
#[tokio::test]
async fn refusals_including_stop_signals() {
    for provider in PROVIDERS {
        for case in [Case::Tool, Case::ToolStop] {
            assert_eq!(
                run(provider, case).await.unwrap_err(),
                Error::ToolDenied,
                "{provider:?}/{case:?}"
            );
        }
    }
}
#[tokio::test]
async fn status_codes_do_not_redirect_or_retry() {
    for provider in PROVIDERS {
        for (status, expected) in [
            (307, Error::Invalid),
            (400, Error::Invalid),
            (401, Error::Authorization),
            (403, Error::Authorization),
            (408, Error::Timeout),
            (413, Error::TooLarge),
            (429, Error::RateLimited),
            (503, Error::Unavailable),
            (504, Error::Timeout),
        ] {
            assert_eq!(
                run(provider, Case::Status(status)).await.unwrap_err(),
                expected,
                "{provider:?}/{status}"
            );
        }
    }
}
#[test]
fn nested_tools_and_multiple_choices_are_rejected() {
    for event in [
        json!({"response":{"output":[{"type":"message"},{"type":"web_search_call"}]}}),
        json!({"content_block":{"type":"server_tool_use"}}),
        json!({"choices":[{"delta":{"content":"draft"}},{"delta":{"function_call":{"name":"denied"}}}]}),
        json!({"message":{"content":[{"type":"tool_use"}]}}),
        json!({"delta":{"type":"input_json_delta"}}),
    ] {
        assert!(tool_signal(&event))
    }
    assert!(!tool_signal(
        &json!({"message":{"content":"text","tool_calls":[]}})
    ));
}
#[tokio::test]
async fn discovery_has_no_credentials_and_never_starts_inference() {
    for provider in [
        Provider::Ollama,
        Provider::LmStudio,
        Provider::LlamaCpp,
        Provider::Vllm,
    ] {
        timeout(DEADLINE, async {
            let listener = TcpListener::bind((Ipv4Addr::LOCALHOST, 0)).await.unwrap();
            let port = listener.local_addr().unwrap().port();
            let task = tokio::spawn(PORT.scope(port, provider.discover()));
            let (mut socket, _) = listener.accept().await.unwrap();
            let (headers, body) = read_request(&mut socket).await;
            let (path, response) = if provider == Provider::Ollama {
                ("/api/tags", json!({"models":[{"name":"fixture"}]}))
            } else {
                ("/v1/models", json!({"data":[{"id":"fixture"}]}))
            };
            assert!(headers.starts_with(&format!("get {path} http/1.1")));
            assert!(
                body.is_null()
                    && !headers.contains("authorization:")
                    && !headers.contains("x-api-key:")
            );
            let body = response.to_string();
            socket
                .write_all(
                    format!(
                        "HTTP/1.1 200 OK\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}",
                        body.len()
                    )
                    .as_bytes(),
                )
                .await
                .unwrap();
            assert_eq!(one(&listener, task).await.unwrap(), vec!["fixture"]);
        })
        .await
        .unwrap()
    }
}

// Run separately from fast CI. Keep traffic flowing well beyond the
// connection timeout to check the total deadline across body reads.
#[tokio::test]
#[ignore = "uses the production 90-second deadline on local sockets"]
async fn ongoing_progress_does_not_extend_the_request_deadline() {
    let mut tasks = tokio::task::JoinSet::new();
    for provider in PROVIDERS {
        tasks.spawn(async move {
            let listener = TcpListener::bind((Ipv4Addr::LOCALHOST, 0)).await.unwrap();
            let port = listener.local_addr().unwrap().port();
            let session = provider
                .authorize(MODEL, credential(provider), Destination::RemoteAllowed)
                .unwrap();
            let (_keep_open, rx) = watch::channel(false);
            let start = std::time::Instant::now();
            let mut request = tokio::spawn(PORT.scope(port, async move {
                let mut events = Vec::new();
                let result = session
                    .generate(INPUT, rx, |event| events.push(event))
                    .await;
                (result, events)
            }));
            let (mut socket, peer) = listener.accept().await.unwrap();
            assert!(peer.ip().is_loopback());
            let (headers, body) = read_request(&mut socket).await;
            check_request(provider, &headers, &body);
            socket
                .write_all(
                    b"HTTP/1.1 200 OK\r\nTransfer-Encoding: chunked\r\nConnection: close\r\n\r\n",
                )
                .await
                .unwrap();
            let mut bytes = Vec::new();
            chunk(&mut bytes, fragments(provider, Case::NoUsage).0.as_bytes());
            let mut interval = tokio::time::interval(Duration::from_secs(2));
            let (result, events) = loop {
                tokio::select! {
                    biased;
                    result = &mut request=>break result.unwrap(),
                    _=listener.accept()=>panic!("automatic follow-up"),
                    _=interval.tick()=>{
                        if socket.write_all(&bytes).await.is_err(){break request.await.unwrap();}
                    }
                }
            };
            assert!(
                matches!(result, Err(Error::Timeout)),
                "{provider:?}: {result:?}"
            );
            assert!(start.elapsed() >= Duration::from_secs(89));
            assert!(matches!(events.first(), Some(Progress::Started)));
            assert!(
                events
                    .iter()
                    .filter(|e| matches!(e, Progress::Received(_)))
                    .count()
                    >= 10
            );
            assert!(!events.iter().any(|e| matches!(e, Progress::Finished)));
        });
    }
    timeout(Duration::from_secs(110), async {
        while let Some(done) = tasks.join_next().await {
            done.unwrap();
        }
    })
    .await
    .expect("stream survived the total deadline");
}
