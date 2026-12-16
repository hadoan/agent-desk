# Native Windows drafting

Use this optional mode with a **reviewed, self-contained Windows executable** implementing the [stdio v1 contract](providers.md#custom-stdio-v1). It can transform one reviewed input and return one draft. It receives no project directory, credentials, command arguments, provider login, tool API or network capabilities. Vendor clients that require account access, child processes, hooks or model downloads are incompatible with this profile. Use Manual for those clients.

## Verify the example offline

~~~powershell
cargo build --locked -p agentdesk-cli
pwsh -NoProfile -File scripts/restricted.ps1 -Native
cargo test --locked -p adapters --lib tools::tests::stdio -- --nocapture
~~~

The PowerShell test compiles [a local Rust example](../examples/native/draft.rs) in a new temporary workspace, pins the resulting executable, creates a Manual handoff and checks that the real headless broker returns the known draft for human review. Add -Desktop to use the desktop built in the same target directory. Explicitly Quit the test desktop when finished. The example is a protocol fixture and has no inference functionality. The adapter test uses a separate harmless program to check private file access, staging writes, loopback isolation, child creation, cancellation and excessive output.

## Register a provider

1. Have the machine operator review the executable, provenance, dependencies, version, license and resource needs. This installation is per Windows user. No administrator elevation is required. The Windows user controls both the data directory and approvals. Protect that account and keep its data and temporary directories on local NTFS storage. The threat model trusts this user and the installed OS.
2. Run agentdesk doctor --json to identify the active data directory. Obtain the lowercase SHA-256 using Get-FileHash. The operator must place a regular standalone .exe directly in that directory with the name **native-WORKSPACE-SHA256.exe**, substituting the lowercase workspace slug and the full 64-character hash. The directory is outside the source checkout. Never put executable bytes in the workspace template, a skill or an agent response.
3. In Settings → Connections choose Windows AppContainer, select an active Manual agent, paste the approved lowercase digest and confirm. The connection stores a pin. No file is launched during registration. Keep the desktop or headless worker running.
4. Start an unscheduled Manual task. Preview Supervised drafting, inspect all text, the runtime and digest. Confirm Run once locally before the five-minute review expires. The engine rechecks the context, permissions, claim, model and expiry. Hard monetary limits block this profile because charges are unverified. Only the import-free WebAssembly profile supports preauthorizing one calendar occurrence.
5. Review the draft independently. Disconnect or cancel from the local desk to stop an active request. If provisioning, validation or startup fails, inspect Activity and the pin before creating a new request. There is no unrestricted fallback. Remove a provider by disconnecting it and retiring its standalone file separately.

CLI equivalents are action connect with agent, provider=native-v1, model=SHA256 and confirm=pin-native, then action supervised-preview with the Manual run id. Use action supervise --stdin with a JSON string map containing id, fingerprint, expires and confirm=send-once. Never pass an executable path or command line. See scripts/restricted.ps1.

## Boundary and verification

The host copies at most 128 MiB to a new staging directory and checks the staged digest under a read-sharing lock. It requests a fresh [less-privileged AppContainer](https://learn.microsoft.com/en-us/windows/win32/secauthz/implementing-an-appcontainer) with zero capabilities and a protected read/execute grant on the staged image and directory. A [process attribute list](https://learn.microsoft.com/en-us/windows/win32/api/processthreadsapi/nf-processthreadsapi-updateprocthreadattribute) limits inheritance to two pipe ends, opts out of broad package access, prohibits child creation and assigns a kill-on-close job at creation. The process starts suspended with an explicit environment containing system and redirected profile and temporary paths. Its command line contains only provider.exe.

Before resuming, the host requires an AppContainer token, the generated package SID, zero capability groups and two successful access-check calls. An explicit package grant must work and an all-application-packages grant must fail. This checks effective permissions. A direct TokenIsLessPrivilegedAppContainer query returned error 87 on the test build. See the [Windows API discussion](https://learn.microsoft.com/en-us/answers/questions/6076996/gettokeninformation-tokenislessprivilegedappcontai) for the limits of that query. The test guest could not initialize Winsock on this machine. A parent loopback listener received nothing. No external traffic or firewall settings were used for this test.

The job allows one process and limits its committed memory to 256 MiB. Execution has a 15-second deadline. Standard error shares the bounded 256 KiB output pipe. Emit only one JSON result and no diagnostic text. The final plain-text draft is limited to 64 KiB. Cancellation and revocation fence late results. The local worker requests termination when the durable attempt becomes inactive. The job terminates on host exit.

Windows can allow access to OS resources, package-local storage and objects explicitly shared with restricted applications. This is not a virtual machine or a disk quota. Review the executable even with confinement. Use the [import-free host](restricted.md) when no access to OS resources is appropriate.

## Recovery after forced exit

The staging directory now lives under native-runs in the selected private data root. A new random lease file is opened without sharing. Its durable record binds the root directory identity, lease file identity, stage and provider image to Windows volume, file index and creation time. The runner flushes ownership information before copying code or requesting a profile. No command line, prompt, output or supplied cleanup path enters this record. The package name is derived from the lease. Keep the data root on a local disk protected by the Windows user account. Another process with the same account has operator authority.

On normal return the runner closes the process handles, requests [profile deletion](https://learn.microsoft.com/en-us/windows/win32/api/userenv/nf-userenv-deleteappcontainerprofile), removes the checked provider image and empty stage by handle and retires the journal last. On startup and on doctor, the application checks abandoned records. Locked leases are skipped. Unknown directory entries, reparse points, changed identities, hardlinked files and malformed records are left for review. A failed cleanup can be attempted again. Pre-journal temporary files from earlier builds are never inferred from name alone.

Read native_cleanup.startup and native_cleanup.current in the doctor JSON. Each shows recovered, busy and pending counts. Busy usually means an active host or an open handle. If pending persists, close running jobs and recheck doctor. Keep uncertain entries intact until a human can verify ownership. Copying journals to another volume cannot grant deletion authority. Resource cleanup does not replay a task. Upon lease expiry the next worker tick marks an interrupted local draft failed.

~~~powershell
cargo test --locked -p adapters --lib native::recovery
cargo build --locked -p agentdesk-cli
pwsh -NoProfile -File scripts/restricted.ps1 -Native -ForceExit -WaitForLease
~~~

This test starts a new private workspace, waits for a harmless fixture under the actual broker, checks that a live sweep leaves it running, terminates only the worker it started and checks that the Windows job ends. It verifies both artifacts exist before restart, then checks cleanup and a repeated restart. Omit -WaitForLease for the short test. The extended test also waits for the real 105-second attempt expiry and checks that the worker never repeats the request.
