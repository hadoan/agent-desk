# Restricted local providers

Use this profile for small text transformations compiled to WebAssembly. A native CLI, conventional WASI program or downloaded model does not fit this interface. The example below echoes reviewed text. It performs no inference.

## Run the verified example

From a Windows checkout run these commands. The second runs a temporary workspace with synthetic data, starts the authenticated broker, confirms its PID, sends an approved input to a module, checks the pending draft and stops the worker.

~~~powershell
cargo build --locked -p agentdesk-cli
pwsh -NoProfile -File scripts/restricted.ps1
~~~

To try the same module in the desktop, write the following reviewed memory.copy example to a new temporary file and retain the displayed path and hash.

~~~powershell
$file = Join-Path ([IO.Path]::GetTempPath()) ("example-" + [guid]::NewGuid() + ".wasm")
[IO.File]::WriteAllBytes($file,[Convert]::FromHexString('0061736d0100000001060160017f017f030201000503010002071502066d656d6f727902000864726166745f763100000a120110004180800441002000fc0a000020000b'))
$file
(Get-FileHash $file -Algorithm SHA256).Hash.ToLowerInvariant()
~~~

Choose a Manual agent in Settings → Connections → Restricted local module. Pin the lowercase SHA-256 after reviewing the module and its provenance. Start a Manual run on a claimed task. Open Supervised drafting, preview the exact input and select the .wasm file. Choose Run once locally and confirm. The worker rechecks the digest, task, knowledge, skill and policy revision. A different module requires a new pin and decision. Disconnect cancels a supervised attempt. Approving the resulting draft never publishes it.

The CLI equivalents use action connect with provider=wasm-v1, agent, model set to the lowercase hash and confirm=pin-local. Send action supervised-preview with the run id. Pass id, fingerprint, expires, confirm=send-once and module as hex bytes via action supervise --stdin using a JSON string map. See scripts/restricted.ps1 for checked commands. A one-shot decision expires in five minutes. Only the digest persists for this mode.

## ABI and limits

Export a 32-bit memory named memory with two initial 64 KiB pages and a function draft_v1 taking and returning one i32. The first page contains the exact UTF-8 input of the supplied byte length. Write the draft at offset 65536 and return its byte length, between 1 and 65536. Return valid nonempty plain UTF-8 with no control characters except tab and line endings. There are no imports. This example corresponds to the fixture with an optional symbolic argument name.

~~~wat
(module
  (memory (export "memory") 2)
  (func (export "draft_v1") (param i32) (result i32)
    i32.const 65536 i32.const 0 local.get 0 memory.copy local.get 0))
~~~

Every execution gets a fresh wasmi store. The module cannot import files, sockets, environment variables, clocks, processes, model APIs or any other host capability. The host checks a 60 KiB module limit, strict module validation, one memory capped at 2 MiB, one table capped at 1024 elements, at most 100 slices of 100000 fuel and a three-second execution deadline checked between slices. Two supervised slots are available per process. Load and validation precede execution. Control signals are checked between slices. The interpreter, its validator and the Agent Desk process are trusted. These limits do not bound total interpreter process memory or provide an OS sandbox for native executables. Keep the interpreter updated. Treat all drafts as untrusted input.

## One-use unattended draft

Choose an enabled schedule with a specific claimed task, a Manual agent and a pinned local module. Open Settings → Connections → One-time scheduled modules. Preview the exact input and occurrence within the next seven days. Pick the reviewed .wasm file and confirm within five minutes and before the due time. Up to eight grants can be stored per workspace. The module bytes are retained privately in the workspace until the slot is handled or revoked. Backups can contain these bytes. Restore removes pending grants.

The worker compares the input, schedule, connection revision, active permissions and skill again when due. Any mismatch blocks the module. Emergency stop clears grants. There is no catch-up after five minutes. An accepted run and its consumed grant are saved together before guest execution. A crashed attempt is never replayed. A later occurrence returns to ordinary Manual handling unless separately authorized. Revoking a grant leaves the underlying schedule enabled. Disable that schedule to stop Manual handoffs too.

CLI users can request action local-slot-preview id=ID and pass id, expires, fingerprint, confirm=allow-next-slot and module hex via action local-slot-grant --stdin. Revoke using action local-slot-revoke id=ID. Never put confidential information in module bytes.
