# Monetary holds and reconciliation

The local owner can record one monetary ledger per workspace. This is separate from the monthly run-count budget. No command in this ledger contacts a provider, charges an account or authorizes a model call. Demo and manual runs do not generate bills automatically. A run reference here is an accounting key supplied by the operator. It does not create an execution record.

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
Remove-Item Env:AGENTDESK_DATA_DIR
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
