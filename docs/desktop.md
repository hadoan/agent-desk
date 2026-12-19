# Desktop settings and Windows controls

From the [CLI](cli.md), use `agentdesk desktop settings` to inspect startup and shortcut status. Run `agentdesk desktop shortcut --help` for accepted keys and `agentdesk desktop startup --help` for sign-in settings. Enabling startup still requires interactive confirmation. Use `agentdesk desktop quit` to exit the matching desktop after reviewing active work. All four commands require a running updated desktop under the same Windows account and data directory. Omit the workspace flag. Display preferences and notifications are managed in the window.

Open **Settings → About Agent Desk** to find the project website, source repository, CLI name and proposed license. The addresses are selectable text. The desktop does not contact the sites to display them.

Open **Settings** and use the navigation buttons above the cards to move keyboard focus to a section. **Device** contains light, dark, system and high-contrast modes, plus text sizes from 100% to 200%. Choose English, German or Vietnamese in the top bar. The desktop retains these choices on this device. Workspace content, provider identifiers, filenames and technical evidence keep their original values.

Press **Ctrl+K** to search the current workspace. **Alt+1**, **Alt+2** and **Alt+3** move to Today, Work and Inbox. Press **Esc** to close the menu or detail drawer. Clicking the shaded area outside a drawer also closes it and discards unsaved edits. The drawer stays open while a save is in progress. On narrow windows, open the navigation menu first. The first Tab stop offers **Skip to content**.

Desktop notifications require an explicit choice in Device and Windows permission. A notification tells you to check Inbox without showing the sender, task or workspace. The preference ends on a workspace switch or Quit.

## Check keyboard focus and Windows contrast

Run `pnpm --dir apps/desktop exec vitest run --environment jsdom src/AccessibilityStyles.test.js` to check the stylesheet with simulated media preferences. These checks cover selected controls, focus outlines, large text and reduced motion. They do not measure screen geometry or exercise Windows display settings.

On a Windows test device, check a narrow window and a full-size window at 100% and 200% text. Use Tab and Shift+Tab through navigation, search, pagination and a review drawer. Verify that focus stays visible near the top and bottom while scrolling. With a Windows contrast theme active, the current page and pressed buttons should have double borders. The focused control should also have a separate solid outline. With Windows animation effects disabled, button colors should change immediately.

## Compare draft revisions

Open an individual run from Activity or Inbox and expand **Draft history**. Choose a previous revision to compare its text and destination with the draft shown for review. The comparison highlights the span from the first difference to the last. A single highlighted span can include unchanged words between edits. The panel shows who edited the draft, when it changed, the prior fingerprint and review status, and any recorded decision with reviewer and time.

The workspace owner can retrieve the same evidence with `agentdesk --workspace sample action draft-history id=<run-id> fingerprint=<current-fingerprint>`. Replace both placeholders. If the draft has changed, reopen it to read the new fingerprint. Approvals apply only to the exact draft reviewed. An edit restarts review even if the earlier draft was approved. Restoring a backup keeps recorded decisions as evidence and invalidates outstanding pending or approved drafts.

Agent Desk retains up to eight superseded drafts per run, starting with edits made in this version. Detected credentials and fields over 65,536 bytes are masked in the historical copy. Current drafts and local backups can contain private text. Keep them on a trusted device. Previous drafts stay out of search, dashboard, lists and shared review responses. Use the same app version across clients once the workspace starts storing history.

## Configure a drafting provider

Choose **Settings → Connections**. A provider requires an active Manual agent. You can create one in Agents. Select the runtime, agent and model or SHA-256, review the connection, then confirm. Saving a connection replaces any previous connection for that agent and clears its one-time scheduled module grants.

| Selection | Configuration | Review before execution |
|---|---|---|
| [Windows AppContainer](native.md) | Enter the approved 64-character lowercase SHA-256. The UI shows the expected filename for the current workspace. Place the reviewed executable in the data folder under Diagnostics. | Inspect the exact input and program identity. Run once locally requires separate confirmation. The program can still access some OS and package resources. |
| [Restricted WebAssembly](restricted.md) | Enter the reviewed module’s lowercase SHA-256. | Select the matching .wasm file for each authorization. The standalone interpreter makes no provider request. A future start requires its own one-use grant. |
| [Ollama or LM Studio](providers.md) | Enter a model ID or choose **List models** to query the displayed loopback service. | Confirm the destination each time. A local endpoint may relay data off the device and incur charges. |

