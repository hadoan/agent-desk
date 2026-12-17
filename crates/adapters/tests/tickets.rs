use adapters::git::{self, DraftRegistry, Ticket};
use adapters::github::handoff::{Action, Journal, Observation, Pull, Status, Target};
use std::{cell::RefCell, collections::HashMap, fs, path::Path, process::Command};

#[cfg(test)]
#[path = "fixtures/github_http.rs"]
mod github_http;

#[derive(Default)]
struct LostResponse {
    drafts: HashMap<String, String>,
    requests: usize,
    handoff: RefCell<Option<Journal>>,
}
impl DraftRegistry for LostResponse {
    fn find(&self, branch: &str, head: &str) -> Result<Option<String>, String> {
        let mut current = self.handoff.borrow_mut();
        let journal = current.as_mut().unwrap();
        assert_eq!(journal.target.head, head);
        assert_eq!(journal.target.branch, branch);
        let observed = Observation {
            target: journal.target.clone(),
            complete: true,
            may_write: true,
            issue_open: true,
            board: None,
            pulls: self
                .drafts
                .get(branch)
                .map(|h| Pull {
                    url: format!(
                        "https://github.com/example/fixture/pull/{}",
                        journal.target.issue
                    ),
                    head: h.clone(),
                    base: journal.target.base.clone(),
                    open: true,
                    draft: true,
                })
                .into_iter()
                .collect(),
        };
        journal.observe("test", &observed, 42)?;
        match journal.status {
            Status::Recorded => Ok(Some(journal.pull.clone())),
            Status::Preview => Ok(None),
            _ => Err("human review required".into()),
        }
    }
    fn create(&mut self, _issue: u64, branch: &str, head: &str) -> Result<(), String> {
        let journal = self.handoff.get_mut().as_mut().unwrap();
        let fingerprint = journal.fingerprint.clone();
        assert_eq!(journal.mark("test", &fingerprint, 42)?, Action::Draft);
        self.requests += 1;
        self.drafts.insert(branch.into(), head.into());
        Err("lost_response".into())
    }
}
fn run(root: &Path, args: &[&str]) {
    git_output(root, args);
}
fn git_output(root: &Path, args: &[&str]) -> Vec<u8> {
    let mut command = Command::new("git");
    for (name, _) in std::env::vars_os() {
        if name
            .to_string_lossy()
            .to_ascii_uppercase()
            .starts_with("GIT_")
        {
            command.env_remove(name);
        }
    }
    let result = command
        .current_dir(root)
        .env("GIT_CONFIG_NOSYSTEM", "1")
        .env(
            "GIT_CONFIG_GLOBAL",
            if cfg!(windows) { "NUL" } else { "/dev/null" },
        )
        .env("GIT_ALLOW_PROTOCOL", "file")
        .args(args)
        .output()
        .unwrap();
    assert!(
        result.status.success(),
        "{} {:?}",
        String::from_utf8_lossy(&result.stderr),
        args
    );
    result.stdout
}

#[test]
fn ad08_local_tickets_preserve_dirty_primary_and_reconcile() {
    let temp = tempfile::Builder::new()
        .prefix("büro git ")
        .tempdir()
        .unwrap();
    let base = temp.path();
    let repo = base.join("primary");
    let bare = base.join("origin.git");
    run(base, &["init", "-b", "main", "primary"]);
    run(&repo, &["config", "--local", "user.name", "Test fixture"]);
    run(
        &repo,
        &["config", "--local", "user.email", "fixture@example.invalid"],
    );
    fs::write(repo.join("record.md"), "initial\n").unwrap();
    run(&repo, &["add", "record.md"]);
    run(&repo, &["commit", "-m", "fixture"]);
    run(base, &["clone", "--bare", "primary", "origin.git"]);
    fs::write(repo.join("record.md"), "preserve me").unwrap();
    let metadata = git::inspect(&repo).unwrap();
    let start = metadata["head"].as_str().unwrap();
    assert_eq!(metadata["dirty"], true);
    let mut registry = LostResponse::default();
    for (number, role) in [(1, "product"), (2, "engineering")] {
        let ticket = Ticket::checkout(&repo, base, number, start).unwrap();
        let other = base.join("other");
        fs::create_dir_all(&other).unwrap();
        assert!(Ticket::checkout(&repo, &other, number, start).is_err());
        fs::write(
            ticket.worktree().join("record.md"),
            format!("{role} change\n"),
        )
        .unwrap();
        assert!(ticket.stage("../record.md").is_err());
        assert!(ticket.stage("record.md").unwrap().contains(role));
        let tree = ticket.tree().unwrap();
        assert!(ticket.commit(&tree, false).is_err());
        assert!(ticket.commit("stale", true).is_err());
        let approved = ticket.commit(&tree, true).unwrap();
        assert!(ticket.deliver_local(&bare, start).is_err());
        ticket.deliver_local(&bare, &approved).unwrap();
        ticket.deliver_local(&bare, &approved).unwrap();
        registry.handoff.replace(Some(
            Journal::new(Target {
                account: "fixture".into(),
                repository: "example/fixture".into(),
                repository_id: "11".into(),
                issue: number.to_string(),
                branch: format!("desk/ticket-{number}"),
                head: approved.clone(),
                base_branch: "main".into(),
                base: start.into(),
                project: None,
            })
            .unwrap(),
        ));
        let receipt = ticket.draft(&mut registry, &approved).unwrap();
        assert_eq!(ticket.draft(&mut registry, &approved).unwrap(), receipt);
    }
    assert_eq!(registry.requests, 2);
    assert_eq!(registry.drafts.len(), 2);
    assert_eq!(
        fs::read_to_string(repo.join("record.md")).unwrap(),
        "preserve me"
    );
    assert_eq!(git::inspect(&repo).unwrap()["head"], start);
}

