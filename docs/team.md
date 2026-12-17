# Optional team pilot

The server runs on one trusted host at `127.0.0.1:39147`. It accepts outbound client connections from the same host. The Windows desktop and CLI require a pinned TLS certificate. Plain HTTP is available for disposable test clients only. Remote connections and web origins are unavailable. Do not expose the port through a proxy, tunnel or public network. Anyone who controls the server's OS account or database files has administrative access. Use an isolated server account and restrict the data directory to that account.

The server owns a dedicated SQLite database. Do not point a desktop, second worker, network drive or sync tool at that database. The operator CLI is an administrative interface on the server host. Use a separate data directory for personal workspaces. The service calls the same engine scheduler every two seconds and maintains a single process lock.

## Connect the Windows desktop over TLS

1. As server operator, select an isolated server data directory and initialize a workspace. Verify each human's identity, assign a grant, and enroll a device as described below. Keep the enrollment record in `team.local`. Provide the device UUID and the original secret UUID through a protected channel to that user. The password verifier in the enrollment record cannot replace the original secret.
2. With the server data directory selected, run the commands below. Initialization is a one-time step. Keep `team-key.local` private on the server. Give the user only the public `team.pem` and independently confirm its SHA-256 digest.

```powershell
$server = '.\target\debug\agentdesk-team-server.exe'
& $server init-tls
if ($LASTEXITCODE) { throw 'TLS initialization failed' }
Get-FileHash -Algorithm SHA256 (Join-Path $env:AGENTDESK_DATA_DIR 'team.pem')
& $server serve-tls
if ($LASTEXITCODE) { throw 'Team service stopped unexpectedly' }
```

**Existing pilot enrollments** — Device-only filenames and credential targets are no longer used. Recheck the public certificate and provision the scoped entries below for the intended local workspace. The application does not migrate or delete old credentials. Neither the workspace name nor the path authenticates a member. The server still enforces the enrollment. This separates requests within the app under a trusted Windows user account. It cannot isolate a workspace from other software controlled by that same OS user.

3. In a separate personal session, run `agentdesk doctor --json` to locate the client data root. Copy the verified certificate there as `team-<local slug>-<device UUID>.pem`, replacing both placeholders with the personal workspace slug and lowercase device UUID. Keep it as a regular file. Do not install a system-wide trust anchor.
4. Open Windows Credential Manager, then Windows Credentials and Add a generic credential. Enter `AgentDesk/team/<local slug>/<device UUID>` for the address, the enrolled member ID for the user name and the original secret UUID for the password. The server derives the actual member and team workspace from enrollment. The client ignores the user name.
5. In the desktop Team controls, enter only the device UUID. To try the CLI, select the personal workspace named in the certificate and credential in place of `personal`. These commands send no local workspace contents. A successful health response confirms transport only. Reading tasks also tests authentication.

```powershell
$device = Read-Host 'Device UUID'
$cli = '.\target\debug\agentdesk.exe'
& $cli --workspace personal action team-call "device=$device" operation=health
if ($LASTEXITCODE) { throw 'Check the certificate and TLS service' }
& $cli --workspace personal action team-call "device=$device" operation=tasks
if ($LASTEXITCODE) { throw 'Check enrollment and membership' }
```

Use the operation names and fields in the protocol section without the `/v1/` prefix. For sensitive fields such as a temporary device lease, supply a JSON string map through `action team-call --stdin`. Never include the enrollment secret in a request field. Windows Credential Manager supplies it directly to the Rust client.

The client uses only `https://127.0.0.1:39147` and trusts only the selected server certificate. It bypasses proxies and refuses redirects, compression and automatic retries. Requests are limited to 8 KiB and responses to 1 MiB. The connection timeout is two seconds and total timeout is twelve seconds. If the certificate changes, verify the new digest with the operator before replacing the local copy. After any lost response, refresh team state before retrying. Offline changes are never applied to the shared workspace.

## Exercise two clients

From the repository root, run `cargo test --locked -p agentdesk-team-server`. The tests use synthetic users, ephemeral loopback ports for HTTP and a free port 39147 for the pinned client. They create a draft via the demo runtime, race two task claims, test a reviewer against an outdated fingerprint, revoke membership, fence an old lease after regrant, check replay safety and disconnect the server. Service tests also check expired completion and clock rollback. No remote service or cloud account is used.

### Optional Windows session credential test

The normal suite skips Credential Manager. To exercise native enrollment explicitly, ensure the team port is free and run this one test on Windows.

