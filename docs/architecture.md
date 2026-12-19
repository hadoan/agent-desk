# Architecture and decisions

Agent Desk by Corely is architecturally independent of Corely. Its source, build, data directory, authentication, scheduler and provider adapters are self-contained within this project and its declared open-source dependencies. The website and repository addresses are project metadata. Starting the desktop or CLI requires no connection to either address.

The Windows host, CLI and optional team service compose the same Rust engine. The client contract resides in crates/contracts. ts-rs generates the TypeScript models. Planning is an independently testable pure library. Adapters owns external protocols. Desk::at supplies the store and clock, combining bootstrap and kernel responsibilities in the engine for this pilot. Company is a single versioned aggregate per workspace. The [command contract](commands.md) defines closed payloads, typed dispatch keys and nested team operations. The engine converts validated payloads into field maps for existing domain validators and stable request fingerprints. Several business capabilities still share domain.rs. Typed replies and canonical faults are shared across adapters. The typed submit API validates existing JSON projections against the request-specific schema. Further work includes finer repository boundaries and moving additional internal projections to native constructors.

```mermaid
sequenceDiagram
participant UI as Desktop or CLI
participant Desk
participant Company
participant DB as SQLite
participant Worker
UI->>Desk: start(workspace, task, agent, key)
Desk->>DB: read aggregate and version
Desk->>Company: verify source, claim, budget and plan
Company-->>Desk: queued receipt
Desk->>DB: Check generation, persist changes and append audit atomically
Desk-->>UI: run ID
Worker->>DB: claim by version and set attempt deadline
Worker->>Worker: offline generation or handoff
Worker->>DB: fence attempt and save exact draft
UI->>Desk: decide on fingerprint
Desk->>DB: record decision and reviewer
```

## ADR 1 · Local storage

The start command enters execution::RequestRun with a trusted Context. The RunStore port reads a workspace and atomically enqueues a planned run. Concurrent use of the same key returns the winning receipt only if both payloads match. A desktop preview binds the reviewed role, task, input and revision. The scheduler uses the same planning rules inside its slot transaction. Attempt records include a typed RunId and Outcome.

SQLx migrations and WAL avoid a database service. A slug selects one aggregate. Version checks prevent lost updates. Only engine storage writes state. Conflicts require a refresh. Migration 5 separates ordered records and keyed values from the workspace header for larger workspaces. The durable audit records versions and correlation IDs. Migration 4 bounds the [displayed history](activity.md) by age and count. The window reads audit rows until the local projection catches up. A local consumer copies up to 100 audit records per pass to the activity history, with unique correlation IDs. Delivery marks that local copy only. External systems would require separate reconciliation.

## ADR 2 · Recovery and scheduling

Desktop and workers compete through SQLite version checks. One slot advances the stored due time and creates at most one plan. A process stopping after a claim leaves a 30-second lease. Reclaim increments the attempt and fences stale results. Three attempts bound crash recovery. Manual handoffs wait for explicit input. Scheduled work cannot invoke HTTP. Explicit supervised requests use a separate 105-second uncertainty deadline. A missed start at least five minutes old is recorded and skipped. This prevents catch-up bursts. Sleep or shutdown can delay work. Windows clients elect a host and route commands through a [user-restricted named pipe](broker.md). A standalone command uses the store directly under the election lock when there is no host.

## ADR 3 · Provider isolation

