# Activity history

Open **Activity → History** to inspect workspace events. Each row includes a correlation ID, UTC timestamp, action, actor and workspace version. Select a row to inspect it. Use **Older**, **Newer** and **Latest** to move between pages of up to 100 events. The filter applies to the current page. Today shows a recent subset. Switch back to **Activity** for run details and results.

## What the controls affect

The local owner can expand **History settings**. The default window is the most recent 1,000 events within 30 elapsed days. Set a limit of 1–5,000 entries and 1–3,650 days. Both apply at once. The date boundary uses elapsed 24-hour periods. A changed workspace version invalidates a pending request, so check the latest history before confirming again.

* **Export history** writes the visible window across all pages, independent of the current text filter. The result gives the path of a new UTF-8 JSON file in the application data directory. Its metadata includes actor IDs and action names. Task bodies, prompts, run outputs and receipts are excluded. Protect exported files as private plaintext.
* **Clear visible history** requires the workspace ID and an explicit confirmation. The next visible event records the clear. Earlier entries stay hidden across restarts, backup restores and duplicate event delivery.
* **Recover history** shows prior events again within the current count and age limits. Increase those limits before recovery if needed. The recovery itself appears as an event.

Activity views and exports mask actor and action fields containing recognized credential markers. A sensitive correlation ID appears as `redacted-event-` followed by its workspace version, so two events remain distinguishable. If the workspace ID itself matches a marker, the export masks the workspace value and uses `redacted` in the filename. The original workspace ID is still required for confirmation. These checks are heuristic. Review files before sharing and rotate any exposed credentials.

These settings govern the display and its bounded SQLite projection. They do not erase the underlying audit log, shrink the database, remove exports, cancel work, or change runs, decisions or receipts. Every control change records an actor, action, timestamp, correlation ID and workspace version. For export, the audit entry records the request before writing the file. Check the returned path to verify success. The source audit persists independently of the visible window.

## Try it with disposable data

Use the following in a fresh PowerShell session after building the CLI. The example creates an isolated demo, exports its history and demonstrates a reversible clear. All mutating controls require a fresh version and an explicit workspace confirmation.

```powershell
$env:AGENTDESK_DATA_DIR = Join-Path ([IO.Path]::GetTempPath()) ([guid]::NewGuid().ToString())
$cli = '.\target\debug\agentdesk.exe'
& $cli demo init --template solo --workspace trial
if ($LASTEXITCODE) { throw 'Demo creation failed' }
function Invoke-ActivityTrial {
    & $cli --workspace trial action @args
    if ($LASTEXITCODE) { throw 'Activity action failed' }
}
$settings = Invoke-ActivityTrial activity-settings | ConvertFrom-Json
Invoke-ActivityTrial activity-config days=14 entries=500 confirm=trial "version=$($settings.version)"
$settings = Invoke-ActivityTrial activity-settings | ConvertFrom-Json
Invoke-ActivityTrial activity-export confirm=trial "version=$($settings.version)"
$settings = Invoke-ActivityTrial activity-settings | ConvertFrom-Json
Invoke-ActivityTrial activity-clear confirm=trial "version=$($settings.version)"
Invoke-ActivityTrial history
$settings = Invoke-ActivityTrial activity-settings | ConvertFrom-Json
Invoke-ActivityTrial activity-recover confirm=trial "version=$($settings.version)"
Invoke-ActivityTrial history
Remove-Item Env:AGENTDESK_DATA_DIR
```

For another page, pass the previous page's last version to `action history before=<version>`. Version values are decimal strings.

## Verification

`cargo test --locked -p engine --test activity --test upgrade` covers SQLite retention, duplicate delivery, version conflicts, workspace isolation, export contents, recovery, decision preservation and the version-one upgrade. `pnpm --dir apps/desktop exec vitest run --environment jsdom src/ActivityHistory.test.tsx` checks pagination and confirmation.
