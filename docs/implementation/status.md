# Implementation ledger

Local delivery · main · Windows x64 · 2026-12-17. The scope was ALL. This ledger distinguishes working subsets from incomplete acceptance criteria. Application tests use synthetic data without live company integrations or company checkouts. Repository publication is recorded separately below.

See [current build evidence and remaining work](#codex-session-controls) at the end. Older builds are historical.

## Linked source repository · 2026-12-19

A workspace handbook can [link a local Git repository](../handbook.md#link-a-source-repository) through **Settings → Workspace handbook** or `handbook repository`. Its committed root `AGENTS.md` and `CLAUDE.md` guides open every run input as the first requirement. They grant no authority. Uncommitted, sensitive or unavailable guides stop new run inputs in that workspace with `repository_invalid`. The coding worker now also loads `CLAUDE.md` from its checkout, so a root `CLAUDE.md` that is untracked or ignored stops a coding job until it is committed or removed.

Reproduce with `cargo test --locked -p adapters --lib instructions`, `cargo test --locked -p engine --test handbook` and the desktop `Handbook.test.tsx`. Tests use disposable repositories and the offline demo template. The contract adds one owner command, three reply fields and one fault code. No schema migration or new dependency. Manual and Codex inputs carry the updated contributor rule, so refresh outstanding previews when switching builds.

## Approval mode for the run loop · 2026-12-18

The owner can set a workspace [approval mode](../providers.md#approval-mode) of `manual`, `plan` or `auto` in Settings or with `action approval-mode`. `plan` treats the previewed plan digest as the single approval and sends the provider request once. `auto` also starts without a preview and approves the draft as `mode:auto`. Runs carry the mode they were started under, capped by the current mode. Scheduled, objective and selection runs, WebAssembly sends, publication, external writes, trust decisions and workflow gates are unchanged. Restrictions, run and spending limits, pause, emergency stop and restore all outrank the mode.

This deliberately relaxes two earlier rules for stamped runs only: a provider request no longer always needs its own `send-once` click, and a draft can be approved without a reviewer. Objective delegation, tool grants and a per-agent override are not covered yet.

Offline tests cover mode changes, stamping, replay, restriction precedence, restore, emergency stop, a fixture-backed send and automatic review. The provider process itself is replaced by a fixture. No live provider send was exercised under a relaxed mode.

## Workspace handbook · 2026-12-18

Each workspace has one owner-written [AGENTS.md](../handbook.md) in `workspaces/<workspace>/` under the data directory. The engine reads it when it loads the workspace and adds it to every run input and to the coding worker prompt, labelled with the start of its SHA-256. It is context only and grants no authority. The owner edits the file directly, in **Settings → Workspace handbook** or with `handbook show` and `handbook set`. A replacement must name the digest it read, keeps the previous file in `history/` and records `handbook-set` in the audit log. A file above 8,192 bytes, a link, non-text data or a recognized credential stops new run inputs in that workspace with `handbook_invalid` until it is fixed.

Reproduce with `cargo test --locked -p engine --lib handbook`, `cargo test --locked -p engine --test handbook --test run_writes` and the desktop `Handbook.test.tsx`. Tests use disposable folders and the offline demo template. The contract adds two owner commands, one reply type and one fault code. No schema migration or new dependency. The file is outside the database, so backups, restores and exported templates do not carry it. Agents cannot propose handbook changes yet, and a changed handbook does not wake an idle agent.

## Scoped Git publication for coding jobs

The [owner CLI](../cli.md#authorize-git-publication-for-a-prepared-coding-run) can bind a read-only agent review to a single Git commit, push or GitHub draft request. The worker rechecks the task, branch, revision and guides between operations. Credentials remain with the host tools. Existing jobs retain their local scope. Offline tests cover exact scopes, changed inputs, a dirty index, repository redirects, an isolated commit and draft response verification. No added dependency or schema migration.

## Automatic repairs for failed implementation checks

The [coding worker](../cli.md#let-the-implementer-fix-failed-checks) now passes a failed local check back to the assigned implementer in a new budgeted run. The same checkout, instruction hashes, test driver and pending QA dependency remain in force. Run `cargo test --locked -p engine -p adapters --lib coding::` for synthetic coverage of failure classification, narrow permissions, feedback, retry accounting and the handoff after a passing repair. Existing jobs and stored reports require no migration. No new dependency or live provider is required for these tests.

## Owner decisions and team visibility · 2026-12-18

The [owner brief](../cli.md#see-the-team-and-outstanding-decisions) includes team workload and links to ready draft handoffs, approved proposals awaiting delegation, uncertain provider sends and unsettled tool receipts. Today and Inbox use those references alongside their existing decisions. The desktop Live team page shows active objectives, run limits, assignment states and dependency blockers. A member page opens current work, recent runs, conversations, scoped memory and schedules. Opening a page grants no authority.

Regression coverage uses synthetic workspaces and simulated desktop IPC. The CLI and desktop contracts changed together. No schema migration, new provider integration or external delivery.

## Repository instructions for agent assignments · 2026-12-18

The [coding worker](../cli.md#check-repository-instructions) loads committed contributor guides from the selected checkout for every role. It rechecks the same files during work, before host checks and when accepting results. The independent testing stage uses the implementation stage's original snapshot. A report must identify all supplied paths in order and explain compliance. This verifies the active document set and the agent's acknowledgment. Human review remains necessary to assess whether the agent followed each requirement.

Reproduce the offline checks with `cargo test --locked -p adapters -p engine --lib instructions`. The disposable repositories cover nested directories, ignored build output, link rejection, untracked overrides, missing files and local edits. Engine tests cover directory precedence, both worker stages, sensitive content and incomplete acknowledgments. Run `agentdesk coding instructions --checkout <absolute-repository-root>` for local path and digest inspection without a provider request.

No schema migration or new dependency is required. Existing run history stays unchanged. New Manual and Codex task inputs include the contributor rule, so refresh outstanding previews when switching builds. The coding worker uses a stricter structured report format for new sessions.

## Autonomous team execution · 2026-12-18

The CLI and desktop use the same Rust scheduler. A budget-authorized lead may group independent assignments into one decision. Only the current assignment is claimed and charged. Engine tests cover restart, changed evidence, revoked recipients and budget rejection. Idle decisions compare visible note content while in-flight runs retain revision checks. External actions still require separate authority.

## Objective group chat and final plan · 2026-12-18

Each objective has a [group chat](../cli.md#discuss-an-objective-in-the-group-chat). A message to `team` reaches every eligible agent except its author. The owner can post under their own name from the CLI or the desktop **Agent conversation** panel. Only the lead can mark a team message as the final plan. The latest plan appears on the objective and stays in each teammate's input. A plan assigns no task and grants no authority.

Engine tests cover owner and agent posts, group and private replies, plan limits, a rejected plan from a non-lead decision, waking an idle teammate and Codex short reply references. A desktop test covers owner posts, the lead's plan control and group replies. An owner message gives each teammate on delegated work only one discussion turn that can only post to the group. A test covers a valid answer, a discarded answer that tried to take a task, and the return to standby. No live provider took part in the tests. Nothing turns an agreed plan into assignments automatically.

## Handoffs for human review

The [browser transfer controls](../cli.md#move-a-draft-to-the-browser) support user-opened X post and reply composers, Reddit text submissions and dragging plain text into a chosen editor. Reddit discussion URLs remain links to the original conversation. Composer URL tests run offline and do not demonstrate acceptance by a live web editor.

The desktop Handoffs page and [owner CLI](../cli.md#hand-off-a-draft-for-human-review) share a workspace queue. A card holds one local working copy, optional source run and fingerprint, destination, reference and review note. Revision checks protect concurrent edits. Windows users can open a saved HTTPS link and report a manual publication. The report records the owner's evidence and sends internal objective messages to the lead and eligible author in one workspace transaction. It grants no delivery authority and credits no conversions. Task transfers and publication reviews keep their existing commands.

## Agent execution harness

The [social handoff workflow](../skills.md#social-handoffs-for-codex-desktop) includes four marketing methods and a Codex desktop skill. The local adapter lists eligible runs and renders escaped, destination-checked previews. Synthetic CLI checks cover profile binding, search, post and reply previews, changed skill digests, ambiguous JSON and lookalike domains. Two live marketing agents selected their channel methods and created pending searches. No website action, post, reply or authenticated account was verified. The Codex CLI profile still runs without desktop tools.

The browser inbox refreshes from the local CLI and separates reviewable handoffs from unstructured drafts. Computer Use verified the visible profile label and exercised both filters in Chrome. The watcher writes local snapshots only. No social website actions were exercised.

The local CLI, desktop and worker use the same Rust grant checks, execution history and experiment results. Agent decisions can select tools within an objective. Verified measurements inform later decisions. Task completion requires an explicit grant and a passing test. Objective progress still requires independent observations. See the [CLI guide](../cli.md#run-the-execution-harness) and [adapter protocol](../harness.md).

Offline checks cover the provider response format, authorization changes, restart, measured completion, isolated Git edits and receipt inspection. A separate disposable CLI replay passed five of six saved layout assertions. Changing the evidence put the operation on hold. Restoring the original evidence allowed inspection to resolve the same execution once and provided the measurement to the next agent decision. This replay used manual responses and saved observations. Live browser runs, publication, pull requests, analytics services and deployments require separately reviewed drivers.

A separate read-only replay used a saved aggregate that fell short of its target. The worker left the task open, preserved objective progress and included the failed check in the lead's next decision. Neither replay used a paid provider or changed the source objective.

The optional [read-only observation adapter](../harness.md#live-read-only-observations) supports time-bounded aggregates, a public HTTP status check and fresh Chromium navigation. Offline adapter tests cover stale and future snapshots, pause, scope drift, expiry and receipt reuse. Separate local checks used isolated workspaces to verify public navigation at two viewport sizes with blocked and substituted stylesheet responses. This does not cover authenticated submissions, real account creation or production writes.

The [release dispatcher](../harness.md#long-running-release-jobs) reserves one job per pinned manifest. Its offline contract test covers duplicate requests, inspection before execution, missing and mismatched receipts, changed policy bytes and stop files. An installed workspace-specific worker must validate live authorization, perform the release, check the result and request receipt inspection. A queued job alone cannot complete a task. Deployment credentials and workspace-specific release procedures stay outside the repository.

## First verified slice

Commit e9121c5 integrated the shell, commands and independent modules. Git 2.38.1.windows.1, Rust and Cargo 1.94.1 stable MSVC, VS 2022 C++ tools, Windows SDK 10.0.26100.0, WebView2 159.0.4402.55, Node 22.21.1 and pnpm 10.26.0. Tauri 2.13.1, React 19, Vite 8, SQLx 0.8.6. Use the lockfiles.

## Phase results

| Area | Evidence state and result | Reproduction | Remaining acceptance work |
|---|---|---|---|
| P0 Windows host, contracts, migrations, CLI | implemented and verified · native debug and release launch, schema 12 migration and health, generated request, reply and error bindings | pnpm --dir apps/desktop exec tauri dev and scripts/smoke.ps1 | clean machine installation |
| P1 request, dispatch, review | implemented and verified · restart, exclusive claim, manual import, duplicate key and stale fingerprint tests. Demo simulated | cargo test -p engine -p agentdesk-cli | extend capability scopes to future live tools |
| P2 desktop | implemented and verified · first run, Today, preview, approval, reopen, native publisher proof and safe error reference. The 0.1.2 native Work page displayed 50 of 10,003 tasks. 0.1.5 native checks covered pagination, claims, board, indexed search, draft retention and Settings refresh in an isolated WebView. 0.1.7 verified native dependency counts, late-page retention and open task updates. 0.1.8 verified native reviews, handoffs, archived search and German and Vietnamese dashboard dates. 0.1.9 verified native Activity paging, filtered and global search and review pinning from a queued job. 0.1.10 verified native filtering, review evidence and Unicode search with a large ledger. 0.1.11 verified native Inbox paging, filtering, two-client acknowledgement refresh, review order and stale approval refusal. 0.1.12 verified the native 10,000-item badge, decision priority, preview refresh and retained archive page across two clients. 0.1.13 verified native Unicode and masked global search, review evidence, refresh across desktop and CLI acknowledgements and retained queries during dispatch. 0.1.14 verified simultaneous owner and message changes from CLI and desktop, acknowledgement, same-owner append and cold restart. 0.1.15 verified global search with a new run, review decision and unchanged evidence. 0.1.16 exercised localized diagnostics and notification content with simulated IPC and checked large text, focus, reduced motion and forced colors in a simulated stylesheet environment. 0.1.17 checked static translations, native draft evidence and workflow invalidation. 0.1.18 verified native switcher refresh, decision counts, app text scaling and high contrast. Other localized task flows use simulated IPC | pnpm test and docs/screens | Windows system contrast and DPI matrix, full translation coverage and physical shortcut focus |
| P3 knowledge | implemented and verified · folder hashing, same name across IDs, source drift, note isolation, workspace publisher trust, revocation, signed archive checks, archive swap rejection, review and credential checks for skill exports and activity metadata | cargo test -p engine | owner assessments verified. Automated model evaluation, comprehensive secret detection and secure disposal remain open |
| P4 adapters | Windows Codex subscription drafting implemented. Verified installed CLI profile and signed-out checks with synthetic draft responses. Other provider decoders and HTTP streams tested offline. Real import-free module and Windows AppContainer fixture execution, stdio echo and process cancellation verified. MCP authorization, buffered cancellation, long streams and response limits tested offline | cargo test -p adapters | live sign-in, model execution and loopback inference unverified. No API billing for Codex. Other vendor CLIs remain manual |
| P5 worker and calendar | implemented and verified · SQLite version fencing, DST, overnight, recovery, run-count ceiling, scoped manual and scheduled enqueue, cancellation, worker lease and completion, retries and audit rollback | cargo test -p planning -p engine -p agentdesk-cli | automatic matching of owner-supplied charges verified. Sign-in, vendor billing feeds and live tool runners remain open |
| P6 work and review | implemented and verified · branch and join validation, bounded retries, owner gates, incremental decisions, draft edits, receipts and workflow settlement, concurrent reviewers, linked handoffs, owner-only draft comparisons, ranked CLI brief and restart | cargo test -p planning -p engine | native notification verification and automation beyond local evidence rules |
| P7 engineering | implemented and verified · local metadata and temporary Git delivery test. Real adapter against a synthetic loopback registry and gh stand-in | cargo test -p adapters --test tickets | local write workflow and manual PR and Project reconciliation verified. Remote automation and push remain gated |
| P8 templates | implemented and verified · preset roundtrip, disabled starts, inactive workflow drafts, remapped denials, release confirmation, edits and synthetic receipts | cargo test -p planning and docs/planning.md | owner attests facts locally. Distinct verified team reviewers tested. 17 methods and two-window pilot reporting verified with synthetic data. Real pilot results unavailable |
| P9 shared authority | implemented and verified · two authenticated loopback clients, revocation and expiry | cargo test -p agentdesk-team-server | Synthetic workspace-scoped Windows session enrollment passed. Remote access blocked. Remote deployment and separate device tool runners pending |
| P10 release | implemented and verified · local unsigned x64 NSIS produced, native close and single-instance restore. Cross-release CLI and extracted application continuity passed. Guest lifecycle deferred | pwsh -File scripts/verify.ps1 -Package | disposable install, relaunch, upgrade and removal, redistribution review, sleep and physical power interruption trials |

## Regression evidence

| ID | Evidence and limits |
|---|---|
| AD-01 | implemented and verified · created workspace and draft with native Tauri. No provider configured. No packet capture |
| AD-02 | implemented and verified · CLI read desktop-created pending draft and shared worker rules. Shared Windows broker verified by live PID and access checks, including indexed search, incremental reads, record lookup, single-row task edits, multipart Settings, stale generation refusal and native cross-client refresh including open task details, review counts, message acknowledgements, run evidence, stale review refusal, deferred search evidence, unread-first Inbox pages and compact dashboard updates. Verified global search across authenticated broker acknowledgements, new handoffs, task ownership changes, new runs, draft edits, reviewer decisions and concurrent readers |
| AD-03 | implemented and verified · role-only principal denied and authenticated reviewer checked |
| AD-04 | implemented and verified · two slugs, private notes and delayed mocked workspace switches across settings, activity, search, files and tools. Cross-workspace row isolation survived backup and restore. Foreign window tokens were rejected and private note markers excluded from indexed results. Windows session credential and certificate isolation verified across local slugs. Separate OS logins untested |
| AD-05 | Simulated runtime replacement and provider execution. Verified a real Windows Store Codex installation and signed-out refusal. No live model call |
| AD-06 | implemented and verified · package collision, changed auxiliary file, script execution disabled, edited review rejected, run-bound instruction checks and explicit snapshot rollback passed. A changed archive after publisher verification was rejected. Verified key revocation, alias refusal, stale import fencing and destination policy on restore |
| AD-07 | implemented and verified · normal and Berlin DST dates each give 22 starts and one brief. Competing ticks, backlog skip and restart exercised with injected clock. Forced Windows worker exit and actual 105-second lease expiry verified. Physical power loss pending |
| AD-08 | simulated · two roles, real local Git bare remote, dirty checkout preserved, failed check refused and ambiguous draft reconciled once per branch over synthetic HTTP |
| AD-09 | simulated · release gate, copy changes and manual publication receipt tested. No external send |
| AD-10 | implemented and verified · bounded WebAssembly execution, concurrent monthly run count, cancelled command tree, late answer fencing. Concurrent monetary holds and preservation through restore verified. Large ledger and full reader agree across monthly boundaries, outstanding liabilities, inherited limits and wide totals. Paid dispatch gated |
| AD-11 | implemented and verified · isolated restore, migration v1 and activity redelivery. Verified v1 upgrade, workflow restore and resume, grant reset, reauthorization, denial retention, clock rollback and no repeated slot. Schema 5 promotion, rollback on audit failure, row restore and return to inline storage passed. Schema 6 backfill preserved revision and response parity. Schemas 7 through 12 preserved revisions and response parity. Pending reviews and receipts survived CLI upgrades through 0.1.22. Both historical final newline variants of migrations 1 and 5 passed. Changed SQL and an unknown checksum were rejected |
| AD-12 | implemented and verified · server integration uses actual loopback HTTP, two claimants and authenticated reviewer. Worker-only lease issuance, expiry at completion, reassignment, stale relinquishment, device and workspace isolation, replay, offline refusal and workspace-scoped Windows Credential Manager enrollment and negative authorization over pinned TLS passed |
| AD-13 | implemented and verified · native startup and close, second launch restored original process, NSIS built. In-app Quit verified. 0.1.0 and 0.1.1 unpacked applications verified. Tray menu Quit and installed lifecycle deferred. Native indexed screens and reduced Settings passed in a separate test instance. 0.1.13 and 0.1.14 passed standalone interactive refresh, 24 offline jobs, tray close, single-instance restore and in-app Quit. 0.1.16 passed tray close, single-instance restoration, in-app Quit, cold reopening and 48-job dispatch through storage promotion. 0.1.17 verified a scheduled run, blocked workflow evidence, shortcut restoration from a second application and relaunch from tray. 0.1.18 confirmed the corrected Inbox after evidence invalidation and cross-client workspace discovery. 0.1.19 verified native draft comparisons, decision ordering, linked message details and three isolated workspaces. 0.1.20 verified native schedule filtering outside the first page, the member's latest run and linked review evidence. Physical DPI and OS contrast remain open |
| AD-14 | implemented and verified · tracked path review and synthetic screenshots. Initial release path scan found compiler home path. Rebuild and scan with scripts/package.ps1 before distribution. Direct release artifact scan and automated Git index review passed. Source notices and schema-validated CycloneDX reports generated. Final redistribution review pending |

## Native observations

Intel Core i7-12700K, Windows build 26300, release profile opt-level 1, one offline workspace and one draft. One launch took 553 ms to a nonzero main window handle. This does not measure a usable Today screen. Over four seconds hidden, the main executable used 7,421,952 private bytes and the sampled CPU delta rounded to zero. WebView subprocesses excluded. One observed SQLite snapshot comprised 8,192 database bytes and 201,912 WAL bytes, plus 32,768 shared memory bytes. Screens at 1182×812 and 1440×852 showed scrollable content. Found retained scroll after navigation and added a page-change reset. Representative streaming load, repeat cold measurements and real sleep tests pending.

## Earlier build verification · superseded by continuation below

The later evidence here supersedes the initial release observations above. The Windows verification script exited 0, including frozen install, formatting, strict Clippy, workspace tests, child-process CLI smoke, bindings drift, TypeScript, ESLint, three React tests, frontend build and Tauri info. A final separate `cargo test --workspace --locked` passed 30 Rust tests. The final engine suite includes parallel replay, refusal of self-authorization, preview invalidation, reviewer revocation, expired review, schedule supersession, cycle rejection and simulated runtime replacement. Worker termination was exercised during an actual manual handoff and recovered without another attempt. The overnight calendar test used an injected clock.

The final app contains attempt outcomes, note history and scoped text exports, a line-by-line skill comparison and a proposed revision form linked to a completed or failed run. The inclusion check is a deterministic text fixture. Semantic improvement tests remain pending. Activity delivery now projects immutable audit rows into a deduplicated history table. Version-one database upgrade and repeated delivery both passed. Each tick holds a local per-workspace file lock as well as transactional fencing.

AD-13 implemented and verified for native startup, close-to-tray, single-instance restoration, explicit sidebar Quit and local NSIS build. The final release displayed Today and Quit in the Windows accessibility tree. A second launch returned to the original process. Invoking Quit exited it. Tray-menu-specific Quit, installation, upgrade and removal remain unverified. No disposable Windows VM was used. The existing OS was left uninstalled.

AD-14 implemented and verified for staged path and private identifier review, synthetic screenshots and the final compiler path scan. The first release binary contained a compiler source path. Rebuilding via `pwsh -NoProfile -File scripts/package.ps1` remapped paths. The executable and installer passed the user-profile and checkout path scan. The frontend notices and dependency inventory are available. Full redistribution and independent binary review are pending.

- Unsigned x64 installer `target/release/bundle/nsis/Agent Desk_0.1.0_x64-setup.exe` SHA-256 `BDE170F8BC20158F1364D90AF4DBC22DBDAB487562EB7BB3E45FB109BA13BD70`
- Release executable `target/release/agentdesk-desktop.exe` SHA-256 `FB71A2D2BC09D02A58AD0D5597627D1257A9A6DADB0F6645F06AAB950D4860A3`

`pwsh -NoProfile -File scripts/workload.ps1` exercised the debug CLI on the same host. Eight queued runs produced seven drafts, one cancellation and 40 events. Two samples including CLI process startup measured 34 ms and 715 ms for queued cancellation and 566 ms and 9011 ms for seven sequential dispatches with log reads. The slower measurement coincided with compilation. The final sample's data directory grew from 168,640 to 221,792 bytes including transient WAL files. No provider or network wait. These are observations only, not service targets.

## Resume instructions

Inspect git status and latest commits. Run `pwsh -NoProfile -File scripts/verify.ps1`. Reproduce the native flow in docs/guide.md on a disposable root. Follow the latest continuation entry for the next acceptance gap. Keep license decision, public ownership, contact route and signing pending.
## Continuation · broker

P5 and AD-02 implemented and verified on Windows with cargo test --locked -p engine broker:: and cargo test --locked -p agentdesk-cli. Windows desktop and CLI now use a user-restricted local named pipe with peer SID checks, framed requests and exclusive host election. The live test verified the serving worker PID, competing worker denial, pause, stop and recovery. Synthetic bad frames, wrong SID expectations and endpoint collision were rejected. A distinct Windows login remains untested. See docs/broker.md. Earlier notes about independent Windows engine instances are superseded.

## Continuation · release authority

P8/P9 and AD-09/12 implemented and verified for separate authenticated developer, release and marketing grants. The loopback integration checks exact revision decisions, re-review after destination changes, revocation and a manual receipt. Publication is simulated. cargo test --locked -p planning -p agentdesk-team-server passed 13 tests. See docs/team.md for the team endpoints. Local owner attestations remain separate.

## Continuation · capability enforcement

P1/P5 AD-03, AD-06 and AD-10 implemented and verified for offline capabilities. cargo test --locked -p engine passed including capabilities_intersect_and_fence. The workspace, agent, task and skill must all allow the action. Revocation cancels affected queued or active work and invalidates outstanding decisions. Private memory is excluded. No new external action can be authorized by a policy flag. Remote tools and paid runtime grants remain gated.

## Continuation · desktop controls

P2/P6 implemented and verified with pnpm run typecheck, lint, test and build. Eight UI tests with simulated IPC cover workspace switching, permission editing, notification privacy, scaling, keyboard controls, read-only team review and parallel workflows. Real Windows notification delivery, system shortcut and full locale/DPI matrix are unverified.

## Continuation · portable skills

P3/AD-06/11 implemented and verified for selected folder discovery, pinned local Git tree reads, bounded archives and private immutable package bytes. Migration 3 persists a package in the revision transaction. Backups include binary assets. cargo test --locked -p adapters --lib skills:: and cargo test --locked -p engine --test office passed, including original bytes after edit and restore, hardlinks, invalid archives and dirty worktrees. No script execution or network registry. See docs/skills.md.

## Continuation · connections, budgets and local Git

P4/P5/P7 AD-05/08/10. Implemented and verified loopback connection registration, fingerprint rejection on model changes, refusal under a hard budget, atomic monetary holds and unknown-cost reconciliation. Real HTTP generation remains implemented but unverified. Only explicit supervised one-shot loopback requests are connected, with no scheduled sends. No live model or paid request. The monetary ledger accepts operator-entered liabilities separately from the monthly start count. Local Git plan, branch, stage, diff, commit and interrupted receipt reconciliation passed an isolated real worktree test. Network writes remain gated. See docs/providers.md, docs/spend.md and docs/git.md. cargo test --locked -p engine passed and pnpm test passed 14 tests including six mocked Git UI checks.

## Continuation · note lifecycle and retries

AD-04/07 implemented and verified with cargo test --locked -p engine --test office (13 passed). Reserved private/shared scope names, note version checks, UTC review dates and automatic archival now fence stale drafts. Existing runs without note binding metadata require a fresh request before supervised sending. Simulated transient timeouts wait ten and twenty seconds before stopping after three attempts. A single receipt and budget count survive both retries. Uncertain external effects never retry automatically.

## Continuation · shared desktop

P9/AD-12 implemented and verified for server TLS, an enrolled HTTPS test client, and client request and response validation. The loopback test used a fresh self-signed certificate. The client refused an untrusted certificate and read a synthetic task list through its explicit trust anchor. cargo test --locked -p agentdesk-team-server tls:: and cargo test --locked -p engine team_client::tests passed. The UI tests use mocked IPC. Windows Credential Manager read access is implemented but unverified against an enrolled account. No real credentials were created. See docs/team.md for certificate distribution, enrollment and revocation. The ring backend in this pilot has no post-quantum negotiation. Remote access stays disabled.

## Continuation · native access control

AD-02/03 implemented and verified. Launched the packaged release executable on a temporary Windows data root. The CLI reported protocol 1 and the desktop PID in 873 ms including launch and polling. A Draft offline restriction for cpo denied start through the CLI and preview in the actual desktop. After restoring access, the native window queued a run, showed one successful attempt and recorded exact owner approval. Quit exited the process. A stale warning remained after a successful second preview. Fixed the preview lifecycle and added the React regression that alternates success, denial and success. pnpm run test passed 23 tests and ESLint passed.

## Earlier release before the restricted host · 2026-12-16

The release contains application changes through a9974d5. Earlier checksums are obsolete. These local Windows x64 artifacts are unsigned.

| Path under target/release | SHA-256 |
| --- | --- |
| bundle/nsis/Agent Desk_0.1.0_x64-setup.exe | C59AF49F7892477A3817857C70523C8B9E5820E561394B1A0E83E139265B2D45 |
| agentdesk-desktop.exe | 0BC53A7618A604104D8F5C4B1E682430CCE7FD502195550159E27C79680A7854 |
| agentdesk.exe | C8650744FC246BE83875B5402B880C321E14D48E82C875496C5FC17971EF2932 |
| agentdesk-team-server.exe | DC3B32BA76FAFD9D992D84B8AB908A2456E65021AF7A66231DAFD6D5A6AB0CFE |

- pwsh -NoProfile -File scripts/verify.ps1 passed including 56 Rust tests, smoke, contract checks and 22 React tests. After the preview fix, pnpm run test passed 23 tests, lint passed and pwsh -NoProfile -File scripts/package.ps1 passed including the path scan. The CLI and team server are separate builds.
- On the rebuilt native release the CLI again identified the desktop PID (14904) over protocol 1. Denial followed by restoring access and previewing again showed Run now without the previous error. Quit exited. See [Today](../screens/today.jpg). Cross-account rejection still needs a second Windows login.
- pwsh -NoProfile -File scripts/workload.ps1 -Cli .\target\release\agentdesk.exe produced seven drafts, one cancellation and 40 events for eight requests. One sample measured 31 ms to cancel and 524 ms for dispatch and log reads. Storage including transient WAL grew from 176976 to 992184 bytes.
- The broker trusts the local Windows account. Keep unsandboxed agent processes outside that account. At this checkpoint the restricted host and MCP controls were pending. See the later milestones below.

## Restricted host · P4 / AD-05, AD-10

Implemented an import-free, metered WebAssembly ABI in adapters. Registration checks SHA-256, module format, exports and forbidden imports without starting guest code. A fresh interpreter store has no host bindings or WASI, a 2 MiB linear memory ceiling and a bounded instruction budget. cargo test --locked -p adapters --lib restricted:: passed all four tests on Windows including mid-loop cancellation, denied file/network/process imports and invalid output. This milestone covers the adapter only. Native executables remain separate.

## Nested Git review · P7 / AD-08

Verified up to 16 selected new or modified text files under a local ticket worktree. Discovery, literal paths, link and size rejection, stale changes and exact reviewed tree validation are covered. Eight Engineering UI tests, two engine tests, two adapter boundary tests and the two-role ticket integration passed. See docs/git.md. Deletions, binary patches and remote writes stay disabled.

## Memory lifecycle · P3 / AD-04, AD-11

Per-note archive timers, version-bound local summary proposals, pinning, removal with a private backup and scoped UTF-8 exports verified. cargo test --locked -p engine --test memory --test office passed 16 tests, and 12 Memory and App UI tests passed. Logical removal leaves existing runs, exports and private backups intact. See docs/memory.md.

## Windows integrations · P2 / P5

Shortcut registration, collision, release and persistence and explicit sign-in startup preferences implemented. Both default off. Five desktop tests, 33 frontend tests, lint, typecheck and production frontend build passed. cargo test --locked -p agentdesk-desktop transient_windows_collision_and_release -- --ignored --test-threads=1 passed on Windows. The transient key was released. No startup entry was created. Sign-in launch and physical focus remain unverified. See docs/desktop.md.

## Supervised restricted modules · P4 / AD-02, AD-05, AD-10

Settings and CLI support a digest-pinned local module on an unscheduled Manual handoff. No native executable or external service is contacted. cargo test --locked -p engine --test restricted passed for pin mismatch, stale context, approval replay, hard budget and draft review. Both Connections UI tests passed, including digest mismatch. pwsh -NoProfile -File scripts/restricted.ps1 passed through a real Windows broker with PID 33040 and returned the reviewed fixture as a pending draft. See docs/restricted.md. Native CLI hooks, credentials, sandboxing and live calls remain unverified.

## Local workflow evidence · P6

Verified task completion, reviewed-run and evidence collection rules with explicit manual gates. No model or remote write is launched. The engine checks current local references and policy before advancing. Five workflow rule tests, an engine persistence test and 11 App and Planning UI tests passed, with Clippy, TypeScript and ESLint. See docs/planning.md.

## One-time local grants · P4 / P5 / AD-07

Separate owner approval binds one future Manual schedule slot, task, module digest, exact plan, policy and connection revision. No HTTP or native process can use this route. cargo test --locked -p engine --test restricted passed for restart, changed context, missed start, revoked approval replay, permission change, denied HTTP scheduling and one pending decision. 44 UI tests passed with simulated IPC. See docs/restricted.md.

## Activity history · P5 / P10 / AD-11

Migration 4 adds bounded display windows, pagination, private JSON export, confirmed clearing and recovery. The source audit and business records remain. cargo test --locked -p engine --test activity --test upgrade passed three tests. ActivityHistory and App passed 11 tests. Clippy, TypeScript, lint and an isolated CLI walkthrough passed. See docs/activity.md.

## Two-week reporting · P8 / AD-09

Outbox compares two consecutive fourteen-day periods using delivery receipts and explicit owner observations. Coverage distinguishes unknowns from zeros. Corrections preserve original receipt and copy. Two marketing tests, a SQLite pilot test and 14 frontend tests passed, with Clippy, TypeScript and ESLint. No recipients or external services were contacted. See docs/pilot.md.

## Scoped MCP echo · P4 / AD-04, AD-06, AD-10

An optional private administrator profile selects one HTTPS domain per workspace. The owner must review exact echo text, cost and destination. Network requests require a scoped Windows credential. A hard budget blocks unknown charges. The adapter checks server identity and schema, bounded JSON, IPv4 routing and fresh authorization. Offline tests passed for bad domains, changed text or server, task restriction, public address filters, stdio echo, descendant cancellation and 16 mocked UI cases. Strict Clippy passed. Real network and Credential Manager usage remain unverified. Read docs/mcp.md before setup.

## Preset methods · P3 / P8

Seventeen built-in text-only methods, including review checklists and examples, plus optional role definitions are available for new workspaces. Existing data and the deterministic demo remain unchanged. Two preset integration tests, 13 planning tests and a temporary CLI import and export passed. Templates can reference approved names only. Read docs/presets.md.

## Earlier module release before native dispatch

Windows x64, 2026-12-16. Historical build before the native provider milestone. Application source through fdc14fa with Tauri manifest and JSX formatting normalized at handoff. No installation, signing, remote upload, provider inference or real account setup.

| File under target/release | SHA-256 |
| --- | --- |
| bundle/nsis/Agent Desk_0.1.0_x64-setup.exe | 95F5C677B392A5F3F861D5C9D477CAACB913B75925E0821EBD3D5AD9A6F318BA |
| agentdesk-desktop.exe | 94C22531A5389D3721AF924E18E734D7FF5D5C0BF151E8A6CE255467299A2580 |
| agentdesk.exe | 039A7360C805B2B08473F674F33CD6BD562CBACF94A9BC86C9F5C8610F66DA2F |
| agentdesk-team-server.exe | F6DF2B725DED629C538FE7294FE8A63A61755D8BBE6C5C30998FA9D73ED1B28A |

- After the preset files landed, pwsh -NoProfile -File scripts/verify.ps1 exited 0 with frozen dependencies, formatting, strict workspace Clippy, 83 passing Rust tests, CLI smoke, real broker and restricted module smoke, contract drift, TypeScript, ESLint, 63 frontend tests, Vite build and Tauri diagnostics. The one excluded transient Windows shortcut test passed separately. The production Windows dependency inventory has been regenerated.
- pwsh -NoProfile -File scripts/package.ps1 exited 0 including path checks. The CLI and team service were built separately with cargo build --locked --release -p agentdesk-cli -p agentdesk-team-server and the same compiler path remaps. The installation lifecycle is unverified. No Windows Sandbox or local VM command was found.
- pwsh -NoProfile -File scripts/restricted.ps1 -Cli .\target\release\agentdesk.exe passed on the headless broker. Repeat with -Desktop after closing other instances for an interactive test. The CLI reported PID 33044 matching the packaged app. Activity showed a 448-byte local wasm-v1 draft from the synthetic echo module, successful second attempt after Manual handoff and pending human review. Explicit Quit exited. Activity still displays unknown overall cost even though this profile has no provider fee.
- pwsh -NoProfile -File scripts/workload.ps1 -Cli .\target\release\agentdesk.exe produced seven drafts, one cancellation and 40 events from eight starts. One release sample measured 32 ms cancellation and 487 ms dispatch with log reads. With the larger Solo preset the data directory including transient WAL grew from 345896 to 3759672 bytes. This sample is not a storage forecast.

### Open acceptance work

ALL remains incomplete. The WebAssembly host has no imports and cannot run native vendor programs. The Windows runner is covered below. Keep vendor CLIs in Manual mode until installed versions, isolation and authorized credential paths are verified. No paid inference or external write is approved. Cloud sessions, live scheduling, GitHub Projects and remote push/PR reconciliation, full cross-user testing, live MCP, real team credentials, installer lifecycle and distribution review remain open alongside the phase table above. Resume by inspecting git status, then run pwsh -NoProfile -File scripts/verify.ps1. See docs/restricted.md, docs/mcp.md and docs/providers.md for the implemented boundaries.

## Windows native isolation · P4 / AD-10

Implemented a Windows-only native stdio draft runner in adapters. The test binary ran under a newly created less-privileged AppContainer, a single-process job and an empty capability list. It reported access denied (5) for both the outside canary and a staging write, failed Winsock setup (10107) before the loopback connection, and failed child creation (367). The listener accepted nothing. No external address was contacted. The Windows build rejected token class 46 with error 87. The runner requests package opt-out and verifies AppContainer identity, zero capabilities and effective access against explicit-package and all-package descriptors before resuming. No direct class-46 verification claim. cargo test --locked -p adapters --lib tools::tests::stdio -- --nocapture passed, including excessive output, stall cancellation and the separate trusted descendant test. Strict adapter Clippy passed. An early failed preflight left a temporary fixture. Added termination wait before cleanup and removed that verified fixture. No test profile or staging directory remained.

## Windows host integration · P4 / AD-02, AD-05, AD-10

Settings and CLI accept a native-v1 digest for an operator-provisioned standalone provider at a fixed workspace path. Manual handoff and explicit per-run consent are required. No schedule route or executable selection from an IPC path. A configured hard spend ceiling blocks the unpriced mode. The local Rust fixture completed through headless broker PID 6920 and returned a pending human decision. Ten connection tests passed including exact desktop confirmation. The native smoke now runs alongside the module smoke in scripts/verify.ps1. See docs/native.md. This implements the Windows process host, leaving vendor-specific client compatibility and account checks gated.

## Earlier native approval release

Historical Windows x64 build through d9a8c2d, 2026-12-16. These files supersede all earlier hashes. Unsigned and uninstalled.

| File under target/release | SHA-256 |
| --- | --- |
| bundle/nsis/Agent Desk_0.1.0_x64-setup.exe | 58C68418930C340FC00A1498998DF563898A479F8C46D5BAE03DFFD61ACA1B79 |
| agentdesk-desktop.exe | 2E217318C33A88F755EC8873062CA4B4F57EE27F627A36B6443057EB7052F9C3 |
| agentdesk.exe | 48386029D9AE56C25B7980A61F9015F6C1FF91EC757004C40BB51D237FDAB98D |
| agentdesk-team-server.exe | 37E067A7C937DF7CF4244F26985C0C7F42BA0FC82643A3CCE5352BAA21A7922B |

- pwsh -NoProfile -File scripts/verify.ps1 exited 0. Formatting, strict Clippy, 83 Rust tests, CLI demo, both broker isolation smokes, contract drift, TypeScript, ESLint, 64 UI tests in ten files, frontend build and Tauri diagnostics passed. The optional transient shortcut test was excluded here and passed separately earlier.
- pwsh -NoProfile -File scripts/package.ps1 and the separately remapped headless release builds passed. pwsh -NoProfile -File scripts/artifacts.ps1 checked direct bytes of all four final files for build paths and common credential patterns. This check does not unpack compressed contents. See THIRD_PARTY.md.
- pwsh -NoProfile -File scripts/restricted.ps1 -Native -Cli .\target\release\agentdesk.exe passed with release headless worker 4124. Repeated with -Desktop and confirmed broker PID 19996 matched the native process. The Windows Activity panel displayed the pinned native-v1 LPAC destination, 43-byte fixture result and one pending decision. Quit exited. No remaining Agent Desk process, temporary LPAC stage or test package profile was found. The synthetic data directories are separate from personal data.
- The two hosts have distinct boundaries. Native programs can access OS and private package resources. Only the import-free WebAssembly host has a one-slot unattended path. No vendor CLI, paid request, company checkout, live MCP connection, private credential or external publication was exercised.

This checkpoint predates crash cleanup. See the latest release entry for resumption instructions.

## Forced-exit recovery · P4 / P5 / AD-07, AD-10, AD-13

Windows native runs now journal the stage, image and profile under the private data root before use. Startup and doctor skip live exclusive leases, clean verified abandoned objects and report ambiguous cases. The native output reader also preserves the output-limit error when a broken pipe causes a failed process exit. See docs/native.md.

- cargo test --locked -p adapters --lib passed 23 tests including seven recovery cases. Strict adapter and engine Clippy passed.
- pwsh -NoProfile -File scripts/restricted.ps1 -Native -ForceExit -WaitForLease passed. The script terminated only its own synthetic broker. Windows terminated the child. The stage and profile survived the crash, disappeared on restart and remained absent after another restart. After the 105-second lease, one run remained failed with two attempts (handoff and native execution), no replay.
- This used a disposable application root and temporary AppContainer on the Windows host. It did not simulate sudden disk power loss or a machine reboot. Recovery covers newly journaled resources only. Legacy or unverifiable artifacts require separate review.

## Windows lifecycle safeguards · P10 / AD-11, AD-13, AD-14

scripts/release-test.ps1 -SelfTest and -Inspect passed on the prior 0.1.0 artifacts with both PowerShell 7 and Windows PowerShell 5.1. A guarded attended guest harness verifies installation, relaunch, optional earlier-version upgrade and data preservation across uninstall. CI now covers the offline guards, metadata, artifact path and lockfile checks. No disposable Windows Sandbox, VM command or earlier distinct version is available here. No actual installation, upgrade or uninstallation occurred. Hosted CI remains unverified. See docs/release-test.md.

## GitHub handoff reconciliation · P7 / AD-08

A committed local ticket now supports explicit operator observations of draft PRs, private Project linkage and issue items. The persistent record pins destination and SHA, scopes each manual reservation, checks for conflicts and blocks repeats after uncertain results. See docs/git.md. Engine SQLite restart and ownership checks, local bare Git integration, handoff fixtures, nine Engineering UI tests, Clippy, TypeScript and ESLint passed. Server state was simulated or attested. No real GitHub credentials, network queries or remote writes were used.

## Provider settings and accessibility · P2 / P4 / AD-05

Separated spending controls, localized provider settings and confirmation copy, added keyboard settings navigation and corrected historical runtime and fee presentation. Offline WebAssembly cost now distinguishes no provider fee from unknown native or HTTP billing. The desktop suite passed 72 tests across 11 files including provider, stale review, inactive role and monetary precision coverage. TypeScript and ESLint passed. Under concurrent native builds two unchanged UI tests hit their default five-second timeout. The desktop test command now uses a 30-second per-test timeout. See docs/desktop.md.

## Windows device credential integration · P9 / AD-12

cargo test --locked --offline -p agentdesk-team-server tls::windows_enrollment::credential_manager_device -- --ignored --exact --test-threads=1 passed. A synthetic, uniquely named session credential was created for a disposable enrolled worker. The production client used it over pinned loopback TLS, read one synthetic task, and was denied access to reviews. The test removed the exact credential, checked its absence and confirmed the next application request failed. No real account or unrelated credential participated. Team-server Clippy passed. See docs/team.md.

## HTTP provider conformance · P4 / AD-05, AD-10

Eight runtime tests including 70 synthetic HTTP/1.1 exchanges exercised fixed-path generation and discovery, fragmented Unicode, missing usage, interrupted streams, post-dispatch cancellation, status classification, nested tool refusal and credential separation. Disabled HTTP retries and tightened invalid credential and tool handling. All routes to ephemeral localhost listeners are test-only. Strict adapters Clippy and production cargo check passed. See docs/http-fixtures.md. No live model or paid request.

## Skill improvement and offline rollback · P3 / AD-06, AD-11

Proposal examples bind to a finished run, stable skill ID, active base and proposed digest. A check must match the instruction body independently of the example or header. Approval rechecks the proposal and invalidates unfinished work and unfulfilled decisions. Restore uses an explicitly confirmed previously reviewed snapshot. Backups with mismatched package metadata or reviewed text are refused. Three skill review tests plus 13 office tests and eight focused desktop tests passed. See docs/skills.md. Literal checks do not establish semantic quality.

## Windows source notices · P10 / AD-14

Generated the local review bundle under target/release/notices from the refreshed inventory. The initial local scan left packages without root license files. Added nested LICENSES handling and digest-pinned upstream sources for omitted files. node scripts/notices.mjs --fetch and a subsequent offline node scripts/notices.mjs both reported 408 Rust packages, 758 notice references, 282 distinct texts and zero missing packages. See THIRD_PARTY.md. These materials do not constitute owner approval or a redistribution clearance.

## Provider command contracts · P1 / P4 / AD-02, AD-03

Added a shared ProviderCommand enum and TypeScript union for 13 provider, MCP, scheduling and permission operations. Rust enforces owner access and rejects extra or missing fields before use. WebAssembly bytes are required only on the matching supervised runtime. The closed-shape regression and pnpm typecheck passed. The first combined verification passed 102 Rust and 80 frontend tests. A ts-rs warning about a Rust-only denial attribute prompted explicit TypeScript tagging instead of automatic Serde interpretation. The generated output was identical under cargo run --locked -p contracts -- --check. Removing the unused build feature also removed termcolor. The current notice bundle covers 407 Windows Rust dependencies with 755 references, 282 distinct texts and no missing packages. Superseded by the full command migration below.

## Windows recovery release

Verified 2026-12-16 on Windows x64 at 7fa6009. The final pwsh -NoProfile -File scripts/verify.ps1 passed with 102 Rust tests and 80 frontend tests, the three-day smoke scenario, both restricted runtimes, forced exit, style, generated contracts and production build checks. The opt-in session credential test passed separately. The packaged desktop showed DEMO-1 awaiting human review in a disposable sample workspace. Activity showed wasm-v1 and no provider fee. Settings exposed Connections. Quit left no Agent Desk process running.

The short forced-exit trial also passed against the release CLI. A live run survived the sweep, killing its worker stopped the job, and the next startup reclaimed the abandoned image and profile. A second startup was clean. The extended debug trial also confirmed expiry after 105 seconds without replay. Recovery assumes a private local data root. It does not guess ownership of legacy or unrecognized files. Power loss and reboot remain untested. See [native recovery](../native.md#recovery-after-forced-exit).

Local unsigned 0.1.0 artifacts under target/release passed scripts/artifacts.ps1 and installer metadata inspection. SHA-256 values follow.

| File | SHA-256 |
| --- | --- |
| agentdesk-desktop.exe | 641036CEE936C120B55EEBC82F79856D26F47BE1F59E0825840B157D76C5ACEC |
| bundle/nsis/Agent Desk_0.1.0_x64-setup.exe | 20BDA1EC6BE6C07F14428449754CE55378C2827BE6EE141E62DE874B1B8ABFC7 |
| agentdesk.exe | 24981EAC5633297A38D71E7A9DC4872AC4CB87D4513CAEEE4CB3F61DBC5B323E |
| agentdesk-team-server.exe | ED6297EDF6255496253B2CBEA04445C9CDC9B8B7C9DB5F4FEC81084B3536DA4B |

Resume with the [guest trial guide](../release-test.md). The machine-local target/release/recovery-trial/AgentDeskTrial.wsb references a staged CLI and installer with matching hashes. No disposable VM or Sandbox was available here. Installation, preservation through upgrade from a distinct prior version, removal and cross-account checks remain open. No installer ran on the host. Regenerate the kit after rebuilding. To repeat the extended trial against this build run the following from the repository root.

~~~powershell
pwsh -NoProfile -File scripts/restricted.ps1 -Native -ForceExit -WaitForLease -Cli .\target\release\agentdesk.exe
~~~

The phase and acceptance matrix above remains partial. Action migration is recorded in the subsequent milestone. Keep live provider and official CLI dispatch, live MCP and GitHub write verification separate from the local synthetic fixture evidence. Manual reconciliation records operator observations. Signing, redistribution review and publication remain owner decisions. The notice bundle is separate from the installer. No release was published.

## Typed command migration · P1 / P2 / P4 / P9 · AD-02, AD-03, AD-12

All 103 action names now resolve to Rust commands with generated TypeScript payloads. The 14 nested team operations share their schema across the desktop and authenticated service. IPC, CLI, broker, engine authorization and planning dispatch use typed keys. Version-one strings remain in serialized requests, historical events and existing domain field maps. See [the command guide](../commands.md). The reply migration follows below.

Verified the six contract tests including round trips and malformed fields, 13 planning tests, engine and server tests, live broker rejection and the CLI command_shapes_are_enforced_before_mutation regression. Strict workspace Clippy passed. Type checking, ESLint, 84 frontend tests and Vite build passed. React IPC was mocked. Run cargo test --locked -p contracts and cargo test --locked -p agentdesk-cli --test commands to repeat the focused checks.

## Workspace switch regressions · P2 / AD-04

The first full migration verification passed 108 Rust and 88 frontend tests, including four new app-level switch scenarios. Delayed initial state, history, file, MCP and calendar responses stayed scoped. Search, duplicated entity IDs, unsaved settings and pagination were exercised with synthetic data and mocked IPC. Separate Windows login testing remains open. Repeat with pnpm --dir apps/desktop exec vitest run --environment jsdom src/Isolation.test.tsx.

## Workflow recovery and owner decisions · P6 / AD-03, AD-09, AD-11

Manual owner gates now require the current revision, as automated gates already did. Stored graphs reject out-of-order dependencies, duplicate identifiers and invalid gate owners before evaluation. The SQLite research scenario recorded evidence from research, marketing, product and engineering, reopened at the owner gate, rejected omitted and stale revisions and a role-only decision, then accepted one of two concurrent decisions. Reopening again preserved the completed flow without replay. Evidence was entered locally and no inference or external delivery occurred. Both cargo test --locked -p engine --test workflow tests and all 14 cargo test --locked -p planning tests passed.

## Upgrade, restore and scheduler recovery · P5 / AD-07, AD-11

Reproduced two faults with synthetic v1 data. Missing board scope blocked workflow use, and restoring an earlier snapshot could replay a completed schedule slot. The engine now binds only empty unscoped legacy boards, rejects conflicting workspace identities and rebuilds enabled schedules strictly after the later of restore time and the workspace scheduler audit timestamp. The audit survives activity clearing. Elapsed starts are skipped. The new tests cover competing ticks, clock rollback, retained identifiers, history, attempts, restrictions, membership reset and reviewer reauthorization, paused workflow recovery and one future dispatch. All 21 tests across upgrade, office, activity and workflow passed, as did strict engine Clippy. Repeat with cargo test --locked -p engine --test upgrade. This covers in-place restore with an intact audit database.

## Loopback draft registry · P7 / AD-08

Both tests passed with cargo test --locked -p adapters --test tickets. Two ticket branches use real disposable Git repositories. The synthetic HTTP test exercises Connection and DraftRegistry through a test-only executable and loopback service using actual bare repository refs. Each POST succeeded remotely in the fixture and lost its response. One list response was delayed. Exactly two creations occurred, one per branch. Changed refs, account or draft evidence fail closed. The adapter fences repeat POSTs within a registry session. A durable caller journal remains necessary across processes. Strict adapters Clippy passed. Vendor gh authentication and jq, live GitHub and remote push remain unverified. No external traffic or account was used.

## Restore controls · P4 / AD-03, AD-10, AD-11

A regression demonstrated the loss of a newer denial when restoring an older snapshot. In-place restore now combines both denial lists, moves policy revision beyond either source, rotates slot consent, retains the live configured spend ledger with reservations and preserves the stricter monthly run limit and consumed count. A stale permission edit is rejected. Updated the legacy test to read the new policy revision after restoring. All 20 tests passed with cargo test --locked -p engine --test office --test upgrade --test restricted, plus strict engine Clippy. See [restore behavior](../guide.md).

## Windows workload · P2 / P5 / P10 · AD-01, AD-02, AD-13

Ran scripts/workload.ps1 with the e7d8501 release CLI, first headless and twice using the live desktop. Windows build 26300, Core i7-12700K, x64 release opt-level 1. Each sample used a new local data root, eight demo runs, one queued cancellation, seven drafts and 40 events. No model or external network wait. The CLI-only trial measured 29 ms for cancel and 479 ms to dispatch seven times with log reads. With the desktop the cancel commands took 32 and 33 ms before launch. The seven drafts took 13.176 and 13.043 seconds including the two-second tick interval. The CLI sampled logs 58 and 59 times, observed seven distinct event counts and measured maximum log reads of 32 and 33 ms. The second trial observed the titled window after 318 ms and the matching broker after 910 ms. The first trial included a broader window-handle check that could also see the single-instance helper, so the script now requires the visible title.

The first populated Today accessibility snapshots were observed 1.561 and 1.080 seconds after starting the desktop, measured against the launcher timestamp. These were fresh processes with no OS cache flush. Two peak samples of host private memory were 9,904,128 and 10,235,904 bytes. During 6.024 seconds hidden and paused, the host measured 9,691,136 private bytes and a CPU-time delta rounded to zero. WebView subprocesses are excluded. Data-root bytes including SQLite sidecars rose from 538,408 to 3,875,200 and 1,712,200 respectively. Checkpoint timing varies. This measures bounded activity polling during queued work, not live model token throughput. See [the workload procedure](../desktop.md#windows-workload-trial).

Native checks in the load workspace verified desktop pause, Alt+F4 hide, CLI observation and resume, second launch restoring the same broker PID, and Request changes reflected in the CLI and the Today count decreasing from seven to six. In-app Quit exited. The tray context menu was not exposed as a target. The optional transient shortcut collision and session credential tests both passed separately. The release CLI passed the extended native forced-exit test including the real 105-second expiry without replay.

## Text scaling · P2 / AD-13

At 1182 × 812 the native Settings screen supported keyboard selection of High contrast at 125% and 200% in-app text. The 200% layout split Organization mid-word. Updated the default navigation width to scale with text up to 308 px and verified the rebuilt native light theme at 200% kept the label on one line. Returned the device to Light and 100%. The desktop fixture completed a native-v1 draft via the shared broker and transitioned to human review. Quit left no Agent Desk process running. All 88 UI tests, production build and style formatting passed. Formatting a preexisting compact settings block produced identical compiled CSS. Windows DPI, system high contrast and assistive technology coverage remain separate.

## Typed command release

Local Windows x64 0.1.0 at 493d487. The phase results and AD-01 through AD-14 tables above describe current coverage. Verify with the following from the repository root in PowerShell 7.

~~~powershell
pwsh -NoProfile -File scripts/verify.ps1
pwsh -NoProfile -File scripts/package.ps1
$env:CARGO_ENCODED_RUSTFLAGS = @("--remap-path-prefix=$env:USERPROFILE=/user","--remap-path-prefix=$PWD=/source") -join [char]31
cargo build --locked --release -p agentdesk-cli -p agentdesk-team-server
pwsh -NoProfile -File scripts/artifacts.ps1
pwsh -NoProfile -File scripts/workload.ps1 -Desktop -Cli .\target\release\agentdesk.exe
~~~

Run the build commands in a dedicated shell so path remapping remains local to the build. Quit the test desktop before starting another trial. The full verification exited 0 with 116 Rust and 88 frontend tests. The two opt-in Windows tests passed separately. The later navigation CSS change was followed by the frontend suite, build, repackage, native desktop check, direct artifact scan and installer metadata inspection. The CLI and team server are unchanged from the extended tests. The offline source notice scan reported 407 Rust dependencies, 755 references, 282 texts and zero missing packages. The separate review bundle is under target/release/notices. No new dependencies, Git remote, install or publication.

| Local file under target/release | SHA-256 |
| --- | --- |
| agentdesk-desktop.exe | 61D610679E81D79A67C50197A9145DC32D5A0137A2E3473B22EC0F2901C60A12 |
| bundle/nsis/Agent Desk_0.1.0_x64-setup.exe | C3BD824B1D8AF68AD7F1873B3513F27B4F1A706C45BFDF8EBF58DFC1C89107B4 |
| agentdesk.exe | A94F90C8F25F0D2D3158BC394385E4D231A449C325404B0BAA2BB8996390E249 |
| agentdesk-team-server.exe | 45CA01AFB4F55BF3527195AD25FD64963C337DDC864F6C7B0C56EF858403CCEC |

**Next verification** — run `pwsh -NoProfile -File scripts/release-test.ps1 -SelfTest` and follow the [guest trial guide](../release-test.md). The latest machine-local kit is target/release/command-trial/AgentDeskTrial.wsb. Both payload hashes matched this release. Ignore earlier trial folders. Windows Sandbox and local VM tooling were unavailable. A distinct earlier version is needed for upgrade. Do not install on the development host. The unsigned installer expects WebView2.

ALL remains partially verified. The current native evidence covers synthetic work and in-app Quit. Tray menu Quit, real sign-in, notifications, OS scaling, device isolation, power loss and a real pilot remain open. Provider and tool evidence is scoped to the [runtime table](../providers.md). Keep vendor CLIs, cloud dispatch, live MCP and GitHub mutations gated. The later reply and publisher milestones supersede the corresponding gaps. Additional tool policies and separate-device team execution remain open. Project license, redistribution, owner, security contact and signing require owner decisions.

## Versioned error payloads · P0 / P1 / P9

Added 25 stable fault codes, canonical messages and per-error UUIDs. CLI parse and execution errors, Tauri command errors and team HTTP failures use the same schema. Malformed incoming faults, unsupported versions and mismatched messages are rejected. Unrecognized private reasons become a generic safe failure. The first targeted cargo test --locked -p contracts -p agentdesk-cli -p agentdesk-team-server -p agentdesk-desktop passed 21 tests with two opt-in Windows tests skipped. Broker transport and action-specific success results follow in the next milestone.

## Typed success contracts · P0 / P1 / P2 / P4 / P9 · AD-02, AD-03, AD-12

The exhaustive Rust reply mapping covers 103 actions and 14 nested team operations. It generates Responses, TeamResponses, Success, Fault and the 27 approved error codes and messages. The typed submit API validates domain projections before transport. The broker binds each response to the original request, validates frame identity, restricts worker results and preserves fault references. The desktop derives query and mutation types from the request and surfaces validated references. The CLI keeps default JSON output and adds --envelope. The authenticated server uses explicit member projections. Token totals above JavaScript's safe integer range use decimal strings. The legacy Desk::call and as_member methods remain checked JSON compatibility adapters. Internal storage and some domain operations still use JSON and string reasons.

Targeted cargo test --locked -p contracts -p agentdesk-cli -p engine passed 70 tests. Strict workspace Clippy, binding drift, five desktop native tests, six team tests, 91 frontend tests, TypeScript, ESLint and Vite passed. Concurrent tests initially collided on the pinned loopback port. A test-only bounded wait now allows both TLS cases to pass together, including the temporary Windows session credential and its verified removal. No production endpoint changed.

## Offline publisher proof · P3 / AD-06

Added the owner-only verify-publisher action and typed PublisherProof, bringing the totals to 104 commands and 28 fault codes. A detached Ed25519 manifest binds the package digest, name, release version and publisher to a public key supplied independently. A verified import checks the digest of the bytes actually stored. The proof itself imports nothing, executes nothing and grants no trust. Explicit owner review is still required. No online registry, revocation or rollback protection. See [the guide](../skills.md) and [protocol](../publishers.md). Both direct dependencies added in this continuation were already locked transitively.

Eight adapter skill tests, five UI signature scenarios, the cross-layer publisher test, strict workspace Clippy and the adapter documentation build passed. The first combined run started before ring became a direct dependency and its documentation phase used the old extern list. A fresh locked adapter documentation run passed. Repeat with cargo test --locked -p adapters skills:: and cargo test --locked -p engine --test publisher.

## Setup and task localization · P2 / AD-01, AD-04

Extended German and Vietnamese coverage across first-run template role labels, Today, creating and claiming work and all 28 canonical faults. Technical identifiers and user data remain unchanged. The 14 focused desktop tests, TypeScript, lint and formatting checks passed. Repeat with pnpm --dir apps/desktop exec vitest run --environment jsdom src/Localization.test.tsx. The full frontend suite including publisher verification passed 103 tests.

## Local credential scope · P9 / AD-04, AD-12

The previous team lookup used device ID alone. Both the verified public certificate filename and Windows generic credential address now include the selected local workspace slug. The UI displays the required names. Device-only names have no fallback. Existing users must reprovision the scoped entries described in [team enrollment](../team.md). Existing credentials and files were not moved or deleted.

The Windows session test rejected a foreign workspace using the same device ID, first with a legacy certificate and again with a copied scoped certificate but no matching credential. The enrolled workspace then read the synthetic task, was denied reviewer access and confirmed credential removal. Eight team UI tests passed. Repeat with cargo test --locked --offline -p agentdesk-team-server tls::windows_enrollment::credential_manager_device -- --ignored --exact --test-threads=1. The test only creates and removes a newly generated session credential. Different Windows login testing remains separate.

## CLI contract smoke · AD-02, AD-06, AD-14

scripts/replies.ps1 passed against the debug and release CLI with a fresh private data root in each child process. The test verifies 11 distinct response references, successful results, error codes, rejection of unexpected input, offline publisher proof, an altered manifest and import without review. Added to scripts/verify.ps1. The initial integrated suite passed 133 Rust and 103 frontend tests before the marker change below. A packaging scan still required remediation.

## Credential marker regression · P3 / P10 / AD-14

The first artifact check flagged a 52-byte sequence in all three executables. It consisted entirely of two credential detection prefixes followed by the compiled field and display strings Retention, days, until, pinned, false and Extracts. Added explicit line separators to the marker table, plus EC private key and classic GitHub token detection. The case-insensitive detection regression passed. All four rebuilt artifacts passed the unchanged scripts/artifacts.ps1. This is a direct-byte scan with known patterns and does not prove absence of all private data.

## Windows inventory and release file manifest · P10 / AD-14

Regenerated Windows cargo metadata offline and frontend production licenses. The dependency table and frontend notices were unchanged. The separate notice bundle covered 407 Rust packages, 755 references, 282 texts and zero missing packages. The new offline script node scripts/sbom.mjs produced target/release/source.cdx.json with 416 components including nine frontend packages and target/release/artifacts.cdx.json with four files. Both passed [CycloneDX 1.6](https://cyclonedx.org/docs/1.6/json/) Draft 7 schema validation against the published schema (SHA-256 3e92dddbc30cf7f6a02b80f0942b1a4cfd4fb1c26f1dfc4310afa9d613cafb93). Checked unique component references and rehashed all four release files independently. Repeated generation produced identical bytes. See [inventory limits](../../THIRD_PARTY.md).

## Typed reply release

Windows x64, unsigned 0.1.0, local branch main. The last application code change is a03b1d2. The inventory generator was committed as 6d4a2d6. Updated coverage is recorded in the phase and regression tables above. The CLI and Tauri command boundary share 104 action-specific responses, 14 nested team responses and 28 reviewed fault codes. The [command guide](../commands.md) explains the optional versioned CLI output, bare payload compatibility, error references and the distinction between response correlation and durable receipts.

**Verification on 2026-12-16.** The final pwsh -NoProfile -File scripts/verify.ps1 exited 0 with 134 Rust tests and 103 frontend tests. The two ignored Windows checks passed separately with the transient shortcut and a generated session credential. Both restricted dispatches produced a draft for human review. The suite also exercised live broker ownership, the three-date CLI smoke, publisher verification, failure redaction, concurrent claims, restore, GitHub fixtures, forced exit, drift, strict lint, formatting, types, frontend production build and Tauri diagnostics.

In a temporary workspace the packaged UI rejected an altered Ed25519 public key with a reviewed error and reference, then showed the matching publisher and key fingerprint with a separate import button. The release CLI identified the desktop broker by process ID and confirmed the selected copy remained unreviewed and no run was created. These observations preceded the final credential-marker rebuild. The rebuilt desktop and CLI subsequently ran the native draft fixture together. The Activity drawer showed native-v1, a successful second attempt and unknown cost. The review was left pending. In-app Quit exited. No live model, hosted MCP service, customer repository or real team account was used.

| Local file under target/release | SHA-256 |
| --- | --- |
| agentdesk-desktop.exe | 8CD81945C0A347DAC20E61913F4F4C927F86613CDAB1AE6743879B617A6899A2 |
| bundle/nsis/Agent Desk_0.1.0_x64-setup.exe | 057243402040107D837CD95157E3B8F4E663293B874B8DBB6ECEB935C5E2D172 |
| agentdesk.exe | 0BDB7AEE9CEDE7C3CCDC1E85A2548C83563EDB2273BE134578FD71D1161DE91B |
| agentdesk-team-server.exe | FD050FC10271A55058D7FD7D11C834E1C2AD240E27DF996F18BE2D9672E7513E |

Repeat the following from the root with the desktop closed. Build the installer and matching remapped headless clients using [the Windows release commands](../../THIRD_PARTY.md) before rerunning release checks after source changes.

~~~powershell
pwsh -NoProfile -File scripts/verify.ps1
pwsh -NoProfile -File scripts/replies.ps1 -Cli .\target\release\agentdesk.exe
pwsh -NoProfile -File scripts/artifacts.ps1
node scripts/sbom.mjs
pwsh -NoProfile -File scripts/release-test.ps1 -SelfTest
pwsh -NoProfile -File scripts/release-test.ps1 -Inspect
~~~

**Next acceptance check** — follow [the disposable Windows trial](../release-test.md) using the latest machine-local target/release/reply-trial/AgentDeskTrial.wsb. Both staged payload hashes matched this release. No local Windows Sandbox or VM tooling was available, and no distinct prior release was supplied for an upgrade test. Do not treat metadata inspection as installation. No installation, signing, external writes, publication or remote Git configuration occurred.

The ALL scope remains partial. See the [provider table](../providers.md) for disabled and simulated pathways. Live vendor CLI and cloud dispatch, MCP and GitHub verification, real pilot measurements, cross-machine operation and publication need separate authorization or infrastructure. Further local work includes deeper historical data redaction, large-workspace pagination, remaining secondary-screen translations and accessibility testing. Before distribution decide the license, repository owner, security contact and signing policy and complete the third-party and installer review. Review [the updated enrollment names](../team.md) before reusing a prior team client.

The final release CLI also passed the real 105-second lease expiry check without replay. Forced worker exit terminated the job, recovered the profile and staging directory and allowed repeated restart. No Agent Desk process or trial profile remained.

## Windows upgrade candidate

2026-12-16, local main, unsigned x64. **P10 and AD-13 are partial.** Release f2d17ea (0.1.1) follows the preserved local 0.1.0 build from the typed reply release. No external deployment or host installation occurred. The previous single-version trial kit is obsolete.

**Implemented and verified.** 39c4e11 fixes the installed executable comparison and Windows PowerShell 5.1 two-entry manifest parsing. Inspection streams the desktop from a trusted NSIS build with 7-Zip. Both payloads matched the standalone binary with exactly one UNK to NSS Tauri bundle marker change. An unrelated one-byte change failed inspection. Both shells passed offline tests and 8b960a2's real two-CLI rehearsal. Database health, release versions, one pending decision and the same run receipt survived retries across the transition.

**Native Windows evidence.** The extracted 0.1.0 executable showed setup and created a demo workspace. After one synthetic run and explicit in-app Quit, relaunch showed the pending review with the matching broker PID. The extracted 0.1.1 executable used that same isolated data root. The matching CLI confirmed its desktop broker PID, original run ID and pending decision. A separate sentinel survived. The task dialog closed on Escape and reopened on Enter from the restored focus. In-app Quit exited. These tests did not invoke either installer. Application startup and CLI reads can change SQLite bytes, so compare raw hashes only across the wizard interval with all clients stopped.

**Additional acceptance work.** 4a6c262 masks recognized sensitive historical note fields and skill examples in owner projections and new backup copies. See [memory limits](../memory.md) for original records and old copies. 3ddb18b improves keyboard navigation and focus recovery. Full screen reader, physical contrast and DPI coverage remains pending.

**Verification.** scripts/verify.ps1 exited 0 with 135 Rust tests, 107 frontend tests, strict lint, formatting, generated binding checks, calendar and broker smoke tests, native and WebAssembly execution, forced worker exit and production build. The two opt-in Windows credential and shortcut tests passed separately. All 11 release CLI reply checks passed. Four direct artifact scans passed. The two CycloneDX reports validated against the local 1.6 schema with 416 source packages and four release files. Both staged installer and CLI pairs and the guest script matched their originals.

| 0.1.1 artifact | SHA-256 |
| --- | --- |
| Agent Desk_0.1.1_x64-setup.exe | F6813FEDA28DB62DF1617B016059AEE8DA48CBF6CDDB46442943675366C8ED95 |
| Desktop inside NSIS | 2A6E9832F2B47266FAA9EB87E5D7213DCFFA96B02692EF90D70D3EA7F3E30F79 |
| Standalone desktop | 9272364B93E50D5A49FA0A7FA9BEE1874DE98C7016239B9551173DBF6F2669A6 |
| CLI | DC7C935B8EEBC43490A8561EF96A8341B1721DC8D101557C47BC20266A3B2BA1 |
| Team server | C23B48760F7A016B69B1EAB0AC05AA81620F2AB2B31DA2B4549E0ED5D8D16AA2 |

The 0.1.0 payload digest is 61D8ED63DBC4A2D6E00E58D4F8733E3C04FCF897E5393E93F24B4F8F72DD5BEA. The other baseline hashes are in [the previous release](#typed-reply-release). Preserve the matching CLI and installers before rebuilding. To reproduce locally from reviewed builds, use the following commands.

~~~powershell
pwsh -NoProfile -File scripts/release-test.ps1 -SelfTest
pwsh -NoProfile -File scripts/release-test.ps1 -Inspect
pwsh -NoProfile -File scripts/release-test.ps1 -RehearseCli -BaselineRoot .\target\baseline-0.1.0
~~~

**Blocked.** No installed Windows Sandbox launcher or usable disposable Windows VM was found. A running compute service did not provide a guest. Windows features, boot configuration and security policies were left unchanged. The machine-local target/release/upgrade-trial/AgentDeskTrial.wsb is ready for the [attended guest trial](../release-test.md). Recreate the kit on the destination host if the absolute mapping changes. Inside a fresh Sandbox with WebView2, run the following command and follow the visible wizards.

~~~powershell
powershell.exe -NoProfile -File C:\AgentDeskTrial\release-test.ps1 -RunInSandbox
~~~

Record actual HKCU registration, installed first launch, relaunch, in-place upgrade, tray Quit, removal and preserved data evidence before closing AD-13. Until then these checks are unverified. External providers, customer pilots, remote team deployment, reboot, sign-in, secondary translation coverage, large workspace pagination and distribution review remain open as described above.

## Large workspace release

2026-12-16 on local main. Unsigned Windows x64 0.1.2 at a6c1a24. The Windows Sandbox lifecycle trial is **deferred by request**. The preserved two-release kit described above still contains 0.1.0 and 0.1.1. Do not use it as evidence of installing 0.1.2.

**P0, P2, AD-02 and AD-04 implemented and verified within the following scope.** Owner-only state pagination (0eafc48, 7043c76, f1145d5, 4ecc184) adds versioned continuations, cached projections and conditional refresh. Original unpaged callers retain their response shape. A workspace, size, month or generation mismatch invalidates continuation. Activity remains a separate time-dependent window. Interrupted reads cannot replace the last complete view with partial data. See [the command examples](../commands.md#paged-workspace-reads).

The desktop (8274ec5, a2f0efd, cdfc5ee) limits primary lists, board, chart, search, decision and pilot histories to 50 visible records per page. Long selectors support filtering while preserving a selected ID. Settings loads on demand (c0f5f55). German and Vietnamese coverage now includes more permissions, spending and engineering controls (3053664). See [the navigation guide](../guide.md#navigate-large-workspaces).

**Native Windows evidence.** A synthetic isolated SQLite workspace contained 10,003 tasks in a 19,331,839-byte snapshot. The extracted 0.1.2 desktop displayed 10,003 open tasks, six Today rows and 50 Work rows on page 1 of 201. Its live authenticated broker served 101 CLI pages. A full ordered comparison matched all 10,003 expected IDs, including the final three. Maximum observed CLI output was 194,194 bytes. The unchanged poll returned 994 bytes. This observation preceded the final rebuild correcting a Settings loading-label character. The desktop received manual input during testing and was left open on the isolated data root. Quit that instance before launching another build. No customer data was used.

**Limits.** The stored company is still one SQLite snapshot. The engine rebuilds a redacted projection on changes and retains one in memory. Desktop search, cross-links, approval logic and counts still use an assembled in-memory workspace. Pagination limits transfer per request and rendered rows. It does not provide constant memory use or indexed server-side search. Individual rows exceeding the 8 MiB data budget are rejected. The unpaged CLI remains subject to the 16 MiB broker limit. No new schema migration is required.

**P10 and AD-14.** The [Git index review](../source-review.md) (a9d1e5a) checked 243 entries with three additional local identifiers and passed 19 fixtures. All four artifacts passed the direct scan. NSIS payload inspection passed. The two real CLI versions preserved the same pending decision and retry receipt in a temporary directory. Both CycloneDX reports validated locally with 416 source packages and four release artifacts. The installer remains unsigned and was never run.

| 0.1.2 artifact | SHA-256 |
| --- | --- |
| Agent Desk_0.1.2_x64-setup.exe | 0216F3835CF6C88701EC186B01BEAE61ACC558F9E9B0F9E841851919D9E8F5A2 |
| Desktop inside NSIS | AD0BEF7133BBC553C432E90AB472F01D3AE5A45CE2588F78C54855B2C1735BB9 |
| Standalone desktop | AD0693C82E690DBC56DBB427A1E72A8A9AF7819E5FD9C2207D30976FFAA6CA17 |
| CLI | 0404FE35DD3C2A83CBDC3D666EDC563C80EE7DF71F277E3DEA3C7F4D3EE42422 |
| Team server | A17CA081DC9C50481BE1EBBA1F57D64A1C5CC1E5EC71412EE5864E8AE6722474 |

~~~powershell
cargo test --locked -p engine --test pages
pwsh -NoProfile -File scripts/verify.ps1
pwsh -NoProfile -File scripts/replies.ps1 -Cli .\target\release\agentdesk.exe
pwsh -NoProfile -File scripts/release-test.ps1 -RehearseCli -BaselineRoot .\target\baseline-0.1.1
pwsh -NoProfile -File scripts/artifacts.ps1
node scripts/sbom.mjs
~~~

**Final verification.** scripts/verify.ps1 exited 0 with 137 Rust tests and 136 frontend tests across 19 files, strict formatting and lint, generated contract drift checks, TypeScript, Vite, Windows broker restart and continuation, three calendar dates, both restricted runtimes, forced exit and native cleanup. The two opt-in Windows tests passed separately for transient shortcut collision and session credential isolation. All 17 versioned CLI checks passed on debug and release builds. The engine regression fixture reconstructs 2,203 tasks across the broker size limit. Frontend fixtures cover 10,049 mixed records, page clamping, keyboard navigation, 2,000 options, filter safety and workspace cancellation.

**Remaining ALL work.** Keep the installer trial deferred. Native assistive technology, DPI, physical reboot, sign-in and notification checks remain open. Indexed workspace search and incremental page loading were subsequently implemented in 0.1.3. Continue to treat provider fixtures, GitHub stand-ins and pilot simulations as synthetic. Live providers, remote integrations, customer pilots, remote teams, signing and publication have no new authorization. The owner decisions on license, repository ownership, signing and security contact and the redistribution review remain open.

## Indexed workspace release

2026-12-16 on local main. Unsigned Windows x64 release 0.1.3 at 60fe8c6. The Sandbox trial remains deferred by request. The installer was inspected without running it. No external provider, live MCP server, remote repository or customer workspace was used. The existing 0.1.2 synthetic desktop was left undisturbed. Quit it before opening the new desktop so single-instance handling does not return to the older window.

**P0, P2, AD-02, AD-04 implemented and verified within the following scope.** The [search decision in ADR 5](../architecture.md) and [command guide](../commands.md#indexed-workspace-reads) describe the protocol. Commits e251bf4 and 7412584 add the local index, compact dashboard and versioned list windows. Commits 716fff5 and 0aa8f3c isolate secondary collections, fetch run details and split oversized transfers. Further checks cover focus after delayed loads, retrying failed secondary reads, notes and manual drafts during refresh, and generation changes between parts. Unpaged and page_size clients retain the old shape. No database migration or additional dependencies were required.

**Native Windows CLI and authenticated broker.** A disposable 19,271,821-byte workspace contained 10,003 synthetic tasks. The final release CLI read a six-task overview in 17,592 bytes, then refreshed unchanged data in 1,101 bytes. The last three tasks arrived in 6,659 bytes. Case-insensitive title and ID searches returned the last task in 2,801 bytes each. A page of 50 matches used 97,182 bytes. The detail read used 5,017 bytes. A real task edit invalidated the previous generation. The old title produced zero matches and the new title identified exactly the edited task. The same worker PID served these calls and stopped cleanly. Measurements are CLI stdout bytes from this fixture, not latency guarantees or total process memory.

**Desktop evidence.** Mocked Tauri IPC covers Today, initial counts, Work and board navigation, global and filtered search, clamping, keyboard navigation, cancellation, run costs, note revisions, drafts and multipart consistency. The new desktop was compiled and its packaged payload independently inspected. Native visual testing of these specific screens remains pending. Earlier screenshots refer to prior builds.

**Limits.** The cached owner projection retains the full aggregate in memory and needs rebuilding after writes. The index is created lazily and keeps no separate persistent search text. Very short queries and fields beyond the posting budget use exact fallback matching. Secondary collection views receive that collection, and Settings plus some linked editors still need full paged reads. A single record over the transport budget is rejected. Test changes with the following commands.

~~~powershell
cargo test --locked -p engine --test windows --test pages
pnpm --dir apps/desktop exec vitest run --environment jsdom src/IndexedPages.test.tsx src/Overview.test.tsx src/workspace.test.ts
pwsh -NoProfile -File scripts/verify.ps1
pwsh -NoProfile -File scripts/replies.ps1 -Cli .\target\release\agentdesk.exe
pwsh -NoProfile -File scripts/release-test.ps1 -RehearseCli -BaselineRoot .\target\baseline-0.1.2
pwsh -NoProfile -File scripts/artifacts.ps1
node scripts/sbom.mjs
~~~

| 0.1.3 artifact | SHA-256 |
| --- | --- |
| Agent Desk_0.1.3_x64-setup.exe | BB1CBB96EE2DF8D170A94050CAACD25DEAA441F37F2292E615DC550EF35AA320 |
| Desktop inside NSIS | 01B8F3D718BF75949A7A1E2B1D24788E3DD6ABF3DAC98D36B64F50F43CE8D6ED |
| Standalone desktop | 93E65F786E7EA93919326E24E166FA4F0B44F83C79381E8595DA9BB982C6C2FF |
| CLI | 22960FD64723A596DEFB52B913D52663A8B2B07A0C4A64A31FD9E9A512FB7CCC |
| Team server | FA76D1B26328EBA1B652FF7CC07DE3F2F50F06CE5DEDE5B16D401D8ADD2BBF50 |

**Final verification.** The final scripts/verify.ps1 rerun exited 0 with 148 Rust tests and 153 frontend tests across 21 files, strict lint, formatting, generated binding checks, frozen lockfiles, calendar smoke, authenticated broker, restricted native and WebAssembly execution, forced exit recovery and production build. The two opt-in Windows checks passed separately with a transient shortcut and synthetic session credential. All 22 CLI checks passed on debug and release builds. The 0.1.2 to 0.1.3 CLI transition preserved one review and the original receipt. The source review covered 248 entries and 19 fixtures. All four artifacts passed direct scanning. The unpacked NSIS payload matched the expected bundle marker. Both CycloneDX reports validated with 416 source packages and four release files.

**Open acceptance work.** Keep the Sandbox lifecycle trial deferred. The next local check is native WebView navigation of the indexed views after the earlier synthetic desktop is closed, including keyboard focus, physical DPI and system contrast. Separate logins, reboot, sign-in notifications, full localization and screen reader evidence are pending. Provider fixtures, remote GitHub stand-ins and synthetic pilots remain simulations. No new authorization for external services, customer data, real team deployment, signing or publication was provided. Owner decisions on license, security contact, repository and signing and the third-party redistribution review remain open.

## Incremental persistence release

2026-12-16 on local main. This unsigned Windows x64 candidate is 0.1.4. The phase and regression tables above remain the ALL acceptance matrix. No live service or customer workspace was used. Keep the separately deferred installer trial on hold.

**Storage and updates.** Starting at 34644e3, fd2e2f6 added migration 5, ordered rows, keyed fields, audit fencing and task changes for warm search and page projections. 1f13a84 connected Settings to a reduced multi-part read with the latest activity event. ec7d13b added direct controls and competing-claim coverage. 3385818 added versioned collection digests and tested restore across the layout threshold. c5d8ca4 added the real Windows broker comparison. See [ADR 6](../architecture.md#adr-6--incremental-sqlite-storage) for fallback rules and the [upgrade procedure](../guide.md#upgrade-an-existing-desk-to-014) before opening existing data.

**Local release trial.** The preserved 0.1.3 CLI initialized a temporary database for each run. Both trials expanded a synthetic workspace to 10,003 tasks and 19,271,821 bytes before starting a broker. The candidate migrated the database to schema 5. After checkpointing the write-ahead log, the same last-task edit produced the following results.

| Observation | 0.1.3 | 0.1.4 |
| --- | ---: | ---: |
| WAL bytes after one edit | 19,446,432 | 37,112 |
| Workspace snapshot column after edit, bytes | 19,270,094 | 851 |
| First overview, ms | 135 | 345 |
| Edit command, ms | 243 | 58 |

These are single observations including CLI overhead. The 851 bytes are the header alone. Normalized records use additional space. Cold reads can be slower. This trial measures WAL file size, not total storage or physical device writes. On 0.1.4 the header stayed identical, one record received a new revision, and the workspace version and audit each advanced once. The broker rejected the stale generation, removed the old search match and found the edited title. Settings delivered all task IDs in order across three parts with unrelated criteria omitted. After a clean stop, a new process read the edited task.

**Limits.** Full saves at 128 selected list entries or 256 KiB promote existing workspaces on write. Initial promotion, cold projections, broad editor joins, exports and general state transitions still process the aggregate. A warm projection can patch task and control changes. Reordering, changed task lengths or dependencies can require additional passes over positions or summaries. The full in-memory view and the Settings list of task references scale with workspace size. The write optimization leaves authorization, run settlement and safety controls in the existing domain. See the [command protocol](../commands.md#indexed-workspace-reads).

**Reproduce.** The two optional Python checks use the saved 0.1.3 CLI under target/baseline-0.1.3 and the new release CLI. See [release verification](../release-test.md) for the temporary fixture. Run the following from the repository root with the release artifacts in place.

~~~powershell
cargo test --locked -p engine --test incremental
pwsh -NoProfile -File scripts/verify.ps1
python scripts/incremental.py --baseline-only
python scripts/incremental.py
pwsh -NoProfile -File scripts/release-test.ps1 -Inspect
pwsh -NoProfile -File scripts/release-test.ps1 -RehearseCli -BaselineRoot .\target\baseline-0.1.3
pwsh -NoProfile -File scripts/replies.ps1 -Cli .\target\release\agentdesk.exe
pwsh -NoProfile -File scripts/workload.ps1 -Cli .\target\release\agentdesk.exe
pwsh -NoProfile -File scripts/artifacts.ps1
node scripts/sbom.mjs
~~~

**Final verification.** Release commit f918969. The full scripts/verify.ps1 run exited 0 with 165 Rust passes, 155 frontend passes in 22 files, strict lint, formatting, generated binding checks, frozen dependencies, production build and Tauri diagnostics. Both normally ignored Windows tests passed separately for transient shortcut collision and session device enrollment over pinned loopback TLS. The smoke checks covered three calendar dates, replay and approval. The restricted examples produced pending drafts under WebAssembly and native isolation. Forced exit, job death, staging and profile cleanup and idempotent restart passed. The nine incremental integration tests include concurrent claims, cross-Desk refresh, exact promotion boundaries, skipped collections, audit rollback and restore in both layouts.

Standalone and NSIS builds passed. After the standalone rebuild, packaging and inspection ran again to keep the final binary, embedded payload and inventories consistent. The CLI upgrade rehearsal preserved a pending review and its original receipt. All 22 CLI checks passed in debug and release. A separate offline workload returned seven drafts and one cancellation. The final source review covered 255 Git index entries, 19 fixtures and three private terms. All four artifacts passed direct scans. NSIS inspection verified the embedded desktop. CycloneDX schema validation passed for 416 dependencies and four files.

| 0.1.4 artifact | SHA-256 |
| --- | --- |
| Agent Desk_0.1.4_x64-setup.exe | 3A0DAEE20C821EB81CACB939D43386D2DCF87A5629BFEA2F3187A140A4E7E466 |
| Desktop inside NSIS | 6875B571A58DBA2224195B59C31C39370DE2DC84E088C63FADC7E7AFEAD35D3E |
| Standalone desktop | 7998076DBBAB32624F5BD092AF7261745DB590E3B637A94CD9AAFE63CFAF2717 |
| CLI | 2717811C7F326DE75749E2C87105EB45D4F72E66A524BDE2F9DD81320B3DBD86 |
| Team server | BBFFAE451A8249909066449D0547C1DCDC68732FE37335C23313D5DB3546C67E |

**Historical follow-up.** The previous interactive desktop session was still open and was left untouched. After it is closed, exercise 0.1.4 in a fresh temporary data root with the desktop workload. Check indexed navigation, a task change from another client, Settings refresh, keyboard focus, contrast and physical DPI in the native WebView. Current desktop evidence for those changes uses simulated IPC. Measure cold projection cost before changing the layout further. Keep the Windows Sandbox installer trial deferred. Native accessibility, translation coverage, separate logins, reboot, sign-in notifications and longer sleep and streaming trials are open. Real providers, remote integrations, customer pilots and multi-host deployment remain unverified. No new external access, installation, signing or publication was performed. License, repository owner, security contact, signing and third-party redistribution review remain owner decisions.

## Cold hydration and native updates

2026-12-16 on local main. Unsigned Windows x64 candidate 0.1.5. The phase and AD tables above remain the ALL acceptance matrix. No new dependency, schema change, external service, install or publication.

**Implementation.** Starting at fa6b2ce, ca653ce added the controlled cold-read comparison. 77be25c added ordered 512-row reads, direct task decoding and typed task projections. Reads for display skip the write-side digest pass. See [ADR 7](../architecture.md#adr-7--cold-workspace-reads). Full views still traverse the workspace, map collections still aggregate by kind, and initial search visits all indexed values. 263c3a1 fixed a stale run limit input discovered in native testing. 78a7315 extended the workload test. bb052c5 fixed read races observed during dispatch. A stale list, section or detail now requests the active overview after a short delay, joins an in-flight refresh and discards the obsolete read when the token advances. Write conflicts remain visible. Release commit da0235d includes the version and operating notes.

**Process-cold benchmark.** On an Intel Core i7-12700K, 20 logical processors and 32 GiB of RAM, Python seeded copies of one normalized synthetic schema 5 database with 10,003 tasks and 19,271,821 source JSON bytes. Each view used one discarded warmup per executable and six alternating measurements per version. The process and engine were fresh for each read. File caches were warm. The final comparison ran after compilation, including CLI startup and response serialization. All JSON fields matched. The improvement applies to this workload.

| Median elapsed | 0.1.4 | 0.1.5 | Reduction |
| --- | ---: | ---: | ---: |
| Overview | 256.0 ms | 168.2 ms | 34% |
| Last task | 265.1 ms | 162.4 ms | 39% |

**Native Windows evidence.** The previous interactive desktop stayed open. A separate release-profile Tauri build used a temporary identifier and title with the same application code, a private WebView profile and synthetic data directory. Each trial checked the broker PID. The packaged binary uses the production identifier and excludes the trial identifier. The packaged installer was inspected separately. See [reproduction steps](../desktop.md#extended-queue).

- Today reflected a CLI edit without a manual refresh. Keyboard navigation reached Work page 201 of 201 and focused the pagination status. The list kept its page while a second client edited, claimed and appended records. It showed 10,001 through 10,004. Ctrl+K found both changed titles. Editing the two matching sets replaced the old result while preserving the query. A detail view opened the new task ID and criteria.
- The initial native Settings trial exposed a stale input. The summary showed 847 and the untouched input still showed 1,000. After fixing it, a restart preserved the changes and both controls followed 847 to 625. An unsaved 626 remained while the summary moved to 740. After both values reached 626, the next change to 810 updated both. The regression test also checks retained focus.
- High contrast and 200% in-app text rendered Work, Settings, Today and Activity in the WebView. Alt+2 and the board showed the latest rows. Two CLI claims and a completion put the corresponding cards into claimed and done. The navigation rail scrolled to Quit. These checks cover app appearance, not Windows forced colors or physical display scaling.
- On one restart the window was observed by 587 ms, broker ownership by 1,088 ms and a CLI overview by 1,303 ms. A populated Today accessibility tree with the edited task, 10,004 open tasks and limit 847 was observed within 2.213 s including test harness startup. Closing to tray preserved the broker. Over 30.533 seconds paused in the tray the host consumed 46.875 ms of CPU time and peaked at 37,335,040 sampled private bytes, excluding WebView2 processes. A second launch restored the original process. In-app Quit exited the test instances.
- Three offline rounds respected the eight-run and one-active-run-per-role limits. One request was cancelled in 29 ms. The desktop completed 23 drafts in 45,073 ms including polling and submitting subsequent rounds. The CLI made 208 bounded log reads with 25 distinct counts, maximum 42 ms. The final state had 120 events. Host private memory peaked at 13,672,448 bytes. Top-level data including SQLite sidecars changed from 620,616 to 4,681,376 bytes. Checkpoints affect these totals. No model or network wait was involved.
- During that workload Activity briefly displayed a refresh error before recovering on the next poll. The new regression first failed with the old behavior. After the fix, an edit during Work navigation appeared within 1.101 seconds of starting the navigation check. On the final trial a second demo run was submitted immediately before opening Activity. It showed loading followed by both successful drafts pending review without a manual retry. All test desktop instances were closed.

**Verification.** scripts/verify.ps1 exited 0 with 167 Rust passes, 156 frontend passes at that point, formatting, strict lint, locked dependencies, binding checks, calendar and broker smoke, both restricted runtimes, forced exit and cleanup. Two opt-in Windows tests passed separately for transient shortcut collision and session device enrollment. After the final read-race change, TypeScript, lint, all 157 frontend tests across 22 files and both desktop builds passed. The previous incremental experiment again measured a 37,112-byte WAL with one changed record, an unchanged 851-byte header, one audit entry, correct search and a cold restart. Both debug and release passed 22 CLI checks. The 0.1.4 to 0.1.5 CLI rehearsal preserved one pending review and its receipt. Source review passed with 256 tracked entries, 19 fixtures and three private terms. Four files passed release scanning, NSIS payload inspection passed and the CycloneDX reports validated with 416 source packages and four release files.

~~~powershell
cargo test --locked -p engine --test incremental --test pages --test windows
pwsh -NoProfile -File scripts/verify.ps1
python scripts/cold.py
python scripts/incremental.py
pwsh -NoProfile -File scripts/workload.ps1 -Cli .\target\release\agentdesk.exe -Rounds 3
pwsh -NoProfile -File scripts/release-test.ps1 -Inspect
pwsh -NoProfile -File scripts/release-test.ps1 -RehearseCli -BaselineRoot .\target\baseline-0.1.4
pwsh -NoProfile -File scripts/artifacts.ps1
node scripts/sbom.mjs
~~~

| 0.1.5 artifact | SHA-256 |
| --- | --- |
| Agent Desk_0.1.5_x64-setup.exe | 6AF294627566619B79C8610745EFDA20BFB32FC27603625A9A1431268CB67311 |
| Desktop inside NSIS | 2DBF2D7FD2ABCF30D7E9C0E177C3BE3CBEE87CE2E60AAB75B457E2996E891E99 |
| Standalone desktop | 09D0BDCF0D135B3A3C5C1C18B77D1D350CF98BE0AB09A288E2D2B5E8A14D392D |
| CLI | B8947100F46E0939424FF21EE3DAAA35E1D9807A7DCFA9CAA3106275FF5EFC0B |
| Team server | CE2A9FB41BD792ED866EBDAFB9597F0CF0A7CA501303E9767B363699FE828396 |

**Historical follow-up.** Keep the Windows Sandbox installer lifecycle deferred. Further local performance work can target loading only the rows required for a cold task detail or dashboard while retaining the current generation, redaction and summary checks. Windows forced colors, physical DPI, screen reader, separate logins, sign-in notifications, actual sleep and reboot and complete localization remain open. The queue workload measures local activity polling. Live streaming providers, remote integrations, multi-host team deployment and real pilot evidence remain unverified. No customer accounts or workspaces were accessed. Owner decisions remain on license approval, repository ownership, security contact, signing and third-party redistribution review.

## Agent Desk by Corely

2026-12-16 on local main. Unsigned Windows x64 candidate 0.1.6. Commit ddc721e updates the [project identity](../../README.md), desktop, CLI help, package metadata and release inventories. The P0–P10 and AD-01–AD-14 tables above still apply.

**Identity and boundaries.** The product remains Agent Desk. Corely is the public byline and Windows publisher. The website and repository supplied by the owner are metadata only. The desktop displays them in Settings → About Agent Desk without network requests. There is no dependency on Corely accounts, infrastructure, code or services. The Windows application identifier, command name, data root and schema 5 remain unchanged. The installer publisher field does not confer code signing. Apache-2.0 is proposed and LICENSE.candidate is unchanged. No remote was configured or contacted for publication.

**Evidence.** Setup and Settings tests cover the byline, description, project addresses, proposed license and localization. The CLI help regression checks that requesting help leaves the workspace directory absent. The release executable reports Agent Desk, Corely and 0.1.6 in its Windows version metadata. The generated NSIS script has the requested manufacturer and homepage. Direct artifact checks, embedded payload inspection, the 0.1.5 to 0.1.6 CLI rehearsal, 22 release CLI checks and the eight-job synthetic workload passed. CycloneDX schema checks passed for 416 dependencies and four files. Both inventories include the publisher, website and repository, with no active product license asserted.

| 0.1.6 artifact | SHA-256 |
| --- | --- |
| Agent Desk_0.1.6_x64-setup.exe | F3B297E17152B206A8B40EF4A5957CF63E0BBE74330EF985428C9886B6D24C95 |
| Desktop inside NSIS | 6A89C558A8929AD40562EF8E9A5FF2606F52B17B709047EC4038D9A75D2EE1F5 |
| Standalone desktop | 1490F2C26B3DAE93CA0ABAAF28E17DD708153074056FCB9D6EF77837EBBB6C4D |
| CLI | 1B09D827A75BE001AC8D94839E1940063D6FF06F5D5ADBAA0C90DACEF7525471 |
| Team server | 0E26568121B9DAA61EFD6E2086470DD43CF9B555DD8397CA27975404F5148C5A |

~~~powershell
.\target\release\agentdesk.exe --help
cargo test --locked -p agentdesk-cli --test commands
pnpm --dir apps/desktop exec vitest run --environment jsdom src/SettingsWindow.test.tsx src/App.test.tsx
pwsh -NoProfile -File scripts/verify.ps1
pwsh -NoProfile -File scripts/package.ps1
pwsh -NoProfile -File scripts/release-test.ps1 -Inspect
pwsh -NoProfile -File scripts/release-test.ps1 -RehearseCli -BaselineRoot .\target\baseline-0.1.5
~~~

**Final verification.** The full verification script exited 0 with 168 Rust tests and 157 frontend tests in 22 files. Both opt-in Windows checks passed separately. Formatting, strict lint, frozen dependencies, generated bindings, the production build, smoke checks, restricted runtimes and forced exit recovery passed. The source review covered 256 entries and 19 fixtures. All six optional local-name substring findings were reviewed and confined to the owner-supplied GitHub address. No scanner rules changed.

**Historical follow-up.** Keep the application independent and use the new public identity. Site deployment, repository publication, signing, licensing approval, the security contact and redistribution review remain separate work. The native UI evidence above is for 0.1.5. The 0.1.6 branding was verified through automated UI tests, release builds and Windows metadata. Keep the Windows Sandbox lifecycle trial deferred. Earlier open acceptance work on physical accessibility, separate sessions, sign-in, sleep, real provider and pilot checks remains outstanding.

## Selective workspace release

2026-12-16 · Windows x64 · 0.1.7 · local main. The phase and AD tables above remain the ALL acceptance matrix. The owner previously published the repository through 3763d55 at [GitHub](https://github.com/hadoan/agent-desk). This batch stays local. The [earlier hosted run](https://github.com/hadoan/agent-desk/actions/runs/49857960443) could not start jobs because of an account billing or spending limit annotation. Local checks below are independent. No account or workflow changes.

**Implementation.** 51d7326 established the 0.1.6 comparator, 375cb4f specified parity across claim and concurrent write boundaries, and f6df55c implemented selective reads. 7c110b3 corrected stale task details found in the native trial. 4e9e44b packaged the candidate and documented the upgrade. No new dependency or change to the command or backup formats.

Read [the upgrade instructions](../guide.md#upgrade-an-existing-desk-to-017) before first launch on existing data. Back up with the old version, stop all processes sharing the directory and keep an offline copy. Upgrade all binaries together. Check schema 6 and health with `doctor`. Roll back only with a pre-upgrade copy.

[ADR 8](../architecture.md#adr-8--selective-owner-windows) documents the atomic summary backfill, task maintenance triggers, indexes and cache boundaries. A normalized workspace can answer Today, exact task and unfiltered Work reads without decoding unrelated task bodies. The engine can still reuse a complete projection and update it incrementally. A partial selection is limited to the requested view, workspace, version and position or record. Tests cover ordering, scope changes, clamping, edits, concurrent writers, migration and restoration. Today still scans compact dependencies and reads related collections including run and message history. Search, filtered lists and other full views still pay for complete hydration on first use.

**Cold reads.** Intel Core i7-12700K, 32 GiB, Windows release builds, 10,003 normalized tasks from 19,271,821 source JSON bytes. Each view used six alternating samples per version after one discarded read per executable. Each request started a fresh CLI process with warm OS file caches, no resident broker and no existing engine projection. All response fields matched 0.1.6. Migration preserved the workspace revision. The first health check including migration took 200.0 ms and the second 100.3 ms. These measurements include process overhead and exclude WebView rendering.

| Median elapsed | 0.1.6 | 0.1.7 |
| --- | ---: | ---: |
| Today | 139.3 ms | 33.1 ms |
| Task L-10003 | 139.4 ms | 32.0 ms |
| Work offset 10000 | 137.7 ms | 32.7 ms |
| Work offset 99999, clamped | 136.6 ms | 32.3 ms |

**Incremental updates.** The broker test on a synthetic 0.1.3 upgrade recorded a single revision for one edit with an unchanged 851-byte workspace header and 37,112 WAL bytes. Stale search results disappeared. Multipart Settings and cold restart passed.

**Native desktop.** All trials used temporary synthetic data with the CLI connected to the same broker PID as the WebView host. See [desktop reproduction](../desktop.md#large-workspace-check).

- A separate release-profile Tauri instance using a temporary title and identifier opened a normalized schema 5 database in a Unicode path with spaces. Health reported schema 6. With other builds active, the window title appeared after 566 ms, broker after 1,210 ms and the CLI overview after 1,253 ms. Populated WebView controls were observed within 2.63 seconds including harness time. In-app high contrast and 200% text were exercised.
- An edit from the CLI updated Today and a new dependency showed one blocked task. Completing its prerequisite removed the blocker, promoted L-00007 and left 10,002 open tasks. Work retained page 201 through appending L-10004, editing and claiming L-10001. The list refreshed but the open task still displayed an earlier title and criteria. A frontend regression reproduced this failure before the fix.
- The final standalone 0.1.7 binary opened the migrated 10,004-task workspace with 10,003 tasks open. Window title, broker and CLI overview were observed at 559, 1,006 and 1,047 ms. With L-00001 open, a CLI edit changed its title and criteria in place. A subsequent claim switched the open panel to claimed and selected CPO. Today agreed after closing the panel. In-app Quit exited the test host. The automated interaction test also verifies unsent handoff retention, stale preview removal and the new title in Edit.
- In three desktop rounds, 24 offline demo jobs produced 23 drafts, one cancellation and 120 events in 45.232 s including log reads. Today showed 7, 11, 16 and finally 23 pending reviews during sampling. The cancellation command took 42 ms. The 212 log samples returned 25 different counts with a 37 ms maximum read. Peak sampled host private memory was 13,250,560 bytes excluding WebView subprocesses. The data directory grew from 633,096 to 4,780,184 bytes while open. No model or network time was involved.

**Final checks.** The full verification script passed 171 Rust tests and 158 frontend tests in 22 files. Both opt-in Windows tests also passed separately. Frozen dependency installation, formatting, Clippy, generated bindings, type checking, lint, production build, DST checks, 22 CLI checks, WebAssembly and native restricted execution and forced-exit recovery passed. The release CLI additionally waited through the actual 105-second worker lease and recovered without replay. The 0.1.6 to 0.1.7 CLI upgrade preserved a pending review and its receipt. Package inspection and artifact checks passed. The source and artifact CycloneDX reports list 416 and 4 components respectively. The source review checked 259 index entries and 19 fixtures. All seven optional local-name substring findings in the final tree were in the approved repository address.

| Unsigned local artifact under target/release | SHA-256 |
| --- | --- |
| agentdesk-desktop.exe | `006A7A1E49A76737237F0554BE37071C042C185305AAB5CD46113DF4BBFA4162` |
| bundle/nsis/Agent Desk_0.1.7_x64-setup.exe | `4A5D95865992504CFF86C59E7741D761BEDDD6F4B258B71860EE9E44F25C2ABF` |
| Desktop inside the installer | `6605FC66DEFB29BC6E10539688FBC6DC80FFDA463E9AD724BB33734C4D017C25` |
| agentdesk.exe | `9BF51F308197DB613A2314F64793D6E176A36C4906F8BBFCEC810EBD5D372B00` |
| agentdesk-team-server.exe | `2D82A1CD47C24A853EE0B6626E073448CCD5151ED7376719E16747E00B47EB72` |

**Reproduce on Windows.** Preserve trusted 0.1.3 and 0.1.6 baselines in the corresponding ignored target/baseline-* directories for the historical comparisons. Quit the production desktop before the temporary desktop workload. Use Quit again at the end. Rebuilding can change binary hashes.

~~~powershell
pwsh -NoProfile -File scripts/verify.ps1
pwsh -NoProfile -File scripts/package.ps1
pwsh -NoProfile -File scripts/release-test.ps1 -Inspect
pwsh -NoProfile -File scripts/release-test.ps1 -RehearseCli -BaselineRoot .\target\baseline-0.1.6
python -u scripts/cold.py
python -u scripts/incremental.py
pwsh -NoProfile -File scripts/restricted.ps1 -Native -ForceExit -WaitForLease -Cli .\target\release\agentdesk.exe
pwsh -NoProfile -File scripts/workload.ps1 -Desktop -Cli .\target\release\agentdesk.exe -Rounds 3
~~~

**Historical follow-up.** Keep the Windows Sandbox installer lifecycle trial deferred as requested. No installer ran on the host. For performance work, measure a large run and message history, then limit Today reads while preserving pending counts and review order. Keep full search parity as a regression check. Physical DPI, OS forced colors, screen readers, complete translations, independent Windows sessions, sign-in, sleep, reboot and power interruption remain open. Live providers, remote team, Git and MCP operations and business pilot outcomes require appropriate environments and authorization. Keep the offline defaults. Apache-2.0 remains proposed. Licensing, third-party redistribution review, a security contact, signing, website deployment and optional external access still need owner decisions.

## Dashboard history release

2026-12-16 · Windows x64 · 0.1.8 · local main. Continued from 62915df. The P0–P10 and AD-01–14 tables at the top remain the ALL acceptance matrix. No live business data, external dispatch, installation, repository push or publication in this batch.

**Milestones.** a29d659 established cold versus full overview parity across real acknowledgements and decisions. 37ae1c2 added the 0.1.7 control benchmark. db7b4d9 corrected locale changes for dates and handoff activity. 332c797 introduced schema 7 and selective history reads. 7e55a95 packaged the candidate and documented upgrades. 3065bf1 added a second benchmark with 9,000 failed attempts.

**Storage.** Read [the upgrade instructions](../guide.md#upgrade-an-existing-desk-to-018) before opening existing data. Back up with the old CLI, quit all users of the directory, retain a copy while closed, upgrade all binaries together and check `doctor` for schema 7 and healthy storage. Roll back with a pre-upgrade copy. No new dependency or backup, command or response format change.

[ADR 9](../architecture.md#adr-9--dashboard-history) explains the three partial indexes and full-history check for superseded failures. The engine retrieves selected tasks, runs and messages in ordered batches of up to 512. A pending failed run remains reviewable even if a later hidden success clears its failure flag. An audit failure rolled back changes to decisions, acknowledgements and failures. Cross-client parity tests include draft edits and hidden search results. The full projection remains available for search and history.

**Process-cold results.** Intel Core i7-12700K, 32 GiB, Windows release CLI, 1,000 tasks, 10,000 runs and 10,000 messages in each synthetic workspace. Six alternating reads per executable after one discarded read, fresh processes and warm OS file caches. Median times include startup and serialization. Each comparison required complete Today and archive search response equality, a successful migration and an unchanged workspace revision.

| History | Source JSON bytes | 0.1.7 | 0.1.8 | Reduction |
| --- | ---: | ---: | ---: | ---: |
| 3 failures | 22,271,020 | 240.3 ms | 43.2 ms | 82% |
| 9,000 failures | 15,866,260 | 188.6 ms | 90.3 ms | 52% |

Earlier quiet rerun of the first case gave 243.0 and 41.7 ms. The two histories differ in body size, so compare versions within each row. Grouping failed candidates still scales with failure history. First health checks including migration varied from 274 to 670 ms in the standard case, with repeat checks around 132–137 ms. Rendering and migration are excluded from the table. The separate 10,003-task schema 5 comparison passed including clamping, Work page 201 and task detail. The 0.1.3 upgrade test again changed one record with an unchanged 851-byte header and a 37,112-byte WAL. Search, multipart Settings and cold restart passed.

**Real Windows desktop.** The standalone production binary opened the archived schema 6 fixture under a temporary Unicode path with spaces. The CLI connected to the same broker PID. Window title, broker and first CLI overview were observed at 485, 1,115 and 1,149 ms during other checks. These are separate from WebView readiness.

- Today showed 4 open tasks, 3 reviews, 3 unread handoffs, Inbox 6 and one failure. A CLI acknowledgement and task completion reduced Inbox to 5 and open tasks to 3, removed the failure and retained the deadline order T-0003, T-0005, T-0004.
- The language selector updated dates, event labels and manual submission text in Vietnamese and German. A synthetic rejection removed the first decision. A new handoff kept Inbox at 5 with 2 decisions. English was restored. Search found archived M-06789 and R-06789. After returning to Today, another acknowledgement reduced Inbox to 4. The Daily brief opened the correct pending R-09005. In-app Quit exited the test host.
- A separate 3-round offline desktop workload completed 24 jobs with 23 drafts, 1 cancellation and 120 events in 45.395 s including log reads. Closing the window hid it, and a second launch restored the same PID and window without creating the second data directory. Review counts advanced from 4 to 11, 17 and 23. Cancellation took 36 ms. The 169 log samples showed 25 distinct counts and a maximum 208 ms read during parallel verification. Sampled host private memory peaked at 13,393,920 bytes excluding WebView subprocesses. Open data files grew from 715,232 to 4,792,472 bytes. Quit exited the host.

**Release checks.** Full verification exited 0 with 173 Rust tests and 160 frontend tests across 22 files. Windows shortcut collision and session credential enrollment passed separately. Frozen dependencies, formatting, Clippy, generated bindings, TypeScript, lint, production build, DST, 22 CLI checks, WebAssembly and native restricted runtimes, forced exit and cleanup passed. The release CLI also waited through the actual worker lease and recovered without replay. The 0.1.7 to 0.1.8 CLI rehearsal preserved one pending review and its receipt. Artifact inspection and schema validation of the 416-component source and four-component release inventories passed. Source review passed 19 fixtures and 262 index entries. All seven machine-name substring matches were confined to the approved repository URL.

| Unsigned local artifact under target/release | SHA-256 |
| --- | --- |
| agentdesk-desktop.exe | `0663B5B088D93B72B1FC9F94C4A79FA249F5DAC2A0D52A34899A85C00E86BB04` |
| bundle/nsis/Agent Desk_0.1.8_x64-setup.exe | `69989CFC8D67BDE331AC9C15A8772335D7E307136F5A7A5C121DC9F066E915E7` |
| Desktop inside the installer | `C17A2AEBC73E79BD4AEC84185B43975DEB9326DE60A1FFF72C040397307B4BA6` |
| agentdesk.exe | `25C52CB72534B6B53CC2B5962578EE2D7E5334711196A3508BDAA5F6687E106D` |
| agentdesk-team-server.exe | `011EECA7430CB658AF2DE6D0CE20A465088DB32F87B50630433B44AD6C673AA5` |

**Reproduce on Windows.** Preserve trusted baselines in ignored target/baseline-0.1.3, target/baseline-0.1.6 and target/baseline-0.1.7 directories. See [the dashboard trial](../desktop.md#dashboard-history-check) for a separate interactive check. Quit any running production desktop before the workload and use Quit afterward.

~~~powershell
pwsh -NoProfile -File scripts/verify.ps1
pwsh -NoProfile -File scripts/package.ps1
pwsh -NoProfile -File scripts/release-test.ps1 -Inspect
pwsh -NoProfile -File scripts/release-test.ps1 -RehearseCli -BaselineRoot target/baseline-0.1.7
python -B -u scripts/history.py
python -B -u scripts/history.py --retry-heavy
python -B -u scripts/cold.py
python -B -u scripts/incremental.py
pwsh -NoProfile -File scripts/restricted.ps1 -Native -ForceExit -WaitForLease -Cli .\target\release\agentdesk.exe
pwsh -NoProfile -File scripts/workload.ps1 -Desktop -Cli .\target\release\agentdesk.exe -Rounds 3
~~~

**Historical follow-up.** Keep the Windows Sandbox installer lifecycle deferred per owner instruction. For further local performance work, measure unfiltered Activity and exact run details on both archives. These still build a full projection. Preserve attempt, transmission, skill and spending evidence and verify search parity. Costs for many simultaneously actionable items, failure candidates, spending entries and task dependencies remain. Native language checks cover Today only. Full translation, tray-menu Quit, physical display scaling, OS forced colors, screen readers, shortcut focus from other apps, separate logins, sign-in, sleep, reboot and power interruption remain open. Live provider and remote team, Git and MCP operations and business pilot outcomes require appropriate environments and authorization. Keep external access disabled by default. Apache-2.0 is proposed. Redistribution review, licensing, security contact, signing and site deployment remain owner decisions. The previously reported GitHub Actions account limit was not changed or retested.

## Activity and run evidence release

2026-12-16 · Windows x64 · 0.1.9 · local main. Continued from 392fe9c. The P0–P10 and AD-01–14 tables above remain the ALL acceptance matrix. All work in this batch used synthetic fixtures. No live integrations, user workspaces, installer execution, publishing or remote writes.

**Milestones.** 81b32f0 captured the 0.1.8 Activity and detail comparison. 091484d added full versus selective parity tests. d30ca90 pinned review evidence after a live transition and rejected mismatched replies. 42a1e99 implemented selective Activity and detail reads. fdecd8a added the saved skill digest to each synthetic run and verified authorized edits. 52a7ee4 packaged the candidate and documented its upgrade and native checks.

**Upgrade and design.** Follow [the upgrade instructions](../guide.md#upgrade-an-existing-desk-to-019) before opening existing data. Back up with the old CLI, quit all clients of the directory, retain a copy while closed, upgrade all binaries together and check `doctor` for schema 8 and healthy storage. Roll back with the pre-upgrade copy. No new dependencies, backup fields or IPC changes.

[ADR 10](../architecture.md#adr-10--activity-and-run-evidence) records the new partial attempt index, scope and ordering. The owner Activity page reads up to 50 runs, their matching attempt numbers and transmissions. The exact run window retrieves all its attempts and reviewed skill revisions, the binding, transmission and agent connection. Spending still includes workspace-wide totals and the selected role. All lookups use one read transaction with the existing version checks. Tests count cached rows to verify that a sparse window contains no unrelated attempts, transmissions or runs. Switching to filtered Activity or global search loads the complete projection.

**Process-cold comparison.** Intel Core i7-12700K, 32 GiB, Windows release CLI with warm OS file caches. One warmup per executable, six alternating fresh processes per build and request. The fixture has 10,000 runs, 11,003 attempts, 9,999 synthetic transmissions, 10,000 messages, 10,000 skill bindings and their pins. Standard and retry-heavy fixtures contain 28,862,834 and 22,386,098 source JSON bytes respectively. Compare versions within each row. These medians include process startup and reply serialization. They exclude upgrade and WebView rendering.

| Request | 0.1.8 | 0.1.9 | Reduction |
| --- | ---: | ---: | ---: |
| Standard, first Activity page | 407.6 ms | 54.7 ms | 87% |
| Standard, page 200 | 441.1 ms | 53.2 ms | 88% |
| Standard, R-00003 | 417.6 ms | 43.5 ms | 90% |
| 9,000 failures, first Activity page | 349.3 ms | 48.1 ms | 86% |
| 9,000 failures, page 200 | 338.5 ms | 44.8 ms | 87% |
| 9,000 failures, R-00003 | 340.0 ms | 42.5 ms | 88% |

All fields matched the reference, including archived Unicode search in Rust, Activity filtering, historical retries, spending, the transmission and the reviewed skill. Schema migration and read-only comparisons preserved revisions. The standard first and repeat health checks took 212.8 and 152.5 ms. The retry-heavy checks took 123.7 and 98.6 ms. One subsequent edit incremented the revision once, replaced the fingerprint and kept the attempts, skill, connection, spending and transmission evidence. The 10,003-task migration comparison, dashboard history benchmark, incremental write, multipart Settings and cold restart passed. A single task edit changed one record with the 851-byte header unchanged and a 37,112-byte WAL.

**Native Windows checks.** The standalone production binary opened temporary Unicode data paths with spaces. The CLI verified the broker PID. No account or model was used.

- Activity showed page 1 of 200, T-1000 with attempt 2, and the final page ending at T-0001. The pending R-00003 showed a failed attempt followed by success. A CLI rejection updated the list without losing page 200. The first synthetic archive lacked a pinned digest, so the normal edit check refused it. The fixture now saves the digest. Authorization rules are unchanged.
- With complete pins the CLI edited R-00003. The panel held the original draft and fingerprint. An old-fingerprint decision returned `refresh_required` without changing the pending decision or version. Filtering by the new text found the updated run. Reopening showed its new destination, fingerprint and both attempts. Global search returned the archived handoff and matching run for `archiveprobe`.
- After appending a Demo job, the desktop showed 10,001 runs and 201 pages. The queued job was opened while paused. Resuming dispatch from the CLI through the desktop broker advanced that panel to a single successful attempt with a pending decision. A later CLI edit and pause retained the original evidence in the panel. Reopening revealed the new draft, destination and fingerprint. The worker was paused and the test host exited through Quit.
- Three separate desktop workload rounds produced 23 drafts from 24 jobs with one cancellation and 120 events in 44.892 seconds including log reads. Observed the window title after 267 ms and the broker after 515 ms. Close hid the window. A second launch restored the same PID and window without creating its requested data directory. Review counts progressed from 5 to 11 and 23. Cancellation took 28 ms. Across 212 log samples and 25 distinct counts the longest read took 49 ms. Sampled host private memory peaked at 12,701,696 bytes excluding WebView processes. Open data files grew from 744,048 to 4,833,648 bytes. In-app Quit exited the host.

**Release checks.** Full verification exited 0 with 177 Rust tests and 164 frontend tests across 22 files. Scoped tests included 34 engine unit tests, 10 incremental and 12 window tests. Windows shortcut collision and session credential enrollment passed separately. Formatting, frozen dependencies, Clippy, generated bindings, TypeScript, lint, production build, DST checks, 22 CLI checks, WebAssembly and native restricted runtimes, forced exit and cleanup passed. The release CLI independently waited for the worker lease to expire and verified no replay. The 0.1.8 to 0.1.9 CLI upgrade preserved a pending review and its receipt. Artifact inspection and validation of the 416-component source and four-component release inventories passed. Source review passed 19 fixtures and 266 index entries. All seven machine-name substring matches were confined to the approved repository URL.

| Unsigned local artifact under target/release | SHA-256 |
| --- | --- |
| agentdesk-desktop.exe | `C722DDD4231D828B9C8CDF352FF9C742DAAD78BE610C7EE5AD35DC9BB45DEAF4` |
| bundle/nsis/Agent Desk_0.1.9_x64-setup.exe | `B3601CB6997B3B4D6BC093B6B7B121D7011CF88A52BF013BDCF1724C69182B57` |
| Desktop inside the installer | `FE306C931E9186CC3D0966A249DBDA7B3BAF9DB3FCA20182AAC22ADE5CA2B7E3` |
| agentdesk.exe | `1F6573730BF9CDD2EB87FC26267D1D31490B865DAA46F23B37F3D6132DE5C843` |
| agentdesk-team-server.exe | `591C64A7D5667DC3B6BFDD28DDA46D7F7535EEBD5994317F85967FB8953DB03C` |

**Reproduce on Windows.** Preserve trusted baselines in ignored target/baseline-0.1.3, target/baseline-0.1.6, target/baseline-0.1.7 and target/baseline-0.1.8 directories. See [the Activity trial](../desktop.md#activity-and-review-evidence-check). Quit the production desktop before the temporary workload and use Quit afterward.

~~~powershell
pwsh -NoProfile -File scripts/verify.ps1
pwsh -NoProfile -File scripts/package.ps1
pwsh -NoProfile -File scripts/release-test.ps1 -Inspect
pwsh -NoProfile -File scripts/release-test.ps1 -RehearseCli -BaselineRoot target/baseline-0.1.8
python -B -u scripts/activity.py
python -B -u scripts/activity.py --retry-heavy
python -B -u scripts/history.py
python -B -u scripts/cold.py
python -B -u scripts/incremental.py
pwsh -NoProfile -File scripts/restricted.ps1 -Native -ForceExit -WaitForLease -Cli .\target\release\agentdesk.exe
pwsh -NoProfile -File scripts/workload.ps1 -Desktop -Cli .\target\release\agentdesk.exe -Rounds 3
~~~

**Historical follow-up.** Keep the Windows Sandbox installer lifecycle deferred per owner instruction. Further performance work can measure and reduce the first filtered Activity and search reads, which currently build a complete projection. Preserve literal Unicode matches, redaction, ordering and complete review evidence. Spending aggregation and large actionable sets still scale with workspace data. The P0–P10 and AD tables list remaining acceptance work. Full translation, tray-menu Quit, physical display scaling and shortcut focus, Windows forced colors, screen readers, separate logins, sign-in, sleep, reboot and power interruption remain open. Live provider and remote team, Git and MCP operations and business pilot outcomes require the appropriate environments and authorization. Keep external access disabled by default. Apache-2.0 is proposed. Redistribution review, licensing, security contact, signing and site deployment remain owner decisions. The previously reported GitHub Actions account limit was not changed or retested.

## Ledger and search release

2026-12-16 · Windows x64 · 0.1.10 · local main. Continued from d94f6c6. The P0–P10 and AD-01–14 tables above remain the ALL acceptance matrix. This batch used synthetic fixtures and local builds. No business data, user workspaces, installer execution, live providers or remote writes.

**Milestones.** c9f4388 added the 40,000-entry reference benchmark. 9fed357 established spending parity and monthly rollover tests. 0938d79 reduced spending reads on Activity, individual runs and other owner windows. 7e31f18 added scoped search projections and deferred evidence reads. d05909d packaged the candidate and documented its upgrade and native checks.

**Upgrade and design.** Follow [the upgrade instructions](../guide.md#upgrade-an-existing-desk-to-0116) before opening existing data. Back up with the old CLI, quit all clients of the directory, retain a copy while closed, upgrade all binaries together and check `doctor` for schema 9 and healthy storage. Roll back with a pre-upgrade copy. No new dependencies, backup fields or IPC changes.

[ADR 11](../architecture.md#adr-11--ledger-and-search-reads) records the ledger indexes and search cache boundaries. Owner projections use the same UTC month as the generation token. Every open liability counts, even from an older month. Only that month's settled amounts affect current spend. The detail also reads configured limits or one historical record establishing an agent's inherited limits. A primary-key match prevents overlap from counting twice. SQL only selects the records. Rust computes exact totals. In a storage regression with 4,098 entries, Activity read two, and a historical-only agent's detail read three. An actual backup retained all 4,098 entries. Full commands, writes and backups continue to read the complete ledger.

Filtered Activity reads runs as search input. Global search reads the searchable collections and skill metadata. A filtered page fetches only the relevant attempts and transmissions, checking the generation in the evidence transaction and again before returning. Tests cover cold and complete replies, historical versus absent agents, wide totals exceeding u64, old holds, breaches, settlement and month changes without a write. Additional tests cover two-part responses with two large drafts and a matching skill, order of linked evidence, Unicode folding, credential masking, deleted notes, mismatched continuation keys and cache scope. All 15 engine window integration tests passed.

**Large-ledger comparison.** Intel Core i7-12700K, 32 GiB, Windows release CLI. The synthetic archive contained 10,000 runs, 11,003 attempts, 9,999 transmissions, 10,000 handoffs and 40,000 ledger entries from 32,291,552 source JSON bytes. Each view used one discarded warmup per executable and six alternating measurements per version. Each request started a fresh process with warm OS file caches, no resident broker and no existing engine projection. This final comparison ran after the builds and desktop workloads had exited. The figures include process startup and reply serialization. They exclude migration and WebView rendering.

| Median elapsed | 0.1.9 | 0.1.10 | Reduction |
| --- | ---: | ---: | ---: |
| Activity page 1 | 331.3 ms | 79.7 ms | 76% |
| Activity page 200 | 315.7 ms | 71.5 ms | 77% |
| Pending run, configured role | 317.3 ms | 64.7 ms | 80% |
| Run with historical-only role | 322.0 ms | 62.4 ms | 81% |
| Run without a spending role | 317.8 ms | 59.7 ms | 81% |
| Today | 319.7 ms | 77.4 ms | 76% |
| Filtered Activity | 1065.7 ms | 482.2 ms | 55% |
| Global search | 1053.3 ms | 643.9 ms | 39% |

All fields matched across the eight views. The workspace revision was unchanged after migration and the reads. The first health check including migration took 522.6 ms and the second 387.5 ms. Timings varied under parallel compilation. These comparisons apply to the stated archive with predominantly historical charges. The older 10,003-task and dashboard checks, both Activity archive comparisons, the post-benchmark edit and incremental persistence checks passed. The single edited task changed one record, retained an 851-byte header and wrote 37,112 WAL bytes.

**Native Windows checks.** A synthetic schema 8 archive was created in an isolated temporary Unicode data directory with spaces. The standalone release desktop migrated it to schema 9. The CLI confirmed it was using the same broker PID. On this launch during the verification build the window title was observed after 1,218 ms, the broker after 2,116 ms and a CLI overview after 2,425 ms. These are separate from WebView readiness.

- Activity displayed 1–50 of 10,000 and the second attempt for T-1000. Page 200 started at T-0050 and ended at T-0001. The pending R-00003 had a failed attempt and a successful one, the bound brief skill, transmission and original decision fingerprint. All transmissions were local fixture data.
- The broker reported 11 known and 10 held minor units with one unknown charge. The CPO had 11 known and 7 held. The SEO agent with historical entries alone inherited an effective remaining limit of 479. The email agent without ledger history or a configured limit had no role entry.
- During review the CLI changed the text to include Straße and changed the destination. The open panel kept the previous fingerprint. An old-fingerprint decision returned `refresh_required` without changing the pending decision or revision. Filtering Activity for STRASSE found the amended draft. Reopening showed the new text, destination and fingerprint while both attempts and the skill remained present.
- Global search for archiveprobe returned the historical handoff and matching run with attempt 2. Through the same broker, filtered Activity contained only that run with one matching attempt. Exact detail included both attempts. Polling Today and repeating the filter preserved the version and counts. In-app Quit exited the test host.
- The three-round desktop workload produced 23 drafts from 24 jobs with one cancellation and 120 events in 46.653 seconds with concurrent test and log reads. Observed the window title after 1,567 ms and the broker after 1,904 ms. Close hid the window. A second launch restored the same PID and window and did not open a second data directory. Review counts advanced from 1 to 7, 14 and 23. Cancellation took 173 ms. Across 140 log samples and 24 distinct counts the longest read took 563 ms. Peak sampled host private memory was 13,488,128 bytes excluding WebView processes. Open data files grew from 270,336 to 4,767,656 bytes. In-app Quit exited the test host.

**Release checks.** Full verification exited 0 with 181 Rust tests and 164 frontend tests across 22 files. Windows shortcut collision and session credential enrollment passed separately. Formatting, frozen dependencies, Clippy, generated bindings, TypeScript, lint, production build, DST checks, 22 CLI checks, restricted WebAssembly and native runtimes, forced exit and cleanup passed. The release CLI independently waited for the worker lease to expire without replay. The 0.1.9 to 0.1.10 CLI upgrade preserved a pending review and its receipt. Artifact inspection and validation of the 416-component source and four-component release inventories passed. Source review passed 19 fixtures and 270 index entries. All seven machine-name substring matches were confined to the approved repository URL.

| Unsigned local artifact under target/release | SHA-256 |
| --- | --- |
| agentdesk-desktop.exe | `56209FF9D70058DF48E73076E3306B81FE1A120B376E0055AC921530AD7B2EF7` |
| bundle/nsis/Agent Desk_0.1.10_x64-setup.exe | `7343918F5A93B6F946B796363FE0B511ACFBDBD32D06AFC8D1D6F3EB2276434A` |
| Desktop inside the installer | `00B053499A2D1EC1930195B94D6E69E06E115FAFC219719F1EABE078C04E64B9` |
| agentdesk.exe | `3722415C0B5B774A4775DB08D2DFA21B0660ED0CC4205DFBDA413E84CE50B68C` |
| agentdesk-team-server.exe | `1AF6A7FB7D93E8C400A1F0E872E37FE753E8291B7A0EB04CDA38B70781C6FC2D` |

**Reproduce on Windows.** Preserve trusted baselines in ignored target/baseline-0.1.3, target/baseline-0.1.6, target/baseline-0.1.7, target/baseline-0.1.8 and target/baseline-0.1.9 directories. See [the large ledger trial](../desktop.md#activity-with-a-large-spending-ledger). Quit the production desktop before the temporary workload and use Quit afterward.

~~~powershell
pwsh -NoProfile -File scripts/verify.ps1
pwsh -NoProfile -File scripts/package.ps1
pwsh -NoProfile -File scripts/release-test.ps1 -Inspect
pwsh -NoProfile -File scripts/release-test.ps1 -RehearseCli -BaselineRoot target/baseline-0.1.9
python -B -u scripts/large_ledger.py
python -B -u scripts/activity.py
python -B -u scripts/activity.py --retry-heavy
python -B -u scripts/history.py
python -B -u scripts/cold.py
python -B -u scripts/incremental.py
pwsh -NoProfile -File scripts/restricted.ps1 -Native -ForceExit -WaitForLease -Cli .\target\release\agentdesk.exe
pwsh -NoProfile -File scripts/workload.ps1 -Desktop -Cli .\target\release\agentdesk.exe -Rounds 3
~~~

**Historical follow-up.** Keep the Windows Sandbox installer lifecycle deferred per owner instruction. For further local performance work, measure Inbox hydration with long acknowledged handoff histories, then narrow reads while preserving the ordered pending decisions, archived handoffs and selected evidence. Global search still reads all searchable values on its first use. Current charges and record validation still scale with workspace data. The P0–P10 and AD tables list remaining acceptance work. Full translation, tray-menu Quit, physical display scaling and shortcut focus, Windows forced colors, screen readers, separate logins, sign-in, sleep, reboot and power interruption remain open. Live provider and remote team, Git and MCP operations and business pilot outcomes require appropriate environments and authorization. Keep external access disabled by default. Apache-2.0 is proposed. Redistribution review, licensing, security contact, signing and site deployment remain owner decisions. The previously reported GitHub Actions account limit was not changed or retested.

## Inbox archive release

2026-12-16 · Windows x64 · 0.1.11 · schema 9 · local main. Verified with synthetic offline workspaces. No migration from 0.1.10. No new dependencies, installations, live dispatch or publication. Follow [the backup and upgrade steps](../guide.md#upgrade-an-existing-desk-to-0116) and use matching versions of the desktop and CLI.

**Milestones.** 43b1b0b added a versioned archive comparison. 28bf228 combined deadline-ordered decisions with a paged handoff list. bde62a6 added coverage for cold and complete snapshots, manual work, failures, pending posts, human gates, attachments to reviews and stale generations. 95116b7 added the message window and narrowed the complete Inbox read. 15fc7e3 packaged the release and documented the new path.

**Boundaries.** [ADR 12](../architecture.md#adr-12--inbox-decisions-and-handoffs) describes the two reads. The overview establishes the decisions, badge and generation. A normalized unfiltered `view=handoffs` request reads at most 50 message bodies using unread positions and validated counts. Arbitrary message offsets accommodate decisions on the same page. A cold filter indexes only messages. Legacy `view=inbox` retains all matching messages in stored order, current actionable runs, board decisions and linked attempts and transmissions. Opening a run reads the exact record and its full supporting evidence. Inline workspaces still use full projections.

**Measurement.** Intel Core i7-12700K, 32 GiB. One paused archive with 10,000 messages including 9,997 acknowledged, 10,000 runs, 11,003 attempts, 9,999 transmissions and 40,000 charges from 32,291,552 source JSON bytes. The final run followed desktop shutdown and completed builds. Six alternating process-cold CLI measurements per version after warmup, with warm OS file caches. These include startup and serialization. They exclude overview retrieval, WebView rendering and migration. The old desktop read the complete Inbox before pagination. The new one reuses decisions already loaded for Today.

| Median read | 0.1.10 Inbox | 0.1.11 handoffs | Reduction |
| --- | ---: | ---: | ---: |
| First 50 messages | 565.8 ms | 45.5 ms | 92% |
| Last 50 messages | 562.0 ms | 45.5 ms | 92% |
| Archive filter | 644.1 ms | 179.4 ms | 72% |

Checked all 200 message pages, a partial tail and excessive offsets, without loss or duplication. The complete Inbox, overview, four run details, Activity and search probes matched 0.1.10. Both data revisions stayed unchanged. Earlier large-ledger, dashboard, work, incremental write and Activity checks passed, including retry-heavy Activity and authorized edit parity.

**Native Windows.** The standalone release desktop opened an isolated Unicode path. The window appeared after 467 ms, the broker answered after 871 ms and the first CLI overview finished after 899 ms. These are observations from one launch.

- Alt+3 opened Inbox with three decisions, three unread messages and a badge of six. The ordering was T-0003, T-0005 and manual T-0004, then handoffs 1, 5002, 10000 and acknowledged 2. Page two began at handoff 46 and ended at 95. Page 201 of the 10,003 combined rows contained acknowledged handoffs 9997–9999. The archive filter found 6789. Clearing it restored page one.
- The CLI acknowledged message 1 with R-00003 open. The badge dropped to five. The fingerprint, both attempts, transmission, skill binding and spending matched before and after. The desktop acknowledged 5002 and showed a badge of four with the same three decisions. Reopening the pending review showed the failed and successful attempts, original fingerprint and bound brief skill.
- A CLI edit changed the expiry, destination, text and fingerprint. The open editor stayed pinned. The desktop refused the old approval with a safe error reference. The list reordered T-0005 before T-0003. Reopening the latter showed the new Unicode text and fingerprint, both attempts and the pending decision. Quit exited the test host.
- A second desktop trial ran 24 offline jobs in 45.093 s with 23 drafts, one cancellation in 34 ms and 120 events. The window appeared after 276 ms and the broker answered after 816 ms. Close hid the window while the queue drained. A second launch restored the same PID and window and created no second data root. Inbox grew from 1 to 5, 16 and 23 with no handoffs. Across 210 log reads and 25 distinct counts the longest read was 43 ms. Peak sampled host private memory was 13,369,344 bytes excluding WebView processes. In-app Quit exited the host.

**Release verification.** Full verification exited 0 with 185 Rust tests and 168 frontend tests across 22 files. Two opt-in tests passed separately for Windows shortcut collision and session credential enrollment over pinned TLS. Frozen dependencies, formatting, Clippy, generated contracts, TypeScript, lint, production build, calendar, CLI smoke and 22 reply checks passed. An isolated release CLI Solo demo yielded one pending review and passed pause and resume. Restricted WebAssembly and native fixtures passed. A forced worker exit recovered the stage and AppContainer profile, then waited for live lease expiry and confirmed no replay. The 0.1.10 to 0.1.11 CLI rehearsal preserved the pending decision and stable receipt. Offline installer guards and artifact inspection passed. Validated both CycloneDX reports with 416 source components and four release artifacts. Source review passed 19 fixtures and 272 index entries. All seven machine-name substring matches were in the approved repository URL.

| Unsigned local artifact under target/release | SHA-256 |
| --- | --- |
| agentdesk-desktop.exe | `20500059D82615A28F099251D5C9776E131C4B2316F72B01FF18983C6FACA749` |
| bundle/nsis/Agent Desk_0.1.11_x64-setup.exe | `F93FF6824DA0DA1DADDE41D466B8D00875A14C9012C1759AA772796908B1D4F8` |
| agentdesk.exe | `F29865AB822C4F728CB12DC57653EC0F4E42046706A3ACC2F939CFD9AB19D7F3` |
| agentdesk-team-server.exe | `851FCCE94FF4F0823CD768337388896A3712321BCAFD64EEC6A9B93A62A84D69` |
| Desktop inside the installer | `993F0196DF9764922662C5FFB167C129991D6BC0CE12A431DA1B8E64F330D3BF` |

**Reproduction.** Preserve trusted baselines in ignored target directories. See [the Inbox comparison and isolated native trial](../desktop.md#inbox-with-a-long-handoff-history). The 0.1.10 comparison needs its release CLI. The upgrade rehearsal uses the full baseline. Quit the production desktop before launching an isolated workload and use Quit afterward.

~~~powershell
pwsh -NoProfile -File scripts/verify.ps1
pwsh -NoProfile -File scripts/package.ps1
pwsh -NoProfile -File scripts/release-test.ps1 -SelfTest
pwsh -NoProfile -File scripts/release-test.ps1 -Inspect
pwsh -NoProfile -File scripts/release-test.ps1 -RehearseCli -BaselineRoot target/baseline-0.1.10
python -B -u scripts/inbox.py
pwsh -NoProfile -File scripts/restricted.ps1 -Native -ForceExit -WaitForLease -Cli .\target\release\agentdesk.exe
pwsh -NoProfile -File scripts/workload.ps1 -Desktop -Cli .\target\release\agentdesk.exe -Rounds 3
~~~

**Historical follow-up.** Keep the Windows Sandbox installer lifecycle deferred as requested. The next local performance check is a mostly unread archive. Measure dashboard and badge refresh, handoff paging and first search separately. Today still loads every unread message, the handoff page visits all unread positions, the first filter reads all messages and global search indexes all searchable values. Current charges and record validation scale with workspace data. Preserve decision priority and all existing overview consumers when reducing these reads.

The P0–P10 and AD tables remain the acceptance record. Physical display scaling, forced colors, screen readers, full translation, tray-menu Quit, global shortcut focus, separate logins, sign-in, sleep, reboot and power interruption remain open. The automation session did not expose a targetable Windows tray. Business pilot outcomes, live providers, remote Git, team and MCP operations need their respective environments and authorization. Keep external access off by default. Apache-2.0 is proposed. Redistribution review, signing, security contact and website deployment remain owner decisions. The previously reported GitHub Actions account limit was not retested.

## Unread dashboard release

2026-12-16 · Windows x64 · 0.1.12 · schema 10 · local main. Only synthetic workspaces were used. No new dependencies, installations, company connections, live provider dispatch or publication.

**Upgrade.** [Back up before opening existing data](../guide.md#upgrade-an-existing-desk-to-0116). Pause dispatch, use the existing CLI for backups, quit every process using the data root, retain a copy while closed, upgrade all clients together and check `doctor` for schema 10. First open builds a compact ID and acknowledgement table from normalized messages. Roll back using the saved copy and the matching old binaries.

**Milestones.** 5bec44e added typed dashboard counts and optional alert IDs. 6b028eb added the mostly unread reference archive. 343639e tested complete and normalized reads, multipart answers and identity swaps. 4f8eb5b switched the desktop to the compact dashboard. 681c99f added schema 10 and the scoped SQLite reads. 8bd362e skipped alert membership on cold unchanged polls and continuation reads. d9e5560 added the overflow fallback. dbae57f packaged and documented the release.

[ADR 13](../architecture.md#adr-13--dashboard-unread-counts-and-alert-identities) records the data and cache boundaries. Dashboard reads retain every decision and status indicator plus the first unread handoff. The badge counts unread messages, pending or manual runs, pending posts and active workflows with ready gates. A failure by itself adds nothing. Alert comparisons receive the exact unread IDs on a changed generation. An oversized ID list falls back to a fresh multipart overview. The complete overview and Inbox views remain available. The normalized page query uses the covering message_order index, confirmed by SQLite query plan. Foreign-key checks passed after backfill.

**Measurement.** Intel Core i7-12700K, 32 GiB. The paused synthetic workspace had 9,997 unread handoffs out of 10,000, 10,000 runs, 11,003 attempts, 9,999 transmissions and 40,000 charges from 32,301,546 source bytes. The final comparison ran after compilation, other benchmarks and desktop shutdown. Six alternating process-cold CLI samples per executable after warmup, with warm OS file caches. Startup and serialization are included. Migration, a resident broker and WebView rendering are excluded. The old dashboard and alert reference was the complete overview. Known polls used the same revision in a new process.

| Median read | 0.1.11 | 0.1.12 |
| --- | ---: | ---: |
| Today | 190.2 ms | 51.2 ms |
| Unchanged Today | 128.4 ms | 53.5 ms |
| Today with alert IDs | 187.8 ms | 62.7 ms |
| Unchanged alert poll | 138.0 ms | 58.1 ms |
| First 50 handoffs | 67.6 ms | 49.0 ms |
| Last 50 handoffs | 67.7 ms | 49.8 ms |
| Handoff filter | 183.7 ms | 177.7 ms |
| Global search | 398.2 ms | 406.4 ms |

Today improved by 73% and unfiltered handoff pages by 26–28%. The global search median increased by 2% in this run. No global search speedup is claimed. On the native seed, compact UTF-8 JSON sizes were 6,638,771 bytes for overview, 12,524 for dashboard and 112,516 for dashboard_alerts. The health check including migration took 215.9 ms and the second check took 186.8 ms. Read-only comparisons preserved revisions. The acknowledgement advanced the revision exactly once. All 200 message pages, decision offsets, excessive offsets, filters, full overview and Inbox, pending review and evidence matched the reference. The earlier mostly acknowledged archive, ledger, work, dashboard, incremental write, Activity and retry-heavy Activity comparisons passed again.

**Native desktop.** The standalone release opened a disposable schema 9 data root under a Unicode path. Observed the window at 824 ms, broker at 1,497 ms and first CLI dashboard at 1,562 ms during concurrent checks. These are single launch observations.

- Today displayed a five-digit badge of 10,000 with three decisions, 9,997 unread messages, one failure and a single message body in the dashboard. The first decision was T-0003. Inbox showed T-0003, T-0005 and manual T-0004 before handoffs 2–48. Page two ran from 49 through 98. Page 201 of 10,003 combined rows contained acknowledged handoffs 1, 5002 and 10000.
- While page 201 was open the CLI acknowledged handoff 2. The desktop stayed on that page with 2, 5002 and 10000 and a badge of 9,999. The dashboard preview advanced to 3. R-00003, its attempts, transmission, skill and spending were unchanged. The Inbox filter found unread handoff 6789. Desktop acknowledgement kept it in the filtered result and reduced the badge to 9,998. Clearing the filter restored all three decisions and the same total. The first review still showed both attempts, the brief skill and the original fingerprint.
- After those parity checks the CLI requested changes on both synthetic drafts. The badge moved through 9,997 and 9,996. The manual decision took priority in Today. Cancelling that simulated manual run left zero decisions and a badge of 9,995. Today showed handoff 3. Acknowledging it advanced the preview to 4 and the badge to 9,994. The failure remained visible. A broker alert read returned 9,994 IDs and the unchanged poll returned no IDs or bodies. OS notification delivery was not enabled.
- The separate 24-job desktop trial produced 23 drafts, one cancellation and 120 events in 45.086 s. Window observed at 279 ms and broker at 829 ms. The dashboard review count and Inbox badge matched at 2, 8, 16 and 23 with zero messages. Close hid the window while dispatch continued. A second launch restored the same PID and window without creating another data directory. Across 209 log samples and 26 distinct counts the longest read took 41 ms. Peak sampled host private memory was 13,279,232 bytes excluding WebView processes. In-app Quit exited both test hosts.

**Release verification.** The full verification script passed. 189 Rust tests and 174 frontend tests across 22 files passed. Windows shortcut collision and session credential enrollment passed separately. Formatting, frozen dependencies, Clippy, generated contracts, TypeScript, lint, production build, calendar, CLI smoke and 22 reply checks passed. Alert opt-in, same-count replacement and overflow recovery used simulated IPC. The isolated release Solo demo produced one review and passed pause and resume. Restricted WebAssembly, native execution and forced exit passed. The release CLI verified stage and profile recovery, live lease expiry and no replay. The 0.1.11 to 0.1.12 CLI rehearsal preserved a pending decision and stable receipt. Offline installer guards and inspection passed. Both CycloneDX reports validated with 416 source components and four release artifacts. Source review passed 19 fixtures and 274 entries. All seven machine-name substring matches were in the approved repository URL.

| Unsigned local artifact under target/release | SHA-256 |
| --- | --- |
| agentdesk-desktop.exe | `3427B5CE07ACABACA9EFA6B785D896E56DC76F47BCE45BA983950815ED77C989` |
| bundle/nsis/Agent Desk_0.1.12_x64-setup.exe | `47E500483731BA2BBAD1D8A868A91C369CEC8CC3E96FCADFB899880EBCBBB8E2` |
| agentdesk.exe | `49CFC9D362C22148FDB5847567CC91AF53ACDDAF66629D9875A1421FF4BF8D17` |
| agentdesk-team-server.exe | `D6A35AD20FE1241FECF1EEB49A05D0347CA4401C2F2BD4C41B857A90B5876AE7` |
| Desktop inside the installer | `00853AEDBE03ECB06CFF7465265CAB74FCFA2AB486B134BA17C570166214AEAF` |

**Reproduction.** Preserve trusted baselines in ignored target directories. See [the unread comparison and isolated native trial](../desktop.md#mostly-unread-handoffs). The comparison needs the 0.1.11 CLI. The upgrade rehearsal uses the full baseline. Quit any running production desktop before the temporary workload and use Quit afterward.

~~~powershell
pwsh -NoProfile -File scripts/verify.ps1
pwsh -NoProfile -File scripts/package.ps1
pwsh -NoProfile -File scripts/release-test.ps1 -SelfTest
pwsh -NoProfile -File scripts/release-test.ps1 -Inspect
pwsh -NoProfile -File scripts/release-test.ps1 -RehearseCli -BaselineRoot target/baseline-0.1.11
python -B -u scripts/unread.py
python -B -u scripts/inbox.py
pwsh -NoProfile -File scripts/restricted.ps1 -Native -ForceExit -WaitForLease -Cli .\target\release\agentdesk.exe
pwsh -NoProfile -File scripts/workload.ps1 -Desktop -Cli .\target\release\agentdesk.exe -Rounds 3
~~~

**Historical follow-up.** Keep the Windows Sandbox installer lifecycle deferred per owner instruction. For further local performance work, measure first workspace search and repeated queries after acknowledgements. A cold global search still indexes all searchable values. Preserve Unicode substring matching, redaction, ordering and selected evidence. Summary validation and deep offsets still scan compact entries. Current spending and opted-in alert membership still scale with active records.

See the P0–P10 and AD tables for remaining acceptance work. Full translation, OS notification delivery, physical scaling, forced colors, screen readers, tray-menu Quit, global shortcut focus, separate logins, sign-in, sleep, reboot and power interruption remain open. No targetable Windows tray was exposed in this automation session. Provider and remote team, Git and MCP operations and business pilot outcomes need their environments and authorization. Keep external access off by default. Apache-2.0 is proposed. Redistribution review, signing, security contact and website deployment remain owner decisions. The previously reported GitHub Actions account limit was not retested.

## Global search release

2026-12-16 · Windows x64 · 0.1.13 · schema 10 · local main. Only synthetic offline data was used. No new dependencies, migrations from 0.1.12, company connections, live provider dispatch, installation or publication. Follow [the backup and upgrade steps](../guide.md#upgrade-an-existing-desk-to-0116) and keep all processes on the same release.

**Milestones.** 2c0337f added cold, complete and cached parity checks. 90a81fc paired the single-message owner write with its cached projection update. f10c8a2 added an isolated process and broker benchmark. 207d8e5 kept high-volume search rows typed. d63d3b6 removed the batch grouping tree, skipped repeated trigram lookups and limited rank updates for a single acknowledgement. f9e6945 packaged the release and updated the docs.

[ADR 14](../architecture.md#adr-14--search-after-message-acknowledgement) records the storage and projection decisions. Owner masking precedes indexing. The scoped search retains typed tasks, runs and messages, keeps the exact serialized row costs and builds JSON maps on demand for matched history. The search batch query uses the primary key without a temporary grouping tree. Only selected runs fetch current attempts and transmissions, still under revision checks. No persistent copy of search text is introduced.

Eligible owner acknowledgements reuse the domain action, version check, audit and message-summary trigger. Inline workspaces, workflows and unfinished attempts keep the general path. A repeated acknowledgement advances the audit without dirtying the unchanged message. The broker reads changed task and message positions by revision. Display ranks are separate from postings, allowing acknowledgement changes to preserve unrelated text and the active search index. General writes invalidate this shortcut. Existing readers keep their old revision, and stale tokens are rejected.

**Benchmark.** Windows release CLIs, Intel Core i7-12700K, 32 GiB. The synthetic 32,301,857-byte workspace included 10,000 runs, 10,000 messages with 9,997 unread, 40,000 charges, Unicode text, a masked note and a deleted note. The final run followed compilation, other benchmarks and desktop shutdown. Six alternating samples per version after warmup. Cold samples started fresh CLI processes with warm OS file caches. Resident samples used two distinct, PID-checked Windows worker brokers over independent paused copies, with a fresh CLI client for each request. Timings include client launch and serialization. They exclude WebView rendering.

| Median request | 0.1.12 | 0.1.13 |
| --- | ---: | ---: |
| Cold global search for archiveprobe | 409.1 ms | 314.7 ms |
| Cold global search for STRASSE | 405.7 ms | 313.2 ms |
| Acknowledge one message with resident broker | 657.0 ms | 30.4 ms |
| First search immediately after acknowledgement | 371.3 ms | 33.7 ms |
| Repeat without another write | 29.9 ms | 31.5 ms |

Both cold queries improved by about 23%. The acknowledgement improved by 95% and the first search after it by 91%. An unchanged repeat increased by 1.6 ms in this sample. The benchmark checked complete replies, acknowledgement flags, first and last pages of a 9,999-hit result, Unicode folding, punctuation, redaction, linked evidence and workspace revisions through seven acknowledgement cycles per worker and a cold restart. Both workers stopped cleanly.

**Native Windows.** The standalone release desktop opened a disposable Unicode path. The window appeared at 508 ms, the broker responded at 976 ms and the first CLI dashboard finished at 1,018 ms in one launch during other checks.

- Ctrl+K and `archiveprobe` showed handoff 6789 and the matching Activity result for T-0789 at attempt 2. Acknowledging the hit reduced the badge from 10,000 to 9,999 and preserved both hits and the query. The run drawer showed R-06789, its failed and successful attempts, supervised draft, rejected decision and brief skill. A broker digest covering the selected run, matching attempt and transmission, both detail attempts, skill binding and spending was identical before and after the acknowledgement.
- `STRASSE`, `λος` and `điện` each found the acknowledged message. The redaction label found only the masked note. Its underlying synthetic marker and a deleted note's unique marker each returned no results. Both forms of sigma and literal percent and underscore were also checked by the CLI.
- With `M-0` active, acknowledging handoff 2 through the CLI advanced the visible page from 2–51 to 3–52. The badge fell to 9,998. There were still 9,999 hits and the acknowledged tail was 1, 2, 5002, 6789. The review digest still matched. In-app Quit exited the test host.
- A separate 24-job desktop trial produced 23 drafts, one cancellation and 120 events in 45.294 s. The window appeared at 642 ms and broker at 917 ms. A search for `pending` stayed active while dispatch continued. Close hid the window and a second launch restored the same PID and window with no second data root. At completion there were 23 pending run buttons and an Inbox badge of 23. Across 209 log reads and 25 distinct counts the longest read took 51 ms. Peak sampled host private memory was 14,688,256 bytes excluding WebView processes. Quit exited the trial.

**Verification.** Full verification exited 0 with 196 Rust tests and 174 frontend tests across 22 files. Two opt-in Windows tests passed separately for transient shortcut collision and session credential enrollment. The focused tests covered audit rollback, inactive and active settlement paths, cross-workspace isolation, interleaved task appends, changed boolean hits, long fields, concurrent readers and multipart evidence. The earlier unread, Inbox, ledger, work, dashboard, incremental write, Activity and retry-heavy Activity comparisons passed. Frozen dependencies, formatting, Clippy, generated contracts, TypeScript, lint, production build, CLI smoke and 22 reply checks passed. The isolated release Solo demo yielded one pending review and passed pause and resume. Restricted WebAssembly, native execution and forced worker exit passed. Release lease expiry, staging and profile cleanup and no replay passed. The 0.1.12 to 0.1.13 CLI rehearsal preserved the pending decision and stable receipt. Offline installer guards and inspection passed. Both CycloneDX reports validated with 416 source components and four release artifacts. Source review passed 19 fixtures and 277 entries. All seven machine-name substring matches were in the approved repository URL.

| Unsigned local artifact under target/release | SHA-256 |
| --- | --- |
| agentdesk-desktop.exe | `8DB10A2E4037A0D152304465AA40B0C32B3F7499802DEFE39FEBEF3B31809CB3` |
| bundle/nsis/Agent Desk_0.1.13_x64-setup.exe | `C5A9A57B28E395AB5F6425656A67ADC9877743E67038B3F47A70383EF16F903A` |
| agentdesk.exe | `263A6A9B497AC08912913A566D022C46A9C7A9CDECA681254A437A0500BFB5FE` |
| agentdesk-team-server.exe | `DD5D9572F71DBF8BDE43F2737863B2C0B1858815DE51069BAE93EC2848E8D000` |
| Desktop inside the installer | `4F7C91CD74333C8620C2CE6599990D0543A382FFFE323262FB4FA6586C449129` |

**Reproduction.** Preserve trusted baselines in ignored target directories. See [the search comparison and isolated native trial](../desktop.md#global-search-after-acknowledgements). The comparison needs the 0.1.12 release CLI. The upgrade rehearsal uses the full baseline. Quit any running production desktop before the temporary workload and use Quit afterward.

~~~powershell
pwsh -NoProfile -File scripts/verify.ps1
pwsh -NoProfile -File scripts/package.ps1
pwsh -NoProfile -File scripts/release-test.ps1 -SelfTest
pwsh -NoProfile -File scripts/release-test.ps1 -Inspect
pwsh -NoProfile -File scripts/release-test.ps1 -RehearseCli -BaselineRoot target/baseline-0.1.12
python -B -u scripts/search.py
pwsh -NoProfile -File scripts/restricted.ps1 -Native -ForceExit -WaitForLease -Cli .\target\release\agentdesk.exe
pwsh -NoProfile -File scripts/workload.ps1 -Desktop -Cli .\target\release\agentdesk.exe -Rounds 3
~~~

**Follow-up at 0.1.13.** The next local performance check was repeated global search following new handoffs, including a task owner change and appended message in the same revision. Appends still use the aggregate path. Cold queries still read every primary record in scope. Compare fresh and cached results for ownership, eligibility, order, masked text, review evidence and stale generations. Do not retain a search index across visibility boundaries.

The P0–P10 and AD tables remain the acceptance record. Full translation, OS notification delivery, physical scaling, forced colors, screen readers, tray-menu Quit, global shortcut focus, separate logins, sign-in, sleep, reboot and power interruption remain open. Provider and remote team, Git and MCP operations and business pilot outcomes need their environments and authorization. Keep external access off by default. Apache-2.0 is proposed. Redistribution review, signing, security contact and website deployment remain owner decisions. The previously reported GitHub Actions account limit was not retested.

## Handoff search release

2026-12-16 · Windows x64 · 0.1.14 · SQLite schema 11 · local main. Verified offline on synthetic data. No new dependencies, wire changes, live provider dispatch, installation or publication.

**Upgrade.** [Back up before opening existing data](../guide.md#upgrade-an-existing-desk-to-0116). Pause dispatch, use the old CLI for backups, quit all clients of that data directory and retain a copy while closed. Upgrade all binaries together and check `doctor` for schema 11. First open builds a partial index over normalized messages by workspace, task and position. Use the saved copy with the old binaries for rollback.

**Milestones.** 232ff86 added a two-broker benchmark and passed the old-version control. db1ffbc captured search parity across ownership changes and message appends. 062ef66 implemented the transaction and cached projections. a5be01e packaged the release and updated upgrade and benchmark documentation. See [ADR 15](../architecture.md#adr-15--incremental-ownership-transfers-and-message-appends).

An eligible owner handoff reads the target task, recipient, bounded handoff history and message tail. Domain checks retain the limit of 12 per task including acknowledged messages. A version check protects the task, new message, counts and audit in one transaction. Inline workspaces, workflows, unfinished attempts and incompatible bindings retain the aggregate path. A separate inspection confirmed use of `messages_by_task`, revision 2 across migration, only task position 1000 and message position 10000 changed at revision 3, one audit entry, 9,998 unread messages and a clean foreign key check.

An eligible cached global search or complete snapshot applies changed messages and contiguous appends before inserting new tasks. It refreshes membership, links and ordering while reusing unchanged search postings. Acknowledgements can arrive before the first read of a new message. Tests covered this case, the first message in an empty collection, multiple transfers and task appends, inactive recipients, final-slot contention, audit rollback, same-owner handoffs, stale tokens, reader isolation, Unicode, redaction and review evidence.

**Benchmark.** Windows release CLIs, Intel Core i7-12700K, 32 GiB. The 32,303,955-byte synthetic workspace contained 1,007 tasks, 10,000 messages with 9,997 unread, 10,000 runs and 40,000 charges. Two resident Windows brokers with distinct verified PIDs served separate paused copies. Six measured samples per version after one warmup, alternating order. Timings include fresh CLI client startup and response delivery. They exclude broker startup, migration and WebView rendering. Other benchmarks, builds and the large desktop trial had stopped.

| Median request | 0.1.13 | 0.1.14 |
| --- | ---: | ---: |
| Handoff changing task ownership and appending a message | 660.1 ms | 28.3 ms |
| First global search after that handoff | 284.4 ms | 32.0 ms |
| Immediate repeat without another write | 32.7 ms | 33.4 ms |

The handoff took 96% less time and the next search took 89% less. An unchanged repeat took 0.7 ms longer in this sample. The comparison checked complete replies, including the previous owner's results, mapping validated new UUIDs by task across independent runs. Message order, reverse acknowledgements, Unicode, masked and deleted notes, selected review evidence, revisions, worker shutdown and cold search parity passed.

**Native Windows.** The standalone release desktop opened a paused schema 10 workspace under a temporary Unicode path. In one launch during other checks the window appeared at 547 ms, the broker responded at 1,380 ms and the first CLI dashboard finished at 1,566 ms.

- Ctrl+K and `relay-to` initially showed only the recipient. A CLI transfer of `route-01` from `relay-from` to `relay-to` advanced revision 2 to 3. The open query refreshed to the recipient, claimed task and unread handoff together. The badge rose from 10,000 to 10,001. The previous owner had six matches left from seven. The repeat matched exactly. R-00003 retained both attempts, brief skill and pending decision apart from the generation token.
- Desktop acknowledgement returned the badge to 10,000 at revision 4. Opening the task from search and handing it back to `relay-from` at revision 5 removed the task from the previous recipient's hits and retained the acknowledged message. Searching for `route-01` showed the task with its current owner and both messages, unread first. The badge rose to 10,001. Broker checks included `HÀ NỘI`, `RÜCKGABE STRASSE`, redaction and deletion probes and all 9,998 unread message IDs.
- Another CLI handoff to the current owner advanced to revision 6 and raised the badge to 10,002. After Quit and cold restart `route-01` matched the task and three messages. Storage had 9,999 unread of 10,003 messages. The task stayed at revision 5. Message positions 10000–10002 had revisions 4, 5 and 6. The audit showed handoff, acknowledgement and two handoffs in sequence. Foreign key checks passed.
- A separate 24-job desktop trial produced 23 drafts, one cancellation in 35 ms and 120 events in 45.470 s. The window appeared at 602 ms and broker at 1,052 ms. Across 213 log reads and 25 distinct counts the longest read took 31 ms. Peak sampled host private memory was 13,910,016 bytes excluding WebView processes. Searching for `pending` showed 23 run buttons and an Inbox badge of 23. Close hid the window. A second launch restored the original PID, window, search and counts without creating another data root. In-app Quit exited the test host.

**Verification.** Full verification passed with 206 Rust tests and 174 frontend tests in 22 files. Two opt-in Windows checks passed separately for shortcut collision and session credential enrollment over pinned TLS. Frozen dependencies, formatting, strict Clippy, generated contracts, TypeScript, lint, production build, smoke, 22 CLI checks and the isolated Solo demo with one pending review and pause and resume passed. The headless workload produced seven drafts, one cancellation and 40 events. Earlier global search, unread, Inbox, ledger, work, dashboard, incremental write, Activity and retry-heavy comparisons passed. Restricted WebAssembly and native execution, forced exit, lease expiry, cleanup and no replay passed. The 0.1.13 to 0.1.14 CLI rehearsal preserved the pending decision and stable receipt. Offline installer guards and inspection passed. Both CycloneDX reports validated with 416 source components and four release artifacts. Source review passed 19 fixtures and 281 entries. All seven machine-name substring matches were in the approved repository URL.

| Unsigned local artifact under target/release | SHA-256 |
| --- | --- |
| agentdesk-desktop.exe | `0407E0B11098F8DC2796D1E7B3C3B6CDCE7469745736BE420685DBCACE8B172D` |
| bundle/nsis/Agent Desk_0.1.14_x64-setup.exe | `C476EF93E9DA70B6B3BB2C9504A818C524C7CE9FDB27FAE6918DB506099CFC31` |
| agentdesk.exe | `323D622863846C2EBC189012C6E18ADCC9B46D5F2123B7AAAD250F5177E3AB62` |
| agentdesk-team-server.exe | `7E2A6EFA1855289CDF0690B0F36C24F62877353E46E2C5BD5FAA2B3CF7BC734D` |
| Desktop inside the installer | `CA21199BDF1BA0006ED40533E530760EC917EE723EE1E25749E1FECA332F9483` |

**Reproduction.** Keep trusted 0.1.13 artifacts in the ignored baseline directory. The benchmark uses its CLI and the rehearsal uses the full set. See [the native trial](../desktop.md#search-after-new-handoffs). Quit production desktops before the isolated workload and use Quit afterward.

~~~powershell
pwsh -NoProfile -File scripts/verify.ps1
pwsh -NoProfile -File scripts/package.ps1
pwsh -NoProfile -File scripts/release-test.ps1 -SelfTest
pwsh -NoProfile -File scripts/release-test.ps1 -Inspect
pwsh -NoProfile -File scripts/release-test.ps1 -RehearseCli -BaselineRoot target/baseline-0.1.13
python -B -u scripts/handoff.py
pwsh -NoProfile -File scripts/restricted.ps1 -Native -ForceExit -WaitForLease -Cli .\target\release\agentdesk.exe
pwsh -NoProfile -File scripts/workload.ps1 -Desktop -Cli .\target\release\agentdesk.exe -Rounds 3
~~~

**Follow-up at 0.1.14.** The next local performance opportunity was repeated global search after new runs and review changes. General writes can still invalidate the whole index. Compare complete fresh and cached results across changes in evidence, decision state, membership and visibility. Keep sensitive content out of results and reject stale generations.

The P0–P10 and AD tables remain the acceptance record. Full translation, OS notifications, physical scaling, forced colors, screen readers, tray-menu Quit, global shortcut focus, separate logins, sign-in, sleep, reboot and power interruption remain open. Live providers, remote team, Git and MCP operations and business pilot outcomes require their environments and authorization. Keep external access off by default. Apache-2.0 is proposed. Redistribution review, signing, security contact and website deployment remain owner decisions. The previously reported GitHub Actions account limit was not retested.

## Run and review search release

2026-12-16 · Windows x64 · 0.1.15 · SQLite schema 11 · local main. Only disposable synthetic workspaces were exercised. No new dependencies, wire changes, migrations from 0.1.14, installations or publication. Follow [the backup and upgrade steps](../guide.md#upgrade-an-existing-desk-to-0116). Keep all clients on matching versions.

**Milestones.** ad0225d added four integration tests comparing fresh full, fresh scoped and resident searches. The tests passed on the 0.1.14 baseline and the candidate. add4618 added a resident two-broker benchmark and passed two 0.1.14 control trials. 84d052a implemented the incremental refresh. d0b9da7 fixed historical migration compatibility. 83fdafe packaged 0.1.15 and documented [the search design](../architecture.md#adr-16--global-search-after-run-and-review-changes) and [migration checksums](../architecture.md#adr-17--historical-migration-checksums).

**Search.** Normalized global owner search can now advance across general commits including enqueue, dispatch, retry, draft edit and human review. The SQL read checks the version, manifest and task summary, refreshes the header and scoped spending, and coalesces task, run and message changes by position. The engine compares auxiliary records after normal owner masking. A mismatch, incompatible ID or missing position discards the candidate. Complete snapshots, inline data, live readers, month changes and other visibility scopes keep their existing behavior.

The tests verified reuse of interned text through a dashboard poll, first run insertion, mixed appends to all three primary collections, retries, approvals and independent transmission changes. They covered stale review fingerprints, attempts on the correct page, newest-first order, reviewer authorization, changes and rejections, deleted notes, hidden IDs, redaction, Unicode, foreign workspace tokens and restore shrinkage. Matched attempts and transmissions come from the requested revision. Detail still includes all attempts and its historical skill binding.

**Upgrade finding.** Comparing an archived Git tree and this checkout exposed different final newlines in migrations 1 and 5. The first debug run mixed build artifacts and failed three v1 tests. An isolated rebuild passed. A separate disposable release trial confirmed that the local 0.1.14 executable rejected the Git checksums. The 0.1.15 executable opened the same database with its workspace, revision and checksums intact and refused a deliberately unknown checksum. All four combinations of the two historical endings passed. SQL changes and an unrelated newline change remained invalid. After clearing the stale engine debug artifacts all four upgrade tests passed. Use a separate Cargo target directory for comparisons across checkouts.

**Benchmark.** Windows release CLIs, Intel Core i7-12700K, 32 GiB. Separate synthetic copies of a 32,302,376-byte workspace contained 1,001 tasks, 10,000 messages, 10,000 runs and 40,000 charges. Two resident local workers with distinct verified PIDs each ran seven offline demo cycles. The first was a warmup. Six measured cycles alternated client order and covered two approvals, two rejections and two requests for changes. The script waited for the committed run outside the broker. Times include a new CLI client and complete response delivery. They exclude dispatch, writes, broker startup and WebView rendering.

| Median search request | 0.1.14 | 0.1.15 |
| --- | ---: | ---: |
| First search after a new run completed | 252.0 ms | 45.6 ms |
| Unchanged repeat after a run | 27.3 ms | 26.5 ms |
| First search after a review decision | 244.6 ms | 39.1 ms |
| Unchanged repeat after a decision | 27.0 ms | 26.5 ms |

The first search took about 82% less time after a run and 84% less after a decision. Unchanged repeats were within 1 ms of the baseline. This comparison followed compilation, full verification and other benchmark runs. A separate desktop trial remained open after completing its queue.

Both workers validated exact repeat replies, decision transitions, pending membership, historical review details and fresh reads after shutdown. The comparison matched deterministic fields across workers. Independent run IDs, fingerprints and timestamps were checked within each worker and normalized only for cross-worker comparison.

**Native Windows.** The 0.1.15 standalone desktop opened the 0.1.14 synthetic database in a temporary Unicode path. In one launch during other checks the window appeared at 548 ms, the broker responded at 942 ms and the first dashboard finished at 1,016 ms.

- The open `runprobe` search showed only a claimed task at revision 2. CLI resume and an offline demo dispatch advanced the workspace to revision 6. The same query gained a successful pending run. The Inbox badge rose from 10,000 to 10,001 with 9,997 unread handoffs.
- The desktop run drawer showed the successful attempt, draft, destination and brief skill. Request changes advanced to revision 7. The result showed changes and the badge returned to 10,000. The decision and token were the only changed fields in the complete run detail. The earlier pending runs R-09005 and R-00003 remained. The archived detail digest matched after accounting for the new generation, resume and one additional monthly run. Both sigma variants, sharp S, Vietnamese text, literal punctuation, masked and deleted probes passed via the broker.
- Quit exited that test instance. The restarted desktop showed revision 7 and both results with the same decision. Complete detail, skill binding, attempt, archived evidence and visibility checks passed again.
- A separate 24-job desktop trial produced 23 drafts, one cancellation in 47 ms and 120 events in 45.361 s. The open `pending` search and Inbox badge matched at 5, 10, 13, 22 and 23 drafts. The window appeared at 302 ms and the broker at 782 ms. Across 186 log reads and 25 distinct counts the longest read took 70 ms. Peak sampled host private memory was 14,811,136 bytes excluding WebView processes. Manual input interrupted the close-to-tray check. No restore result is claimed for this release.

**Verification.** Full verification exited 0 with 214 Rust tests and 174 frontend tests in 22 files. Two opt-in Windows checks passed separately for transient shortcut collision and session credential enrollment. Frozen dependencies, formatting, strict Clippy, binding drift, TypeScript, lint, production build, smoke, CLI reply checks and release Solo demo with one review and pause and resume passed. The earlier handoff, search, unread, Inbox, large ledger, history, cold, incremental, Activity and retry-heavy comparisons passed. Those comparisons ran alongside other work and are used for correctness only. The headless workload produced seven drafts, one cancellation and 40 events. Restricted WebAssembly, native execution, forced exit, lease expiry, staging and profile cleanup and no replay passed. CLI upgrade from 0.1.14 retained a pending decision and stable receipt. Offline installer guards and inspection passed. Both CycloneDX reports validated with 416 source components and four artifacts. Source review passed 19 fixtures and 284 entries. All seven machine-name substring matches were in the approved repository URL.

| Unsigned local artifact under target/release | SHA-256 |
| --- | --- |
| agentdesk-desktop.exe | `1FE8F936D04907DAB955525632464E080AEB80BAAAD499AA7DC7D25C7133C28A` |
| bundle/nsis/Agent Desk_0.1.15_x64-setup.exe | `32D2A991BDE2F5F743E9AEE9DE7004E9DF2CE884121D035883B6DA99A4355D7C` |
| agentdesk.exe | `78B48694E43C5BA4EB79351F2E13DB816D592B556057EB20814B537E927AEE65` |
| agentdesk-team-server.exe | `5B4B4FD5E75AA1E9D8D10CC588B54141E77D476CC5B0A18705F0DE47715E6022` |
| Desktop inside the installer | `99EE0883177FCE32CD130038FB166B95325177AB06623B62EF870C90462DAAB1` |

**Reproduction.** Keep trusted 0.1.14 artifacts in the ignored baseline directory. See [the benchmark and native trial](../desktop.md#search-after-runs-and-decisions). Quit other production desktops before the isolated workload. Use Quit afterward.

~~~powershell
pwsh -NoProfile -File scripts/verify.ps1
pwsh -NoProfile -File scripts/package.ps1
pwsh -NoProfile -File scripts/release-test.ps1 -SelfTest
pwsh -NoProfile -File scripts/release-test.ps1 -Inspect
pwsh -NoProfile -File scripts/release-test.ps1 -RehearseCli -BaselineRoot target/baseline-0.1.14
python -B -u scripts/run_search.py
pwsh -NoProfile -File scripts/restricted.ps1 -Native -ForceExit -WaitForLease -Cli .\target\release\agentdesk.exe
pwsh -NoProfile -File scripts/workload.ps1 -Desktop -Cli .\target\release\agentdesk.exe -Rounds 3
~~~

**Follow-up at 0.1.15.** The next local performance opportunity was the cost of the run and review writes themselves. They still hydrate and serialize the aggregate. Profile enqueue, completion and decision separately before changing persistence. Preserve authorization, retries, audit, budget holds, workflows, review fingerprints, visibility and search parity. General search refresh still reads auxiliary records and checks manifest counts. Changed auxiliary visibility can require a full rebuild.

The P0–P10 and AD tables remain the acceptance record. Full translation, OS notifications, physical scaling, forced colors, screen readers, tray-menu Quit, global shortcut focus, separate logins, sign-in, sleep, reboot and power interruption remain open. Live providers, remote team, Git and MCP operations and business pilot outcomes require their environments and authorization. Keep external access off by default. Apache-2.0 is proposed. Redistribution review, signing, security contact and website deployment remain owner decisions. The previously reported GitHub Actions account limit was not retested.

## Incremental run release

2026-12-16 · Windows x64 · 0.1.16 · SQLite schema 12 · local main. Only synthetic data and offline fixtures were used. No new dependencies, wire changes, installations, remote writes or publication. Follow [the backup and upgrade steps](../guide.md#upgrade-an-existing-desk-to-0116). Pause dispatch, use the old CLI for backups, quit every process using the data directory and retain a copy while closed. Upgrade all binaries together and check `doctor` for healthy schema 12. Roll back with the pre-upgrade copy and old binaries.

**Implementation and evidence.** See [ADR 18](../architecture.md#adr-18--incremental-run-lifecycle-writes). The run request, lease, completion and decision each have their own version check and audit in the same SQLite transaction as their state changes. The worker commits its lease and attempt before generating and rechecks both before accepting the result. A review uses current authority, restrictions, scheduled membership, skill binding, expiry and draft fingerprint.

- 951a30f established eight baseline tests against the aggregate path. b08d022 added four partial indexes for live runs, manager evidence, open attempts and scheduled membership. SQLite query plans confirmed all four indexes and the migration preserved the synthetic workspace. d737208 added the reproducible write comparison. Both old-version control trials passed.
- 5a93033 integrated scoped persistence. Tests covered authorized manager evidence including ties, private memory, dependency claims, stale plans, capacity, reviewer revocation, retries, expired leases, audit rollback at all four boundaries, simultaneous requests and decisions, scheduled restrictions and due-note cancellation. Direct storage checks showed archived runs, transmissions and attempts excluded from inputs. Stale and foreign writes failed. A second review after editing reused the same reviewer field.
- fc047fb masked detected credential markers in displayed activity and export labels, and blocked text or archive skill exports with recognized credentials. Detection is heuristic. The original audit, review evidence and private backups remain intact.
- 6d00ad9 fixed cancellation after a buffered response. The synthetic HTTP suite exercises four protocols, 82 local exchanges, 4,096 deltas per long response, loss, fresh recovery, usage, late tool refusal and size limits. 5d73498 verified the full 90-second deadline with continuing progress on all four loopback adapters in 90.03 seconds. None returned a draft or finished event.
- f2b13b2 improved keyboard focus, large text, contrast and reduced motion. 0da9930 added German and Vietnamese review, event, runtime, diagnostic and keyboard labels. Tests kept raw evidence and editable content intact, including a draft containing a diagnostic term. Notification checks used a test double.
- 513442c packaged release 0.1.16 and documented schema 12.

**Benchmark.** Windows release CLIs, Intel Core i7-12700K, 32 GiB. Separate copies of a synthetic workspace with 1,001 tasks, 10,000 runs, 11,003 attempts, 10,000 messages and 40,000 charges. One warmup cycle and six timed cycles per version in alternating order. Fresh CLI launches and complete replies are included. No persistent worker for these data roots. The worker step includes claim, deterministic offline generation and completion. Archive hashing, foreign key checks, search and evidence verification ran outside the timed requests.

| Median write | 0.1.15 | 0.1.16 | Reduction |
| --- | ---: | ---: | ---: |
| Enqueue | 823.2 ms | 57.9 ms | 93% |
| Worker once | 1,502.1 ms | 59.2 ms | 96% |
| Review decision | 773.8 ms | 53.0 ms | 93% |

The final comparison ran after compilation, other comparisons and desktop shutdown.

The comparison checked exact changed records and revisions, count deltas, four audit entries per cycle, replay without a new revision, leases, completion, reviewer identity, spending, newest-first results, idle restart, attempt and skill evidence. It hashed all original records and fields before and after the seven cycles. Both copies retained identical original histories and passed foreign key checks.

**Native release trial.** A paused 0.1.15 synthetic database under a temporary Unicode path opened in 0.1.16. One launch during other checks showed the window at 615 ms, broker at 1,340 ms and first dashboard at 1,419 ms. Schema 12 preserved revision 2 and 9,997 unread handoffs.

- With the desktop search on `runprobe`, resume and start from the CLI produced audit revisions 3 and 4. Worker lease and completion produced revisions 5 and 6. The open query gained a successful pending run alongside the original claimed task. The badge rose from 10,000 to 10,001. Tab brought the preview and review controls into view with visible keyboard focus.
- The draft and selected skill were inspected in the native drawer. Manual input interrupted the UI action, so the test used the local owner command to submit the synthetic change request through the CLI broker at revision 7. A stale approval returned `refresh_required` without creating another revision. Closing the pinned drawer showed the changes decision and restored the 10,000 badge. Only the decision and generation differed in complete detail. R-09005 and R-00003 stayed pending. Unicode and redaction probes passed.
- Close hid the window. A second launch restored the same PID and window with the query intact and created no second data root. In-app Quit exited the test host. Restart retained the single monthly run, decision, attempt, skill binding and archived detail. Storage had one additional run, one additional attempt, one key and one decider. The original rows and fields including all 40,000 charges retained the same digest. Integrity and foreign key checks passed.
- Verified German review counts, event labels, shortcut hint and decision details and Vietnamese event labels and monthly usage in the native dashboard. Restored English before Quit. The Windows tray menu itself was not exposed to the UI test. Native Windows contrast themes, OS scaling, screen readers and notification delivery remain unverified.

**Native dispatch across storage promotion.** A separate six-round desktop workload started with inline storage. Direct inspection showed inline storage at revision 138 and normalized storage at 156. The open `pending` search and Inbox badge matched at 11, 17, 23, 25, 32 and 47. The final database contained 48 runs and unique request keys, 47 completed attempts, 47 pending drafts, one cancellation, 240 audit entries and no unfinished attempts. Idle and task-safe flags were true. Run revisions spanned 145 to 240 with 33 distinct revisions. Integrity and foreign key checks passed. The cancellation took 46 ms. Dispatch and log polling took 93.616 s. The window appeared at 310 ms and broker at 553 ms. Across 424 log samples and 52 distinct event counts the longest read took 47 ms. Peak sampled host private memory was 20,955,136 bytes excluding WebView processes. In-app Quit ended the trial.

**Verification.** Full verification exited 0 with 230 Rust tests and 183 frontend tests across 24 files. Separate opt-in Windows shortcut collision and session credential checks passed. The long HTTP deadline test ran separately. Frozen dependencies, formatting, strict Clippy, binding drift, TypeScript, lint, production build, smoke, CLI reply checks, Ruff on changed benchmarks and a release Solo demo with one review and pause and resume passed. All eleven earlier comparisons passed for run search, handoff, search, unread, Inbox, large ledger, history, cold, incremental, Activity and retry-heavy Activity. Their timing samples overlapped other checks and are used for correctness only. The headless workload produced seven drafts, one cancellation and 40 events. Restricted WebAssembly, native execution, forced exit, lease expiry, staging and profile cleanup and no replay passed. CLI upgrade from 0.1.15 retained the pending decision and stable receipt. Offline installer guards and inspection passed. Both CycloneDX reports validated with 416 source components and four artifacts. Source review passed 19 fixtures and 291 entries. All seven machine-name substring matches were in the approved repository URL.

| Unsigned local artifact under target/release | SHA-256 |
| --- | --- |
| agentdesk-desktop.exe | `12E3BA87A7A74BCF1A4B4879CF086E0D6D72C05AAC2234EAB6CBD48880F0A393` |
| bundle/nsis/Agent Desk_0.1.16_x64-setup.exe | `C66DF54C0633662513213774EB7292F0F275D79AE2B89A89FAA8F7CDC6AA6783` |
| agentdesk.exe | `88A8DCC1ECDF33BC24E58E24833DDD45AB9E5D18E0A7DE1E0F8E126B1ACDB7EC` |
| agentdesk-team-server.exe | `998989EE5715BB2269684372E7DAB1C4B8BEF2E3F547C4EA82714E2B9E584B5F` |
| Desktop inside the installer | `3BD0B798E6CD0766DB5517AC34899421FE885CECFA6588282BF68218B4EF2E7A` |

**Reproduction.** Preserve trusted 0.1.15 artifacts under the ignored baseline directory. See [the benchmark and desktop setup](../desktop.md#measure-run-writes) and [offline protocol checks](../http-fixtures.md#verify-the-production-deadline). Quit production desktops before the isolated workload. Use Quit afterward.

~~~powershell
cargo test --locked -p engine --test run_writes --test run_search
cargo test --locked -p adapters --lib ongoing_progress_does_not_extend_the_request_deadline -- --ignored
pwsh -NoProfile -File scripts/verify.ps1
pwsh -NoProfile -File scripts/package.ps1
pwsh -NoProfile -File scripts/release-test.ps1 -SelfTest
pwsh -NoProfile -File scripts/release-test.ps1 -Inspect
pwsh -NoProfile -File scripts/release-test.ps1 -RehearseCli -BaselineRoot target/baseline-0.1.15
python -B -u scripts/run_writes.py
pwsh -NoProfile -File scripts/restricted.ps1 -Native -ForceExit -WaitForLease -Cli .\target\release\agentdesk.exe
pwsh -NoProfile -File scripts/workload.ps1 -Desktop -Cli .\target\release\agentdesk.exe -Rounds 6
~~~

**Resume here.** Keep the Windows Sandbox installer lifecycle deferred per owner instruction. The P0–P10 and AD tables remain the acceptance record. This release covers manual owner enqueue, ordinary offline worker steps and owner or authorized reviewer decisions. Remaining local persistence work includes scheduled enqueue, cancellation, draft edits and workflows. Measure them separately. Keep workflows, due-note settlement, authority changes, uncertain provider effects and skill invalidation atomic. Manifest count checks and knowledge and policy inputs still scale with workspace size.

Physical Windows checks remain for OS notifications, contrast themes, DPI, screen readers, tray-menu Quit, global shortcut focus, separate logins, sign-in, sleep, reboot and power interruption. Managed trust and revocation, secure disposal, semantic skill evaluation, full translation coverage, live tool runners and automatic billing reconciliation remain open. No vendor process was invoked. PATH discovery found Codex and Claude launchers and GitHub CLI. Gemini, Ollama and LM Studio launchers were absent from PATH. Availability and login were not inferred. Real provider, remote team, Git and MCP operations and business pilot outcomes require their environments and authorization. Keep external access off by default. Apache-2.0 is proposed. Redistribution review, signing, security contact and website deployment remain owner decisions. The previously reported GitHub Actions account limit was not retested.

## Scheduled runs and workflows release

Local 0.1.17 candidate on Windows x64, 2026-12-16. Schema 12 remains current. Back up before upgrading all processes together. Older clients do not enforce the new workspace publisher policy.

- d140d5c scopes draft edits, manual results, receipts and cancellation. The run and a cancelled attempt commit together.
- 3db2a84 advances ordinary schedules in one transaction. Explicit and generated tasks, denied slots, the 299 and 300 second boundary, recurring schedules, capacity, restart and audit rollback passed.
- d282ab0 binds workflow creation, rule settlement and operator decisions to the current tasks, dependency state, approvals and authority. The initial nine transition tests passed against inline and normalized storage. A failed audit rolls back the changed evidence and task or run.
- 58cd431 added a workspace publisher policy that covers verified imports, key pinning, alias and replacement rejection, revocation, stale changes and restore. The first trust or revoke operation opts the workspace into signed archives permanently. Existing reviews, current assignments and historical evidence are unchanged. See [workspace publisher keys](../publishers.md#workspace-publisher-keys).
- 6e2d448 added a tenth transition test. Another approved draft on the same task cannot substitute for expired evidence. The test verifies rollback of both the gate and the next occurrence on an audit failure.
- 0d4f1c4 added 20 German and Vietnamese labels. The static check examines shared and component dictionaries, including literal text, form options and recovery messages. It cannot cover arbitrary runtime data or OS accessibility behavior.
- 63bedc7 packaged the release and added reproducible [paired measurements](../desktop.md#measure-scheduled-and-workflow-writes) and a [native Windows scenario](../desktop.md#verify-scheduled-evidence-on-windows). See [ADR 19](../architecture.md#adr-19--scheduled-runs-and-evidence-settlement) and [ADR 20](../architecture.md#adr-20--local-publisher-policy).

**Measured writes.** Windows release executables on an Intel Core i7-12700K with 32 GiB. Separate synthetic schema 12 copies of a 32,302,376-byte seed with 1,001 tasks, 10,000 runs, 10,000 messages and 40,000 charges. Each cycle starts with a pending draft and a due schedule. Times include a fresh CLI process and full reply. One warmup and six timed samples per version with alternating order. Controls compared the old binary with itself twice. Both candidate trials checked the changed records, original archive digest, spending, schedule key, next slot, workflow collection, evidence and cold restart. The first ran alongside interactive desktop checks. The table reports the repeat after Quit.

| Operation | 0.1.16 median | 0.1.17 median | Reduction |
| --- | ---: | ---: | ---: |
| Scheduled enqueue | 816.2 ms | 48.1 ms | 94% |
| Cancel queued run | 740.9 ms | 122.4 ms | 83% |
| Edit draft | 733.9 ms | 50.1 ms | 93% |
| Create workflow | 638.6 ms | 49.6 ms | 92% |
| Approve and collect evidence | 643.8 ms | 48.7 ms | 92% |
| Cancel workflow | 657.3 ms | 48.0 ms | 93% |

**Native desktop.** The 0.1.17 release opened a separate 0.1.16 synthetic workspace in a temporary Unicode directory. The desktop owned the authenticated broker. It advanced a due schedule once and preserved its replay evidence. The initial test counted only the task and two drafts. Inspection showed that the schedule was also a valid search result. The corrected test passed from a new seed with all four records. Adding a workflow brought the search total to five. Approving the scheduled draft advanced the gate. Editing the draft preserved its original attempt and blocked the workflow. The native UI showed the edited text, pending review and the reason for the block at workflow revision 3. Inbox showed 10,003 items, including six reviews. After Quit the CLI reopened revision 13 and an idle worker tick left both pending drafts and the search response unchanged.

A temporary shortcut preference registered Ctrl+Shift+F11. Closing the window hid it. The shortcut from Windows Calculator brought back the same window and retained Settings. The test did not independently verify keyboard focus inside the WebView. A second close followed by a second launch restored the original process and the second process exited successfully. The hidden host retained 137,998,336 private bytes at both ends of a 30.01-second sample and used 0.28125 CPU seconds. This excludes separate WebView processes. In-app Quit exited the test host.

**Verification.** Full verification passed with 244 standard Rust tests and 186 desktop tests across 25 files. Separate Windows tests passed for shortcut collision and release and synthetic Credential Manager enrollment. The offline streaming deadline test passed in 90.02 s. Forced worker exit, AppContainer profile and staging recovery, expired lease and no replay passed on the release CLI. All twelve earlier comparisons passed for run writes, run search, handoff, search, unread, Inbox, large ledger, history, cold, incremental, Activity and retry-heavy Activity. Those runs overlapped builds and are used for correctness. Frozen dependencies, formatting, strict Clippy, binding drift, TypeScript, lint, production build and Ruff on the changed scripts passed.

The smoke test covered three Berlin calendar days, replay, dispatch, approval and pause. The release trial passed 29 typed CLI checks, Solo demo, pause and resume, headless workload with seven drafts and one cancellation, and CLI upgrade from 0.1.16 with a pending decision and stable receipt. Offline installer guards and inspection passed. Both CycloneDX reports validated with 416 source components and four artifacts. Source review passed 19 fixtures and 298 entries. All seven machine-name substring matches were in the approved repository URL. Direct artifact checks found no build or home directory paths.

**Unsigned local artifacts.** Paths are relative to `target/release`. Use the [upgrade guide](../guide.md#upgrade-an-existing-desk-to-0117) before opening existing data.

| Artifact | SHA-256 |
| --- | --- |
| agentdesk-desktop.exe | `98DF43D4E3B6F31C1F43EAF4E9AED0C992F00264814A305986253EA2EFEACC0C` |
| bundle/nsis/Agent Desk_0.1.17_x64-setup.exe | `B664BF4DA2DE719E3F4CCD63D89C84E7F67CB3FFF94EE0DD36BC107A8A2DA32C` |
| agentdesk.exe | `A13EF710BB75D3329A6D6215A3270713F0B816B5C347635E2C9D65DD3C9DBAC9` |
| agentdesk-team-server.exe | `C6030CB3A13ED58531AF4C199ECF33E2A09575A79A53887502A544A22E6B1A37` |
| Desktop inside the installer | `3BAE91D25FD015654A2F330A8B30C2F89CC6BF3C32B6BE321D6BC595969F16A6` |

**Reproduction.** Preserve trusted 0.1.16 executables in the ignored baseline folder. For the native trial first quit all production desktop instances, then use Quit after inspecting the trial.

~~~powershell
cargo test --locked -p engine --test transitions --test run_writes --test run_search --test publisher
cargo test --locked -p adapters --lib ongoing_progress_does_not_extend_the_request_deadline -- --ignored
pwsh -NoProfile -File scripts/verify.ps1
pwsh -NoProfile -File scripts/package.ps1
pwsh -NoProfile -File scripts/release-test.ps1 -SelfTest
pwsh -NoProfile -File scripts/release-test.ps1 -Inspect
pwsh -NoProfile -File scripts/release-test.ps1 -RehearseCli -BaselineRoot target/baseline-0.1.16
pwsh -NoProfile -File scripts/restricted.ps1 -Native -ForceExit -WaitForLease -Cli .\target\release\agentdesk.exe
python -B -u scripts/transitions.py
python -B -u scripts/desktop_transitions.py --shortcut Ctrl+Shift+F11
~~~

**Resume here.** Keep the Windows Sandbox installer lifecycle deferred per owner instruction. See phase and AD tables above. The scoped writer covers ordinary schedules, run transitions, linked tasks, handoffs and workflow gates. Full-state handling remains for timed memory review, privileged local slots, supervised reconciliation, authority changes, restoring state and some writes with unfinished attempts. Preserve their atomic invalidation and accounting rules. The board remains bounded, manifest counts still scale with record count, and run preparation loads knowledge and policy inputs.

Physical Windows checks remain for notification delivery, DPI and contrast themes, screen readers, tray-menu Quit, focus inside the WebView, separate logins, sign-in, sleep, reboot and power loss. Broader dynamic translations, model-based evaluation beyond literal skill examples, secure disposal guarantees, live runners and billing reconciliation remain outside the verified subset. No live vendor calls, remote team deployment, external Git operations or business pilot took place. Keep those integrations gated. Apache-2.0 is proposed. Redistribution review, signing, security contact and website deployment remain owner decisions. The previously reported GitHub Actions account limit was not retested.

## Local reviews and reconciliation

Agent Desk 0.1.18, Windows x64, 2026-12-16. Local delivery on main. Keep the Windows Sandbox lifecycle deferred. Read the [upgrade instructions](../guide.md#upgrade-an-existing-desk-to-0118) before opening existing data. The optional fields retain schema 12. Older clients may drop new evidence.

- ea02aee expanded heuristic credential checks in free text, structured data and UTF-16 skill assets. Checked legacy references, display masking and unchanged accepted bytes.
- d520e0b removed blocked workflows from actionable decisions, badge counts and alerts. Preserved evidence and cancellation. The native 0.1.17 trial above reported six reviews because a historical ready step remained in the count. The corrected desktop showed five actionable decisions and 9,997 unread handoffs.
- 6e58239 added revision-bound [skill assessments](../skills.md) and [statement matching](../spend.md#reconcile-a-verified-statement). The owner supplies and evaluates the example answer. Existing literal checks remain available. No model was invoked. Matching a verified billing statement requires an exact workspace, currency, reservation, agent and month. Approval binds the version and charge details. Conflicts and failed audits roll back all changes. The owner still verifies the statement source.
- 1f7464a retains independent input and output token counts. The total stays unknown when a component is missing or the sum overflows. Decimal strings preserve values above the JavaScript safe integer range.
- 26f8b61 matches existing charges and duplicate references without loading unrelated histories in eligible row workspaces. Two concurrent submissions produced one commit. A database trigger prohibited unrelated writes. The dashboard exposes workspace totals, while Settings exposes the complete role breakdown. See [ADR 21](../architecture.md#adr-21--local-statement-matching-and-skill-assessment).
- 081e8e2 fixed stale workspace lists discovered in the development desktop. Visible windows poll every five seconds. Refreshing names retains the selected company and unfinished setup. A company that sorts first cannot silently take over.
- 4459a81 packaged the release, extended [native verification](../desktop.md#verify-the-inbox-and-spending-after-an-edit) and documented the operator workflows.

**Native and clean-source verification.** A separate export from the Git index used a new build directory. Frozen offline pnpm installation reused 206 packages with zero downloads. The frontend and locked offline CLI and desktop builds completed. Doctor returned healthy schema 12 storage. This uses the installed Windows toolchain and dependency caches. A new-machine installation remains deferred.

Two separate CLI submissions with the same key created one pending draft after starting the development desktop. New companies originally failed to appear until a reload. The corrected frontend ran in that session and the final packaged desktop repeated the same [workspace trial](../desktop.md#verify-workspace-discovery). The Solo company kept one private note, a ninth agent reporting to the product role, a scheduling restriction and one review. The human-led workspace showed six human seats, the owner and one assistant. The template copy kept nine agents and 22 disabled schedules. Neither inherited the source review, note, restrictions, grants or connections. The development command exited successfully after Quit and the CLI reopened the single expected review. The Vite child logged a termination warning on teardown. No development listener remained.

A separate synthetic desktop trial used a Unicode path, 1,001 tasks, 10,000 archived runs, 10,000 messages and 40,000 ledger entries. The scheduler advanced once and editing an approved draft blocked the workflow. The new statement scenario matched one prior-month unknown and updated only that ledger entry. The first test compared the unresolved count to numeric zero. The contract returns a decimal string. Corrected the assertion and repeated on fresh data. The full view, Settings and dashboard agreed on 11 confirmed minor units, 7 held and 482 available. The UI recognized a previously recorded line and offered no second settlement. Checked app text choices from 100% through 200% and visually inspected the 200% layout in Dark and High contrast. Restored Dark and 100%. The final release repeated the automated trial and displayed 10,002 in Inbox. Test desktops exited via Quit.

**Automated and release checks.** Full verification passed with 252 standard Rust tests, including integration fixtures, and 194 frontend tests. The final switcher correction raised frontend coverage to 195 passing tests in 26 files. Reran TypeScript, lint, formatting, generated binding checks, production build and packaging. Three opt-in checks passed separately for Windows shortcut collision, Credential Manager enrollment and the 90.03 second stream deadline. Release forced exit, profile cleanup, native staging cleanup, lease expiry and no replay passed. All 13 historical comparisons passed for transitions, run writes, run search, handoff, search, unread, Inbox, large ledger, history, cold, incremental, Activity and retry-heavy Activity. Builds overlapped the comparisons. Use these results for correctness only.

The CLI rehearsal from 0.1.17 preserved the pending decision and stable receipt. Checked 37 typed CLI replies, a Solo demo, pause and resume, headless workload with seven drafts and one cancellation, installer inspection, offline harness guards and artifact scans. Reviewed the Git index with 307 entries and 19 source-review fixtures. Both CycloneDX reports validated with 416 source components and four artifacts. Offline inventory matched 407 Rust and nine frontend packages. The notice collector found 755 files and 282 distinct texts with no missing entries. File coverage does not settle redistribution terms.

**Local unsigned artifacts.** Paths relative to `target/release`.

| Artifact | SHA-256 |
| --- | --- |
| agentdesk-desktop.exe | `83EE631457855FABDB115E3E346ED09CB0FF3A02969E596773CB377EC53D3450` |
| bundle/nsis/Agent Desk_0.1.18_x64-setup.exe | `A369599B7C229BE0DDF9E466CC10527F725C716273EA4E60D588FF074238FF77` |
| agentdesk.exe | `50D07A959566EF6B8A29D241AF9339457042B2EA246EBE0AFB66FEEA461C6E34` |
| agentdesk-team-server.exe | `E0B3434628DA981792D85DFD29C195EB6C055BDCE47F22BBF00D2D75871BDA14` |
| Desktop inside the installer | `CC20DADE5B37C12EDA42F0D641C5D18017DBDA5908DE0668D50DCAD0816E227F` |

**Reproduction.** Run each PowerShell script in a child session. Keep trusted 0.1.17 binaries for the CLI upgrade and the 0.1.16 CLI for the archived workspace. Quit each test desktop before starting another.

~~~powershell
cargo test --locked -p engine --test billing --test skill_outcome --test memory --test skill_review
cargo test --locked -p adapters --lib ongoing_progress_does_not_extend_the_request_deadline -- --ignored
pwsh -NoProfile -File scripts/verify.ps1
pwsh -NoProfile -File scripts/package.ps1
pwsh -NoProfile -File scripts/artifacts.ps1
pwsh -NoProfile -File scripts/release-test.ps1 -SelfTest
pwsh -NoProfile -File scripts/release-test.ps1 -Inspect
pwsh -NoProfile -File scripts/release-test.ps1 -RehearseCli -BaselineRoot target/baseline-0.1.17
pwsh -NoProfile -File scripts/restricted.ps1 -Native -ForceExit -WaitForLease -Cli .\target\release\agentdesk.exe
pwsh -NoProfile -File scripts/workspaces.ps1 -Desktop -Cli .\target\release\agentdesk.exe
python -B -u scripts/desktop_transitions.py --billing --shortcut Ctrl+Shift+F11
~~~

**Resume here.** Keep the Windows Sandbox installer lifecycle deferred per owner instruction. See the phase and AD tables for current scope. Further Windows evidence requires an appropriate test environment for real OS notifications, DPI and contrast themes, screen readers, physical focus, tray-menu Quit, separate logins, sign-in, sleep, reboot and power loss. All app preference changes in the synthetic trial were restored. Provider dispatch, vendor billing feeds, remote team and tool deployment, external Git operations, remote integrations and business pilots need authorized environments. No live model, third-party account or company workspace was used. The offline checks do not establish secure erasure or universal redaction. Operator assessments remain distinct from model-based evaluation. Apache-2.0 is proposed. Redistribution approval, signing, security contact and website deployment remain owner decisions. The previously reported GitHub Actions account limit was not retested. Keep external effects off by default.

## Handoff and draft evidence

**0.1.19, schema 12, 2026-12-16.** Continued from cb1458b in local ALL mode. Follow the [upgrade instructions](../guide.md#upgrade-an-existing-desk-to-0121) before opening older workspaces. Keep all clients on this version. Backups may now include previous draft content.

**P6, AD-02, AD-03, AD-06 and AD-11.** The owner initiates a transfer. The prior assignee identifies who held the task. This never grants authority to impersonate that person. Handoffs snapshot acceptance criteria, carry optional evidence and can continue a verified chain. An explicit previous-owner guard protects the desktop against competing transfers. Legacy messages can be acknowledged and read but cannot act as chain parents. Chains stop at eight levels. The task limit remains twelve, including acknowledged messages. The latest twelve appear on the task in creation order, with the full archive in Inbox. Indexed search includes the new fields.

The authenticated owner can compare the current text and destination with the last eight superseded drafts and inspect recorded reviewers and timestamps. Individual history records are persisted alongside edits and decisions. Older records lack reviewer evidence where it was never saved. History stays outside shared reviews, search and dashboard responses. The CLI brief uses the Today deadline order, includes available workflow gates and suppresses superseded failures. See [commands](../commands.md#morning-brief-and-review-evidence).

**Focused checks.** Eight delegation tests covered concurrent writers, legacy messages, ordering, chain limits, search, acknowledgement and audit rollback. Verified the approval and draft comparison after restart and restore. The research workflow reached its human gate after marketing, product and engineering, appeared in the brief, survived restart and accepted one of two concurrent approvals. The first search assertion expected a former owner to disappear from results. Corrected it to verify the two roles and unread order. The window suite passed all 26 tests. Desktop tests covered stale assignments, changed criteria, bounded input, older decisions, comparison and translations.

~~~powershell
cargo test --locked -p engine --lib --test delegation --test draft_history --test workflow --test windows
pnpm --dir apps/desktop test TaskHandoff DraftHistory
pwsh -NoProfile -File scripts/replies.ps1 -Cli .\target\release\agentdesk.exe
~~~

**Windows release trials for ccc5600.** The first interactive launch overlapped NSIS packaging and locked the desktop executable. After Quit, rebuilt the executable and package before launching a fresh trial. No installer ran. The final binary in a temporary Unicode directory started with 10,000 archived runs, 10,000 messages and 40,000 charges. Scheduled dispatch, next slot, prior approval, edit invalidation, review history, a single matched charge and a two-step handoff with acknowledgement passed through its authenticated broker. The Inbox badge moved from 10,002 to 10,003 with five decisions still first. On the first trial the task showed sender, matching root and parent IDs, evidence and criteria. On the final release, the newer pending draft showed the superseded approval, reviewer and text comparison. After in-app Quit a cold read recovered the chain and decision without changing revision 18. The workspace trial showed one pending review in practice, zero in copied and peers, and one active agent in the human-led team. Verified Quit.

**Regression checks.** All thirteen archived comparisons passed against the release CLI. These were transitions, run writes, run search, handoff, search, unread, Inbox, large ledger, history, cold, incremental, Activity and retry-heavy Activity. The handoff comparison checks new metadata before comparing legacy fields and validates the newly searchable sender. Run them with the retained [benchmark baselines](../desktop.md#verify-scheduled-evidence-on-windows). They overlapped builds, so use the results for correctness. One earlier test expected an immediately mounted Message field. It now waits for Proposed action and checks that stale context prevents submission while retaining the text. All sixteen overview tests passed.

**Final local verification.** Application ccc5600 and verification 709bc9e. The final full verification passed with 263 ordinary Rust tests and 204 frontend tests across 28 files. Three opt-in checks passed separately for Windows shortcut conflict, a synthetic Credential Manager enrollment and the 90-second offline HTTP deadline. Real Windows worker termination, staging and profile cleanup, lease expiry and no replay passed. No provider, sign-in or remote service was used for a business action.

The 0.1.18 to 0.1.19 CLI rehearsal preserved one pending review and its receipt. Verified 45 typed replies, offline demo, pause, resume, rendering, local bundle creation, offline installer harness and package inspection. A headless workload produced seven drafts, one cancellation and 40 events. Checked all 316 index entries, 19 source fixtures and the three executables and the installer. Both CycloneDX reports validated with 416 source components and four artifacts. The offline inventory matched 407 Rust and nine frontend packages. The notice collector reported 755 files and 282 distinct texts with no missing entries. Redistribution review remains open.

**Unsigned local artifacts.** Paths relative to `target/release`. The packaged desktop carries the NSIS bundle marker, so its digest differs from the standalone application.

| Artifact | SHA-256 |
| --- | --- |
| agentdesk-desktop.exe | `D7C9465E0DB917F92085DC6F3022EF49C50879B0E715CB8AC6C68B20E9F0DF4D` |
| bundle/nsis/Agent Desk_0.1.19_x64-setup.exe | `62500718386EAE06CBCF78315E04F22894D25379E2E1B543689425C57CB32F11` |
| agentdesk.exe | `11D0EE2C74CEAE87087464BAB5A81295DBE8D0C4D7CAD220A0ECFC18EAF89417` |
| agentdesk-team-server.exe | `3CFA439875F21C131058E2AAAB2FE995EA595E0FFFCB239C85412C7BD8202950` |
| Desktop inside the installer | `45F6F1F8174EB83358B8229A1CE14F2A5E5EFD7551E79574E8A0B859F67843E8` |

**Reproduction.** Use a fresh PowerShell session at the project root. Retain the matching 0.1.18 release for the upgrade rehearsal and the 0.1.16 CLI for the native schedule fixture. Finish packaging before launching a test desktop. Use Quit between trials. See [desktop checks](../desktop.md#verify-scheduled-evidence-on-windows) and [operating guide](../guide.md).

~~~powershell
pwsh -NoProfile -File scripts/verify.ps1
cargo test --locked -p adapters --lib ongoing_progress_does_not_extend_the_request_deadline -- --ignored
$env:CARGO_ENCODED_RUSTFLAGS = @("--remap-path-prefix=$env:USERPROFILE=/user","--remap-path-prefix=$PWD=/source") -join [char]31
cargo build --locked --release -p agentdesk-cli -p agentdesk-team-server
Remove-Item Env:CARGO_ENCODED_RUSTFLAGS
pwsh -NoProfile -File scripts/package.ps1
pwsh -NoProfile -File scripts/artifacts.ps1
pwsh -NoProfile -File scripts/release-test.ps1 -SelfTest
pwsh -NoProfile -File scripts/release-test.ps1 -Inspect
pwsh -NoProfile -File scripts/release-test.ps1 -RehearseCli -BaselineRoot target/baseline-0.1.18
pwsh -NoProfile -File scripts/restricted.ps1 -Native -ForceExit -WaitForLease -Cli .\target\release\agentdesk.exe
pwsh -NoProfile -File scripts/workspaces.ps1 -Desktop -Cli .\target\release\agentdesk.exe
python -B -u scripts/desktop_transitions.py --billing --handoff --shortcut Ctrl+Shift+F11
~~~

**Resume here.** The phase and AD tables above distinguish automated, native, simulated and outstanding results. Keep Windows Sandbox and the installed lifecycle deferred. Further Windows validation needs a suitable environment for real OS notifications, screen readers, DPI, system contrast, physical shortcut focus, tray-menu Quit, sign-in, separate logins, sleep, reboot and power interruptions. Do not access business workspaces or enable remote effects by default. Vendor CLI supervision and cloud dispatch remain unavailable. Live loopback inference, external billing feeds, remote team and tool deployment, Git automation and business pilots need authorized environments. Fixtures do not establish secure erasure, universal redaction or model-based assessment quality. Apache-2.0 is proposed. Confirm licensing, redistribution, signing, security contact and website deployment with the owner before distribution. The earlier hosted CI account limit was not retested. No push or live setup was performed.

## Scoped collections and editor choices

**0.1.20, schema 12, 2026-12-17.** Continued from dcbf1bf, local ALL mode. Follow the [upgrade guide](../guide.md#upgrade-an-existing-desk-to-0120) before starting on existing data. Version 0.1.19 was preserved locally for comparison and checked against the four prior hashes.

**P2, P3, P5, P6, AD-02, AD-04, AD-06.** Skills, Outbox, Workflows, Settings, Memory and individual notes now use scoped SQLite reads on normalized workspaces. Settings preserves all permission scopes, history-only spending roles and original multipart row costs. A note detail loads only its own revision and retention links. Full and inline projections still use the same permission and masking rules. The two new [editor views](../commands.md#editor-choices-and-collection-reads) supply a member's assignments, latest run link and available choices without transferring the run and message archive. The run link opens the original detail and review evidence. Older history can still affect SQL scan times, especially for a person without a recent run. Settings still loads task records. The schema and dependencies are unchanged.

**Focused verification.** Four integration cases covered cold reads, complete cached projections, scope switching, role checks, workspace generations, redaction, Unicode filters, grants, skill review links and latest-run order even after clock rollback. Four storage tests included a malformed unrelated archive. All eighteen desktop overview tests passed, including schedule choices outside Today, member creation and opening the full run from its link. The 0.1.19 control and the initial release comparison passed on independent copies. The source scanner caught a long synthetic password marker. Shortened the test marker, kept the scanner unchanged and reran the comparison.

~~~powershell
cargo test --locked -p engine --test collections
cargo test --locked -p engine --lib store::records::window
pnpm --dir apps/desktop test Overview
python -B -u scripts/collection_views.py --control
python -B -u scripts/collection_views.py
~~~

**Windows release verification of b6998aa.** Tested with synthetic data in a new temporary directory. Before the new handoff, the broker returned 1,001 task IDs in storage order, the member's assignment and a run link without its draft text. The exact run read recovered the pending revision, attempt and prior approval. The editor reads did not change the workspace revision. The added transfer increased the task count to 1,002. In the native WebView the schedule picker offered 50 of 1,002, then one matching option for `custodyprobe`. Closed without saving. In Agents the offline producer showed its assigned task and an Activity link. Opening it showed the pending revised result, attempt, history and decision controls. Skills showed the reviewed brief, Workflows showed the active schedule graph and Settings showed EUR 0.11 confirmed and EUR 0.07 held. Inbox remained at 10,003. In-app Quit exited the test desktop. Cold reads verified both drafts, previous approval and handoff chain at unchanged revision 18.

**Reproduction.** Finish packaging and quit existing Agent Desk instances before running the [native schedule fixture](../desktop.md#verify-scheduled-evidence-on-windows). Keep the 0.1.16 seed CLI. The trial leaves a synthetic desktop running for inspection.

~~~powershell
python -B -u scripts/desktop_transitions.py --billing --handoff --shortcut Ctrl+Shift+F11
~~~

**Final local verification.** Code b6998aa and native check a8567a8. The full script passed with 268 standard Rust tests and 206 frontend tests. The three opt-in tests passed for Windows shortcut conflict and release, temporary device enrollment with pinned TLS, and the 90-second offline HTTP deadline. Worker termination, lease expiry, cleanup and no replay passed. The release CLI passed 45 typed reply checks. A small inline Solo desk also returned the member and schedule choices, then the pending review behind the link. The headless three-workspace trial passed. The CLI upgrade from 0.1.19 preserved a pending review and stable receipt.

**Large workspace.** The thirteen previous comparisons and the new [collection benchmark](../desktop.md#measure-collection-views-on-a-large-workspace) passed. Two 0.1.19 copies matched each other. In the 0.1.19 to 0.1.20 comparison all eleven timed cases and three additional visibility probes matched the complete baseline JSON without changing either revision. The archive contained 10,000 runs, 10,000 messages, 11,003 attempts and 40,000 charges. Each column gives median milliseconds over six alternating pairs of cold CLI processes after warmup. These release trials ran on the Windows x64 i7-12700K host while builds and other checks competed for resources. Timings include process startup and vary with host load. They do not measure desktop launch or provider performance.

| Read | 0.1.19 ms | 0.1.20 ms |
| --- | ---: | ---: |
| Skills | 1552.2 | 117.3 |
| Skills filter | 1767.8 | 91.7 |
| Workflows | 1030.4 | 78.3 |
| Workflows filter | 1818.5 | 107.0 |
| Outbox | 1722.5 | 114.3 |
| Outbox filter | 1873.0 | 105.9 |
| Memory | 1607.4 | 124.3 |
| Memory filter | 2034.7 | 103.7 |
| Settings | 971.5 | 120.3 |
| Memory second page | 892.4 | 74.5 |
| Note detail | 919.3 | 78.3 |

**Unsigned release.** Verified the package contents and scanned artifacts. The index review covered 321 entries and 19 fixtures. Offline dependency checks matched 407 Rust and nine frontend packages. The notice collector reported 755 files, 282 different texts and no missing packages. Validated both CycloneDX reports with 416 source components and four artifacts. The NSIS harness and inspection passed without installation. Paths are relative to `target/release`. The desktop inside NSIS includes the bundle marker.

| Artifact | SHA-256 |
| --- | --- |
| agentdesk-desktop.exe | `A8873AE6511DAD754187EBF6BC506B671237AB3C517795F09C90E0CB528FE5C6` |
| bundle/nsis/Agent Desk_0.1.20_x64-setup.exe | `C7000B4DA665CE2BF5271A150967D4BF0A3EC81A40D7D1EFE0D3F6CA15EBB920` |
| agentdesk.exe | `9A2B3150192156EBA9CF79BD65F6512473ACF470DF3C9E40BE9A9DC343C17148` |
| agentdesk-team-server.exe | `9C85BB6E42ED6193A5B72FB7D8C873732612AE91B9170F7DB97800F64EBA72B8` |
| Desktop inside the installer | `42942076A97FB39F0C5A2BBE094889BC7BB5B0318FEE027BF935D7EE791535CD` |

**Reproduction.** Use a fresh PowerShell session in the project root and quit the desktop before packaging. The upgrade trial uses the retained 0.1.19 release.

~~~powershell
pwsh -NoProfile -File scripts/verify.ps1
$env:CARGO_ENCODED_RUSTFLAGS = @("--remap-path-prefix=$env:USERPROFILE=/user","--remap-path-prefix=$PWD=/source") -join [char]31
cargo build --locked --release -p agentdesk-cli -p agentdesk-team-server
Remove-Item Env:CARGO_ENCODED_RUSTFLAGS
pwsh -NoProfile -File scripts/package.ps1
pwsh -NoProfile -File scripts/artifacts.ps1
pwsh -NoProfile -File scripts/release-test.ps1 -SelfTest
pwsh -NoProfile -File scripts/release-test.ps1 -Inspect
pwsh -NoProfile -File scripts/release-test.ps1 -RehearseCli -BaselineRoot target/baseline-0.1.19
pwsh -NoProfile -File scripts/restricted.ps1 -Native -ForceExit -WaitForLease -Cli .\target\release\agentdesk.exe
~~~

**Resume here.** The phase and AD tables above distinguish automated, native, simulated and outstanding results. Keep Windows Sandbox and the installed lifecycle deferred. Further Windows validation needs a suitable environment for real OS notifications, screen readers, DPI, system contrast, physical shortcut focus, tray-menu Quit, sign-in, separate logins, sleep, reboot and power interruptions. Do not access business workspaces or enable remote effects by default. Vendor CLI supervision and cloud dispatch remain unavailable. Live loopback inference, external billing feeds, remote team and tool deployment, Git automation and business pilots need authorized environments. Fixtures do not establish secure erasure, universal redaction or model-based assessment quality. Apache-2.0 is proposed. Confirm licensing, redistribution, signing, security contact and website deployment with the owner before distribution. The earlier hosted CI account limit was not retested. No push or live setup was performed.

## Portable workflows and restrictions

**0.1.21, schema 12, 2026-12-17.** Continued from 8370dc9 in local ALL mode. Retained all four 0.1.20 artifacts and confirmed their prior hashes. Update all clients together before importing a workflow draft. See the [upgrade guide](../guide.md#upgrade-an-existing-desk-to-0121) and [template walkthrough](../planning.md#copy-a-workspace-definition).

**P8, P6, AD-02, AD-03, AD-04, AD-06 and AD-11.** Version 1 remains the default. Version 2 can include portable denials and reusable workflow definitions independently. Member IDs map to aliases. Export omits private names, goals, task and run bindings, approval and execution state. The workspace owner can inspect an imported definition before creating a workspace. Editing the input clears that preview. Creation validates it again. The engine applies denials with the destination permission checks. Unsupported task and private skill restrictions fail the opted-in export. Templates cannot add grants or credentials. All imported schedules are disabled. Each imported workflow stays in draft status until the owner creates a separate instance with fresh evidence, leaving the original reusable.

**Focused checks.** Planning tests covered graph validation, remapping, gate and branch rules and forged execution state. Engine tests covered preview without persistence, independent export flags, denied requests, restart, restore and owner-only access. The desktop tests exercised the opt-in controls, explicit preview, stale and invalid previews, copy editing and local evidence selection. The release CLI passed the documented export and preview example and the headless portable workspace fixture. No real company or provider was used.

~~~powershell
cargo test --locked -p planning
cargo test --locked -p engine --test presets --test portable_template
pnpm --dir apps/desktop test ImportReview Planning SettingsWindow Localization
pwsh -NoProfile -File scripts/workspaces.ps1 -Portable -Cli .\target\release\agentdesk.exe
~~~

**Integration and recovery for 466e816.** Five portable-template engine tests passed, including a 128-seat normalized workspace. The waiting draft remained unchanged while a separate instance advanced across a restart. The [research review example](../../templates/research-review.json) completed both parallel branches in reverse order, then the owner gate. Its two denials and inactive original survived. Ran the [portable workspace fixture](../desktop.md#verify-a-portable-copy) both headlessly and through the packaged desktop broker. The portable copy had 22 disabled schedules, a remapped agent restriction and two drafts. The task and approved-run source links were cleared. The version 1 copy had no inherited restrictions or workflows.

**Native limit.** The broker and scheduler started in the new synthetic Windows directory. Computer Use could list the app but Windows denied interactive access twice with `GetCursorPos` error `0x80070005`. The new UI has automated React coverage. Native visual inspection and in-app Quit for this version remain unverified. Confirmed the test executable path, process start time, broker PID, exact five test workspaces, no active runs and no enabled schedules. Forced exit of only that test host. The five full state replies matched their cold CLI reads and doctor reported healthy storage. No Windows settings changed.

~~~powershell
pwsh -NoProfile -File scripts/workspaces.ps1 -Desktop -Portable -Cli .\target\release\agentdesk.exe
~~~

**Desktop regression.** The first full run had one failed test. The parallel graph fixture omitted the owner that the local engine creates. With a required actor field, an empty selection correctly prevented submission. Updated the fixture to provide the local owner and checked both branches under different actors. A separate test verifies that an archived assignee leaves the draft unassigned until the operator explicitly chooses an active replacement. The 23 targeted app and planning tests, lint and type checking passed.

**Final local verification.** Code 466e816 and fixture cbb324d and regression bcf94e3. The full script passed with 277 ordinary Rust tests and 216 frontend tests across 29 files. Separate opt-in Windows shortcut conflict, temporary Credential Manager enrollment and long HTTP deadline tests passed. Windows restricted worker termination, profile and staging cleanup, lease expiry and no replay passed. All fourteen archived comparisons passed against the release CLI, including collection views, review transitions, search, Activity and Inbox. Concurrent builds make this run unsuitable for speed claims.

The upgrade rehearsal from 0.1.20 to 0.1.21 retained a pending review and its receipt. Verified 45 typed replies, offline Solo demo, pause and resume, headless workload with seven drafts and one cancellation, index scan of 326 entries, 19 source-review fixtures, path and artifact checks and installer inspection without installation. Validated both CycloneDX reports with 416 source components and four artifacts. The offline inventory matched 407 Rust and nine frontend packages. The notice collector reported 755 files and 282 distinct texts with no missing packages. Review redistribution separately.

**Unsigned local release.** Paths relative to `target/release`. Rebuilt after separating the template preview from the startup bundle. The installer contains the desktop with its NSIS bundle marker.

| Artifact | SHA-256 |
| --- | --- |
| agentdesk-desktop.exe | `EA2795BA0F637BCFE8C5585A29676F4BE617C9CA64974F919B51E4629F1BCF37` |
| bundle/nsis/Agent Desk_0.1.21_x64-setup.exe | `AFFBA7552D4CFB5D6FA38AF98E18773A27E60BDD4F07053E9A6E48BAA175B2F6` |
| agentdesk.exe | `DDBAF6DB23A9399FD37970C73E03F64ED5BDD144354ED3F56F7ECB89718766B8` |
| agentdesk-team-server.exe | `607C364944FBC0ABD2D58F2F24EABCB85280D5315A8CC1FCD5EB501C21C0526A` |
| Desktop inside the installer | `57A4CCD6D19750722BF27E3F8DC08A67985834B52A6B42FA00EFA118763AB29C` |

**Reproduction.** Use a fresh PowerShell session in the project root and quit the desktop before packaging. The upgrade trial uses the retained 0.1.20 release. The portable example is in [templates](../../templates/research-review.json).

~~~powershell
pwsh -NoProfile -File scripts/verify.ps1
$env:CARGO_ENCODED_RUSTFLAGS = @("--remap-path-prefix=$env:USERPROFILE=/user","--remap-path-prefix=$PWD=/source") -join [char]31
cargo build --locked --release -p agentdesk-cli -p agentdesk-team-server
Remove-Item Env:CARGO_ENCODED_RUSTFLAGS
pwsh -NoProfile -File scripts/package.ps1
pwsh -NoProfile -File scripts/artifacts.ps1
pwsh -NoProfile -File scripts/release-test.ps1 -SelfTest
pwsh -NoProfile -File scripts/release-test.ps1 -Inspect
pwsh -NoProfile -File scripts/release-test.ps1 -RehearseCli -BaselineRoot target/baseline-0.1.20
pwsh -NoProfile -File scripts/restricted.ps1 -Native -ForceExit -WaitForLease -Cli .\target\release\agentdesk.exe
~~~


## Windows release 0.1.22

Schema 12, local unsigned Windows x64 build. Changes from 058bb3e include native template verification e652a9f, team authority f86152f, memory and recovery 36beed6, skill identity and export b8a9f71, native workload 35fd458 and interface checks d9b5b8b.

### Native template review

Retried the blocked interactive check with the verified 0.1.21 release on the Windows host. Ran `scripts/workspaces.ps1 -Desktop -Portable -Cli .\target\release\agentdesk.exe` against five synthetic workspaces. In portable, both imported workflows remained drafts with zero pending reviews and zero enabled schedules. Edit a copy showed the mapped role, original approval rule and empty task and evidence selectors. Discard left both drafts intact. In onboarding, creation was disabled before review. The bundled research template preview showed four roles, one schedule, one workflow, both denied capabilities, parallel steps and the final human gate. Canceled creation and quit. No installer or Sandbox trial.

**Team device authority.** Ran `cargo test --locked -p agentdesk-team-server`. Reproduced three failures first. Reviewers could lease a task, stale relinquishment succeeded and reassignment could leave the new worker waiting for an obsolete token. All 12 ordinary tests passed after the fix. Real loopback clients exercised device, task and workspace isolation, concurrent consumption, reviewer read access, immediate reassignment, revocation, restart and independent offline work. The service test aged each clock separately and confirmed that expired completion leaves the task claimed.

**Memory and worker recovery.** `cargo test --locked -p engine --test memory --test office --test run_writes` passed 28 tests. Automatic archival records history, advances active and proposed revisions and invalidates dependent work in one save. Simulated audit failure rolled back history, revision and interruption together. In-flight changes close the attempt while preserving uncertain delivery for reconciliation. Older incomplete attempts on affected runs settle on the next full workspace save.

**Skill sources and revision checks.** `cargo test --locked -p engine --test skill_review --test skill_sources` passed eight tests. A bundled preset, folder and archive with identical bytes kept separate origins and reviews, including after paging, restart and restore. Older ambiguous origins remain unknown. Both roles sharing a skill were blocked at the scheduled slot after a helper script changed. Explicit snapshot restoration allowed the next slot once per role without replaying the blocked slot. The initial test setup required a matching package directory and assigned tasks. Markdown export rejects a stale editor digest. The ID-only CLI form still returns the current reviewed revision. `pnpm --dir apps/desktop test Skills.test.tsx` passed 12 tests. Type checking initially ran before the new binding was generated. Regenerated the contract, then type checking and lint passed.

**Native dispatch and recovery on 0.1.22.** Ran `pwsh -NoProfile -File scripts/workload.ps1 -Desktop -Rounds 3 -Cli .\target\release\agentdesk.exe` with synthetic data on this Windows x64 i7-12700K host. One release trial produced 23 drafts, one cancellation in 80 ms and 120 events in 46.862 s. Top-level data files grew from 925,088 to 4,874,608 bytes. The window appeared at 1,106 ms and the broker at 1,922 ms. The Windows accessibility tree showed the shared calendar task and matching Inbox and Needs review buttons by 2,387 ms. These are elapsed times from process launch, including observation overhead. Two fresh processes reopening those 23 pending decisions showed the task and matching counts by 1,596 and 1,636 ms. OS caches were not flushed.

Across 173 log samples the count changed through 25 distinct values. The longest read took 147 ms. Peak sampled host private memory was 13,905,920 bytes, excluding WebView2 processes. Closed the window with three reviews. Dispatch continued while hidden. After draining, the host accumulated 0.015625 CPU seconds over seven seconds with 13,082,624 private bytes. A second launch exited successfully, the broker PID stayed the same and Today and Inbox both displayed 23. In-app Quit exited the test process. No system tray menu was exposed to the test client. These measurements include concurrent builds and check local event polling, without a model process or network stream.

**Native review with large histories.** Ran `python -B scripts/desktop_transitions.py --billing --handoff --shortcut Ctrl+Shift+F11` with the 0.1.22 desktop and CLI in a synthetic Unicode data directory. Started from 1,001 tasks, 10,000 runs, 10,000 messages and 40,000 charges. Scheduled membership, next due time, workflow gate invalidation, schedule options and latest member review evidence passed. One statement entry changed, with no replay and correct outstanding hold and Settings totals. The handoff chain, draft history, search, acknowledgement and brief passed. Native search for `runprobe` showed one task, two pending runs and the enabled schedule. The first run showed attempt 1, the offline revision, manual destination and a comparison with the previous draft. Closing retained the query and both decisions. Quit exited the test process. No approval or external delivery was performed.

**Release interface checks.** `pwsh -NoProfile -File scripts/replies.ps1 -Cli .\target\release\agentdesk.exe` passed 47 versioned replies, including an exact Markdown export, stale digest refusal, typed faults and distinct provenance for a signed alias. `scripts/workspaces.ps1 -Portable` with the same CLI passed template isolation, retry, ninth role and human-led organization checks.

**Integrated verification.** The first full run picked up the earlier shared-skill test without its assigned tasks. The corrected full rerun passed with 287 standard Rust tests and 219 frontend tests across 29 files. Separate opt-in Windows shortcut conflict, temporary Credential Manager enrollment and long HTTP deadline tests passed. The Windows restricted worker trial with the final CLI verified forced exit, profile and staging cleanup, real lease expiry and no replay. Verified schema 12 health, offline Solo demo, duplicate receipt, pause, resume, headless status and stop. Repeated the portable desktop trial on 0.1.22. Practice showed one review and the portable workspace showed zero. Both imported workflows remained drafts. The copy editor showed the remapped seat and approval rule, with no inherited task or evidence.

All 14 historical comparisons passed again with the final CLI, including cold, incremental, history, large ledger, Activity, retry-heavy Activity, collection views, Inbox, unread, search, handoff, run search, run writes and transitions. Use the archived binaries and commands in [desktop verification](../desktop.md). These trials overlapped other checks and establish parity. For example, the first search after a decision took a median 75.6 ms on the candidate and 350.9 ms on 0.1.14. Repeating the unchanged query took 60.8 ms and 42.7 ms respectively. Do not infer a general speed improvement from these samples. Ruff lint and formatting passed on all eight updated Python drivers.

The 0.1.21 to 0.1.22 CLI upgrade rehearsal preserved a pending review and its receipt. Verified installer extraction and offline harness guards without installation. Reviewed 328 index entries, 19 source-review fixtures, local path and artifact checks. Both CycloneDX reports validated with 416 source components and four artifacts. Inventory matched 407 Rust and nine frontend packages. The notice collector reported 755 files and 282 distinct texts with no missing packages. Review redistribution separately.

**Unsigned local release.** Paths relative to `target/release`. NSIS adds a bundle marker to the embedded desktop.

| Artifact | SHA-256 |
| --- | --- |
| agentdesk-desktop.exe | `EC3064D144D07B31486C25095D069E5A141743293A6576C755F07F51AD28FFCE` |
| bundle/nsis/Agent Desk_0.1.22_x64-setup.exe | `00D59AD5033063534113B040CEE47BF0D66539BBC28724D4736C941B8567F361` |
| agentdesk.exe | `45B94BE624F7448C0E625F2A018ABB822210386B55D125E0EE0718CE55EF41AE` |
| agentdesk-team-server.exe | `567F03A641E4657ADDB422DF4CFE64EEEF3CC715B5327FC5CBB5BA408614EBB4` |
| Desktop inside the installer | `97D26F203977D65EF99628769B3D8AC6D9A1C17FFD7C0E03B17E69E2FA45DAB3` |

**Reproduction.** Quit the desktop before packaging. The upgrade trial uses the retained 0.1.21 release.

~~~powershell
pwsh -NoProfile -File scripts/verify.ps1
$env:CARGO_ENCODED_RUSTFLAGS = @("--remap-path-prefix=$env:USERPROFILE=/user","--remap-path-prefix=$PWD=/source") -join [char]31
cargo build --locked --release -p agentdesk-cli -p agentdesk-team-server
Remove-Item Env:CARGO_ENCODED_RUSTFLAGS
pwsh -NoProfile -File scripts/package.ps1
pwsh -NoProfile -File scripts/artifacts.ps1
pwsh -NoProfile -File scripts/release-test.ps1 -SelfTest
pwsh -NoProfile -File scripts/release-test.ps1 -Inspect
pwsh -NoProfile -File scripts/release-test.ps1 -RehearseCli -BaselineRoot target/baseline-0.1.21
pwsh -NoProfile -File scripts/restricted.ps1 -Native -ForceExit -WaitForLease -Cli .\target\release\agentdesk.exe
pwsh -NoProfile -File scripts/workspaces.ps1 -Desktop -Portable -Cli .\target\release\agentdesk.exe
~~~

**Historical follow-up.** The local acceptance checks above are complete. The phase and AD tables above distinguish automated, native, simulated and outstanding results. Keep Windows Sandbox and the installed lifecycle deferred. Further Windows validation needs a suitable environment for real OS notifications, screen readers, DPI, system contrast, physical shortcut focus, tray-menu Quit, sign-in, separate logins, sleep, reboot and power interruptions. Do not access business workspaces or enable remote effects by default. Vendor CLI supervision and cloud dispatch remain unavailable. Live loopback inference, external billing feeds, remote team and tool deployment, Git automation and business pilots need authorized environments. Fixtures do not establish secure erasure, universal redaction or model-based assessment quality. Apache-2.0 is proposed. Confirm licensing, redistribution, signing, security contact and website deployment with the owner before distribution. The earlier hosted CI account limit was not retested. No push or live setup was performed.

## Codex subscription runtime

**Typed provider boundary.** From 55cf87d, added owner commands for checking Codex and binding a model and executable digest to an agent. The editor can supply the same fields atomically on a member edit. No API credentials, command lines or paths are accepted. Verified 16 tests via `cargo test --locked -p contracts`, regenerated the desktop binding and passed `cargo run --locked -p contracts -- --check`.

**Codex adapter.** The Store package was verified on Windows with CLI 0.177.4, a fresh home and no signed-in account. Added an explicit sign-in command using the official client, ChatGPT-only login and the OS keyring. Generation uses bounded stdin and JSONL, a clean temporary directory, read-only ephemeral execution and disabled shell, hook, browser, plugin and other tool features. This trusts the official CLI and its profile. It does not provide an OS sandbox for the entire CLI. The adapter library passed 39 ordinary tests. `cargo test --locked -p adapters --lib codex:: -- --include-ignored` covers the installed profile, status and offline process fixtures. Contract checks passed again after adding the login operation. No account login or live inference was attempted.

**Engine and broker.** Approved registrations are local to the workspace. A Codex run waits for a one-time send decision. Scheduled execution and manual response injection are denied. Changing the digest, model, input, policy or expiry invalidates the plan. Failures with possible remote effects require reconciliation. Only a conflicted local result save can be retried. Disconnect and restore revoke the binding. Ran `cargo test --locked -p engine --test codex` for seven tests and `cargo test --locked -p engine --lib connections::tests` for five more. The latter supplied a synthetic provider result to the real approval, dispatch, persistence, token reporting, cancellation and draft review paths. Strict Clippy passed after simplifying a nested condition.

**Desktop.** Settings now exposes AI Providers. Codex availability and subscription sign-in are checked explicitly. The active agent and model are selected separately. Agent edits preserve existing bindings and duplicated agents require a new check. Run now opens the matching draft for review. Passed 73 focused React tests across eight suites, including login, assignment, approval and workspace changes with simulated IPC, plus TypeScript and ESLint.

**Native subscription onboarding.** With the verified 0.1.23 Windows desktop, opened a synthetic Solo workspace and checked Settings → AI Providers. Detected the Store CLI version 0.177.4, path and digest. A new workspace showed Sign-in required. In the agent editor, switching a synthetic CTO to Codex offered a model field and kept Save disabled until sign-in. Discard left the old runtime intact. `pwsh -NoProfile -File scripts/codex-check.ps1` passed with two fresh profiles, executable hash comparison, rejection of signed-out registration, unconfirmed login and unexpected credential fields. The script runs only local checks. See [subscription setup](../providers.md#codex-with-chatgpt-sign-in).

### Windows release 0.1.23

**Verification.** From 55cf87d on main. Typed registration e263c14, adapter da3e335, engine e733db5, desktop 661e5c7 and broker smoke check 493248d. The integrated run passed 303 standard Rust tests and 229 frontend tests across 30 files. Four separate opt-in tests passed for the installed Codex profile, Windows shortcut collision, session credential isolation and a 90-second streaming deadline. The release passed 47 typed replies, the Solo workflow, headless dispatch, Windows restricted worker termination, profile cleanup, lease expiry and no replay. Seven archived comparisons passed for run writes, transitions, run search, collections, Activity, retry-heavy Activity and Inbox. The comparison runs overlapped builds and are parity checks.

**Release artifacts.** Built in a separate target directory while the prior desktop was open. Verified the CLI upgrade from 0.1.22, including a pending review and stable receipt. After a normal app exit, copied the verified files into `target/release` and checked their hashes. Reopened the desktop at AI Providers. Source review covered 340 entries and 19 fixtures. Direct artifact checks and installer extraction passed. The two schema-validated CycloneDX reports cover 416 source components and four artifacts. Package inventory matched 407 Rust and nine frontend dependencies. Notices covered all packages. The installer remains unsigned.

| Artifact | SHA-256 |
| --- | --- |
| agentdesk-desktop.exe | `1CFC171CFCF95EACFB1C2AED631A79E9AB4868FB6B2A6DA3EDC7B509B612646B` |
| bundle/nsis/Agent Desk_0.1.23_x64-setup.exe | `8CE4A1950CEC58CDA007C04656ADBAB0C98D4683B52962D06BEFE64B2D0A05C7` |
| agentdesk.exe | `0E79F77104F107BD12AE2D5C074FB5FF2E1BF85C892032A8FA525DDFB36FA144` |
| agentdesk-team-server.exe | `5CB90C3A5453F0208DDDA8CFCFC2C8ABE6FCC1D7C6319BD13B9D35B64384A7B2` |
| Desktop inside the installer | `8AE4DBE21446A135B3ABBFB0304D9F8F735E97084918EA9464EF22E51FBFC489` |

**Reproduction.** Quit the desktop before building in place. The command below uses the retained baseline. Run the Codex checks on a supported Windows installation only.

~~~powershell
pwsh -NoProfile -File scripts/verify.ps1
$env:CARGO_ENCODED_RUSTFLAGS = @("--remap-path-prefix=$env:USERPROFILE=/user","--remap-path-prefix=$PWD=/source") -join [char]31
cargo build --locked --release -p agentdesk-cli -p agentdesk-team-server
Remove-Item Env:CARGO_ENCODED_RUSTFLAGS
pwsh -NoProfile -File scripts/package.ps1
pwsh -NoProfile -File scripts/artifacts.ps1
pwsh -NoProfile -File scripts/release-test.ps1 -Inspect
pwsh -NoProfile -File scripts/release-test.ps1 -RehearseCli -BaselineRoot target/baseline-0.1.22
pwsh -NoProfile -File scripts/codex-check.ps1
cargo test --locked -p adapters --lib codex:: -- --include-ignored
~~~

**Historical follow-up.** Subscription-only integration is ready for an owner-run live trial. With explicit authorization, sign in through the official Codex window, bind an eligible agent and preview a synthetic task before confirming one send. Check the returned text, review and usage. No account login, external inference, API credentials or publication were used in implementation. The CLI profile is pinned to 0.177.4. Revalidate the flags and authentication before supporting another version. No unattended Codex execution or Claude subscription connector. Keep Windows Sandbox and the installed lifecycle deferred. The other physical Windows, live deployment, business pilot, licensing, redistribution and signing items in the phase table remain open.

## Codex session controls

**Workspace sign-out.** Added the owner-only `codex-logout` operation with an explicit sign-out confirmation and a verified executable pin. The CLI uses the same workspace home and OS keyring as sign-in. Refuse an in-flight Codex draft, invalidate previously previewed sends and preserve assignments. A synthetic CLI test confirmed that another profile stays signed in and an unsuccessful credential removal is reported. Passed 129 focused Rust tests, strict Clippy and `scripts/codex-check.ps1` on two disposable profiles. No real account sign-out.

**Desktop.** Sign-in opens a five-minute window for checking the CLI. Returning focus to the desktop or making the window visible triggers a check. Checks do not overlap and stop at success, unmount or timeout. A per-workspace marker in session storage allows reopening the panel to resume a pending check. It contains no credentials or account details. Sign-out has a separate confirmation, leaves agent choices intact and refreshes the actual session even on failure. Passed 13 focused React tests with mocked IPC via `pnpm --dir apps/desktop test CodexProvider.test.tsx`, plus type checking and lint. Updated the [operator guide](../providers.md#codex-with-chatgpt-sign-in).

**Windows release 0.1.24.** `scripts/verify.ps1` passed with 303 Rust tests and 233 desktop tests across 30 files. Of four opt-in Rust tests, the Store CLI with an empty home, Windows shortcut and Credential Manager checks also passed separately. The long socket deadline test was skipped. Verified 47 CLI replies, offline demo, workload, native recovery, 0.1.23 to 0.1.24 CLI upgrade with a pending review, installer contents, SBOMs and artifact hashes. No installer was run.

The rebuilt desktop retained the signed-in workspace. After one initial **Check Codex CLI** in the new app session, navigating to Today and back to Settings restored **Signed in with ChatGPT** and **Sign out** automatically. Simulated browser return and sign-out in tests. No live sign-in, sign-out or model request was performed.

| Unsigned artifact under `target/release` | SHA-256 |
| --- | --- |
| agentdesk-desktop.exe | `CD4235C8AAB7148CE6183C3DACF451B534FBAE17F30535F2F83CB896A76AE540` |
| bundle/nsis/Agent Desk_0.1.24_x64-setup.exe | `1F79043E870BFAAA88C834A7651B4F2AE94EDE1AC9230F70DC63B71A8160DE24` |
| agentdesk.exe | `4E74ACEF3CC616BB628EA274E00DF4DA62BFC78DEC35042196F69CD4DDBEA940` |
| agentdesk-team-server.exe | `6CDA09E83072584B7548D550C7CBA68A82282BC6194AD2AC13EEAF42A82EE083` |
| Desktop inside the installer | `177D7A19C284504CD8B3AEDADF5802006B734D05465884641493F4DA2A8D79D9` |

**Drawer dismissal (local 0.1.24 patch).** The shared native dialog accepts outside clicks through `closedby="any"` and the existing cancel handler. During a save it disables dismissal until the result is known. In an isolated Windows build with a separate application ID and a disposable solo workspace, the inner margin kept the Task drawer open. Clicking the backdrop closed the Task and Agent drawers without activating the underlying navigation or row. `scripts/verify.ps1` passed with 303 Rust tests (four opt-in tests skipped) and 233 desktop tests. Rebuilt and inspected the unsigned Windows package. Kept the prior desktop and installer under `target/pre-drawer-0.1.24` and replaced both under `target/release` for the next launch. CLI and server unchanged.

| Updated local artifact | SHA-256 |
| --- | --- |
| agentdesk-desktop.exe | `42D84B776B7099DA740875679698EC3BDE609FAD50D3F3EEF78FD641F9C41448` |
| Agent Desk_0.1.24_x64-setup.exe | `B3F24BF4163010779B7C3B71F17C6E75E9F898A1236AB4D088CF788036FDADCF` |
| Desktop inside the installer | `3FFE4E8E47E7F26002E4B7DC6CDC700164A4D9AEFF8DDEF1FE06258A75472622` |

**Resume here.** The local drawer fix takes effect after Quit and relaunch. The running editor was left open to preserve work. A live sign-in and sign-out round trip still requires an authorized test account. Keep Windows Sandbox and the installed lifecycle trial deferred. Live inference remains owner-approved only.

## CLI-first workspace control

The [CLI and agent guide](../cli.md) is bundled as `agentdesk guide`. The current Rust contract exposes 120 actions, including a team call with 14 operations. Use `commands` for descriptions and fields and `schema` for single-request JSON input. The foreground worker owns registration. Desktop preferences and quit use a separate same-user channel. The [offline walkthrough](../../scripts/cli-walkthrough.ps1) checks preview, replay, dispatch, pending review and zero provider requests. Release tests also check optimized command parsing.

The local release CLI and debug desktop were built separately. This change does not replace the running release desktop or its installer. Check `agentdesk host` before using existing data. An older host can report an unverified contract even at the same package version. Keep clients aligned before writing objective or usage data. Device channel tests use a synthetic handler. Live provider requests, Windows startup changes and external delivery were excluded.

## Multiple skills per agent

The matching Windows release CLI and desktop support [per-task skill choices](../cli.md#let-an-agent-choose-skills). The first assigned ID remains in the legacy field. The engine includes the full assignment on multi-skill profiles and pins every offered revision on each run. Manual and supervised responses may report the methods used. The result is a declaration and cannot grant tools, approve work or change an assignment. The desktop and CLI submit the same operations through the local broker. Existing single-skill records still load.

Back up before upgrading all clients together. Older builds cannot read the extra fields once multi-skill profiles or runs are saved. The local release executables have been rebuilt. The earlier installer is unchanged. Tests use disposable workspaces and an offline provider fixture for a secondary skill selection. Native UI interaction and live model inference were outside this verification.

## Autonomous task selection and internal messages

The Windows CLI and desktop use the same Rust worker for [task selection and team conversations](../cli.md#let-agents-choose-work-and-talk-to-teammates). Each participating agent receives eligible tasks, objective evidence, its current commitments and recent messages. It can ask a teammate a question, reply, wait or choose work and skills. The worker rechecks the choice and saves the claim, messages and prepared work together. Manual decisions require a person or CLI agent. Supervised model requests still require individual confirmation.

Both local release executables were rebuilt together. The installer is unchanged. Verification covered competing claims, stale choices, permissions, conversation delivery, a supervised provider fixture, CLI smoke tests and React controls. A separate local Manual trial exercised the desktop worker through the CLI broker. Native GUI interaction and live model inference remain unverified.

## Codex objective teams

The local owner can [authorize a Codex team](../cli.md#run-a-codex-team-on-one-objective) through the CLI. This is an exception to individual send approval for new selections and the work they initiate. New grants capture the current objective run ceiling and have no hourly expiry. The authorization is bound to the workspace, objective, agents, connections, policy, skill revisions and decision limits. The desktop displays the authorization and can stop selection. Individual drafts still require review before delivery.

The installed Windows Store CLI 0.178.0-alpha.5 passed the restricted feature checks. The live decoder recognizes two pre-turn configuration warnings from the restricted profile. Unknown events, tool activity and incomplete turns still fail closed. Offline tests cover automatic drafting, two-person discussion under a tight budget, connection changes, expiration and interruption. A separate owner-authorized live CLI exercise verified two Codex decisions, a threaded reply, recorded usage and stopping at the objective limit. An earlier interrupted transmission remains uncertain. No live accounts are used by the automated suite.

## Objective run limits

The CLI and desktop can [raise the total run limit](../cli.md#increase-an-objectives-run-limit) for an active objective in place. The owner confirms the new total against the current fingerprint. This preserves run history, evidence, ownership and budget usage. Existing grants retain their limits and expiry. Stopped teams require fresh authorization.

Codex work drafts explicitly request a text-only response based on supplied evidence. When a Codex request needs reconciliation, the engine can report a sanitized failure category in the run text. The transmission remains uncertain and the worker does not resend it.

## Agent-created follow-up work

An explicit [Codex team grant for creating tasks](../cli.md#let-agents-propose-their-own-follow-up-work) allows a participant to define a bounded internal task for itself when the backlog lacks suitable work. The original grant remains limited to existing tasks. The desktop indicates which active agents have this permission. Offline tests cover denied creation, duplicate titles, changes during selection, atomic local claims and pending review of the resulting draft.

The runtime omits the final synthetic offline exercise from exact built-in skill snapshots for both single and multiple skills. The complete skill stays available for inspection and revision verification. Imported skills are unchanged. Existing runs retain their original inputs and need independent review if they cite a sample as a fact.

## Objective capacity

The planner, Rust worker and desktop now use the remaining objective run budget for agent work without imposing a separate limit on accumulated steps. Older objectives keep their existing IDs, assignments and usage. Delegation still checks whether the proposed agent runs fit. A selection reserves space for the task it may start. Workspace limits, individual authorizations, review rules and deadlines still apply.

Regression tests cover an over-budget proposal that becomes eligible after an increase, delegation past step 32, autonomous selection, reassessment, dependency IDs and desktop controls with two runs remaining. See [increasing an objective's run budget](../cli.md#increase-an-objectives-run-limit).

## Continuing Codex work

The CLI accepts `--limit budget` for shared runs. The worker rotates participants, keeps earlier drafts pending and permits independent work until the authorized ceiling. New grants survive restart. Old timed grants retain their expiry. A later budget increase requires fresh authorization for additional runs. Agent messages use short references scoped to the inbox at selection time and preserve permanent thread IDs. Offline checks cover the budget boundary, restart after two hours, legacy expiry, changes to the budget, message quotas and reply resolution.

The CLI and desktop accept objective budgets above 100 runs within the same positive 32-bit unsigned range as workspace limits. The workspace budget and each team's authorized ceiling still apply independently.

An interrupted Codex request retains its transmission and original charge against the run budget. Other team members continue. Budget-mode participants can recover with a fresh independent selection. Consecutive failures stop the affected participant. Offline fixtures exercise rejected output, invalid decisions, recovery, isolation, and budget exhaustion.

## Objective work and measurement

The shared worker now separates the evidence that warrants a run from the full context that validates a claim. A peer message can trigger one alignment decision per participant while evidence and opportunities stay unchanged. Further messages remain available as context. Pending drafts do not trigger more experiments by themselves. A final pair of runs can fund a choice and the resulting work. The CLI and desktop report planning, selection and work separately from completed assignments and measured outcomes. See [Do, measure and align](../cli.md#do-measure-and-align).

Offline tests cover a reply loop across restart, unchanged and changed measurements, review decisions, reopened tasks and work with two remaining runs. A disposable CLI exercise with ten Manual agents sending updates in a ring settled at 20 decisions with all ten agents still enabled. Changing the measured value started another decision. The earlier build was still choosing when the exercise stopped at 40 replies. These results test scheduling with scripted inputs. They do not measure business impact or provider behavior.

## Objective lead decisions

The optional [lead grant](../cli.md#give-the-objective-lead-decision-authority) lets the designated lead make a reversible local assignment to one authorized teammate. Recipients stay on standby without independent selection runs. The worker binds the lead, recipient, task, connection revisions and original objective ceiling. Offline fixtures cover restart, approval boundaries, revoking either party and refusing delegation through an unrelated grant. Earlier team grants retain their original scope.

## Embedded Obscura browser

Human and authorized agent navigation now share public HTTPS access across sites. The configured origins still constrain profile start URLs, identity checks and reviewed writes. Existing browser grants require reauthorization.

The [embedded browser](../browser.md) adds a Browser page, Browser profiles in Settings and `browser` CLI commands. A person signs in inside the desktop. An authorized agent continues in the same tab through the execution harness with typed read, interact and one-use write steps. Profiles, grants and sanitized observations live in the workspace record without a schema change. Live tabs, frames and input stay in host memory. Session data lives in a private per-user folder under the data root with an operating-system lock per profile.

The adapter starts one pinned, digest-checked engine per profile at low integrity inside a single-process job, talks CDP over an authenticated loopback WebSocket and routes all traffic through a proxy that permits public HTTPS browsing and refuses internal addresses. The engine source is vendored in `third_party/obscura`: Obscura `v0.2.9`, commit `96b49561f5682443c560bd602829360d81b7b25f`, with one changed file. It builds into a separate program. `scripts/package.ps1` bundles that program and compiles its digest into the app. `third_party/obscura.sha256` pins every vendored file for the source review.

Real-engine tests on Windows cover manual sign-in with streamed input, same-tab takeover, restart with a reverified session, expiry, crash recovery, profile isolation and refused destinations. They run only when `AGENTDESK_OBSCURA_EXE` names the built engine. Engine tests against a fake page cover control generations, pause, takeover, revoke, wrong or expired accounts, competing processes, injected page text, a write sent once with readback, a crash after the site accepted a write, and a missing engine. Desktop tests cover the panel and settings. The fake-page tests are not evidence about the engine.

Open items: the license texts of the engine's dependencies are not collected for the installer, a packaged installer with the bundled engine has not been built and tried, session data is not encrypted at rest, low-integrity isolation still permits file reads and direct sockets after an engine exploit, writes are authorized from the CLI only, and a native Windows walkthrough of the packaged desktop has not been performed.
