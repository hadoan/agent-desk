# Optional team pilot

The server runs on one trusted host at `127.0.0.1:39147`. It accepts outbound client connections on that host. Remote connections, web origins and desktop team sign-in are unavailable. Use the included HTTP tests or a local test client. Do not expose the port through a proxy, tunnel or public network. Anyone who controls the server's OS account or database files has administrative access. Use an isolated server account and restrict the data directory to that account.

The server owns a dedicated SQLite database. Do not point a desktop, second worker, network drive or sync tool at that database. The operator CLI is an administrative interface on the server host. Use a separate data directory for personal workspaces. The service calls the same engine scheduler every two seconds and maintains a single process lock.

## Exercise two clients

From the repository root, run `cargo test --locked -p agentdesk-team-server`. The test uses an ephemeral loopback port and synthetic users. It creates a draft via the demo runtime, races two task claims, tests a reviewer against an outdated fingerprint, revokes membership, fences an old lease after regrant, checks replay safety and disconnects the server. A separate unit test checks elapsed time and clock rollback. No remote service or cloud account is used.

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

Task completion requires the same device, member, workspace, task and workspace version. Any intervening workspace write forces a refresh. Leases live only in server memory and never unlock external tools. A client losing the response should read current state before retrying. Failed connections and authorization errors leave the client offline or denied. A client cannot commit shared writes locally. Return codes include 401 for invalid credentials, 403 for denied actions, 409 for conflicting state and 429 for authentication saturation.

## Moving beyond the pilot

For remote access, design authenticated TLS transport, hardware-backed device enrollment, credential rotation and identity-provider mapping before widening the listener. Keep tool paths and private credentials on the device. Native remote tool execution, enterprise SSO and managed hosting remain future work.

To move to PostgreSQL, implement a new repository adapter with conditional version updates, unique workspace keys and atomic audit writes. Quiesce workers, migrate a verified backup, compare IDs, versions, permissions and event counts, and start only one scheduler against the new store. Retain the old store offline until restore checks pass.
