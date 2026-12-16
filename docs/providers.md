# Runtimes and tools

The desktop and CLI have an offline default. A run produces draft text for human review. The adapters crate also has opt-in integration code. Loopback HTTP supports explicit one-shot drafting. Cloud HTTP and vendor CLI supervision remain unavailable in the application. An import-free module host supports local transformations. Optional MCP echo requires a private administrator profile. This separation prevents a renderer, imported skill or schedule from authorizing a connection. No account, model download, automatic fallback, login or API request is needed to start.

| Runtime | Application | Library and evidence | Remaining gate |
|---|---|---|---|
| Demo | Offline | Deterministic success, simulated CLI and local model, failure, timeout, malformed, interrupted and forbidden-tool cases | Synthetic output only |
| Manual | Human handoff | JSON input envelope and bounded plain-text draft validation | The operator checks destination and content before copying, and owns any external action |
| Codex CLI | Human handoff | Profile, optional file identification and JSONL decoding with offline success, failed exit, tool and invalid stream tests | Installed flags, authentication, environment and read isolation unverified |
| Claude Code | Human handoff | Profile and JSON result decoding with fixtures | Operator credentials, disablement of hooks, tools, MCP and persistence unverified |
| Gemini CLI | Human handoff | Noninteractive JSON profile and response decoding with fixtures | Installed version, tool isolation and authorized account unverified |
| Ollama | Supervised, live unverified | Local model listing and streaming chat on loopback port 11434 | A local endpoint may relay a remote model. Processing location unknown |
| LM Studio | Supervised, live unverified | OpenAI-compatible model listing and streaming completions on loopback port 1234 | Same destination limitation. No model loads requested by the listing operation |
| OpenAI API | Disabled | Responses API using SSE and a separate bearer credential | Remote billing, user-selected model, explicit grant and spending limit required |
| Anthropic API | Disabled | Messages API using SSE and an API key | Remote billing, user-selected model, explicit grant and spending limit required |
| [Restricted WebAssembly v1](restricted.md) | Local supervised or one scheduled occurrence | Digest validation, empty imports, metered execution, revocation and restart tested | Small text-only modules, no native clients or tools |
| [Windows stdio v1](native.md) | Supervised on Windows | Pinned example in a locked-down AppContainer, tested denial of file access, socket setup and child processes | Self-contained native executable provisioned by the operator. No scheduled execution |
| [MCP echo](mcp.md) | Optional owner registration | Tested local stdio loopback echo tool and unverified remote HTTPS echo client | See below |

All HTTP generation implementations reject local-only inference until there is verifiable destination evidence. Authenticated calls are limited to fixed API endpoints with no redirects or system proxy. The caller must enforce a separate discovery grant. The 90-second deadline, 1 MiB response limit, 64 KiB draft limit and count-only progress events keep provider responses bounded. Cancellation drops the client request. If the provider accepted it, billing and remote effects may continue. Reconcile before any retry. Missing usage is unknown. A consumer subscription does not establish API credits or authorization to relay a personal session.

## Manual review

Review the selected task, skill revision and private context locally. Copy only the approved text into a separately authorized provider or send it to the designated human. Review the returned plain text before entering it as a draft. Do not copy tokens or account data into the task or draft. The local review decision never grants a provider permission to publish, run a script or open a shell.

## Adapter extension

1. Add a typed profile in `crates/adapters/src` and an explicit, initially disabled record in `runtime::catalog`. Document supported destinations, data handling, billing and credential type. No model output selects an executable, address or credential.
2. Supply a registration port in trusted Rust. Bind provider, account handle, workspace, processing location, model, input hash, capability set, allowed interaction policy, cost ceiling and expiry to the review. Revalidate at dispatch. Keep secrets in a local OS credential service outside state and logs.
3. For HTTP implement a bounded, cancellable exchange like `Session::generate`. Pass only the current reviewed input. Reject tool requests and incomplete responses. Retain the logical run ID, record token counts when supplied and never retry an uncertain effect automatically.
4. For CLI prefer handoff until a restricted host independently verifies the actual binary, flags, credentials, managed settings, hooks, environment, filesystem and network constraints. A process group controls lifetime only. Profile flags alone do not prove safety. Define a separate authorization for unattended work.
5. Exercise the offline matrix with `cargo test --locked -p adapters -- --nocapture`. Verify malformed and truncated data, secret redaction, cancellation before send and after launch, timeouts, permission changes and usage accounting. Obtain separate authorization for a bounded live test before promoting readiness.

