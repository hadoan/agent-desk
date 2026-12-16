# Windows installer lifecycle verification

The [release harness](../scripts/release-test.ps1) supports attended testing in a disposable Windows Sandbox guest. It never provisions or launches a VM. Installation requires the guarded guest mode, manual authorization and visible installer wizards. The default command runs synthetic checks only.

## What has been checked

The offline self-test and package inspection passed locally under Windows PowerShell 5.1 and PowerShell 7. The checks covered synthetic guest identities, host rejection, the read-only mapping, disabled networking, version ordering, changes to simulated data hashes and unpacked x64 payloads. No sandbox was started and no application was installed, upgraded or removed. The guest lifecycle and CI jobs remain unverified until run in their intended environments.

## Offline checks

From the repository root, run these checks without launching any packaged binary.

```powershell
pwsh -NoProfile -File scripts/release-test.ps1 -SelfTest
if ($LASTEXITCODE) { throw 'Offline safeguards failed' }
pwsh -NoProfile -File scripts/release-test.ps1 -Inspect -CandidateRoot .\target\release
if ($LASTEXITCODE) { throw 'Package inspection failed' }
```

Inspection reads the desktop executable's PE architecture, product name and stable release version. Host inspection and staging require 7-Zip on PATH. The host streams the Agent Desk executable from the matching installer through 7-Zip, then compares its SHA-256 against the standalone executable with exactly one Tauri bundle marker changed from `UNK` to `NSS`. Any additional difference fails the check. The manifest distinguishes `standalone` (portable executable), `desktop` (actual NSIS payload) and `installer` (full setup file). Only the payload digest is correct for the installed binary. The guest needs no extractor. Compare them with trusted build records. A digest identifies a file. It cannot establish the publisher's identity. Use reviewed local builds only.

The Windows CI job checks the guard logic, package metadata, desktop artifact hygiene and lockfile drift. The Linux job builds and tests both headless entry points. CI never opens the installer or starts a sandbox.

## Rehearse the database transition

With two reviewed local releases, exercise both real CLI builds on the same fresh temporary data directory. This optional step executes the CLIs. No desktop or installer starts. The harness checks the reported root, version, database health, original run ID and pending decision. Retrying the same request must return the original receipt and leave one run. This checks application compatibility independently of Windows registration and uninstallation.

```powershell
pwsh -NoProfile -File scripts/release-test.ps1 -RehearseCli -BaselineRoot .\target\baseline-0.1.0 -CandidateRoot .\target\release
```

## Prepare a kit for a later attended run

Use an existing Windows Sandbox installation and a guest image that includes the WebView2 runtime. The package skips WebView2 installation. A guest without WebView2 stops at preflight. Use an approved test environment if local execution policies prevent running the reviewed script. Keep the host and guest policies unchanged.

Each release root must contain `agentdesk-desktop.exe`, `agentdesk.exe` and `bundle\nsis\Agent Desk_<version>_x64-setup.exe`. Build the CLI and desktop from the same revision. The baseline must support the demo, broker status, run and state commands. Use an actual earlier stable version with a distinct desktop and installer. Do not relabel an existing build as a prior release.

```powershell
$kit = Join-Path ([IO.Path]::GetTempPath()) ('DeskTrial-' + [guid]::NewGuid().ToString('N'))
pwsh -NoProfile -File scripts/release-test.ps1 -Prepare -CandidateRoot .\target\release -BaselineRoot 'D:\ReviewedBuilds\previous\release' -Output $kit
if ($LASTEXITCODE) { throw 'Kit preparation failed' }
```

Replace the example baseline with a reviewed local release root. If no earlier release exists, omit `-BaselineRoot`. That run covers install, first launch, relaunch and removal. Its report explicitly marks upgrade as **not exercised**.

The command creates a new local directory. Its payload contains only the harness, a manifest and the reviewed installers and CLIs. The generated `AgentDeskTrial.wsb` maps this payload read-only to `C:\AgentDeskTrial`. Networking, clipboard, printer, microphone and video redirection are disabled. The configuration has no logon command. Review the XML and verify the manifest hashes against build evidence before using the kit. Do not add host credentials, company data or writable mappings.

## Run only in the disposable guest

1. Open the reviewed `.wsb` manually. In the fresh guest, open 64-bit Windows PowerShell. Use the command below **inside the guest only**.

   ```powershell
   powershell.exe -NoProfile -File C:\AgentDeskTrial\release-test.ps1 -RunInSandbox
   ```

2. The harness requires the Windows Sandbox account, its account SID suffix, the Microsoft virtual machine model, the mapped script path and a clean user profile. It rejects preexisting installation files, uninstall registration, application data, data-directory overrides and existing desktop instances. If a check fails, stop and investigate the test environment. These checks are safeguards against accidental host execution. They are not a security boundary against an administrator controlling the machine.
3. Compare the displayed hashes with the trusted release records. Type `SANDBOX` only after review. Use the wizard's default per-user installation directory and disable launch on Finish. Do not approve elevation or skip security prompts. The harness validates the registered version, install path, uninstaller path and installed binary digest.
4. Inspect the first-run workspace setup screen. Choose **Quit** from the tray, then enter `PASS` only if the expected screen appeared. Closing the window alone leaves the process running.
5. The matching CLI creates a synthetic workspace and one pending demo decision. After relaunch, inspect the workspace and decision. The harness checks the serving broker PID against the installed desktop PID. Quit explicitly again.
6. With a baseline, follow the normal upgrade wizard and use the same path. Preserve data, disable auto-launch and verify the upgraded window when prompted. The harness compares the database, optional SQLite WAL and a separate sentinel before launching the upgraded app. The new CLI must see the same successful run ID and pending decision.
7. In the removal wizard leave **delete application data** unchecked. The harness waits for the executable, uninstaller and uninstall registration to disappear. It compares all data hashes before opening the surviving database with the candidate CLI and checking its integrity and the pending decision again.

An installer timeout, unexpected process exit, registry mismatch, failed visual check or changed data stops the trial. Keep the failure evidence and discard the guest. The harness performs no fallback deletion of software or data.

## Rehearse a large local upgrade

On Windows, keep a verified 0.1.3 CLI in `target/baseline-0.1.3/agentdesk.exe` and build the candidate CLI in `target/release`. From the repository root, run `python scripts/incremental.py` with Python 3 and assertions enabled. This optional regression uses only the standard library, the two CLIs and a temporary data directory. It does not launch the desktop or install a package.

The old CLI creates the demo. The fixture expands it to 10,003 tasks before the new CLI opens it. The test checks the schema, broker identity, last page, search and one task edit. After a checkpoint the edit must leave the header unchanged, touch one record, append an audit event and use less than a tenth of the original snapshot size in write-ahead log bytes. It also checks stale reads, Settings continuation and a cold restart. Use `python scripts/incremental.py --baseline-only` for the same edit with 0.1.3 in a separate temporary directory. Wall times are diagnostic only.

## Record evidence

Record the guest OS, WebView2 version, release versions, artifact hashes and final JSON from the console before discarding the guest. The report separates operator-confirmed visuals from automated checks. Preserve only sanitized evidence. There is no automatic upload or writable guest-to-host share. The kit contains local paths and unsigned binaries and should stay outside Git.

The trial covers one current-user upgrade path. It does not cover elevated deployment, older unsupported CLI protocols, multiple Windows users, certificate trust, an explicit data-erasure option or automatic updates.
