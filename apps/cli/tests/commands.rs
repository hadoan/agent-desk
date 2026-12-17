use serde_json::Value;
use std::io::Write;
use std::process::{Command, Stdio};

#[test]
fn help_identifies_the_project_without_creating_a_workspace() {
    let root = std::env::temp_dir().join(format!("desk-help-{}", engine::correlation()));
    let output = Command::new(env!("CARGO_BIN_EXE_agentdesk"))
        .env("AGENTDESK_DATA_DIR", &root)
        .arg("--help")
        .output()
        .unwrap();
    assert!(output.status.success());
    let help = String::from_utf8(output.stdout).unwrap();
    for label in [
        "Agent Desk by Corely",
        "An open-source platform for managing humans and AI agents.",
        "https://agentdesk.corely.one",
        "https://github.com/hadoan/agent-desk",
        "Apache-2.0 (proposed)",
    ] {
        assert!(help.contains(label), "{label}");
    }
    assert!(!root.exists());
}

#[test]
fn command_shapes_are_enforced_before_mutation() {
    let root = std::env::temp_dir().join(format!("desk-fields-{}", engine::correlation()));
    let run = |args: &[&str], input: &str, success: bool| {
        let mut child = Command::new(env!("CARGO_BIN_EXE_agentdesk"))
            .env("AGENTDESK_DATA_DIR", &root)
            .args(["--workspace", "fields", "--json", "action"])
            .args(args)
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .spawn()
            .unwrap();
        child
            .stdin
            .take()
            .unwrap()
            .write_all(input.as_bytes())
            .unwrap();
        let out = child.wait_with_output().unwrap();
        assert_eq!(out.status.success(), success, "{args:?} {out:?}");
        if !success {
            let fault: Value = serde_json::from_slice(&out.stderr).unwrap();
            assert_eq!(fault["version"], 1);
            assert!(matches!(
                fault["code"].as_str(),
                Some("invalid_fields" | "unknown_action" | "invalid_body")
            ));
            serde_json::from_slice::<contracts::Fault>(&out.stderr).unwrap();
            assert!(!fault.to_string().contains("hidden-payload"));
            assert!(out.stdout.is_empty());
            return Value::Null;
        }
        serde_json::from_slice(&out.stdout).unwrap()
    };
    run(&["init", "template=blank"], "", true);
    let before = run(&["state"], "", true);
    for args in [
        &["task", "id=t"][..],
        &["task", "id=t", "title=test", "actor=hidden-payload"],
        &["task", "id=t", "title=test", "title=hidden-payload"],
        &["task", "--stdin", "id=hidden-payload"],
        &["quit"],
        &["desktop-settings"],
        &["worker-start", "id=hidden-payload"],
        &["unknown"],
    ] {
        run(args, r#"{"id":"t","title":"test"}"#, false);
    }
    run(
        &["task", "--stdin"],
        r#"{"id":"t","title":"one","t\u0069tle":"hidden-payload"}"#,
        false,
    );
    assert_eq!(run(&["state"], "", true), before);
    run(&["task", "--stdin"], r#"{"id":"t","title":"one"}"#, true);
    assert_eq!(run(&["tasks"], "", true)[0]["title"], "one");
    std::fs::remove_dir_all(root).unwrap();
}

#[test]
fn discovery_and_flag_commands_work_without_a_desktop() {
    let path = std::env::temp_dir().join(format!("desk-surface-{}", engine::correlation()));
    let call = |args: &[&str], success: bool| {
        let out = Command::new(env!("CARGO_BIN_EXE_agentdesk"))
            .env("AGENTDESK_DATA_DIR", &path)
            .args(args)
            .output()
            .unwrap();
        assert_eq!(out.status.success(), success, "{args:?} {out:?}");
        serde_json::from_slice::<Value>(if success { &out.stdout } else { &out.stderr }).unwrap()
    };
    let actions = call(&["commands"], true);
    assert_eq!(
        actions.as_array().unwrap().len(),
        contracts::Action::SPECS.len()
    );
    let team = call(&["commands", "team-call"], true);
    assert_eq!(
        team["operations"].as_array().unwrap().len(),
        contracts::team::TeamOperation::SPECS.len()
    );
    assert_eq!(
        call(&["commands", "objective-update"], true)["shortcut"],
        "objective update"
    );
    assert!(!path.exists());
    call(
        &[
            "init",
            "--workspace",
            "w",
            "--template",
            "solo",
            "--seed",
            "false",
        ],
        true,
    );
    call(
        &[
            "agent",
            "set",
            "--workspace",
            "w",
            "--id",
            "lead",
            "--name",
            "Lead",
            "--kind",
            "agent",
            "--runtime",
            "manual",
            "--status",
            "active",
            "--skill",
            "brief",
        ],
        true,
    );
    let list = call(&["objective", "list", "--workspace", "w"], true);
    let due = list["sunday"].as_str().unwrap();
    let mut args = vec![
        "objective",
        "preview",
        "--workspace",
        "w",
        "--title",
        "Assess options",
        "--target",
        "4",
        "--metric",
        "requests",
        "--limit",
        "3",
        "--lead",
        "lead",
        "--supervised",
        "false",
        "--due",
        due,
    ];
    let preview = call(&args, true);
    assert_eq!(preview["steps"][0]["assigned"], "lead");
    args[1] = "launch";
    args.extend([
        "--fingerprint",
        preview["fingerprint"].as_str().unwrap(),
        "--confirm",
        "delegate",
    ]);
    assert_eq!(call(&args, true)["ok"], true);
    assert_eq!(
        call(&["--workspace", "w", "objectives"], true)["objectives"][0]["title"],
        "Assess options"
    );
    assert_eq!(
        call(&["--workspace", "w", "provider", "list"], true),
        call(&["action", "catalog"], true)
    );
    assert_eq!(
        call(
            &[
                "--workspace",
                "w",
                "workflow",
                "cancel",
                "id=a",
                "--id",
                "b"
            ],
            false
        )["code"],
        "invalid_fields"
    );
    assert_eq!(
        call(
            &["--workspace", "w", "action", "state", "--page-size", "1"],
            true
        )["page"]["index"],
        0
    );
    #[cfg(windows)]
    assert_eq!(
        call(&["desktop", "settings"], false)["code"],
        "desktop_unavailable"
    );
    std::fs::remove_dir_all(path).unwrap();
}

#[test]
fn json_request_is_scoped_and_uses_the_same_closed_contract() {
    let path = std::env::temp_dir().join(format!("desk-request-{}", engine::correlation()));
    let run = |body: &str, success: bool| {
        let mut child = Command::new(env!("CARGO_BIN_EXE_agentdesk"))
            .env("AGENTDESK_DATA_DIR", &path)
            .args(["--workspace", "sandbox", "--json", "--envelope", "request"])
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .spawn()
            .unwrap();
        child
            .stdin
            .take()
            .unwrap()
            .write_all(body.as_bytes())
            .unwrap();
        let out = child.wait_with_output().unwrap();
        assert_eq!(out.status.success(), success, "{out:?}");
        if !success {
            assert!(out.stdout.is_empty());
            assert!(!String::from_utf8_lossy(&out.stderr).contains("hidden-payload"));
            serde_json::from_slice::<contracts::Fault>(&out.stderr).unwrap();
            return Value::Null;
        }
        let reply: Value = serde_json::from_slice(&out.stdout).unwrap();
        assert_eq!(reply["version"], 1);
        assert!(reply["correlation"].is_string());
        reply
    };
    for bad in [
        r#"["sandbox","init",{}]"#,
        r#"{"workspace":"other","workspace":"sandbox","action":"init","args":{}}"#,
        r#"{"workspace":"other","action":"init","args":{}}"#,
        r#"{"workspace":"sandbox","action":"init","args":{},"actor":"owner"}"#,
        r#"{"workspace":"sandbox","action":"init","args":{"seed":true}}"#,
        r#"{"workspace":"sandbox","action":"init","args":{"seed":"false","seed":"true"}}"#,
        r#"{"workspace":"sandbox","action":"init","args":{"extra":"hidden-payload"}}"#,
        r#"{"workspace":"sandbox","action":"worker-start","args":{"id":"hidden-payload"}}"#,
        r#"{"workspace":"sandbox","action":"quit","args":{}}"#,
    ] {
        run(bad, false);
    }
    assert!(!path.exists());
    run(
        r#"{"workspace":"sandbox","action":"init","args":{"template":"blank"}}"#,
        true,
    );
    let response = run(
        r#"{"workspace":"sandbox","action":"tasks","args":{}}"#,
        true,
    );
    assert_eq!(response["action"], "tasks");
    assert_eq!(response["result"], serde_json::json!([]));
    std::fs::remove_dir_all(path).unwrap();
}
