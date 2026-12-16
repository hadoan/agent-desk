# Local candidate 0.1.18

- Require a separate owner assessment for skill proposals with an expected outcome. Keep the example answer, verdict and rationale with the proposed revision.
- Match a verified local statement against existing spending holds and inspect the entire batch before recording it. Preserve unknown amounts and detect reused references. Input and output token counts now survive independently.
- Refresh the workspace list after CLI creation while preserving the active company and unsaved setup fields.
- Exclude blocked workflows from actionable decisions, badges and alerts. Preserve the recorded steps for inspection. Localize workflow and Git recovery messages in German and Vietnamese.
- Broaden credential detection for structured memory, exports and UTF-16 skill assets. The checks are heuristic. Keep backups private.
- Schema 12 remains current. Back up before upgrading all clients together.

# Local candidate 0.1.17

- Advance ordinary schedules, cancel work, record manual results, edit drafts and save delivery receipts without loading unrelated history on eligible workspaces.
- Save workflow gates and their linked task, handoff and review changes together. Preserve approval fingerprints, current permissions and the original source of evidence.
- Let the local owner trust or permanently revoke publisher fingerprints. The first decision requires trusted signatures for future archive imports in that workspace. Existing assignments and reviews remain active.
- Expand German and Vietnamese labels for scheduling, filtering, local runtimes and import errors. Check static translation coverage in the frontend suite.
- Keep schema 12. Upgrade every process together to preserve the workspace publisher policy.

# Local candidate 0.1.16

- Create runs, lease and complete offline attempts and record review decisions without loading the complete archive on eligible workspaces. Schema 12 adds four indexes. Back up before upgrading all clients together.
- Prevent a buffered HTTP response from returning a draft after cancellation. Exercise long streams and response limits with offline fixtures.
- Mask recognized credentials in activity labels and export filenames. Refuse skill exports containing recognized credentials.
- Improve keyboard focus, large text, forced colors and reduced motion. Expand German and Vietnamese labels for run review and diagnostics.

# Local candidate 0.1.15

- Refresh a warm global search after a new run, retry, draft edit or review decision. Keep current attempts and transmissions with the matching page.
- Recheck owner-visible metadata and spending. Rebuild when visibility or record identity changes invalidate the cached results.
- Open databases created with either historical final newline in migrations 1 and 5. Preserve stored checksums. Schema 11 remains current.

# Local candidate 0.1.14

- Keep global search current when a handoff changes a task and appends a message. Preserve prior review evidence, note masking and unread-first ordering.
- Use one transaction for task assignment, the new message, the Inbox summary and the audit record on eligible workspaces. Keep the existing workflow and unfinished-attempt checks.
- Back up before upgrading all processes together. Schema 11 indexes handoffs by task.

# Local candidate 0.1.13

- Index typed tasks, runs and messages after owner-view masking. Cold global search creates JSON maps only for selected history rows.
- Acknowledge one handoff in eligible normalized workspaces and update its cached search entry. Keep unread-first ordering, Unicode matching and selected review evidence.
- Keep schema 10, the complete snapshot format and command contracts unchanged.

# Local candidate 0.1.12

- Load one unread preview for Today. Count every unread handoff for the Inbox badge and keep reviews ahead of messages.
- Page handoffs using a compact index. Read unread IDs only for opted-in notification baselines and changes. Preserve the complete overview for existing clients.
- Upgrade all processes together after backing up. Schema 10 builds message summaries on first open.

# Local candidate 0.1.11

- Page Inbox decisions and handoffs together. Keep unread messages first within handoffs and preserve acknowledged messages in search.
- Read at most 50 message bodies per unfiltered handoff window on normalized storage. Filter messages without loading run history.
- Keep the existing complete Inbox response and review evidence. Reuse schema 9 with no migration from 0.1.10.

# Local candidate 0.1.10

- Read outstanding liabilities and current settlements for Activity, run reviews and other owner windows. Keep inherited role limits for agents with only historical charges.
- Index just the runs for a cold Activity filter. Workspace search reads searchable collections and both paths retrieve attempt and transmission evidence for the visible hits.
- Keep a search index available while Today refreshes or a review opens. Verify the workspace revision again before attaching evidence.
- Build the ledger indexes in schema 9. Back up existing workspaces and upgrade all processes together.

# Local candidate 0.1.9

- Open unfiltered Activity pages and individual runs without loading unrelated history in normalized workspaces.
- Keep the matching attempt and transmission on each list row. Open the run for all attempts and reviewed skill evidence.
- Freeze the result and decision fingerprint when a live run reaches review. Reject replies for other runs and show stale-read errors.
- Build the attempt index in schema 8. Back up before upgrading all processes together.

# Local candidate 0.1.8

- Load only actionable run and message bodies for Today in normalized workspaces. Keep older decisions visible when later runs supersede failures.
- Build three partial indexes on first open with schema 7. Back up before upgrading all processes together.
- Update dates as soon as the display language changes and localize worker and handoff activity in German and Vietnamese.

# Local candidate 0.1.7

- Reduce cold reads for Today, task details and unfiltered Work pages in normalized workspaces.
- Build a compact task summary and run and field indexes in schema 6. Back up existing data and upgrade all processes together.
- Refresh the open task when another client edits or claims it. Preserve unsent handoff text and discard stale previews.
- Keep the existing command and backup formats.

# Local candidate 0.1.6

- Introduce Agent Desk by Corely in setup, the sidebar, Settings, CLI help and Windows packaging.
- Add the website and GitHub repository to project metadata and release inventories.
- Keep the Agent Desk product name, application identifier, `agentdesk` executable and schema 5 unchanged. Apache-2.0 remains proposed.

# Local candidate 0.1.5

- Hydrate large workspaces in ordered batches and keep tasks typed until a window or search needs their values.
- Refresh an untouched Settings run limit after changes from another client. Preserve edits until the stored value matches.
- Refresh an outdated list, section or detail by fetching the active overview after a concurrent worker update.
- Reuse the same schema 5 data and response formats as 0.1.4.

# Local candidate 0.1.4

- Store large workspace lists and maps as revisioned SQLite rows. Upgrade on write and keep full workspace backups portable.
- Update individual tasks, controls and cached search results incrementally when the workspace permits it.
- Read Settings and its latest activity event together without loading unrelated task pages.
- Back up before upgrading. Schema 5 requires the new binaries for every process sharing the data directory.

# Local candidate 0.1.3

- Search workspace values through a local, generation-bound substring index.
- Load Today, Work, Activity, Memory and selected records without downloading the complete workspace.
- Load secondary collections on demand and split oversized results into verified parts.

# Local candidate 0.1.2

- Page large workspaces, search results, reports and revision history. Reuse unchanged views during background refresh.
- Filter long option lists and keep the current selection visible.
- Review tracked source files during local verification.

# Local candidate 0.1.1

- Check the actual NSIS desktop payload and rehearse a two-release database transition before a disposable Windows trial.
- Preserve keyboard focus through dialog navigation and failed saves.
- Mask recognized sensitive fields in historical notes, skill examples and new backup copies. See [memory recovery limits](docs/memory.md).

# Unreleased · 0.1.0

First local Windows pilot with offline runs, handoff, review, recurring schedules and a loopback team service. See the implementation ledger for feature gates.
