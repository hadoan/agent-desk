use adapters::{harness::Tool, tools};
use serde_json::json;
use std::{
    fs,
    path::Path,
    time::{SystemTime, UNIX_EPOCH},
};

#[test]
fn observation_has_a_stable_receipt_and_fails_closed() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path();
    let policy = path.join("policy.json");
    let file = path.join("measure.json");
    let marker = path.join("enabled");
    let stop = path.join("paused");
    fs::write(&marker, b"allowed").unwrap();
    let now = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap()
        .as_secs();
    let update = |source: &str, at: u64, n: i64| {
        fs::write(
            &file,
            json!({"source":source,"as_of":at,"metrics":{"example":n}}).to_string(),
        )
        .unwrap();
    };
    let exe = Path::new(env!("CARGO_BIN_EXE_agentdesk-observe"));
    let make = |expires: u64| {
        fs::write(&policy,json!({
            "expires":expires,"stop":[stop],"receipts":path,
            "pins":{(marker.to_str().unwrap()):tools::digest(&marker).unwrap()},
            "probe":{"kind":"aggregate","file":file,"source":"report","metric":"example","max_age":300}
        }).to_string()).unwrap();
        Tool::Bridge {
            executable: exe.into(),
            sha256: tools::digest(exe).unwrap(),
            capability: "analytics".into(),
            target: policy.to_str().unwrap().into(),
            artifact: tools::digest(&policy).unwrap(),
        }
    };
    let tool = make(now + 600);
    let pin = tool.pin().unwrap();
    let run = |id: &str, inspect: bool| tool.run(&pin, id, None, inspect, |_| true);
    update("report", now, 0);
    assert!(run("op", true).is_err());
    let first = run("op", false).unwrap();
    assert_eq!(first.observed, 0);
    update("report", now, 42);
    assert_eq!(run("op", true).unwrap().receipt, first.receipt);
    assert_eq!(run("op", false).unwrap().observed, 0);
    assert_eq!(run("new", false).unwrap().observed, 42);
    assert!(run("../escape", false).is_err());
    for (source, at) in [("report", now - 301), ("report", now + 600), ("other", now)] {
        update(source, at, 8);
        assert!(run("invalid", false).is_err());
    }
    update("report", now, 7);
    fs::write(&stop, "").unwrap();
    assert!(run("paused", false).is_err());
    assert!(run("op", true).is_err());
    fs::remove_file(&stop).unwrap();
    fs::write(&marker, b"changed").unwrap();
    assert!(run("changed", false).is_err());
    let expired = make(now - 1);
    assert!(run("op", true).is_err());
    assert!(expired.run(&pin, "expired", None, false, |_| true).is_err());
}
