# Version 1 command contract

Start with the [CLI and agent guide](cli.md). Use `agentdesk commands` for the installed build's action list and `agentdesk schema` for its JSON request schema. The [command declarations](../crates/contracts/src/commands.rs) supply the field lists. The first bracket lists required fields and the second lists optional fields. The [team contract](../crates/contracts/src/team.rs) supplies the nested operations. All wire values inside args are strings. Existing hyphenated and underscored action spellings remain stable.

Send one object in this form to `agentdesk --workspace sample --json --envelope request`. The workspace in the request must match any supplied workspace flag.

```json
{"workspace":"sample","action":"claim","args":{"agent":"cpo","task":"DEMO-1"}}
```

The unique action tag selects a closed payload. The CLI accepts the same fields through the documented subcommands or `action NAME FIELD=VALUE`. For JSON, `action NAME --stdin` reads one fields object. Use one source per field. Unknown and repeated fields, missing required keys, nulls and non-string values fail. Raw CLI input is capped at 128 KiB. Command fields are limited to 40 entries and 128 KiB of combined keys and values. The team HTTP body has a separate 8 KiB limit.

The Tauri bridge accepts a typed action and fields from the main window. React receives generated discriminated unions. The broker reads a typed CommandRequest inside the versioned frame. The raw Rust Request remains available to string-map clients and is validated before routing. The engine converts validated payloads into a routing enum and legacy field maps for existing domain validation and stable replay fingerprints. Historical event names and saved JSON remain strings. Each action has a generated response type. Internal projections are checked before leaving the engine.

Authorization is separate. The CLI forwards Quit and desktop preferences to the running Windows desktop over the [device channel](broker.md). An authenticated worker must register through `worker start`, which is excluded from the request schema. The broker explicitly allows supported actions. Team identity and workspace come from enrollment. A recognized action grants no permission, and valid field names do not establish that a value, transition, budget, revision or consent is valid.

## Results and errors

