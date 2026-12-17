use super::*;
use crate::codex::valid_model;
use std::sync::atomic::Ordering;

fn test_profile(dir: &Path) -> Profile {
    #[cfg(windows)]
    let system = crate::codex::windows::system().unwrap();
    #[cfg(not(windows))]
    let system = PathBuf::from("/usr/bin");
    Profile::new(dir, system).unwrap()
}

#[test]
fn identity_and_credentials_fail_closed() {
    for model in ["default", "gpt-5.3-codex", "A_x", "x"] {
        assert!(valid_model(model))
    }
    for model in [
        "",
        "../model",
        "--model",
        "a b",
        "a/b",
        "a\n",
        "sk-test",
        "SK-PROJ-test",
        "ghp_key",
        &"x".repeat(65),
    ] {
        assert!(!valid_model(model))
    }
    assert!(chatgpt_login("", "Logged in using ChatGPT\r\n", true).unwrap());
    assert!(!chatgpt_login("Not logged in\n", "", false).unwrap());
    for text in [
        "Logged in using an API key",
        "Logged in using ChatGPT\nwarning",
        "Not logged in",
        "",
    ] {
        assert!(chatgpt_login("", text, true).is_err());
    }
    assert!(chatgpt_login("Logged in using ChatGPT", "", false).is_err());
    let dir = tempfile::tempdir().unwrap();
    let profile = test_profile(dir.path());
    let exe = Path::new("unused");
    // Inspect arguments only. Never invoke an interactive login in tests.
    let login = profile.login(exe).unwrap();
    assert!(login.get_args().eq(AUTH.iter().copied().chain(["login"])));
    let draft = profile.execution(exe, "default").unwrap();
    let args = draft
        .get_args()
        .map(|arg| arg.to_str().unwrap())
        .collect::<Vec<_>>();
    for flag in [
        "--ephemeral",
        "--ignore-user-config",
        "--ignore-rules",
        "--skip-git-repo-check",
        "--json",
        "exec",
        "read-only",
        "never",
        r#"web_search="disabled""#,
    ] {
        assert!(args.contains(&flag));
    }
    assert!(!args.contains(&"--model"));
    assert_eq!(args.last(), Some(&"-"));
    assert_ne!(draft.get_current_dir(), Some(dir.path()));
    assert_eq!(draft.get_current_dir(), login.get_current_dir());
    for flag in DISABLED {
        assert!(args.windows(2).any(|x| x == ["--disable", flag]));
    }
    for name in [
        ".env",
        "config.toml",
        "AGENTS.md",
        "hooks.json",
        "auth.json",
    ] {
        let file = dir.path().join(name);
        std::fs::write(&file, b"fixture").unwrap();
        assert!(profile.execution(exe, "default").is_err());
        assert!(profile.login(exe).is_err());
        std::fs::remove_file(file).unwrap();
    }
}

