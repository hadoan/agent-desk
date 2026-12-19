# Runtimes and tools

The desktop and CLI have an offline default. A run produces draft text for human review. The adapters crate also has opt-in integration code. Loopback HTTP supports explicit one-shot drafting. Windows supports individual Codex CLI drafts and bounded objective teams with ChatGPT sign-in. Windows supports supervised drafts through the Claude API and Claude Code CLI with a workspace Anthropic API key. Direct OpenAI API and Gemini CLI automation remain disabled. An import-free module host supports local transformations. Optional MCP echo requires a private administrator profile. This separation prevents a renderer, imported skill or schedule from authorizing a connection. No account, model download, automatic fallback, login or API request is needed to start.

| Runtime | Application | Library and evidence | Remaining gate |
|---|---|---|---|
| Demo | Offline | Deterministic success, simulated CLI and local model, failure, timeout, malformed, interrupted and forbidden-tool cases | Synthetic output only |
| Manual | Human handoff | JSON input envelope and bounded plain-text draft validation | The operator checks destination and content before copying, and owns any external action |
| [Codex CLI with ChatGPT](#codex-with-chatgpt-sign-in) | Supervised on Windows | Verified Store installation, exact profile, signed-out checks and synthetic process lifecycle | Sign in separately for each workspace. Individual sends or a team authorized within the objective run budget |
| Claude Code | Windows supervised draft or human handoff | Pinned executable and JSON result decoding | API billing or Claude account plan usage. Every in-app draft requires send approval unless the owner relaxed the [approval mode](#approval-mode) |
| Gemini CLI | Human handoff | Noninteractive JSON profile and response decoding with fixtures | Installed version, tool isolation and authorized account unverified |
| Ollama | Supervised, live unverified | Local model listing and streaming chat on loopback port 11434 | A local endpoint may relay a remote model. Processing location unknown |
| LM Studio | Supervised, live unverified | OpenAI-compatible model listing and streaming completions on loopback port 1234 | Same destination limitation. No model loads requested by the listing operation |
| llama.cpp | Supervised, live unverified | OpenAI-compatible server on loopback port 8080 | No API key sent. Processing location unknown |
| vLLM | Supervised, live unverified | OpenAI-compatible server on loopback port 8000 | No API key sent. Processing location unknown |
| OpenAI API | Disabled | Responses API using SSE and a separate bearer credential | Remote billing, user-selected model, explicit grant and spending limit required |
| Claude API (Anthropic) | Supervised on Windows | Messages API with streamed text and a workspace credential | Separate API billing. Live usage unverified |
| [Restricted WebAssembly v1](restricted.md) | Local supervised or one scheduled occurrence | Digest validation, empty imports, metered execution, revocation and restart tested | Small text-only modules, no native clients or tools |
| [Windows stdio v1](native.md) | Supervised on Windows | Pinned example in a locked-down AppContainer, tested denial of file access, socket setup and child processes | Self-contained native executable provisioned by the operator. No scheduled execution |
| [MCP echo](mcp.md) | Optional owner registration | Tested local stdio loopback echo tool and unverified remote HTTPS echo client | See below |

All HTTP generation implementations reject local-only inference until there is verifiable destination evidence. Authenticated calls are limited to fixed API endpoints with no redirects or system proxy. The caller must enforce a separate discovery grant. The 90-second deadline, 1 MiB response limit, 64 KiB draft limit and count-only progress events keep provider responses bounded. Cancellation drops the client request. If the provider accepted it, billing and remote effects may continue. Reconcile before any retry. Missing usage is unknown. A consumer subscription does not establish API credits or authorization to relay a personal session.

## Codex with ChatGPT sign-in

Use this for one text draft at a time or [authorize a Codex team](cli.md#run-a-codex-team-on-one-objective) to select, discuss and draft work on a single objective. Codex contacts OpenAI at sign-in and for each authorized send. Generation uses the [Codex CLI with ChatGPT sign-in](https://developers.openai.com/codex/auth/). Your account needs access to Codex. Plan limits or credits may apply. Agent Desk never asks for an API key for this connection and cannot switch to API billing. This is a separate workspace login. It does not import cookies, browser profiles or an existing chat.

1. In the workspace you intend to use, open **Settings → AI Providers → Check Codex CLI**. Check the Microsoft Store path, version and SHA-256. The supported Windows profile accepts Store packages containing `codex-cli 0.177.4` or `codex-cli 0.178.0-alpha.5`. Other versions need a new compatibility check by the maintainers. Avoid installing older versions to work around this gate.
2. Select **Sign in with ChatGPT**. The official Codex login opens in a separate console. Complete the browser flow using the intended ChatGPT account. Agent Desk checks automatically when you return and periodically for up to five minutes. **Stop checking** ends the wait without closing the browser. Use **Check again** if the wait expired. If the browser does not open, follow the instructions in the official console. A PowerShell fallback is available in the panel. Keep its workspace-specific home and keyring setting intact. A successful launch does not prove that login succeeded.
3. Choose an active agent. Leave the model blank for the CLI default or enter the exact model ID provided by your plan. Disable enabled schedules for this agent and finish or cancel its active work before switching. Select **Review connection** and confirm. Alternatively open an agent under **Agents**, choose **Codex CLI · ChatGPT**, check the installation and save. No task is sent during setup.
4. Start with a harmless test task. Claim it for this agent and use **Preview** and **Run now**. This prepares a request. In the run panel select **Preview Codex request** and inspect the destination, selected model, task, reviewed skill and included memory. Remove anything you cannot share before continuing. Choose **Send once** and confirm within five minutes. Activity retains the request if you close the panel before sending.
5. Check the returned text and token counts in Activity. The draft goes to human review. Approval records a decision. A human handles any delivery separately.

**Limits.** The workspace must allow Manual handoff and Supervised drafting. A configured monetary ceiling blocks this integration because an exact cost bound is unavailable. Scheduled sends are disabled. The account is selected in the official login window. The status check only confirms the kind of local session. It cannot verify the account's plan, remaining usage or model entitlement. If a binary changes, check it and reconnect before requesting work. If the outcome is uncertain, check the account and Activity before any new request. An interrupted or late result cannot restart the job.

**Local data and sign-out.** Each workspace has its own `codex-<slug>.local` folder below the Agent Desk data root. Codex manages its own credentials in the Windows keyring. Do not copy this folder into Git or a backup for another device. Disconnect returns an agent to Manual, cancels its pending work and leaves the workspace signed in for other agents. To end the current workspace session, finish or cancel any running Codex request. Open **Settings → AI Providers**, select **Check Codex CLI** if the status is unknown, then select **Sign out → Confirm sign out**. Agent Desk checks the result with Codex. The workspace keeps its agents and model choices. Earlier send approvals expire. After signing in again, review the request again before sending. Other workspaces and the regular terminal use separate profiles.

**Execution boundary.** The adapter verifies the installed package, executable digest and local authentication before dispatch. It uses [ephemeral structured execution](https://developers.openai.com/codex/noninteractive/) in a temporary directory, removes inherited secrets, suppresses user configuration and disables shell tools, hooks, plugins, computer use, web search and subagents. It accepts a single completed text turn. Tool activity, malformed output, unsuccessful exit, timeout or excessive output fail the run. The profile trusts the official CLI and the operating system. The CLI itself must access its credential store and OpenAI. The local AppContainer provider has a separate execution boundary. No ticket checkout, GitHub token or arbitrary tool is granted to Codex.

**Offline verification.** Run `pwsh -NoProfile -File scripts/codex-check.ps1` from the repository root with the Store CLI and the release build installed locally. This starts a disposable broker and checks two signed-out workspaces. It never requests a login or generation. Run `cargo test --locked -p adapters --lib codex:: -- --include-ignored` for the installed flag check and synthetic process cases. The engine tests substitute a fixture at the provider boundary. Live authentication and inference require workspace owner authorization.

## Claude API on Windows

1. Use a dedicated Anthropic API account or workspace with an approved spending limit. Check prices and set the limit in the Anthropic Console before connecting. Agent Desk cannot verify the external limit or guarantee a price. A configured Agent Desk hard budget blocks this provider.
2. In **Settings → Connections**, select **Claude API · Anthropic**. Copy the address shown for this workspace, for example `AgentDesk/anthropic/one`. In **Windows Credential Manager → Windows Credentials → Add a generic credential**, use that exact address, a descriptive username and your Anthropic API key as the password. Use a standard `sk-ant-api…` key. Never paste the key into Agent Desk. The address uses the workspace slug under your current Windows login. Data folders with the same slug share the credential.
3. Choose an active Manual agent, enter the exact Claude model ID authorized for your API account, review and confirm. CLI equivalent is `action connect agent=ID provider=anthropic model=MODEL confirm=paid-api-limit`. Setup does not contact Anthropic.
4. Open an unscheduled Manual run in Activity. Under **Supervised drafting**, preview the complete input and model. **Send once** and confirm within five minutes to send to `https://api.anthropic.com/v1/messages` with no tools and a maximum of 1024 output tokens. Review the draft separately. An interrupted request may incur charges.
5. Disconnect the agent to stop using this provider. Remove the Windows credential separately and revoke the key in Anthropic Console if required. The credential is read at dispatch, so check which account owns the current key before confirming.

## Supervised Claude Code on Windows

Install the native Claude Code executable and use its full path. In Settings → Connections choose Claude Code, enter the path and SHA-256, then select the model and effort. The CLI can also assign the same connection to several agent IDs in one operation.

```powershell
$pin = (Get-FileHash -LiteralPath $claude -Algorithm SHA256).Hash.ToLowerInvariant()
agentdesk --workspace corely provider connect --agent 'agent-a,agent-b' --provider claude --model opus --effort high --path $claude --sha256 $pin --confirm claude-code
```

This changes connected Codex agents to the Manual runtime with a Claude Code connection. Prepare a run and review the exact input before approving a send. Claude Code uses bare mode with tools, hooks, MCP and session persistence disabled. Store an Anthropic API key as the password of the Windows generic credential `AgentDesk/anthropic/<workspace>`. Interactive Claude sign-in does not supply credentials to this mode. Provider charges are unknown at approval, so an Agent Desk hard spending limit blocks the send. Reconnect after updating the executable. Codex-only team automation and coding jobs are separate features.

### Use your Claude account instead of an API key

Add `--auth sign-in` to the connect command, or choose **Claude account** as the sign-in method in the desktop. Agent Desk then runs the pinned executable in print mode with the Claude account already signed in for your Windows user. It passes no API key and reads none. Sign in once with **Open Claude Code** before the first send.

```powershell
agentdesk --workspace corely provider connect --agent 'agent-a,agent-b' --provider claude --model opus --effort high --path $claude --sha256 $pin --confirm claude-code --auth sign-in
```

Each send still needs a preview and approval unless the [approval mode](#approval-mode) covers the run. The request runs with `--safe-mode`, no tools, no MCP servers, hooks disabled and no session persistence, in an empty temporary directory. Unlike bare mode it reads your Claude Code user configuration to find the sign-in. Usage counts against your Claude plan limits, and extra usage charges may apply if your plan allows them. Agent Desk cannot see that cost, so a hard spending limit still blocks the send. Check that your plan permits this use.

## Interactive Claude Code launcher on Windows

For a connected Claude Code agent, choose **Open Claude Code** in Settings → Connections or on a prepared Manual run. Agent Desk opens the pinned official executable in a new console with the saved model and effort. The session name identifies the workspace and agent. Sign in directly in that console with your Claude account. The launcher does not use a workspace API key or pass task input. Review the run input, paste it into Claude Code yourself, and use **Submit result** to return the draft to Agent Desk.

To open the same terminal from a local CLI session, run `agentdesk --workspace corely provider claude-launch --agent cpo`. This opens a human-controlled session. Supervised sends in Agent Desk use the separate API-backed connection described above.

## Claude Code in your terminal

For a Manual run, review the input and provide only authorized content to Claude Code in your own trusted terminal. Use `claude -p --output-format json` with input on stdin. Check the exit status and returned content. In Activity open **Import Claude Code JSON**, paste one successful result object and choose **Import draft**. The CLI result command accepts `format=claude-json` with the JSON in `text`. The draft contains only the result text. Imported metadata cannot establish identity, usage, billing or tool isolation. Plain text still uses **Submit result**.

## Approval mode

Every step asks by default. The owner can relax the run loop for one workspace in **Settings → Access and limits → Approval mode**, or with `agentdesk --workspace W action approval-mode mode=MODE version=N confirm=MODE`. Read `version` from `policy.version` in `state`. Relaxing repeats the mode as `confirm`. Returning to a stricter mode needs no confirmation.

| Mode | Start | Provider send | Draft review |
|---|---|---|---|
| `manual` | Preview, then start | Preview, then `send-once` | Owner decides |
| `plan` | Preview, then start with the returned `plan` | Sent once without another confirmation | Owner decides |
| `auto` | Start directly | Sent once without another confirmation | Approved and recorded as `mode:auto` |

A run is stamped with the mode when the owner starts it. Its `approval` field, the start receipt and the transmission record show that stamp. The current mode caps it, so tightening takes effect at once. Relaxing never reaches back to runs started earlier.

The mode covers only runs the owner starts by hand. Scheduled runs, objective tasks and task selections keep every manual step. A restricted WebAssembly module still needs its file for each send. Restricting **Supervised drafting** or **Approve draft** outranks the mode. The monthly run limit, spending limits and pause apply unchanged. A hard spending limit still blocks a provider whose cost is unknown.

No mode publishes anything. Posts, browser writes, Git publication, external tools, skill and publisher trust, provider connections and workflow gates always need their own confirmation. An approved draft is still only a decision. A human handles delivery and records the receipt.

A send starts at most once per run. If it cannot start, for example because the provider is busy or the request fails a check, the run waits in Activity for the usual review. An interrupted send is never repeated. An emergency stop and a restore both return the workspace to `manual`.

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

For **llama.cpp** or **vLLM**, start your server separately with a chat model. Bind it to `127.0.0.1` on port `8080` for llama.cpp or `8000` for vLLM. Agent Desk expects `GET /v1/models` and streaming `POST /v1/chat/completions` without authentication. Select **List models** and use the exact ID returned by the server. For the CLI examples below, replace every occurrence of `ollama` with `llama-cpp` or `vllm`, including the discovery confirmation.

Choose an active Manual agent, then Settings and Connections. Listing models makes an explicit discovery request to the selected loopback port. Saving the provider and model leaves all schedules offline. On an unscheduled Manual handoff, open Supervised drafting and inspect the exact text, endpoint, model, tools and cost warning. Only proceed if the processing destination and any provider charges are acceptable. Confirm Send once within five minutes. Any change to the selected model invalidates the preview. The app supplies no authentication credentials to loopback services. A hard monetary limit blocks these requests because no reliable cost ceiling is available. See [spending](spend.md).

CLI equivalents are action provider-models provider=ollama confirm=ollama, action connect agent=ID provider=ollama model=MODEL confirm=unknown-destination, action supervised-preview id=RUN, action supervise id=RUN fingerprint=HASH expires=SECONDS confirm=send-once, and action disconnect agent=ID. LM Studio uses lm-studio. Keep the desktop or headless worker running through completion. Inspect the transmission record for uncertainty after cancellation, interruption or timeout. Never retry an uncertain request automatically. No model was contacted during automated verification. The tests cover authorization refusal and provider stream fixtures, leaving live endpoints unverified.
