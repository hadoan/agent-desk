//! The workspace handbook is one local AGENTS.md per workspace. These checks
//! use disposable roots and the offline demo template only.
use contracts::Request;
use engine::{Answer, Desk};
use serde_json::{Value, json};
use std::fs;

fn request(workspace: &str, action: &str, args: Value) -> Request {
    Request {
        workspace: workspace.into(),
        action: action.into(),
        args: serde_json::from_value(args).unwrap(),
    }
}
async fn setup() -> (tempfile::TempDir, Desk) {
    let root = tempfile::tempdir().unwrap();
    let desk = Desk::at(root.path().to_owned(), || 1770000000)
        .await
        .unwrap();
    for w in ["one", "two"] {
        desk.call(request(w, "init", json!({"template":"demo"})))
            .await
            .unwrap();
    }
    (root, desk)
}
async fn preview(d: &Desk, w: &str) -> Answer {
    d.call(request(
        w,
        "preview",
        json!({"task":"DEMO-1","agent":"cpo"}),
    ))
    .await
}
fn input(reply: &Value) -> &str {
    reply["input"].as_str().unwrap()
}

#[tokio::test]
async fn a_new_workspace_gets_a_folder_and_every_input_carries_its_own_handbook() -> Answer<()> {
    let (root, d) = setup().await;
    let file = root.path().join("workspaces").join("one").join("AGENTS.md");
    assert_eq!(fs::read(&file).unwrap(), b"");
    let before = preview(&d, "one").await?;
    assert!(!input(&before).contains("Workspace handbook"));

    let shown = d.call(request("one", "handbook-show", json!({}))).await?;
    assert_eq!(shown["path"], file.to_string_lossy().as_ref());
    assert_eq!(
        (&shown["text"], &shown["digest"], &shown["problem"]),
        (&json!(""), &json!(""), &json!(""))
    );
    assert_eq!(
        (&shown["exists"], &shown["limit"]),
        (&json!(true), &json!(8192))
    );

    let text = "We sell trail maps to hikers.\nWrite in plain English.";
    for wrong in [json!({"text":text,"confirm":"two"}), json!({"text":text})] {
        assert!(d.call(request("one", "handbook-set", wrong)).await.is_err());
    }
    assert!(
        d.as_member(request("one", "handbook-show", json!({})), "cpo")
            .await
            .is_err()
    );
    let saved = d
        .call(request(
            "one",
            "handbook-set",
            json!({"text":text,"confirm":"one"}),
        ))
        .await?;
    assert_eq!(saved["text"], text);
    let digest = saved["digest"].as_str().unwrap();

    // The stored input names the exact text the agent received.
    let after = preview(&d, "one").await?;
    assert!(input(&after).contains(text));
    assert!(input(&after).contains(&format!("AGENTS.md sha256:{}", &digest[..12])));
    assert!(!input(&preview(&d, "two").await?).contains("trail maps"));
    let stale = json!({"task":"DEMO-1","agent":"cpo","key":"k","plan":before["plan"]});
    assert_eq!(
        d.call(request("one", "start", stale)).await.unwrap_err(),
        "context changed, preview again"
    );
    let fresh = json!({"task":"DEMO-1","agent":"cpo","key":"k","plan":after["plan"]});
    d.call(request("one", "start", fresh)).await?;
    let state = d.call(request("one", "state", json!({}))).await?;
    assert!(state["runs"][0]["input"].as_str().unwrap().contains(text));
    assert!(!state.to_string().contains("\"handbook\""));
    let history = d.call(request("one", "history", json!({}))).await?;
    assert!(
        history
            .as_array()
            .unwrap()
            .iter()
            .any(|row| row["action"] == "handbook-set" && row["actor"] == "owner")
    );
    Ok(())
}

