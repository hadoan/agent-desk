//! Shared descriptions for human help, action discovery and tool schemas.
use contracts::Action;

pub(super) fn description(action: Action) -> &'static str {
    use Action::*;
    match action {
        HarnessStatus => "Show scoped grants, execution evidence and pause state",
        HarnessCapabilities => "List available tools for one agent",
        HarnessPolicy => "Inspect an agent's tool grants, limits and pinned recipes",
        HarnessGrant => {
            "Authorize a fixed JSON recipe for future objective work. Confirm local, commit or external. Defaults to one use and no automatic completion"
        }
        HarnessLearn => {
            "Save a measured result to role or shared memory after review with --confirm remember"
        }
        HarnessRevoke => "Revoke a tool and invalidate unstarted work with its old authorization",
        ExecutionList => "List durable execution receipts, newest first",
        ExecutionInspect => "Inspect one execution by ID",
        ExecutionRecover => "Check an uncertain operation by receipt without repeating a write",
        ExperimentList => "List measured experiments, newest first",
        ExperimentResults => {
            "Show baseline, observed result, target and learning for one experiment"
        }
        ObjectiveRun => {
            "Wake authorized idle participants once within their current objective ceiling"
        }
        ObjectiveWatch => {
            "Read a fresh objective snapshot with task, usage, evidence and decision state"
        }
        Doctor => "Check local storage and native recovery",
        Workspaces => "List local workspaces",
        Catalog => "List providers and their supported connection modes",
        State => "Read a workspace snapshot or a selected view and record",
        Brief => "Read the workspace briefing",
        Backup => "Create a local workspace backup",
        Restore => "Restore a backup after checking the workspace and recovery plan",
        WorkerStart => "Run a foreground worker until stopped",
        WorkerStatus => "Check the selected workspace's headless worker",
        WorkerStop => "Stop the headless worker for the selected workspace",
        Next => "Preview upcoming starts for a schedule",
        SchedulePreview => "List schedule slots for a local date (YYYY-MM-DD)",
        Agent => {
            "Create or update a human or agent. Assign reviewed methods with skills (comma-separated IDs or a JSON array)"
        }
        Task => "Create or update a task and its acceptance criteria",
        Release => "Release a task claim",
        Handoff => "Send work to another participant with context and evidence",
        HandoffsOpen => {
            "Open destination, reference, permalink or compose. Compose sends the saved draft to the platform for manual review"
        }
        HandoffsReport => {
            "Report a manual post with --confirm posted. The optional --permalink defaults to the saved HTTPS destination"
        }
        HandoffsList => {
            "List 20 local review cards, filtered by pending, hold, ready, skipped or posted"
        }
        HandoffsCreate => "Prepare a review card from text or a successful run. No external action",
        HandoffsUpdate => {
            "Edit a card or set pending, hold, ready or skipped at the current revision"
        }
        BrowserEngine => {
            "Show the pinned embedded browser engine. With --path print its SHA-256. Add --confirm <sha256> to pin it"
        }
        BrowserProfiles => "List browser profiles, live tab state and agent browser access",
        BrowserProfile => {
            "Create or edit a profile: HTTPS origins for start, identity and writes. Browsing allows public HTTPS"
        }
        BrowserProfileRemove => {
            "Delete a profile and its local session data with --confirm <id>. Does not sign out on the website"
        }
        BrowserOpen => {
            "Open the profile in human-only mode on the running desktop or worker. Sign in from the desktop Browser page"
        }
        BrowserStatus => "Show who controls the tab, the verified account and recent activity",
        BrowserNavigate => "Navigate the tab to a public HTTPS site while a person has control",
        BrowserVerify => {
            "Confirm sign-in is finished and check the expected account on the reviewed page"
        }
        BrowserControl => {
            "Change control: --to agent or resume (with --confirm agent), pause, or human to take over"
        }
        BrowserStop => "Save the session and close the tab. Access and local data are kept",
        BrowserClear => {
            "Delete local session data with --confirm <id>. Revokes agent access. Does not sign out on the website"
        }
        BrowserGrant => {
            "Authorize one agent and objective: --scope read or interact (--confirm browser), or one reviewed write (--confirm external)"
        }
        BrowserRevoke => "Revoke all agent access to a profile and return the tab to a person",
        BrowserFrame | BrowserInput => "Desktop viewport channel. Not available from the CLI",
        Ack => "Acknowledge a workspace message",
        PauseAll => "Pause new dispatch in this workspace",
        Resume => "Resume dispatch after reviewing paused work",
        Emergency => "Pause dispatch and cancel active work",
        Budget => "Set the monthly run limit",
        Preview => "Inspect run input and runtime and obtain a plan for start",
        Start => "Queue a run using a stable key and the reviewed preview plan",
        Schedule => "Save a schedule with its time zone and recurrence",
        Unschedule => "Remove a schedule",
        Cancel => "Cancel a run by receipt ID",
        Edit => "Revise draft text and destination before a fresh review",
        DraftHistory => "Inspect draft revisions for a reviewed fingerprint",
        Result => "Import a manual result for review",
        Receipt => "Record evidence of an actual external handoff",
        Quit => "Quit the running desktop and its scheduler",
        DesktopSettings => "Read Windows startup and shortcut settings",
        DesktopShortcut => "Set Ctrl+Shift+F9, Ctrl+Shift+F10, Ctrl+Shift+F11 or off",
        DesktopStartup => "Change sign-in startup with Windows confirmation (languages en, de, vi)",
        Init => "Create a workspace from a template or custom definition",
        ExportTemplate => "Export a reusable workspace definition",
        TemplatePreview => "Preview a workspace definition before creation",
        FlowCreate => "Create a workflow from reviewed steps",
        FlowAdvance => "Record evidence and a decision for a workflow step",
        FlowCancel => "Cancel a workflow",
        PostList => "List publication drafts and their delivery state",
        PostCreate => "Prepare a publication draft for review",
        PostConfirm => "Record evidence of a live release",
        PostEdit => "Revise a publication draft and destination",
        PostDecide => "Record a decision on the reviewed copy and destination",
        PostReceipt => "Record delivery evidence and optional observed metrics",
        PostMetrics => "Update delivery measurements at the expected version",
        PostReport => "Compare delivery metrics for consecutive reporting periods",
        Grant => "Grant a workspace role",
        Revoke => "Revoke a workspace role",
        Tasks => "List workspace tasks and their current assignments",
        Reviews => "List runs awaiting draft review",
        Claim => "Claim a task for a participant",
        Complete => "Mark a claimed task complete",
        Decide => "Record a human decision on the exact draft fingerprint",
        Skill => "Create or import a skill revision for review",
        VerifyPublisher => "Verify a detached archive signature without importing",
        PublisherKeys => "Read publisher trust policy and revision",
        TrustPublisher => "Trust a reviewed publisher key in this workspace",
        RevokePublisher => "Revoke trust in a publisher key",
        Discover => "Discover skill packages in a selected folder",
        ArchiveSkill => "Archive a skill revision to a selected parent directory",
        ExportSkill => "Read an exported skill revision",
        SkillTest => "Check a skill against a supplied example",
        EvaluateSkill => "Save a verdict and evidence for a skill evaluation",
        ReviewSkill => "Activate the reviewed skill digest",
        RestoreSkill => "Restore a reviewed skill revision",
        Note => "Create or revise a workspace memory note",
        NoteHistory => "Read revision history for a note",
        NoteSummary => "Summarize memory in a selected scope",
        NotePropose => "Propose a memory revision",
        NotePin => "Change a note's pinned status",
        NoteRemove => "Remove a note at the reviewed version",
        ExportMemory => "Read exported memory for one scope",
        MemoryFile => "Write a confirmed memory export to disk",
        HandbookShow => {
            "Read the workspace handbook that every agent receives, with the path of its local AGENTS.md"
        }
        HandbookRepository => {
            "Link a local source repository whose AGENTS.md and CLAUDE.md every agent follows first. Pass --path and --confirm <workspace>, or omit --path to remove the link"
        }
        HandbookSet => {
            "Replace the workspace handbook from --text or --file. Pass the digest from handbook show and --confirm <workspace>"
        }
        Inspect => "Inspect a local Git repository",
        GitPlan => "Preview a ticket checkout and test plan",
        GitCheckout => "Create the reviewed ticket checkout",
        GitStage => "Stage a reviewed file with evidence",
        GitDiff => "Read a ticket patch or list changed files",
        GitCommit => "Commit the reviewed staged changes",
        GitReconcile => "Reconcile a ticket with its local Git state",
        GitHandoff => "Prepare or record a ticket handoff at the expected head",
        SpendEntry => "Read the spend record for a run",
        SpendView => "Inspect spending limits, holds and charges",
        UsageReport => {
            "Group by provider, model, agent, task, day, week or month. Days can be 7, 30, 90 or all"
        }
        Objectives => "List objectives, eligible leads and UTC dates",
        AutonomyStatus => "Inspect agent choices, reasons, remaining decisions and run IDs",
        AutonomyCodex => {
            "Authorize connected Codex agents (comma-separated IDs) to select, discuss and draft for one objective. Use --limit budget for continuing work within the current shared run budget or --limit 1 through 8 for a per-agent decision cap. No hourly expiry. Enables supervised mode. Plan usage applies. Pass --confirm codex-team for existing work or --confirm codex-team-create to also allow new local tasks. With --confirm codex-team-lead include the objective lead and recipients. Only the lead chooses and may assign new local drafts directly to those teammates"
        }
        MessageList => {
            "Read internal conversations on one objective, optionally filtered to a participant. Use --agent team for the group chat only"
        }
        MessageSend => {
            "Record a manual agent message on an objective. Use --reply ID to answer a teammate. Use --to team for the group chat, where --from owner speaks as the owner. The lead closes a discussion with --to team --plan true"
        }
        AutonomyEnable => {
            "Allow an idle agent to choose work for one objective. Set a decision limit and --confirm select. Each selection and task consumes a run"
        }
        AutonomyDisable => {
            "Stop new selections and cancel a pending decision. Already claimed tasks stay assigned"
        }
        ObjectivePreview => {
            "Preview the lead's brief with a UTC due date, run limit and --supervised true or false"
        }
        ObjectiveLaunch => {
            "Repeat the preview fields with its fingerprint and --confirm delegate to prepare only the assessment"
        }
        ObjectiveUpdate => {
            "Record, report, delegate, reassess, advance, raise the run limit or cancel with a fresh objective fingerprint"
        }
        SpendPreview => "Preview reconciliation against a statement",
        SpendReconcile => "Apply the confirmed statement reconciliation",
        SpendConfig => "Set monetary limits and alerts",
        SpendReserve => "Reserve a bounded amount for a run",
        SpendSettle => "Record a confirmed run charge",
        SpendRelease => "Release a hold with a reason",
        History => "Read workspace audit events before an optional version",
        ActivitySettings => "Read activity retention and storage settings",
        ActivityConfig => "Change activity retention at the reviewed version",
        ActivityClear => "Clear activity history after confirmation",
        ActivityExport => "Export activity history after confirmation",
        ActivityRecover => "Recover activity data after confirmation",
        CodexStatus => "Inspect the workspace Codex CLI and login state",
        CodexLogin => "Begin interactive Codex login with a verified binary",
        CodexLogout => "Sign out of the workspace Codex session",
        CodexConnect => "Bind a verified Codex CLI and model to an agent",
        ClaudeLaunch => "Open an interactive Claude Code terminal for an agent",
        Connect => "Connect an agent to a provider and model",
        Disconnect => "Remove an agent's provider connection",
        ProviderModels => "Request a model list from the confirmed provider",
        IdentifyCli => "Inspect a selected provider executable",
        SupervisedPreview => "Inspect the exact request and expiry before sending",
        Supervise => {
            "Send once with an approved fingerprint and expiry through a worker or desktop. Charges may apply"
        }
        LocalSlotPreview => "Preview one upcoming local provider slot",
        LocalSlotGrant => "Authorize the reviewed local module for one slot",
        LocalSlotRevoke => "Revoke a local provider slot authorization",
        McpProfile => "Read the configured MCP profile",
        McpPreview => "Inspect a proposed MCP echo request",
        McpEcho => "Send the approved MCP echo request",
        Permission => "Change a capability at the reviewed version",
        ApprovalMode => "Choose how much of a run proceeds without asking",
        TeamCall => "Call an enrolled team operation using the device's identity",
    }
}
