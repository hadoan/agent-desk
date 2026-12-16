# Planning and review

The planning crate reads values supplied by the engine. It has no database, clock, shell or network access. The engine saves the board in the same optimistic transaction as its audit event. Run `cargo test --locked -p planning` for the domain checks.

## Start with a preset

Use Blank for a new organization. Solo sets up eight assistants. Existing assigns six human seats and one marketing assistant. Software keeps product and engineering, Marketing keeps the CMO and four specialists, and Personal starts with one assistant. The owner is a separate principal. Human seats do not acquire permissions through reporting lines.

[The solo definition](../templates/solo.json) and [the existing organization](../templates/existing.json) are editable UTF-8 examples. Add a role with a unique ID, role title, department, goal, manager ID, kind (`human` or `agent`) and `times` array. Use `owner` for a direct report. Only agents can have starts. For example, append this object to the existing roles for optional engineering help.

```json
{
  "id":"quality","role":"Engineering assistant","department":"Engineering",
  "manager":"cto","kind":"agent","times":[],
  "goal":"Read the latest workload and test guidance. Flag missing regression coverage without duplicating reviews or changing code."
}
```

Preset assistants start with the offline demo and a [role-specific method](presets.md). The demonstration fixture and agent definitions without a method use the general brief. Select manual handoff for real work. The preset grants no tool or publication authority. A manager can reference direct-report result IDs, age and disposition without copying private notes. Missing and stale reports remain visible. Review each definition before import.

Use a separate test data directory in this PowerShell session.

```powershell
$env:AGENTDESK_DATA_DIR = Join-Path ([IO.Path]::GetTempPath()) ([guid]::NewGuid().ToString())
cargo build --locked -p agentdesk-cli
if ($LASTEXITCODE) { throw 'Build failed' }
$cli = '.\target\debug\agentdesk.exe'
$definition = Get-Content -Raw -Encoding utf8 .\templates\existing.json
@{definition=$definition} | ConvertTo-Json -Compress | & $cli --workspace sample action init --stdin
if ($LASTEXITCODE) { throw 'Import failed' }
& $cli --workspace sample action export-template
```

The exported JSON string preserves seat kinds, reporting lines, assigned built-in method names and recurrence definitions. It aliases seats and removes free text including objectives. Supply generic titles again before reuse. No credentials, account references, runtime bindings, active jobs, approvals, skills from private sources, task data or memory are included. Imported schedules are disabled. The format does not yet package custom skills or graphs. Import those separately after review.

## Clock rules

Each start has an IANA zone and a 24-hour `HH:MM` value. The short `times` array defaults to daily starts in Europe/Berlin. An optional `schedules` array can instead contain objects such as `{"time":"09:10","zone":"Europe/Berlin","rule":"custom:Mon,Fri"}`.

| Rule | Interpretation |
| --- | --- |
| `manual` | No automatic slots |
| `daily` | Every local calendar day |
| `weekdays` | Monday through Friday |
| `weekly:Tue` | One named weekday |
| `custom:Mon,Wed,Fri` | A set of named weekdays |
| `interval:60:0` | Every 60 elapsed minutes starting at UTC second zero. The anchor takes precedence over wall time. |

Append `;from=2026-03-01;to=2026-10-31` for inclusive calendar bounds. Nonexistent wall times are skipped. A repeated time uses the first instant. Elapsed intervals keep both instants. Preview includes disabled definitions. The solo preset has 22 starts and one coordinator brief at 09:45 on ordinary days and both 2026 Berlin transitions. The brief marker identifies a slot. The demo does not perform autonomous management.

## Walk through a decision

Create a solo workspace, then use `action flow_create --stdin` with `name` and `steps`. The latter field is a JSON string containing an array of steps. Every source starts ready. Ready siblings may advance in either order. The join waits for both.

```powershell
& $cli demo init --template solo --workspace study
if ($LASTEXITCODE) { throw 'Demo init failed' }
$steps = @'
[
 {"id":"finding","actor":"seo","title":"Record a search question"},
 {"id":"brief","actor":"cmo","title":"Evaluate demand","after":["finding"]},
 {"id":"scope","actor":"cpo","title":"Define acceptance criteria","after":["brief"]},
 {"id":"risk","actor":"cto","title":"Evaluate release risk","after":["brief"]},
 {"id":"decision","actor":"owner","title":"Choose whether to proceed","gate":true,"after":["scope","risk"]},
 {"id":"revision","actor":"cmo","title":"Revise scope","when":"rejected","after":["decision"]}
]
'@
@{name='Research decision';steps=$steps} | ConvertTo-Json -Compress | & $cli --workspace study action flow_create --stdin
if ($LASTEXITCODE) { throw 'Workflow rejected' }
& $cli --workspace study action flow_advance id=flow-1 step=finding decision=done 'evidence=Question in sample brief'
```

