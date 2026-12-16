use crate::auth::{Enrollment, registry};
use axum::{
    Json, Router,
    extract::{DefaultBodyLimit, Path, State},
    http::{HeaderMap, StatusCode, header},
    routing::{get, post},
};
use contracts::Request;
use engine::Desk;
use serde::Deserialize;
use serde_json::{Value, json};
use std::{
    collections::BTreeMap,
    sync::Arc,
    time::{Duration, Instant, SystemTime},
};
use tokio::sync::{Mutex, Semaphore};
use uuid::Uuid;

const TTL: Duration = Duration::from_secs(90);
type Failure = (StatusCode, Json<Value>);

fn fail(code: StatusCode, message: &str) -> Failure {
    (
        code,
        Json(json!({"version":1,"code":message,"correlation":Uuid::new_v4().to_string()})),
    )
}

#[derive(Default, Deserialize)]
#[serde(deny_unknown_fields, default)]
struct Input {
    task: String,
    id: String,
    decision: String,
    fingerprint: String,
    lease: String,
    title: String,
    copy: String,
    destination: String,
    evidence: String,
    live: String,
    revision: String,
    receipt: String,
    qualified: String,
    prepared_minutes: String,
    review_minutes: String,
    corrections: String,
}

struct Lease {
    device: String,
    task: String,
    workspace: String,
    actor: String,
    version: String,
    issued: Instant,
    wall: SystemTime,
}

impl Lease {
    fn valid(&self) -> bool {
        self.issued.elapsed() < TTL && self.wall.elapsed().is_ok_and(|d| d < TTL)
    }
}

struct Service {
    desk: Desk,
    devices: BTreeMap<String, Enrollment>,
    leases: Mutex<BTreeMap<String, Lease>>,
    checks: Arc<Semaphore>,
}

impl Service {
    async fn authenticate(&self, headers: &HeaderMap) -> Result<Enrollment, Failure> {
        let denied = || fail(StatusCode::UNAUTHORIZED, "invalid_credential");
        let (id, secret) = headers
            .get(header::AUTHORIZATION)
            .and_then(|v| v.to_str().ok())
            .and_then(|s| s.strip_prefix("Bearer "))
            .and_then(|s| s.split_once('.'))
            .ok_or_else(denied)?;
        let device = self.devices.get(id).cloned().ok_or_else(denied)?;
        let permit = self
            .checks
            .clone()
            .try_acquire_owned()
            .map_err(|_| fail(StatusCode::TOO_MANY_REQUESTS, "busy"))?;
        let secret = secret.to_owned();
        tokio::task::spawn_blocking(move || {
            let _guard = permit;
            device.verify(&secret).then_some(device)
        })
        .await
        .ok()
        .flatten()
        .ok_or_else(denied)
    }

    async fn query(
        &self,
        d: &Enrollment,
        action: &str,
        fields: &[(&str, &str)],
    ) -> Result<Value, Failure> {
        let q = Request {
            action: action.into(),
            workspace: d.workspace.clone(),
            args: fields
                .iter()
                .map(|(k, v)| (k.to_string(), v.to_string()))
                .collect(),
        };
        self.desk
            .as_member(q, &d.actor)
            .await
            .map_err(|e| match e.as_str() {
                "membership revoked" | "permission denied" | "inactive or unknown member" => {
                    fail(StatusCode::FORBIDDEN, "denied")
                }
                _ => fail(StatusCode::CONFLICT, "refresh_required"),
            })
    }

    async fn lease(&self, d: &Enrollment, task: &str) -> Result<Value, Failure> {
        let current = self.query(d, "tasks", &[("version", "true")]).await?;
        let conflict = || fail(StatusCode::CONFLICT, "claim_required");
        if !current["tasks"].as_array().is_some_and(|rows| {
            rows.iter()
                .any(|t| t["id"] == task && t["status"] == "claimed" && t["owner"] == d.actor)
        }) {
            return Err(conflict());
        }
        let version = current["version"]
            .as_str()
            .ok_or_else(conflict)?
            .to_string();
        let mut leases = self.leases.lock().await;
        leases.retain(|_, l| l.valid());
        if leases.len() >= 1024
            || leases
                .values()
                .any(|l| l.workspace == d.workspace && l.task == task)
        {
            return Err(fail(StatusCode::CONFLICT, "lease_busy"));
        }
        let token = Uuid::new_v4().to_string();
        leases.insert(
            token.clone(),
            Lease {
                device: d.device.clone(),
                task: task.into(),
                workspace: d.workspace.clone(),
                actor: d.actor.clone(),
                version,
                issued: Instant::now(),
                wall: SystemTime::now(),
            },
        );
        Ok(json!({"lease":token,"expires_in":TTL.as_secs()}))
    }

