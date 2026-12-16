use crate::{Agent, Post, template::valid_id};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use std::collections::{BTreeMap, BTreeSet};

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

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Flow {
    pub id: String,
    pub name: String,
    pub steps: Vec<Step>,
    pub status: FlowStatus,
    pub revision: u32,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum FlowStatus {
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
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Step {
    #[serde(flatten)]
    pub def: StepDefinition,
    pub status: StepStatus,
    pub evidence: String,
    pub failures: Vec<String>,
    pub updated: i64,
}

impl StepDefinition {
    fn check(&self, agents: &[Agent]) -> Result<(), String> {
        if self.actor != "owner"
            && (self.gate
                || !agents
                    .iter()
                    .any(|a| a.id == self.actor && a.status == "active"))
        {
            return Err("unavailable actor or gate requires verified owner".into());
        }
        Ok(())
    }
}

impl Flow {
    fn new(id: String, name: String, raw: &str, agents: &[Agent]) -> Result<Self, String> {
        let mut defs =
            serde_json::from_str::<Vec<StepDefinition>>(raw).map_err(|e| e.to_string())?;
        if defs.is_empty() || defs.len() > 64 {
            return Err("select 1 to 64 steps".into());
        }
        let mut ids = BTreeSet::new();
        for d in &defs {
            if !valid_id(&d.id)
                || !ids.insert(&d.id)
                || d.title.trim().is_empty()
                || d.title.len() > 360
                || d.after.len() > 16
                || d.after.iter().collect::<BTreeSet<_>>().len() != d.after.len()
                || (d.after.is_empty() && d.when != When::Success)
            {
                return Err("invalid or duplicate step".into());
            }
            d.check(agents)?;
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
            });
        }
        let mut flow = Self {
            id,
            name,
            steps: ordered,
            status: FlowStatus::Active,
            revision: 1,
        };
        flow.refresh();
        Ok(flow)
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
        s.def.check(agents)?;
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
        self.refresh();
        Ok(())
    }
}

impl Board {
    /// The engine authenticates the principal and checks the current grant
    /// before entering this method. Ignore any actor supplied in user fields.
    pub fn apply_as(
        &mut self,
        action: &str,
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
                "post_list"
                    | "post_create"
                    | "post_confirm"
                    | "post_edit"
                    | "post_decide"
                    | "post_receipt"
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
        action: &str,
        args: &Args,
        agents: &[Agent],
        now: i64,
    ) -> Result<Value, String> {
        match action {
            "flow_create" => {
                if self.flows.len() >= 256 {
                    return Err("workflow limit".into());
                }
                let id = format!("flow-{}", self.flows.len() + 1);
                let name = required(args, "name", 180)?.into();
                let flow = Flow::new(id.clone(), name, required(args, "steps", 65536)?, agents)?;
                self.flows.push(flow);
                Ok(json!({"id":id,"revision":1}))
            }
            "flow_advance" | "flow_cancel" => {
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
                if action == "flow_cancel" {
                    f.status = FlowStatus::Cancelled;
                } else {
                    f.advance(args, agents, now)?
                }
                f.revision += 1;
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
            ("decision".into(), decision.into()),
            ("evidence".into(), "verified draft".into()),
        ]);
        b.apply(
            "flow_advance",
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
        b.apply("flow_create", &a, &template("solo").unwrap().agents, 1)
            .unwrap();
        b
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