Inspect `action state` for the current board. Repeat with the next ready step and its evidence. Submit `approve` or `reject` for a gate. Only the authenticated local owner may make a gate decision. A manual non-gate step accepts `done`, `reject` or up to two `retry` outcomes. A `when` value of `rejected` waits for at least one rejected parent. `always` runs when all parents settle. Default success paths skip rejected branches. Pass the current `revision` to reject stale changes. Every human gate decision requires this field, including purely manual workflows. Cancel with `action flow_cancel id=flow-1`. Each graph is pinned to one instance. To change it, start a new one.

### Advance from local evidence

In Workflows, choose a **Completion rule** for each non-gate step. The engine evaluates these rules in dependency order when the workspace changes. A rule reads existing evidence only. It never schedules a provider, claims work, publishes content or executes a command. Automatic transitions and their triggering workspace change are persisted together. A pause suspends automatic progression.

| `automation` | Inputs | Completion condition |
|---|---|---|
| `manual` (default) | Owner-entered evidence | Explicit decision |
| `task_done` | `task` owned by the step actor | Pinned task and its dependencies are complete |
| `approved_run` | `task` and an existing successful `run` for the same actor | Pinned draft is approved and unexpired, or has a delivery receipt |
| `collect` | One or more `after` parents, actor `owner` | Record references and hashes of completed parent evidence |

Automatic steps use the success branch and cannot serve as human gates. A gate always requires an explicit owner decision. An automatic step cannot be marked done by hand. The engine checks active membership, review policy, task binding and current evidence before advancing. Changed or unavailable evidence can block an active instance. Inspect the sources, cancel a stale instance and create a fresh graph. Finished graphs retain their historical outcomes. Use **Compare evidence** to compare two recorded entries line by line. Local rules record source references and digests, leaving the full draft in its original review.

For example, use the following steps in a demo workspace. After saving, complete the assigned task in Work. Inspect the current revision before approving. Automated workflows require `revision` on every `flow_advance`. Replaying an old revision cannot advance a step twice.

```json
[
  {"id":"work","title":"Wait for completion","automation":"task_done","actor":"cpo","task":"DEMO-1"},
  {"id":"review","title":"Check the outcome","actor":"owner","after":["work"],"gate":true},
  {"id":"record","title":"Collect evidence","actor":"owner","after":["review"],"automation":"collect"}
]
```

Run `cargo test --locked -p engine --test workflow` to reproduce the restart and owner-gate check. Run `cargo test --locked -p planning workflow::` for source changes, rejection paths, permission loss, expiry, retry bounds and parallel joins.

## Release copy and manual delivery

Use the existing-team preset for a practice release. Record a developer's observed behavior in `evidence`. Obtain release confirmation from the CTO. Prepare an announcement and a support article as separate posts with exact channels and audiences. Review both with the CMO.

The local owner records these attestations in a personal workspace. For independently verified human decisions, use the [team release protocol](team.md#release-review-with-separate-human-grants). A developer submits the initial evidence, a release approver confirms deployment and a marketing reviewer supplies the final copy and decision. The owner cannot substitute a local decision on a team post. A fresh team submission is required after restoring undelivered team work.

| Action | Required string fields |
| --- | --- |
| `post_create` | `title`, `copy`, `destination`, `evidence` |
| `post_confirm` | `id`, `live` containing the confirmed release and environment |
| `post_edit` | `id`, `copy`, `destination` |
| `post_decide` | `id`, `fingerprint`, `decision` of approve, reject or changes |
| `post_receipt` | `id`, `fingerprint`, `receipt` from the external human operator |
| `post_report` | No fields |

No channel sends automatically. A release must be confirmed before approval. Changes to copy, target or confirmation require a fresh decision. Read the fingerprint from the exact version reviewed. It expires after 48 hours. A receipt consumes that decision. Restoring a backup clears undelivered approval and confirmation state. Check external records before recording another receipt.

At receipt entry, optional integer strings `prepared_minutes`, `review_minutes`, `corrections` and `qualified` provide observed measurements. Count qualified requests only. The report compares consecutive 14-day delivery windows. Missing metrics and absent baselines return null. Approval seconds measure the final submitted version. Use synthetic evidence for practice and leave receipts blank until an actual handoff outside the app.
