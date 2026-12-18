# Tool adapters and execution evidence

Use the [CLI walkthrough](cli.md#run-the-execution-harness) to grant a tool, inspect a result or revoke access. The same worker serves the local desktop. A tool is a permissioned operation. A skill supplies instructions for choosing and using operations. Installing a skill never grants access.

## Included operations

The engine offers a matched tool to the agent preparing objective work. The selection agent can see which capabilities its team has. The worker rechecks the exact run, claim, task and policy, profile, reviewed skills and grant revision before execution. A work run can request one operation. Additional work uses the normal decision and budget path. An ordinary response remains a draft.

The engine measures JSON counters and inspects text at a pinned Git commit locally. A patch grant permits a single exact substitution in a clean ticket worktree. The prepared change must stage exactly the selected ordinary file. To allow a commit, include the SHA-256 of the entire expected resulting file as stored in the Git index. The engine requires a passing owner-defined check and a matching digest before committing. A Git operation never executes a test from the proposed changes. Keep untrusted code out of privileged CI.

For example, the following PowerShell builds a recipe for a previously selected local repository, a separate existing worktree parent, and a tracked document with a unique substring. Use paths and assertions that you reviewed. Do not select credential files.

```powershell
$base = (git -C $repo rev-parse HEAD).Trim()
$recipe = @{
    tool = @{
        kind='patch'; repo=$repo; parent=$parent; base=$base; issue=37
        file='copy.md'; find='Start here'; contains='Try the preview'
    }
    metric='matching links'; comparison='eq'; target=1
} | ConvertTo-Json -Compress -Depth 6
& $desk @w harness grant --id link-copy --agent $agent --objective $id --description 'Test the reviewed link wording' --recipe $recipe --confirm local
```

The work response may request the following edit.

```json
{"tool":"link-copy","hypothesis":"The page will contain one link with the proposed wording","replacement":"Try the preview"}
```

The baseline and the observed value are literal occurrence counts. They say nothing about whether visitors will click. Maintain a separate experiment for the actual outcome. The worktree remains available for review. In this example its directory is `ticket-37` and the local branch is `desk/ticket-37`.

## Browser steps

A `browser` tool lets an agent take one step in a signed-in [embedded browser](browser.md) tab. Create it with `browser grant` so the recipe is bound to the reviewed profile revision, account and reviewed write sites. Browsing can reach any public HTTPS site, including other signed-in sessions in the profile. Capabilities are `browser_read`, `browser_interact` and `browser_write`. A write is external: it needs the `external` confirmation, has one use and names the destination, field, button and the SHA-256 of the reviewed text.

The option offered to the agent carries a bounded, sanitized page description as untrusted data. The agent adds a `browser` object to its request, for example `{"tool":"shop-read","hypothesis":"The dashboard lists open orders","browser":{"action":"observe"}}`. Unknown actions, unknown fields and out-of-scope steps are rejected before anything reaches the page. The worker rechecks the grant, expiry, tab controller, control generation and signed-in account immediately before dispatch.

A write is verified by reading the site's receipt in a separate tab. Without a verified receipt the execution moves to `checking` and then `needs_reconciliation`. Inspection never repeats the write.

## Reference adapter

Build the included offline checker with `cargo build --locked --release -p adapters --bin agentdesk-check`. It replays JSON equality checks against an immutable set of actual and expected observations. The `test` and `browser` scopes both compare previously captured assertions. The checker does not open a browser or execute JavaScript. Use a separately reviewed driver to run fresh browser tests.

```powershell
$exe = (Resolve-Path .\target\release\agentdesk-check.exe).Path
$caseFile = Join-Path ([IO.Path]::GetTempPath()) ("assertions-" + [guid]::NewGuid() + ".json")
[IO.File]::WriteAllText($caseFile,'[{"actual":204,"expected":204},{"actual":0,"expected":0}]')
$recipe = @{
    metric='passed assertions'; comparison='eq'; target=2
    tool=@{
        kind='bridge'; capability='test'; target=$caseFile; executable=$exe
        sha256=(Get-FileHash $exe).Hash.ToLowerInvariant()
        artifact=(Get-FileHash $caseFile).Hash.ToLowerInvariant()
    }
} | ConvertTo-Json -Compress -Depth 6
& $desk @w harness grant --agent $agent --objective $id --id replay --description 'Verify both synthetic cases' --recipe $recipe --confirm local
```

A moved or changed input causes the checker to refuse the operation. Write a new policy for a new immutable suite. For an intentionally changing aggregate, use the built-in measure recipe instead.

## Live read-only observations

Build `cargo build --locked --release -p adapters --bin agentdesk-observe`. The bridge reads an owner-approved JSON policy. The grant's target is the absolute policy path and the artifact is its SHA-256. A policy binds one probe to an expiry, required file digests, stop files and a private receipt directory. Store these outside the repository. Use a different grant for each metric. The program checks these controls before probing and again before writing evidence.

The example below uses a disposable data source. Use the CLI walkthrough to choose the workspace, objective and agent. In production, have a trusted monitor atomically replace the snapshot. Set `as_of` to the actual data cutoff in Unix seconds. Never refresh the timestamp of an old measurement. Omit a metric when the source is incomplete.

```powershell
$exe = (Resolve-Path .\target\release\agentdesk-observe.exe).Path
$dir = New-Item -ItemType Directory -Path (Join-Path ([IO.Path]::GetTempPath()) ([guid]::NewGuid().ToString()))
$source = Join-Path $dir.FullName 'snapshot.json'
$marker = Join-Path $dir.FullName 'enabled'
$file = Join-Path $dir.FullName 'policy.json'
$now = [DateTimeOffset]::UtcNow.ToUnixTimeSeconds()
[IO.File]::WriteAllText($marker, $id)
$snapshot = @{source='report'; as_of=$now; metrics=@{accepted=7}}
[IO.File]::WriteAllText($source, ($snapshot | ConvertTo-Json -Compress))
$policy = @{
    expires=$now + 3600; pins=@{$marker=(Get-FileHash $marker).Hash.ToLowerInvariant()}
    stop=@((Join-Path $dir.FullName 'STOP')); receipts=$dir.FullName
    probe=@{kind='aggregate'; source='report'; file=$source; metric='accepted'; max_age=600}
}
[IO.File]::WriteAllText($file, ($policy | ConvertTo-Json -Depth 6 -Compress))
$recipe = @{
    metric='Accepted cases'; comparison='gte'; target=8
    tool=@{
        kind='bridge'; capability='analytics'; executable=$exe; target=$file
        sha256=(Get-FileHash $exe).Hash.ToLowerInvariant()
        artifact=(Get-FileHash $file).Hash.ToLowerInvariant()
    }
} | ConvertTo-Json -Depth 6 -Compress
& $desk @w harness grant --agent $agent --objective $id --id report --description 'Read accepted cases through the monitor cutoff' --recipe $recipe --uses 2 --complete false --confirm local
```

| Probe | Capability | Evidence and limits |
|---|---|---|
| `aggregate` | `analytics` | One integer from the named source. A missing field, future timestamp, stale cutoff or source mismatch produces no measurement. |
| `health` | `test` | One GET to the configured HTTPS `url`. Redirects are not followed. Compare with 200. A zero means the 11-second deadline elapsed without an HTTP status. |
| `journey` | `browser` | Opens `start` in a fresh headless Chromium context at `width` and `height`. Optionally clicks the `reveal` selector, checks the `link` against the exact `destination`, follows it and waits for the `visible` selector. Returns 1 for visibility and 0 for an unmet check or browser wait timeout. |

For browser checks specify absolute `python` and `browser` executable paths and include both digests in `pins`. Use a trusted Python installation with Playwright and a compatible Chromium. The bridge embeds the check and accepts no script from the agent. Review the installed runtime and its dependencies separately. Choose public pages and non-mutating controls. The probe allows GET requests for the selected documents and their first-party static assets, blocks telemetry writes and does not fill or submit forms. To isolate one external stylesheet dependency, `empty_stylesheet_host` can name a host that receives an empty local CSS response instead of a blocked request. This control does not validate the remote stylesheet.

Receipts use the observation timestamp and a digest of a local record. Inspection reads the original record without repeating the browser or network request. Keep the receipt folder private and preserve it across restarts. Stop files, missing or changed pins, and expiration also block inspection. Unavailable evidence can leave an execution awaiting reconciliation. Read-only diagnostics should generally use `--complete false`. Use separate business evidence to update the objective.

## Long-running release jobs

Build `cargo build --locked --release -p adapters --bin agentdesk-dispatch` to connect a trusted local release worker. The bridge only exchanges files. It cannot run commands or publish by itself. A separate service-specific worker is necessary. Use a new private directory per release. Never reuse or clear a request directory to retry an ambiguous operation.

1. Review the exact release, review gates, approved head and target, verification procedure, expiry and rollback. Pin the worker and its configuration in a local `manifest.json`. Have the worker validate the manifest digest from a trusted source and check every dependency. Keep secrets outside the manifest.
2. Register a `bridge` recipe with capability `release`, the absolute manifest path as `target`, its SHA-256 as `artifact`, and the compiled dispatcher's path and digest. Use one operation, an observed target of 1 and comparison `eq`. Select a worker agent with the release skill. Use the external confirmation only for the authorized destination.
3. When the agent requests the tool, the dispatcher atomically reserves `request.json`. Inspection cannot create a request. A second operation ID cannot claim the same release. The worker must check the ID against the live Agent Desk execution, grant, objective, enrollment, task ownership, successful run and reviewed skills. Files alone never authorize release. Acquire an exclusive claim before acting, honor STOP, pause and revocation, and recheck before each material effect.
4. The normal worker holds the operation for reconciliation while the local release runs. Keep the enrollment active and do not replay the release. The service worker should verify the actual rollout and write `receipt.json` atomically in the same directory using the v1 response format below. Report 1 for verified success or 0 for a confirmed failure. If uncertain, preserve the hold. Then request `execution recover --id ID` for the held operation and verify the outcome with `execution inspect --id ID`.

The directory, worker and account permissions are a trust boundary. The dispatcher checks the pinned manifest, operation identity and response envelope. It cannot determine whether a remote service actually deployed an artifact. Stop files block new dispatches and receipt inspection. They cannot undo earlier effects.

## Trusted program protocol

A bridge has a fixed absolute executable path, SHA-256, capability, target and artifact. The owner selects the program. It receives one argument, `--agentdesk-tool-v1`, a private working directory and a cleared environment with the operating system root preserved when available. It runs under the local account and can exercise that account's permissions. **Only register a program you trust**. This boundary limits lifetime and input. It does not sandbox the executable. Never register a shell, script interpreter or arbitrary command server. Each call has a 15-second deadline and a 256 KiB output limit. Use a durable service for longer jobs.

The worker writes one JSON request to standard input, then closes the pipe. A typical request looks like this.

```json
{
  "version": 1,
  "id": "d50698da-0075-4ceb-bc41-329466e46a88",
  "operation": "execute",
  "capability": "test",
  "target": "suite-42",
  "artifact": "1111111111111111111111111111111111111111111111111111111111111111"
}
```

A successful process exits with code zero and writes a single JSON object to standard output. The engine rejects unknown fields, wrong version, operation ID, target, artifact or an invalid receipt. The observed value is an integer. The receipt is a short non-secret durable reference.

```json
{
  "version": 1,
  "id": "d50698da-0075-4ceb-bc41-329466e46a88",
  "target": "suite-42",
  "artifact": "1111111111111111111111111111111111111111111111111111111111111111",
  "receipt": "report-102",
  "observed": 2
}
```

For `inspect`, look up the same operation ID, capability, artifact and destination. Never start, resubmit or repeat an external action during inspection. Return the original receipt only if the result can be established. If the result is unknown, exit nonzero. After an uncertain attempt the worker tries a receipt check. Unresolved actions stay held. After investigation the owner can request another read-only check. Expired, revoked or replaced authority may require independent reconciliation at the destination.

## Connecting real services

Install a trusted, purpose-specific bridge for each service. Keep endpoint definitions, account selection and credentials in that installation. Do not pass keys, cookies, customer data or untrusted runtime arguments in recipes or receipts. Expect a single authorized target and an immutable artifact. Verify both before acting. A grant authorizes any eligible future work of that agent on that objective to request this exact operation, so grant external tools only after reviewing the artifact and intended account. No network service is enabled by default.

| Capability | Bridge responsibility | Evidence |
|---|---|---|
| `analytics`, `research` | Read a scoped aggregate or a reviewed public source | Dated source reference and integer observation |
| `test`, `browser` | Run an approved isolated suite or inspect its report | Immutable report reference and measured result |
| `pull_request` | Check repository, base, head and approvals, look for an existing draft before creating one | Draft PR reference and head verification |
| `release`, `rollback` | Check environment, release grant, exact build, rollout conditions and health | Deployment receipt and verified result |
| `publish` | Check channel, account, approved copy, audience and any required team review | Destination receipt and confirmed delivery |

Only the installed driver can verify what a remote service actually did. A matching JSON response is evidence from that driver. A bridge does not replace Agent Desk's separate workflow decisions, team approval checks, release review or publication ledger. No live vendor credentials or deployment destinations are shipped.
