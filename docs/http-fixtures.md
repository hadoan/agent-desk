# Offline HTTP runtime verification

Run the following from the workspace root with locked dependencies available.

```powershell
cargo test --locked -p adapters --lib runtime:: -- --nocapture
cargo clippy --locked -p adapters --all-targets -- -D warnings
```

The [HTTP fixtures](../crates/adapters/src/runtime/http_fixtures.rs) exercise the real Rust request builder, HTTP client, response parser, cancellation channel and progress callbacks. Every HTTP case binds a fresh IPv4 loopback listener on an OS-selected ephemeral port. The test-only task scope substitutes that listener while preserving the adapter's request path. The module and substitution compile only under `cfg(test)`. Production URLs remain fixed in [runtime.rs](../crates/adapters/src/runtime.rs). The suite uses synthetic inputs and distinct dummy credentials. No provider, account session, model, model download, external host or paid call is involved.

## Coverage

| Adapter | Generation path | Response fixture | Credential check |
|---|---|---|---|
| Ollama | `/api/chat` | NDJSON with prompt and evaluation counts | No API credentials |
| LM Studio | `/v1/chat/completions` | SSE with streamed usage and a terminal marker | No API credentials |
| OpenAI | `/v1/responses` | SSE with text deltas and final response usage | Only its own synthetic bearer |
| Anthropic | `/v1/messages` | SSE with separate input and output usage events | Only its own synthetic API key and a version header |

Each adapter receives 20 synthetic generation requests. Two additional discovery requests exercise Ollama's `/api/tags` and LM Studio's `/v1/models`. The tests inspect 82 local HTTP exchanges in total.

- **Streaming and usage.** HTTP chunks split a multibyte character, and later chunks split protocol records. The returned Unicode draft and both usage counts must match. Missing usage stays unknown.
- **High-volume responses.** Each adapter receives 4,096 deltas for a 65,536-byte UTF-8 draft in 4,093-byte HTTP chunks. After losing a response before the terminal record, a separately authorized request succeeds. Additional checks cover the 1 MiB wire limit, 64 KiB line and draft limits, late tool requests and bounded progress.
- **Cancellation and loss.** A progress callback requests cancellation after the server has received the request and sent at least 1 KiB of response data. The server withholds the terminal record. A separate transport test breaks chunked encoding mid-stream. Clean EOF without a terminal record and malformed content are separate error cases. A cancellation at startup prevents dispatch. A cancellation during progress also wins when the remaining response is buffered. Failed and cancelled requests never emit finished progress.
- **Tool refusal.** Tool declarations, argument deltas and tool-related stop reasons must interrupt a text-only draft. A separate parser check covers nested output items, server tools, multiple choices and an empty tool list. No tool executes.
- **Status and retry behavior.** The server returns 307, 400, 401, 403, 408, 413, 429, 503 and 504. The client must reject redirects, classify errors and avoid another connection. Automatic retries are disabled. Each response closes its connection, and the fixture fails on a second connection during dispatch.
- **Isolation.** The server checks the request path, current input, selected model and expected auth header. No cookies, previous messages or dummy credentials from a different adapter may appear. Local discovery uses GET without credentials or a request body.

## Verify the production deadline

Run `cargo test --locked -p adapters --lib ongoing_progress_does_not_extend_the_request_deadline -- --ignored` separately. Four additional loopback requests run concurrently for about 90 seconds. Each server sends a valid text fragment every two seconds and withholds the terminal record. The generation must observe repeated progress, reach the total timeout without an automatic retry and return no draft or finished event. The outer test deadline is 110 seconds. These four exchanges are separate from the 82 fast cases.

## Limits

These tests simulate provider protocols and failure conditions. They do not establish live API compatibility, authentication, TLS behavior, actual inference location, billing, provider availability or server-side cancellation. An accepted request could still incur charges after local cancellation or a lost response. Reconcile uncertain outcomes before a new authorized attempt.
