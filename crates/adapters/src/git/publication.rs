//! Fixed commands for an explicit publication. No shell command, URL, Git
//! options, credentials or executable paths come from the agent.
use super::*;
use crate::process::exchange_for;
use std::{collections::BTreeMap, io::Write, time::Duration};

pub fn valid_path(path: &str) -> bool {
    path.len() <= 240 && path.split('/').all(|part| validate_path(part).is_ok())
}

pub fn source(root: &Path, path: &str) -> Outcome<String> {
    if !valid_path(path) {
        return Err("file_mismatch".into());
    }
    read_source(&local(root)?, &root.join(path), 240 * 1024)
}

pub fn original(root: &Path, head: &str, path: &str) -> Outcome<String> {
    if !valid_path(path) || head.len() != 40 || !head.bytes().all(|c| c.is_ascii_hexdigit()) {
        return Err("file_mismatch".into());
    }
    raw(root, &["cat-file", "blob", &format!("{head}:{path}")])
}

fn github(repo: &str) -> Outcome<String> {
    if repo.split('/').count() != 2
        || !repo.split('/').all(|p| {
            !p.is_empty()
                && !p.starts_with(['.', '-'])
                && !p.contains("..")
                && p.bytes()
                    .all(|c| c.is_ascii_alphanumeric() || b"-_.".contains(&c))
        })
    {
        return Err("repository_mismatch".into());
    }
    Ok(format!("https://github.com/{repo}.git"))
}

pub fn preflight(root: &Path, repo: Option<&str>) -> Outcome<()> {
    local(root)?;
    let config = git(root, &["config", "--no-includes", "--name-only", "--list"])?;
    if config.lines().any(|key| {
        [
            "http.",
            "credential.",
            "push.",
            "core.gitproxy",
            "core.worktree",
            "remote.origin.mirror",
            "remote.origin.pushurl",
            "remote.origin.proxy",
            "remote.origin.vcs",
        ]
        .iter()
        .any(|p| key.to_ascii_lowercase().starts_with(p))
    }) {
        return Err("unsafe_config".into());
    }
    reject_custom_commands(&config, true).map_err(|_| "unsafe_config")?;
    if let Some(repo) = repo {
        let url = github(repo)?;
        let origin = git(root, &["remote", "get-url", "--push", "--all", "origin"])
            .map_err(|_| "repository_mismatch")?;
        if origin != url && Some(origin.as_str()) != url.strip_suffix(".git") {
            return Err("repository_mismatch".into());
        }
    }
    // Never run unreviewed hooks or silently skip an installed commit/push gate.
    // The usual metadata command overrides core.hooksPath on the command
    // line, so query the stored values specifically.
    let path = git(root, &["config", "--worktree", "--get", "core.hooksPath"])
        .or_else(|_| git(root, &["config", "--local", "--get", "core.hooksPath"]))
        .unwrap_or_else(|_| ".git/hooks".into());
    let hooks = if path == ".git/hooks" {
        common_dir(root)?.join("hooks")
    } else {
        root.join(path)
    };
    if ["pre-commit", "prepare-commit-msg", "commit-msg", "pre-push"]
        .iter()
        .any(|h| hooks.join(h).exists())
    {
        return Err("active_hooks".into());
    }
    Ok(())
}

fn profile(cmd: &mut Command) {
    for name in [
        "HOME",
        "USERPROFILE",
        "APPDATA",
        "LOCALAPPDATA",
        "HOMEDRIVE",
        "HOMEPATH",
        "SYSTEMROOT",
        "WINDIR",
        "TEMP",
        "TMP",
        "ProgramFiles",
    ] {
        if let Some(value) = std::env::var_os(name) {
            cmd.env(name, value);
        }
    }
}

fn identity(root: &Path, key: &str) -> Outcome<String> {
    let mut cmd = command(root, &["config", "--get", key])?;
    profile(&mut cmd);
    cmd.env_remove("GIT_CONFIG_GLOBAL");
    let value = exchange(&mut cmd, &AtomicBool::new(false), |input, output| {
        drop(input);
        read_limited(output)
    })
    .map_err(|_| "identity_required")?;
    let value = value.trim();
    if value.is_empty() || value.contains(['\n', '\r', '<', '>']) {
        return Err("identity_required".into());
    }
    Ok(value.into())
}

