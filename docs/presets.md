# Offline role methods

Select a preset when creating a workspace. Open **Skills** to inspect the installed methods, then **Agents** to see which method each assistant uses. The package includes its approved source types, eligibility checks, working instructions, verification checklist and an offline example. Review the run preview before sharing any text with a provider. The Demo runtime produces a fixture. It does not evaluate these instructions or verify the source facts.

| Preset | Starting team | Method selection |
| --- | --- | --- |
| Blank | Local owner | Empty library |
| Solo | Eight assistants | One method per seat, plus optional quality, documentation, analysis, editorial, research and release methods |
| Existing | Six human seats and one marketing assistant | Release copy, with separate engineering and executive support and optional specialist methods |
| Software | Product and engineering assistants | Product and engineering delivery, verification and documentation |
| Marketing | Marketing lead and four specialist assistants | Demand review, search, community, social, email, editorial review, release copy, lead research and analytics |
| Personal | Executive assistant | Private daily agenda |
| Demo | Eight synthetic agent seats | The small, deterministic general brief fixture |

Every nonblank preset includes the general brief. All preset schedules start disabled. Human seats receive no automated methods or permissions. Changing a human seat to an assistant starts it in manual mode with the general brief. Select a specialist method deliberately. Adding a method to a library grants no filesystem, Git, messaging or publication authority.

## Choose a method

| Built-in method | Expected handoff or stop condition |
| --- | --- |
| [Decision brief](../templates/skills/decision-brief/SKILL.md) | Report one decision at the morning slot. Label missing or stale contributions. |
| [Product delivery](../templates/skills/product-delivery/SKILL.md) | Map an assigned issue to acceptance examples, an implementation scope and verification. |
| [Engineering delivery](../templates/skills/engineering-delivery/SKILL.md) | Check claim, base, test evidence and independent review before requesting a separate Git action. |
| [Demand review](../templates/skills/demand-review/SKILL.md) | Select one experiment and distinguish qualified requests from impressions. |
| [Search review](../templates/skills/search-review/SKILL.md) | Propose one page change and measurement plan. |
| [Community response](../templates/skills/community-response/SKILL.md) | Check the community rules and affiliation disclosure before drafting. |
| [Social update](../templates/skills/social-update/SKILL.md) | Verify the release or inbound request and select the intended account. |
| [Requested email](../templates/skills/requested-email/SKILL.md) | Stop without positive eligibility, suppression and duplicate checks. |
| [Release copy](../templates/skills/release-copy/SKILL.md) | Prepare separate announcement and support drafts after verified deployment. |
| [Engineering support](../templates/skills/engineering-support/SKILL.md) | Summarize workload and a test gap without starting a duplicate job. |
| [Executive support](../templates/skills/executive-support/SKILL.md) | Propose an agenda with unresolved conflicts for the human owner. |
| [QA plan](../templates/skills/qa-plan/SKILL.md) | Map each criterion to evidence and report coverage over total criteria. |
| [Documentation](../templates/skills/documentation/SKILL.md) | Prepare reproducible instructions with a recovery step. |
| [Business analysis](../templates/skills/business-analysis/SKILL.md) | Record conflicting rules and the decision needed to resolve them. |
| [Content review](../templates/skills/content-review/SKILL.md) | Check exact copy against evidence and list editorial changes. |
| [Lead research](../templates/skills/lead-research/SKILL.md) | Use approved aggregate observations only. Exclude individual contacts. |
| [Analytics](../templates/skills/analytics/SKILL.md) | Compare two reporting windows with qualification criteria and unknowns. |

These are methods for human or model review. Only operations implemented by the engine can enforce a business gate. The [release review protocol](team.md#release-review-with-separate-human-grants) checks distinct authenticated member grants. A standalone owner can record manual attestations. No preset sends external messages.

## Add optional seats

For occasional work, change the assigned method on an existing agent. If ownership, memory, schedules or permissions differ, create another agent. The [optional role definitions](../templates/optional-roles.json) include engineering support, executive support, QA, documentation, business analysis, search, content, social, demand research and analytics. They are an array of roles to append to the existing company definition. No optional seat starts automatically.

The following trial adds two assistants under the CTO and CEO in a disposable workspace. Run it from the repository root in a fresh PowerShell session after building the CLI.

```powershell
$env:AGENTDESK_DATA_DIR = Join-Path ([IO.Path]::GetTempPath()) ([guid]::NewGuid().ToString())
$cli = '.\target\debug\agentdesk.exe'
$team = Get-Content -Raw -Encoding utf8 .\templates\existing.json | ConvertFrom-Json
$options = Get-Content -Raw -Encoding utf8 .\templates\optional-roles.json | ConvertFrom-Json
$team.roles += @($options | Where-Object { $_.id -in 'eng-assistant','exec-assistant' })
$definition = $team | ConvertTo-Json -Compress -Depth 10
@{definition=$definition} | ConvertTo-Json -Compress | & $cli --workspace sample action init --stdin
if ($LASTEXITCODE) { throw 'Preset import failed' }
& $cli --workspace sample agent list
if ($LASTEXITCODE) { throw 'Agent list failed' }
& $cli --workspace sample action export-skill id=engineering-support
if ($LASTEXITCODE) { throw 'Method export failed' }
Remove-Item Env:AGENTDESK_DATA_DIR
```

## Provenance and isolation

Each role may reference one built-in ID with `skill`. The top-level `skills` array adds optional library methods. Unknown IDs, injected trust fields, duplicate library entries, tool declarations and external paths are outside this template format. Content comes only from the compiled registry. The normal package validator checks each text-only snapshot, which receives a content digest, preset origin and version. The reviewed flag represents the bundled method. It cannot authorize an imported revision or a business action.

Template exports preserve allowlisted assignment names and omit private text, unassigned library entries, custom package content and approval state. Reimport resolves those names to the receiving build's bundled versions. Review the resulting methods before use. To keep a custom revision, export its package separately and review it in the target workspace.

Existing workspaces are unchanged. Import a selected folder from `templates/skills` through the usual review flow if an older workspace needs a new method.

## Test evidence

Run `cargo test --locked -p engine --test presets` and `cargo test --locked -p planning`. The integration tests validate all 17 packaged methods, compare their digests with stored snapshots, inspect real run previews for each preset seat, and copy a team with optional specialists between isolated workspaces. The domain tests reject unrecognized references, trust injection and automatic methods on human seats. These checks cover package integrity and assignment. They do not measure model output quality. Use the offline check at the end of each skill for a manual review.
