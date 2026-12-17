//! Standalone offline process for profile tests. Compiled only by the test.
use std::{env, io::Read, process::exit};

fn main() {
    let args: Vec<_> = env::args().skip(1).collect();
    if args == ["--version"] {
        println!("codex-cli 0.177.4");
        return;
    }
    let session = std::path::PathBuf::from(env::var_os("CODEX_HOME").unwrap()).join("session.fixture");
    if args.last().unwrap() == "logout" {
        assert_eq!(args, ["-c", r#"forced_login_method="chatgpt""#, "-c", r#"cli_auth_credentials_store="keyring""#, "logout"]);
        if std::fs::read_to_string(&session).unwrap() == "valid" {
            std::fs::write(&session,"closed").unwrap();
        }
        return;
    }
    if args.last().unwrap() == "status" {
        if std::fs::read_to_string(&session).is_ok_and(|s|s != "closed") {
            eprintln!("Logged in using ChatGPT");
            return;
        }
        eprintln!("Not logged in");
        exit(1);
    }
    let mode = args
        .windows(2)
        .find(|a| a[0] == "--model")
        .map_or("default", |a| &a[1]);
    if mode == "stall" {
        std::thread::sleep(std::time::Duration::from_secs(8));
        return;
    }
    assert!(args.last().unwrap() == "-");
    assert!(!args.iter().any(|a| a.contains("synthetic")));
    assert_eq!(
        env::var_os("USERPROFILE"),
        Some(env::current_dir().unwrap().into_os_string())
    );
    assert_ne!(env::var_os("HOME"), env::var_os("CODEX_HOME"));
    for key in [
        "OPENAI_API_KEY",
        "CODEX_API_KEY",
        "GITHUB_TOKEN",
        "HTTP_PROXY",
        "HTTPS_PROXY",
        "CARGO",
    ] {
        assert!(env::var_os(key).is_none());
    }
    let mut input = String::new();
    std::io::stdin().read_to_string(&mut input).unwrap();
    assert_eq!(input, "synthetic Unicode · Tiếng Việt");
    eprintln!("private fixture error");
    println!(r#"{{"type":"thread.started"}}"#);
    println!(r#"{{"type":"turn.started"}}"#);
    match mode {
        "malformed" => println!("private fixture text"),
        "oversize" => println!("{}", "a".repeat(262145)),
        "tool" => println!(r#"{{"type":"item.started","item":{{"type":"command_execution"}}}}"#),
        _ => (),
    }
    println!(r#"{{"type":"item.completed","item":{{"type":"agent_message","text":"reviewed"}}}}"#);
    println!(r#"{{"type":"turn.completed","usage":{{"input_tokens":7,"output_tokens":2}}}}"#);
    if mode == "nonzero" {
        exit(1);
    }
}
