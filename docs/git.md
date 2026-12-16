# Engineering connections

The workspace operation `inspect` accepts a `path` to an explicitly trusted, absolute local Git root. It runs Git for Windows from the standard Program Files location, or `/usr/bin/git` on Unix. It reports the current branch and commit, dirty state, presence of repository instructions, and SHA-256 fingerprints of resolved remote URLs. It leaves access unverified. An error means the repository is unavailable for inspection. No probe creates a repository, checks login or contacts a remote.

Use a separate private folder for operational documents and a separate product checkout. Keep this application’s source outside both. Avoid network drives, cloud database sync and shared checkouts. Local tasks own assignment and review state. The repository owns commits and GitHub owns issue and PR status. Do not copy raw context, credentials, database files or customer data to Git. A reviewer should open the actual target and compare the remote account, issue, branch, acceptance criteria, release scope and repository-specific contributor rules before any handoff.

## Local ticket workflow

Open Settings and select the engineering panel. Start with a claimed task, an active claimant, an unpaused workspace and the Local Git capability. Only the local workspace owner can authorize these actions. Use an existing repository with a configured repository-local identity and an existing, separate parent directory for worktrees. Never enter private keys, credentials or sensitive records as test evidence.

The CLI uses `agentdesk --workspace <workspace> action <action> field=value`. Quote fields containing spaces as one argument. Use one command at a time and inspect the response before authorizing a change.

| Action | Required string fields | Effect |
|---|---|---|
| `git-plan` | `task`, `path`, `parent`, positive numeric `issue`, `tests` | Reserve the issue and preview the base, branch, checkout path and test plan |
| `git-checkout` | `task`, plan `fingerprint` | Approve branch and worktree creation |
| `git-diff` | `task`, `list=true` | List new and modified file candidates without changing the index |
| `git-stage` | `task`, newline-separated `file` paths, successful check `evidence` | Stage the selected text files and return the complete diff and ticket |
| `git-diff` | `task` | Check and display the current approved candidate |
| `git-commit` | `task`, staged ticket `fingerprint` | Approve the exact tree and evidence, create one local commit and return its hash as `receipt` |
| `git-reconcile` | `task` | Inspect an interrupted operation after two minutes without repeating it |

After checkout, edit the linked worktree manually and run the authorized checks independently. Evidence is an owner attestation. Agent Desk never executes a test command from the ticket. Select **List changes** and check the files to include, or enter one relative path per line. Review every hunk before committing. Stage again after changes. The tool preserves unrelated unstaged edits and rejects unrelated staged changes. Resolve conflicting index entries yourself before retrying.

Select up to 16 new or modified UTF-8 text files, at most 1 MiB per file, 4 MiB total and 256 KiB of diff output. Use forward slashes and up to eight path components. Each component starts with a letter, digit or underscore and can also contain spaces, periods and hyphens. The maximum is 128 UTF-8 bytes per component and 240 per path. Hidden names, duplicate paths, case collisions, devices, links, directories, deletions, binary patches and common sensitive file types are unsupported. These checks do not replace a human review for private data. A file appearing in discovery still has to pass content validation.

For example, after checking the diff and test results locally, use PowerShell to request staging in a disposable workspace. Replace the sample task and filenames with the reviewed selection.

```powershell
agentdesk --workspace lab action git-diff task=TEST-1 list=true
$files = "src/main.rs`ntests/regression.rs"
agentdesk --workspace lab action git-stage task=TEST-1 "file=$files" "evidence=Verified the regression test passes"
```

Approvals expire after 15 minutes. A different workspace, task, claimant, access policy, target, staged tree or evidence requires fresh review. Refresh an expired plan or stage an expired change again. A Git operation first records its intent and releases the database lock. On interruption, inspect the retained branch and use reconciliation. Unexpected branch history, a changed base or partial checkout requires manual inspection. Never discard work to clear a claim.

## Local ticket adapter

The first two steps below support the workspace workflow. Delivery to a bare remote and the draft registry remain adapter-level operations tested with disposable repositories and simulated PRs.

1. `git::Ticket::checkout` creates a [linked worktree](https://git-scm.com/docs/git-worktree) outside the primary checkout. Branch creation is exclusive. A pre-existing branch or path requires inspection. Retain the checkout on conflict, expiry or error. Do not delete uncommitted changes.
2. Stage explicitly selected changes. Inspect the returned diff, review the entire index tree ID and supply verified check results. No untrusted build code runs. The adapter requires an existing repository-local Git identity and does not sign commits. Use a human handoff for repositories requiring sign-off, hooks, signing, special filters or checks unsupported here.
3. Approve an exact head and separate local bare repository. Delivery requires the expected upstream base, checks for an existing ticket branch, sends only the selected reference, and verifies the resulting head. No merge, force push, deployment or write to an integration branch is offered.
4. A draft registry looks up the branch and exact head before creation and again after ambiguous delivery. Reconcile a timeout by checking the branch, base, expected head and draft receipt before considering another request. Retain the worktree until a human confirms it is clean and no longer needed.

The adapter assumes trusted directories, Git installation, repository configuration and ACLs. The process runner clears inherited credentials, restricts Git protocols to file transport, suppresses interactive prompts and bounds individual processes and outputs. A Windows Job Object provides process lifetime management. These measures are insufficient to execute arbitrary untrusted repositories safely.

## GitHub adapter status

`github::Connection` is an opt-in library integration with [GitHub CLI](https://cli.github.com/manual/gh_api). It checks the approved native executable digest and current login, queries a repository and lists open issues and PRs. A separately confirmed operation can create a private personal repository with a complete account inventory of fewer than 100 names. The draft registry checks permissions, repository identity, expected base and existing remote ticket head against the [pull request API](https://docs.github.com/en/rest/pulls/pulls). It requests exact payload confirmation before draft creation. The operator must independently verify access, issue identity and branch publication. No network Git push, Projects automation or PR updates are exposed. A missing login or ambiguous response requires human review in the browser.

These live operations have no desktop or CLI binding. Before enabling them, add durable scoped authorization and receipts, explicit installation selection, account pinning across operations, private settings and revocation tests. Keep all external writes disabled by default. No live GitHub account or endpoint participates in the tests.

## Reproduce AD-08

```powershell
cargo test --locked -p engine --lib engineering:: -- --nocapture
cargo test --locked -p adapters --lib git::tests
cargo test --locked -p adapters --test tickets -- --nocapture
```

The test creates synthetic data under a Unicode temporary path with spaces. It preserves a dirty primary checkout, checks exclusive branch ownership, rejects a failed check and stale tree, delivers distinct product and engineering changes to a local bare repository, and simulates a lost response after draft creation. It checks exactly one draft per ticket. The simulated registry does not establish live GitHub readiness.