Skills describe procedures. Text-only execution rejects requested tool permissions. Local packages are hashed and rechecked, scripts never run. Manual and deterministic adapters are registered. The renderer can request narrowly scoped local Git operations and supervised loopback generation. The [restricted provider host](restricted.md) accepts reviewed, digest-pinned WebAssembly bytes. An empty import table denies filesystem, process, network and environment capabilities. The host can run one reviewed input now or consume a separate exact slot grant. A separate [Windows stdio profile](native.md) admits only one operator-provisioned standalone executable by workspace and digest. A fresh restricted AppContainer, process job, explicit pipe handles and exact review protect each attempt. A failed gate never falls back to ordinary execution. The [Codex subscription profile](providers.md#codex-with-chatgpt-sign-in) is an opt-in Windows exception for text drafts. A workspace-specific CLI home separates account state. The broker binds the model, executable digest, input, policy, run, workspace and expiry into an owner decision. Its initial run waits in the manual queue. Only a separate confirmed command can issue a remote request. A committed attempt fences concurrent sends and crash recovery never automatically reissues the request. A workspace [approval mode](providers.md#approval-mode) can issue that same confirmed command once for a run the owner started under it. It uses the identical preview, fingerprint and fence, and never applies to scheduled, objective or selection runs. The CLI uses its own provider controls and OS keyring. The [Claude Code CLI connection](providers.md#supervised-claude-code-on-windows) uses the same approval and fencing path with a pinned Windows executable and workspace API credential. Its bare mode disables discovery and it runs in a temporary directory with tools disabled. Gemini remains manual. An independently registered [MCP echo connection](mcp.md) requires a Windows credential and a new per-call approval. No provider receives that tool. Arbitrary host execution, URLs and direct filesystem access stay outside the renderer. Enable additional modes only after testing account, destination, policy, cancellation and reconciliation. See providers.md.

## ADR 4 · Team authority

The OS account owns personal state. Changing a role title cannot create a verified reviewer. Team devices use individually enrolled credentials and explicit server-side grants. The Windows client reads a device-specific generic credential and trusts only a manually provisioned public certificate for TLS on loopback. Membership is checked again for each action. A team deployment uses a separate root. See team.md. Future multi-host operation requires authenticated TLS, server-side time and PostgreSQL transactions replacing the SQLite store. Keep dispatch and outbox ownership on that server. Future SSO, mobile, hosted web and registry clients should negotiate the versioned API without receiving local device paths or secrets.

## ADR 5 · Local search and incremental reads

The engine builds a search index lazily from the redacted owner projection. The desktop, CLI and broker share the [window protocol](commands.md#indexed-workspace-reads). This keeps a second copy of private note text off disk. Search never opens imported skill files, starts a provider or sends input outside the local command path. Team clients cannot use the owner projection.

The token represents a workspace, SQLite version, UTC billing month and projection size. It conveys freshness only. Every read still passes actor checks. The store verifies the version before and after each window read. The first request after a write applies compatible task and control changes or rebuilds the projection as described below. Earlier readers may finish computing against an immutable snapshot, but a conflicting writer forces a refresh. One projection is retained per engine, with extra references only while requests are in flight.

The dashboard carries totals and selected records. Lists request a particular range, and record editors request their related evidence. The client joins parts before displaying results. An editor keeps the note revision or manual review evidence it opened. Background reads cannot replace an owner's in-progress edits with a newer version. A generation change drops obsolete list requests. Settings has its own reduced window. Editors needing complete cross-collection joins retain the original paged read.

The index accelerates selective searches and reduces transfers. The full aggregate still determines cold-read and write costs. Benchmark a realistic edit workload before introducing durable derived indexes. Any future persistent index needs its own retention, redaction, restore and corruption-recovery tests.

## Upgrade strategy

Back up before changing versions. Use forward SQLx migrations, preserve earlier migration checksums and test an isolated copy. For downgrade, stop all clients and restore a private copy taken with the older binary into a fresh root. Do not mix a database with WAL files from a different version.

## ADR 6 · Incremental SQLite storage

Keep one workspace version as the concurrency boundary. On a full save the engine chooses row storage at 128 entries across the selected lists (including agents) or a compact JSON size of 256 KiB. These are implementation thresholds. Opening an old database installs migration 5 without rewriting existing workspace bodies. Promotion happens inside a successful write. A smaller restore can return to inline storage and cascade removal of the row layout.

The [storage module](../crates/engine/src/store/records.rs) lists 15 arrays and 20 maps. The header has null placeholders. A manifest records counts, scheduler eligibility and the generation of the last general save. Arrays use positions to preserve order and repeated identifiers. Map rows use field names. Full reads check positions and counts inside one read transaction. Backups contain complete logical records and can be restored independently of these tables.

On a read for an update the engine retains one set of collection SHA-256 digests per Desk. A matching workspace and version allow the next save to skip unchanged collections before starting a write transaction. A cache miss increases work only. SQLite compares the remaining payloads, removes obsolete records and changes the revision only for new or changed rows. A version conflict or failed audit rolls back the transaction.

For a workspace without workflows or unfinished attempts, owner task edits, claims, releases and completions use the existing domain rules with the requested task and agent. Pause, resume, budget and worker controls can update the header alone. Emergency and team commands retain full processing. The scheduler skips hydration only when there are no due entries, review or retention dates, or active or queued runs.

A warm, exclusively held projection can apply the latest task revisions since its version, plus pause and limit changes. The engine updates search entries and summaries, and recalculates page boundaries when needed. A general save, an incompatible generation or an active reader triggers a fresh projection. This preserves immutable views for in-flight readers. Cold loads, complex mutations and complete exports still scale with workspace size. Reordering a list can rewrite its shifted suffix.

## ADR 7 · Cold workspace reads

Use the existing schema 5 primary key to fetch ordered lists in batches of 512 records. Each query starts at the next kind and position inside one read transaction. Validate positions across batches and compare final totals with the saved manifest. A list can span many batches. Maps still aggregate by kind. The batch limit bounds record count, and a single large record can still be expensive.

Decode task JSON directly to typed records. For owner windows, skip the write-side hash calculation and take the task vector out of the aggregate before constructing the redacted projection. Keep the tasks in typed form when computing counts, blocked work, page offsets and exact IDs. A reusable serialization buffer measures transport cost. Convert selected tasks to response objects as needed. The first search still visits all searchable values. Other collections continue through the existing masking and projection code.

This reduces temporary allocations and copying. The full view still scales with workspace size. Cold reads that require the complete projection traverse all rows. Reopening the CLI without a persistent broker loses the projection.

## ADR 8 · Selective owner windows

In schema 6 the engine maintains task identity, position, completion and dependency information separately from full task bodies. The migration backfills existing normalized rows. Inserts and changes use SQLite triggers in the same versioned transaction as the task and audit event. A title-only edit leaves the summary unchanged. Foreign keys remove derived rows on deletion or a restore to inline storage. The normal backup format contains logical data and needs no copy of this summary.

The first implementation used a SQLite expression index. Query-plan inspection suggested a covering scan, but timings and the bytecode showed per-row lookups in the large table. Compact summary rows avoid these lookups. They cost disk space, migration time and additional work when membership changes.

For normalized workspaces, the cold owner path reads a header, checks list positions and counts and obtains workspace spending data in one read transaction. Today reads the first six open tasks and other blocked tasks. Completed IDs still suppress stale failures. Today also reads agents, schedules, flows and posts. ADR 9 narrows run and message reads. A task detail reads matching task and run rows and the agents. Unfiltered Work reads the requested range of up to 50 tasks, clamping an excessive offset to the last page. Counts and dependency scans still scale with workspace size.

The reader checks the version again before delivering a window. A partial projection can serve only its matching generation, view and task ID or offset. A change forces fresh selection. Partial data never supplies an update, backup, complete page or text index. Full projections continue to handle search, filtered lists, other editors and inline workspaces. They retain the existing incremental update path. The shared selection rules and response builder preserve page limits, multipart continuation keys, summary counts and ordering.

## ADR 9 · Dashboard history

Schema 7 adds SQLite partial indexes for unacknowledged messages, runs awaiting review or manual input, and failed runs grouped by task. These indexes store positions and keys. No draft bodies, handoff text or provider data are copied into a separate cache. SQLite maintains membership in the same transaction as the record change and audit entry, including restoration and rollback. Building the indexes adds a one-time migration scan and changing indexed history costs extra write work.

The owner overview unions all review positions with the latest failures of incomplete tasks. A later run of any status suppresses the failure. The check uses the existing per-task index in the same read transaction, with stored position determining recency even when timestamps tie. A pending failed run can remain visible after a successful retry. The window passes the set of currently failed tasks to the projection so the hidden success still suppresses that flag. Selecting by position deduplicates runs that need both review and recovery. The reader decodes the chosen rows in ordered batches of up to 512 and verifies their IDs.

ADR 11 covers the later search path for filtered history and global searches. The comparison tests require identical dashboard fields and stable review order before and after creating the full search index. Work still scales with the number of pending items and failure candidates, and the workspace count checks and spending calculations still run. All decisions use the normal write path and current evidence.

## ADR 10 · Activity and run evidence

Use the normalized list length validated in the read transaction to translate newest-first offsets into ascending storage positions. Clamp an excessive offset to the last page. The shared window builder reverses the selected runs once, even when timestamps tie. The cache key includes the workspace generation, scope and offset or run ID. A partial selection cannot serve a different page, a text query, a write or a backup. A complete warm projection can still serve any of these reads.

Schema 8 adds a partial SQLite index on the workspace, run ID, attempt number and position of attempt rows. It copies no input, draft or receipt text. SQLite updates the index together with the underlying records. The migration scans existing attempts and adds disk and write costs. Backup and transport formats stay unchanged.

Activity probes the index for the visible run and attempt pairs. It reads the corresponding transmissions by key. The details panel instead reads the most recent record with the requested ID, all its attempts in storage order, its transmission, the run's skill binding, reviewed revisions for that binding and the agent connection. Lookups stay in the same workspace and read transaction. The usual spending calculation includes unrelated ledger entries when computing the workspace total. The shared response builder exposes only the applicable role on detail reads. Existing multipart size limits, evidence order and stale version checks still apply.

Normalized reads still validate collection sizes and count tasks. Inline workspaces keep the existing read path.

## ADR 11 · Ledger and search reads

Schema 9 adds three partial SQLite indexes over normalized ledger entries. Owner windows read every outstanding reservation and unknown liability regardless of its age, plus settlements in the UTC month captured for the generation token. The amount and bound remain serialized unsigned integers. The existing Rust ledger calculates totals with 128-bit accumulators, including breach, pause, threshold and remaining capacity checks.

A run detail reads the selected agent's configured limits. If no limits exist, it also looks up one entry for that agent. This preserves the distinction between an agent that inherits workspace limits from historical activity and an agent with no ledger history. A shared key is counted once. The read-only subset cannot enter a save, authorization decision, backup or restore. Ordinary writes and full snapshots still use the complete ledger. The migration adds a scan and extra index storage. Work still grows with outstanding liabilities, current settlements and collection count checks.

On a normalized workspace a cold Activity filter reads only runs as search input. A global search loads the nine primary searchable collections and the skill links needed for results. Both paths use the existing redaction, ordering and Unicode substring logic. Search indexes are ephemeral. One index can serve multiple terms and offsets within a workspace generation. A global index can answer a run filter. A run index cannot answer a global query. A same-generation dashboard poll or detail can use a temporary window without evicting the index. Only the complete and global search projections have enough task data to apply a task delta.

After selecting up to 50 results the reader fetches matching attempts and transmissions for visible runs. It checks the stored revision in that read transaction and again before returning the reply. A concurrent change triggers a refresh. Attempts and transmissions precede related skill metadata in the transport order, preserving byte limits, multipart cursors and complete-projection parity. No linked receipt or attempt text is added to the search index. First use still visits every searchable value in scope.

## ADR 12 · Inbox decisions and handoffs

Use one pager across two reads at the same workspace generation. The desktop already has the overview's complete set of decisions for the badge. It applies the existing deadline order and decision filter, subtracts the matching decision count from each page boundary and requests the corresponding message offset. The handoff window contains at most 50 messages. A page crossing the boundary displays only the required prefix. A generation change invalidates both counts and data. A review still opens the exact run with all attempts and its saved evidence.

Normalized storage validates contiguous record positions. It reads ordered unread positions from the existing partial index. For an acknowledged message at zero-based rank N, start at position N and advance by one for every unread position at or before that candidate. This skips even a long acknowledged prefix without reading its bodies. Fetch the resulting positions in storage order and stably partition unread first for display. Cost still includes collection validation, current spending and the unread positions. An inline workspace retains the complete read path.

A first nonempty handoff query indexes message values. The global search and complete Inbox projections can also serve handoff pages. Only a complete projection or the dedicated Inbox selection can serve the legacy Inbox collection, which includes the latest unresolved failures. It keeps all messages in storage order and selects reviews using the dashboard rules. Retrieve current attempt and transmission evidence for matching runs under the same revision check as Activity search. No new persisted index, schema change or duplicate message store is needed.

## ADR 13 · Dashboard unread counts and alert identities

Schema 10 replaces the partial dashboard message index used in ADR 12. It backfills a compact message summary keyed by workspace and position. Triggers keep IDs and acknowledgement flags synchronized with writes and cascading foreign keys handle removal. No handoff body is copied. The primary trade-off is an extra table and index, plus a one-time migration scan. A read validates the summary count against the normalized manifest in the same transaction. The ordered index on workspace, acknowledgement and position serves arbitrary handoff offsets. SQLite can walk compact entries for a deep offset without sending every unread position to Rust. The reader decodes at most 50 selected handoff bodies.

The dashboard retains the full set of actionable runs, board decisions and task indicators, plus at most one unread message. Rust counts unread membership independently of the preview. React uses that count for the badge, keeps the existing deadline order and shows the preview on Today only when there is no decision. The separate overview still returns every unread message. Full and inline projections select the same preview and totals as the normalized path.

Desktop alerts compare complete identity sets so a new handoff replacing an acknowledged one still generates an alert. The opted-in dashboard adds only IDs, once per changed generation. Unchanged polls and continuation parts can use the regular dashboard on a cache miss. An ordinary dashboard cache cannot supply an alert baseline. Changing the preference starts a new query without reusing the other scope's token. A size-limit failure starts a new version-checked overview, keeping IDs and the first body as parts arrive. The UI publishes the result only after the final part. A transient handoff page leaves a cached dashboard available for polling.

Validation, unread counting and deep offsets still visit compact index entries. Opted-in identity comparisons scale with unread count. First use of a text filter still indexes message values. The global search index and exact run evidence keep their prior boundaries.

## ADR 14 · Search after message acknowledgement

Scoped search over normalized records reads each collection in position order. A batch contains a single kind, so the aggregate can omit the temporary grouping tree. Run and handoff rows stay typed after the owner masking step. Task, run and message fields feed the same scalar index as the generic JSON walker. Exhaustive field patterns make additions to those types visible at compile time. Serialization into a reusable buffer preserves the byte cost for multipart reads. Only selected history rows need JSON maps. Full snapshots and the complete Inbox retain their ordinary row layout.

The index still folds Unicode and checks exact scalar substrings. A small per-field table skips repeated UTF-8 byte trigrams only when all three bytes match. Collisions can cause repeated lookups. The existing posting and fallback rules preserve long-field and short-query matches. No text index is written to disk. A cold search still reads all primary records in its scope. Only visible run hits fetch attempt and transmission evidence under a second revision check.

A normalized owner acknowledgement can use one record when there are no workflows or unfinished attempts. This uses the same workspace eligibility check as task changes, validates the selected ID, calls the existing domain action and commits the payload, revision, message summary and audit together. Repeating an acknowledgement advances the revision and audit without rewriting the unchanged payload. Inline workspaces and cases requiring settlement still use the full aggregate. General writes advance the existing change boundary.

On the next read, the broker can update an exclusively held complete or global search projection. It coalesces task and message changes by position in one version-checked transaction. It applies acknowledgements before task appends move later collections. Index postings reference projection row IDs. Separate display ranks let a single acknowledgement move just the affected range between the two ordered partitions. A batch can reorder the whole message group. The changed rows alone need new scalar postings. The full projection also updates its unread membership, overview and transport boundaries.

A live reader retains its generation. A different workspace, month, page size, incompatible change or invalid patch cannot reuse the old data for a new generation. Header fields, deferred evidence and stale-token checks keep the existing response rules. The desktop and a resident CLI broker can reuse the index. Independent cold CLI processes build their own.

## ADR 15 · Incremental ownership transfers and message appends

Schema 11 adds a partial SQLite index on workspace, task ID and storage position for message records. It stores no message body. The one-time migration reads existing normalized messages. A local owner handoff can now look up the recipient, target task and up to the domain limit of 12 prior handoffs, including acknowledged ones. The selected task and recipient still pass the ordinary domain checks. Inline workspaces, workflows and unfinished attempts keep the aggregate path. Team authority is unchanged.

The read checks workspace bindings and the message tail. The write compares the expected workspace version, writes the claimed task if changed, appends the generated message at the prior count, advances the count and records the audit event. The existing message summary trigger runs in that transaction. A conflict or failed audit rolls back both records. A handoff to the current owner can add a message without rewriting an identical task.

A cached complete snapshot or global search can advance under exclusive ownership. A single transaction reads the final message count and latest changed task and message rows by revision. Positions within the previous message range are acknowledgements. Later positions must form a contiguous suffix with distinct IDs. An appended message may already be acknowledged by the time the reader refreshes. The reader inserts new rows at the end of the message group, including when that group was empty. It patches messages before inserting any new tasks that shift later row positions.

The reader refreshes display order, ranks, relationship links and complete snapshot page boundaries when needed. It shifts postings for later groups and indexes only changed and new scalar values. The new generation is published only after both patches succeed. Invalid changes discard the partial patch. A live reader keeps its old generation. General writes, incompatible workspaces and month changes retain the previous cache invalidation rules. Appending still requires work proportional to the affected rows and indexes. Cold search still reads the primary collections.

## ADR 16 · Global search after run and review changes

A normal run transition can update the task, header, spending, board, attempts and receipts together. Keep the existing aggregate write and its audit transaction. The compact task and acknowledgement read still runs first. Only the normalized global owner index is eligible for the broader refresh. Complete snapshots and partial views retain their existing read rules.

In a single SQLite read transaction verify the generation, manifest and task summary as for a cold window. Read the current header, scoped spending, auxiliary collections and skill links. Use the existing revision index to fetch the latest changed task, run and message at each position, including changes by another client. Compare the auxiliary rows after the usual owner masking. A difference, shrink, gap, incompatible ID or inconsistent count discards the candidate. A concurrent reader keeps its previous projection. Workspace, UTC month, page size and actor boundaries still apply.

Patch messages, runs and tasks in reverse collection order. A run edit updates its searchable fields without changing the display order. An append shifts later row references, rebuilds ordering and keeps unchanged text postings. Display runs newest first. Attempts and transmissions stay outside the index and are fetched at the same revision for the selected page. Detailed review still reads all attempts and the bound skill. This avoids decoding and reindexing the entire primary history. Manifest checks, auxiliary reads and some position shifts still scale with workspace size.

## ADR 17 · Historical migration checksums

Migrations 1 and 5 ended with CRLF on the original Windows build and LF in Git. SQLx hashes the full script. On a checksum mismatch at either version, retry that script once in memory with only its final newline switched. SQLx verifies the full alternative. Leave all stored checksums and previously applied migrations untouched. Reject other changes. The upgrade tests cover both versions independently, mixed histories and unrelated mismatches.

## ADR 18 · Incremental run lifecycle writes

Use the existing normalized SQLite tables. Schema 12 adds partial indexes for live runs in queue order, successful runs by agent and time, unfinished attempts and scheduled membership. It stores no copies of run inputs or drafts. The reader checks manifest counts and positions inside the same transaction as the header. Each scoped transition retains its workspace, version, original positions and counts. Only the dedicated run writer accepts this partial input.

- For an owner request, load the idempotency key, active runs, claimed task and dependencies, role and policy inputs, skill revisions and memory. Each of the first 24 active reports contributes at most one successful result at or before the request time. Break timestamp ties by the latest storage position. The domain still selects the permitted notes, composes the input and enforces the monthly and concurrent run limits. A successful request stores a new run, pin, skill binding, context versions, request key and updated monthly usage together.
- A worker holds the existing workspace scheduler lock. Recheck timed work before offline dispatch. Load active runs, relevant tasks, scheduled membership, context and live attempts. Settle interrupted attempts and commit the new attempt and lease before generation. Re-read the run and lease before committing the result. An expired or superseded lease cannot produce a current answer. Preserve the retry schedule and leave manual output for human action.
- A review loads the selected run, current membership, permissions, scheduled membership and pinned skill. The existing authorization and decision code checks reviewer authority, fingerprint and expiry. Update the run and its reviewer together. An edited draft can receive another decision without increasing the number of reviewer records.

The version comparison, row and field changes, manifest, worker flags and audit entry share one write transaction. Each transition advances the general projection boundary. ADR 16 still applies to cached global search. Inline data keeps aggregate handling. ADR 19 extends the scoped path to workflows and scheduled runs. An unfinished attempt can also require the full request or review path. Due maintenance, supervised recovery and scheduled dispatch retain their original ordering. Ledger holds, receipts, old messages and unrelated run history stay outside the narrow write set. Manifest checks still scan compact counts, and request preparation still reads knowledge and policy inputs.

## ADR 19 · Scheduled runs and evidence settlement

The scheduler selects the first due key in workspace order inside the same read transaction as the run inputs. Use the same slot advancement and authorization logic for both layouts. The version check covers the schedule revision, original due time, budget, replay key, optional routine task and scheduled membership. A blocked or missed occurrence consumes its slot without creating a run. Local execution grants, interrupted supervised work and timed note invalidation retain the aggregate path. A cancelled worker loses authority to finish its leased attempt.

Load the bounded board in order so workflow IDs and revisions remain stable. Collect the tasks and run IDs from active steps and the proposed definition. Read matching evidence, direct dependencies and original bindings in the same workspace snapshot. The planning domain validates the graph and checks authority, digest, expiry and readiness on settlement. A second approval for the same task cannot replace a pinned run. Completion, handoff, approval and invalidation can each advance a workflow revision. Commit the changed graph and primary rows together with the audit event. A narrow task write that skips settlement remains disabled whenever the board has workflows.

## ADR 20 · Local publisher policy

Store the owner-managed trusted publisher map, revoked fingerprints and policy revision in the workspace header. Signature verification is read-only. Trust and revocation require the workspace slug and policy revision. Archive import rechecks the supplied signature against the bytes read for the immutable snapshot. The workspace version guards the interval between inspection and commit. Restoring a backup keeps the destination policy, including later revocations. [The operator guide](publishers.md#workspace-publisher-keys) explains the separate skill activation step and limits of local trust.

## ADR 21 · Local statement matching and skill assessment

A billing preview is a read. Match line references and reservation keys within one workspace and currency. Preserve integer precision. The engine binds the canonical matches and workspace version to the confirmation fingerprint. Recheck all lines at commit. A duplicate reference cannot settle a different reservation. On row storage, read the matching reservations and potential reference conflicts and write only the changed rows. The reference lookup can still scan ledger entries. The normal settlement path retains linked workflow evidence, audit and the optimistic version check. An unfinished attempt can require a full read.

Token counts and costs have different sources. Save known input and output counters independently, even when the other counter is unavailable. Compute the total only when both counters are known and the sum fits. Older aggregate-only counters stay readable. Neither the presence of tokens nor a missing response establishes a charge.

For a proposed revision with an outcome test, the owner compares a supplied answer with the stated goal and records a rationale. Evaluate and activate are separate commands. Approval checks the active base, pinned run and assessment fingerprint. Failed checks remain visible on their original revision. The offline checks never execute imported scripts or contact a model.
