# Operating the local desk

## Upgrade an existing desk to 0.1.24

Version 0.1.24 adds automatic status checks after ChatGPT sign-in and a [workspace sign-out button](providers.md#codex-with-chatgpt-sign-in). It retains schema 12, workspace data and per-agent Codex settings. Quit the old desktop and stop old headless workers before upgrading the CLI and desktop together.

Version 0.1.23 adds [subscription drafting through Codex CLI](providers.md#codex-with-chatgpt-sign-in) without changing schema 12. Quit the old desktop and stop old headless workers. Update the desktop and CLI together before creating a Codex connection. Older clients do not support the new runtime or the additional executable identity field. Existing agents keep their chosen runtimes. Sign-in and assignment are opt-in.

Version 0.1.22 keeps schema 12. Quit the old desktop and stop old workers before updating all clients together. The skill editor checks the reviewed digest on export and keeps source information separate for identical packages. Older clients may reject the additional source metadata or omit these checks. Check the [skill source guidance](skills.md) if a legacy origin appears as Unknown. Automatic archival increments the note revision. Refresh any open edits. Restarting the team server drops outstanding device leases. Read the current tasks before requesting another.

Version 0.1.21 adds [portable workflow drafts and restrictions](planning.md#copy-a-workspace-definition) without changing schema 12. Earlier clients cannot read the new workflow draft status. Update the desktop, worker, CLI and team server together before importing a version 2 template. Keep the pre-upgrade backup for rollback.

Version 0.1.20 keeps schema 12 and adds scoped editor reads. Update all clients together so the desktop can use the new member and schedule choices through an existing broker. Quit the old desktop and stop old headless workers before launching this build.

Version 0.1.19 stores handoff chains and the last eight superseded drafts per run. Backups include those drafts. Earlier clients can reject the new message fields or lose review history. Older handoffs remain readable. Start a new chain for them because their original sender and links are unknown.

Version 0.1.18 adds optional input and output token counters, skill assessment evidence and billing reference hashes. Opening these workspaces in an older client can lose that evidence, re-enable an unreviewed revision or permit a repeated charge reference. Older records with no new fields remain readable.

This release keeps schema 12. Older versions do not enforce [publisher trust and revocation](publishers.md#workspace-publisher-keys) and can lose those settings on save. Keep the desktop, CLI and team server on the same release. A workspace begins requiring signed archives when its owner first trusts or revokes a publisher key.

Pause dispatch and let active work settle. Use the existing CLI to run `backup` for each workspace and keep the backup files private. Stop the headless worker, use Quit in the desktop and stop any team process using the same data. Keep an offline copy of the closed data directory before changing versions.

Use the new version for every process accessing that directory. Run `doctor` and check for schema 12 and healthy storage. On first open, schema 12 indexes active runs, the latest successful evidence per role, open attempts and scheduled run IDs. It leaves draft text, work history and ledger entries in place. The engine can reopen both the Git and historical Windows builds of migrations 1 and 5 without rewriting stored checksums. Schema 11 adds an index that locates handoffs for a task. On upgrades from versions before 0.1.12, schema 10 also indexes message IDs, positions and acknowledgement status for existing workspaces in row storage. Upgrades from versions before 0.1.10 index existing charges by outstanding status, settlement month and agent. Upgrades from versions before 0.1.9 also index attempt records by run and attempt number. Upgrades from versions before 0.1.8 also index pending or manual runs, failures and unread messages. Upgrades from versions before 0.1.7 also build task summaries and indexes for run and field lookups. Allow time and free disk space for this one-time step. Inline workspaces still switch to row storage on a successful large write. Verify pending reviews and schedules before resuming. Never point an older binary at the upgraded directory. To roll back, use the matching old binaries and a separate copy of the pre-upgrade data. Later changes will be absent from that copy.

## Try a task

Create a dedicated demo. In Today open DEMO-1. Preview shows the runtime, role, task and reviewed instructions before dispatch. When another client edits or claims the task, the open detail refreshes and retains unsent handoff text. Preview again after a workspace change to review the current instructions.

![Desktop task preview](screens/preview.jpg)

The Inbox badge includes all unread handoffs and decisions that need your attention. Today highlights the highest-priority decision. Once the decisions are cleared it shows the first unread handoff. Inbox shows decisions first, followed by unread handoffs and then acknowledged handoffs. Use the page number to jump through long histories. Acknowledging a message keeps it available in the archive and in search. Open a review to inspect the draft, attempts and supporting evidence.

Run now creates one receipt. The tray worker handles queued work. Open Inbox to inspect a draft, request changes, reject or approve it. Edits create a new fingerprint and a 24-hour review window. A receipt records an action performed separately by a person. Keep proof and do not assume approval means delivery. A relaxed [approval mode](providers.md#approval-mode) can send and approve without asking, but it never delivers.

![Review of the exact offline draft](screens/review.jpg)

Choose Blank to start from scratch. Create a skill, approve its digest, then create an agent in Agents. Human seats in Organization are records only. Use a separate verified team enrollment for shared access. Choose Manual for a real handoff. Create work, claim it for that agent and preview it. Copy only authorized input from the manual run to the chosen destination. Enter the returned plain-text result, review and decide. Any provider costs and terms are the operator's responsibility.

![Organization chart in a maximized Windows window](screens/organization.jpg)

## Inspect a run

Open **Activity** to browse the latest runs first. Use the page number to jump through long histories. Each row shows the matching attempt when available. Open a row to inspect retries, the result, destination, transmission evidence and the review fingerprint. Reviewed skill evidence follows the binding recorded for the run.

An active run follows worker updates until its result is ready. The review panel then holds that version so a later edit cannot replace the text under review. If the panel reports a stale read or the decision fails after a concurrent edit, close it, reopen the run and review the current result before deciding. A decision does not send anything externally.

## CLI

See the [CLI and agent guide](cli.md) for machine-readable command discovery, JSON Schema, workspace pinning, objective delegation, usage reports and automated recovery checks. Run `agentdesk host` before using an existing workspace.

Use a fresh shell and isolated root. Stop on any error. All actions accept --json. The CLI returns 0 on success, 1 for an application error and 2 for usage errors. Read the JSON message before retrying.

```powershell
$env:AGENTDESK_DATA_DIR = Join-Path ([IO.Path]::GetTempPath()) ([guid]::NewGuid().ToString())
cargo build --locked -p agentdesk-cli
$desk = '.\target\debug\agentdesk.exe'
& $desk demo init --template solo --workspace demo
$w = @('--workspace','demo')
& $desk @w agent list
& $desk @w skill list
& $desk @w schedule preview --date 2026-10-25
& $desk @w run preview --agent cpo --task DEMO-1
& $desk @w run start --agent cpo --task DEMO-1 --runtime demo --key first
& $desk @w worker once
$inbox = & $desk @w inbox list | ConvertFrom-Json
$r = $inbox.reviews[0]
$r.text
# Only after review
& $desk @w action decide "id=$($r.id)" "fingerprint=$($r.fingerprint)" decision=approved
& $desk @w brief
& $desk @w logs
& $desk @w backup
```

Use `action NAME field=value` for the same bounded use cases as the desktop. For multiline text pipe a JSON object of string fields into `action NAME --stdin`. Never include credentials. Examples assume the variables above.

```powershell
& $desk --workspace studio action init template=blank
& $desk @w action agent id=editor name=Editor manager=owner role=Editor kind=agent runtime=manual status=active skill=brief
& $desk @w action task id=W1 title=Proofread criteria=Clarity
& $desk @w action claim task=W1 agent=editor
& $desk @w action handoff task=W1 agent=cto text=Check
& $desk @w action release task=W1 agent=cto
& $desk @w action history
& $desk @w action budget limit=200
& $desk @w pause-all
& $desk @w resume
```

Use `run cancel --id RUN`, `action result id=RUN text=Draft`, `action edit id=RUN destination=Audience text=Correction`, `action receipt id=RUN fingerprint=HASH text=Proof` and `action complete task=W1 agent=editor` where applicable. A task must be claimed by the named participant. Inspect `action state` for IDs, skill digests, timestamps and current status. `action history before=VERSION` reads up to 100 audit records. `action export-template` returns JSON text, reimport via init with definition as a JSON string field.

## Skills and memory

Start with examples/brief/SKILL.md. Include a lowercase hyphenated name, a description and a Markdown body. In Skills choose an explicit local folder containing SKILL.md, including a selected package inside .agents/skills or .claude/skills. For CLI use `action skill id=second "path=C:\Approved\brief"`. Review text, references and scripts in the source folder. Use `action review-skill id=second digest=HASH` to activate a revision. Edit the agent with all its fields and skill=second. Distinct IDs allow identical package names. Roll back by reviewing a previous digest, restoring the corresponding files first. The app saves new package bytes and validates the reviewed digest. See [skill packages](skills.md). It never executes imported scripts. Tool requests, links and oversized packages are unsupported.

Use Memory for short notes without credentials or personal data. Private notes stay out of role inputs. Active shared and corresponding role notes can appear in the preview. Archive notes before removing them. Previously generated drafts and backups can retain copies.

## Time and recovery

Use Schedules to save a disabled rule, inspect the next three starts, then explicitly enable. An empty task creates a recurring routine. Otherwise choose a task already claimed by that agent. Use one test role first. See planning.md for DST. The monthly UTC limit counts starts, including failed attempts at generation. See [operator-entered spending limits](spend.md). External provider costs remain unknown. An optional loopback service may relay requests to a paid endpoint. Review [provider modes](providers.md) before connecting.

`worker start` runs in the foreground. In a second terminal select the same data root and workspace for `worker status` or `worker stop`. Stop ends that headless loop. The tray can still process work. Pause-all blocks new dispatch. Emergency cancels active work as well. Resume only after checking Activity. If the machine slept, review missed events and re-run important work explicitly. On Windows the worker status checks a process-held lock. A new host can take over after a crash. See [worker transport](broker.md).

Data lives in %LOCALAPPDATA%\AgentDesk unless AGENTDESK_DATA_DIR is set. Use an absolute private local directory. Backup emits a private plaintext file and ID. To restore into the same workspace use `action restore id=BACKUP_ID confirm=demo` with its exact slug. Restore saves the previous state, clears grants, stops pending work and pauses scheduling. An in-place restore keeps denials from both states and advances the policy version. It retains the configured live spend ledger and holds, uses the stricter run limit, and keeps the higher run count for the same month. Elapsed schedule slots are skipped. Refresh the workspace, review access and regrant before resuming. Keep the whole directory private. For complete recovery, quit all writers before copying the entire directory. To remove local data, back it up, quit every process and remove only that verified directory manually. Uninstalling the app is separate.

If doctor reports a storage problem check access, free space and database integrity in an isolated copy. For a conflict refresh state and re-check the specific action. Retry the original run request with the identical key and fields. In development, wait for the local Vite server on port 1420 before reloading. The packaged app uses embedded assets.

To resolve a charge from a verified statement, see [Reconcile a verified statement](spend.md#reconcile-a-verified-statement). The statement must match the workspace and original accounting month. Pending estimates alone cannot finalize a cost.

## Editing limits from multiple clients

In Settings, open Access and limits. The monthly run count shows the persisted limit. An untouched input follows changes from the CLI or another client. An unsaved edit stays in the input until the stored limit matches it or you leave the screen. Check the current value before saving a different draft.

## Access policy

In Settings, choose Permissions and a workspace, agent, task or skill. Clearing a box restricts that action. All scopes must allow it. Restoring one box leaves other restrictions in force. A checked box alone never registers a provider, authorizes a Git commit or turns on a schedule. Manual and demo are separate. New Git tickets and supervised sends require explicit owner action. Team grants are independently verified by the service.

For CLI changes get the current policy version from action state. Field names and capability labels are case sensitive. An outdated change fails and must be reviewed again.

```powershell
$view = & $desk @w action state | ConvertFrom-Json
& $desk @w action permission scope=agent id=cpo 'capability=Shared memory' allow=false "version=$($view.policy.version)"
if ($LASTEXITCODE) {throw 'Policy changed or permission rejected'}
```

A UTC review date excludes memory from new context on that date and archives it on a worker tick. A note change cancels pending runs that referenced its old revision. Existing historical artifacts may still contain previous input. Review private backups and never put credentials in memory. An archive date is not a permanent erasure deadline.

## Local settings and oversight

Use [Windows controls](desktop.md) for a show shortcut or sign-in startup. See [retention and export](memory.md) for notes and [history settings](activity.md) for activity. The [preset library](presets.md) includes role-specific checklists. The [Outbox report](pilot.md) compares two delivery windows without publishing.

## Optional integrations

For a reviewed, import-free .wasm draft provider, use [Restricted local module](restricted.md). A separate one-use grant can cover the next start of a specific Manual schedule. It cannot authorize HTTP access. A separate [MCP echo test](mcp.md) is available only for operator-configured destinations.

Use the separate [team enrollment procedure](team.md) for a shared service. Settings supports private appearance preferences, the local Git ticket workflow, explicit connection setup and optional team requests. Keep the desktop running during supervised operations. The operating system user controls all personal workspaces in one root. Isolate different trust domains with separate Windows accounts.

## Navigate large workspaces

Use **Next page**, **Previous page** or enter a page number and press Enter. Each view shows up to 50 records per page. The range tells you where you are in the filtered results. Use **Back to page controls** after the last visible row to jump directly to the page number.

A workspace search spans sections. Changing a filter or view starts at the beginning. When records disappear the view moves to the last available page. Work boards and organization charts show a slice of the selected records. Counts, review totals and pilot summaries still cover all matching data.

For long task and agent selectors, filter by ID or type the complete ID to bring a specific match into view. Filtering alone preserves the current choice. Select a different option explicitly before saving. See [paged workspace reads](commands.md#paged-workspace-reads) for the equivalent CLI operation.

### Find a record

Press **Ctrl+K** and type part of a name, task ID, note or message. Results are grouped by section. Search ignores letter case and treats punctuation literally. An accented letter still differs from its unaccented form. The search covers current record values. Use Activity history for audit events.

Open a result to fetch its details. If another action changes the workspace during loading, refresh before continuing. When editing a note, the editor keeps the revision you opened so a background refresh cannot silently replace more recent changes. See [indexed workspace reads](commands.md#indexed-workspace-reads) for the CLI and technical limits.

### Hand off a task

1. In **Work**, open an unfinished task and expand **Hand off**. Check **Sender**. This is the current assignee, or `owner` for unassigned work. The workspace owner initiates the transfer.
2. Select an active human or agent as **Recipient**. Enter the **Proposed action** and an optional due date. Use **Evidence references** for document IDs or links the recipient is allowed to see. Keep credentials out of the message.
3. Leave **Override acceptance criteria** blank to use the task criteria, or specify criteria for this handoff only. The limits are 2,048 UTF-8 bytes for references and 4,096 for criteria.
4. To continue the latest linked message addressed to the current assignee, review it and choose **Continue this handoff chain**. Otherwise the transfer starts a new chain. A chain can contain eight messages. Each task allows twelve handoffs in total, including acknowledged messages.
5. Choose **Hand off**. The transfer and unread Inbox message are saved together. If the task or selected parent changes while you are writing, check the updated details. **Use current task and clear chain selection** keeps the draft text and recipient. Select the chain again if appropriate.

In **Inbox**, open **Message details** to inspect the message ID, correlation ID, previous message ID, depth, evidence and criteria when available. Older messages can lack these fields and a recorded sender. Search by correlation ID to find related messages, or by recipient ID to find current and past assignments. **Acknowledge** records the acknowledgement and moves the message into the acknowledged group. It stays searchable.
