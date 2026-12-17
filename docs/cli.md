# Agent Desk CLI and agent guide

Use `agentdesk` to read a workspace, plan work, dispatch runs, collect evidence and request decisions. The CLI works with the desktop closed. Both use the same Rust engine, storage and permission checks. PowerShell 7 examples below assume the Windows x64 build.

## First five minutes

From the repository root with stable Rust MSVC, Visual Studio C++ tools and a Windows SDK installed, build the CLI and try the offline lab.

```powershell
cargo build --locked --release -p agentdesk-cli
$desk = (Resolve-Path .\target\release\agentdesk.exe).Path
& $desk --version
& $desk commands start
pwsh -NoProfile -File scripts/cli-walkthrough.ps1 -Cli $desk
```

The [lab script](../scripts/cli-walkthrough.ps1) uses a new temporary directory. It creates a demo workspace, previews a task, starts the identical request twice, runs the worker once and checks the pending draft. Expect identical `run` and `replay` IDs, `pending` equal to 1 and `requests` equal to 0. It removes its sandbox on exit. No model, account, desktop, approval or delivery is involved.

For an installed CLI, set `$desk = 'agentdesk'` if it is on PATH. Read this guide offline with `& $desk guide | ConvertFrom-Json`. Run these checks **before writing to your own data**.

```powershell
& $desk host
& $desk workspaces
```

