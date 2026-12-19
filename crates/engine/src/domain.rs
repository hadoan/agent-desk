mod brief;
mod delegation;
use super::*;
use planning::ScheduleRules;
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
pub(crate) const MAX_HANDOFFS: usize = 12;

pub fn digest(value: impl AsRef<[u8]>) -> String {
    format!("{:x}", Sha256::digest(value))
}
pub fn get<'a>(a: &'a Args, k: &str) -> &'a str {
    a.get(k).map(String::as_str).unwrap_or_default()
}
pub fn required<'a>(a: &'a Args, k: &str) -> Answer<&'a str> {
    let s = get(a, k);
    if s.trim().is_empty() {
        return Err(format!("missing {k}"));
    }
    Ok(s)
}
fn check(ok: bool, msg: &str) -> Answer<()> {
    if ok { Ok(()) } else { Err(msg.into()) }
}
#[derive(Default, Serialize, Deserialize)]
#[serde(default)]
pub struct Company {
    #[serde(skip_serializing_if = "BTreeMap::is_empty")]
    pub autonomy: BTreeMap<String, crate::objectives::autonomy::Enrollment>,
    #[serde(skip_serializing_if = "crate::harness::Harness::empty")]
    pub harness: crate::harness::Harness,
    #[serde(skip_serializing_if = "crate::browser::Book::empty")]
    pub browser: crate::browser::Book,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub objectives: Vec<crate::objectives::Goal>,
    pub review_dates: Args,
    pub retention: BTreeMap<String, crate::memory::Retention>,
    pub note_versions: BTreeMap<String, u32>,
    pub context_notes: BTreeMap<String, BTreeMap<String, u32>>,
    pub engineering: crate::engineering::Projects,
    pub ledger: crate::spend::Ledger,
    pub tool_receipts: BTreeMap<String, Value>,
    pub slot_epoch: String,
    pub local_slots: BTreeMap<String, crate::connections::Slot>,
    pub connections: BTreeMap<String, crate::connections::Connection>,
    pub transmissions: BTreeMap<String, Value>,
    pub manifests: BTreeMap<String, Value>,
    #[serde(skip)]
    pub pending_packages: Vec<adapters::skills::Package>,
    // The owner's local AGENTS.md as read when this aggregate was loaded.
    #[serde(skip)]
    pub handbook: crate::handbook::Handbook,
    pub policy: access::Policy,
    #[serde(skip_serializing_if = "crate::publishers::unmanaged")]
    pub publisher_keys: contracts::responses::PublisherKeys,
    pub bindings: Args,
    pub reviewed_skills: BTreeMap<String, std::collections::BTreeSet<String>>,
    pub skill_checks: Vec<crate::skill_review::Check>,
    pub snapshot_pins: Args,
    pub scheduled: std::collections::BTreeSet<String>,
    pub workspace: String,
    pub data: State,
    pub board: planning::Board,
    pub keys: BTreeMap<String, (String, String)>,
    pub leases: BTreeMap<String, i64>,
    pub due: BTreeMap<String, i64>,
    pub pins: BTreeMap<String, String>,
    pub worker: Option<String>,
    month: String,
    grants: Args,
    deciders: Args,
    #[serde(default)]
    pub draft_history: BTreeMap<String, contracts::responses::DraftHistory>,
    pub handoffs: BTreeMap<String, contracts::responses::HandoffCard>,
    pub history: Vec<Note>,
    pub attempts: Vec<crate::execution::Attempt>,
    generation: u32,
}
fn workflow_access<'a>(
    state: &'a State,
    policy: &'a access::Policy,
    bindings: &'a Args,
) -> impl Fn(&str, &str, &str) -> bool + 'a {
    move |actor, task, run| {
        state.agents.iter().any(|a| {
            a.id == actor && a.status == "active" && (actor != "owner" || a.kind == "human") && {
                let id = bindings.get(run).unwrap_or(&a.skill);
                let allowed =
                    |key: &String| policy.allows(actor, task, key, access::Capability::Approve);
                state
                    .runs
                    .iter()
                    .find(|r| r.id == run)
                    .map_or_else(|| allowed(id), |r| skill_set::run_ids(r, id).all(allowed))
            }
        })
    }
}
impl Company {
    pub(crate) fn settle_workflows(&mut self, time: i64) {
        if self.workspace == self.board.workspace {
            self.board.settle(
                &self.data,
                time,
                &workflow_access(&self.data, &self.policy, &self.bindings),
            );
        }
    }
    pub fn export_template(&self, args: &Args) -> Answer<String> {
        let include = |key| match args.get(key).map(String::as_str) {
            None | Some("false") => Ok(false),
            Some("true") => Ok(true),
            _ => Err("invalid template option"),
        };
        let workflows = include("workflows")?.then_some(self.board.flows.as_slice());
        let restrictions = include("restrictions")?
            .then(|| self.policy.template_rules())
            .transpose()?;
        planning::export_definition(
            &self.data.agents,
            &self.data.schedules,
            &self.data.skills,
            workflows,
            restrictions,
        )
    }

