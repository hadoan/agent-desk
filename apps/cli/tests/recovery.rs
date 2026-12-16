use serde_json::Value;
use std::{
    process::Command,
    thread::sleep,
    time::{Duration, Instant},
};

#[test]
fn kill_worker_after_handoff_and_reopen() {
    let tmp = std::env::temp_dir().join(format!(
        "Desk test {}-{}",
        std::process::id(),
        engine::correlation()
    ));
    let command = || {
        let mut cmd = Command::new(env!("CARGO_BIN_EXE_agentdesk"));
        cmd.env("AGENTDESK_DATA_DIR", &tmp)
            .args(["--workspace", "demo", "--json"]);
        cmd
    };
    let call = |args: &[&str]| {
        let r = command().args(args).output().unwrap();
        assert!(
            r.status.success(),
            "{:?} {}",
            args,
            String::from_utf8_lossy(&r.stderr)
        );
        serde_json::from_slice::<Value>(&r.stdout).unwrap()
    };
    call(&["demo", "init"]);
    call(&[
        "action",
        "agent",
        "id=cpo",
        "kind=agent",
        "role=CPO",
        "name=Product",
        "status=active",
        "runtime=manual",
        "manager=co-ceo",
        "skill=brief",
    ]);
    let start = [
        "run",
        "start",
        "--agent",
        "cpo",
        "--task",
        "DEMO-1",
        "--runtime",
        "manual",
        "--key",
        "once",
    ];
    let id = call(&start)["id"].as_str().unwrap().to_string();
    let mut child = command().args(["worker", "start"]).spawn().unwrap();
    let deadline = Instant::now() + Duration::from_secs(30);
    let mut ready = false;
    while Instant::now() < deadline {
        sleep(Duration::from_millis(150));
        if call(&["action", "state"])["runs"][0]["status"] == "manual" {
            ready = true;
            break;
        }
    }
    child.kill().unwrap();
    child.wait().unwrap();
    assert!(ready);
    assert_eq!(call(&start)["id"], id);
    assert_eq!(call(&["worker", "once"]), "idle");
    call(&[
        "action",
        "result",
        &format!("id={id}"),
        "text=Reviewed offline",
    ]);
    let state = call(&["action", "state"]);
    assert_eq!(state["runs"].as_array().unwrap().len(), 1);
    assert_eq!(state["runs"][0]["attempt"], 1);
    assert_eq!(state["runs"][0]["decision"], "pending");
    std::fs::remove_dir_all(tmp).unwrap();
}
