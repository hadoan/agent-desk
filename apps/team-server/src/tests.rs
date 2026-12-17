use super::*;
use contracts::Request;
use serde_json::{Value, json};
use std::net::SocketAddr;
use tokio::{
    io::{AsyncReadExt, AsyncWriteExt},
    net::TcpStream,
};
use uuid::Uuid;

mod leases;

pub(super) async fn call(desk: &Desk, action: &str, fields: &[(&str, &str)]) -> Value {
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
    async fn ok(&self, action: &str, args: Value) -> Value {
        let (status, response) = self.post(action, args).await;
        assert_eq!(status, 200, "unexpected status for {action}");
        response["result"].clone()
    }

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
async fn release_evidence_requires_distinct_human_grants_and_current_copy() {
    let root = std::env::temp_dir().join(format!("team release {}", Uuid::new_v4()));
    let desk = Desk::at(root, || 12345).await.unwrap();
    call(&desk, "init", &[("template", "existing")]).await;
    let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let addr = listener.local_addr().unwrap();
    let mut devices = vec![];
    let mut clients = vec![];
    for (actor, role) in [
        ("dev-1", "worker"),
        ("cto", "release"),
        ("cmo", "marketing"),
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
    let [dev, cto, cmo] = clients.as_slice() else {
        unreachable!()
    };
    let router = service::router(desk.clone(), devices).unwrap();
    let server = tokio::spawn(async move { axum::serve(listener, router).await.unwrap() });

    call(
        &desk,
        "post_create",
        &[
            ("title", "Local draft"),
            ("evidence", "Local only"),
            ("copy", "Private"),
            ("destination", "local"),
        ],
    )
    .await;
    let create = json!({"title":"Carrier release","copy":"Dispatch filter","destination":"Carrier newsletter","evidence":"Synthetic check 14 verified the new filter"});
    let id = dev.ok("post_create", create).await["id"].clone();
    let queue = cto.ok("post_list", json!({})).await;
    assert_eq!(queue.as_array().unwrap().len(), 1);
    assert_eq!(queue[0]["team"]["submitted_by"], "dev-1");
    let confirm = json!({"id":id,"revision":"1","live":"Production release 42 confirmed"});
    assert_eq!(cmo.post("post_confirm", confirm.clone()).await.0, 403);
    assert_eq!(dev.post("post_confirm", confirm.clone()).await.0, 403);
    let mut decide = json!({"id":id,"decision":"approve","fingerprint":"unknown"});
    assert_eq!(cmo.post("post_decide", decide.clone()).await.0, 409);
    let confirmed = cto.ok("post_confirm", confirm).await;
    decide["fingerprint"] = confirmed["fingerprint"].clone();
    assert_eq!(cmo.post("post_decide", decide.clone()).await.0, 409);
    let mut edit =
        json!({"id":id,"revision":"2","copy":"Filter by carrier.","destination":"Carrier news"});
    let draft = cmo.ok("post_edit", edit.clone()).await;
    decide["fingerprint"] = draft["fingerprint"].clone();
    assert_eq!(cto.post("post_decide", decide.clone()).await.0, 403);
    cmo.ok("post_decide", decide.clone()).await;
    edit["revision"] = json!("3");
    edit["destination"] = json!("Support article");
    let changed = cmo.ok("post_edit", edit).await;
    assert_eq!(cmo.post("post_decide", decide.clone()).await.0, 409);
    decide["fingerprint"] = changed["fingerprint"].clone();
    cmo.ok("post_decide", decide.clone()).await;
    let mut receipt = json!({"id":id,"fingerprint":decide["fingerprint"],"receipt":"Simulated receipt","qualified":"2"});
    call(&desk, "revoke", &[("id", "cto")]).await;
    assert_eq!(cmo.post("post_receipt", receipt.clone()).await.0, 409);
    assert_eq!(cto.post("post_list", json!({})).await.0, 403);
    call(&desk, "grant", &[("id", "cto"), ("role", "release")]).await;
    let queue = cto.ok("post_list", json!({})).await;
    let confirmed=cto.ok("post_confirm",json!({"id":id,"revision":queue[0]["revision"].to_string(),"live":"Verified release 42"})).await;
    let next=cmo.ok("post_edit",json!({"id":id,"revision":confirmed["revision"].to_string(),"copy":"Filter by carrier.","destination":"Support article"})).await;
    decide["fingerprint"] = next["fingerprint"].clone();
    cmo.ok("post_decide", decide.clone()).await;
    receipt["fingerprint"] = decide["fingerprint"].clone();
    cmo.ok("post_receipt", receipt.clone()).await;
    assert_eq!(cmo.post("post_receipt", receipt).await.0, 409);
    let state = call(&desk, "state", &[]).await;
    let post = &state["board"]["posts"][1];
    assert_eq!(post["status"], "delivered");
    assert_eq!(post["qualified"], 2);
    assert_eq!(post["team"]["confirmed_by"], "cto");
    assert_eq!(post["history"][0]["actor"], "cmo");
    assert_eq!(post["team"]["recorded_by"], "cmo");
    server.abort();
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