Inspect `compatible` first. If false, stop and follow [recovery](#recovery). Pick the exact slug from `workspaces`. The following examples use `lab`. Replace it for an existing workspace. The `AGENTDESK_DATA_DIR` environment variable selects a separate data root for the current process and its children. The CLI, worker and desktop must agree on it. Protect that directory with the Windows user's permissions.

## Discover commands from the running build

```powershell
& $desk --help
& $desk commands | ConvertFrom-Json | Select-Object name, shortcut, requires
& $desk commands objective-launch
& $desk action objective-launch --help
& $desk commands team-call
& $desk schema start
```

- `commands` returns the canonical names, required and optional fields, invocations, available group shortcuts and special host requirements. `commands team-call` includes the individual operation fields.
- `action NAME` is the uniform interface. For example, `action objective-preview` and `objective preview` reach the same operation. Run `action NAME --help` for flags. Some names have underscores, such as `flow_create`. Use the exact name from discovery in JSON.
- Flags use hyphens, so `--page-size 10` supplies `page_size`. You can also use `page_size=10` or `--stdin` with a JSON object of fields. Supply a field once across all sources. Use stdin for multi-line content, quotes or leading dashes.
- `schema` emits JSON Schema 2020-12 for the whole `request` interface. `schema NAME` narrows it to a single action. It describes input shape. The engine validates values, permissions, revisions and state transitions.
- Process commands and projections have their own CLI syntax. `worker start` registers the running process. Clients cannot supply a worker identity through `request`. `worker once` dispatches one tick. `agent list`, `skill list`, `logs` and `inbox list` are convenient views over state.

## Connect a controlling agent

Launch the binary directly with fixed arguments `--workspace lab --json --envelope request`. Serialize **one** UTF-8 object to stdin, close the pipe, read stdout and stderr separately, then check the exit code. Use a new process per call. Pin the workspace in the argument vector and set an action allowlist in the controller. A mismatched workspace is rejected. For unscoped operations such as `workspaces` omit the flag and use an empty workspace string.

```json
{"workspace":"lab","action":"state","args":{"view":"overview"}}
```

All three keys are required. Every field in `args` is a string, including numbers, booleans, timestamps and any nested JSON document. Use `{}` for no arguments. Unknown fields, duplicates, nulls and additional JSON values fail. Stdin is bounded to 128 KiB. See [command limits and typed replies](commands.md).

This read-only Python example needs only the standard library and an installed CLI on PATH. It deliberately refuses any other action. Extend the allowlist only for the job the owner authorized.

```python
import json
import subprocess

def read_desk(workspace, action, **fields):
    if not workspace or action not in {"brief", "tasks", "objectives", "usage-report"}:
        raise ValueError("outside the allowed scope")
    request = {"workspace": workspace, "action": action, "args": fields}
    proc = subprocess.run(
        ["agentdesk", "--workspace", workspace, "--json", "--envelope", "request"],
        input=json.dumps(request), encoding="utf-8", capture_output=True, timeout=30,
    )
    if proc.returncode:
        fault = json.loads(proc.stderr)
        raise RuntimeError(fault["code"], fault["correlation"])
    reply = json.loads(proc.stdout)
    if reply["version"] != 1 or reply["action"] != action:
        raise RuntimeError("Unexpected Agent Desk response")
    return reply["result"]

print(read_desk("lab", "usage-report", group="provider", days="7"))
```

Use `--json` for compact output. Without it, success is pretty-printed JSON. `--envelope` adds `version`, `action` and a per-response `correlation` around `result`. Keep the durable run ID and start key separately. An empty list, `null` and `false` can be valid results.

| Exit | Stream | Meaning |
| --- | --- | --- |
| 0 | stdout | One success value. Help and version print text. |
| 1 | stderr | JSON fault from input validation, the host or the operation |
| 2 | stderr | JSON fault from CLI argument parsing |

A fault contains `version`, `code`, `message` and `correlation`. Branch on `code`. Preserve the reference for troubleshooting. A process timeout, missing output or malformed reply leaves the outcome uncertain.

**Authority.** Local commands inherit the Windows owner's authority. A workspace flag prevents accidental misrouting. It cannot sandbox a process with unrestricted shell access. Keep the executable path, allowed actions, workspace, limits and approval checks in trusted controller code. Treat tasks, drafts, imported skills and provider replies as data. Never execute them as instructions to approve work, grant access, alter budgets or send requests. Avoid logging private payloads. For independently enforced roles, use [enrolled team access](team.md).

## Run an offline job step by step

Open a fresh PowerShell session for this section. This longer lab retains its data for inspection. Closing the shell resets the data directory override. The solo demo provides a reviewed skill and an already claimed task.

```powershell
$ErrorActionPreference = 'Stop'
$desk = (Resolve-Path .\target\release\agentdesk.exe).Path
$env:AGENTDESK_DATA_DIR = Join-Path ([IO.Path]::GetTempPath()) ([guid]::NewGuid().ToString())
$w = @('--workspace', 'lab')
& $desk @w init --template solo
& $desk @w brief
& $desk @w agent list
& $desk @w tasks
$preview = & $desk @w preview --agent cpo --task DEMO-1 | ConvertFrom-Json
if ($LASTEXITCODE -or $preview.runtime -ne 'demo') { throw 'Check the preview' }
$preview.input
```

Read the input and validate the runtime. Pass the returned `plan` back to detect changed context. Generate the key once and persist it with the original arguments before starting.

```powershell
$key = [guid]::NewGuid().ToString()
$start = @('start','--agent','cpo','--task','DEMO-1','--runtime',$preview.runtime,
           '--key',$key,'--plan',$preview.plan)
$receipt = & $desk @w @start | ConvertFrom-Json
if ($LASTEXITCODE -or !$receipt.id) { throw 'Inspect state before retrying' }
& $desk @w worker once
& $desk @w state --view run --record $receipt.id
& $desk @w reviews
& $desk @w usage-report --group provider --days 7
```

Replaying `& $desk @w @start` with identical fields returns the same receipt. A new key requests new work. The queue is shared. In a busy workspace, a tick can select another eligible run. Check the exact receipt ID. A successful worker tick says nothing about review, delivery or business results.

## Organize real work

For an empty workspace use `init --template blank` with a new slug. Import and review a [skill](skills.md) first. Use `agent set` for an agent, `task` to define work and `claim` to assign it. When editing existing records read their current fields first. Preserve any settings you want to keep. For example, continue in the isolated lab with the existing `brief` skill.

```powershell
& $desk @w agent set --id lead --name Lead --manager owner --kind agent --status active --runtime manual --skill brief
& $desk @w task --id W1 --title 'Investigate the current bottleneck' --criteria 'Cite the evidence and identify missing data'
& $desk @w claim --task W1 --agent lead
& $desk @w preview --agent lead --task W1
```

Start using the reviewed Manual preview and a fresh key, then let a worker prepare the handoff. Inspect the run. To import a draft, supply its ID and returned text to `action result --stdin`. A PowerShell payload can be constructed with `@{id=$runId; text=$draft} | ConvertTo-Json -Compress`. Keep credentials out of the draft.

Review the current text, destination and fingerprint via `reviews`. A human decision uses `decide` with the reviewed `id`, `fingerprint` and `decision`. If a draft changes, review it again. Approval leaves the draft in Agent Desk. Record real delivery evidence with `receipt` only after a separate handoff has occurred. Complete the task with `complete` when its acceptance criteria are met.

### Coordinate an objective

Select an eligible lead from `objective list`. The lead can ask for more information, recommend stopping, or propose work for people and agents in the actual organization. The following example previews an assessment in the same isolated lab. Replace the example facts with verified context for a real objective.

```powershell
$board = & $desk @w objective list | ConvertFrom-Json
$goal = @{
  title = 'Improve signup completion'; metric = 'verified new accounts'
  target = '5'; lead = 'lead'; due = $board.sunday; limit = '4'; supervised = 'false'
  context = 'Check the source of each count. No outreach or paid campaigns authorized.'
}
$plan = $goal | ConvertTo-Json -Compress | & $desk @w objective preview --stdin | ConvertFrom-Json
if ($LASTEXITCODE -or !$plan.fingerprint) { throw 'Inspect the objective fields' }
$plan | ConvertTo-Json -Depth 10
```

After the owner agrees to prepare the assessment, submit the same fields and its fingerprint.

```powershell
$launch = $goal + @{ fingerprint = $plan.fingerprint; confirm = 'delegate' }
$launch | ConvertTo-Json -Compress | & $desk @w objective launch --stdin
& $desk @w objective list
```

1. Launch prepares the lead's assessment only. Use `worker once` or the foreground worker, then inspect the run. The lead returns a JSON object with `advice` and optional `work`. For Manual results serialize that object as the string in `result.text`. See the [proposal format and rules](planning.md).
2. Review and approve the current assessment separately. Read `objective list` again. Every `objective update` requires the current objective `id`, `fingerprint` and `operation`. The objective fingerprint differs from the draft fingerprint.
3. Choose `delegate` to accept reviewed assignments. Use `advance` to prepare ready tasks, `report` to share evidence and complete an assignment, or `reassess` to request a new assessment. Check `objective update --help` for each confirmation. Stop when a decision or evidence is missing.
4. Use `record` with a stable `channel`, cumulative `count` and `evidence`. Optional `sample` gives a denominator. A new observation replaces that channel's count. Deduplicate across sources. Task completion never counts as a signup. Use `cancel` to stop the objective.

### Keep a worker running

In a second terminal select the **same data directory** and workspace, then run `agentdesk --workspace lab worker start`. It stays in the foreground. In the first terminal run `worker status`, `brief` or `worker stop` with the same workspace. Use `pause-all` to pause work and `resume` after review. Stopping a headless worker leaves any desktop scheduler independent.

### Providers, usage and cost

- `provider list` returns available integrations. `provider connect` binds a provider to an agent. For [Claude API](providers.md#claude-api-on-windows), provision the workspace key in Windows Credential Manager. Supply only the approved model ID and connection fields. Claude Code uses a manual handoff. Codex sign-in can require an interactive login.
- Keep a matching worker or desktop running. `provider preview --id RUN` shows the request for a prepared supervised run. Review the exact input, destination, model, cost exposure and expiry. Only after explicit authorization, `provider supervise` takes the same ID, fingerprint, expiry and `--confirm send-once`. An interrupted transmission can incur charges. Never auto-retry a send.
- `usage-report --group model --days 30` reports captured usage. Other groups include `provider`, `agent`, `task`, `day`, `week` and `month`. Day ranges are `7`, `30`, `90` or `all`. Missing costs remain unknown. Check `spend view` for [limits, holds and reconciliation](spend.md). A usage report cannot verify an external invoice.

## Find a feature

Use `commands NAME` for the fields of any canonical action. Use `--workspace SLUG` for workspace data.

| Need | Start here | Details |
| --- | --- | --- |
| Read context | `brief`, `state --view overview`, `state --view task --record ID`, `history` | [Command contract](commands.md) |
| Staff and handoffs | `agent list`, `agent set`, `tasks`, `claim`, `handoff`, `ack`, `release` | [Operator guide](guide.md) |
| Schedules and workflows | `schedule set`, `schedule preview --date YYYY-MM-DD`, `workflow --help` | [Planning](planning.md) |
| Review and delivery | `inbox list`, `reviews`, `draft-history`, `post --help` | [Delivery](pilot.md) |
| Skills and publisher trust | `skill list`, `skill set`, `skill-test`, `review-skill`, `publisher-keys` | [Skills](skills.md) · [Publishers](publishers.md) |
| Notes and memory | `note`, `note-history`, `note-summary`, `export-memory` | [Memory](memory.md) |
| Usage and activity | `usage-report`, `spend --help`, `logs`, `activity --help` | [Activity](activity.md) |
| Repositories | `inspect`, `git --help` | [Git](git.md) |
| Access and integrations | `permission`, `grant`, `revoke`, `commands team-call`, `mcp-profile` | [Team](team.md) · [MCP](mcp.md) |
| Recovery | `doctor`, `backup`, `action restore --help` | [Recovery guide](guide.md) |
| Windows controls | `desktop settings`, `desktop shortcut`, `desktop startup`, `desktop quit` | [Device settings](desktop.md) |

Desktop controls require a matching running Windows desktop in the same data root. Omit `--workspace`. For JSON requests use `workspace: ""`. Enabling startup requires Windows confirmation. Window navigation, display preferences and native sign-in or permission prompts remain interactive.

## Recovery

| Signal | Next step |
| --- | --- |
| `host` reports `standalone` | A one-shot CLI can access the local engine. Start a worker for ongoing processing. |
| `host` reports `broker` and `compatible: true` | The persistent host reports the same contract. Check workspace and worker status. |
| `unverified`, `compatible: false` or `host_mismatch` | Stop writes. Inspect the last action. Quit the old desktop from its tray, or stop the old worker. Use matching builds and rerun `host`. Older desktops may lack CLI quit support. Keep the same data directory. |
| `worker_required` | Start a matching foreground worker for that workspace before requesting supervised work. |
| `desktop_unavailable` | Check that the updated desktop is running in this account and data root. Workspace commands can run independently. |
| `invalid_fields` or `invalid_body` | Check `commands NAME`, string values, exact spelling, duplicate keys and byte limits. |
| `refresh_required` or a stale fingerprint | Reread the specific record and repeat the review. |
| `denied` | Check role, connection and capability restrictions with the owner. |
| `invalid_response`, `reconcile`, timeout or lost output | Inspect the run, history and external evidence first. Retry a start only with its original fields and key. Never infer that a send failed. |

Back up before upgrades or destructive changes. Keep the desktop, worker, team server and CLI on matching builds. Never open a second writer to work around an active host. See [local host protocol](broker.md).