pub fn commit(
    root: &Path,
    branch: &str,
    head: &str,
    files: &BTreeMap<String, String>,
    message: &str,
) -> Outcome<String> {
    preflight(root, None)?;
    let name = identity(root, "user.name")?;
    let email = identity(root, "user.email")?;
    if files.is_empty()
        || !git(root, &["diff", "--cached", "--name-only", "HEAD", "--"])?.is_empty()
    {
        return Err("dirty_index".into());
    }
    let reference = format!("refs/heads/{branch}");
    if git(root, &["symbolic-ref", "HEAD"])? != reference
        || git(root, &["rev-parse", "HEAD"])? != head
    {
        return Err("file_mismatch".into());
    }
    let mut inputs = Vec::new();
    for (path, hash) in files {
        let text = source(root, path)?;
        if !format!("{:x}", Sha256::digest(&text)).eq_ignore_ascii_case(hash) {
            return Err("file_mismatch".into());
        }
        inputs.push((path, text));
    }
    let mut add = vec!["--literal-pathspecs"];
    if cfg!(windows) {
        add.extend(["-c", "core.autocrlf=true"]);
    }
    add.extend(["add", "--"]);
    add.extend(files.keys().map(String::as_str));
    git(root, &add)?;
    // Verify the exact immutable tree, including normalized text, before it
    // becomes reachable. No concurrent index addition can enter the commit.
    let tree = git(root, &["write-tree"])?;
    let changed = raw(
        root,
        &[
            "diff",
            "--no-renames",
            "--name-only",
            "-z",
            head,
            &tree,
            "--",
        ],
    )?;
    if changed.split_terminator('\0').collect::<BTreeSet<_>>()
        != files.keys().map(String::as_str).collect()
    {
        return Err("file_mismatch".into());
    }
    for (path, text) in inputs {
        let entry = git(root, &["ls-tree", &tree, "--", path])?;
        let actual = raw(root, &["cat-file", "blob", &format!("{tree}:{path}")])?;
        if !(entry.starts_with("100644 blob ") || entry.starts_with("100755 blob "))
            || (actual != text && actual != text.replace("\r\n", "\n"))
        {
            return Err("file_mismatch".into());
        }
    }
    git(root, &["diff", "--check", head, &tree, "--"]).map_err(|_| "file_mismatch")?;
    let sha = git(
        root,
        &[
            "-c",
            &format!("user.name={name}"),
            "-c",
            &format!("user.email={email}"),
            "commit-tree",
            &tree,
            "-p",
            head,
            "-m",
            message,
        ],
    )
    .map_err(|_| "commit_failed")?;
    if git(root, &["symbolic-ref", "HEAD"])? != reference {
        return Err("commit_failed".into());
    }
    git(root, &["update-ref", &reference, &sha, head]).map_err(|_| "commit_failed")?;
    Ok(sha)
}

#[cfg(windows)]
fn gh_path() -> Outcome<PathBuf> {
    Ok(
        PathBuf::from(std::env::var_os("ProgramFiles").ok_or("github_unavailable")?)
            .join("GitHub CLI/gh.exe"),
    )
}
#[cfg(not(windows))]
fn gh_path() -> Outcome<PathBuf> {
    Ok(PathBuf::from("/usr/bin/gh"))
}

fn external(cmd: &mut Command, input: Vec<u8>) -> Outcome<String> {
    exchange_for(
        cmd,
        &AtomicBool::new(false),
        Duration::from_secs(120),
        false,
        move |mut stdin, out, _| {
            stdin.write_all(&input).map_err(|_| "stdin")?;
            drop(stdin);
            read_limited(out)
        },
    )
    .map(|p| p.0)
}

fn api(repo: &str, endpoint: &str, payload: Option<Value>) -> Outcome<Value> {
    github(repo)?;
    let dir = tempfile::tempdir().map_err(|_| "github_unavailable")?;
    let mut cmd = Command::new(gh_path()?);
    cmd.current_dir(dir.path()).env_clear();
    profile(&mut cmd);
    cmd.env("GH_PROMPT_DISABLED", "1")
        .env("GH_NO_UPDATE_NOTIFIER", "1")
        .args([
            "api",
            "--hostname",
            "github.com",
            &format!("repos/{repo}/{endpoint}"),
        ]);
    let input = if let Some(value) = payload {
        cmd.args(["--method", "POST", "--input", "-"]);
        value.to_string().into_bytes()
    } else {
        Vec::new()
    };
    let raw = external(&mut cmd, input).map_err(|_| "github_unavailable")?;
    serde_json::from_str(&raw).map_err(|_| "github_unavailable".into())
}

pub fn check_base(repo: &str, base: &str, head: &str, new_commit: bool) -> Outcome<()> {
    let info = api(repo, &format!("branches/{base}"), None)?;
    if info["name"] != base || (new_commit && info["commit"]["sha"] != head) {
        return Err("stale_base".into());
    }
    Ok(())
}

pub fn push(root: &Path, repo: &str, branch: &str, head: &str) -> Outcome<()> {
    preflight(root, Some(repo))?;
    let url = github(repo)?;
    let gh = gh_path()?;
    let helper = gh.to_str().ok_or("github_unavailable")?.replace('\\', "/");
    if helper.contains(['\'', '\n', '\r']) {
        return Err("github_unavailable".into());
    }
    let mut cmd = command(
        root,
        &[
            "-c",
            "credential.helper=",
            "-c",
            &format!("credential.helper=!'{}' auth git-credential", helper),
            "-c",
            "http.followRedirects=false",
            "push",
            "--no-follow-tags",
            "--recurse-submodules=no",
            "--",
            &url,
            &format!("{head}:refs/heads/{branch}"),
        ],
    )?;
    profile(&mut cmd);
    cmd.env("GIT_ALLOW_PROTOCOL", "https")
        .env("GH_PROMPT_DISABLED", "1")
        .env("GH_NO_UPDATE_NOTIFIER", "1");
    external(&mut cmd, vec![]).map_err(|_| "push_unconfirmed")?;
    Ok(())
}

