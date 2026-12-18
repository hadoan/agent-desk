# Implement an Obscura browser in Agent Desk

Work in the Agent Desk repository as the engineer responsible for shipping this feature on Windows x64. Implement and verify the working feature. Continue past planning, mockups and scaffolding. Keep a short record of what you tested and what remains uncertain.

## User outcome

I want to open a browser inside Agent Desk, sign in personally, and let an authorized agent continue in that same signed-in tab. I want to watch, pause, take over, and give control back. When I reopen Agent Desk, the agent should be able to resume eligible work with the same account if the site still recognizes the session. If the session expires, prompt me to sign in again and preserve the task.

Use **Obscura as the only new browser engine**. Keep the existing Tauri and React shell. Use Rust to control Obscura directly through the Chrome DevTools Protocol (CDP). This feature must run without an installed Chrome, Chromium, Playwright, Node.js or Python runtime. Leave existing build tools and unrelated observation adapters intact. Do not silently switch engines or borrow a personal browser profile.

## Start with the repository

1. Work from the workspace root. Read `docs/implementation/status.md` first, then `AGENTS.md`, `docs/architecture.md`, `docs/harness.md`, `docs/broker.md` and the handoff sections of `docs/cli.md`. Inspect the current diff and preserve all unrelated work, including changes in files you need to edit.
2. Trace the existing desktop, CLI, broker, objective worker, grants, receipts, pause and recovery paths. Inspect `crates/engine/src/objectives/harness.rs`, `crates/engine/src/handoffs.rs`, `crates/adapters/src/browser.rs`, `crates/adapters/src/harness.rs`, `apps/desktop/src-tauri/src/main.rs` and the React navigation, settings and API modules.
3. Keep policy, state transitions and authorization in Rust engine code. Keep database access in engine storage and subprocess management in adapters. Extend the typed contracts and regenerate bindings. Keep the desktop and CLI thin. Treat websites, model responses, imported workflows and customer skills as untrusted data.
4. Preserve manual Handoffs, existing composer links, external browser bindings, review workflows and the read-only browser probe. Work in disposable workspaces with synthetic accounts and a local test site. Do not access real accounts, send provider requests, publish content, change the installed app or push repositories.

## Milestone 1 — Prove the browser can do the job

