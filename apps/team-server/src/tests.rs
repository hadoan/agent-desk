use super::*;
use contracts::Request;
use serde_json::{Value, json};
use std::net::SocketAddr;
use tokio::{
    io::{AsyncReadExt, AsyncWriteExt},
    net::TcpStream,
};
use uuid::Uuid;

async fn call(desk: &Desk, action: &str, fields: &[(&str, &str)]) -> Value {
    desk.call(Request {
        action: action.into(),
        workspace: "team".into(),
        args: fields
            .iter()
            .map(|(k, v)| (k.to_string(), v.to_string()))
            .collect(),
    })
    .await
    .unwrap()
}

struct Client {
    addr: SocketAddr,
    credential: String,
}

impl Client {
    async fn post(&self, action: &str, args: Value) -> (u16, Value) {
        let mut socket = TcpStream::connect(self.addr).await.unwrap();
        let body = args.to_string();
        let req = format!(
            "POST /v1/{action} HTTP/1.1\r\nHost: {}\r\nConnection: close\r\nContent-Type: application/json\r\nAuthorization: Bearer {}\r\nContent-Length: {}\r\n\r\n{body}",
            self.addr,
            self.credential,
            body.len()
        );
        socket.write_all(req.as_bytes()).await.unwrap();
        let mut response = String::new();
        socket.read_to_string(&mut response).await.unwrap();
        let (header, body) = response.split_once("\r\n\r\n").unwrap();
        let status = header.split_whitespace().nth(1).unwrap().parse().unwrap();
        (status, serde_json::from_str(body).unwrap_or_default())
    }
}

#[tokio::test]
async fn loopback_authority_claim_revoke_review_and_replay() {
    let root = std::env::temp_dir().join(format!("team 日本語 {}", Uuid::new_v4()));
    let desk = Desk::at(root, || 12345).await.unwrap();
    call(&desk, "init", &[("template", "existing")]).await;
    call(&desk, "task", &[("id", "T1"), ("title", "Issue")]).await;
    call(&desk, "task", &[("id", "T2"), ("title", "Draft")]).await;
    call(&desk, "claim", &[("task", "T2"), ("agent", "marketing")]).await;
    call(
        &desk,
        "start",
        &[("task", "T2"), ("agent", "marketing"), ("key", "review")],
    )
    .await;
    desk.tick("team").await.unwrap();

    let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let addr = listener.local_addr().unwrap();
    let mut clients = vec![];
    let mut devices = vec![];
    for (actor, role) in [
        ("dev-1", "worker"),
        ("dev-2", "worker"),
        ("cmo", "reviewer"),
    ] {
        call(&desk, "grant", &[("id", actor), ("role", role)]).await;
        let secret = Uuid::new_v4().to_string();
        let device = enroll("team", actor, &secret).unwrap();
        clients.push(Client {
            addr,
            credential: format!("{}.{secret}", device.device),
        });
        devices.push(device);
    }
    let router = service::router(desk.clone(), devices).unwrap();
    let task = tokio::spawn(async move { axum::serve(listener, router).await.unwrap() });
    let invalid = Client {
        addr,
        credential: "none".into(),
    };
    assert_eq!(invalid.post("tasks", json!({})).await.0, 401);
    assert_eq!(
        clients[0]
            .post("claim", json!({"task":"T1","actor":"owner"}))
            .await
            .0,
        422
    );
    let (a, b) = tokio::join!(
        clients[0].post("claim", json!({"task":"T1"})),
        clients[1].post("claim", json!({"task":"T1"}))
    );
    assert!(matches!((a.0, b.0), (200, 409) | (409, 200)));
    let winner = usize::from(a.0 != 200);
    let worker = &clients[winner];
    let actor = ["dev-1", "dev-2"][winner];
    let reviewer = &clients[2];
    let review = reviewer.post("reviews", json!({})).await.1["result"][0].clone();
    assert!(review["id"].is_string());
    assert!(review.get("input").is_none());
    let mut decision = json!({"id":review["id"],"decision":"approved","fingerprint":"stale"});
    assert_eq!(reviewer.post("decide", decision.clone()).await.0, 409);
    decision["fingerprint"] = review["fingerprint"].clone();
    assert_eq!(worker.post("decide", decision.clone()).await.0, 403);
    assert_eq!(reviewer.post("decide", decision.clone()).await.0, 200);
    assert_eq!(reviewer.post("decide", decision).await.0, 409);
    let lease = worker.post("lease", json!({"task":"T1"})).await.1["result"]["lease"].clone();
    let body = json!({"task":"T1","lease":lease});
    assert_eq!(
        clients[1 - winner].post("complete", body.clone()).await.0,
        409
    );
    call(&desk, "revoke", &[("id", actor)]).await;
    assert_eq!(worker.post("tasks", json!({})).await.0, 403);
    call(&desk, "grant", &[("id", actor), ("role", "worker")]).await;
    assert_eq!(worker.post("complete", body).await.0, 409);
    let lease = worker.post("lease", json!({"task":"T1"})).await.1["result"]["lease"].clone();
    let body = json!({"task":"T1","lease":lease});
    assert_eq!(worker.post("complete", body.clone()).await.0, 200);
    assert_eq!(worker.post("complete", body).await.0, 409);
    task.abort();
    let _ = task.await;
    assert!(TcpStream::connect(addr).await.is_err());
    let state = call(&desk, "state", &[]).await;
    assert_eq!(state["tasks"][0]["status"], "done");
    assert_eq!(state["tasks"][0]["owner"], actor);
    assert!(
        state["events"]
            .as_array()
            .unwrap()
            .iter()
            .any(|e| e["action"] == "decide" && e["actor"] == "cmo")
    );
}
