//! Exercise the real protocol using ephemeral loopback listeners and
//! disposable credentials. No operating-system enrollment is needed.
use super::*;
use tokio::task::JoinHandle;

struct Scratch(PathBuf);

impl Scratch {
    fn new() -> Self {
        let path = std::env::temp_dir().join(format!("team-lease-{}", Uuid::new_v4()));
        std::fs::create_dir(&path).unwrap();
        Self(path)
    }

    async fn open(&self) -> Desk {
        Desk::at(self.0.clone(), || 1770000000).await.unwrap()
    }
}

impl Drop for Scratch {
    fn drop(&mut self) {
        if self.0.is_absolute() && self.0.parent() == Some(std::env::temp_dir().as_path()) {
            let _ = std::fs::remove_dir_all(&self.0);
        }
    }
}

fn device(workspace: &str, actor: &str) -> (Enrollment, String) {
    let secret = Uuid::new_v4().to_string();
    let entry = enroll(workspace, actor, &secret).unwrap();
    let credential = format!("{}.{secret}", entry.device);
    (entry, credential)
}

async fn launch<const N: usize>(
    desk: &Desk,
    devices: &[(Enrollment, String); N],
) -> (JoinHandle<()>, [Client; N]) {
    let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let addr = listener.local_addr().unwrap();
    let rows = devices.iter().map(|(entry, _)| entry.clone()).collect();
    let router = service::router(desk.clone(), rows).unwrap();
    let task = tokio::spawn(async move { axum::serve(listener, router).await.unwrap() });
    (
        task,
        std::array::from_fn(|i| Client {
            addr,
            credential: devices[i].1.clone(),
        }),
    )
}

async fn setup(desk: &Desk, workspace: &str) {
    for (action, fields) in [
        ("init", json!({"template":"existing"})),
        ("grant", json!({"id":"dev-1","role":"worker"})),
        ("grant", json!({"id":"dev-2","role":"worker"})),
        ("task", json!({"id":"T1","title":"Test ownership"})),
        ("task", json!({"id":"T2","title":"Different task"})),
        ("claim", json!({"task":"T1","agent":"dev-1"})),
        ("claim", json!({"task":"T2","agent":"dev-1"})),
    ] {
        desk.call(Request {
            workspace: workspace.into(),
            action: action.into(),
            args: serde_json::from_value(fields).unwrap(),
        })
        .await
        .unwrap();
    }
}

async fn acquire(client: &Client, task: &str) -> Value {
    let response = client.ok("lease", json!({"task":task})).await;
    assert_eq!(response["expires_in"], 90);
    assert!(response["lease"].is_string());
    json!({"task":task,"lease":response["lease"]})
}

#[tokio::test]
async fn device_task_workspace_and_single_consumption_are_independently_enforced() {
    let root = Scratch::new();
    let d = root.open().await;
    setup(&d, "team").await;
    setup(&d, "other").await;
    let devices = [
        device("team", "dev-1"),
        device("team", "dev-1"),
        device("other", "dev-1"),
    ];
    let (server, [first, second, other]) = launch(&d, &devices).await;
    let grant = acquire(&first, "T1").await;
    let foreign_grant = acquire(&other, "T1").await;
    assert_eq!(second.post("lease", json!({"task":"T1"})).await.0, 409);
    let wrong = json!({"task":"T2","lease":grant["lease"]});
    for operation in ["complete", "relinquish"] {
        assert_eq!(first.post(operation, wrong.clone()).await.0, 409);
        assert_eq!(other.post(operation, grant.clone()).await.0, 409);
        assert_eq!(second.post(operation, grant.clone()).await.0, 409);
    }
    // Foreign attempts cannot consume the enrolled client's token.
    assert_eq!(first.ok("relinquish", grant.clone()).await["revoked"], true);
    assert_eq!(first.post("complete", grant.clone()).await.0, 409);
    assert_eq!(first.post("relinquish", grant).await.0, 409);
    assert_eq!(second.ok("tasks", json!({})).await[0]["status"], "claimed");
    let fresh = acquire(&second, "T1").await;
    let (a, b) = tokio::join!(
        second.post("complete", fresh.clone()),
        second.post("complete", fresh)
    );
    assert!(matches!((a.0, b.0), (200, 409) | (409, 200)));
    let state = call(&d, "state", &[]).await;
    assert_eq!(state["tasks"][0]["status"], "done");
    assert_eq!(state["tasks"][1]["status"], "claimed");
    assert_eq!(
        state["events"]
            .as_array()
            .unwrap()
            .iter()
            .filter(|e| e["action"] == "complete" && e["actor"] == "dev-1")
            .count(),
        1
    );
    assert_eq!(other.ok("tasks", json!({})).await[0]["status"], "claimed");
    other.ok("complete", foreign_grant).await;
    server.abort();
    let _ = server.await;
}

