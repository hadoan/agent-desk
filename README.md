# Agent Desk by Corely

An open-source platform for managing humans and AI agents.

[agentdesk.corely.one](https://agentdesk.corely.one) · [github.com/hadoan/agent-desk](https://github.com/hadoan/agent-desk)

Agent Desk is CLI-first. Start with the [CLI and agent guide](docs/cli.md) to control a workspace from a terminal or a trusted agent. Assign tasks, coordinate objectives, run a worker, monitor usage and review drafts. The optional Windows desktop shares the CLI's engine, local data and permission checks.

**Independent architecture.** Agent Desk builds and runs without Corely code, accounts, services or infrastructure. It works offline without a model key. Demo provides a deterministic workflow. Manual lets you prepare input and bring back a draft for review. Schedules start disabled.

**Proposed license** · [Apache-2.0](LICENSE.candidate). This local candidate awaits owner approval and redistribution review.

**Providers.** Use `agentdesk provider list` to discover integrations. See [Codex with ChatGPT sign-in](docs/providers.md#codex-with-chatgpt-sign-in), [Claude API](docs/providers.md#claude-api-on-windows) and [usage and spending](docs/spend.md). Review each send individually or authorize a [bounded Codex team](docs/cli.md#run-a-codex-team-on-one-objective).

Upgrading to 0.1.24? Follow the [schema 12 upgrade steps](docs/guide.md#upgrade-an-existing-desk-to-0124) before opening existing data.

## Start with the CLI

On Windows x64, install stable Rust MSVC, Visual Studio C++ tools, a Windows SDK and PowerShell 7. From the repository root, build the binary and run the [offline walkthrough](scripts/cli-walkthrough.ps1) in a disposable workspace.

```powershell
cargo build --locked --release -p agentdesk-cli
$desk = '.\target\release\agentdesk.exe'
& $desk --help
& $desk commands
& $desk schema start
pwsh -NoProfile -File scripts/cli-walkthrough.ps1 -Cli $desk
```

To install the local build on your Cargo PATH, use `cargo install --locked --path apps/cli`. For existing data, run `& $desk host` first. If compatible, run `& $desk workspaces` and use the exact slug with `--workspace SLUG brief`. Keep all clients on matching builds.

**Agent integration.** Pipe a single JSON object into `agentdesk --json --envelope request`. Pin the workspace in the argument vector. Use `commands NAME` to discover fields and `schema NAME` to validate input shape. The [agent guide](docs/cli.md#connect-a-controlling-agent) includes Python and PowerShell examples, approval boundaries, replay rules and error handling. Read it offline with `& $desk guide | ConvertFrom-Json`.

**Multiple skills per agent.** [Assign reviewed methods](docs/cli.md#let-an-agent-choose-skills) in the desktop or with `agent set --skills`. Let the agent choose per task or limit a run to a subset. Inspect the exact revisions offered and which skills the agent reported using.

**Autonomous task selection.** [Let agents choose backlog work and discuss evidence](docs/cli.md#let-agents-choose-work-and-talk-to-teammates) within a specific objective. Use `autonomy status` for current decisions and `message list --objective ID` for the conversation. Selection is opt-in. The engine validates and saves the task claim and work run together.

**Execution harness.** [Grant tools and review experiments](docs/cli.md#run-the-execution-harness) from the CLI or **Objectives → Execution harness**. Agents can select an authorized operation, check its result and use the evidence in later decisions. See [tool adapters](docs/harness.md) for local worktrees, saved test results and external integrations.

## Optional Windows desktop

Use Windows x64, stable Rust MSVC, Visual Studio C++ tools, a Windows SDK, WebView2, Node 22 LTS, pnpm 10.26 and PowerShell 7. See [Windows prerequisites](https://v2.tauri.app/start/prerequisites/). Dependency installation and first builds need internet or cached packages. Runtime works offline.

```powershell
pnpm install --frozen-lockfile
pnpm --dir apps/desktop exec tauri dev
```

Choose **Open demo** and create a workspace. Select the shared calendar task on Today, preview the input and click **Run now**. Wait for a draft in Inbox. Verify the destination and copy before deciding. Approval does not publish. Closing the window keeps the scheduler running. Use the tray menu to open it again or Quit.

![Today in a synthetic workspace](docs/screens/today.jpg)

See [typed commands, replies and faults](docs/commands.md), [local worker control](docs/broker.md), [portable skills](docs/skills.md) and [monetary limits](docs/spend.md). The [walkthrough](docs/guide.md) covers manual work, schedules, skills, recovery and the CLI. See [architecture and decisions](docs/architecture.md), [planning](docs/planning.md), [runtime matrix and extension guide](docs/providers.md), [engineering](docs/git.md), [team pilot](docs/team.md), [third-party review](THIRD_PARTY.md) and [implementation ledger](docs/implementation/status.md).

## Local operation and review

- [Restricted provider host](docs/restricted.md) explains the import-free WebAssembly interface and approval for one supervised draft or one upcoming schedule slot. The example uses a deterministic text transformation.
- [Windows native provider host](docs/native.md) runs a separately provisioned standalone stdio v1 program in a restricted AppContainer. Test it offline with `pwsh -NoProfile -File scripts/restricted.ps1 -Native` after building the CLI.
- [Windows controls](docs/desktop.md) covers the optional show shortcut and sign-in startup.
- [Role methods](docs/presets.md), [workspace memory](docs/memory.md), the [workspace handbook](docs/handbook.md) and [activity history](docs/activity.md) describe what travels with a template, what remains in the workspace and what the operator can export.
- [Delivery comparison](docs/pilot.md) shows two 14-day periods with explicit measurement coverage.
- [Optional MCP echo](docs/mcp.md) requires an administrator-managed profile, a separate credential and an exact owner decision. No automatic discovery or remote calls.

## Skill publishers

[Check a detached signature offline](docs/skills.md#verify-an-archive-before-import) using an independently trusted public key. The verified import rechecks the digest and signature and still requires review. Owners can [trust and revoke keys per workspace](docs/publishers.md#workspace-publisher-keys). The first trust or revoke decision requires signed archives for all future archive imports in that workspace. Try the synthetic round trip with `pwsh -NoProfile -File scripts/replies.ps1 -Cli .\target\release\agentdesk.exe`.

## Recovery and review

The Windows host checks abandoned native runs when the engine opens. Use `agentdesk doctor --json` to retry and inspect `native_cleanup`. See [recovery details](docs/native.md#recovery-after-forced-exit) for the disposable forced-exit test. The [skills guide](docs/skills.md) covers run-linked examples and snapshot rollback. The [Git workflow](docs/git.md) covers manual reconciliation of uncertain draft and Project actions. [HTTP fixture coverage](docs/http-fixtures.md) distinguishes offline checks from live integration.

## Verify and package

```powershell
pwsh -NoProfile -File scripts/smoke.ps1
pwsh -NoProfile -File scripts/verify.ps1 -Package
```

The smoke test creates a new temporary directory. The full script runs formatting, strict Clippy, Rust tests, CLI smoke, TypeScript drift checks, type checking, ESLint, React tests, frontend build and tool diagnostics. With -Package it also creates release binaries and an unsigned current-user installer under target/release/bundle/nsis. WebView2 must already be installed. No automatic updates or publication. For a headless client run `cargo build --locked --release -p agentdesk-cli`.

The [Windows installer test guide](docs/release-test.md) describes the guarded guest trial. [Notice collection and artifact checks](THIRD_PARTY.md) are separate from installation.

## Roadmap

Extend native release tests, isolated native provider execution and external effect reconciliation. Keep all connections opt-in. Larger team databases, SSO, mobile clients and a community registry are later extensions.