#[test]
fn complete_turn_only() {
    const HEADER: &str = "{\"type\":\"thread.started\"}\n{\"type\":\"turn.started\"}\n";
    const MESSAGE: &str =
        "{\"type\":\"item.completed\",\"item\":{\"type\":\"agent_message\",\"text\":\"draft\"}}\n";
    const END: &str = "{\"type\":\"turn.completed\"}\n";
    let warning = |message: &str| {
        serde_json::json!({"type":"item.completed","item":{"type":"error","message":message}})
            .to_string()
            + "\n"
    };
    let startup = warning(
        "Code Mode is unavailable because code-mode host is disabled. Code mode will fail closed; enable `features.code_mode_host` and install `codex-code-mode-host`.",
    );
    let skills = warning(
        r"Under-development features enabled: skip_host_skill_discovery. Under-development features are incomplete and may behave unpredictably. To suppress this warning, set `suppress_unstable_features_warning = true` in C:\example\config.toml.",
    );
    let before = |pre: &str| HEADER.replacen('\n', &format!("\n{pre}"), 1) + MESSAGE + END;
    assert!(decode(before(&(skills + &startup)).as_bytes()).is_ok());
    assert!(decode(before(&warning("Authentication failed")).as_bytes()).is_err());
    assert!(decode(format!("{HEADER}{startup}{MESSAGE}{END}").as_bytes()).is_err());
    let tool = r#"{"type":"item.started","item":{"type":"mcp_tool_call"}}"#;
    assert_eq!(
        decode(format!("{HEADER}{tool}\n").as_bytes()).unwrap_err(),
        "codex tool event"
    );
    assert_eq!(
        decode(format!("{HEADER}{MESSAGE}{END}").as_bytes())
            .unwrap()
            .text,
        "draft"
    );
    for bad in [
        "{\"type\":\"turn.failed\"}",
        "{\"type\":\"item.started\",\"item\":{\"type\":\"mcp_tool_call\"}}",
        "{\"type\":\"item.started\",\"item\":{\"type\":\"command_execution\",\"type\":\"reasoning\"}}",
        "{}",
        "{\"type\":\"turn.started\"}",
        &"a".repeat(65537),
    ] {
        assert!(decode(format!("{HEADER}{bad}\n{MESSAGE}{END}").as_bytes()).is_err());
    }
    for bad in [
        format!("{MESSAGE}{END}"),
        format!("{HEADER}{MESSAGE}"),
        format!("{HEADER}{MESSAGE}{END}{END}"),
        format!("{HEADER}{}{END}", MESSAGE.repeat(5000)),
    ] {
        assert!(decode(bad.as_bytes()).is_err());
    }
}

#[test]
fn offline_process_checks_exit_io_tools_timeout_and_cancellation() {
    let dir = tempfile::tempdir().unwrap();
    let profile = test_profile(dir.path());
    let exe = dir
        .path()
        .join(format!("fixture{}", std::env::consts::EXE_SUFFIX));
    assert!(
        Command::new("rustc")
            .args(["--edition=2024", "src/codex/profile/fixture.rs", "-o"])
            .arg(&exe)
            .status()
            .unwrap()
            .success()
    );
    assert_eq!(profile.version(&exe).unwrap(), "0.177.4");
    assert!(!profile.authenticated(&exe).unwrap());
    let other = tempfile::tempdir().unwrap();
    let another = test_profile(other.path());
    let marker = dir.path().join("session.fixture");
    std::fs::write(other.path().join("session.fixture"), "valid").unwrap();
    std::fs::write(&marker, "still signed in").unwrap();
    assert!(profile.logout(&exe).is_err());
    std::fs::write(&marker, "valid").unwrap();
    assert!(profile.authenticated(&exe).unwrap());
    profile.logout(&exe).unwrap();
    assert!(!profile.authenticated(&exe).unwrap());
    profile.logout(&exe).unwrap();
    assert!(another.authenticated(&exe).unwrap());
    let flag = AtomicBool::new(false);
    let input = "synthetic Unicode · Tiếng Việt";
    let draft = profile.draft(&exe, "default", input, &flag).unwrap();
    assert_eq!(draft.text, "reviewed");
    assert_eq!(
        (draft.input_tokens, draft.output_tokens),
        (Some(7), Some(2))
    );
    for mode in ["nonzero", "tool", "oversize", "malformed"] {
        let err = profile.draft(&exe, mode, input, &flag).unwrap_err();
        assert!(!err.contains("private"));
        if mode == "nonzero" {
            assert_eq!(err, "process_failed");
        }
    }
    assert_eq!(
        exchange_for(
            &mut profile.execution(&exe, "stall").unwrap(),
            &flag,
            Duration::from_millis(100),
            false,
            |stdin, stdout, _| {
                drop(stdin);
                read_limited(stdout)
            }
        )
        .unwrap_err(),
        "timeout"
    );
    std::thread::scope(|s| {
        s.spawn(|| {
            std::thread::sleep(Duration::from_millis(150));
            flag.store(true, Ordering::Release);
        });
        assert_eq!(
            profile.draft(&exe, "stall", input, &flag).unwrap_err(),
            "cancelled"
        );
    });
    assert_eq!(
        profile.draft(&exe, "default", input, &flag).unwrap_err(),
        "cancelled"
    );
}
