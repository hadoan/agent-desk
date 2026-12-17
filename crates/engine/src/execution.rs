//! Attempt fencing and runtime port. Only local draft generation is registered.
use crate::{
    Answer, Run,
    store::{RunRead, RunVersion},
};
use crate::{Args, Company, Desk, required};
use serde::{Deserialize, Serialize};

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(transparent)]
pub struct RunId(pub String);
pub(crate) trait RunStore {
    async fn read(&self, ctx: &Context<'_>, args: &Args) -> Answer<(Company, RunVersion)>;
    async fn enqueue(
        &self,
        context: &Context<'_>,
        state: &mut Company,
        version: RunVersion,
    ) -> Answer<()>;
}
pub(crate) struct Context<'a> {
    pub workspace: &'a str,
    pub actor: &'a str,
    pub now: i64,
}
pub(crate) struct RequestRun<'a> {
    pub fields: &'a Args,
}
impl RequestRun<'_> {
    pub async fn execute(&self, ctx: Context<'_>, store: &impl RunStore) -> Answer {
        if ctx.actor != "owner" {
            return Err("only a local owner may request a run".into());
        }
        let fields = self.fields;
        if fields.keys().any(|k| {
            !matches!(
                k.as_str(),
                "agent" | "task" | "runtime" | "plan" | "key" | "skills"
            )
        }) || required(fields, "key")?.starts_with("schedule:")
            || fields["key"].len() > 128
        {
            return Err("unsupported request fields or reserved request key".into());
        }
        let (mut state, v) = store.read(&ctx, fields).await?;
        if let Some(value) = state.replay(fields)? {
            return Ok(value);
        }
        state.verify_source(fields)?;
        let receipt = state.apply(contracts::Action::Start, fields, ctx.now, ctx.actor)?;
        if let Err(conflict) = store.enqueue(&ctx, &mut state, v).await {
            let (newer, _) = store.read(&ctx, fields).await?;
            return newer.replay(fields)?.ok_or(conflict);
        }
        Ok(receipt)
    }
}
impl RunStore for Desk {
    async fn read(&self, ctx: &Context<'_>, args: &Args) -> Answer<(Company, RunVersion)> {
        if let Some(scope) = self
            .run_scope(ctx.workspace, RunRead::Start(args, ctx.now))
            .await?
        {
            return Ok(scope);
        }
        let (state, v) = self
            .load(ctx.workspace)
            .await?
            .ok_or("workspace not found")?;
        Ok((state, RunVersion::full(v)))
    }
    async fn enqueue(&self, ctx: &Context<'_>, state: &mut Company, v: RunVersion) -> Answer<()> {
        self.save_run(v, state, "start", ctx.actor, ctx.now).await
    }
}
#[derive(Default, Serialize, Deserialize, Debug, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum Outcome {
    #[default]
    Running,
    Failed,
    Succeeded,
    Handoff,
    Interrupted,
    Cancelled,
}
#[derive(Serialize, Deserialize)]
pub struct Attempt {
    pub run: RunId,
    pub number: u32,
    pub started: i64,
    pub ended: Option<i64>,
    pub outcome: Outcome,
    pub runtime: String,
    pub skill_digest: String,
    pub tokens: Option<u64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub input_tokens: Option<u64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub output_tokens: Option<u64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub cache_write: Option<u64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub cache_read: Option<u64>,
    pub cost: Option<String>,
}
impl Attempt {
    pub fn start(r: &Run, started: i64, skill_digest: String) -> Self {
        Self {
            run: RunId(r.id.clone()),
            number: r.attempt,
            started,
            ended: None,
            outcome: Outcome::Running,
            runtime: r.runtime.clone(),
            skill_digest,
            tokens: None,
            input_tokens: None,
            output_tokens: None,
            cache_write: None,
            cache_read: None,
            cost: None,
        }
    }
    pub fn record_usage(&mut self, input: Option<u64>, output: Option<u64>) {
        self.input_tokens = input;
        self.output_tokens = output;
        self.tokens = input.zip(output).and_then(|(a, b)| a.checked_add(b));
    }
    pub fn finish(&mut self, now: i64, outcome: Outcome) -> Answer<()> {
        if self.ended.is_some() || outcome == Outcome::Running {
            return Err("stale attempt".into());
        }
        self.ended = Some(now);
        self.outcome = outcome;
        Ok(())
    }
}
pub trait Runtime {
    fn generate(&self, runtime: &str, input: &str) -> Answer<String>;
}
pub struct Offline;
impl Runtime for Offline {
    fn generate(&self, runtime: &str, input: &str) -> Answer<String> {
        match runtime {
            "manual" => adapters::runtime::handoff(input),
            _ => adapters::runtime::demo(runtime, input),
        }
    }
}
#[test]
fn usage_keeps_known_components_without_fabricating_a_total() {
    for (input, output, total) in [
        (Some(3), Some(2), Some(5)),
        (Some(0), None, None),
        (None, Some(12), None),
        (Some(u64::MAX), Some(1), None),
    ] {
        let mut attempt = Attempt::start(&Run::default(), 10, "test".into());
        attempt.record_usage(input, output);
        let wire = serde_json::to_value(&attempt).unwrap();
        let recovered: Attempt = serde_json::from_value(wire.clone()).unwrap();
        assert_eq!(
            (
                recovered.input_tokens,
                recovered.output_tokens,
                recovered.tokens
            ),
            (input, output, total)
        );
        let reply: contracts::responses::Attempt = serde_json::from_value(wire).unwrap();
        assert_eq!(
            (reply.input_tokens, reply.output_tokens, reply.tokens),
            (input, output, total)
        );
        assert!(reply.cost.is_none());
    }
}

#[test]
fn cancelled_attempt_rejects_late_answer() {
    let mut a = Attempt::start(&Run::default(), 10, "demo".into());
    a.finish(12, Outcome::Cancelled).unwrap();
    assert!(a.finish(13, Outcome::Succeeded).is_err());
    assert_eq!(a.outcome, Outcome::Cancelled);
}