```powershell
cargo test --locked -p agentdesk-team-server tls::windows_enrollment::credential_manager_device -- --ignored --exact --test-threads=1
if ($LASTEXITCODE) { throw 'Synthetic enrollment check failed' }
```

The fixture creates separate temporary client and server directories, generates a fresh device UUID and secret, and pins the disposable server certificate. It checks the exact generated credential name for absence before writing one generic Windows credential with session persistence. It accepts no credential target or secret from the caller and never enumerates credentials. The normal engine command must read the synthetic task over TLS and reject reviewer access for the worker.

The guard verifies the session credential still matches the generated value before removing it. Cleanup runs before propagating request errors and during ordinary panic unwinding. The test checks that the exact target is absent and that the client can no longer read it. Abrupt process termination can bypass cleanup. Session persistence limits the lifetime to the current Windows sign-in. This check covers the local credential and authenticated client path. It does not enroll any real member or test multiple Windows accounts.

For an interactive trial, build both binaries and start from a **fresh** PowerShell session. Use one unique random device secret per user. Do not paste credentials into command arguments, record transcripts or commit the server directory.

```powershell
cargo build --locked -p agentdesk-cli -p agentdesk-team-server
if ($LASTEXITCODE) { throw 'Build failed' }
$env:AGENTDESK_DATA_DIR = Join-Path ([IO.Path]::GetTempPath()) ([guid]::NewGuid().ToString())
$cli = '.\target\debug\agentdesk.exe'
$server = '.\target\debug\agentdesk-team-server.exe'
& $cli demo init --template existing --workspace sample
if ($LASTEXITCODE) { throw 'Setup failed' }
& $cli --workspace sample action task id=T1 title=Review
if ($LASTEXITCODE) { throw 'Task failed' }
$headers = @{}
foreach ($actor in 'dev-1','dev-2') {
    & $cli --workspace sample action grant "id=$actor" role=worker
    if ($LASTEXITCODE) { throw 'Grant failed' }
    $secret = [guid]::NewGuid().ToString()
    $row = $secret | & $server enroll sample $actor
    if ($LASTEXITCODE) { throw 'Enrollment failed' }
    $row | Add-Content -Encoding ascii (Join-Path $env:AGENTDESK_DATA_DIR 'team.local')
    $device = ($row | ConvertFrom-Json).device
    $headers[$actor] = @{ Authorization = "Bearer $device.$secret" }
}
Remove-Variable secret
$process = Start-Process -FilePath $server -ArgumentList 'serve' -WindowStyle Hidden -PassThru
$base = 'http://127.0.0.1:39147/v1'
Start-Sleep -Seconds 2
if ($process.HasExited) { throw 'Server unavailable' }
Invoke-RestMethod "$base/health"
$body = '{"task":"T1"}'
Invoke-RestMethod "$base/claim" -Method Post -Headers $headers['dev-1'] -ContentType application/json -Body $body
Invoke-RestMethod "$base/tasks" -Method Post -Headers $headers['dev-2'] -ContentType application/json -Body '{}'
& $cli --workspace sample action revoke id=dev-1
if ($LASTEXITCODE) { throw 'Revocation failed' }
Stop-Process -InputObject $process
Remove-Variable headers
Remove-Item Env:AGENTDESK_DATA_DIR
```

For foreground operation, use `agentdesk-team-server serve` and stop with Ctrl+C. Enrollment reads a random lower-case UUID v4 secret from stdin. Save only the printed enrollment record in `team.local`, one ASCII JSON row per line. It contains a random device ID, user, workspace and salted Argon2id verifier. The client must retain its secret in protected storage. The trial keeps it in memory. Confirm the user's identity out of band before enrollment. Role labels do not imply membership. The owner is never an enrollment target.

Revoke a member immediately with the server CLI. To retire a device, revoke its member, stop the service, remove the appropriate enrollment row, restart and grant any remaining authorized users again. Restarting invalidates all outstanding leases. A stolen bearer credential can impersonate its device until revoked. Never share credentials.

## Protocol version 1

Use GET `/v1/health` for the supported capabilities. Other requests use POST, JSON bodies of at most 8 KiB and an `Authorization` header of the form `Bearer <device>.<secret>`. The server chooses identity and workspace from trusted enrollment. Requests with unknown fields are rejected.

