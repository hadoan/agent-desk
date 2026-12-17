# Monetary holds and reconciliation

The local owner can record one monetary ledger per workspace. This is separate from the monthly run-count budget. No command in this ledger contacts a provider, charges an account or authorizes a model call. Demo and manual runs do not generate bills automatically. A run reference here is an accounting key supplied by the operator. It does not create an execution record.

## AI usage and costs

Open **Settings → AI usage and costs → Show report**. The report refreshes every minute while open. Use **Refresh report** after a run finishes. Select a provider, model, agent or task breakdown, or group by UTC day, ISO week or month. The bars compare reported token totals. The report includes the current UTC day in each rolling window.

The equivalent owner CLI query is `agentdesk --workspace trial action usage-report group=model days=30`. Choose `provider`, `model`, `agent`, `task`, `day`, `week` or `month` and `7`, `30`, `90` or `all`. The CLI defaults to all time by provider. Totals include every matching attempt even when the response shows only the 100 largest groups or latest calendar periods.

Each supervised model attempt counts once by start time. Interrupted and in-progress attempts can lack usage. The totals sum only reported counters. A zero subtotal with missing counts cannot establish zero usage. Demo, manual imports and local modules are excluded. Claude cache writes and reads are counted separately from ordinary input. Older records without cache counters remain unpriced.