    pub fn create(w: &str, a: &Args) -> Answer<Self> {
        let name = get(a, "template");
        let t = if let Some(spec) = a.get("definition") {
            planning::import_template(spec)?
        } else {
            planning::template(name)?
        };
        let mut c = Self {
            workspace: w.into(),
            ..Default::default()
        };
        c.board.workspace = w.into();
        c.board.flows = t.workflows;
        c.data.agents = t.agents;
        check(
            !c.data
                .agents
                .iter()
                .any(|a| matches!(a.id.as_str(), "private" | "shared")),
            "reserved member identity",
        )?;
        c.data.schedules = t.schedules;
        if let Some(raw) = a.get("seats") {
            let seats: Args = serde_json::from_str(raw).map_err(|_| "invalid seat choices")?;
            for (id, kind) in seats {
                let member = c
                    .data
                    .agents
                    .iter_mut()
                    .find(|x| x.id == id)
                    .ok_or("unknown seat")?;
                check(matches!(kind.as_str(), "human" | "agent"), "invalid seat")?;
                if member.kind != kind {
                    member.kind = kind;
                    member.skills = None;
                    member.runtime = "manual".into();
                    member.skill = if member.kind == "agent" {
                        "brief".into()
                    } else {
                        String::new()
                    };
                    c.data.schedules.retain(|s| s.agent != id);
                }
            }
        }
        c.data.limit = 1000;
        c.data.agents.insert(
            0,
            Agent {
                id: "owner".into(),
                kind: "human".into(),
                status: "active".into(),
                name: "Local owner".into(),
                role: "Owner".into(),
                runtime: "manual".into(),
                ..Default::default()
            },
        );
        if name != "blank" || a.contains_key("definition") {
            let text = include_str!("../../../examples/brief/SKILL.md");
            c.data.skills.push(Skill {
                id: "brief".into(),
                name: "brief".into(),
                description: "Summarize verified evidence".into(),
                reviewed: true,
                digest: digest(text),
                text: text.into(),
                ..Default::default()
            });
            c.install_builtin_skills(&t.skills)?;
        }
        c.apply_template_rules(t.restrictions)?;
        if matches!(name, "demo" | "solo")
            && get(a, "seed") != "false"
            && !a.contains_key("definition")
        {
            c.data.tasks.push(Task {
                id: "DEMO-1".into(),
                owner: "cpo".into(),
                title: "Draft a product brief for a shared calendar".into(),
                criteria: "Identify one risk and a next step".into(),
                priority: "high".into(),
                status: "claimed".into(),
                ..Default::default()
            })
        }
        Ok(c)
    }
    pub fn view(&self) -> Answer {
        let mut v = json!(self.data);
        v["grants"] = json!(self.grants);
        v["review_dates"] = json!(self.review_dates);
        v["retention"] = json!(self.retention);
        v["note_versions"] = json!(self.note_versions);
        v["engineering"] = json!(self.engineering);
        v["toolReceipts"] = json!(self.tool_receipts);
        v["localGrants"] = self.slot_view();
        v["connections"] = json!(self.connections);
        v["transmissions"] = json!(self.transmissions);
        let mut reviewed = self.reviewed_skills.clone();
        for skill in self.data.skills.iter().filter(|s| s.reviewed) {
            reviewed
                .entry(skill.id.clone())
                .or_default()
                .insert(skill.digest.clone());
        }
        v["reviewedSkills"] = json!(reviewed);
        v["snapshotPins"] = json!(self.snapshot_pins);
        v["skillChecks"] = json!(self.skill_checks);
        v["skillBindings"] = json!(self.bindings);
        v["manifests"] = self.manifest_view();
        v["policy"] = self.policy.view();
        v["attempts"] = json!(self.attempts);
        v["board"] = json!(self.board);
        Ok(v)
    }
    pub fn authorize(&self, actor: &str, a: Action, args: &Args) -> Answer<()> {
        let role = self.grants.get(actor).ok_or("membership revoked")?;
        check(
            self.agent(actor)?.kind == "human"
                && match a {
                    // Versioned task reads are reserved for device lease checks.
                    Action::Tasks if get(args, "version") == "true" => role == "worker",
                    Action::Tasks => matches!(role.as_str(), "worker" | "reviewer"),
                    Action::PostCreate => role == "worker",
                    Action::PostList => matches!(role.as_str(), "release" | "marketing"),
                    Action::PostConfirm => role == "release",
                    Action::PostEdit | Action::PostDecide | Action::PostReceipt => {
                        role == "marketing"
                    }
                    Action::Claim | Action::Complete => {
                        role == "worker" && get(args, "agent") == actor
                    }
                    Action::Decide | Action::Reviews => role == "reviewer",
                    _ => false,
                },
            "permission denied",
        )
    }
    pub fn agent(&self, id: &str) -> Answer<&Agent> {
        self.data
            .agents
            .iter()
            .find(|x| x.id == id && x.status == "active")
            .ok_or("inactive or unknown member".into())
    }
    pub fn schedule(&self, id: &str) -> Answer<&Schedule> {
        self.data
            .schedules
            .iter()
            .find(|s| s.id == id)
            .ok_or("unknown schedule".into())
    }
    pub fn add_skill(&mut self, s: Skill) -> Answer<()> {
        check(
            !self
                .data
                .skills
                .iter()
                .any(|x| x.id == s.id && x.digest == s.digest),
            "revision exists",
        )?;
        self.data.skills.push(s);
        Ok(())
    }
    pub fn revision(&self, id: &str) -> Answer<&Skill> {
        self.data
            .skills
            .iter()
            .find(|x| x.id == id && x.reviewed)
            .ok_or("review skill first".into())
    }
    pub(crate) fn run_month(&self) -> &str {
        &self.month
    }