A caller selects the command and its arguments. The [reply registry](../crates/contracts/src/responses/mod.rs) selects the result type. Rust matches every action explicitly. The desktop imports generated Responses and TeamResponses, so the selected command also determines the result of call and useRead. For example, state returns a Snapshot and next returns an array of Start. A successful verification of a publisher produces a PublisherProof. It does not import content. The owner can read `publisher-keys` for the workspace policy and revision. Both `trust-publisher` and `revoke-publisher` require that revision, a fingerprint and confirmation of the workspace slug. See [publisher commands](publishers.md#cli) for examples.

The local broker uses version 1 frames. It checks the response ID against the in-flight request and decodes each result using the original action and any shape-selecting arguments. For example, git-diff list=true expects a change list while a normal diff expects a patch. An empty array from reviews remains a review list. It cannot grant membership, confirm delivery or acknowledge a write. The team server projects a narrower set of fields from private run data. The client checks the selected operation, HTTPS response limits, object shape, version and unexpected credential echoes. Token counts above the safe integer range travel as decimal strings.

The CLI keeps the default bare JSON success payload. Add `--envelope` to receive version, action, correlation and result. The action is the business operation or a CLI projection such as agent-list, logs, inbox-list or worker-once. Correlations identify individual responses, including repeated calls with the same logical run key. Use the durable receipt ID to identify a run across retries. The response reference is not a request key or an audit row ID.

~~~powershell
$cli = '.\target\release\agentdesk.exe'
& $cli --json --envelope doctor
& $cli --workspace sample --envelope action state
pwsh -NoProfile -File scripts/replies.ps1 -Cli $cli
~~~

CLI usage errors exit 2. A rejected operation exits 1. Both write the [versioned fault](../crates/contracts/src/fault.rs) to stderr. Success writes only the payload to stdout and exits 0. Tauri rejects with the same fault shape. The team service keeps its HTTP status and returns the fault as JSON. Each fault has a stable code, reviewed message, version 1 and UUID reference. Match the code rather than parsing the human message. Treat invalid_response and reconcile as uncertain outcomes. Read current state before repeating an operation that may already have taken effect.

| Example code | Operator response |
| --- | --- |
| invalid_fields | Check required and duplicate fields. |
| refresh_required | Reload the affected item and review it again. |
| denied | Check current role, membership and capability restrictions. |
| invalid_publisher | Check the selected file and manifest against an independently trusted public key. |
| invalid_certificate | Check the local workspace, enrolled device and pinned public certificate. |
| budget_exceeded | Inspect the limits and outstanding reservations. |
| offline | Recheck the service and the operation status before resubmitting. |

Unrecognized internal reasons fall back to action_failed. No raw provider or parser diagnostic is included. Generated fault messages and codes are validated before the UI displays a reference. The Rust string-map compatibility methods and internal adapter errors are distinct from this public transport contract.

## Changing a command

Update the Rust contract, explicit routing and domain rules together. Run `cargo run --locked -p contracts` and review the generated TypeScript. Use `cargo test --locked -p contracts`, `cargo test --locked -p agentdesk-cli --test commands`, `pnpm typecheck` and `pnpm test`. The workspace verification script checks binding drift. Keep alternate spellings out of the protocol and version incompatible changes.

## Paged workspace reads

The owner can still request the original full snapshot with `action state`. For large workspaces, request `page_size` from 1 to 100. It counts records across collections, including map entries. Records remain whole. Pages can end early at the 8 MiB data budget. The first page carries the rolling activity window separately. Use the existing history cursor to read older events.

~~~powershell
$cli = '.\target\release\agentdesk.exe'
$workspace = 'demo'
$first = & $cli --workspace $workspace --json action state page_size=100 | ConvertFrom-Json
if ($LASTEXITCODE) { throw 'Read failed' }
$page = $first
$ids = [Collections.Generic.List[string]]::new()
while ($true) {
    foreach ($task in $page.tasks) { $ids.Add($task.id) }
    if (!$page.page.next) { break }
    $page = & $cli --workspace $workspace --json action state page_size=100 "cursor=$($page.page.next)" | ConvertFrom-Json
    if ($LASTEXITCODE) { throw 'Discard partial results and restart the read' }
}
$ids.Count
~~~

Treat `page.next` and `page.token` as opaque strings. Pass the same workspace and page size on every continuation. Page indexes start at zero. Append arrays and combine map keys in order, preserving the first header and its events. A write, restore or UTC month change makes the old cursor stale. Discard partial results on error. A cursor confers no authority.

After assembling a complete snapshot, send its token as `known` on a first-page request to check for changes. When `page.unchanged` is true, keep the complete local collections and refresh only the rolling events. Otherwise restart assembly from the new first page. Never supply both `known` and `cursor`.

The engine caches one owner projection per Desk and checks the SQLite version on every page read. A complete warm projection can apply task and control changes by revision. On a cold read of a normalized workspace, Today, a task detail or an unfiltered Work page can use [selective reads](architecture.md#adr-8--selective-owner-windows). Today uses [history indexes](architecture.md#adr-9--dashboard-history) for pending and manual runs, current failures and unread messages. Unfiltered Activity and exact run details use [indexed attempt selection](architecture.md#adr-10--activity-and-run-evidence). [Ledger and search reads](architecture.md#adr-11--ledger-and-search-reads) use the month in the generation token. Selected pages and details stay scoped to their view and record or offset. Search projections can serve multiple terms and offsets within their authorized collection and version. Full reads use ordered batches and retain typed tasks. See [incremental storage](architecture.md#adr-6--incremental-sqlite-storage). The desktop uses indexed windows for common reads and retains full paging for editors with broader dependencies. Rendering and broker messages are bounded independently. Total resident data still scales with workspace size.

## Indexed workspace reads

The owner can use `state` with a `view` field instead of `page_size`. The two protocols cannot be combined. Each window preserves the typed Snapshot fields, with unrelated collections empty. Inspect `window` before using the data. A partial response must never replace a complete workspace.

| View | Contents |
| --- | --- |
| dashboard | All overview decisions and status rows, plus the first unread message if present. `window.unread` counts all unread messages. |
| dashboard_alerts | Dashboard plus `window.unread_ids` in storage order on the first part of a changed reply. Used for opted-in notification comparisons. |
| overview | Open task count, first six open tasks, blocked tasks, latest failures, pending reviews, unread messages, agents, schedules and the first activity window |
| search | Up to 50 matches across people, tasks, messages, runs, skills, visible notes, schedules, workflows and posts |
| handoffs | Up to 50 messages, unread first and then acknowledged, in stored order within each group. Total and offset count messages only. Read decisions from dashboard or overview at the same generation and open run details for evidence. |
| work, activity, memory | Up to 50 tasks, runs or notes respectively, including relevant list metadata |
| task, note, run | An exact record with related data for its editor. Supply the record ID in `record` |
| roster | Member IDs and kinds, plus reviewed skill IDs. Supply a member ID in `record` to include only that person's grant, assigned task titles and latest run link. Omit it for new and duplicated members. |
| schedule_options | Member IDs and kinds plus task IDs in storage order, including choices outside the first Work page. |
| settings | Permissions, agent and skill identities, task references, active schedules, budgets, ticket and connection context, echo receipts and the latest retained event. Task details are included for active claims and ticket work. |
| inbox, skills, workflows, outbox | A single collection for the selected screen, including pending decisions in the inbox |

All arguments are strings. For the five 50-row views, send a zero-based nonnegative `offset` and an optional `query` of up to 1,024 UTF-8 bytes. The engine filters before slicing. Overshooting returns the last page. The complete `inbox` view retains stored message order, pending and manual reviews, current failures, pending posts, ready human gates and linked run evidence. Secondary collections allow a query but no offset. Dashboard views, overview, Settings, roster, schedule options and details take neither. The following example reads a logical window, including any continuation parts, and collects its matching tasks.

~~~powershell
$cli = '.\target\release\agentdesk.exe'
$workspace = 'demo'
$fields = @{view='search';query='calendar';offset='0'}
$tasks = do {
    $reply = ($fields | ConvertTo-Json -Compress) |
        & $cli --workspace $workspace --json action state --stdin | ConvertFrom-Json
    if ($LASTEXITCODE) { throw 'Discard results and restart the read' }
    $reply.tasks
    $fields.known = $reply.window.token
    $fields.part = $reply.window.more
} while ($fields.part)
$tasks | Select-Object id,title
~~~

Activity returns runs in reverse storage order, with up to 50 per page. Match `attempts` by run ID and attempt number, and `transmissions` by run ID. Their order can differ from the run list. A run detail returns every attempt in storage order, the recorded skill binding and reviewed revisions, the applicable connection and role spending totals when present. A nonempty Activity query can use a run-only index. Workspace search can also satisfy an Activity filter. Linked evidence never becomes a searchable field simply because it appears alongside a result.

`window.total` counts primary matches before slicing. Associated attempts and pins do not count as extra results. For another page, omit `part`, keep `known` and increase `offset` by 50. For an unchanged dashboard, dashboard_alerts or overview reply, keep the old collections and replace the time-dependent events. Send `known` only with a baseline for that view. These views can return a replacement generation. Other views reject stale generations.

A logical window may require multiple transport parts, each with a record budget of 8 MiB. Keep the same view, offset, query and record. Send `known` from the first response and the opaque `part` from the preceding response's `window.more`. Append array rows, blocked and failure IDs, and map entries. Keep the first header and events. Do not display a partial window. Discard inconsistent, repeated or stale continuations.

For dashboard views, count the one preview once in `window.total`. Use `window.unread` for the badge, then add pending or manual runs, pending posts and active workflows with a ready human gate, once per workflow. Latest failures alone do not add to the badge. Retain the alert ID list when polling an unchanged generation. If the ID list exceeds the first part's byte budget, the desktop starts a fresh multipart `overview` and collects IDs while discarding surplus message bodies.

### Editor choices and collection reads

The agent and schedule editors request choices with the dashboard token. The engine blanks fields outside the editor's needs, including input, evidence and result text. These partial rows are for navigation only. Never submit them as edits. Resolve the linked task or run by ID at the current generation before acting. A latest run is the last one appended, including a failed or cancelled run. A clock adjustment cannot reorder these links.

On normalized workspaces, Skills, Workflows, Outbox, Settings, Memory and individual notes read their own collections and required links. Current spending and open-task totals still accompany the reply. Settings keeps all task scopes and historical role membership. Memory filters within the note collection before paging. Finding a member's assignments or last run can still scan rows inside SQLite. An individual skill or workflow editor may need additional cross-collection evidence. The engine rejects stale generations and the desktop discards partial results.

### Search behavior and cost

The first nonempty query builds an in-memory index of redacted owner-visible scalar values. Keys and nulls are excluded. Results follow section order, with newest runs and skills first, pinned notes first and unread messages first. A record appears once even when several fields match. Text is lowercased with special handling for sharp S and final sigma. Accents remain significant. No regex, SQL wildcards or query syntax are interpreted.

Repeated values share storage. The engine uses UTF-8 byte trigrams to narrow candidates, then checks the literal substring. Short queries below three bytes scan the distinct values. Fields above 8 KiB and values outside the 262,144-posting budget use exact fallback matching. The budget limits postings, not total memory. The index lives in the cached projection. Changing workspace, page size, generation or UTC month can replace that projection. A new owner handoff can update the cached global search in place. The recipient, claim and message share a single revision. When a task is already claimed by the same recipient, the new message is still appended. An owner acknowledgement can also advance the existing global search index in place. The message keeps its storage ID, changes its searchable acknowledgement flag and moves to its new display position. When a run starts, finishes or receives a review decision, a cached owner search can incorporate the changed run and its new searchable fields. Only matching runs on the requested page bring back their current attempts and transmissions. Opening a run with an older token requires a refresh. An active reader of the previous revision keeps its original snapshot. A standalone CLI process without a persistent broker cannot reuse a previous process's index. No search database, service or embedding provider is required.

## Workspace templates

The owner can call `export-template` with optional string fields `workflows` and `restrictions`. Only `true` and `false` are accepted. Omit both for the original format. Supply `definition` alongside `template` in `template-preview` to validate a portable document before initialization. See [copy a workspace definition](planning.md#copy-a-workspace-definition) for versioning, removed data and local activation.

## Morning brief and review evidence

Run `agentdesk --workspace demo brief` for one decision and its record ID. The brief ranks live deadlines first, followed by expired and undated items. It includes pending publications, manual results and active unblocked human gates. With no decision pending it shows the first unread handoff. Activity follows the local display policy and counts up to 250 recent changes. Resolved dependencies and superseded failures drop out.

The owner can call `action draft-history id=RUN fingerprint=HASH` with the current run fingerprint. The reply contains the latest recorded decision and up to eight superseded drafts, including their destinations and available reviewer evidence. These records may contain sensitive text. Keep backups private.

Use `action handoff task=TASK agent=RECIPIENT text=ACTION previous=CURRENT` to guard an assignment. Use `previous=` for an unassigned task. Optional fields include `criteria`, `evidence`, `due` and `parent`. Continue only the latest verified chain. A new chain resets depth but still counts toward the task limit of twelve handoffs. Task detail returns the latest twelve in chronological order. The Inbox retains earlier imported records.