    async fn consume(&self, d: &Enrollment, input: Input, finish: bool) -> Result<Value, Failure> {
        let stale = || fail(StatusCode::CONFLICT, "stale_lease");
        let version = {
            let mut leases = self.leases.lock().await;
            let l = leases.get(&input.lease).ok_or_else(stale)?;
            if !l.valid()
                || l.actor != d.actor
                || l.workspace != d.workspace
                || l.device != d.device
                || l.task != input.task
            {
                return Err(stale());
            }
            leases.remove(&input.lease).ok_or_else(stale)?.version
        };
        if !finish {
            return Ok(json!({"revoked":true}));
        }
        // One shot even if the state save loses a race or the client disconnects.
        // On uncertainty re-read tasks before requesting another lease.
        self.query(
            d,
            "complete",
            &[
                ("task", &input.task),
                ("agent", &d.actor),
                ("version", &version),
            ],
        )
        .await
    }
}

async fn dispatch(
    State(service): State<Arc<Service>>,
    Path(action): Path<String>,
    headers: HeaderMap,
    Json(input): Json<Input>,
) -> Result<([(header::HeaderName, &'static str); 1], Json<Value>), Failure> {
    if headers.contains_key(header::ORIGIN) {
        return Err(fail(StatusCode::FORBIDDEN, "browser_disabled"));
    }
    let d = service.authenticate(&headers).await?;
    let result = match action.as_str() {
        "tasks" | "post_list" => service.query(&d, &action, &[]).await?,
        "post_create" => {
            service
                .query(
                    &d,
                    &action,
                    &[
                        ("title", &input.title),
                        ("evidence", &input.evidence),
                        ("copy", &input.copy),
                        ("destination", &input.destination),
                    ],
                )
                .await?
        }
        "post_confirm" => {
            service
                .query(
                    &d,
                    &action,
                    &[
                        ("id", &input.id),
                        ("revision", &input.revision),
                        ("live", &input.live),
                    ],
                )
                .await?
        }
        "post_edit" => {
            service
                .query(
                    &d,
                    &action,
                    &[
                        ("id", &input.id),
                        ("revision", &input.revision),
                        ("copy", &input.copy),
                        ("destination", &input.destination),
                    ],
                )
                .await?
        }
        "decide" | "post_decide" => {
            service
                .query(
                    &d,
                    &action,
                    &[
                        ("id", &input.id),
                        ("decision", &input.decision),
                        ("fingerprint", &input.fingerprint),
                    ],
                )
                .await?
        }
        "post_receipt" => {
            service
                .query(
                    &d,
                    &action,
                    &[
                        ("id", &input.id),
                        ("receipt", &input.receipt),
                        ("fingerprint", &input.fingerprint),
                        ("qualified", &input.qualified),
                        ("prepared_minutes", &input.prepared_minutes),
                        ("review_minutes", &input.review_minutes),
                        ("corrections", &input.corrections),
                    ],
                )
                .await?
        }
        "reviews" => {
            let mut rows = service.query(&d, &action, &[]).await?;
            if let Some(reviews) = rows.as_array_mut() {
                for review in reviews {
                    if let Some(fields) = review.as_object_mut() {
                        fields.retain(|k, _| {
                            matches!(
                                k.as_str(),
                                "id" | "agent"
                                    | "task"
                                    | "text"
                                    | "destination"
                                    | "fingerprint"
                                    | "expires"
                                    | "runtime"
                            )
                        });
                    }
                }
            }
            rows
        }
        "claim" => {
            service
                .query(&d, "claim", &[("agent", &d.actor), ("task", &input.task)])
                .await?
        }
        "lease" => service.lease(&d, &input.task).await?,
        "complete" | "relinquish" => service.consume(&d, input, action == "complete").await?,
        _ => return Err(fail(StatusCode::NOT_FOUND, "unknown_action")),
    };
    Ok((
        [(header::CACHE_CONTROL, "no-store")],
        Json(json!({"version":1,"result":result})),
    ))
}

async fn health() -> Json<Value> {
    Json(json!({
        "version": 1,
        "transport": "loopback",
        "capabilities": [
            "tasks", "reviews", "claim", "decide", "lease", "complete", "relinquish",
            "post_create", "post_list", "post_confirm", "post_edit", "post_decide", "post_receipt"
        ]
    }))
}

pub fn router(desk: Desk, rows: Vec<Enrollment>) -> Result<Router, String> {
    let service = Arc::new(Service {
        desk,
        devices: registry(rows)?,
        leases: Mutex::default(),
        checks: Arc::new(Semaphore::new(4)),
    });
    Ok(Router::new()
        .route("/v1/health", get(health))
        .route("/v1/{action}", post(dispatch))
        .layer(DefaultBodyLimit::max(8192))
        .with_state(service))
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn expired_device_cannot_report() {
        let mut l = Lease {
            device: String::new(),
            task: String::new(),
            workspace: String::new(),
            actor: String::new(),
            version: String::new(),
            issued: Instant::now(),
            wall: SystemTime::now() - TTL,
        };
        assert!(!l.valid());
        l.wall = SystemTime::now() + TTL;
        assert!(!l.valid());
    }
}
