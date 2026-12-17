#![cfg(windows)]
use serde_json::Value;
use std::{
    process::Command,
    thread::sleep,
    time::{Duration, Instant},
};
#[test]
fn live_broker_exclusive_and_restart() {
    let temp = std::env::temp_dir().join(format!("desk-broker-{}", engine::correlation()));
    let cmd = || {
        let mut cmd = Command::new(env!("CARGO_BIN_EXE_agentdesk"));
        cmd.env("AGENTDESK_DATA_DIR", &temp)
            .args(["--workspace", "one", "--json"]);
        cmd
    };
    let call = |args: &[&str]| {
        let out = cmd().args(args).output().unwrap();
        assert!(
            out.status.success(),
            "{args:?} {}",
            String::from_utf8_lossy(&out.stderr)
        );
        serde_json::from_slice::<Value>(&out.stdout).unwrap()
    };
    call(&["demo", "init"]);
    let direct = call(&["host"]);
    assert_eq!(direct["mode"], "standalone");
    assert_eq!(direct["compatible"], true);
    let mut host = cmd().args(["worker", "start"]).spawn().unwrap();
    let deadline = Instant::now() + Duration::from_secs(20);
    loop {
        if host.try_wait().unwrap().is_some() {
            panic!("worker exited early")
        }
        let status = call(&["worker", "status"]);
        if status["worker"].is_string() {
            assert_eq!(status["broker_pid"], host.id());
            assert_eq!(status["protocol"], 1);
            break;
        }
        if Instant::now() > deadline {
            let _ = host.kill();
            panic!("worker failed to register")
        }
        sleep(Duration::from_millis(100));
    }
    let hosted = call(&["host"]);
    assert_eq!(hosted["compatible"], true);
    assert_eq!(hosted["host"]["pid"], host.id());
    assert_eq!(hosted["host"]["contract"], direct["cli_contract"]);
    assert_eq!(
        call(&["objective", "list"]),
        call(&["action", "objectives"])
    );
    assert_eq!(
        call(&["usage-report", "--group", "model"]),
        call(&["action", "usage-report", "group=model"])
    );
    assert!(
        !cmd()
            .args(["worker", "start"])
            .output()
            .unwrap()
            .status
            .success()
    );
    assert!(
        !cmd()
            .args(["action", "worker-start", "id=forged"])
            .output()
            .unwrap()
            .status
            .success()
    );
    let missing = cmd()
        .args(["action", "next", "id=unknown"])
        .output()
        .unwrap();
    assert!(!missing.status.success() && missing.stdout.is_empty());
    let problem: contracts::Fault = serde_json::from_slice(&missing.stderr).unwrap();
    assert_eq!(problem.code, contracts::FaultCode::NotFound);
    let reply = call(&["--envelope", "action", "tasks"]);
    assert_eq!(reply["version"], 1);
    assert_eq!(reply["action"], "tasks");
    assert_eq!(reply["result"], call(&["action", "tasks"]));
    assert_ne!(reply["correlation"], problem.correlation);
    let inbox = call(&["--envelope", "inbox", "list"]);
    assert_eq!(inbox["action"], "inbox-list");
    assert!(inbox["result"]["messages"].is_array());
    let first = call(&["action", "state", "page_size=1"]);
    assert_eq!(first["page"]["workspace"], "one");
    let cursor = format!("cursor={}", first["page"]["next"].as_str().unwrap());
    let next = call(&["action", "state", "page_size=1", &cursor]);
    assert_eq!(next["page"]["index"], 1);
    let known = format!("known={}", first["page"]["token"].as_str().unwrap());
    let poll = call(&["action", "state", "page_size=1", &known]);
    assert_eq!(poll["page"]["unchanged"], true);
    let overview = call(&["action", "state", "view=overview"]);
    let revision = format!("known={}", overview["window"]["token"].as_str().unwrap());
    let found = call(&["action", "state", "view=search", "query=DeMo-1", &revision]);
    assert!(
        found["tasks"]
            .as_array()
            .unwrap()
            .iter()
            .any(|t| t["id"] == "DEMO-1")
    );
    assert_eq!(found["window"]["scope"], "search");
    let detail = call(&["action", "state", "view=task", "record=DEMO-1", &revision]);
    assert_eq!(detail["tasks"].as_array().unwrap().len(), 1);
    call(&["pause-all"]);
    let stale_search = cmd()
        .args(["action", "state", "view=work", &revision])
        .output()
        .unwrap();
    let fault: contracts::Fault = serde_json::from_slice(&stale_search.stderr).unwrap();
    assert_eq!(fault.code, contracts::FaultCode::RefreshRequired);
    let stale = cmd()
        .args(["action", "state", "page_size=1", &cursor])
        .output()
        .unwrap();
    assert!(!stale.status.success());
    let fault: contracts::Fault = serde_json::from_slice(&stale.stderr).unwrap();
    assert_eq!(fault.code, contracts::FaultCode::RefreshRequired);
    assert_eq!(call(&["action", "state"])["paused"], true);
    call(&["worker", "stop"]);
    let deadline = Instant::now() + Duration::from_secs(10);
    while host.try_wait().unwrap().is_none() {
        if Instant::now() > deadline {
            let _ = host.kill();
            panic!("worker ignored stop")
        }
        sleep(Duration::from_millis(100));
    }
    assert!(call(&["worker", "status"])["worker"].is_null());
    std::fs::remove_dir_all(temp).unwrap();
}
