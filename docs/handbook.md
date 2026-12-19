# Workspace handbook

Each workspace has one owner-written `AGENTS.md`. Agent Desk adds its text to the input of every run in that workspace, so every agent starts with the same background. Use it for what the workspace is for, its audience, products and links, voice and conventions, who does what, things never to do and a glossary.

The handbook is context only. It grants no permission, tool or approval. Task acceptance criteria, assigned skills and a repository's own contributor instructions take precedence. A workspace can also [link a source repository](#link-a-source-repository). Use [memory notes](memory.md) for facts that only some roles need and [skills](skills.md) for procedures.

## Where it lives

The file is `workspaces/<workspace>/AGENTS.md` inside the application data directory. `agentdesk doctor` prints that directory as `root`. Creating a workspace creates the folder and an empty file. For a workspace created by an earlier build, the folder appears the first time you open the handbook in the desktop or run `handbook show`.

A workspace named after a Windows device (`con`, `prn`, `aux`, `nul`, `com1` to `com9`, `lpt1` to `lpt9`) gets no folder and runs without a handbook.

The file stays outside the workspace database. A workspace backup, restore or exported template does not include it. Copy the folder yourself to keep or move it.

## Edit it

Open **Settings → Workspace handbook** in the desktop, or edit the file in any program. The next run input reads the file as it is at that moment. A run that already started keeps the text it was given.

From the CLI, read first and pass the digest you reviewed:

```powershell
$book = agentdesk --workspace study handbook show | ConvertFrom-Json
if ($LASTEXITCODE) { throw 'Read failed' }
$book.path
agentdesk --workspace study handbook set --file .\handbook.md --digest $book.digest --confirm study
if ($LASTEXITCODE) { throw 'Save failed' }
```

Omit `--digest` only while the handbook is empty. Use `--text` instead of `--file` for a short value. To start from a repository's guide, pass its `AGENTS.md` or README as `--file` and edit the result. Nothing is imported or kept in sync automatically.

A save through the desktop or CLI is refused with `refresh_required` when the file changed after you read it. Read it again and review the difference. Each such save moves the previous file to `history/` beside `AGENTS.md` and records `handbook-set` in the activity history. A direct edit in another program keeps no previous copy and leaves no activity entry.

Only the local workspace owner can read or replace the handbook through Agent Desk. The team protocol exposes no handbook command. Agents receive the text and cannot change it through Agent Desk.

## Link a source repository

The link is optional. It names a local Git repository that holds the workspace's source code. Its committed `AGENTS.md`, `AGENTS.override.md`, `CLAUDE.md` and `.claude/CLAUDE.md` in the root open every run input in the workspace, ahead of the assignment. Agents are told to follow them first: where the task, acceptance criteria, skills, notes or handbook conflict with them, the repository wins. The guides still grant no permission, tool or approval.

Set it under **Settings → Workspace handbook → Source repository**, or from the CLI:

```powershell
agentdesk --workspace study handbook repository --path D:\code\product --confirm study
```

Omit `--path` to remove the link. The path must be the top folder of a repository outside the data directory. `handbook show` reports it in `repository`, lists the supplied files in `guides` and gives any reason they cannot be used in `repository_problem`. The path is stored in `workspaces/<workspace>/repository` and is not included in agent inputs, backups or templates.

Agent Desk reads only those root files, together at most 32 KiB. Nothing else in the repository is read or sent, and `@path` imports inside `CLAUDE.md` are not expanded. Commit changes to the guides before the next run. While a guide has uncommitted changes, is untracked or ignored, looks like it holds a credential, or the folder is unavailable, `preview` and `start` fail with `repository_invalid` in that workspace. A repository without guides adds nothing.

Every agent in the workspace receives the guides, including agents connected to a remote provider. The [coding worker](cli.md#check-repository-instructions) takes its guides, nested ones included, from its own `--checkout` and does not add the linked repository.

## Limits

The file must be plain UTF-8 text of at most 8,192 bytes with no recognized credential. Agent Desk never shortens it. If the file is larger, is not text, is a link or contains a credential, `preview` and `start` fail with `handbook_invalid` in that workspace until you fix it. A scheduled occurrence in that time is recorded as blocked and is not retried. Autonomous selections also stop. `handbook show` reports the reason in `problem` and withholds the text. Other workspaces are unaffected. Saving a replacement through the desktop or CLI moves the unusable file to `history/`.

Credential detection is heuristic. Never put secrets, customer records or unreviewed private material in the handbook. Every agent in the workspace receives it, including agents connected to a remote provider.

## What an agent receives

A run input gains one block after the selected notes:

```text
--- Workspace handbook AGENTS.md sha256:1f2e3d4c5b6a ---
Background on this workspace, written by its owner for every agent. ...
<your text>
--- End of workspace handbook ---
```

The 12 hexadecimal characters are the start of the file's SHA-256, the same value `handbook show` returns as `digest`. The saved run input therefore shows exactly which text that agent saw. Changing the handbook changes the preview plan, so `start` with an older plan returns `refresh_required`.

The [coding worker](cli.md#check-repository-instructions) places the same block after the repository guides and before the owner instructions. An edit during a coding job applies to the next job.

An empty file adds nothing.

## Verify

Run `cargo test --locked -p engine --lib handbook`, `cargo test --locked -p engine --test handbook`, `cargo test --locked -p adapters --lib instructions` and `pnpm --dir apps/desktop exec vitest run --environment jsdom src/Handbook.test.tsx`. The tests use disposable folders, disposable Git repositories and the offline demo template.
