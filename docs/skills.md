# Skill packages

See [multi-skill assignment and selection](cli.md#let-an-agent-choose-skills) for CLI and desktop instructions. Only reviewed revisions can be assigned. A task may restrict the available methods to a subset. Run details show both the pinned versions and the agent's own report of which methods it used. Changing an included revision invalidates affected pending work. Recheck a preview after editing an assignment. A portable workspace definition carries built-in methods only. Reimport and review local packages in the destination workspace.

A skill is a set of instructions and optional supporting files. Review each revision before assignment. Its name confers no permissions. The same name can appear under multiple source identities. Always check the chosen source, exact digest, license, audience and requested tools.

Package bytes are shared by digest. Source and trust belong to each skill ID and revision. Importing the same bytes from a folder or archive does not give the new ID the built-in label or another skill's approval. Earlier versions kept only one origin for identical packages. The editor displays Unknown when it cannot identify the original source. Check the original package and use a new ID if you need to establish its provenance.

## Social handoffs for Codex desktop

The [marketing skill examples](../examples/marketing) cover channel coordination, X, Reddit and a shared handoff method. Review and assign the relevant folders using the normal multi-skill workflow. Profile names and account details belong in workspace configuration. The background Codex provider remains text-only. An installed desktop plugin and an interactive desktop session are separate requirements for Computer Use.

The [desktop skill](../.agents/skills/agent-desk-social/SKILL.md) can receive a local preview. The [PowerShell adapter](../crates/adapters/social-handoff.ps1) reads a trusted local binding at `$env:LOCALAPPDATA\AgentDesk\<workspace>-tools\social-handoff\binding.json`. Store the workspace slug in `workspace`, objective ID in `objective`, permitted agent IDs in `participants`, local expiry in Unix seconds in `until`, verified Chrome directory name in `profile`, and the visible account label in `label`. Use the absolute CLI path in `agentdesk`, its uppercase SHA-256 in `digest` and the reviewed social-computer-handoff digest in `skillDigest`. Only the local operator may change these values. The binding selects a trusted executable and must stay outside the repository. Never include a password, token or browser session.

```powershell
pwsh -NoProfile -File crates/adapters/social-handoff.ps1 -Workspace $workspace -List
pwsh -NoProfile -File crates/adapters/social-handoff.ps1 -Workspace $workspace -Run $run
pwsh -NoProfile -File crates/adapters/social-handoff.ps1 -Workspace $workspace -Inbox
pwsh -NoProfile -File crates/adapters/social-handoff.ps1 -Workspace $workspace -Inbox -Watch
```

Listing shows candidate runs without draft content. A preview requires a single structured request, either alone or in one JSON code block. Search queries can also appear in a standalone JSON paragraph surrounded by notes. The parser excludes unrelated instructions, escapes content and restricts link targets. Previews remain local files until removed. Use a STOP file in the handoff folder to block new previews.

To route replies into the [desktop Handoffs queue](cli.md#hand-off-a-draft-for-human-review), add `-QueueRepliesFor reddit` or `-QueueRepliesFor x` to the inbox command. This opt-in operation writes pending cards through the local owner CLI. Run only one watcher per workspace.

```powershell
pwsh -NoProfile -File crates/adapters/social-handoff.ps1 -Workspace $workspace -Inbox -QueueRepliesFor reddit -Watch
```

Only pending replies for the selected channel can create a card. The adapter checks the objective, participant, skill revision, expiry and destination. It leaves existing cards alone when it finds the same source run or destination. The source run keeps its original approval state. The watcher cannot approve, post or record a receipt. Omitting `-QueueRepliesFor` keeps the inbox in preview mode.

Open the returned inbox file in the Chrome profile specified in the binding. The file groups eligible items, collapses exact duplicates, and counts malformed handoffs separately. The browser only offers destinations for searches and approved drafts. It never submits requests, posts or replies automatically. Keep the optional watcher running to rebuild the local file every minute. The browser refreshes visible tabs periodically and disables expired actions after three minutes without an update. A pause, STOP file, expired authorization or changed CLI stops the watcher. Restart the watcher after sign-out or reboot.

Neither the queue nor a preview is account verification or proof of delivery. Respect [X's automation rules](https://help.x.com/en/rules-and-policies/x-automation) and [Reddit's Responsible Builder Policy](https://support.reddithelp.com/hc/en-us/articles/42728983564564-Responsible-Builder-Policy).

Run `pwsh -NoProfile -File scripts/social-handoff-test.ps1` after building the debug CLI to exercise the local workflow with synthetic data.

## Verify an archive before import

In the Skills editor open **Check publisher signature offline**. Supply the local archive path, its detached manifest and an Ed25519 public key you have verified independently. Check the returned publisher, version, digest and fingerprint. **Import verified copy for review** rechecks the signature and digest against the package being imported and leaves the new revision unapproved. If the file changed, verify it again.

Workspaces accept unsigned archives until an owner first trusts or revokes a key. After that, every archive import requires a signed release from a trusted publisher. See [publisher keys](publishers.md#workspace-publisher-keys) for enrollment, revocation and trust limits.

The CLI supports the same check. Use a disposable workspace or select a workspace you own. The following example reads local public material only. Review the proof before running the separate import.

~~~powershell
$cli = '.\target\release\agentdesk.exe'
$archive = Read-Host 'Absolute path to .adskill'
$manifest = Get-Content -Raw -LiteralPath (Read-Host 'Path to signed manifest')
$key = Read-Host 'Independently checked public key'
$proof = @{archive=$archive; manifest=$manifest; public_key=$key} | ConvertTo-Json -Compress | & $cli --workspace sample action verify-publisher --stdin | ConvertFrom-Json
if ($LASTEXITCODE) {throw 'Signature check failed'}
$proof
~~~

~~~powershell
if (!$proof.digest) {throw 'Verify the archive first'}
@{archive=$archive; id='sample-skill'; expected_digest=$proof.digest; manifest=$manifest; public_key=$key} | ConvertTo-Json -Compress | & $cli --workspace sample action skill --stdin
if ($LASTEXITCODE) {throw 'Import failed'}
~~~

## Author a skill

Create a directory named `evidence-check` with this UTF-8 `SKILL.md` file. Use the same name in the front matter and folder.

```markdown
---
name: evidence-check
description: Identify missing evidence in a proposed release brief.
metadata:
  author: Example team
  version: "1"
---
Compare each claim with the supplied release notes.
List unsupported claims and ask the reviewer for a source.
Keep unconfirmed changes out of the announcement.
```

A useful example input is “The update is live worldwide. The only supplied evidence is a staging test.” The expected result flags the publication claim and requests production evidence. Check the actual draft independently. Structural validation cannot establish that a model will follow the instructions.

The reader implements a bounded subset of the [Agent Skills specification](https://agentskills.io/specification). Use a lowercase name with digits and single internal hyphens, at most 64 characters. A description is required and limited to 1,024 characters. Optional compatibility text is limited to 500 characters. A declared `allowed-tools` requirement marks a package incompatible with the text-only adapter. The library stores scripts as bytes and never invokes them. Imported skills cannot change contributor guidance or grant additional tools.

## Review a selected source

- Select an authorized project library such as `.agents/skills` or `.claude/skills`, an independent directory, or an explicitly approved personal library. Discovery visits immediate children only. It reads Markdown for metadata without loading the other assets or granting access.
- Select an individual folder to capture a snapshot. Review the manifest and compare file hashes with the last trusted version. A script edit changes the package digest even if the instructions stay identical.
- For a local Git import, specify a trusted repository, full commit object ID and slash-separated skill subdirectory. The adapter checks the repository root and reads blobs at that commit. It never switches branches, fetches content, executes filters or modifies the checkout. Symbolic refs, links and submodules are unsupported.
- Use only stable local directories controlled by the operator. Do not select a directory being rewritten concurrently by untrusted processes. Keep credentials, private records and unrelated files outside it. Every accepted file under the selected folder is included.

## Archive and export

The editor passes the displayed digest to both export commands. A changed review requires a refresh. From the CLI, supply `digest=<reviewed-digest>` with `export-skill` for the same check. Omitting it selects the currently reviewed revision. The `export-skill` command checks the reviewed skill ID, digest and Markdown for recognized credential markers. The `archive-skill` command checks the package name, relative paths and original bytes of every file in the selected snapshot, including auxiliary assets. If a check fails, the command refuses the export and leaves the reviewed revision unchanged. Remove the sensitive data at the source, then import and review a new revision. The check is heuristic and cannot detect every secret, especially in encoded assets. Inspect the complete package before sharing. Existing snapshots and backups remain private.

The Rust adapter exposes `author`, `discover`, `snapshot`, `from_git` and `from_archive`. A package supports `validate`, `manifest`, `archive` and `export`. These methods neither assign a revision nor approve it. A caller must separately authorize the source, destination and distribution rights.

The portable `.adskill` format uses uncompressed UTF-8 JSON Lines. Its first line carries schema version 1, name and a SHA-256 digest. Each remaining line carries a relative path and lowercase hexadecimal bytes. Only files are represented. The digest covers a version marker and sorted, length-prefixed paths and contents. Original Markdown bytes, line endings and binary assets are preserved. Executable flags, empty directories, provenance outside the package, approvals and run history are excluded. The format is **unencrypted**. The digest detects changes but does not authenticate a publisher. ZIP files and embedded archive extraction are unsupported.

Archive ingestion validates every entry before export. The reader rejects traversal, absolute paths, duplicate entries, case and directory collisions, Windows device names, alternate data streams, hidden paths, links and reparse points. It caps decoded content at 4 MiB, file count at 256, directory depth at 12 path components, Markdown at 48 KiB and YAML at 8 KiB. Directory scanning also counts folders toward the 256-entry bound. Export creates a new directory and new files only. A disk error may leave a partial directory. Inspect it and choose a new destination before retrying.

For a future catalog, the versioned manifest reports package name, description, license, compatibility, metadata, requested tools, digest, trust state, adaptation mode and per-file path, byte count and hash. Validate the package and independently verify publisher identity, license and provenance before accepting any registry entry. No online registry is contacted.

## Verification

Run `cargo test --locked -p adapters --lib skills::`. The offline fixtures cover Unicode and CRLF, binary round trips, changed scripts, tampered and duplicate archive entries, hard links, reserved names, traversal, case collisions, oversize limits and pinned Git data in a dirty checkout.

### Desktop and CLI

Choose Skills and New skill, then select Markdown, a local package directory, an explicit commit from a trusted local Git repository, or an .adskill archive. Discovery inspects only the parent you choose. Imported bytes are stored in the workspace SQLite database and included in new backups. The preview includes hashes and requested tools. A folder binding is rechecked at dispatch. For a pinned independent copy export the reviewed archive and import it under a new ID. Re-review before assignment. Export requires a new file in an existing private directory.

Use action discover path=DIR, action skill id=ID path=FOLDER, action skill id=ID repo=REPO revision=FULL_SHA subdir=.agents/skills/NAME, action skill id=ID archive=FILE and action archive-skill id=ID digest=HASH parent=DIR. Use --stdin with a JSON string map for paths containing sensitive identifiers. Historical folder imports remain on their previous digest algorithm until reimported.

## Review a change suggested by a run

Open a failed or successful run in Activity. Propose a revision against the exact active skill. Write a sanitized example, an instruction that must appear in the Markdown body and an expected outcome. For example, the input could be “Report A lists five items”, the required instruction “Cite the source” and the outcome “Give the correct count and identify the report”. Keep customer data and credentials out of these fields. Examples and assessments stay in the local workspace and its plaintext backups.

In Skills, compare the proposed text with the active version. A match in the YAML header or example input alone cannot pass the literal check. Then apply the candidate instructions to the example yourself. Enter your answer and the reasoning behind your assessment. “Five” would fall short because the reader cannot identify the source. “Report A lists five items” meets both requirements. Choose a verdict and confirm **Record assessment**. This records the owner's judgment. No model runs and the result cannot predict model behavior.

The assessment is final for that candidate. A failed check or superseded base blocks approval. Propose a corrected revision instead. A passing assessment still requires separate approval. Approving a different revision cancels unfinished work and invalidates outstanding decisions that used the old skill ID. Completed receipts remain available.

For a previously approved revision use **Restore snapshot** and confirm. Agent Desk checks the stored package and uses its immutable bytes independently of the original source folder. The Library marks this mode as **Offline snapshot**. To resume folder checks, approve the folder-backed version again. If the source differs, a new import and review is required. Older folder imports without stored packages need reimport before offline rollback. Unknown revisions cannot be restored by supplying a path.

CLI users can request `action skill-test` with `id`, `digest`, `input` and `expected` for the standalone literal check. To propose from a finished run use `action skill --stdin` with `id`, `run`, `base`, `text`, `input`, `expected` and `outcome` as a JSON string map. Existing CLI proposals that omit `outcome` retain the literal check only.

1. Read `skillChecks` from `action state`. Check the run, active base and proposed digest before evaluating the example.
2. Send `action evaluate-skill --stdin` with the exact `id`, `digest`, `run`, `base`, `input` and `outcome` from that check. Add `output` (your example answer), `reason` and `verdict` (`pass` or `fail`). Limits in UTF-8 bytes are 2,048 for input, 512 for the literal instruction, 1,024 each for outcome and reason and 4,096 for output.
3. Reload the check and review its stored evaluation. Approve a passing proposal with `action review-skill --stdin` using the exact `id`, `digest` and `evaluation` set to the returned `evaluation.fingerprint`. This fingerprint binds the answer and reasoning to the candidate, base, example and run. To restore an approved historical revision use `action restore-skill` with `id`, `digest` and `confirm=restore-snapshot`.
