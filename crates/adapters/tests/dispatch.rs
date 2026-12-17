use adapters::{harness::Tool, tools};
use serde_json::{Value, json};
use std::{fs, path::Path};

#[test]
fn release_request_is_single_use_and_never_credits_an_unfinished_job() {
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path();
    let manifest = root.join("manifest.json");
    fs::write(&manifest, br#"{"version":1}"#).unwrap();
    let exe = Path::new(env!("CARGO_BIN_EXE_agentdesk-dispatch"));
    let artifact = tools::digest(&manifest).unwrap();
    let t = Tool::Bridge {
        executable: exe.into(),
        sha256: tools::digest(exe).unwrap(),
        target: manifest.to_str().unwrap().into(),
        capability: "release".into(),
        artifact: artifact.clone(),
    };
    let pin = t.pin().unwrap();
    let run = |id: &str, inspect: bool| t.run(&pin, id, None, inspect, |_| true);
    let request = root.join("request.json");
    assert!(run("op", true).is_err());
    assert!(!request.exists());
    assert!(run("op", false).is_err());
    let saved: Value = serde_json::from_slice(&fs::read(&request).unwrap()).unwrap();
    assert_eq!(saved["id"], "op");
    assert!(run("duplicate", false).is_err());
    assert!(run("op", true).is_err());
    let receipt = root.join("receipt.json");
    let mut response = json!({"version":1,"id":"other","target":manifest,"artifact":artifact,"observed":1,"receipt":"report-41"});
    fs::write(&receipt, response.to_string()).unwrap();
    assert!(run("op", true).is_err());
    response["id"] = json!("op");
    fs::write(&receipt, response.to_string()).unwrap();
    assert_eq!(run("op", true).unwrap().observed, 1);
    assert_eq!(run("op", false).unwrap().receipt, "report-41");
    assert!(run("duplicate", false).is_err());
    assert_eq!(
        serde_json::from_slice::<Value>(&fs::read(request).unwrap()).unwrap(),
        saved
    );
    fs::write(root.join("STOP"), b"stop").unwrap();
    assert!(run("op", true).is_err());
    fs::remove_file(root.join("STOP")).unwrap();
    fs::write(&manifest, b"updated").unwrap();
    assert!(run("op", true).is_err());
}
