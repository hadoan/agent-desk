# Windows desktop controls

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
