use super::*;
use crate::store::{RunRead, RunVersion};
use execution::{Attempt, Offline, Outcome, Runtime};

// An isolated host cannot make external requests. Preserve uncertainty for
// all other destinations, including legacy receipts with no provider tag.
fn interrupt_supervised(run: &mut Run, receipt: Option<&mut Value>) -> bool {
    if let Some(record) =
        receipt.filter(|x| x["provider"] == "wasm-v1" || x["provider"] == "native-v1")
    {
        run.status = "failed".into();
        record["outcome"] = json!("interrupted locally");
        true
    } else {
        run.status = "needs_reconciliation".into();
        false
    }
}

impl Company {
    // Memory invalidation and cancellation can end an attempt between worker
    // polls. Close the attempt in the same commit, before the worker exits.
    pub(crate) fn settle_stopped_attempts(&mut self, time: i64) -> Answer<()> {
        for attempt in self.attempts.iter_mut().filter(|a| a.ended.is_none()) {
            let Some(run) = self.data.runs.iter_mut().find(|r| r.id == attempt.run.0) else {
                continue;
            };
            match run.status.as_str() {
                "cancelled" => attempt.finish(time, Outcome::Cancelled)?,
                "needs_reconciliation" => {
                    let receipt = self.transmissions.get_mut(&run.id);
                    interrupt_supervised(run, receipt);
                    attempt.finish(time, Outcome::Interrupted)?;
                }
                _ => {}
            }
        }
        Ok(())
    }
}

pub(super) fn schedule_args(s: &Schedule, due: i64) -> Args {
    let task = if s.task.is_empty() {
        format!("routine-{}", s.id)
    } else {
        s.task.clone()
    };
    Args::from([
        ("agent".into(), s.agent.clone()),
        ("task".into(), task),
        (
            "key".into(),
            format!("schedule:{}:{}:{due}", s.id, s.revision),
        ),
    ])
}

// The scoped and full paths share slot consumption and authorization rules.
fn advance_schedule(
    c: &mut Company,
    s: &Schedule,
    due: i64,
    time: i64,
    blocked: bool,
) -> Answer<(&'static str, Option<String>)> {
    c.due.remove(&s.id);
    if let Some(next) = planning::next(s, time + 1)?.first() {
        c.due.insert(s.id.clone(), next.utc);
    }
    if blocked {
        return Ok(("local-slot-blocked", None));
    }
    if time - due >= 300 {
        return Ok(("missed", None));
    }
    let args = schedule_args(s, due);
    let task = get(&args, "task");
    if s.task.is_empty() && c.agent(&s.agent).is_ok() && !c.data.tasks.iter().any(|t| t.id == task)
    {
        c.data.tasks.push(Task {
            id: task.into(),
            title: c.agent(&s.agent)?.goal.clone(),
            owner: s.agent.clone(),
            status: "claimed".into(),
            ..Default::default()
        });
    }
    if c.verify_source(&args).is_ok()
        && c.replay(&args)?.is_none()
        && let Ok(started) = c.apply(Action::Start, &args, time, "scheduler")
    {
        Ok((
            "scheduled",
            Some(started["id"].as_str().ok_or("missing run")?.to_owned()),
        ))
    } else {
        Ok(("blocked", None))
    }
}
impl Desk {
    pub async fn tick_all(&self) {
        if let Ok(list) = self.spaces().await {
            for w in list {
                let _ = self.tick(&w).await;
            }
        }
        if self.drain().await.is_err() {
            tracing::warn!("activity projection deferred");
        }
    }
    pub async fn tick(&self, w: &str) -> Answer {
        if !slug(w) {
            return Err("invalid workspace".into());
        }
        let lock = std::fs::OpenOptions::new()
            .create(true)
            .truncate(false)
            .write(true)
            .open(self.root.join(format!("scheduler-{w}.local")))
            .map_err(err)?;
        if lock.try_lock().is_err() {
            return Ok(json!("busy"));
        }
        if let Some(status) = self.idle_tick(w).await? {
            return Ok(status);
        }
        let time = (self.clock)();
        if let Some((mut state, basis)) = self.run_scope(w, RunRead::Dispatch(time)).await? {
            // The aggregate owns timed maintenance and supervised recovery.
            if !state.data.runs.iter().any(|r| r.status == "supervising")
                && !state.data.notes.iter().any(|n| {
                    matches!(n.status.as_str(), "active" | "proposed")
                        && state.note_due(&n.id, time)
                })
            {
                if state.data.paused {
                    return Ok(json!("paused"));
                }
                if let Some((id, due)) = state.due.first_key_value() {
                    let schedule = state.schedule(id)?.clone();
                    let due = *due;
                    let (action, _) = advance_schedule(&mut state, &schedule, due, time, false)?;
                    self.save_run(basis, &mut state, action, "scheduler", time)
                        .await?;
                    return Ok(json!(action));
                }
                return self.dispatch_offline(w, state, basis, time).await;
            }
        }
        let (mut c, v) = self.load(w).await?.ok_or("unknown workspace")?;
        let time = (self.clock)();
        if let Some(run) =
            c.data.runs.iter_mut().find(|r| {
                r.status == "supervising" && c.leases.get(&r.id).is_none_or(|t| *t <= time)
            })
        {
            let receipt = c.transmissions.get_mut(&run.id);
            let local = interrupt_supervised(run, receipt);
            if let Some(a) = c
                .attempts
                .iter_mut()
                .find(|a| a.run.0 == run.id && a.ended.is_none())
            {
                a.finish(time, Outcome::Interrupted)?;
            }
            let outcome = run.status.clone();
            self.save(
                w,
                v,
                &mut c,
                if local {
                    "restricted-interrupted"
                } else {
                    "uncertain"
                },
                "worker",
                time,
            )
            .await?;
            return Ok(json!(outcome));
        }
        if c.data.paused {
            return Ok(json!("paused"));
        }
        if c.archive_due_notes(time)? {
            self.save(w, v, &mut c, "memory-review-due", "worker", time)
                .await?;
            return Ok(json!("archived"));
        }
        if let Some((id, due)) = c.due.clone().into_iter().find(|(_, d)| *d <= time) {
            let s = c.schedule(&id)?.clone();
            let slot = if c.local_slots.contains_key(&id) {
                Some(c.take_slot(&id, time).await)
            } else {
                None
            };
            let (action, started) =
                advance_schedule(&mut c, &s, due, time, matches!(slot, Some(Err(_))))?;
            if let (Some(Ok(mut dispatch)), Some(started)) = (slot, started) {
                dispatch.id = started;
                return self.dispatch_draft(w, c, v, time, dispatch).await;
            }
            self.save(w, v, &mut c, action, "scheduler", time).await?;
            return Ok(json!(action));
        }
        self.dispatch_offline(w, c, RunVersion::full(v), time).await
    }

