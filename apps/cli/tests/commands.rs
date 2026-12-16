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