| Endpoint | JSON fields | Result |
| --- | --- | --- |
| `/v1/tasks` | none | Visible workspace tasks |
| `/v1/claim` | task | Durable claim by the enrolled worker |
| `/v1/lease` | task | A 90-second device claim for an already claimed task |
| `/v1/relinquish` | task, lease | Revokes the device lease and keeps task ownership |
| `/v1/complete` | task, lease | One successful transition to done |
| `/v1/reviews` | none | Pending drafts for an enrolled reviewer |
| `/v1/decide` | id, fingerprint, decision | Exact draft decision of approved, rejected or changes |

Only the worker who owns a claimed task can lease it. Reviewers retain read access to tasks. Completion and relinquishment require the same device, worker, workspace, task and workspace version. Any workspace write invalidates prior leases in that workspace, even on unrelated tasks. Read tasks again and request a new lease. A newly assigned worker can request one immediately. A lease is single-use, including after an uncertain completion. Check task status before retrying.

### Release review with separate human grants

Use the existing-team preset. Enroll three separate verified human users with distinct credentials following the enrollment procedure above. Give the developer the `worker` grant, the CTO the `release` grant and the CMO the `marketing` grant. The administrator sets each grant on the server host. Job titles alone cannot authorize release or copy decisions. Each member holds one grant at a time. Changing a grant can invalidate earlier decisions.

```powershell
& $cli --workspace sample action grant id=dev-1 role=worker
if ($LASTEXITCODE) { throw 'Developer grant failed' }
& $cli --workspace sample action grant id=cto role=release
if ($LASTEXITCODE) { throw 'Release grant failed' }
& $cli --workspace sample action grant id=cmo role=marketing
if ($LASTEXITCODE) { throw 'Marketing grant failed' }
```

In the HTTP protocol each field is a string. Submit the observed revision as a decimal string. Each edit and confirmation creates a new revision. Read the updated queue before making a decision. A developer can submit the same evidence for an announcement and a support article as two distinct records. Review and approve each separately.

| Endpoint | Required grant | JSON fields and result |
| --- | --- | --- |
| `/v1/post_create` | worker | Provide `title`, `copy` describing observed behavior, `destination` and `evidence` from the developer. The server records the authenticated submitter. |
| `/v1/post_list` | release or marketing | Send an empty object. Returns active team posts with the current evidence, copy, destination, human provenance, fingerprint and expiry. Local owner posts and delivery receipts stay private. |
| `/v1/post_confirm` | release | Provide `id`, `revision` and `live` describing where and when this change shipped. The submitter cannot confirm their own evidence. |
| `/v1/post_edit` | marketing | Provide `id`, `revision`, exact final `copy` and `destination` after release confirmation. Prepare copy with an assistant through a separate reviewed handoff if desired. |
| `/v1/post_decide` | marketing | Provide `id`, `fingerprint` and `decision` of approve, reject or changes. The marketing editor must have supplied copy after the most recent confirmation. |
| `/v1/post_receipt` | marketing | The approving reviewer provides `id`, `fingerprint` and `receipt` from a manual external handoff. Optional fields are `prepared_minutes`, `review_minutes`, `corrections` and `qualified`. |

The server checks credentials, membership and active human status at request time. It records who attested each fact. It cannot verify the actual deployment environment or truth of submitted evidence. Nothing is published through these endpoints. The marketing reviewer must be distinct from both the developer and release approver. A changed target, changed copy, renewed release confirmation, revocation or expired review blocks the old approval. Revoking the evidence submitter withdraws undelivered records. Revoking the release approver or marketing reviewer resets affected drafts for fresh confirmation. A database restore requires new developer submissions for undelivered team posts. Keep completed receipts and check them before retrying a handoff.

The loopback test `release_evidence_requires_distinct_human_grants_and_current_copy` exercises three authenticated clients with synthetic evidence, rejection of a stale destination, revocation, fresh review and a single simulated receipt.

Task completion requires the same device, member, workspace, task and workspace version. Any intervening workspace write forces a refresh. Leases live only in server memory and never unlock external tools. A client losing the response should read current state before retrying. Failed connections and authorization errors leave the client offline or denied. A client cannot commit shared writes locally. Return codes include 401 for invalid credentials, 403 for denied actions, 409 for conflicting state and 429 for authentication saturation.

## Moving beyond the pilot

For remote access, design authenticated TLS transport, hardware-backed device enrollment, credential rotation and identity-provider mapping before widening the listener. Keep tool paths and private credentials on the device. Native remote tool execution, enterprise SSO and managed hosting remain future work.

To move to PostgreSQL, implement a new repository adapter with conditional version updates, unique workspace keys and atomic audit writes. Quiesce workers, migrate a verified backup, compare IDs, versions, permissions and event counts, and start only one scheduler against the new store. Retain the old store offline until restore checks pass.
