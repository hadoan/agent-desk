# Embedded browser

Agent Desk can open a browser tab inside the desktop app. You sign in yourself. An agent you authorize can then continue in the same signed-in tab. You can watch, pause, take over and give control back. After a restart the agent can resume with the same account if the website still accepts the session. Otherwise Agent Desk asks you to sign in again and keeps the task.

The browser engine is [Obscura](https://github.com/h4ckf0r0day/obscura), an Apache-2.0 headless browser written in Rust. Agent Desk controls it directly from Rust. It needs no installed Chrome, Chromium, Playwright, Node.js or Python. Windows x64 only. On other platforms every browser action reports that the engine is missing and the rest of Agent Desk works as before.

Manual Handoffs, composer links, external browser bindings, review workflows and the read-only browser probe are unchanged.

## Where the engine comes from

The engine source is part of this repository, in `third_party/obscura`. Agent Desk builds it into a separate program, `obscura.exe`, and runs that program as its own confined process. The engine is not linked into Agent Desk, so website code never runs inside the process that holds your workspace.

An installer built with `scripts/package.ps1` includes the engine in the `browser-engine` folder beside the app. The digest of that file is compiled into the app. The app accepts only that exact file from its own install folder, and checks the digest again before every start. Nothing is downloaded and there is nothing to set up.

A development build has no bundled engine. Build it once and pin the file:

```powershell
pwsh -NoProfile -File scripts/obscura/build.ps1
agentdesk --workspace <w> browser engine --path <printed executable>
agentdesk --workspace <w> browser engine --path <printed executable> --confirm <printed sha256>
```

The first `browser engine --path` call only prints the SHA-256. Compare it with the build output before confirming. A pin you set this way takes precedence over the bundled engine. The desktop offers the same steps under Settings, Browser profiles.

| Item | Value |
| --- | --- |
| Source | `third_party/obscura`, copied from `https://github.com/h4ckf0r0day/obscura`, tag `v0.2.9` |
| Upstream commit | `96b49561f5682443c560bd602829360d81b7b25f` |
| Changes | One file, `crates/obscura-cdp/src/server.rs`. Listed in `third_party/obscura/AGENTDESK.md` |
| Build | `cargo build --release --locked -p obscura-cli --bin obscura --features render` |
| Toolchain used | rustc 1.94.1, `x86_64-pc-windows-msvc`, V8 crate 150.4.0 |
| Runtime dependencies | Microsoft Visual C++ runtime (`VCRUNTIME140.dll`, `VCRUNTIME140_1.dll`), Universal CRT and Windows system libraries. No bundled DLLs |

Digests depend on the toolchain and the build folder, so they differ between machines. The first build downloads the engine's Rust dependencies and a prebuilt V8 library through Cargo, then takes several minutes.

The change adds an opt-in periodic save of cookies and local storage while a connection is open. Without it the engine writes storage only when the connection closes, so a crash loses a fresh sign-in. It was added after a reproducible test showed this. Stealth and anti-detection features are not built.

### Change the engine

Edit the source under `third_party/obscura`, record the change in `third_party/obscura/AGENTDESK.md` and review the diff. Then run `pwsh -NoProfile -File scripts/obscura/pin-source.ps1`. It rewrites `third_party/obscura.sha256`, which lists the digest of every vendored file. The staged source review fails for any vendored file that does not match this list, so a change to the engine cannot be committed unnoticed. Rebuild with `scripts/obscura/build.ps1` and run the real-engine tests below.

To move to a newer upstream release, replace the copied folders, apply `scripts/obscura/0001-storage-checkpoint.patch`, update the revision in `AGENTDESK.md` and this page, and pin again.

The engine is its own Cargo workspace with its own lockfile. The main workspace does not compile it, and `scripts/verify.ps1` does not build it.

### Packaging

`scripts/package.ps1` builds the engine, compiles its digest into the app and adds `obscura.exe`, the Apache-2.0 license, the change notice and a list of the engine's dependencies with their declared licenses to the installer. The full license texts of those dependencies, including V8, are not collected yet. Review them before you distribute an installer. See `THIRD_PARTY.md`. Built binaries and profile data stay out of Git.

## Use it

1. In Settings, Browser profiles, add a profile: a name, the HTTPS sites used for launch, identity checks and reviewed writes, the account you expect, and a reviewed account check. The check is a page on an approved site that shows who is signed in, read either with a JSON pointer such as `/account` or with a CSS selector.
2. Open Browser, choose the profile and choose Open. The tab starts in human-only mode.
3. Sign in on the page. Then choose I have finished signing in. Agent Desk reads the check page in a separate short-lived tab and compares the account.
4. Authorize an agent for an objective under Agent access.
5. Choose Give control to agent and confirm. The agent continues in the same tab.

Both modes can browse public HTTPS sites. The profile's site list still limits the configured start page, account check, one-time write destination and receipt. Grant access only to a profile whose signed-in sessions the agent may use. A verified account on one site does not verify identities on other sites. After upgrading from site-limited browsing, issue new agent grants. Old grants cannot be used for broader access.

Never type a password or a one-time code into chat. Sign in only in the browser panel.

The CLI mirrors every control except the viewport:

```powershell
agentdesk @w browser profile --name Shop --origins https://app.example.com --account ada --check_url https://app.example.com/whoami --check_pointer /account
agentdesk @w browser profiles
agentdesk @w browser open --profile <id>
agentdesk @w browser verify --profile <id>
agentdesk @w browser grant --id shop-read --profile <id> --agent <agent> --objective <objective> --scope read --confirm browser
agentdesk @w browser control --profile <id> --to agent --confirm agent
agentdesk @w browser control --profile <id> --to pause
agentdesk @w browser control --profile <id> --to human
agentdesk @w browser stop --profile <id>
```

A browser tab lives in the running desktop or in `agentdesk worker start`. A one-shot CLI process cannot keep a tab alive and reports that a host is required. Pixels and input are available only in the desktop.

### Who controls the tab

Exactly one of three states holds while a tab is open: you, the agent, or paused. Every change increases a control generation. Input and agent steps carry the generation they were prepared under and are checked again immediately before dispatch. Anything prepared earlier is discarded.

| Control | Effect |
| --- | --- |
| Give control to agent, Resume | Needs a confirmation every time, an active authorization and a fresh account check |
| Pause | Nobody controls the tab. Queued steps are discarded |
| Take over | You control the tab in human-only mode |
| Stop | Saves the session and closes the tab. Access and local data are kept |
| Revoke access | Ends all agent access to the profile. The tab and the sign-in stay |
| Clear local session | Deletes the local session data after confirmation and revokes access. It does not sign you out on the website |
| Delete profile | Deletes the profile and its local data after confirmation |

To sign out, use the website's own sign-out in the tab. Deleting local data does not end the session on the server.

In human-only mode Agent Desk takes no page observations, makes no model calls for the tab, stores no screenshots and records no input. Viewport frames are held in memory, newest only. Frames and input never enter workspace snapshots, command replies, activity history, exports or backups.

### What an agent can do

Agent steps run through the execution harness. One work run can request one step. The provider receives text only.

| Scope | Steps |
| --- | --- |
| `read` | observe, navigate to a public HTTPS site, scroll, check the account, ask for help |
| `interact` | the above, plus click a visible element and fill a non-sensitive field |
| `write` | one reviewed write: a fixed destination, field, button, account and text digest |

An authorization names the workspace, objective, agent, profile revision, expected account, reviewed profile sites, scope, expiry and number of steps. Agent Desk rechecks it and the account before every step. Editing the profile, clearing its data, an expired session, a different account or an unexpected sign-in page ends automation and returns the tab to you. Three steps in a row without progress pause the tab.

The agent sees a bounded, sanitized description of the page: the address without query, the title, up to 60 visible elements with short-lived IDs, and up to 4000 characters of visible text. Password, code, token and card fields are never listed. Element IDs are valid for one step and one observation. Page text is passed as untrusted data and cannot change what the engine allows.

A write is authorized from the CLI with the exact text:

```powershell
agentdesk @w browser grant --id post-1 --profile <id> --agent <agent> --objective <objective> --scope write --text "<reviewed text>" --destination https://app.example.com/editor --field Draft --submit Publish --receipt https://app.example.com/receipt --confirm external
```

The permission is for one use. Agent Desk opens the destination with an operation ID, fills the named field, presses the named button once and then reads the result back from the receipt page in a separate tab. The receipt page must answer with JSON containing `found`, `account` and `content`. If the result cannot be confirmed, the execution is held as `needs_reconciliation`. `execution recover` inspects again. Agent Desk never sends the write a second time, also after a crash. Existing team and publication approvals still apply.

The first release supports autonomous reads and reviewed interactions on sites you configure and review. Automated posting to X or Reddit, anti-detection features and challenge bypass are excluded. Use Handoffs for those and for any step the browser does not support. When a challenge, a second factor or an unexpected sign-in appears, the agent stops and asks for you.

### Restart, quit and headless use

After a restart nothing is trusted. The profile opens in human-only mode, the account shows as not verified and the site is asked again before an agent may act. A live transfer of control and a verified restart are different guarantees: the first keeps the exact tab including unsaved page state, the second keeps only what the site still accepts.

Hiding the window keeps tabs running. Quitting the desktop stops every engine process. Session data is saved once a second while a tab is open, so at most the last second is lost. A headless worker can run agent steps but cannot show the page. When a step needs a person the tab pauses with a notice, and you open the desktop to continue.

## Security model

- One isolated single-worker engine process per open profile, started with a restricted low-integrity token inside a job object: one process, a 3 GiB memory limit, no child processes, no UI access to other windows, no inherited handles, a private environment and its own temporary folder. Startup is bounded to 20 seconds. The process tree is killed when Agent Desk exits.
- The control channel listens on a random loopback port and requires a random 256-bit token for discovery and for the WebSocket. The token is passed in the environment, never in arguments or logs. One connection is accepted.
- All engine traffic goes through a forward proxy owned by Agent Desk on a random loopback port. It allows public HTTPS on port 443 and profile HTTPS sites on their configured ports, resolves names itself and refuses loopback, private, link-local and metadata addresses. This covers navigations, redirects, frames, scripts and other subresources. Popups are not created by the engine. File URLs, downloads and external protocols are refused. Private-network access is never enabled. A loopback exception exists only in tests for names ending in `.test`.
- Models never receive raw CDP, arbitrary JavaScript, file paths, browser storage or credentials. Page observation uses two fixed, reviewed scripts.
- Remote pages are drawn as images. They never run inside the privileged desktop webview. The desktop keeps its single command and its content security policy.
- A profile is held by one process at a time through an operating-system file lock that the system releases when the holder exits. A lease note names the holder.

### Residual risks

- Session cookies are stored by the engine as plaintext JSON in a per-user folder under the Agent Desk data directory, restricted to your Windows account and SYSTEM. Any program running as you, an administrator or someone with the disk can read them. Keep the data directory off synced folders.
- The engine stores session-only cookies too. A session can survive a restart even where a regular browser would forget it. Use the website's sign-out.
- A low-integrity process cannot write to your files, but it can read files your account can read and open network sockets. The proxy setting is enforced by the engine, not by the operating system. An engine exploit could therefore read local files or connect elsewhere. AppContainer isolation was not used because loopback control would need an administrator exemption.
- The local proxy accepts any loopback client while a tab is open. It can reach public HTTPS sites while the profile is open.
- Obscura is a young engine with partial web compatibility. Sites that depend on features it lacks will not work. Use Handoffs.

## Verified engine behavior

Measured with the pinned build on Windows 11 x64 against the local synthetic site:

- Sign-in by streamed mouse and keyboard input works, including Unicode text, focus, scrolling and coordinate scaling.
- Control passes from the person to the agent in the same tab. Unsaved page state survives and no new browser context is created.
- Closing the control connection destroys the tab. A new connection to the same process starts signed out. Agent Desk therefore keeps one connection for the life of a tab.
- After a clean stop and a new process with the same profile, persistent cookies and local storage are present, session storage is gone and the server accepts the session. Cookie expiry is honoured. A second profile is signed out.
- After a crash the checkpoint keeps the session.
- Navigation, redirects and resources can cross public sites. Internal destinations remain blocked.

## Tests

| Evidence | Command |
| --- | --- |
| Real engine: sign-in, same-tab takeover, restart, crash, isolation, egress | `$env:AGENTDESK_OBSCURA_EXE='<path to obscura.exe>'; cargo test -p adapters --lib obscura:: -- --test-threads=1` |
| Engine policy against a fake page: every control, grant and write rule | `cargo test -p engine --test browser` |
| Desktop | `pnpm test` (`Browser.test.tsx`) |

Without `AGENTDESK_OBSCURA_EXE` the real-engine tests print `skipped` and pass, so CI never needs the binary. A fake-page test is not evidence that Obscura works with a website. The synthetic site has two accounts, a login form with a second step, expiring sessions, a protected dashboard, a draft editor and a server-side write counter. No real account or provider is used.