The estimated USD subtotal covers only requests with all four counters and a recognized Claude API model. The engine multiplies each category by its [standard Anthropic price](https://platform.claude.com/docs/en/about-claude/pricing) per million tokens, including the five-minute write rate. Rates are bundled in `crates/engine/src/usage.rs` and applied at report time. Historical estimates can change after updates. Discounts, special service tiers and taxes are excluded. Codex subscription and local endpoint usage contribute tokens only. No account data is fetched. Estimates never change holds, budget alerts, approvals or confirmed charges. Use the statement workflow below for reconciliation.

## Set limits

Configure the workspace before setting limits for a role. Choose a single currency for the life of the ledger. USD, EUR and GBP use cents or pence. VND uses whole đồng. Enter nonnegative integer minor units with no decimals, grouping or signs. Monetary amounts in responses are decimal strings.

The following practice session creates a disposable workspace. It reserves €1.20 of a €5.00 marketing limit within a €20.00 workspace budget. Neither setting enables paid work.

```powershell
$env:AGENTDESK_DATA_DIR = Join-Path ([IO.Path]::GetTempPath()) ([guid]::NewGuid().ToString())
cargo build --locked -p agentdesk-cli
if ($LASTEXITCODE) { throw 'Build failed' }
$cli = '.\target\debug\agentdesk.exe'
& $cli demo init --template solo --workspace trial
if ($LASTEXITCODE) { throw 'Workspace creation failed' }
function Invoke-DeskLedger {
    & $cli --workspace trial action @args
    if ($LASTEXITCODE) { throw 'Ledger action failed' }
}
Invoke-DeskLedger spend-config currency=EUR monthly=2000 per_run=250 alert_percent=80
Invoke-DeskLedger spend-config agent=cmo currency=EUR monthly=500 per_run=150 alert_percent=75
Invoke-DeskLedger spend-reserve run=sample-01 agent=cmo currency=EUR bound=120
Invoke-DeskLedger spend-entry run=sample-01
Invoke-DeskLedger spend-settle run=sample-01 currency=EUR actual=unknown
Invoke-DeskLedger spend-view
Invoke-DeskLedger spend-settle run=sample-01 currency=EUR actual=98
Invoke-DeskLedger spend-reserve run=sample-02 agent=cmo currency=EUR bound=100
Invoke-DeskLedger spend-release run=sample-02 reason=not-dispatched
Invoke-DeskLedger spend-view
# Keep this temporary root only for the statement example below.
```

## Interpret the result

* A reservation needs a positive, enforceable upper bound. An estimate without a ceiling is insufficient. Neither the workspace nor the role can exceed its monthly or per-run limit. A zero per-run limit pauses new reservations. Lowering a limit leaves existing liabilities intact.
* `known` totals confirmed charges. `held` includes the full upper bound of all outstanding reservations. `remaining` subtracts both. A role's `effective_remaining` and `effective_per_run` also reflect the workspace ceiling. Check `paused` before relying on available capacity.
* `alert` becomes true at the configured percentage of monthly capacity, including holds. The threshold defaults to 80 and accepts integers from 1 to 100. This flag appears in the query response. It does not trigger a system notification.
* Set `actual=unknown` when work may have been billed but no confirmed figure is available. The hold remains, `unknown` counts these entries, and `spent` is null until reconciliation. Supply the verified amount later, including zero only when confirmed. A charge above the original bound is recorded in full and stops new reservations during its accounting month.
* Use `spend-release` only with evidence that the reserved work was never dispatched. Provide a short non-sensitive reason. An unknown charge requires reconciliation and cannot be released. A settled or released record cannot be reopened.
* Each UTC calendar month begins with a fresh budget. Unresolved holds carry forward until settled or released. A late confirmed charge is attributed to the month of the reservation. There is no currency conversion.
* Repeating the same reservation returns its current status without another hold. A different amount, currency or agent conflicts. Repeating an identical final settlement or release is safe. If two clients race, the workspace version check can reject one save. Refresh the entry and workspace before retrying. Never infer that a provider failed from a missing response.

Run `cargo test --locked -p engine spend::tests` for arithmetic, rollover, unknown charges, replay, finalization and competing SQLite reservations.

## Reconcile a verified statement

In **Settings → Access and limits → Spending limits**, choose the workspace scope and open **Reconcile a statement**. Paste a statement you have verified independently. Choose **Match charges**. Review the run IDs, UTC reservation months, original bounds and amounts. Confirm the workspace ID before recording charges. The desktop and CLI use the same local owner command. Agent Desk never fetches a bill or initiates a payment.

Each JSON document identifies exactly one workspace and its configured currency. Supply 1–100 rows and at most 65,536 UTF-8 bytes. Each row needs a unique opaque invoice line reference, an existing reservation key, the exact agent, its original UTC month and a confirmed amount as an integer string in minor units. Keep identifiers short and free of whitespace. Omit uncertain charges and personal information. A missing row leaves its hold intact. Include zero only when confirmed.

To try the CLI after the practice session above, keep its temporary data directory selected. Use a fresh reservation for this example.

~~~powershell
$hold = & $cli --workspace trial action spend-reserve run=sample-03 agent=cmo currency=EUR bound=120 | ConvertFrom-Json
if ($LASTEXITCODE) { throw 'Reservation failed' }
$statement = @{
    workspace='trial'
    currency='EUR'
    rows=@(@{reference='sample-line-03'; run='sample-03'; agent='cmo'; month=$hold.month; actual='98'})
} | ConvertTo-Json -Depth 4 -Compress
$review = @{statement=$statement} | ConvertTo-Json -Compress |
    & $cli --workspace trial action spend-preview --stdin | ConvertFrom-Json
if ($LASTEXITCODE) { throw 'Statement does not match' }
$review.rows | Format-Table
~~~

After comparing every row with the original statement, submit the unchanged statement and review fingerprint.

~~~powershell
@{statement=$statement; fingerprint=$review.fingerprint; confirm='trial'} |
    ConvertTo-Json -Compress | & $cli --workspace trial action spend-reconcile --stdin
if ($LASTEXITCODE) { throw 'Recheck the workspace and preview again' }
Remove-Item Env:AGENTDESK_DATA_DIR
~~~

One conflicting row rejects the entire batch. Any change to the workspace version invalidates the preview. Preview again after a lost reply. An exact repeated charge is marked `already_matched` and creates no second debit. The displayed total includes these lines. Reusing the same reference for a different run fails. Manual final settlements and releases cannot be replaced. The ledger records a hash of the external reference with the confirmed amount. The raw statement is not saved. Restore keeps the current ledger. A charge above its reservation remains visible and blocks new reservations for the affected month.

This is automatic matching of owner-supplied evidence. The owner verifies the statement's origin and accuracy. Unsupported paid dispatch stays blocked. Unknown token counts do not establish an amount.
