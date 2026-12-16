mod domain;
mod knowledge;
mod store;
mod worker;
use contracts::*;
use domain::*;
use serde_json::{Value, json};
use sqlx::SqlitePool;
use std::collections::BTreeMap;
use std::path::PathBuf;
pub type Answer<T = Value> = Result<T, String>;
pub type Args = BTreeMap<String, String>;
#[derive(Clone)]
pub struct Desk {
    pool: SqlitePool,
    root: PathBuf,
    clock: fn() -> i64,
}
fn err(e: impl std::fmt::Display) -> String {
    tracing::warn!(
        error_type = std::any::type_name_of_val(&e),
        "storage or decoding failure"
    );
    "storage or format error".into()
}
fn now() -> i64 {
    chrono::Utc::now().timestamp()
}
fn uid() -> String {
    uuid::Uuid::new_v4().to_string()
}
pub fn slug(s: &str) -> bool {
    !s.is_empty()
        && s.len() <= 48
        && s.bytes()
            .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'-')
}
impl Desk {
    pub async fn open() -> Answer<Self> {
        let root = std::env::var_os("AGENTDESK_DATA_DIR")
            .map(PathBuf::from)
            .or_else(|| directories::BaseDirs::new().map(|b| b.data_local_dir().join("AgentDesk")))
            .ok_or("no data directory")?;
        Self::at(root, now).await
    }
    pub async fn call(&self, q: Request) -> Answer {
        self.as_member(q, "owner").await
    }
    pub async fn as_member(&self, q: Request, actor: &str) -> Answer {
        let Request {
            workspace: w,
            action: a,
            mut args,
        } = q;
        if args.len() > 40
            || args.iter().map(|(k, v)| k.len() + v.len()).sum::<usize>() > 131072
            || a.len() > 48
        {
            return Err("request too large".into());
        }
        if actor == "owner" {
            match a.as_str() {
                "doctor" => {
                    return Ok(
                        json!({"version":env!("CARGO_PKG_VERSION"),"root":self.root,"schema":1,"health":self.integrity().await?,"warning":"Optional providers disabled. Select Manual or Demo."}),
                    );
                }
                "workspaces" => return Ok(json!(self.spaces().await?)),
                "catalog" => return Ok(adapters::runtime::catalog()),
                "template-preview" => return Ok(json!(planning::template(required(&args,"template")?)?)),
                _ => {}
            }
        }
        if !slug(&w) {
            return Err("select a valid workspace".into());
        }
        let mut record = self.load(&w).await?;
        let (mut state, v) = match (record.take(), a.as_str()) {
            (None, "init") if actor == "owner" => (Company::create(&w, &args)?, 0),
            (Some(_), "init") => return Err("already exists".into()),
            (Some(x), _) => x,
            _ => return Err("workspace not found".into()),
        };
        let time = (self.clock)();
        if actor != "owner" {
            state.authorize(actor, &a, &args)?;
            if a == "complete" && get(&args, "version") != v.to_string() {
                return Err("stale version".into());
            }
            if a == "tasks" && get(&args, "version") == "true" {
                return Ok(json!({"tasks":state.data.tasks,"version":v.to_string()}));
            }
        }
        match a.as_str() {
            "inspect" => {
                let path=PathBuf::from(required(&args,"path")?);
                return tokio::task::spawn_blocking(move|| adapters::git::inspect(&path)).await.map_err(err)?;
            }
            "backup" => return self.backup(&w, &state).await,
            "restore" => {
                if get(&args, "confirm") != w {
                    return Err("confirm workspace slug".into());
                }
                let restored = self.restore(&w, required(&args, "id")?).await?;
                self.backup(&w, &state).await?;
                state = restored;
                state.freeze();
            }
            "state" => return state.view(),
            "tasks" => return Ok(json!(state.data.tasks)),
            "reviews" => {
                return Ok(json!(
                    state
                        .data
                        .runs
                        .iter()
                        .filter(|x| x.decision == "pending")
                        .collect::<Vec<_>>()
                ));
            }
            "brief" => return Ok(state.brief()),
            "export-template" => {
                return Ok(json!(planning::export_template(
                    &state.data.agents,
                    &state.data.schedules
                )?));
            }
            "next" => {
                return Ok(json!(planning::next(
                    state.schedule(required(&args, "id")?)?,
                    time
                )?));
            }
            "schedule-preview" => {
                let mut slots = vec![];
                for s in &state.data.schedules {
                    for t in planning::preview(s, required(&args, "date")?)? {
                        slots.push(json!({"agent":s.agent,"utc":t.utc,"local":t.local,"brief":t.brief,"enabled":s.enabled}))
                    }
                }
                slots.sort_by_key(|x| x["utc"].as_i64());
                return Ok(json!(slots));
            }
            "skill" => {
                let skill = knowledge::read(&args)?;
                state.add_skill(skill)?;
            }
            "preview" | "start" => {
                if a == "start"
                    && let Some(r) = state.replay(&args)?
                {
                    return Ok(r);
                }
                state.verify_source(&args)?;
            }
            "claim" if actor != "owner" => {
                args.insert("agent".into(), actor.into());
            }
            _ => {}
        }
        let result = state.apply(&a, &args, time, actor)?;
        if a != "preview" {
            self.save(&w, v, &mut state, &a, actor, time).await?;
        }
        Ok(result)
    }
}
pub fn correlation() -> String {
    uid()
}