    pub fn replay(&self, a: &Args) -> Answer<Option<Value>> {
        if let Some((hash, id)) = self.keys.get(required(a, "key")?) {
            check(
                hash == &digest(json!(a).to_string()),
                "request key conflict",
            )?;
            return Ok(Some(json!({"id":id})));
        }
        Ok(None)
    }
    pub fn bind_workspace(&mut self, workspace: &str) -> Answer<()> {
        check(self.workspace == workspace, "workspace mismatch")?;
        // Older snapshots had no board. Never relabel an existing project.
        if self.board.workspace.is_empty()
            && self.board.flows.is_empty()
            && self.board.posts.is_empty()
        {
            self.board.workspace = workspace.into();
        }
        check(
            self.board.workspace == workspace,
            "board workspace mismatch",
        )
    }
    pub fn retain_controls(&mut self, current: Self) -> Answer<()> {
        self.policy.reconcile_restore(current.policy)?;
        // A backup may predate a key revocation or contain a different
        // operator's trust decisions. Always keep the local policy.
        self.publisher_keys = current.publisher_keys;
        self.slot_epoch = uid();
        // The live workspace is authoritative for accounting. Restoring
        // earlier tasks does not undo costs or outstanding reservations.
        if current.ledger.configured() {
            self.ledger = current.ledger;
        }
        self.data.limit = self.data.limit.min(current.data.limit);
        if current.month > self.month {
            self.month = current.month;
            self.data.used = current.data.used;
        } else if current.month == self.month {
            self.data.used = self.data.used.max(current.data.used);
        }
        Ok(())
    }
    pub fn freeze(&mut self, after: i64) -> Answer<()> {
        self.due.clear();
        for schedule in self.data.schedules.iter().filter(|s| s.enabled) {
            if let Some(slot) = planning::next(schedule, after)?.first() {
                self.due.insert(schedule.id.clone(), slot.utc);
            }
        }
        self.data.paused = true;
        self.worker = None;
        self.board.freeze();
        self.freeze_objectives();
        self.clear_selection(None);
        self.engineering.freeze();
        self.harness.freeze();
        self.browser.freeze();
        self.grants.clear();
        self.connections.clear();
        for agent in &mut self.data.agents {
            if agent.runtime == "codex" {
                agent.runtime = "manual".into();
            }
        }
        self.local_slots.clear();
        for r in &mut self.data.runs {
            if live(r) {
                r.status = "cancelled".into()
            }
            if matches!(r.decision.as_str(), "approved" | "pending") {
                r.decision = "changes".into()
            }
        }
        Ok(())
    }
    pub(crate) fn selected_notes(
        &self,
        agent: &Agent,
        task: &str,
        skills: &[&str],
        time: i64,
    ) -> (Vec<&Note>, BTreeMap<String, u32>) {
        let mut selected = self
            .data
            .notes
            .iter()
            .rev()
            .filter(|n| {
                n.status == "active"
                    && n.scope != "private"
                    && !self.note_due(&n.id, time)
                    && (n.scope == "shared" || n.scope == agent.id)
                    && !memory::sensitive_note(n)
            })
            .filter(|n| {
                skills.iter().all(|skill| {
                    self.policy.allows(
                        &agent.id,
                        task,
                        skill,
                        if n.scope == "shared" {
                            access::Capability::Shared
                        } else {
                            access::Capability::Role
                        },
                    )
                })
            })
            .collect::<Vec<_>>();
        selected.sort_by_key(|n| !n.pinned);
        selected.truncate(8);
        let context = selected
            .iter()
            .map(|n| {
                (
                    n.id.clone(),
                    self.note_versions.get(&n.id).copied().unwrap_or_default(),
                )
            })
            .collect();
        (selected, context)
    }

