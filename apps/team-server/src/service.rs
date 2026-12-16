use crate::auth::{Enrollment, registry};
use axum::{
    Json, Router,
    extract::{DefaultBodyLimit, Path, State},
    http::{HeaderMap, StatusCode, header},
    routing::{get, post},
};
use contracts::{
    CommandRequest, DeskCommand, Fault, FaultCode,
    team::{HttpFields, MAX_BODY, TeamOperation},
};
use engine::Desk;
use serde_json::{Value, json};
use std::{
    collections::BTreeMap,
    sync::Arc,
    time::{Duration, Instant, SystemTime},
};
use tokio::sync::{Mutex, Semaphore};
use uuid::Uuid;

const TTL: Duration = Duration::from_secs(90);
type Failure = (StatusCode, Json<Fault>);

fn fail(status: StatusCode, code: FaultCode) -> Failure {
    (status, Json(Fault::new(code)))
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
        let denied = || fail(StatusCode::UNAUTHORIZED, FaultCode::InvalidCredential);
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
            .map_err(|_| fail(StatusCode::TOO_MANY_REQUESTS, FaultCode::Busy))?;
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

    async fn query(&self, d: &Enrollment, command: DeskCommand) -> Result<Value, Failure> {
        let q = CommandRequest::new(d.workspace.clone(), command);
        self.desk
            .submit_member(q, &d.actor)
            .await
            .map_err(|e| match e.as_str() {
                "membership revoked" | "permission denied" | "inactive or unknown member" => {
                    fail(StatusCode::FORBIDDEN, FaultCode::Denied)
                }
                _ => fail(StatusCode::CONFLICT, FaultCode::RefreshRequired),
            })
    }

    async fn lease(&self, d: &Enrollment, task: &str) -> Result<Value, Failure> {
        let current = self
            .query(
                d,
                DeskCommand::Tasks {
                    version: Some("true".into()),
                },
            )
            .await?;
        let conflict = || fail(StatusCode::CONFLICT, FaultCode::ClaimRequired);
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
            return Err(fail(StatusCode::CONFLICT, FaultCode::LeaseBusy));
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

    async fn consume(
        &self,
        d: &Enrollment,
        task: String,
        lease: String,
        finish: bool,
    ) -> Result<Value, Failure> {
        let stale = || fail(StatusCode::CONFLICT, FaultCode::StaleLease);
        let version = {
            let mut leases = self.leases.lock().await;
            let l = leases.get(&lease).ok_or_else(stale)?;
            if !l.valid()
                || l.actor != d.actor
                || l.workspace != d.workspace
                || l.device != d.device
                || l.task != task
            {
                return Err(stale());
            }
            leases.remove(&lease).ok_or_else(stale)?.version
        };
        if !finish {
            return Ok(json!({"revoked":true}));
        }
        // One shot even if the state save loses a race or the client disconnects.
        // On uncertainty re-read tasks before requesting another lease.
        self.query(
            d,
            DeskCommand::Complete {
                task,
                agent: d.actor.clone(),
                version: Some(version),
            },
        )
        .await
    }
}

async fn dispatch(
    State(service): State<Arc<Service>>,
    Path(action): Path<String>,
    headers: HeaderMap,
    payload: Result<Json<HttpFields>, axum::extract::rejection::JsonRejection>,
) -> Result<([(header::HeaderName, &'static str); 1], Json<Value>), Failure> {
    if headers.contains_key(header::ORIGIN) {
        return Err(fail(StatusCode::FORBIDDEN, FaultCode::BrowserDisabled));
    }
    let Json(fields) = payload.map_err(|e| fail(e.status(), FaultCode::InvalidBody))?;
    let input = fields.operation(&action).map_err(|why| {
        if why == "Unsupported team operation" {
            fail(StatusCode::NOT_FOUND, FaultCode::UnknownAction)
        } else {
            fail(StatusCode::UNPROCESSABLE_ENTITY, FaultCode::InvalidFields)
        }
    })?;
    let d = service.authenticate(&headers).await?;
    let result = match input {
        TeamOperation::Health {} => {
            return Err(fail(StatusCode::METHOD_NOT_ALLOWED, FaultCode::UseGet));
        }
        TeamOperation::Tasks {} => {
            service
                .query(&d, DeskCommand::Tasks { version: None })
                .await?
        }
        TeamOperation::PostList {} => service.query(&d, DeskCommand::PostList {}).await?,
        TeamOperation::PostCreate {
            title,
            copy,
            destination,
            evidence,
        } => {
            service
                .query(
                    &d,
                    DeskCommand::PostCreate {
                        title,
                        copy,
                        destination,
                        evidence,
                    },
                )
                .await?
        }
        TeamOperation::PostConfirm { id, revision, live } => {
            service
                .query(
                    &d,
                    DeskCommand::PostConfirm {
                        id,
                        live,
                        revision: Some(revision),
                    },
                )
                .await?
        }
        TeamOperation::PostEdit {
            id,
            revision,
            copy,
            destination,
        } => {
            service
                .query(
                    &d,
                    DeskCommand::PostEdit {
                        id,
                        copy,
                        destination,
                        revision: Some(revision),
                        fingerprint: None,
                    },
                )
                .await?
        }
        TeamOperation::PostDecide {
            id,
            decision,
            fingerprint,
        } => {
            service
                .query(
                    &d,
                    DeskCommand::PostDecide {
                        id,
                        decision,
                        fingerprint,
                        revision: None,
                    },
                )
                .await?
        }
        TeamOperation::PostReceipt {
            id,
            fingerprint,
            receipt,
            qualified,
            prepared_minutes,
            review_minutes,
            corrections,
        } => {
            service
                .query(
                    &d,
                    DeskCommand::PostReceipt {
                        id,
                        fingerprint,
                        receipt,
                        qualified,
                        prepared_minutes,
                        review_minutes,
                        corrections,
                        revision: None,
                    },
                )
                .await?
        }
        TeamOperation::Decide {
            id,
            decision,
            fingerprint,
        } => {
            service
                .query(
                    &d,
                    DeskCommand::Decide {
                        id,
                        decision,
                        fingerprint,
                    },
                )
                .await?
        }
        TeamOperation::Reviews {} => {
            let mut rows = service.query(&d, DeskCommand::Reviews {}).await?;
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
        TeamOperation::Claim { task } => {
            service
                .query(
                    &d,
                    DeskCommand::Claim {
                        task,
                        agent: d.actor.clone(),
                    },
                )
                .await?
        }
        TeamOperation::Lease { task } => service.lease(&d, &task).await?,
        TeamOperation::Complete { task, lease } => service.consume(&d, task, lease, true).await?,
        TeamOperation::Relinquish { task, lease } => {
            service.consume(&d, task, lease, false).await?
        }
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
        .layer(DefaultBodyLimit::max(MAX_BODY))
        .with_state(service))
}

#[cfg(test)]
mod tests {
    use super::*;
    #[tokio::test]
    async fn malformed_envelopes_never_reach_member_dispatch() {
        let token = Uuid::new_v4().to_string();
        let enrollment = crate::auth::enroll("trial", "worker", &token).unwrap();
        let credential = format!("{}.{token}", enrollment.device);
        let root = std::env::temp_dir().join(Uuid::new_v4().to_string());
        std::fs::create_dir(&root).unwrap();
        let desk = Desk::at(root.clone(), || 1).await.unwrap();
        let app = router(desk, vec![enrollment]).unwrap();
        let tcp = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let addr = tcp.local_addr().unwrap();
        let server = tokio::spawn(async move { axum::serve(tcp, app).await.unwrap() });
        let client = reqwest::Client::builder()
            .no_proxy()
            .redirect(reqwest::redirect::Policy::none())
            .timeout(Duration::from_secs(5))
            .build()
            .unwrap();
        for (operation, raw) in [
            ("claim", r#"{"task":"example","task":"other"}"#),
            ("tasks", r#"{"version":"true"}"#),
            ("complete", r#"{"task":"example","agent":"worker"}"#),
            ("post_confirm", r#"{"id":"post-1","live":"ok"}"#),
            ("reviews", r#"{"decision":"approve"}"#),
            (
                "post_receipt",
                r#"{"id":"p","receipt":"x","fingerprint":"f","qualified":null}"#,
            ),
        ] {
            let reply = client
                .post(format!("http://{addr}/v1/{operation}"))
                .bearer_auth(&credential)
                .header(header::CONTENT_TYPE, "application/json")
                .body(raw)
                .send()
                .await
                .unwrap();
            assert_eq!(reply.status(), StatusCode::UNPROCESSABLE_ENTITY);
            assert_eq!(reply.json::<Value>().await.unwrap()["version"], 1);
        }
        server.abort();
        let _ = server.await;
        drop(client);
        let _ = std::fs::remove_dir_all(root);
    }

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