pub fn verify_remote(repo: &str, branch: &str, head: &str) -> Outcome<()> {
    let info = api(repo, &format!("git/ref/heads/{branch}"), None)?;
    if info["ref"] != format!("refs/heads/{branch}") || info["object"]["sha"] != head {
        return Err("remote_mismatch".into());
    }
    Ok(())
}

pub fn draft(
    repo: &str,
    branch: &str,
    head: &str,
    base: &str,
    title: &str,
    body: &str,
) -> Outcome<String> {
    let owner = repo.split_once('/').ok_or("repository_mismatch")?.0;
    let open = api(
        repo,
        &format!("pulls?state=open&head={owner}:{branch}"),
        None,
    )?;
    let existing = open.as_array().ok_or("github_unavailable")?;
    let pr = match existing.as_slice() {
        [] => api(
            repo,
            "pulls",
            Some(json!({"title":title,"body":body,"head":branch,"base":base,"draft":true})),
        )
        .map_err(|_| "draft_unconfirmed")?,
        [pr] => pr.clone(),
        _ => return Err("draft_unconfirmed".into()),
    };
    confirm_draft(&pr, repo, branch, head, base)
}

fn confirm_draft(pr: &Value, repo: &str, branch: &str, head: &str, base: &str) -> Outcome<String> {
    let number = pr["number"].as_u64().ok_or("draft_unconfirmed")?;
    let url = format!("https://github.com/{repo}/pull/{number}");
    if pr["html_url"] != url
        || pr["draft"] != true
        || pr["state"] != "open"
        || pr["head"]["sha"] != head
        || pr["head"]["ref"] != branch
        || pr["head"]["repo"]["full_name"] != repo
        || pr["base"]["ref"] != base
        || pr["base"]["repo"]["full_name"] != repo
    {
        return Err("draft_unconfirmed".into());
    }
    Ok(url)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn only_selected_content_can_enter_commit() {
        let tmp = tempfile::tempdir().unwrap();
        let root = tmp.path();
        git(root, &["init", "-b", "topic"]).unwrap();
        git(root, &["config", "user.name", "Example Author"]).unwrap();
        git(root, &["config", "user.email", "test@example.invalid"]).unwrap();
        git(root, &["commit", "--allow-empty", "-m", "base"]).unwrap();
        let base = git(root, &["rev-parse", "HEAD"]).unwrap();
        git(
            root,
            &[
                "remote",
                "add",
                "origin",
                "https://github.com/example/project.git",
            ],
        )
        .unwrap();
        preflight(root, Some("example/project")).unwrap();
        assert!(preflight(root, Some("other/project")).is_err());
        let approved = "approved text\n";
        let files = BTreeMap::from([("one.md".into(), format!("{:x}", Sha256::digest(approved)))]);
        std::fs::write(root.join("one.md"), "changed\n").unwrap();
        assert!(commit(root, "topic", &base, &files, "test").is_err());
        std::fs::write(root.join("one.md"), approved).unwrap();
        std::fs::write(root.join("other.md"), "unrelated\n").unwrap();
        git(root, &["add", "--", "other.md"]).unwrap();
        assert_eq!(
            commit(root, "topic", &base, &files, "test").unwrap_err(),
            "dirty_index"
        );
        assert_eq!(
            git(root, &["diff", "--cached", "--name-only"]).unwrap(),
            "other.md"
        );
        git(root, &["restore", "--staged", "other.md"]).unwrap();
        let sha = commit(root, "topic", &base, &files, "test").unwrap();
        assert_eq!(git(root, &["rev-parse", "HEAD"]).unwrap(), sha);
        assert_eq!(git(root, &["rev-parse", "HEAD^"]).unwrap(), base);
        assert_eq!(
            git(root, &["ls-tree", "--name-only", "HEAD"]).unwrap(),
            "one.md"
        );
        assert!(commit(root, "topic", &base, &files, "test").is_err());
        git(
            root,
            &[
                "config",
                "url.https://example.invalid/.insteadOf",
                "https://github.com/",
            ],
        )
        .unwrap();
        assert!(preflight(root, Some("example/project")).is_err());
    }

    #[test]
    fn draft_receipt_requires_same_repo_revision_and_open_draft() {
        let mut pr = json!({"html_url":"https://github.com/example/project/pull/42","number":42,"draft":true,"state":"open",
            "base":{"ref":"main","repo":{"full_name":"example/project"}},
            "head":{"ref":"topic","sha":"abc","repo":{"full_name":"example/project"}}});
        let verify = |x: &Value| confirm_draft(x, "example/project", "topic", "abc", "main");
        assert!(verify(&pr).is_ok());
        pr["head"]["sha"] = json!("bad");
        assert!(verify(&pr).is_err());
        pr["head"]["sha"] = json!("abc");
        pr["draft"] = json!(false);
        assert!(verify(&pr).is_err());
        pr["draft"] = json!(true);
        pr["head"]["repo"]["full_name"] = json!("fork/project");
        assert!(verify(&pr).is_err());
    }
}