    pub(crate) fn request(
        &mut self,
        a: &Args,
        time: i64,
        preview: bool,
        selection: Option<(&str, &str)>,
    ) -> Answer {
        let agent = self.agent(required(a, "agent")?)?;
        let task = self
            .data
            .tasks
            .iter()
            .find(|x| x.id == get(a, "task"))
            .ok_or("unknown task")?;
        check(
            task.status == "claimed" && task.owner == agent.id,
            "claim task first",
        )?;
        for id in task
            .dependencies
            .split(',')
            .map(str::trim)
            .filter(|s| !s.is_empty())
        {
            check(
                self.data
                    .tasks
                    .iter()
                    .any(|t| t.id == id && t.status == "done"),
                "unfinished dependency",
            )?
        }
        let runtime = &agent.runtime;
        check(
            agent.kind == "agent" && (get(a, "runtime").is_empty() || get(a, "runtime") == runtime),
            "runtime mismatch",
        )?;
        let methods = self.methods(a)?;
        let skill = methods[0];
        let scheduled = get(a, "key").starts_with("schedule:");
        self.objective_start(task, time, scheduled)?;
        if self.is_picker(&task.id) != selection.is_some() {
            return Err("objective blocked".into());
        }
        for method in &methods {
            self.policy
                .require(&agent.id, &task.id, &method.id, runtime, scheduled)?;
        }
        let skills: Vec<_> = methods.iter().map(|s| s.id.as_str()).collect();
        let (selected, context) = self.selected_notes(agent, &task.id, &skills, time);
        let notes = selected
            .into_iter()
            .map(|n| format!("{}: {}", n.source, n.text))
            .collect::<Vec<_>>()
            .join("\n");
        // A linked repository's guides come first, ahead of the assignment.
        let mut input = self.handbook.repository_prompt()?;
        if !input.is_empty() {
            input.push('\n');
        }
        input.push_str(&format!(
            "{} · {}\n{}\n{}\n{}\n{}",
            agent.role,
            agent.goal,
            task.title,
            task.criteria,
            skill_set::instructions(&methods)?,
            notes.chars().take(4000).collect::<String>()
        ));
        let handbook = self.handbook.prompt()?;
        if !handbook.is_empty() {
            input.push('\n');
            input.push_str(&handbook);
        }
        if matches!(runtime.as_str(), "manual" | "codex") {
            input.push('\n');
            input.push_str(crate::coding::REPOSITORY_RULE);
        }
        input.push('\n');
        input.push_str(&planning::manager_evidence(&self.data, &agent.id, time));
        input.push_str(&self.objective_context(task));
        if let Some((_, brief)) = selection {
            input.push_str(brief);
        }
        let tools = self.offer_tools(agent, task, &mut input, time);
        if methods.len() > 1 {
            skill_set::report_instruction(&mut input);
        }
        let skill_pins = agent.skills.is_some().then(|| {
            methods
                .iter()
                .map(|s| (s.id.clone(), s.digest.clone()))
                .collect::<BTreeMap<_, _>>()
        });
        check(input.len() <= 60000, "context exceeds limit")?;
        let mut plan = if runtime == "codex" {
            let binding = self.codex_binding(&agent.id)?;
            if self.ledger.view(time)["configured"] != false {
                return Err("unknown provider cost cannot satisfy a hard budget".into());
            }
            if memory::contains_credential(&input) {
                return Err("credential detected in Codex input".into());
            }
            digest(json!([self.workspace, agent, task, skill.digest, input, binding]).to_string())
        } else {
            digest(json!([self.workspace, agent, task, skill.digest, input]).to_string())
        };
        if let Some(pins) = &skill_pins {
            plan = digest(json!([plan, pins]).to_string());
        }
        if preview {
            let mut view = json!({"input":input,"runtime":runtime,"plan":plan});
            if let Some(pins) = skill_pins {
                view["skill_pins"] = json!(pins);
            }
            return Ok(view);
        }
        check(
            a.get("plan").is_none_or(|x| *x == plan),
            "context changed, preview again",
        )?;
        check(!self.data.paused, "workspace paused")?;
        let month = chrono::DateTime::from_timestamp(time, 0)
            .ok_or("invalid time")?
            .format("%Y-%m")
            .to_string();
        check(
            self.month != month || self.data.used < self.data.limit,
            "monthly limit reached",
        )?;
        check(
            self.data.runs.iter().filter(|x| live(x)).count() < 8
                && !self
                    .data
                    .runs
                    .iter()
                    .any(|x| live(x) && x.agent == agent.id),
            "capacity reached",
        )?;
        let id = uid();
        let run = Run {
            id: id.clone(),
            agent: agent.id.clone(),
            task: task.id.clone(),
            skill_pins,
            picking: selection.map(|(goal, _)| goal.to_owned()),
            input,
            runtime: runtime.clone(),
            // Only a single-send approval or a matching objective grant
            // can dispatch this run. The offline worker must skip it.
            status: if runtime == "codex" {
                "manual"
            } else {
                "queued"
            }
            .into(),
            destination: if runtime == "codex" {
                "Local review"
            } else {
                "Manual handoff"
            }
            .into(),
            created: time,
            ..Default::default()
        };
        let pin = skill.digest.clone();
        let binding = skill.id.clone();
        self.context_notes.insert(id.clone(), context);
        self.bindings.insert(id.clone(), binding);
        if scheduled {
            self.scheduled.insert(id.clone());
        }
        self.pins.insert(id.clone(), pin);
        if self.month != month {
            self.month = month;
            self.data.used = 0
        }
        self.data.used += 1;
        self.keys.insert(
            required(a, "key")?.into(),
            (digest(json!(a).to_string()), id.clone()),
        );
        if !tools.is_empty() {
            self.harness.pending.insert(
                run.id.clone(),
                crate::harness::Pending {
                    tools,
                    issuer: None,
                },
            );
        }
        self.data.runs.push(run);
        Ok(json!({"id":id}))
    }
    pub fn apply(&mut self, action: Action, a: &Args, time: i64, actor: &str) -> Answer {
        let id = get(a, "id");
        let who = get(a, "agent");
        let task = get(a, "task");
        let f = |k: &str| get(a, k).to_string();
        match action {
            Action::Init | Action::Restore | Action::Skill => {}
            Action::Permission => self.change_access(a)?,
            Action::ApprovalMode => self.change_approval(a)?,
            Action::Connect => self.connect(a)?,
            Action::Disconnect => {
                self.clear_slots(who);
                self.connections.remove(required(a, "agent")?);
                if let Some(agent) = self
                    .data
                    .agents
                    .iter_mut()
                    .find(|x| x.id == who && x.runtime == "codex")
                {
                    agent.runtime = "manual".into();
                }
                for r in &mut self.data.runs {
                    if r.agent == who
                        && (r.status == "supervising" || r.runtime == "codex" && live(r))
                    {
                        r.status = "cancelled".into()
                    }
                }
            }
            Action::SpendConfig
            | Action::SpendReserve
            | Action::SpendRelease
            | Action::SpendSettle => {
                if (!who.is_empty() || action == Action::SpendReserve)
                    && self.agent(who)?.kind != "agent"
                {
                    return Err("select an active agent".into());
                }
                if action == Action::SpendReserve && self.data.paused {
                    return Err("workspace paused".into());
                }
                return self.ledger.apply(action, a, time);
            }
            Action::Grant => {
                check(
                    self.agent(id)?.kind == "human"
                        && id != "owner"
                        && matches!(
                            get(a, "role"),
                            "worker" | "reviewer" | "release" | "marketing"
                        ),
                    "invalid grant",
                )?;
                if get(a, "role") != "reviewer" {
                    self.invalidate_reviewer(id);
                }
                if self
                    .grants
                    .get(id)
                    .is_some_and(|role| role != get(a, "role"))
                {
                    self.board.revoke(id);
                }
                self.grants.insert(id.into(), f("role"));
            }
            Action::Revoke => {
                self.grants.remove(id);
                self.board.revoke(id);
                self.invalidate_reviewer(id);
            }
            Action::Agent => {
                check(
                    !id.is_empty()
                        && !matches!(id, "owner" | "shared" | "private")
                        && id.len() <= 64
                        && matches!(get(a, "kind"), "agent" | "human")
                        && matches!(get(a, "status"), "active" | "paused" | "archived"),
                    "invalid member",
                )?;
                if get(a, "status") == "active" && get(a, "runtime") == "codex" {
                    self.codex_binding(id)?;
                }
                if get(a, "status") == "active"
                    && self
                        .data
                        .agents
                        .iter()
                        .any(|x| x.id == id && x.runtime != get(a, "runtime"))
                    && get(a, "runtime") != "codex"
                {
                    if self.connections.contains_key(id) {
                        self.check_switch(id)?;
                    }
                    self.clear_slots(id);
                    self.connections.remove(id);
                }
                if get(a, "status") != "active" {
                    self.clear_selection(Some(id));
                    self.board.revoke(id);
                    self.invalidate_reviewer(id);
                    self.clear_slots(id);
                    self.connections.remove(id);
                    for run in &mut self.data.runs {
                        if run.agent == id && live(run) {
                            run.status = "cancelled".into()
                        }
                    }
                }
                let mut m = get(a, "manager");
                let mut visited = std::collections::BTreeSet::new();
                while !m.is_empty() {
                    check(m != id && visited.insert(m), "manager cycle")?;
                    m = &self.agent(m)?.manager
                }
                check(
                    get(a, "kind") == "human"
                        || matches!(
                            get(a, "runtime"),
                            "manual"
                                | "codex"
                                | "demo"
                                | "demo-local"
                                | "demo-cli"
                                | "demo-failure"
                                | "demo-partial"
                                | "demo-malformed"
                                | "demo-tool"
                                | "demo-timeout"
                        ),
                    "unsupported runtime",
                )?;
                let (skill, skills) = skill_set::assignment(self, a)?;
                let x = Agent {
                    id: id.into(),
                    name: required(a, "name")?.into(),
                    manager: f("manager"),
                    kind: f("kind"),
                    runtime: if get(a, "kind") == "human"
                        || get(a, "runtime") == "codex" && get(a, "status") != "active"
                    {
                        "manual".into()
                    } else {
                        f("runtime")
                    },
                    role: f("role"),
                    goal: f("goal"),
                    department: f("department"),
                    skill,
                    skills,
                    status: f("status"),
                };
                if let Some(old) = self.data.agents.iter_mut().find(|y| y.id == id) {
                    check(old.kind == x.kind, "identity kind immutable")?;
                    // Dropping a method invalidates work that received its instructions.
                    // A narrower run that never received it stays valid.
                    for run in self.data.runs.iter_mut().filter(|run| {
                        run.agent == id
                            && run.receipt.is_empty()
                            && run.skill_pins.as_ref().is_some_and(|pins| {
                                pins.keys().any(|id| !x.assigned_skills().contains(id))
                            })
                    }) {
                        if live(run) {
                            run.status = "cancelled".into();
                        }
                        if matches!(run.decision.as_str(), "pending" | "approved") {
                            run.decision = "changes".into();
                        }
                    }
                    *old = x;
                } else {
                    self.data.agents.push(x)
                }
            }
            Action::Task => {
                required(a, "id")?;
                let owner = f("owner");
                if !owner.is_empty() {
                    self.agent(&owner)?;
                }
                let mut t = Task {
                    id: id.into(),
                    title: required(a, "title")?.into(),
                    owner,
                    criteria: f("criteria"),
                    priority: f("priority"),
                    due: f("due"),
                    dependencies: f("dependencies"),
                    branch: f("branch"),
                    link: f("link"),
                    collaborators: f("collaborators"),
                    status: "open".into(),
                };
                if let Some(old) = self.data.tasks.iter_mut().find(|x| x.id == id) {
                    check(
                        old.status == "open" || old.owner == t.owner,
                        "release claim first",
                    )?;
                    t.status = old.status.clone();
                    *old = t
                } else {
                    self.data.tasks.push(t)
                }
            }
            Action::Claim | Action::Complete | Action::Release | Action::Handoff => {
                self.agent(who)?;
                let t = self
                    .data
                    .tasks
                    .iter_mut()
                    .find(|x| x.id == task)
                    .ok_or("unknown task")?;
                match action {
                    Action::Claim => {
                        check(
                            t.status == "open" && (t.owner.is_empty() || t.owner == who),
                            "already assigned",
                        )?;
                        t.owner = who.into();
                        t.status = "claimed".into()
                    }
                    Action::Handoff => {
                        let message = delegation::prepare(t, &self.data.messages, a)?;
                        t.owner = who.into();
                        t.status = "claimed".into();
                        self.data.messages.push(message);
                    }
                    _ => {
                        check(t.status == "claimed" && t.owner == who, "not claimant")?;
                        if action == Action::Complete {
                            t.status = "done".into()
                        } else {
                            t.status = "open".into();
                            t.owner.clear()
                        }
                    }
                }
            }
            Action::Ack => {
                self.data
                    .messages
                    .iter_mut()
                    .find(|x| x.id == id)
                    .ok_or("unknown message")?
                    .ack = true
            }
            Action::EvaluateSkill => self.evaluate_skill(a)?,
            Action::ReviewSkill | Action::RestoreSkill => {
                self.activate_skill(a, action == Action::RestoreSkill)?
            }
            Action::Note | Action::NotePin | Action::NotePropose => {
                return self.change_memory(action, a, time);
            }
            Action::PauseAll => self.data.paused = true,
            Action::Resume => self.data.paused = false,
            Action::Emergency => {
                self.clear_selection(None);
                self.harness.freeze();
                self.browser.freeze();
                self.local_slots.clear();
                self.slot_epoch = uid();
                self.data.paused = true;
                self.policy.require_review();
                for r in &mut self.data.runs {
                    if live(r) {
                        r.status = "cancelled".into()
                    }
                }
            }
            Action::Budget => {
                self.data.limit = required(a, "limit")?
                    .parse::<u32>()
                    .ok()
                    .filter(|x| *x > 0)
                    .ok_or("invalid limit")?
            }
            Action::Preview | Action::Start => {
                let mut reply = self.request(a, time, action == Action::Preview, None)?;
                if action == Action::Start
                    && let Some(mode) = self.stamp(&reply, a)
                {
                    reply["approval"] = json!(mode);
                }
                return Ok(reply);
            }
            Action::Schedule | Action::Unschedule => {
                required(a, "id")?;
                self.generation += 1;
                self.data.schedules.retain(|x| x.id != id);
                self.due.remove(id);
                self.local_slots.remove(id);
                for (k, (_, rid)) in &self.keys {
                    if k.starts_with(&format!("schedule:{id}:"))
                        && let Some(r) = self.data.runs.iter_mut().find(|x| &x.id == rid && live(x))
                    {
                        r.status = "cancelled".into()
                    }
                }
                if action == Action::Schedule {
                    if self.agent(who)?.runtime == "codex" && get(a, "enabled") == "true" {
                        return Err("run permission denied".into());
                    }
                    let s = Schedule {
                        id: id.into(),
                        agent: who.into(),
                        task: f("task"),
                        time: f("time"),
                        zone: f("zone"),
                        rule: f("rule"),
                        enabled: get(a, "enabled") == "true",
                        revision: self.generation + 1,
                    };
                    s.validate()?;
                    if s.enabled {
                        let next = planning::next(&s, time)?;
                        self.due
                            .insert(id.into(), next.first().ok_or("no next start")?.utc);
                    }
                    self.data.schedules.push(s)
                }
            }
            Action::Cancel | Action::Edit | Action::Result | Action::Decide | Action::Receipt => {
                if action != Action::Cancel
                    && (action != Action::Decide || get(a, "decision") == "approved")
                {
                    let r = self
                        .data
                        .runs
                        .iter()
                        .find(|r| r.id == id)
                        .ok_or("unknown run")?;
                    self.authorize_result(r, action)?;
                }
                let r = self
                    .data
                    .runs
                    .iter_mut()
                    .find(|r| r.id == id)
                    .ok_or("unknown run")?;
                match action {
                    Action::Cancel => {
                        check(live(r), "already finished")?;
                        r.status = "cancelled".into()
                    }
                    Action::Edit | Action::Result => {
                        check(
                            if action == Action::Result {
                                r.status == "manual" && r.runtime == "manual"
                            } else {
                                r.status == "succeeded"
                                    && r.receipt.is_empty()
                                    && r.picking.is_none()
                            },
                            "not editable",
                        )?;
                        let raw = required(a, "text")?;
                        let text = match a.get("format").map(String::as_str) {
                            None => adapters::runtime::import(raw)?,
                            Some("claude-json") if action == Action::Result => {
                                adapters::cli::import_claude_json(raw)?
                            }
                            _ => return Err("unsupported draft format".into()),
                        };
                        if action == Action::Edit {
                            check(
                                a.get("fingerprint").is_none_or(|x| *x == r.fingerprint),
                                "stale draft",
                            )?;
                            let destination = required(a, "destination")?;
                            let history = self.draft_history.entry(id.into()).or_default();
                            draft_history::before_edit(history, r, actor, time)?;
                            r.destination = destination.into();
                            draft(&self.workspace, r, text, time);
                            history.fingerprint.clone_from(&r.fingerprint);
                        } else {
                            let text = skill_set::reported(r, text, a.get("skills"))?;
                            draft(&self.workspace, r, text, time);
                        }
                    }
                    Action::Decide => {
                        check(
                            r.decision == "pending"
                                && time < r.expires
                                && required(a, "fingerprint")? == r.fingerprint
                                && matches!(
                                    get(a, "decision"),
                                    "approved" | "rejected" | "changes"
                                ),
                            "stale or invalid review",
                        )?;
                        r.decision = f("decision");
                        draft_history::decided(
                            self.draft_history.entry(id.into()).or_default(),
                            r,
                            actor,
                            time,
                        )?;
                        self.deciders.insert(id.into(), actor.into());
                    }
                    _ => {
                        check(
                            r.decision == "approved"
                                && time < r.expires
                                && required(a, "fingerprint")? == r.fingerprint,
                            "approval required",
                        )?;
                        r.receipt = required(a, "text")?.into();
                        r.decision = "delivered".into()
                    }
                }
            }
            Action::WorkerStart => self.worker = Some(required(a, "id")?.into()),
            Action::WorkerStop => self.worker = None,
            Action::FlowCreate | Action::FlowAdvance | Action::FlowCancel => {
                check(
                    actor == "owner" && self.workspace == self.board.workspace,
                    "owner required",
                )?;
                return self.board.apply_local(
                    action,
                    a,
                    &self.data,
                    time,
                    &workflow_access(&self.data, &self.policy, &self.bindings),
                );
            }
            Action::PostList
            | Action::PostCreate
            | Action::PostConfirm
            | Action::PostEdit
            | Action::PostDecide
            | Action::PostReceipt
            | Action::PostMetrics
            | Action::PostReport => {
                return self
                    .board
                    .apply_as(action, a, &self.data.agents, time, actor);
            }
            _ => return Err("unknown action".into()),
        }
        Ok(json!({"ok":true}))
    }
    fn invalidate_reviewer(&mut self, id: &str) {
        for r in &mut self.data.runs {
            if self.deciders.get(&r.id).is_some_and(|x| x == id) && r.decision == "approved" {
                r.decision = "changes".into();
            }
        }
    }
    pub fn note_due(&self, id: &str, time: i64) -> bool {
        self.retention
            .get(id)
            .is_some_and(|rule| time >= rule.until)
            || self.review_dates.get(id).is_some_and(|date| {
                chrono::DateTime::from_timestamp(time, 0)
                    .is_none_or(|now| date <= &now.date_naive().to_string())
            })
    }
    pub fn context_valid(&self, id: &str, time: i64) -> bool {
        self.context_notes.get(id).is_some_and(|notes| {
            notes.iter().all(|(key, revision)| {
                self.note_versions.get(key).copied().unwrap_or_default() == *revision
                    && !self.note_due(key, time)
                    && self
                        .data
                        .notes
                        .iter()
                        .any(|n| n.id == *key && n.status == "active" && !memory::sensitive_note(n))
            })
        })
    }
}
pub fn live(r: &Run) -> bool {
    matches!(
        r.status.as_str(),
        "queued" | "manual" | "running" | "supervising" | "retry_wait"
    )
}
pub fn draft(w: &str, r: &mut Run, text: String, time: i64) {
    r.status = "succeeded".into();
    r.text = text;
    r.expires = time + 86400;
    r.decision = if r.picking.is_some() {
        String::new()
    } else {
        "pending".into()
    };
    r.fingerprint = digest(
        json!([
            "review-draft",
            w,
            r.id,
            r.input,
            r.destination,
            r.text,
            r.skill_pins,
            r.used_skills,
            r.expires,
            uid()
        ])
        .to_string(),
    );
}