#[tokio::test]
async fn outside_edits_apply_and_an_unusable_file_stops_runs_until_replaced() -> Answer<()> {
    let (root, d) = setup().await;
    let folder = root.path().join("workspaces").join("one");
    let file = folder.join("AGENTS.md");
    let set = |text: &str, digest: &str| {
        let mut args = json!({"text":text,"confirm":"one"});
        if !digest.is_empty() {
            args["digest"] = json!(digest);
        }
        d.call(request("one", "handbook-set", args))
    };
    let first = set("First", "").await?;
    let first = first["digest"].as_str().unwrap();

    // The owner may edit the file in any program. A command that has not
    // seen that edit cannot overwrite it.
    fs::write(&file, "Edited outside").unwrap();
    assert!(input(&preview(&d, "one").await?).contains("Edited outside"));
    for unseen in ["", first] {
        assert_eq!(set("Second", unseen).await.unwrap_err(), "stale version");
    }
    let shown = d.call(request("one", "handbook-show", json!({}))).await?;
    let second = set("Second", shown["digest"].as_str().unwrap()).await?;
    let kept: Vec<_> = fs::read_dir(folder.join("history"))
        .unwrap()
        .map(|e| fs::read_to_string(e.unwrap().path()).unwrap())
        .collect();
    assert_eq!(kept, ["Edited outside"]);

    for (content, problem) in [
        ("password=fixture".to_owned(), "credential"),
        ("x".repeat(8193), "too_large"),
    ] {
        fs::write(&file, &content).unwrap();
        assert_eq!(
            preview(&d, "one").await.unwrap_err(),
            "workspace handbook unusable"
        );
        assert!(preview(&d, "two").await.is_ok());
        let shown = d.call(request("one", "handbook-show", json!({}))).await?;
        assert_eq!(shown["problem"], problem);
        assert_eq!((&shown["text"], &shown["digest"]), (&json!(""), &json!("")));
        assert!(!shown.to_string().contains("fixture"));
    }
    for rejected in ["password=fixture".to_owned(), "x".repeat(8193)] {
        assert_eq!(
            set(&rejected, "").await.unwrap_err(),
            "workspace handbook unusable"
        );
    }
    assert_eq!(
        set("Third", second["digest"].as_str().unwrap())
            .await
            .unwrap_err(),
        "stale version"
    );
    set("", "").await?;
    assert!(!input(&preview(&d, "one").await?).contains("Workspace handbook"));
    // Only replacements made through the command keep the previous file.
    assert_eq!(fs::read_dir(folder.join("history")).unwrap().count(), 2);

    // Reserved device names never become a folder.
    d.call(request("con", "init", json!({"template":"demo"})))
        .await?;
    assert!(!root.path().join("workspaces").join("con").exists());
    assert!(preview(&d, "con").await.is_ok());
    assert!(
        d.call(request("con", "handbook-show", json!({})))
            .await
            .is_err()
    );
    Ok(())
}

fn git(root: &std::path::Path, args: &[&str]) {
    let mut command = std::process::Command::new("git");
    for (key, _) in std::env::vars_os() {
        if key
            .to_string_lossy()
            .to_ascii_uppercase()
            .starts_with("GIT_")
        {
            command.env_remove(key);
        }
    }
    let out = command
        .current_dir(root)
        .args(["-c", "user.name=Fixture"])
        .args(["-c", "user.email=test@example.invalid"])
        .args(["-c", "core.hooksPath=", "-c", "commit.gpgSign=false"])
        .args(args)
        .output()
        .unwrap();
    assert!(out.status.success(), "{args:?}");
}

#[tokio::test]
async fn a_linked_repository_opens_every_input_with_its_committed_guides() -> Answer<()> {
    let (root, d) = setup().await;
    let source = tempfile::tempdir().unwrap();
    let repo = source.path().join("product");
    fs::create_dir_all(repo.join("src")).unwrap();
    git(&repo, &["init", "-q"]);
    fs::write(repo.join("AGENTS.md"), "Run the map checks.\n").unwrap();
    fs::write(repo.join("CLAUDE.md"), "Never rename a trail.\n").unwrap();
    git(&repo, &["add", "."]);
    git(&repo, &["commit", "-qm", "guides"]);

    let link = |path: &std::path::Path| {
        d.call(request(
            "one",
            "handbook-repository",
            json!({"path":path.to_string_lossy(),"confirm":"one"}),
        ))
    };
    let shown = d.call(request("one", "handbook-show", json!({}))).await?;
    assert_eq!(
        (&shown["repository"], &shown["guides"]),
        (&json!(""), &json!([]))
    );
    let before = preview(&d, "one").await?;
    assert!(!input(&before).contains("Source repository"));

    for wrong in [repo.join("src"), root.path().to_owned()] {
        assert_eq!(
            link(&wrong).await.unwrap_err(),
            "workspace repository unusable"
        );
    }
    assert!(
        d.as_member(
            request("one", "handbook-repository", json!({"confirm":"one"})),
            "cpo"
        )
        .await
        .is_err()
    );
    let linked = link(&repo).await?;
    assert_eq!(linked["guides"], json!(["AGENTS.md", "CLAUDE.md"]));
    assert_eq!(linked["repository_problem"], "");

    // The guides come before the assignment and make the older preview stale.
    let after = preview(&d, "one").await?;
    let text = input(&after);
    assert!(text.starts_with("--- Source repository instructions ---"));
    assert!(text.contains("first requirement"));
    assert!(text.contains("Run the map checks.") && text.contains("Never rename a trail."));
    assert!(!text.contains(repo.to_string_lossy().as_ref()));
    assert!(!input(&preview(&d, "two").await?).contains("map checks"));
    let stale = json!({"task":"DEMO-1","agent":"cpo","key":"k","plan":before["plan"]});
    assert_eq!(
        d.call(request("one", "start", stale)).await.unwrap_err(),
        "context changed, preview again"
    );

    // Uncommitted guidance never reaches an agent, and no run starts without it.
    fs::write(repo.join("CLAUDE.md"), "Unreviewed rule.\n").unwrap();
    assert_eq!(
        preview(&d, "one").await.unwrap_err(),
        "workspace repository unusable"
    );
    let shown = d.call(request("one", "handbook-show", json!({}))).await?;
    assert_eq!(shown["repository_problem"], "uncommitted");
    assert!(preview(&d, "two").await.is_ok());

    d.call(request(
        "one",
        "handbook-repository",
        json!({"confirm":"one"}),
    ))
    .await?;
    assert!(!input(&preview(&d, "one").await?).contains("Source repository"));
    Ok(())
}
