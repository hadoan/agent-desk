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
    call(&["pause-all"]);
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