#[tokio::test]
async fn changed_membership_and_reassignment_fence_old_leases_without_waiting_for_timeout() {
    let root = Scratch::new();
    let d = root.open().await;
    setup(&d, "team").await;
    let devices = [device("team", "dev-1"), device("team", "dev-2")];
    let (server, [old, new]) = launch(&d, &devices).await;
    let first = acquire(&old, "T1").await;
    let second = acquire(&old, "T2").await;
    call(&d, "revoke", &[("id", "dev-1")]).await;
    assert!(matches!(old.post("complete", first).await.0, 403 | 409));
    assert_eq!(old.post("lease", json!({"task":"T1"})).await.0, 403);
    // T2 still has a live token held by the revoked member. Reassigning
    // the task must allow a new grant immediately, even before a retry.
    call(
        &d,
        "handoff",
        &[
            ("task", "T2"),
            ("agent", "dev-2"),
            ("text", "Take over review"),
        ],
    )
    .await;
    let replacement = acquire(&new, "T2").await;
    assert!(matches!(old.post("relinquish", second).await.0, 403 | 409));
    new.ok("complete", replacement).await;
    let tasks = new.ok("tasks", json!({})).await;
    assert_eq!(tasks[0]["owner"], "dev-1");
    assert_eq!(tasks[0]["status"], "claimed");
    assert_eq!(tasks[1]["status"], "done");
    assert_eq!(tasks[1]["owner"], "dev-2");
    server.abort();
    let _ = server.await;
}

#[tokio::test]
async fn task_read_access_alone_does_not_authorize_device_work() {
    let root = Scratch::new();
    let d = root.open().await;
    setup(&d, "team").await;
    let (server, [reviewer]) = launch(&d, &[device("team", "dev-1")]).await;
    call(&d, "grant", &[("id", "dev-1"), ("role", "reviewer")]).await;
    let visible = reviewer.ok("tasks", json!({})).await;
    assert_eq!(visible[0]["owner"], "dev-1");
    assert_eq!(visible[0]["status"], "claimed");
    assert_eq!(reviewer.post("lease", json!({"task":"T1"})).await.0, 403);
    server.abort();
    let _ = server.await;
}

#[tokio::test]
async fn stale_relinquishment_is_not_a_successful_release() {
    let root = Scratch::new();
    let d = root.open().await;
    setup(&d, "team").await;
    let (server, [worker]) = launch(&d, &[device("team", "dev-1")]).await;
    let outdated = acquire(&worker, "T1").await;
    call(&d, "budget", &[("limit", "500")]).await;
    assert_eq!(worker.post("relinquish", outdated).await.0, 409);
    let fresh = acquire(&worker, "T1").await;
    worker.ok("complete", fresh).await;
    server.abort();
    let _ = server.await;
}

#[tokio::test]
async fn restart_preserves_claims_but_discards_tokens_and_personal_work_runs_offline() {
    let root = Scratch::new();
    let d = root.open().await;
    setup(&d, "team").await;
    let devices = [device("team", "dev-1")];
    let (server, [worker]) = launch(&d, &devices).await;
    let old = acquire(&worker, "T1").await;
    server.abort();
    let _ = server.await;
    drop(d);
    assert!(TcpStream::connect(worker.addr).await.is_err());

    let personal = Scratch::new();
    let local = personal.open().await;
    call(&local, "init", &[("template", "demo")]).await;
    call(
        &local,
        "start",
        &[("key", "local"), ("agent", "cpo"), ("task", "DEMO-1")],
    )
    .await;
    assert_eq!(local.tick("team").await.unwrap()["status"], "succeeded");
    assert_eq!(
        call(&local, "state", &[]).await["runs"][0]["decision"],
        "pending"
    );

    let reopened = root.open().await;
    let (server, [worker]) = launch(&reopened, &devices).await;
    assert_eq!(worker.post("complete", old).await.0, 409);
    let tasks = worker.ok("tasks", json!({})).await;
    assert_eq!(tasks[0]["owner"], "dev-1");
    assert_eq!(tasks[0]["status"], "claimed");
    let fresh = acquire(&worker, "T1").await;
    worker.ok("complete", fresh).await;
    let state = call(&reopened, "state", &[]).await;
    assert_eq!(state["tasks"][0]["status"], "done");
    assert_eq!(state["runs"], json!([]));
    server.abort();
    let _ = server.await;
}