### Custom stdio v1

The [Windows native host](native.md) runs one pinned binary in an AppContainer with no arguments, a private staging directory, an explicit environment and a 15-second deadline. Other operating systems have no application dispatch route for this protocol. It accepts a single UTF-8 line over stdin and emits one JSON object then exits successfully. An example request and response follow.

```json
{"version":1,"task":"Summarize this fixture","response":"plain text draft only","tools":[]}
```

```json
{"version":1,"draft":"Fixture summary"}
```

See the [example provider](../examples/native/draft.rs) and [boundary test fixture](../crates/adapters/tests/fixtures/server.rs). Unknown fields, invalid versions, oversized output and nonzero exits fail. Trust the program and protect its installation and dependencies against modification. SHA-256 pinning alone cannot prevent a concurrent replacement or contain a malicious binary.

### MCP

Only the `echo` schema is accepted. The client negotiates the [2025-11-25 lifecycle](https://modelcontextprotocol.io/specification/2025-11-25/basic/lifecycle), checks server name and tools capability, lists tools and requests a separate decision for the destination and exact text. It checks the returned text against the request. The remote profile accepts a preapproved HTTPS domain and bearer token with stateless JSON responses. Stateful sessions, redirects, SSE responses and arbitrary tool names are unsupported. An administrator must vet the domain and routing before use. Local fixture coverage includes a wrong server name, denied call, digest mismatch and successful invocation.

## Protocol references

The CLI profiles follow [Codex noninteractive mode](https://learn.chatgpt.com/docs/non-interactive-mode), [Claude Code flags](https://code.claude.com/docs/en/cli-reference), [Claude Code conditions](https://code.claude.com/docs/en/legal-and-compliance) and [Gemini headless mode](https://geminicli.com/docs/cli/headless/). Use vendor-approved authentication for the particular deployment. No client or credential is redistributed.

HTTP references include [Ollama chat](https://docs.ollama.com/api/chat), [LM Studio endpoints](https://lmstudio.ai/docs/developer/rest), [OpenAI response streaming](https://developers.openai.com/api/docs/guides/streaming-responses) and [Anthropic message streaming](https://platform.claude.com/docs/en/build-with-claude/streaming). Fixture tests feed fragmented UTF-8, lost terminal events and pre-cancelled sessions into the HTTP adapters. Live authentication, network failure timing and billing remain unverified.


### Supervised local endpoints

Choose an active Manual agent, then Settings and Connections. Listing models makes an explicit discovery request to the selected loopback port. Saving the provider and model leaves all schedules offline. On an unscheduled Manual handoff, open Supervised drafting and inspect the exact text, endpoint, model, tools and cost warning. Only proceed if the processing destination and any provider charges are acceptable. Confirm Send once within five minutes. Any change to the selected model invalidates the preview. The app supplies no authentication credentials to loopback services. A hard monetary limit blocks these requests because no reliable cost ceiling is available. See [spending](spend.md).

CLI equivalents are action provider-models provider=ollama confirm=ollama, action connect agent=ID provider=ollama model=MODEL confirm=unknown-destination, action supervised-preview id=RUN, action supervise id=RUN fingerprint=HASH expires=SECONDS confirm=send-once, and action disconnect agent=ID. LM Studio uses lm-studio. Keep the desktop or headless worker running through completion. Inspect the transmission record for uncertainty after cancellation, interruption or timeout. Never retry an uncertain request automatically. No model was contacted during automated verification. The tests cover authorization refusal and provider stream fixtures, leaving live endpoints unverified.
