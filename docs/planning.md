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

## Objectives and delegation

An objective starts with a question for an active agent. The lead makes a recommendation using the actual roster and workload, role goals, permitted context, deadline, remaining runs and observations. Agent Desk supplies no business plan or fixed list of departments. A model can recommend doing nothing, ask for more evidence, propose parallel investigations or sequence a smaller set of tasks. A human can also supply the assessment.

1. In **Agents**, configure the lead and relevant assistants for Manual or Codex with a reviewed skill. For a Manual agent, use a [supervised connection](providers.md) or work in your own terminal. A demo agent cannot propose or receive objective work. Active human reports can receive tasks.
2. In **Objectives**, enter a title, metric, target, lead, UTC deadline and run limit. Optionally add a comparison metric and constraints. For example, to track five new accounts, define what counts, specify the audience, describe existing traffic, and state whether advertising is authorized. The deadline defaults to the current Sunday. The run cap includes assessments, manual starts and cancelled runs. It cannot grant funds. Existing [spending and approval rules](spend.md) apply. Enable supervised requests only if desired.
3. **Preview brief** then **Prepare lead assessment**. This creates a task for the lead only. Keep the desktop or headless worker running. Open the assessment and select its run. Review before each provider request or import a manual response. A provider never runs automatically. The brief and task criteria are workspace records. Keep private details and credentials out.
4. Read the recommendation. If the lead needs information, **Ask the lead to reassess** with your answer. If the plan is acceptable, approve the exact draft in its run. Return to Objectives and confirm **Delegate reviewed work** after inspecting the assignees, titles, dependencies and criteria. Approval alone never assigns work. A different team, changed response or expired approval can invalidate the plan.
5. The engine creates tasks and handoffs together. It prepares eligible runs without sending them. **Prepare ready tasks** checks again after limits, pauses or capacity conflicts. Changed assignments need manual review. Finish or cancel a live run before completing its task. Use **Share an outcome and complete a task** to pass an approved summary to downstream work and the lead. Ordinary completion shares status and result references without sharing full drafts. Once the delegated work is finished, Agent Desk prepares a new assessment when the target is still open and capacity remains.
6. **Record progress** from verified measurements. Name a source and enter its cumulative count with an evidence reference. A new measurement replaces that source's prior count. Use consistent source names and deduplicate across sources. The optional comparison count supplies a denominator for a percentage. No external analytics account is read. Completed tasks never increase progress. The daily brief shows remaining pace in UTC. The owner can request a new assessment when evidence changes.
7. Reaching the target or cancelling stops outstanding runs. Interrupted sends can still incur charges. The deadline blocks further starts and sends. Tasks and drafts remain for review. Correct totals before the deadline if necessary. Restoring a backup disables saved objectives.

### Lead decision protocol

The response must be one JSON object. Its `advice` field is a nonempty string with the decision or questions. The optional `work` array contains only proposed assignments. Each item must have a unique string `id`, an eligible roster ID in `agent`, a `title` and `criteria`. Optional `after` lists earlier IDs in the proposal. This ordering prevents cycles. Unknown fields, unavailable staff, stale decisions and malformed responses cannot trigger delegation. The owner may revise the draft and review again. A response never supplies a tool, credential, permission or destination. Proposed agent assignments must fit the remaining objective run budget. There is no separate step ceiling. Each objective supports 128 observations. A workspace can store 64 objectives.

### CLI

Read `action objectives` for current objectives, leads and dates. Supply `title`, `metric`, `target`, `lead`, `due` (YYYY-MM-DD), `limit` and `supervised` (true or false), with optional `context` and `base`, to `action objective-preview`. Repeat the fields with its `fingerprint` and `confirm=delegate` for `action objective-launch`. For `action objective-update`, use the current objective ID and fingerprint with one of the following operations.

| Operation | Additional fields |
|---|---|
| record | channel, count, evidence, optional sample |
| delegate | confirm=delegate, after draft approval |
| report | task, evidence, confirm=complete |
| reassess | evidence, confirm=prepare |
| advance | confirm=prepare |
| cancel | confirm=cancel |

## Copy a workspace definition

1. Open Settings in the source workspace. Select **Include workflow drafts** or **Include portable restrictions** if needed, then choose **Export template**. With both options off you get the original version 1 format. Either option selects version 2.
2. Review the JSON before sharing. The export replaces member IDs with `seat-1`, `seat-2` and so on. It preserves seat types, reporting lines, assignments to bundled methods and schedule rules, including their time zones. It removes names, goals, department text and source task IDs. Version 2 includes the IDs of bundled methods present in the workspace. Imported methods come from this installation. Custom skill text and scripts never travel with a template.
3. Choose **New workspace**, expand **Import template**, paste the JSON and choose **Review template**. Check the people and agent roles, goals, skills, schedules, workflow structure and denials before selecting a fresh workspace ID. Editing the JSON clears the preview. Creation validates the definition again. A template cannot grant team access, connect a runtime, import notes or start a schedule.
4. Check **Settings** for the imported restrictions. The export can include denials for the entire workspace, an agent seat or a built-in skill. A denial on an individual task or a custom skill blocks that option. No task, credential, account, budget, approval, execution record or publisher trust is copied. New workspace policy defaults apply wherever no restriction was copied. Review all permissions before starting work.
5. In **Workflows**, open an imported draft and choose **Edit a copy**. Exports replace graph and step titles and remap actors, dependencies and branch conditions. Task and run conditions keep their rule type with the old bindings removed. Choose local evidence and review the current actors, gates and conditions. **Create workflow** validates and saves a separate instance. The original draft remains available. A draft contributes no Inbox decision and cannot be advanced, approved or cancelled.

### Example with a human-led review

[Research review](../templates/research-review.json) defines three human leads, one research assistant and a disabled daily schedule. Its two denials block scheduled runs for the assistant and supervised drafting across the workspace. Its workflow draft sends a finding through a demand check, parallel product and engineering reviews and a final owner gate. Every step requires a local decision or evidence entered by a person. The graph itself runs no tools.

Paste the contents into **Import template** and select **Review template**. Expect four roles, one schedule, one workflow and two denials. Create the workspace, open **Workflows**, choose **Edit a copy** and create a local instance when ready. The original draft remains unchanged.

### Try a portable copy from PowerShell

Use the disposable sample created above. `template-preview` parses the supplied definition without creating a workspace. The `template` field is required by that command. When a definition is present it supplies the roles and workflow structure.

~~~powershell
$definition = & $cli --workspace sample action export-template workflows=true restrictions=true | ConvertFrom-Json
if ($LASTEXITCODE) { throw 'Review the source restrictions and workflow roles' }
$inputJson = @{template='personal'; definition=$definition} | ConvertTo-Json -Compress
$inputJson | & $cli --workspace sample action template-preview --stdin
if ($LASTEXITCODE) { throw 'Invalid workspace definition' }
# After reviewing the output, use a new workspace ID.
$inputJson | & $cli --workspace portable action init --stdin
if ($LASTEXITCODE) { throw 'Workspace creation failed' }
& $cli --workspace portable action state view=workflows
~~~

Both versions are bounded to 256 KiB of definition JSON, 128 seats and 512 disabled schedules. Version 2 permits 128 workflow drafts with up to 64 steps each, plus 2,048 restrictions. The encoded CLI request must also fit the command transport. Never put sensitive information in a template or pass private JSON on the command line.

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