    async fn dispatch_offline(
        &self,
        w: &str,
        mut c: Company,
        basis: RunVersion,
        time: i64,
    ) -> Answer {
        let Some(i) = c.data.runs.iter().position(|r| {
            r.status == "queued"
                || matches!(r.status.as_str(), "running" | "retry_wait")
                    && c.leases.get(&r.id).is_none_or(|t| *t <= time)
        }) else {
            return Ok(json!("idle"));
        };
        let r = &c.data.runs[i];
        let args = Args::from([("agent".into(), r.agent.clone())]);
        let valid = c.context_valid(&r.id, time)
            && c.objective_current(&r.task, time)
            && c.verify_source(&args).is_ok()
            && c.agent(&r.agent).is_ok_and(|a| {
                a.runtime == r.runtime
                    && c.bindings.get(&r.id).is_none_or(|id| *id == a.skill)
                    && c.policy
                        .require(
                            &r.agent,
                            &r.task,
                            &a.skill,
                            &r.runtime,
                            c.scheduled.contains(&r.id),
                        )
                        .is_ok()
                    && c.revision(&a.skill)
                        .is_ok_and(|s| Some(&s.digest) == c.pins.get(&r.id))
            })
            && c.data
                .tasks
                .iter()
                .any(|t| t.id == r.task && t.owner == r.agent && t.status == "claimed");
        let basis = basis.for_worker(&c.data.runs[i].id);
        let r = &mut c.data.runs[i];
        for unfinished in c
            .attempts
            .iter_mut()
            .filter(|a| a.run.0 == r.id && a.ended.is_none())
        {
            unfinished.finish(time, Outcome::Interrupted)?;
        }
        if !valid || r.attempt >= 3 {
            r.status = "failed".into();
            r.text = "Plan invalidated or retry limit reached".into();
            self.save_run(basis, &mut c, "blocked", "worker", time)
                .await?;
            return Ok(json!("failed"));
        }
        r.attempt += 1;
        r.status = "running".into();
        let id = r.id.clone();
        let attempt = r.attempt;
        let runtime = r.runtime.clone();
        let input = r.input.clone();
        c.attempts.push(Attempt::start(
            r,
            time,
            c.pins.get(&id).cloned().unwrap_or_default(),
        ));
        c.leases.insert(id.clone(), time + 30);
        self.save_run(basis, &mut c, "running", "worker", time)
            .await?;
        let result = Offline.generate(&runtime, &input);
        let (mut c, basis) = if let Some(scoped) = self.run_scope(w, RunRead::Finish(&id)).await? {
            scoped
        } else {
            let (state, version) = self.load(w).await?.ok_or("missing workspace")?;
            (state, RunVersion::full(version))
        };
        let r = c
            .data
            .runs
            .iter_mut()
            .find(|x| x.id == id && x.status == "running" && x.attempt == attempt)
            .ok_or("stale attempt")?;
        if c.leases.get(&id).is_none_or(|t| *t <= (self.clock)()) {
            return Err("expired lease".into());
        }
        match result {
            Ok(text) if runtime == "manual" => {
                r.status = "manual".into();
                r.text = text
            }
            Ok(text) => draft(w, r, text, time),
            Err(e) if e == "timeout" && runtime == "demo-timeout" && attempt < 3 => {
                r.status = "retry_wait".into();
                r.text = e;
                c.leases.insert(id.clone(), time + 5 * (1 << attempt));
            }
            Err(e) => {
                r.status = "failed".into();
                r.text = e
            }
        }
        let status = r.status.clone();
        let outcome = match status.as_str() {
            "manual" => Outcome::Handoff,
            "succeeded" => Outcome::Succeeded,
            _ => Outcome::Failed,
        };
        c.attempts
            .iter_mut()
            .find(|a| a.run.0 == id && a.number == attempt)
            .ok_or("attempt missing")?
            .finish((self.clock)(), outcome)?;
        self.save_run(basis, &mut c, &status, "worker", time)
            .await?;
        Ok(json!({"id":id,"status":status}))
    }
    pub async fn worker(&self, w: &str) -> Answer {
        let id = uid();
        self.submit(CommandRequest::new(
            w.into(),
            DeskCommand::WorkerStart { id: id.clone() },
        ))
        .await
        .map_err(|e| e.message)?;
        while self
            .call(Request {
                workspace: w.into(),
                action: "worker-status".into(),
                args: Args::new(),
            })
            .await?["worker"]
            == id
        {
            let _ = self.tick(w).await;
            tokio::time::sleep(std::time::Duration::from_secs(2)).await;
        }
        Ok(json!("stopped"))
    }
}