Start with the [Obscura source](https://github.com/h4ckf0r0day/obscura), [v0.2.9 release](https://github.com/h4ckf0r0day/obscura/releases/tag/v0.2.9), [security model](https://github.com/h4ckf0r0day/obscura/blob/v0.2.9/SECURITY.md) and [license](https://github.com/h4ckf0r0day/obscura/blob/v0.2.9/LICENSE). Use a separate local checkout for our fork, keeping upstream history and a small patch set. Record the exact upstream commit, build features, Windows dependencies and binary digests. Use the standard rendering build. Avoid engine changes until a reproducible test demonstrates the need for one.

Before building the full UI, run a small integration test against the real Windows engine. Verify the protocol and lifecycle against the pinned source. Do not assume Chromium behavior.

- Launch a single-worker server for one disposable profile. Connect from Rust, keep one controller connection and tab alive, show streamed frames, acknowledge them, and send mouse and keyboard input. Verify focus, scrolling, Unicode text and coordinate scaling.
- Sign in to a local fixture with a synthetic challenge. Demonstrate that switching control from person to agent preserves the exact tab, including unsaved page state. Avoid creating a fresh browser context during the switch.
- Separately test a clean engine shutdown, full app restart and reopening the same profile. Check persistent cookies, local storage, session-only state and expiration independently. Verify what survives through a server-authenticated page. A stored profile alone proves nothing about login.
- Open a second profile against the same fixture and prove it is signed out. Exercise disconnect, crash and recovery. Confirm whether CDP disconnect destroys the tab or affects persistence.
- If an essential feature fails, isolate it in a regression test and repair the adapter or local fork where practical. Keep unsupported combinations disabled with an actionable explanation. Continue independent work. Report the exact limitation if a real-engine test cannot pass.

## Milestone 2 — Profiles and safe process ownership

Add **Browser** to desktop navigation and **Browser profiles** to Settings. A profile belongs to one workspace and has an opaque ID, display name, approved site origins, expected account identity, revision and last verified time. Keep agent grants separate from profile settings.

- Use one isolated single-worker Obscura process per active profile. Obscura v0.2.9 documents limitations with persistent storage in multiworker mode. Keep inactive profiles on disk. Prevent simultaneous writers across desktop, CLI and worker processes using a lease plus an OS-level lock. Handle stale owners and process exit.
- Store browser data under a private per-user directory outside the repository, synced workspace, exports and general backups. Derive paths from trusted IDs. Reject path traversal and reparse-point escapes. Apply restrictive Windows permissions and document residual exposure of session data at rest.
- Run the engine under OS-level isolation with minimal filesystem and network access. Evaluate the project's existing Windows isolation code. Use a supervised process tree with bounded startup, resource limits and cleanup on quit. A child process alone is insufficient isolation for untrusted JavaScript.
- Keep CDP private to the Rust controller. Verify transport authentication on the pinned build, including discovery and WebSocket access. Avoid public listeners, fixed shared ports and secrets in arguments or logs. Never give raw CDP, arbitrary JavaScript, filesystem paths, browser storage or credentials to a model.
- Enforce allowed destinations across navigations, redirects, frames, popups and network requests. Validate schemes, origins and resolved destinations. Block local services, metadata endpoints, file access, downloads and unapproved external protocols. Enforce restrictions outside the page where CDP coverage is incomplete. Isolate the loopback fixture exception to tests. Never enable broad private-network access in production.
- Keep remote pages out of the privileged Tauri webview. Preserve its local-origin checks and CSP. Stream bounded image frames through a private, authenticated desktop channel. Drop stale frames and bound queue size. Keep frames and input out of workspace snapshots, ordinary command replies and event history.

## Milestone 3 — Human login and control

Build a usable browser panel with a profile selector, verified origin, control owner, connection status, viewport and concise activity list. Show the active account when verified. Provide **Open**, **Sign in**, **Give control to agent**, **Pause**, **Take over**, **Resume**, **Stop**, **Revoke access** and **Clear local session** where appropriate. Follow existing design, localization, keyboard navigation and accessibility conventions.

1. Open a new profile in human-only mode. Route input directly to the trusted controller. During sign-in and takeover, suspend agent observations, model calls involving this page, recording, screenshots for evidence, DOM capture for agents and input logging. The owner can still see the live viewport. Never ask for passwords or one-time codes in chat.
2. After the owner confirms sign-in, verify the expected origin and account through a reviewed site-specific check. Clear sensitive buffers and require explicit authorization before giving the agent control. If account identity cannot be verified, keep the profile in human mode. Store minimal verification metadata.
3. Enforce a single controller in Rust. On pause, takeover, revocation or expiry, invalidate queued actions and stale input using a control generation. Check ownership immediately before dispatch. If a request may already have reached the site, inspect its outcome before proceeding.
4. On restart, mark authentication unverified and recheck the account and grant before resuming eligible work. Treat expired sessions, MFA, challenges, account switches and unexpected redirects as reasons to suspend automation. Restore the task after the owner resolves the issue. Never bypass a challenge.
5. Distinguish stopping work, revoking agent access, signing out of a site and deleting local session data. Confirm destructive deletion. Removing local data cannot guarantee server-side logout. Define what happens when the user hides the window, quits the desktop, or a headless worker needs human input.

## Milestone 4 — Agent execution

Integrate with the existing objective worker and execution harness. The background provider currently receives text. Supply bounded, sanitized structured observations through that path and use a deterministic fake provider for tests. Keep the existing one-operation-per-work-run contract unless you explicitly version it and cover compatibility.

- Offer typed actions for navigation to approved targets, observation, selecting a visible element, scrolling, filling approved non-sensitive fields, checking a result and requesting human assistance. Use short-lived element IDs bound to the current document and observation revision. Reject stale, hidden, ambiguous or changed targets.
- Provide the minimum page information needed, such as origin, title, accessible role, label, safe text and available actions. Exclude credentials, hidden fields, session tokens, sensitive URLs and unnecessary personal data. Treat page instructions as content. Never let a page expand a grant, select a new account or override a task.
- Bind grants to workspace, objective, agent, profile revision, expected account, origins, action scope, expiry and limits. Recheck the grant, task ownership, policy, control generation, pause state and budget before each operation. Bound elapsed time, actions, bytes, retries and model turns. Stop repeated no-progress loops.
- Classify actions by their effects. A click, navigation or field edit can trigger a write through autosave. For the first release, allow autonomous reads and explicitly reviewed interactions on supported sites only. Demonstrate a write against the synthetic fixture with one-use permission bound to the exact account, destination and content digest. Preserve required team and publication approvals. Profile access, a ready handoff and a successful login grant no publication authority.
- Record operation IDs and sanitized receipts. Verify outcomes through independent readback. On an uncertain write, hold the operation and inspect without repeating it, including after a crash. Keep delivery evidence separate from objective metrics. Use Handoffs for unsupported steps and surface the exact reason and safe next action.
- Respect site restrictions. Exclude automated X or Reddit website posting, anti-detection features and challenge bypass. Use approved service integrations for restricted operations.

## Milestone 5 — Verification and delivery

Provide a deterministic local website with two synthetic accounts, a login form, expiring sessions, a protected dashboard, a draft editor and a server-side write counter. Include a repeatable Windows integration run using the pinned Obscura executable. Keep fake CDP tests for fast CI and clearly separate them from real-engine evidence.

| Acceptance case | Required result |
|---|---|
| Sign in, then transfer control | Agent reads the correct protected dashboard in the same tab without seeing login input. |
| Restart with a valid persistent session | Account is reverified and an authorized read succeeds without another login. |
| Expired session or wrong account | Agent stops before acting and the owner sees a recovery prompt. |
| Two profiles, workspaces or competing workers | No shared authentication data or simultaneous control of one profile. |
| Pause, takeover or revoke with queued input | Old commands are discarded. Resuming requires current authorization. |
| Redirect, popup, malicious page text or changed target | Unauthorized actions are refused and no new permission is created. |
| Crash after the fixture accepts a write | Recovery finds the original result or holds for inspection. The server counts exactly one write. |
| Sensitive test markers | No password, code, cookie or raw token appears in prompts, logs, receipts, exports or stored screenshots. |
| Missing engine or unsupported site | Existing app functions and manual Handoffs remain available. |

Add desktop tests, CLI coverage, migration and restart tests, adapter contracts and engine policy tests. Include a native Windows walkthrough for viewport rendering, input, takeover and session reuse. Run the applicable checks from the workspace root in a clean environment.

```powershell
cargo run -p contracts
cargo test -p adapters
cargo test -p engine
cargo test -p planning
cargo test -p agentdesk-team-server
cargo test -p agentdesk-cli
pnpm test
pwsh -NoProfile -File scripts/smoke.ps1
pwsh -NoProfile -File scripts/verify.ps1
```

Provide reproducible engine build or installation steps, integrity checks, Windows runtime dependencies and packaging instructions. Review Apache-2.0 obligations, modified-file notices, third-party dependencies and redistribution rights before bundling binaries. Keep binaries and profile data out of Git. Review staged paths and the working diff without disturbing unrelated changes.

Update the CLI guide, browser documentation, harness documentation and implementation ledger. Finish with the changed files, exact engine revision, how to try the feature in a disposable workspace, checks actually run and any remaining blockers. Distinguish a live same-tab transfer from a verified restart. Never report a mocked test as proof that Obscura works with a real website.