For an unscheduled Manual task, open the handoff under **Activity → Supervised drafting**. Review the input, provider, destination, tool access, fee and expiry. Confirm only after reviewing the exact data and intended use. The resulting draft still needs its own review. Disconnecting cancels active supervised work and invalidates pending module authorizations.

To skip these repeated confirmations, choose **Settings → Access and limits → Approval mode**. **Plan** sends the request after you preview and start a run. **Auto** adds a direct **Run now · Auto** button and approves the draft. See [approval mode](providers.md#approval-mode) for what always asks.

## Read costs and limits

Activity uses the provider recorded at execution time, so reconnecting an agent does not change the history. **No provider fee** describes the offline Demo or import-free WebAssembly host. It excludes hardware, licensing and operator time. A Manual handoff does not establish a cost for work outside the app. A native executable or loopback service has an unknown price unless independently accounted for. A configured monetary ceiling blocks unpriced calls.

In **Access and limits**, Monthly runs is a count. The [monetary ledger](spend.md) displays recorded charges and outstanding holds separately. An unresolved amount keeps Total spent unknown, even when confirmed charges are zero. Choose the currency carefully before creating a ledger. Enter limits as whole minor units. For example, enter 250 for EUR 2.50 or 250 for VND 250. Configure the workspace first, then select an agent to adjust that role’s limits.

## Windows options

Open **Settings → Preferences → Windows controls**. Both integrations start off. They apply to the Windows desktop session across workspaces. Neither setting is copied with a company template or backup.

## Show the app with a shortcut

Select **Ctrl+Shift+F9**, **Ctrl+Shift+F10** or **Ctrl+Shift+F11**, then **Save**. While Agent Desk is open or in the tray, the shortcut shows the main window and requests focus. It does not start a run, send a prompt or grant a permission. To stop using the shortcut, select **Off** and save. **Quit** releases the key until the next launch.

If another application already uses the selected combination, Agent Desk keeps the previous working shortcut. A conflict at launch leaves the shortcut inactive. Open Windows controls to see the saved choice and active state. Select **Retry** after resolving the conflict, choose a different key or turn it off.

Only the selected combination is stored in `desktop-shortcut-v1.local` in the data folder shown under **Settings → Diagnostics**. The app reads this file at launch. If the file contains an unknown value or is a link, quit the app and move the file aside before restarting. The app uses Windows [RegisterHotKey](https://learn.microsoft.com/en-us/windows/win32/api/winuser/nf-winuser-registerhotkey) with a dedicated message queue. It does not monitor ordinary keystrokes.

## Open at sign-in

Use the release build from a stable location with the standard data folder. The option is unavailable in development builds and when `AGENTDESK_DATA_DIR` is set. A temporary environment override might be missing at sign-in.

1. Review enabled schedules in each workspace. The normal desktop scheduler starts with the app and respects saved pauses.
2. Select **Register startup** and review the native Windows confirmation. **No** is the default and leaves the preference unchanged.
3. Use **Remove startup registration** and confirm before moving or uninstalling the app. **Quit** ends the current session without changing this preference.

Registration is limited to the current Windows user. It references only the running executable with a quoted path and no additional arguments. The app refuses to overwrite a different **Agent Desk** entry. If you see a conflict, remove the old registration from the original installation or disable it in **Windows Settings → Apps → Startup**. A registered entry can still be delayed or disabled by Windows. See [Microsoft’s startup documentation](https://learn.microsoft.com/en-us/windows/win32/setupapi/run-and-runonce-registry-keys).

## Verification

Run the following checks from the repository root on Windows.

~~~powershell
cargo test --locked -p agentdesk-desktop
if ($LASTEXITCODE) { throw 'Desktop rules failed' }
pnpm --dir apps/desktop exec vitest run --environment jsdom src/WindowsControls.test.tsx
if ($LASTEXITCODE) { throw 'Desktop UI failed' }
~~~

The default tests verify allowed commands, ownership of startup entries, malformed preferences and UI confirmation behavior without changing Windows startup. The optional native test below reserves one available shortcut briefly, attempts a conflicting registration, releases it and verifies that registration succeeds again. Its handler does nothing. It uses a temporary preference file.

~~~powershell
cargo test --locked -p agentdesk-desktop transient_windows_collision_and_release -- --ignored --test-threads=1
if ($LASTEXITCODE) { throw 'Shortcut registration failed' }
~~~

For complete Windows verification use a disposable account in an isolated VM. Confirm both defaults, restore the hidden window with the selected shortcut, verify the disabled state after quitting and relaunching with **Off**, cancel the sign-in prompt, then explicitly enable startup. Sign out and back in, check for one window, remove registration and repeat sign-in to verify removal. The automated tests do not perform these sign-in or keypress steps.

## Windows workload trial

Run the following from the repository root in PowerShell after building the release CLI and desktop together. Quit any existing Agent Desk instance first. The desktop trial opens a temporary synthetic workspace with no connected providers. Use Quit afterward.

~~~powershell
pwsh -NoProfile -File scripts/workload.ps1 -Cli .\target\release\agentdesk.exe
pwsh -NoProfile -File scripts/workload.ps1 -Desktop -Cli .\target\release\agentdesk.exe
~~~

Both modes enqueue eight deterministic runs and cancel one before dispatch. The first dispatches via worker once, reading the log between runs. The second observes the live desktop broker and reads activity and state during scheduled worker ticks. It checks the serving process ID and that the bounded log changes. Measurements include local client startup. The visible title and broker timestamps are sampled upper bounds, independent of when Today has populated. The byte counts cover all top-level workspace files including SQLite WAL and shared memory. Checkpointing can make a later count smaller. The memory sample excludes WebView2 processes. For usable Today, separately observe when the test task and review control appear in the Windows accessibility tree. See the [implementation ledger](implementation/status.md) for measurements and limits.

### Extended queue

Add `-Rounds 3` to queue 24 synthetic runs. Each round submits work to all eight roles and waits for that batch to finish before starting another. The first request is cancelled before dispatch. The desktop trial polls logs while the scheduler works, checks the broker PID, and verifies that the other 23 requests succeeded. Up to six rounds are supported.

For native testing while another build is running, build a separate local Tauri instance with a distinct identifier and a title starting with Agent Desk. Copy that build to its own executable name and select it explicitly with `-DesktopExe`. Use a separate data directory. Sharing the production identifier would reactivate the original desktop. Verify the isolated binary and the broker PID. Rebuild the production bundle with the normal configuration before inspecting release files.

To make the isolated executable from this checkout, use PowerShell 7 from the repository root. This uses the normal release output temporarily. Re-run the normal package script and artifact review before using that output for distribution.

~~~powershell
$windows = (Get-Content apps/desktop/src-tauri/tauri.conf.json -Raw | ConvertFrom-Json).app.windows
$windows[0].title = 'Agent Desk · Cold read trial'
@{ identifier = 'local.agentdesk.coldtrial'; app = @{ windows = $windows } } |
  ConvertTo-Json -Depth 8 | Set-Content target/cold-trial.json -Encoding utf8
$config = (Resolve-Path target/cold-trial.json).Path
pnpm --dir apps/desktop exec tauri build --no-bundle --config $config
if ($LASTEXITCODE) { throw 'Isolated build failed' }
Copy-Item -LiteralPath target/release/agentdesk-desktop.exe -Destination target/cold-trial.exe
pwsh -NoProfile -File scripts/workload.ps1 -Desktop -DesktopExe .\target\cold-trial.exe -Cli .\target\release\agentdesk.exe -Rounds 3
if ($LASTEXITCODE) { throw 'Desktop workload failed' }
~~~

### Large-workspace check

With a verified 0.1.6 CLI at `target/baseline-0.1.6/agentdesk.exe` and a candidate in `target/release`, run `python scripts/cold.py` from the repository root. This optional comparison warms file caches, alternates fresh CLI processes and compares all fields of overview, last-task and late Work page replies. The two workspaces start as copies of one normalized schema 5 synthetic database. The script checks the candidate migration to schema 12 and reports first and repeat health checks separately. Add `--control` to run 0.1.6 against itself. The test does not flush the Windows file cache or measure time spent rendering the WebView.

For a visual check, in a fresh PowerShell session with an isolated desktop build, use the following commands. Quit the test instance before reusing its executable. The fixture starts paused and has no enabled schedules.

~~~powershell
$env:AGENTDESK_DATA_DIR = Join-Path ([IO.Path]::GetTempPath()) ("desk-check-" + [guid]::NewGuid())
New-Item -ItemType Directory -Path $env:AGENTDESK_DATA_DIR | Out-Null
python -B -c "from scripts.cold import seed; from pathlib import Path; import os; seed(Path(os.environ['AGENTDESK_DATA_DIR']))"
if ($LASTEXITCODE) { throw 'Fixture failed' }
$app = Start-Process -FilePath .\target\cold-trial.exe -PassThru
$cli = '.\target\release\agentdesk.exe'
# Wait for Today to load, then confirm that the live broker belongs to the test process.
$status = & $cli --workspace large --json worker status | ConvertFrom-Json
if ($LASTEXITCODE -or $status.broker_pid -ne $app.Id) { throw 'Wrong broker' }
& $cli --workspace large action task id=L-00001 'title=Verify local handoff' priority=high
if ($LASTEXITCODE) { throw 'Edit failed' }
~~~

Confirm Today refreshes automatically. Leave the first task open, enter a handoff without sending and run another CLI edit with a different title and criteria. Check that the open panel updates, the draft stays intact and a new claim changes the owner. Any earlier preview must disappear on a new workspace revision. Navigate to Work page 201 and edit the last record from the CLI. Append a new one and claim an existing task. Check the page, search results and board without a manual refresh. In Settings, change the run limit from a second client. Confirm untouched fields track the new value and unsaved drafts survive. Quit the test instance when finished.

### Dashboard history check

Keep a trusted 0.1.7 CLI in `target/baseline-0.1.7/agentdesk.exe`. Run `python -B -u scripts/history.py` from the checkout with a release CLI in `target/release`. Use `--control` to compare 0.1.7 to itself. Use `--retry-heavy` to increase the failure count from three to 9,000 while keeping the same expected decisions, handoffs, current failure and search hits. The test verifies every Today field, two search hits hidden from the dashboard, the schema upgrade and unchanged workspace revisions in temporary copies. Each median includes six fresh processes per build with warm OS file caches.

For a separate native check, quit any running desktop and use a fresh PowerShell session. These commands create an isolated, paused synthetic workspace. Wait until Today appears before running the broker check.

~~~powershell
$env:AGENTDESK_DATA_DIR = Join-Path ([IO.Path]::GetTempPath()) ("desk-history-" + [guid]::NewGuid())
python -B -c "from scripts.history import seed; from pathlib import Path; import os; seed(Path(os.environ['AGENTDESK_DATA_DIR']))"
if ($LASTEXITCODE) { throw 'Fixture failed' }
$app = Start-Process -FilePath .\target\release\agentdesk-desktop.exe -PassThru
$cli = '.\target\release\agentdesk.exe'
$status = & $cli --workspace large --json worker status | ConvertFrom-Json
if ($LASTEXITCODE -or $status.broker_pid -ne $app.Id) { throw 'Wrong broker' }
& $cli --workspace large action ack id=M-00001
& $cli --workspace large action complete task=T-0001 agent=cpo
~~~

Today should start with four open tasks, three decisions, three unread messages and one failure. Check that the Inbox badge drops from six to five, the open count drops to three and the failure disappears. Confirm that the review order is unchanged. Search for `archiveprobe` to locate both archived records. Use Quit to end the trial and close the temporary shell.

### Activity and review evidence check

Keep the verified 0.1.8 CLI at `target/baseline-0.1.8/agentdesk.exe`. Build the release CLI and run both checks from the repository root.

~~~powershell
python -B -u scripts/activity.py
python -B -u scripts/activity.py --retry-heavy
~~~

Both fixtures contain 10,000 runs, 11,003 attempts, 9,999 synthetic transmissions, 10,000 bindings with pinned skill digests and 10,000 messages. The second fixture includes 9,000 failed runs. Add `--control` to compare two copies of 0.1.8. The comparisons use six alternating fresh CLI reads per version after warmup and check the complete first and last Activity pages, a pending review, filtered Activity, workspace search and unchanged revisions. After the read-only comparison the script edits one draft on the candidate copy, verifies a new fingerprint and checks that every evidence collection is unchanged.

For a native check, quit any production instance first. In a separate PowerShell session create a synthetic paused workspace and start the standalone build.

~~~powershell
$env:AGENTDESK_DATA_DIR = Join-Path ([IO.Path]::GetTempPath()) ("desk-activity-" + [guid]::NewGuid())
python -B -c "from scripts.activity import seed; from pathlib import Path; import os; seed(Path(os.environ['AGENTDESK_DATA_DIR']))"
if ($LASTEXITCODE) { throw 'Fixture failed' }
$app = Start-Process -FilePath .\target\release\agentdesk-desktop.exe -PassThru
~~~

Wait for Today. Check the broker before changing the fixture.

~~~powershell
$cli = '.\target\release\agentdesk.exe'
$status = & $cli --workspace large --json worker status | ConvertFrom-Json
if ($LASTEXITCODE -or $status.broker_pid -ne $app.Id) { throw 'Wrong broker' }
& $cli --workspace large --json action state view=run record=R-00003
~~~

Check Activity pages 1 and 200. The newest run is R-10000 and the oldest is R-00001. The pending R-00003 detail includes two attempts, a reviewed skill and a synthetic transmission. Searching for `archiveprobe` should return R-06789 in Activity and also M-06789 in global search. All evidence is synthetic. Use Quit and close the temporary shell after testing.

To test a live transition on this same temporary fixture, quit the test desktop first. Resume the synthetic workspace using the CLI, create a task, claim it for CTO, start one Demo run and immediately use `pause-all` before relaunching the desktop. Open the queued run from Activity. Resume from the CLI through the same broker. The open panel should move from queued to a single successful attempt with a pending decision. Leave the panel open and edit the result from a second client using its original fingerprint. The open panel should keep the original evidence. A decision using the old fingerprint must fail. Close and reopen the review to see the new text and fingerprint. Pause the workspace again and use Quit.

### Activity with a large spending ledger

Keep the verified 0.1.9 CLI at `target/baseline-0.1.9/agentdesk.exe`. Run `python -B -u scripts/large_ledger.py` from the checkout with release binaries in `target/release`. Use `--control` for two copies of 0.1.9. The 40,000-entry archive contains the previous Activity fixture, a current settlement, older holds, historical settlements and releases. Each comparison verifies the entire reply and unchanged database revision.

For a native check, repeat the isolated Activity trial above with `from scripts.large_ledger import seed` in the fixture command. The first and last pages contain 50 runs each. Check the pending R-00003 against the CLI, including two attempts, its reviewed skill and the transmission. In the CLI, the workspace has 11 known and 10 held minor units. The CPO has 11 known and 7 held. R-00004 has an inherited limit with 479 effective remaining. R-00005 has no role spending record. Filtering Activity for `archiveprobe` finds one run. Global search also finds the archived handoff. No external runtime is needed.

## Inbox with a long handoff history

Keep the trusted 0.1.10 release CLI under `target/baseline-0.1.10/agentdesk.exe`. Build the current release CLI and run `python -B -u scripts/inbox.py`. The control option `--control` uses the older build for both sides and checks the reference order only. The comparison checks the full legacy Inbox reply, Today, four exact run records, Activity and search. It compares all 200 message pages with the unread-first order derived from 0.1.10 and checks a partial page and excessive offsets. Each median covers six fresh processes per build after warmup. File caches can be warm.

To repeat the desktop check, quit any running Agent Desk instance, open a fresh PowerShell in the checkout and use a temporary data directory.

~~~powershell
$env:AGENTDESK_DATA_DIR = Join-Path ([IO.Path]::GetTempPath()) ([guid]::NewGuid().ToString())
python -B -c "from scripts.inbox import seed; import os; seed(os.environ['AGENTDESK_DATA_DIR'])"
if ($LASTEXITCODE) { throw 'Seed failed' }
Start-Process .\target\release\agentdesk-desktop.exe
~~~

Open Inbox in the paused `large` workspace. Expect three decisions followed by three unread handoffs and the start of the archive. There are 10,003 rows including the decisions. Page 201 has three archived messages. Filter for `archiveprobe` and clear the filter. Inspect the first pending draft's attempt history, then acknowledge one unread handoff. The badge drops from six to five. Confirm the draft is still pending and the acknowledged message remains available. Use Quit and close the temporary shell.

## Mostly unread handoffs

Save a trusted 0.1.11 CLI as `target/baseline-0.1.11/agentdesk.exe`. Build the current release CLI and run `python -B -u scripts/unread.py`. Use `--control` for two copies of the old CLI. The comparison checks the schema 9 upgrade, revision and complete overview, both dashboard modes and their unchanged polls, all 200 message pages, archive boundaries, search and selected review evidence before and after acknowledging the first unread message. Each timing uses a new process. No real business workspace is required.

For a native check repeat the isolated setup above with `from scripts.unread import seed` in the Python command. The first launch upgrades the disposable data. Expect the Inbox badge to show 10,000, made up of 9,997 unread handoffs and three decisions. Today should put T-0003 first. In Inbox expect T-0003, T-0005, manual T-0004 and handoff 2. Page two starts at handoff 49. Page 201 contains acknowledged messages 1, 5002 and 10000. Filtering for `archiveprobe` finds unread handoff 6789. Clearing the filter should restore the first page. Acknowledge one message and check that all decisions remain, the badge falls by one and the list total stays at 10,003. Use Quit to end the trial.

## Global search after acknowledgements

Keep the trusted 0.1.12 release CLI under `target/baseline-0.1.12/agentdesk.exe`. Build the current release CLI and run `python -B -u scripts/search.py`. The control option `--control` uses 0.1.12 for both copies. The script first compares cold global queries, then starts two isolated Windows workers on paused fixtures and checks their process IDs. It measures acknowledgement, the first search after that change and the immediate repeat separately. It checks the full replies, message order, revision changes and selected review evidence, then stops the workers and probes again after restart.

For a native check use the temporary PowerShell setup in [Inbox with a long handoff history](#inbox-with-a-long-handoff-history) with `from scripts.search import seed` in the Python command. Open the paused `large` workspace. Press Ctrl+K and search for `archiveprobe`. Expect one handoff and a run with its current attempt. Search for `STRASSE`, `λος`, `λοσ`, `điện` and `%_` separately. Each finds the handoff. Acknowledge it once and confirm it remains searchable. Search for `redacted credential` to see the masked note. Neither `synthetic-only-marker` nor `retired-only-marker` should return a record. Use Quit to end the trial.

## Search after new handoffs

Keep a trusted 0.1.13 CLI under `target/baseline-0.1.13/agentdesk.exe`. Build the current release CLI and run `python -B -u scripts/handoff.py`. The control option `--control` uses the old version on both copies. Each side has its own paused synthetic workspace and Windows broker. The trial measures the handoff, first global search after the transfer and immediate repeat separately. It checks matching revisions and compares every result field, mapping generated message UUIDs by task after validating uniqueness. It also checks the previous owner's results, acknowledgement ordering, masked and deleted notes, Unicode search, run evidence and restart.

For a native check, quit any production desktop and repeat the temporary setup in [Inbox with a long handoff history](#inbox-with-a-long-handoff-history) with `from scripts.handoff import seed` in the Python command. Keep the same temporary PowerShell open. Search for `relay-to` in the desktop. Initially only the recipient matches. In the temporary shell run the following command.

~~~powershell
.\target\release\agentdesk.exe --workspace large action handoff task=route-01 agent=relay-to "text=Hà Nội transfer route-01" due=2031-02-01
~~~

Wait for the next refresh. Expect the recipient, the claimed task and an unread message. The Inbox badge should rise from 10,000 to 10,001. Check the task owner and search for `HÀ NỘI`. Acknowledge the message. The task remains assigned and the message remains searchable. Use Quit and close the temporary shell.

## Search after runs and decisions

Keep a trusted 0.1.14 CLI at `target/baseline-0.1.14/agentdesk.exe`. Build the current release CLI. Run `python -B -u scripts/run_search.py` from the repository root. Add `--control` to compare two copies of the old version. Each side runs its own local worker with a separate synthetic workspace. The first cycle warms the index. Six further cycles alternate order, covering approvals, rejections and requests for changes. The script waits for committed work outside the broker. It times the first search after completion, the first after review and unchanged repeats separately. It checks matching replies, evidence, masked and deleted notes, Unicode and cold restart.

For the desktop trial, quit production desktops. Follow the temporary setup in [Inbox with a long handoff history](#inbox-with-a-long-handoff-history) with `from scripts.run_search import seed` in the Python command. Keep the same temporary shell open. In the paused `large` workspace press Ctrl+K and search for `runprobe`. Only the task should match. Run these commands in the temporary shell.

~~~powershell
.\target\release\agentdesk.exe --workspace large resume
.\target\release\agentdesk.exe --workspace large run start --agent offline-producer --task runprobe --runtime demo --key trial-start
~~~

Wait for the draft. The open query should gain one pending run. Open it and check the successful attempt and the brief skill. Review the synthetic draft and request changes. Check that the run remains searchable by task and leaves the pending set. The two older pending runs should remain. Check `STRASSE` for the archived message and `redacted credential` for the masked note. Neither `synthetic-only-marker` nor `retired-only-marker` should return any hits. Use Quit to end the temporary session.

## Measure run writes

Keep a trusted 0.1.15 release CLI at `target/baseline-0.1.15/agentdesk.exe`. Build the current CLI with `cargo build --locked --release -p agentdesk-cli`. Run `python -B -u scripts/run_writes.py`. Add `--control` for two independent copies using the prior executable. This uses fresh local CLI processes with no resident worker for those data directories. After a warmup, six cycles alternate order. Each cycle measures enqueue, one complete worker step and a review decision. The worker measurement includes claim, deterministic generation and completion. Integrity, audit, archive, lease, search, idempotency and evidence checks run outside the timed requests.

For an interactive upgrade check follow [the desktop run trial](#search-after-runs-and-decisions) with a 0.1.15 seed. Replace its Python setup command with the following.

~~~powershell
python -B -c "from scripts.run_search import seed; from scripts.run_writes import BASELINE; import os; seed(os.environ['AGENTDESK_DATA_DIR'],BASELINE,'0.1.15')"
if ($LASTEXITCODE) { throw 'Seed failed' }
~~~

After the review use Quit, reopen the same temporary workspace and search again. Expect the reviewed run to keep its attempt, skill binding and latest decision. Check that the monthly counter advanced just once. Use Quit to end the trial.

## Measure scheduled and workflow writes

Keep the trusted 0.1.16 CLI under `target/baseline-0.1.16/agentdesk.exe`. Build the current CLI with `cargo build --locked --release -p agentdesk-cli`. From the project root run the two commands below in sequence.

~~~powershell
python -B -u scripts/transitions.py --control
python -B -u scripts/transitions.py
~~~

Each cycle begins with two fresh copies of the same synthetic schema 12 workspace. A pending draft and a due daily schedule exist before timing. The control uses the prior executable twice. The comparison alternates which executable runs first. It discards one warmup, then reports six-sample medians for the scheduler tick, cancellation, draft edit, workflow creation, approval with automatic collection and workflow cancellation. Each measurement includes starting the CLI and reading its reply. Checks of the next slot, replay key, row revisions, draft fingerprint, gate evidence, archive digest and restart run outside those timings. Run on an idle machine for comparable measurements.

## Verify scheduled evidence on Windows

Quit all Agent Desk desktops. Keep the same baseline CLI as above. Build the Windows release desktop and CLI together. In PowerShell from the project root run the following.

~~~powershell
if (Get-Process agentdesk-desktop -ErrorAction SilentlyContinue) { throw 'Quit Agent Desk before this test' }
python -B -u scripts/desktop_transitions.py
~~~

The script checks the agent editor, all 1,001 task IDs in the schedule picker and the full review behind the latest run link at a single revision. It creates a fresh synthetic 0.1.16 database under a temporary Unicode path and makes a single daily slot due. It launches the new desktop and checks the scheduler, matching broker process ID, run details, workflow readiness, edit invalidation and original archive. It leaves the desktop open. Use Ctrl+K to find `runprobe`. Expect one task and two pending drafts. Review the newer draft and its attempt, then choose Quit. The synthetic data stays in the printed directory.

Wait for packaging to finish before launching a trial. Windows locks the executable while it is running. Expand **Draft history** on the edited result. The current text should be pending, with an earlier approval by the owner and an exact comparison.

Append `--handoff` to test a two-step transfer through the same desktop broker. With `--billing --handoff` expect a final badge of 10,003, including five decisions. Search for `custodyprobe`, open the task, then expand **Hand off** and **Message details**. Check that the parent matches the correlation ID, the chain depth is two, the evidence is `Custody note 19` and the criteria are `Verify two examples`. The transfer is already recorded. Leave the new form unsent.

In **Schedules** open **New schedule**. The task filter should show 50 of 1,002 after the transfer. Filter for `custodyprobe` and check for the single matching choice. Close without saving. In **Agents** open `offline-producer`. Its assigned work should include `runprobe`. Select **Activity** to load the latest result and confirm it shows `Offline revision`, the pending decision and the original attempt. Leave it pending.

For an optional shortcut trial, add `--shortcut Ctrl+Shift+F11` to the Python command. This writes the preference only to the new temporary data directory. Verify the registration in Settings first. Close the window to the tray, press the selected combination from a separate test window and check that the original desktop reappears. Quit to release the shortcut.

## Verify workspace discovery

From the repository root run `pwsh -NoProfile -File scripts/workspaces.ps1 -Cli .\target\release\agentdesk.exe`. To inspect the running desktop, quit other instances first and append `-Desktop`. The test replays a queued request, creates a ninth agent reporting to the product role, restricts that new agent and records a synthetic private note. It then creates a human-led company and a template copy in the same isolated data root. No real company or provider is involved.

While the desktop is visible, the switcher refreshes the list every five seconds. The retry button also refreshes the list. When the test finishes, `practice` should remain selected with one pending draft. Open the picker and verify that `copied` and `peers` are available. The copy has nine agents and 22 disabled schedules. The peers workspace has six human seats, the owner and one assistant. Neither should inherit the original review or private note. Select Quit when finished.

### Verify a portable copy

Run `pwsh -NoProfile -File scripts/workspaces.ps1 -Portable -Desktop -Cli .\target\release\agentdesk.exe` after quitting other instances. It checks the original three workspaces and adds `portable` and `research`. The latter runs the [research review example](../templates/research-review.json) through both parallel steps and an owner decision. In `portable`, two source graphs cover a manual owner gate and an approved-run rule. Expect two waiting drafts, 22 disabled schedules, a remapped restriction for `seat-9` and no tasks or decisions. In Workflows open the second draft and inspect the missing run and task bindings via **Edit a copy**. Close the editor without saving, then use Quit. Omit `-Desktop` for the headless check.

## Verify the Inbox and spending after an edit

Run the [native schedule trial](#verify-scheduled-evidence-on-windows) with `python -B -u scripts/desktop_transitions.py --billing`. The blocked gate should remain inspectable in Workflows. Expect five actionable decisions and 9,997 unread handoffs, for an Inbox badge of 10,002. A blocked historical gate must not add another decision or send a notification.

The billing option resolves one synthetic prior-month charge through the Windows broker and checks the audit record, unchanged rows, Settings and dashboard. It leaves one prior hold in place. In Settings open **Access and limits**, then **Reconcile a statement**. Paste this fixture only in that isolated trial.

~~~json
{"workspace":"large","currency":"EUR","rows":[{"reference":"synthetic-line-2","agent":"cto","run":"other","month":"2025-01","actual":"2"}]}
~~~

Choose **Match charges**. Expect **Already recorded** and no second settlement button. Quit the test instance.

## Measure collection views on a large workspace

Keep the trusted 0.1.19 CLI at `target/baseline-0.1.19/agentdesk.exe` and the 0.1.24 release CLI at `target/release/agentdesk.exe`. Run both commands from the repository root with Python assertions enabled.

~~~powershell
python -B -u scripts/collection_views.py --control
python -B -u scripts/collection_views.py
~~~

The control compares two independent copies using 0.1.19. The second command compares 0.1.19 with 0.1.24. Both use a temporary, paused schema 12 workspace with 10,000 runs, 10,000 messages, 11,003 attempts and 40,000 ledger entries. All records are synthetic. Each read starts a new CLI process. After one warmup per executable and view, the trial alternates the order for six pairs and reports median milliseconds. The timings include process startup and local database access.

Every timed reply must match the complete baseline JSON, including window metadata. The trial covers Skills, Workflows, Outbox, Settings, both Memory pages and an individual note. It repeats supported searches with mixed-case German, Greek and Vietnamese text and literal percent and underscore characters. Additional checks cover a pinned skill revision, a nested workflow step, Settings field visibility, note retention and review dates, hidden notes and credential masking. Both workspace versions must remain unchanged.
