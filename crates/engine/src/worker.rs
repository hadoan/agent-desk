use super::*;
impl Desk {
    pub async fn tick_all(&self) {
        if let Ok(list) = self.spaces().await {
            for w in list {
                let _ = self.tick(&w).await;
            }
        }
        let _=sqlx::query("UPDATE audit SET delivered=1 WHERE correlation IN (SELECT correlation FROM audit WHERE delivered=0 LIMIT 100)").execute(&self.pool).await;
    }
    pub async fn tick(&self, w: &str) -> Answer {
        let (mut c, v) = self.load(w).await?.ok_or("unknown workspace")?;
        let time = (self.clock)();
        if c.data.paused {
            return Ok(json!("paused"));
        }
        if let Some((id, due)) = c.due.clone().into_iter().find(|(_, d)| *d <= time) {
            let s = c.schedule(&id)?.clone();
            c.due.remove(&id);
            if let Some(next) = planning::next(&s, time + 1)?.first() {
                c.due.insert(id.clone(), next.utc);
            }
            let mut action = "missed";
            if time - due < 300 {
                let task = if s.task.is_empty() {
                    format!("routine-{id}")
                } else {
                    s.task.clone()
                };
                if s.task.is_empty() && !c.data.tasks.iter().any(|t| t.id == task) {
                    c.data.tasks.push(Task {
                        id: task.clone(),
                        title: c.agent(&s.agent)?.goal.clone(),
                        owner: s.agent.clone(),
                        status: "claimed".into(),
                        ..Default::default()
                    })
                }
                let args = Args::from([
                    ("agent".into(), s.agent),
                    ("task".into(), task),
                    ("key".into(), format!("schedule:{id}:{}:{due}", s.revision)),
                ]);
                action = if c.verify_source(&args).is_ok()
                    && c.replay(&args)?.is_none()
                    && c.apply("start", &args, time, "scheduler").is_ok()
                {
                    "scheduled"
                } else {
                    "blocked"
                };
            }
            self.save(w, v, &mut c, action, "scheduler", time).await?;
            return Ok(json!(action));
        }
        let Some(i) = c.data.runs.iter().position(|r| {
            r.status == "queued"
                || r.status == "running" && c.leases.get(&r.id).is_none_or(|t| *t <= time)
        }) else {
            return Ok(json!("idle"));
        };
        let r = &c.data.runs[i];
        let args = Args::from([("agent".into(), r.agent.clone())]);
        let valid = c.verify_source(&args).is_ok()
            && c.agent(&r.agent).is_ok_and(|a| {
                a.runtime == r.runtime
                    && c.revision(&a.skill)
                        .is_ok_and(|s| Some(&s.digest) == c.pins.get(&r.id))
            })
            && c.data
                .tasks
                .iter()
                .any(|t| t.id == r.task && t.owner == r.agent && t.status == "claimed");
        let r = &mut c.data.runs[i];
        if !valid || r.attempt >= 3 {
            r.status = "failed".into();
            r.text = "Plan invalidated or retry limit reached".into();
            self.save(w, v, &mut c, "blocked", "worker", time).await?;
            return Ok(json!("failed"));
        }
        r.attempt += 1;
        r.status = "running".into();
        let id = r.id.clone();
        let attempt = r.attempt;
        let runtime = r.runtime.clone();
        let input = r.input.clone();
        c.leases.insert(id.clone(), time + 30);
        self.save(w, v, &mut c, "running", "worker", time).await?;
        let result = if runtime == "manual" {
            adapters::runtime::handoff(&input)
        } else {
            adapters::runtime::demo(&runtime, &input)
        };
        let (mut c, v) = self.load(w).await?.ok_or("missing workspace")?;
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
            Err(e) => {
                r.status = "failed".into();
                r.text = e
            }
        }
        let status = r.status.clone();
        self.save(w, v, &mut c, &status, "worker", time).await?;
        Ok(json!({"id":id,"status":status}))
    }
    pub async fn worker(&self, w: &str) -> Answer {
        let id = uid();
        self.call(Request {
            workspace: w.into(),
            action: "worker-start".into(),
            args: Args::from([("id".into(), id.clone())]),
        })
        .await?;
        while self
            .load(w)
            .await?
            .is_some_and(|(c, _)| c.worker.as_ref() == Some(&id))
        {
            let _ = self.tick(w).await;
            tokio::time::sleep(std::time::Duration::from_secs(2)).await;
        }
        Ok(json!("stopped"))
    }
}
