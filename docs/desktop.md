# Desktop settings and Windows controls

Open **Settings** and use the navigation buttons above the cards to move keyboard focus to a section. **Device** contains light, dark, system and high-contrast modes, plus text sizes from 100% to 200%. Choose English, German or Vietnamese in the top bar. The desktop retains these choices on this device. Workspace content, provider identifiers, filenames and technical evidence keep their original values.

Press **Ctrl+K** to search the current workspace. **Alt+1**, **Alt+2** and **Alt+3** move to Today, Work and Inbox. Press **Esc** to close the menu or detail drawer. On narrow windows, open the navigation menu first. The first Tab stop offers **Skip to content**.

Desktop notifications require an explicit choice in Device and Windows permission. A notification tells you to check Inbox without showing the sender, task or workspace. The preference ends on a workspace switch or Quit.

## Configure a drafting provider

Choose **Settings → Connections**. A provider requires an active Manual agent. You can create one in Agents. Select the runtime, agent and model or SHA-256, review the connection, then confirm. Saving a connection replaces any previous connection for that agent and clears its one-time scheduled module grants.

| Selection | Configuration | Review before execution |
|---|---|---|
| [Windows AppContainer](native.md) | Enter the approved 64-character lowercase SHA-256. The UI shows the expected filename for the current workspace. Place the reviewed executable in the data folder under Diagnostics. | Inspect the exact input and program identity. Run once locally requires separate confirmation. The program can still access some OS and package resources. |
| [Restricted WebAssembly](restricted.md) | Enter the reviewed module’s lowercase SHA-256. | Select the matching .wasm file for each authorization. The standalone interpreter makes no provider request. A future start requires its own one-use grant. |
| [Ollama or LM Studio](providers.md) | Enter a model ID or choose **List models** to query the displayed loopback service. | Confirm the destination each time. A local endpoint may relay data off the device and incur charges. |

For an unscheduled Manual task, open the handoff under **Activity → Supervised drafting**. Review the input, provider, destination, tool access, fee and expiry. Confirm only after reviewing the exact data and intended use. The resulting draft still needs its own review. Disconnecting cancels active supervised work and invalidates pending module authorizations.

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
