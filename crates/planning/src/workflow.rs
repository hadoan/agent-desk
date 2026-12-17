use crate::{Agent, Post, template::valid_id};
use contracts::State;
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use sha2::{Digest, Sha256};
use std::collections::{BTreeMap, BTreeSet};

mod blueprint;
pub use blueprint::{WorkflowTemplate, export_workflows, import_workflows};

pub(crate) type Args = BTreeMap<String, String>;

pub(crate) fn required<'a>(args: &'a Args, key: &str, max: usize) -> Result<&'a str, String> {
    args.get(key)
        .filter(|v| !v.trim().is_empty() && v.len() <= max && !v.contains('\0'))
        .map(String::as_str)
        .ok_or_else(|| format!("missing or invalid {key}"))
}

#[derive(Default, Clone, Debug, Serialize, Deserialize)]
#[serde(default)]
pub struct Board {
    pub workspace: String,
    pub flows: Vec<Flow>,
    pub posts: Vec<Post>,
}

#[derive(Clone, Debug, Serialize)]
pub struct Flow {
    pub id: String,
    pub name: String,
    pub steps: Vec<Step>,
    pub status: FlowStatus,
    pub revision: u32,
    pub blocked: String,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum FlowStatus {
    Draft,
    Active,
    Completed,
    Cancelled,
    Rejected,
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum StepStatus {
    Ready,
    #[default]
    Waiting,
    Done,
    Rejected,
    Skipped,
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum When {
    #[default]
    Success,
    Rejected,
    Always,
}
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Automation {
    #[default]
    Manual,
    TaskDone,
    ApprovedRun,
    Collect,
}

/// All evidence comes from the authenticated workspace snapshot. The
/// predicate rechecks current role, task and pinned skill permissions.
struct Context<'a> {
    workspace: &'a str,
    state: &'a State,
    now: i64,
    allowed: &'a dyn Fn(&str, &str, &str) -> bool,
}
fn hash(value: impl Serialize) -> String {
    format!(
        "{:x}",
        Sha256::digest(serde_json::to_vec(&value).expect("serializable evidence"))
    )
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct StepDefinition {
    pub id: String,
    pub title: String,
    pub actor: String,
    #[serde(default)]
    pub after: Vec<String>,
    #[serde(default)]
    pub gate: bool,
    #[serde(default)]
    pub when: When,
    #[serde(default)]
    pub automation: Automation,
    #[serde(default)]
    pub task: String,
    #[serde(default)]
    pub run: String,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Step {
    #[serde(flatten)]
    pub def: StepDefinition,
    pub status: StepStatus,
    pub evidence: String,
    pub failures: Vec<String>,
    pub updated: i64,
    #[serde(default)]
    pub source_digest: String,
    #[serde(default)]
    pub recorded_by: String,
}

impl<'de> Deserialize<'de> for Flow {
    fn deserialize<D: serde::Deserializer<'de>>(d: D) -> Result<Self, D::Error> {
        #[derive(Deserialize)]
        #[serde(remote = "Flow")]
        struct StoredFlow {
            id: String,
            name: String,
            steps: Vec<Step>,
            status: FlowStatus,
            revision: u32,
            #[serde(default)]
            blocked: String,
        }
        // Check topology independently of current account status so an
        // archived role does not make its historical evidence unreadable.
        let flow = StoredFlow::deserialize(d)?;
        let mut seen = BTreeSet::new();
        if !(1..=64).contains(&flow.steps.len()) {
            return Err(serde::de::Error::custom("invalid stored workflow size"));
        }
        for step in &flow.steps {
            let def = &step.def;
            if !valid_id(&def.id)
                || def.after.len() > 16
                || def.after.iter().collect::<BTreeSet<_>>().len() != def.after.len()
                || !def.after.iter().all(|id| seen.contains(id))
                || !seen.insert(&def.id)
                || step.failures.len() > 2
                || (def.gate && (def.actor != "owner" || def.automation != Automation::Manual))
            {
                return Err(serde::de::Error::custom("invalid stored workflow step"));
            }
        }
        if flow.status == FlowStatus::Draft {
            blueprint::validate_stored(&flow).map_err(serde::de::Error::custom)?;
        }
        Ok(flow)
    }
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum DefinitionKind {
    Instance,
    Blueprint,
}

impl StepDefinition {
    fn valid_shape(&self) -> bool {
        valid_id(&self.id)
            && !self.title.trim().is_empty()
            && self.title.len() <= 360
            && !self.title.contains('\0')
            && self.after.len() <= 16
            && self.after.iter().collect::<BTreeSet<_>>().len() == self.after.len()
            && (!self.after.is_empty() || self.when == When::Success)
    }

    fn check_rule(&self, kind: DefinitionKind) -> Result<(), String> {
        if kind == DefinitionKind::Blueprint && !valid_id(&self.actor) {
            return Err("invalid workflow actor".into());
        }
        let unbound = self.task.is_empty() && self.run.is_empty();
        let valid = match self.automation {
            Automation::Manual => unbound,
            Automation::TaskDone | Automation::ApprovedRun if kind == DefinitionKind::Blueprint => {
                unbound
            }
            Automation::TaskDone => !self.task.is_empty() && self.run.is_empty(),
            Automation::ApprovedRun => !self.task.is_empty() && !self.run.is_empty(),
            Automation::Collect => self.actor == "owner" && unbound && !self.after.is_empty(),
        };
        if !valid
            || self.task.len() > 128
            || self.run.len() > 128
            || self.automation != Automation::Manual && (self.gate || self.when != When::Success)
        {
            return Err("invalid evidence rule or automated human gate".into());
        }
        if self.gate && self.actor != "owner" {
            return Err("unavailable actor or gate requires verified owner".into());
        }
        Ok(())
    }

    fn check(&self, agents: &[Agent], kind: DefinitionKind) -> Result<(), String> {
        self.check_rule(kind)?;
        if self.actor != "owner"
            && !agents
                .iter()
                .any(|a| a.id == self.actor && a.status == "active")
        {
            return Err("unavailable actor or gate requires verified owner".into());
        }
        Ok(())
    }

    fn source(&self, ctx: &Context<'_>) -> Result<(String, bool), String> {
        self.check(&ctx.state.agents, DefinitionKind::Instance)?;
        if !(ctx.allowed)(&self.actor, &self.task, &self.run) {
            return Err("workflow permission denied".into());
        }
        if self.automation == Automation::Collect {
            return Ok((String::new(), true));
        }
        let task = ctx
            .state
            .tasks
            .iter()
            .find(|t| {
                t.id == self.task
                    && t.owner == self.actor
                    && matches!(t.status.as_str(), "claimed" | "done")
            })
            .ok_or("claim the bound task with the selected actor")?;
        let mut pinned = task.clone();
        pinned.status.clear();
        let deps_done = task
            .dependencies
            .split(',')
            .map(str::trim)
            .filter(|id| !id.is_empty())
            .all(|id| {
                ctx.state
                    .tasks
                    .iter()
                    .any(|t| t.id == id && t.status == "done")
            });
        if self.automation == Automation::TaskDone {
            return Ok((
                hash((ctx.workspace, pinned)),
                deps_done && task.status == "done",
            ));
        }
        let run = ctx
            .state
            .runs
            .iter()
            .find(|r| {
                r.id == self.run
                    && r.agent == self.actor
                    && r.task == self.task
                    && r.status == "succeeded"
                    && !r.fingerprint.is_empty()
                    && matches!(r.decision.as_str(), "pending" | "approved" | "delivered")
                    && (r.decision == "delivered" || r.expires > ctx.now)
            })
            .ok_or("missing, expired or invalidated run approval")?;
        let pin = hash((
            ctx.workspace,
            pinned,
            &run.id,
            &run.fingerprint,
            &run.destination,
            &run.text,
        ));
        Ok((
            pin,
            deps_done && matches!(run.decision.as_str(), "approved" | "delivered"),
        ))
    }
}

impl Flow {
    fn new(id: String, name: String, raw: &str, agents: &[Agent]) -> Result<Self, String> {
        let defs = serde_json::from_str(raw).map_err(|e| e.to_string())?;
        Self::build(id, name, defs, agents, DefinitionKind::Instance)
    }

    fn build(
        id: String,
        name: String,
        mut defs: Vec<StepDefinition>,
        agents: &[Agent],
        kind: DefinitionKind,
    ) -> Result<Self, String> {
        if name.trim().is_empty() || name.len() > 180 || name.contains('\0') {
            return Err("missing or invalid name".into());
        }
        if defs.is_empty() || defs.len() > 64 {
            return Err("select 1 to 64 steps".into());
        }
        let mut ids = BTreeSet::new();
        for d in &defs {
            if !d.valid_shape() || !ids.insert(&d.id) {
                return Err("invalid or duplicate step".into());
            }
            d.check(agents, kind)?;
        }
        let mut ordered = Vec::new();
        let mut seen = BTreeSet::new();
        while !defs.is_empty() {
            let at = defs
                .iter()
                .position(|d| d.after.iter().all(|id| seen.contains(id)))
                .ok_or("cycle or missing prerequisite")?;
            let def = defs.remove(at);
            seen.insert(def.id.clone());
            ordered.push(Step {
                def,
                status: StepStatus::Waiting,
                evidence: String::new(),
                failures: vec![],
                updated: 0,
                source_digest: String::new(),
                recorded_by: String::new(),
            });
        }
        let mut flow = Self {
            id,
            name,
            steps: ordered,
            status: match kind {
                DefinitionKind::Instance => FlowStatus::Active,
                DefinitionKind::Blueprint => FlowStatus::Draft,
            },
            revision: 1,
            blocked: String::new(),
        };
        if kind == DefinitionKind::Instance {
            flow.refresh();
        }
        Ok(flow)
    }

    fn automated(&self) -> bool {
        self.steps
            .iter()
            .any(|s| s.def.automation != Automation::Manual)
    }
    fn pin(&mut self, ctx: &Context<'_>) -> Result<(), String> {
        for s in &mut self.steps {
            if s.def.automation != Automation::Manual {
                s.source_digest = s.def.source(ctx)?.0
            }
        }
        Ok(())
    }

    // Validate before applying any transitions. A changed destination or
    // revoked source stops even an already-ready owner decision.
    fn inspect(&self, ctx: &Context<'_>) -> Result<Vec<bool>, String> {
        let mut ready = Vec::with_capacity(self.steps.len());
        for s in &self.steps {
            if s.status == StepStatus::Skipped || s.def.automation == Automation::Manual {
                ready.push(false);
                continue;
            }
            let (pin, ok) = s.def.source(ctx)?;
            if pin != s.source_digest || (s.status == StepStatus::Done && !ok) {
                return Err("workflow evidence changed, cancel and recreate".into());
            }
            ready.push(ok)
        }
        Ok(ready)
    }

    /// The graph is topologically sorted. One pass over at most 64 nodes
    /// can settle chains and parallel joins. No tools or model requests.
    fn settle(&mut self, ctx: &Context<'_>) -> bool {
        if self.status != FlowStatus::Active || !self.automated() || ctx.state.paused {
            return false;
        }
        let ready = match self.inspect(ctx) {
            Ok(ready) => ready,
            Err(reason) => {
                let changed = self.blocked != reason;
                self.blocked = reason;
                return changed;
            }
        };
        let mut changed = !self.blocked.is_empty();
        self.blocked.clear();
        for (i, ok) in ready.into_iter().enumerate() {
            let s = &self.steps[i];
            if !ok || s.status != StepStatus::Ready {
                continue;
            }
            let evidence = match s.def.automation {
                Automation::Manual => continue,
                Automation::TaskDone => format!("task {} · {}", s.def.task, s.source_digest),
                Automation::ApprovedRun => format!("run {} · {}", s.def.run, s.source_digest),
                Automation::Collect => self.steps[..i]
                    .iter()
                    .filter(|p| s.def.after.contains(&p.def.id) && p.status == StepStatus::Done)
                    .map(|p| {
                        format!(
                            "{} · {}",
                            p.def.id,
                            hash((&p.evidence, p.updated, &p.recorded_by))
                        )
                    })
                    .collect::<Vec<_>>()
                    .join("\n"),
            };
            let step = &mut self.steps[i];
            step.status = StepStatus::Done;
            step.updated = ctx.now;
            step.evidence = evidence;
            step.recorded_by = "local-rule".into();
            changed = true;
            self.refresh();
        }
        changed
    }

    /// Steps are stored topologically so one pass settles skipped branches,
    /// joins and downstream readiness without executing user code.
    fn refresh(&mut self) {
        use StepStatus::*;
        let mut states = BTreeMap::new();
        let mut open = false;
        for s in &mut self.steps {
            if s.status == Waiting {
                let parents = s.def.after.iter().map(|id| &states[id]).collect::<Vec<_>>();
                let any = |state: StepStatus| parents.contains(&&state);
                if !any(Waiting) && !any(Ready) {
                    let enabled = match s.def.when {
                        When::Success => !any(Rejected) && (parents.is_empty() || any(Done)),
                        When::Rejected => any(Rejected),
                        When::Always => true,
                    };
                    s.status = if enabled { Ready } else { Skipped };
                }
            }
            open |= matches!(s.status, Waiting | Ready);
            states.insert(s.def.id.clone(), s.status.clone());
        }
        if !open {
            let failed = self.steps.iter().any(|s| {
                s.status == Rejected
                    && !self
                        .steps
                        .iter()
                        .any(|t| t.def.when == When::Rejected && t.def.after.contains(&s.def.id))
            });
            self.status = if failed {
                FlowStatus::Rejected
            } else {
                FlowStatus::Completed
            };
        }
    }

    fn advance(&mut self, args: &Args, agents: &[Agent], now: i64) -> Result<(), String> {
        let step = required(args, "step", 64)?;
        let s = self
            .steps
            .iter_mut()
            .find(|s| s.def.id == step && s.status == StepStatus::Ready)
            .ok_or("step not ready")?;
        if s.def.gate {
            required(args, "revision", 16)?;
        }
        s.def.check(agents, DefinitionKind::Instance)?;
        if s.def.automation != Automation::Manual {
            return Err("automatic step requires verified evidence".into());
        }
        let evidence = required(args, "evidence", 4096)?.to_owned();
        match (s.def.gate, required(args, "decision", 16)?) {
            (false, "done") | (true, "approve") => s.status = StepStatus::Done,
            (_, "reject") => s.status = StepStatus::Rejected,
            (false, "retry") if s.failures.len() < 2 => {
                s.failures.push(evidence);
                s.updated = now;
                return Ok(());
            }
            _ => return Err("invalid decision or retry limit".into()),
        }
        s.updated = now;
        s.evidence = evidence;
        s.recorded_by = "owner".into();
        self.refresh();
        Ok(())
    }
}

impl Board {
    /// The engine authenticates the principal and checks the current grant
    /// before entering this method. Ignore any actor supplied in user fields.
    pub fn apply_as(
        &mut self,
        action: contracts::Action,
        args: &Args,
        agents: &[Agent],
        now: i64,
        actor: &str,
    ) -> Result<Value, String> {
        if actor == "owner" {
            return self.apply(action, args, agents, now);
        }
        if !agents
            .iter()
            .any(|a| a.id == actor && a.kind == "human" && a.status == "active")
            || !matches!(
                action,
                contracts::Action::PostList
                    | contracts::Action::PostCreate
                    | contracts::Action::PostConfirm
                    | contracts::Action::PostEdit
                    | contracts::Action::PostDecide
                    | contracts::Action::PostReceipt
            )
        {
            return Err("permission denied".into());
        }
        self.post_as(action, args, now, actor)
    }

    /// Caller authenticates the local owner and persists changes and audit in
    /// one transaction. A chart entry cannot act as a verified principal.
    pub fn apply(
        &mut self,
        action: contracts::Action,
        args: &Args,
        agents: &[Agent],
        now: i64,
    ) -> Result<Value, String> {
        self.dispatch(action, args, agents, now, None)
    }

    pub fn apply_local(
        &mut self,
        action: contracts::Action,
        args: &Args,
        state: &State,
        now: i64,
        allowed: &dyn Fn(&str, &str, &str) -> bool,
    ) -> Result<Value, String> {
        let workspace = self.workspace.clone();
        let ctx = Context {
            workspace: &workspace,
            state,
            now,
            allowed,
        };
        if action != contracts::Action::FlowCancel && (state.paused || !(allowed)("owner", "", ""))
        {
            return Err("workflow paused or approval denied".into());
        }
        self.dispatch(action, args, &state.agents, now, Some(&ctx))
    }

    pub fn settle(&mut self, state: &State, now: i64, allowed: &dyn Fn(&str, &str, &str) -> bool) {
        if !(allowed)("owner", "", "") {
            return;
        }
        let ctx = Context {
            workspace: &self.workspace,
            state,
            now,
            allowed,
        };
        for f in &mut self.flows {
            if f.settle(&ctx) {
                f.revision = f.revision.saturating_add(1)
            }
        }
    }
    fn dispatch(
        &mut self,
        action: contracts::Action,
        args: &Args,
        agents: &[Agent],
        now: i64,
        ctx: Option<&Context<'_>>,
    ) -> Result<Value, String> {
        match action {
            contracts::Action::FlowCreate => {
                if self.flows.len() >= 256 {
                    return Err("workflow limit".into());
                }
                let id = format!("flow-{}", self.flows.len() + 1);
                let name = required(args, "name", 180)?.into();
                let mut flow =
                    Flow::new(id.clone(), name, required(args, "steps", 65536)?, agents)?;
                if flow.automated() {
                    let ctx = ctx.ok_or("workspace evidence required")?;
                    flow.pin(ctx)?;
                    flow.settle(ctx);
                }
                self.flows.push(flow);
                Ok(json!({"id":id,"revision":1}))
            }
            contracts::Action::FlowAdvance | contracts::Action::FlowCancel => {
                let id = required(args, "id", 64)?;
                let f = self
                    .flows
                    .iter_mut()
                    .find(|f| f.id == id && f.status == FlowStatus::Active)
                    .ok_or("no active workflow")?;
                if let Some(rev) = args.get("revision")
                    && *rev != f.revision.to_string()
                {
                    return Err("stale workflow".into());
                }
                let next_revision = f
                    .revision
                    .checked_add(1)
                    .ok_or("workflow revision exhausted")?;
                if action == contracts::Action::FlowCancel {
                    f.status = FlowStatus::Cancelled;
                } else {
                    if f.automated() {
                        required(args, "revision", 16)?;
                        f.inspect(ctx.ok_or("workspace evidence required")?)?;
                    }
                    f.advance(args, agents, now)?;
                    if let Some(ctx) = ctx {
                        f.settle(ctx);
                    }
                }
                f.revision = next_revision;
                Ok(json!({"id":id,"revision":f.revision,"status":f.status}))
            }
            _ => self.apply_post(action, args, now),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::template;
    const STEPS: &str = r#"[
        {"id":"finding","actor":"seo","title":"Research"},
        {"id":"marketing","actor":"cmo","title":"Review","after":["finding"]},
        {"id":"product","actor":"cpo","title":"Define scope","after":["marketing"]},
        {"id":"engineering","actor":"cto","title":"Review risk","after":["marketing"]},
        {"id":"review","actor":"owner","title":"Decide","gate":true,"after":["product","engineering"]},
        {"id":"revise","actor":"cmo","title":"Revise","after":["review"],"when":"rejected"}
    ]"#;
    fn advance(b: &mut Board, step: &str, decision: &str) -> Result<Value, String> {
        let args = Args::from([
            ("id".into(), "flow-1".into()),
            ("step".into(), step.into()),
            ("revision".into(), b.flows[0].revision.to_string()),
            ("decision".into(), decision.into()),
            ("evidence".into(), "verified draft".into()),
        ]);
        b.apply(
            contracts::Action::FlowAdvance,
            &args,
            &template("solo").unwrap().agents,
            1000,
        )
    }
    fn create() -> Board {
        let mut b = Board::default();
        let a = Args::from([
            ("name".into(), "Brief".into()),
            ("steps".into(), STEPS.into()),
        ]);
        b.apply(
            contracts::Action::FlowCreate,
            &a,
            &template("solo").unwrap().agents,
            1,
        )
        .unwrap();
        b
    }
    #[test]
    fn stored_graph_rejects_reordered_edges_and_forged_gates() {
        let saved = serde_json::to_value(create()).unwrap();
        for (index, field, value) in [
            (0, "after", json!(["review"])),
            (2, "after", json!(["absent"])),
            (4, "actor", json!("cmo")),
            (2, "id", json!("marketing")),
        ] {
            let mut bad = saved.clone();
            bad["flows"][0]["steps"][index][field] = value;
            assert!(serde_json::from_value::<Board>(bad).is_err());
        }
    }

    #[test]
    fn restart_at_gate_resume_exactly_once() {
        let mut b = create();
        for step in ["finding", "marketing", "product"] {
            advance(&mut b, step, "done").unwrap();
        }
        assert!(advance(&mut b, "review", "approve").is_err());
        advance(&mut b, "engineering", "done").unwrap();
        let mut b: Board = serde_json::from_slice(&serde_json::to_vec(&b).unwrap()).unwrap();
        advance(&mut b, "review", "approve").unwrap();
        assert!(advance(&mut b, "review", "approve").is_err());
        assert_eq!(b.flows[0].status, FlowStatus::Completed);
        assert_eq!(b.flows[0].steps.last().unwrap().status, StepStatus::Skipped);
    }
    #[test]
    fn reject_branch_and_bounds() {
        let mut b = create();
        for _ in 0..2 {
            advance(&mut b, "finding", "retry").unwrap();
        }
        assert!(advance(&mut b, "finding", "retry").is_err());
        for step in ["finding", "marketing", "product", "engineering"] {
            advance(&mut b, step, "done").unwrap();
        }
        advance(&mut b, "review", "reject").unwrap();
        assert_eq!(b.flows[0].steps.last().unwrap().status, StepStatus::Ready);
        advance(&mut b, "revise", "done").unwrap();
        assert_eq!(b.flows[0].status, FlowStatus::Completed);
    }
    #[test]
    fn refuse_orphan_cycle_agent_gate_and_preapproved_input() {
        let a = template("solo").unwrap().agents;
        for raw in [
            STEPS.replace("\"owner\"", "\"cto\""),
            STEPS.replace("[\"finding\"]", "[\"missing\"]"),
            STEPS.replace("[\"finding\"]", "[\"review\"]"),
            STEPS.replace("\"gate\":true", "\"status\":\"done\""),
        ] {
            assert!(Flow::new("1".into(), "Flow".into(), &raw, &a).is_err());
        }
    }
}

#[cfg(test)]
mod local_evidence {
    use super::*;
    use contracts::{Run, Task};
    fn state() -> State {
        State {
            agents: crate::template("solo").unwrap().agents,
            tasks: vec![Task {
                id: "test".into(),
                title: "Confirm scope".into(),
                owner: "cpo".into(),
                status: "claimed".into(),
                ..Task::default()
            }],
            runs: vec![Run {
                id: "proposal".into(),
                agent: "cpo".into(),
                task: "test".into(),
                status: "succeeded".into(),
                text: "private evidence".into(),
                destination: "local".into(),
                decision: "pending".into(),
                expires: 500,
                fingerprint: "exact".into(),
                ..Run::default()
            }],
            ..Default::default()
        }
    }
    fn create() -> Args {
        Args::from([("name".into(),"Evidence review".into()),("steps".into(),json!([
            {"id":"work","title":"Wait for completion","automation":"task_done","actor":"cpo","task":"test"},
            {"id":"proposal","title":"Wait for an approved version","automation":"approved_run","actor":"cpo","task":"test","run":"proposal"},
            {"id":"join","title":"Join sources","automation":"collect","actor":"owner","after":["work","proposal"]},
            {"id":"decision","title":"Choose","gate":true,"actor":"owner","after":["join"]},
            {"id":"close","title":"Record reference","automation":"collect","actor":"owner","after":["decision"]}
        ]).to_string())])
    }
    fn allow(_: &str, _: &str, _: &str) -> bool {
        true
    }
    fn args(step: &str, decision: &str, revision: u32) -> Args {
        Args::from([
            ("id".into(), "flow-1".into()),
            ("step".into(), step.into()),
            ("revision".into(), revision.to_string()),
            ("decision".into(), decision.into()),
            ("evidence".into(), "Owner saw the source".into()),
        ])
    }
    #[test]
    fn only_observed_changes_can_progress_and_gate_survives_restart() {
        let mut b = Board::default();
        let mut s = state();
        b.apply_local(contracts::Action::FlowCreate, &create(), &s, 1, &allow)
            .unwrap();
        assert!(
            b.apply_local(
                contracts::Action::FlowAdvance,
                &args("work", "done", 1),
                &s,
                2,
                &allow
            )
            .is_err()
        );
        s.paused = true;
        s.tasks[0].status = "done".into();
        b.settle(&s, 3, &allow);
        assert_eq!(b.flows[0].revision, 1);
        s.paused = false;
        b.settle(&s, 4, &allow);
        assert_eq!(b.flows[0].steps[0].status, StepStatus::Done);
        assert_eq!(b.flows[0].steps[2].status, StepStatus::Waiting);
        s.runs[0].decision = "approved".into();
        b.settle(&s, 5, &allow);
        let mut b: Board = serde_json::from_slice(&serde_json::to_vec(&b).unwrap()).unwrap();
        b.settle(&s, 6, &allow);
        assert_eq!(b.flows[0].revision, 3);
        assert_eq!(b.flows[0].steps[3].status, StepStatus::Ready);
        assert!(b.flows[0].steps[2].evidence.contains("proposal"));
        assert!(
            !serde_json::to_string(&b)
                .unwrap()
                .contains("private evidence")
        );
        let confirm = args("decision", "approve", 3);
        assert!(
            b.apply_local(contracts::Action::FlowAdvance, &confirm, &s, 500, &allow)
                .is_err()
        );
        assert!(
            b.apply_local(
                contracts::Action::FlowAdvance,
                &confirm,
                &s,
                7,
                &|actor, _, _| actor != "cpo"
            )
            .is_err()
        );
        let mut changed = s.clone();
        changed.runs[0].destination = "different".into();
        assert!(
            b.apply_local(
                contracts::Action::FlowAdvance,
                &confirm,
                &changed,
                7,
                &allow
            )
            .is_err()
        );
        changed = s.clone();
        changed.runs[0].text = "edited".into();
        assert!(
            b.apply_local(
                contracts::Action::FlowAdvance,
                &confirm,
                &changed,
                7,
                &allow
            )
            .is_err()
        );
        let mut rejected = b.clone();
        rejected
            .apply_local(
                contracts::Action::FlowAdvance,
                &args("decision", "reject", 3),
                &s,
                8,
                &allow,
            )
            .unwrap();
        assert_eq!(rejected.flows[0].steps[4].status, StepStatus::Skipped);
        b.apply_local(contracts::Action::FlowAdvance, &confirm, &s, 8, &allow)
            .unwrap();
        assert_eq!(b.flows[0].status, FlowStatus::Completed);
        assert_eq!(b.flows[0].steps[4].updated, 8);
        assert!(
            b.apply_local(contracts::Action::FlowAdvance, &confirm, &s, 9, &allow)
                .is_err()
        );
        b.settle(&changed, 10, &allow);
        assert_eq!(b.flows[0].revision, 4);
    }
    #[test]
    fn invalid_sources_and_automated_gates_are_refused() {
        let mut s = state();
        let mut b = Board::default();
        let mut invalid = create();
        let mut steps: Value = serde_json::from_str(&invalid["steps"]).unwrap();
        steps[2]["gate"] = json!(true);
        invalid.insert("steps".into(), steps.to_string());
        assert!(
            b.apply_local(contracts::Action::FlowCreate, &invalid, &s, 1, &allow)
                .is_err()
        );
        s.tasks[0].owner = "cto".into();
        assert!(
            b.apply_local(contracts::Action::FlowCreate, &create(), &s, 2, &allow)
                .is_err()
        );
        assert!(b.flows.is_empty());
    }
}