#[test]
fn harness_patch_checks_exact_tree_and_recovers_without_overwriting_primary() {
    use adapters::harness::Tool;
    use sha2::{Digest, Sha256};
    let temp = tempfile::tempdir().unwrap();
    let base = temp.path();
    let repo = base.join("primary");
    run(base, &["init", "-b", "main", "primary"]);
    run(&repo, &["config", "--local", "user.name", "Offline"]);
    run(
        &repo,
        &["config", "--local", "user.email", "offline@example.invalid"],
    );
    run(&repo, &["config", "--local", "core.autocrlf", "false"]);
    fs::write(repo.join("record.md"), "one\n").unwrap();
    run(&repo, &["add", "record.md"]);
    run(&repo, &["commit", "-m", "fixture"]);
    let head = git::inspect(&repo).unwrap()["head"]
        .as_str()
        .unwrap()
        .to_string();
    fs::write(repo.join("record.md"), "preserve me").unwrap();
    for issue in [10, 11] {
        let tool = Tool::Patch {
            repo: repo.clone(),
            parent: base.to_path_buf(),
            base: head.clone(),
            issue,
            file: "record.md".into(),
            find: "one".into(),
            contains: "two".into(),
            commit_sha256: (issue == 11).then(|| format!("{:x}", Sha256::digest("two\n"))),
        };
        let pin = tool.pin().unwrap();
        if issue == 11 {
            assert!(
                tool.run(&pin, "op", Some("wrong"), false, |_| true)
                    .is_err()
            );
        }
        let receipt = tool
            .run(&pin, "op", Some("two"), false, |n| n == 1)
            .unwrap();
        assert_eq!((receipt.baseline, receipt.observed), (Some(0), 1));
        assert_eq!(receipt.receipt.contains("commit"), issue == 11);
        assert!(tool.run(&pin, "op", Some("two"), false, |_| true).is_err());
        let recovered = tool.run(&pin, "op", Some("two"), true, |_| true).unwrap();
        assert_eq!(receipt.receipt, recovered.receipt);
        assert_eq!(
            fs::read_to_string(repo.join("record.md")).unwrap(),
            "preserve me"
        );
    }
}

#[test]
fn pinned_check_bridge_reconciles_exact_output_without_accepting_drift() {
    use adapters::{harness::Tool, tools};
    let temp = tempfile::tempdir().unwrap();
    let cases = temp.path().join("test report.json");
    fs::write(
        &cases,
        r#"[{"actual":2,"expected":2},{"actual":false,"expected":true}]"#,
    )
    .unwrap();
    let exe = Path::new(env!("CARGO_BIN_EXE_agentdesk-check"));
    let tool = Tool::Bridge {
        executable: exe.into(),
        sha256: tools::digest(exe).unwrap(),
        capability: "test".into(),
        target: cases.to_str().unwrap().into(),
        artifact: tools::digest(&cases).unwrap(),
    };
    let pin = tool.pin().unwrap();
    let result = tool.run(&pin, "operation", None, false, |_| true).unwrap();
    assert_eq!(result.observed, 1);
    let lookup = tool.run(&pin, "operation", None, true, |_| true).unwrap();
    assert_eq!(lookup.receipt, result.receipt);
    fs::write(&cases, "[]").unwrap();
    assert!(tool.run(&pin, "operation", None, true, |_| true).is_err());
    assert!(
        tool.run("wrong", "operation", None, false, |_| true)
            .is_err()
    );
}
