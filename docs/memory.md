# Workspace memory

Open **Memory** and create a note with a stable ID. Record a source and confidence level. Use search to find a note, then open it to edit, pin, review its history or remove it. Only the local workspace owner can perform these operations. The team protocol exposes no memory commands.

| Scope | Use in a run |
| --- | --- |
| Private | Never included automatically |
| Shared | Requires the shared-memory permission |
| Agent ID | Requires that specific agent and the role-memory permission |

For background that every agent should always receive, use the [workspace handbook](handbook.md) instead of a pinned shared note.

Review the exact run preview and destination before sharing any input. A run uses at most eight eligible active notes. Pinned notes come first, followed by recent entries. The combined source and note text is limited to 4,000 characters. An archived, proposed or expired note cannot enter the next context. Updating, pinning or removing a note invalidates live runs bound to its old revision. Automatic archival also advances the revision and keeps the previous note in history. If a change interrupts supervised work, Agent Desk closes the attempt in the same save. Isolated local execution records a failure. A request that may have left the device requires reconciliation before you retry it. A local change cannot recall transmitted data.

Never put credentials, customer records or unreviewed private material in notes. The editor rejects some common credential patterns. It cannot recognize all sensitive data. Deliberately changing a private note to a shared scope makes its current content eligible for future runs.

## Retention and review

**Archive for review** uses the start of the selected date in UTC. **Archive after days** uses elapsed 24-hour periods from the save, from 1 to 3,650 days. If both are present the earlier deadline wins. Saving the editor restarts the elapsed timer. The separate Pin button leaves the timer unchanged. Clear the date and timer fields to disable them.

Eligible content drops out of previews at the deadline, even when the worker is paused. The next unpaused scheduler tick marks due active notes and proposals archived. Pinning never overrides a deadline. To use a reviewed note again, choose active and clear or renew expired limits. Archival retains the original note and history. It does not erase data.

## Propose a summary

Open an existing note and expand **Summary proposal**. Preview the first nonempty line of up to eight active notes in that exact scope. Each excerpt is limited to 224 characters. This is a deterministic local extraction. No model or external service is involved. Review the references and revisions, give the proposal a new ID and save it. A changed input invalidates the preview.

The proposal is an independent copy. Its status starts as proposed and its confidence starts low. Review the source notes again before activation and set an appropriate archive deadline. A subsequent change or removal of a source does not erase earlier copies, exports or historical run inputs. Automatic summaries skip earlier extracts identified by their source prefix.

## Export and removal

Expand **Export scope**, select Markdown or JSON and confirm. The engine writes a new UTF-8 plaintext file in the application data directory and returns its path. Every current note in that scope is included, even archived notes and proposals. Revision history and other scopes are omitted. Markdown treats user text as indented code so links and HTML in the source stay inert. Protect the file and remove it when finished.

To remove one note, expand **Remove note**, type its ID and confirm. The engine makes a private workspace backup first and reports its ID and path. Active memory and that note's revision history are removed. A version marker prevents stale editors from recreating it accidentally. Use a fresh ID for a replacement. Recovery uses the normal workspace restore flow and affects the entire workspace. Backups contain plaintext data. Prior runs, separate notes and exports remain. This is logical removal without secure disk erasure.

## CLI example

In an isolated session with the CLI installed, use an unused workspace ID. Every action accepts string fields. Existing notes require the current version from `action state`. If a version check fails, read the current note before retrying.

```powershell
agentdesk demo init --template solo --workspace study
if ($LASTEXITCODE) { throw 'Workspace creation failed' }
function Invoke-StudyMemory {
    agentdesk --workspace study action @args
    if ($LASTEXITCODE) { throw 'Memory action failed' }
}
Invoke-StudyMemory note id=filter scope=cpo status=active 'text=Confirm filter names.' source=demo confidence=medium retention_days=14
Invoke-StudyMemory note-pin id=filter version=1 pinned=true
$draft = Invoke-StudyMemory note-summary scope=cpo | ConvertFrom-Json
$draft.text
$draft.source
# After reviewing the excerpts, save the proposal.
Invoke-StudyMemory note-propose id=recap scope=cpo "digest=$($draft.digest)"
Invoke-StudyMemory note-history id=filter
Invoke-StudyMemory export-memory scope=cpo format=json
Invoke-StudyMemory memory-file scope=cpo format=markdown confirm=study
```

Use `note-remove id=filter version=2 confirm=filter` only after deciding to remove this example. For private note text, pipe a JSON object of string fields into `agentdesk --workspace study action note --stdin` to avoid shell argument history.

Verify the SQLite behavior with `cargo test --locked -p engine --test memory` and the editor interactions with `pnpm --dir apps/desktop exec vitest run --environment jsdom src/Memory.test.tsx`.

## Historical credentials

The owner view, history, memory exports and new plaintext backups mask recognized credential markers in older notes and skill-check examples. Memory export filenames substitute `redacted` for a workspace ID containing a recognized credential marker. A note with a credential-like identifier is omitted. Masked notes cannot supply context or summaries. A restored sanitized backup cannot recover omitted fields. The original workspace remains unchanged.

The local check recognizes common credential assignments in notes, JSON, headers and configuration files, credentials in URLs and several token and private key formats. Skill export checks also inspect UTF-16 text in either byte order, including files without a byte order mark. A match blocks export of that skill. Files that pass keep their original bytes and digests.

Detection is heuristic. Encoded, compressed or fragmented secrets may pass through. Keep all backups private. Existing databases, earlier backups and exports, past run snapshots and imported files can still contain sensitive material. Rotate any exposed credential. Redaction does not securely erase old copies.
