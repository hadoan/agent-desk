use super::*;
use planning::ScheduleRules;
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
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
    pub review_dates: Args,
    pub note_versions: BTreeMap<String, u32>,
    pub context_notes: BTreeMap<String, BTreeMap<String, u32>>,
    pub engineering: crate::engineering::Projects,
    pub ledger: crate::spend::Ledger,
    pub connections: BTreeMap<String, crate::connections::Connection>,
    pub transmissions: BTreeMap<String, Value>,
    pub manifests: BTreeMap<String, Value>,
    #[serde(skip)]
    pub pending_packages: Vec<adapters::skills::Package>,
    pub policy: access::Policy,
    pub bindings: Args,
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
    pub history: Vec<Note>,
    pub attempts: Vec<crate::execution::Attempt>,
    generation: u32,
}
impl Company {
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
        if name != "blank" {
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
        }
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
        v["note_versions"] = json!(self.note_versions);
        v["engineering"] = json!(self.engineering);
        v["connections"] = json!(self.connections);
        v["transmissions"] = json!(self.transmissions);
        v["manifests"] = json!(self.manifests);
        v["policy"] = self.policy.view();
        v["attempts"] = json!(self.attempts);
        v["board"] = json!(self.board);
        Ok(v)
    }
    pub fn brief(&self) -> Value {
        let d = &self.data;
        let pending = d
            .runs
            .iter()
            .filter(|r| r.decision == "pending")
            .collect::<Vec<_>>();
        json!({"summary":format!("{} open tasks · {} decisions · {} scheduled starts enabled",d.tasks.iter().filter(|t|t.status!="done").count(),pending.len(),self.due.len()),"decision":pending.first().map_or(String::new(),|r|format!("Review {} from {}",r.task,r.agent)),"risks":d.runs.iter().filter(|r|r.status=="failed").map(|r|format!("{} failed for {}",r.task,r.agent)).collect::<Vec<_>>()})
    }
    pub fn authorize(&self, actor: &str, a: &str, args: &Args) -> Answer<()> {
        let role = self.grants.get(actor).ok_or("membership revoked")?;
        check(
            self.agent(actor)?.kind == "human"
                && match a {
                    "tasks" => matches!(role.as_str(), "worker" | "reviewer"),
                    "post_create" => role == "worker",
                    "post_list" => matches!(role.as_str(), "release" | "marketing"),
                    "post_confirm" => role == "release",
                    "post_edit" | "post_decide" | "post_receipt" => role == "marketing",
                    "claim" | "complete" => role == "worker" && get(args, "agent") == actor,
                    "decide" | "reviews" => role == "reviewer",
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
    pub fn freeze(&mut self) {
        self.data.paused = true;
        self.worker = None;
        self.board.freeze();
        self.engineering.freeze();
        self.grants.clear();
        self.connections.clear();
        for r in &mut self.data.runs {
            if live(r) {
                r.status = "cancelled".into()
            }
            if matches!(r.decision.as_str(), "approved" | "pending") {
                r.decision = "changes".into()
            }
        }
    }
    fn request(&mut self, a: &Args, time: i64, preview: bool) -> Answer {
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
        let skill = self.revision(&agent.skill)?;
        let scheduled = get(a, "key").starts_with("schedule:");
        self.policy
            .require(&agent.id, &task.id, &agent.skill, runtime, scheduled)?;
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
            })
            .filter(|n| {
                self.policy.allows(
                    &agent.id,
                    &task.id,
                    &agent.skill,
                    if n.scope == "shared" {
                        access::Capability::Shared
                    } else {
                        access::Capability::Role
                    },
                )
            })
            .collect::<Vec<_>>();
        selected.sort_by_key(|n| !n.pinned);
        let context = selected
            .iter()
            .take(8)
            .map(|n| {
                (
                    n.id.clone(),
                    self.note_versions.get(&n.id).copied().unwrap_or_default(),
                )
            })
            .collect();
        let notes = selected
            .into_iter()
            .take(8)
            .map(|n| format!("{}: {}", n.source, n.text))
            .collect::<Vec<_>>()
            .join("\n");
        let mut input = format!(
            "{} · {}\n{}\n{}\n{}\nRevision {}\n{}",
            agent.role,
            agent.goal,
            task.title,
            task.criteria,
            skill.text,
            skill.digest,
            notes.chars().take(4000).collect::<String>()
        );
        input.push('\n');
        input.push_str(&planning::manager_evidence(&self.data, &agent.id, time));
        check(input.len() <= 60000, "context exceeds limit")?;
        let plan = digest(json!([self.workspace, agent, task, skill.digest, input]).to_string());
        if preview {
            return Ok(json!({"input":input,"runtime":runtime,"plan":plan}));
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
            input,
            runtime: runtime.clone(),
            status: "queued".into(),
            destination: "Manual handoff".into(),
            created: time,
            ..Default::default()
        };
        let pin = skill.digest.clone();
        let binding = agent.skill.clone();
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
        self.data.runs.push(run);
        Ok(json!({"id":id}))
    }
    pub fn apply(&mut self, action: &str, a: &Args, time: i64, actor: &str) -> Answer {
        let id = get(a, "id");
        let who = get(a, "agent");
        let task = get(a, "task");
        let f = |k: &str| get(a, k).to_string();
        match action {
            "init" | "restore" | "skill" => {}
            "permission" => self.change_access(a)?,
            "connect" => self.connect(a)?,
            "disconnect" => {
                self.connections.remove(required(a, "agent")?);
                for r in &mut self.data.runs {
                    if r.agent == who && r.status == "supervising" {
                        r.status = "cancelled".into()
                    }
                }
            }
            "spend-config" | "spend-reserve" | "spend-release" | "spend-settle" => {
                if (!who.is_empty() || action == "spend-reserve")
                    && self.agent(who)?.kind != "agent"
                {
                    return Err("select an active agent".into());
                }
                if action == "spend-reserve" && self.data.paused {
                    return Err("workspace paused".into());
                }
                return self.ledger.apply(action, a, time);
            }
            "grant" => {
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
            "revoke" => {
                self.grants.remove(id);
                self.board.revoke(id);
                self.invalidate_reviewer(id);
            }
            "agent" => {
                check(
                    !id.is_empty()
                        && !matches!(id, "owner" | "shared" | "private")
                        && id.len() <= 64
                        && matches!(get(a, "kind"), "agent" | "human")
                        && matches!(get(a, "status"), "active" | "paused" | "archived"),
                    "invalid member",
                )?;
                if get(a, "status") != "active" {
                    self.board.revoke(id);
                    self.invalidate_reviewer(id);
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
                if !get(a, "skill").is_empty() {
                    self.revision(get(a, "skill"))?;
                }
                let x = Agent {
                    id: id.into(),
                    name: required(a, "name")?.into(),
                    manager: f("manager"),
                    kind: f("kind"),
                    runtime: if get(a, "kind") == "human" {
                        "manual".into()
                    } else {
                        f("runtime")
                    },
                    role: f("role"),
                    goal: f("goal"),
                    department: f("department"),
                    skill: f("skill"),
                    status: f("status"),
                };
                if let Some(old) = self.data.agents.iter_mut().find(|y| y.id == id) {
                    check(old.kind == x.kind, "identity kind immutable")?;
                    *old = x;
                } else {
                    self.data.agents.push(x)
                }
            }
            "task" => {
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
            "claim" | "complete" | "release" | "handoff" => {
                self.agent(who)?;
                let t = self
                    .data
                    .tasks
                    .iter_mut()
                    .find(|x| x.id == task)
                    .ok_or("unknown task")?;
                match action {
                    "claim" => {
                        check(
                            t.status == "open" && (t.owner.is_empty() || t.owner == who),
                            "already assigned",
                        )?;
                        t.owner = who.into();
                        t.status = "claimed".into()
                    }
                    "handoff" => {
                        check(
                            t.status != "done"
                                && self.data.messages.iter().filter(|x| x.task == task).count()
                                    < 12,
                            "handoff blocked",
                        )?;
                        t.owner = who.into();
                        t.status = "claimed".into();
                        self.data.messages.push(Message {
                            id: uid(),
                            task: task.into(),
                            agent: who.into(),
                            text: required(a, "text")?.into(),
                            due: f("due"),
                            ack: false,
                        })
                    }
                    _ => {
                        check(t.status == "claimed" && t.owner == who, "not claimant")?;
                        if action == "complete" {
                            t.status = "done".into()
                        } else {
                            t.status = "open".into();
                            t.owner.clear()
                        }
                    }
                }
            }
            "ack" => {
                self.data
                    .messages
                    .iter_mut()
                    .find(|x| x.id == id)
                    .ok_or("unknown message")?
                    .ack = true
            }
            "review-skill" => {
                let d = required(a, "digest")?;
                check(
                    self.manifests.get(d).is_none_or(|m| m["mode"] == "adapted"),
                    "unsupported tool requirement",
                )?;
                check(
                    self.data.skills.iter().any(|s| s.id == id && s.digest == d),
                    "unknown digest",
                )?;
                for s in &mut self.data.skills {
                    if s.id == id {
                        s.reviewed = s.digest == d
                    }
                }
            }
            "note" => {
                check(
                    get(a, "text").len() <= 8192 && get(a, "source").len() <= 512,
                    "note exceeds context limit",
                )?;
                required(a, "id")?;
                let scope = f("scope");
                let revision = self.note_versions.entry(id.to_owned()).or_default();
                if let Some(expected) = a.get("version") {
                    check(
                        expected == &revision.to_string(),
                        "note changed, refresh before editing",
                    )?;
                }
                *revision = revision.checked_add(1).ok_or("note revision exhausted")?;
                self.review_dates.remove(id);
                if !get(a, "review_date").is_empty() && get(a, "status") != "deleted" {
                    let date = chrono::NaiveDate::parse_from_str(get(a, "review_date"), "%Y-%m-%d")
                        .map_err(|_| "invalid review date")?;
                    self.review_dates.insert(id.to_owned(), date.to_string());
                }
                for run in &mut self.data.runs {
                    if live(run)
                        && self
                            .context_notes
                            .get(&run.id)
                            .is_some_and(|notes| notes.contains_key(id))
                    {
                        run.status = "cancelled".into()
                    }
                }
                if scope != "private" && scope != "shared" {
                    self.agent(&scope)?;
                }
                if let Some(i) = self.data.notes.iter().position(|n| n.id == id) {
                    self.history.push(self.data.notes.remove(i))
                }
                if get(a, "status") != "deleted" {
                    check(
                        matches!(get(a, "status"), "active" | "archived" | "proposed"),
                        "invalid note status",
                    )?;
                    self.data.notes.push(Note {
                        id: id.into(),
                        scope,
                        status: f("status"),
                        text: required(a, "text")?.into(),
                        pinned: get(a, "pinned") == "true",
                        source: f("source"),
                        confidence: f("confidence"),
                    })
                } else {
                    self.history.retain(|n| n.id != id)
                }
            }
            "pause-all" => self.data.paused = true,
            "resume" => self.data.paused = false,
            "emergency" => {
                self.data.paused = true;
                for r in &mut self.data.runs {
                    if live(r) {
                        r.status = "cancelled".into()
                    }
                }
            }
            "budget" => {
                self.data.limit = required(a, "limit")?
                    .parse::<u32>()
                    .ok()
                    .filter(|x| *x > 0)
                    .ok_or("invalid limit")?
            }
            "preview" | "start" => return self.request(a, time, action == "preview"),
            "schedule" | "unschedule" => {
                required(a, "id")?;
                self.generation += 1;
                self.data.schedules.retain(|x| x.id != id);
                self.due.remove(id);
                for (k, (_, rid)) in &self.keys {
                    if k.starts_with(&format!("schedule:{id}:"))
                        && let Some(r) = self.data.runs.iter_mut().find(|x| &x.id == rid && live(x))
                    {
                        r.status = "cancelled".into()
                    }
                }
                if action == "schedule" {
                    self.agent(who)?;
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
            "cancel" | "edit" | "result" | "decide" | "receipt" => {
                if action != "cancel" && (action != "decide" || get(a, "decision") == "approved") {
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
                    "cancel" => {
                        check(live(r), "already finished")?;
                        r.status = "cancelled".into()
                    }
                    "edit" | "result" => {
                        check(
                            if action == "result" {
                                r.status == "manual"
                            } else {
                                r.status == "succeeded" && r.receipt.is_empty()
                            },
                            "not editable",
                        )?;
                        if action == "edit" {
                            check(
                                a.get("fingerprint").is_none_or(|x| *x == r.fingerprint),
                                "stale draft",
                            )?;
                            r.destination = required(a, "destination")?.into()
                        }
                        draft(
                            &self.workspace,
                            r,
                            adapters::runtime::import(required(a, "text")?)?,
                            time,
                        )
                    }
                    "decide" => {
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
            "worker-start" => self.worker = Some(required(a, "id")?.into()),
            "worker-stop" => self.worker = None,
            a1 if a1.starts_with("flow_") || a1.starts_with("post_") => {
                return self.board.apply_as(a1, a, &self.data.agents, time, actor);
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
        self.review_dates.get(id).is_some_and(|date| {
            chrono::DateTime::from_timestamp(time, 0)
                .is_none_or(|now| date <= &now.date_naive().to_string())
        })
    }
    pub fn context_valid(&self, id: &str, time: i64) -> bool {
        self.context_notes.get(id).is_some_and(|notes| {
            notes.iter().all(|(key, revision)| {
                self.note_versions.get(key).copied().unwrap_or_default() == *revision
                    && !self.note_due(key, time)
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
    r.decision = "pending".into();
    r.fingerprint = digest(
        json!([
            "review-draft",
            w,
            r.id,
            r.input,
            r.destination,
            r.text,
            r.expires,
            uid()
        ])
        .to_string(),
    );
}
