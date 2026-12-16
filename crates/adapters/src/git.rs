//! Git operations on explicitly selected, trusted local repositories. Never
//! promotes a network remote or a value from a ticket into an executable.
use crate::process::{exchange, read_limited};
use serde_json::{Value, json};
use sha2::{Digest, Sha256};
use std::{
    path::{Path, PathBuf},
    process::Command,
    sync::atomic::AtomicBool,
};
type Outcome<T> = Result<T, String>;

pub(crate) fn command(root: &Path, args: &[&str]) -> Outcome<Command> {
    #[cfg(windows)]
    let binary = PathBuf::from(std::env::var_os("ProgramFiles").ok_or("git_unavailable")?)
        .join("Git/cmd/git.exe");
    #[cfg(not(windows))]
    let binary = PathBuf::from("/usr/bin/git");
    let mut command = Command::new(binary);
    command.current_dir(root).env_clear();
    for var in ["SystemRoot", "WINDIR", "TEMP", "TMP"] {
        if let Some(value) = std::env::var_os(var) {
            command.env(var, value);
        }
    }
    let empty = if cfg!(windows) { "NUL" } else { "/dev/null" };
    command
        .env("GIT_CONFIG_NOSYSTEM", "1")
        .env("GIT_CONFIG_GLOBAL", empty)
        .env("GIT_TERMINAL_PROMPT", "0")
        .env(
            "GIT_ALLOW_PROTOCOL",
            if args.first() == Some(&"push") {
                "file"
            } else {
                ""
            },
        )
        .env("GIT_NO_LAZY_FETCH", "1")
        .env("GIT_NO_REPLACE_OBJECTS", "1")
        .env("LC_ALL", "C")
        .args([
            "--no-optional-locks",
            "-c",
            &format!("core.hooksPath={empty}"),
            "-c",
            "core.fsmonitor=false",
            "-c",
            "user.useConfigOnly=true",
            "-c",
            "core.symlinks=false",
            "-c",
            "submodule.recurse=false",
        ])
        .args(args);
    Ok(command)
}

fn git(root: &Path, args: &[&str]) -> Outcome<String> {
    raw(root, args).map(|s| s.trim_end().to_owned())
}
fn raw(root: &Path, args: &[&str]) -> Outcome<String> {
    exchange(
        &mut command(root, args)?,
        &AtomicBool::new(false),
        |stdin, out| {
            drop(stdin);
            read_limited(out)
        },
    )
}

fn local(root: &Path) -> Outcome<PathBuf> {
    if !root.is_absolute() || (cfg!(windows) && root.to_string_lossy().starts_with(['\\', '/'])) {
        return Err("select_absolute_local_directory".into());
    }
    for ancestor in root.ancestors() {
        let info = ancestor
            .symlink_metadata()
            .map_err(|_| "directory_unavailable")?;
        if info.is_symlink() {
            return Err("linked_directory".into());
        }
        #[cfg(windows)]
        {
            use std::os::windows::fs::MetadataExt;
            if info.file_attributes() & 0x400 != 0 {
                return Err("linked_directory".into());
            }
        }
    }
    let resolved = root.canonicalize().map_err(|_| "directory_unavailable")?;
    if !resolved.is_dir() || resolved.to_string_lossy().starts_with(r"\\?\UNC\") {
        return Err("select_local_directory".into());
    }
    Ok(resolved)
}

pub(crate) fn check_root(root: &Path) -> Outcome<()> {
    let path = local(root)?;
    let actual = git(root, &["rev-parse", "--show-toplevel"])?;
    if Path::new(&actual)
        .canonicalize()
        .map_err(|_| "unavailable")?
        != path
    {
        return Err("select_repository_root".into());
    }
    check_config(root)
}

fn check_config(root: &Path) -> Outcome<()> {
    let config = git(
        root,
        &[
            "config",
            "--local",
            "--no-includes",
            "--name-only",
            "--list",
        ],
    )?;
    for line in config.lines() {
        let key = line.to_ascii_lowercase();
        if [
            "filter.",
            "include.",
            "includeif.",
            "url.",
            "diff.",
            "merge.",
            "alias.",
            "protocol.",
            "extensions.worktreeconfig",
            "core.sshcommand",
            "core.alternaterefscommand",
            "core.hookspath",
            "gpg.",
            "commit.gpgsign",
        ]
        .iter()
        .any(|prefix| key.starts_with(prefix))
            || key.ends_with(".receivepack")
            || key.ends_with(".uploadpack")
        {
            return Err("repository_requires_manual_review".into());
        }
    }
    Ok(())
}
fn clean(root: &Path) -> Outcome<bool> {
    Ok(git(root, &["status", "--porcelain", "--ignore-submodules=all"])?.is_empty())
}
fn common_dir(root: &Path) -> Outcome<PathBuf> {
    let path = git(
        root,
        &["rev-parse", "--path-format=absolute", "--git-common-dir"],
    )?;
    local(Path::new(&path))
}

/// Pin the selected local repository, branch, remote configuration, and
/// worktree parent. No remote is contacted or returned to the caller.
pub fn target(root: &Path, parent: &Path) -> Outcome<(String, String)> {
    check_root(root)?;
    let repository = common_dir(root)?;
    let parent = local(parent)?;
    if parent.starts_with(local(root)?) {
        return Err("separate_worktree_root_required".into());
    }
    let branch = git(root, &["branch", "--show-current"])?;
    if branch.is_empty() {
        return Err("choose_a_base_branch".into());
    }
    let remotes = git(root, &["remote", "-v"])?;
    let hooks = repository.join("hooks");
    if hooks.try_exists().map_err(|_| "check repository hooks")? {
        for item in std::fs::read_dir(hooks).map_err(|_| "check repository hooks")? {
            if !item
                .map_err(|_| "check repository hooks")?
                .file_name()
                .to_string_lossy()
                .ends_with(".sample")
            {
                return Err("repository hooks require manual handoff".into());
            }
        }
    }
    let name = git(root, &["config", "--local", "--get", "user.name"])
        .map_err(|_| "repository-local user.name required")?;
    let email = git(root, &["config", "--local", "--get", "user.email"])
        .map_err(|_| "repository-local user.email required")?;
    if name.trim().is_empty() || email.trim().is_empty() {
        return Err("repository Git identity required".into());
    }
    let id = Sha256::digest(
        serde_json::to_vec(&(repository, parent, branch, remotes, name, email))
            .map_err(|_| "invalid_path")?,
    );
    Ok((head(root, "HEAD")?, format!("{id:x}")))
}

pub fn available(root: &Path, parent: &Path, issue: u64) -> Outcome<()> {
    if issue == 0
        || parent
            .join(format!("ticket-{issue}"))
            .try_exists()
            .map_err(|_| "inaccessible")?
        || !git(
            root,
            &[
                "for-each-ref",
                "--format=%(objectname)",
                &format!("refs/heads/desk/ticket-{issue}"),
            ],
        )?
        .is_empty()
    {
        return Err("existing_ticket_or_worktree".into());
    }
    Ok(())
}

/// Only public metadata. URLs can contain credentials, so return fingerprints.
pub fn inspect(root: &Path) -> Outcome<Value> {
    check_root(root)?;
    let head = git(root, &["rev-parse", "--verify", "HEAD"])?;
    let branch = git(root, &["branch", "--show-current"])?;
    let remotes = git(root, &["remote"])?;
    let mut fingerprints = vec![];
    for name in remotes.lines().take(32) {
        if name.starts_with('-') {
            return Err("invalid_remote".into());
        }
        let url = git(root, &["remote", "get-url", name])?;
        fingerprints.push(format!("{:x}", Sha256::digest(url.as_bytes())));
    }
    Ok(
        json!({"branch":branch,"head":head,"dirty":!clean(root)?,"remotes":fingerprints,"instructions":root.join("AGENTS.md").is_file(),"writeAccess":"unverified"}),
    )
}

/// An approved local-only ticket. Create only after the application has
/// checked actor, ticket, worktree parent, repository instructions and base.
pub struct Ticket {
    root: PathBuf,
    worktree: PathBuf,
    branch: String,
    base: String,
    issue: u64,
}

fn head(root: &Path, name: &str) -> Outcome<String> {
    git(
        root,
        &[
            "rev-parse",
            "--verify",
            "--end-of-options",
            &format!("{name}^{{commit}}"),
        ],
    )
}

impl Ticket {
    pub fn reopen(root: &Path, parent: &Path, issue: u64, base: &str) -> Outcome<Self> {
        check_root(root)?;
        let worktree = parent.join(format!("ticket-{issue}"));
        check_root(&worktree)?;
        if local(root)? == local(&worktree)? || common_dir(root)? != common_dir(&worktree)? {
            return Err("worktree_mismatch".into());
        }
        let ticket = Self {
            root: root.into(),
            worktree,
            branch: format!("desk/ticket-{issue}"),
            base: base.into(),
            issue,
        };
        ticket.current()?;
        Ok(ticket)
    }

    pub fn staged(&self, file: &str) -> Outcome<(String, String)> {
        let tree = self.tree()?;
        if self.current()? != self.base
            || git(
                &self.worktree,
                &[
                    "diff",
                    "--no-ext-diff",
                    "--no-textconv",
                    "--name-only",
                    "-z",
                    &self.base,
                    &tree,
                ],
            )? != format!("{file}\0")
            || !git(
                &self.worktree,
                &[
                    "diff",
                    "--no-ext-diff",
                    "--no-textconv",
                    "--name-only",
                    "-z",
                ],
            )?
            .is_empty()
        {
            return Err("stage exactly one tracked change and review it again".into());
        }
        let diff = raw(
            &self.worktree,
            &[
                "diff",
                "--no-ext-diff",
                "--no-textconv",
                "--binary",
                &self.base,
                &tree,
            ],
        )?;
        if diff.is_empty()
            || diff.contains("GIT binary patch")
            || self.tree()? != tree
            || diff.chars().any(|c| {
                (c.is_control() && !matches!(c, '\n' | '\r' | '\t'))
                    || matches!(c,'\u{202a}'..='\u{202e}'|'\u{2066}'..='\u{2069}')
            })
        {
            return Err("unsupported or stale diff".into());
        }
        Ok((tree, diff))
    }

    pub fn reconcile(&self, tree: &str) -> Outcome<Option<String>> {
        let revision = self.current()?;
        if revision == self.base {
            return Ok(None);
        }
        let actual = git(
            &self.worktree,
            &["show", "--no-patch", "--format=%P%n%T%n%s", &revision],
        )?;
        if actual != format!("{}\n{}\nResolve ticket #{}", self.base, tree, self.issue) {
            return Err("unexpected_commit".into());
        }
        Ok(Some(revision))
    }
    pub fn checkout(root: &Path, parent: &Path, issue: u64, base: &str) -> Outcome<Self> {
        check_root(root)?;
        if issue == 0 || head(root, "HEAD")? != base {
            return Err("stale_target".into());
        }
        if local(parent)?.starts_with(local(root)?) {
            return Err("separate_worktree_root_required".into());
        }
        let branch = format!("desk/ticket-{issue}");
        let worktree = parent.join(format!("ticket-{issue}"));
        if worktree.try_exists().map_err(|_| "inaccessible")? {
            return Err("existing_worktree".into());
        }
        // Creating the branch without -B is the repository's exclusive claim.
        git(
            root,
            &[
                "worktree",
                "add",
                "-b",
                &branch,
                worktree.to_str().ok_or("invalid_path")?,
                base,
            ],
        )?;
        Ok(Self {
            root: root.to_owned(),
            worktree,
            branch,
            base: base.into(),
            issue,
        })
    }
    pub fn worktree(&self) -> &Path {
        &self.worktree
    }
    fn current(&self) -> Outcome<String> {
        check_root(&self.worktree)?;
        if head(&self.root, "HEAD")? != self.base
            || git(&self.worktree, &["branch", "--show-current"])? != self.branch
        {
            return Err("stale_target".into());
        }
        head(&self.worktree, "HEAD")
    }
    /// Only existing tracked, simple root-level files are eligible.
    pub fn stage(&self, file: &str) -> Outcome<String> {
        if self.current()? != self.base
            || file.len() > 128
            || !file.starts_with(|c: char| c.is_ascii_alphanumeric())
            || !file
                .chars()
                .all(|c| c.is_ascii_alphanumeric() || matches!(c, '.' | '-' | '_'))
            || file.ends_with('.')
            || !self
                .worktree
                .join(file)
                .symlink_metadata()
                .is_ok_and(|m| m.is_file())
        {
            return Err("unsupported_file".into());
        }
        let tracked = git(&self.worktree, &["ls-tree", &self.base, "--", file])?;
        if !tracked.starts_with("100644 blob ") && !tracked.starts_with("100755 blob ") {
            return Err("tracked text file required".into());
        }
        git(&self.worktree, &["add", "-u", "--", file])?;
        self.diff()
    }
    pub fn diff(&self) -> Outcome<String> {
        git(
            &self.worktree,
            &[
                "diff",
                "--no-ext-diff",
                "--no-textconv",
                "--cached",
                "--binary",
                "HEAD",
            ],
        )
    }
    pub fn tree(&self) -> Outcome<String> {
        git(&self.worktree, &["write-tree"])
    }
    pub fn commit(&self, reviewed_tree: &str, checks_passed: bool) -> Outcome<String> {
        if !checks_passed
            || self.current()? != self.base
            || reviewed_tree != self.tree()?
            || self.diff()?.is_empty()
        {
            return Err("review_required".into());
        }
        // Commit the immutable, reviewed tree. A concurrent index edit can
        // never silently enter this commit. Update only the pinned branch,
        // conditional on it still pointing to the expected base.
        let created = git(
            &self.worktree,
            &[
                "commit-tree",
                reviewed_tree,
                "-p",
                &self.base,
                "-m",
                &format!("Resolve ticket #{}", self.issue),
            ],
        )?;
        git(
            &self.worktree,
            &[
                "update-ref",
                &format!("refs/heads/{}", self.branch),
                &created,
                &self.base,
            ],
        )?;
        let revision = self.current()?;
        if revision != created
            || git(&self.worktree, &["rev-parse", "HEAD^{tree}"])? != reviewed_tree
        {
            return Err("reconcile".into());
        }
        Ok(revision)
    }
    /// Only explicitly selected *local bare* remotes. A missing branch may
    /// be created, a mismatched one is never overwritten.
    pub fn deliver_local(&self, bare: &Path, approved_head: &str) -> Outcome<()> {
        local(bare)?;
        if git(bare, &["rev-parse", "--is-bare-repository"])? != "true" {
            return Err("local_bare_only".into());
        }
        check_config(bare)?;
        if self.current()? != approved_head
            || approved_head == self.base
            || !clean(&self.worktree)?
            || head(bare, "HEAD")? != self.base
        {
            return Err("stale_target".into());
        }
        let reference = format!("refs/heads/{}", self.branch);
        let existing = git(
            bare,
            &["for-each-ref", "--format=%(objectname)", &reference],
        )?;
        if !existing.is_empty() {
            return if existing == approved_head {
                Ok(())
            } else {
                Err("conflict".into())
            };
        }
        let path = bare.to_str().ok_or("invalid_path")?;
        git(
            &self.worktree,
            &[
                "push",
                "--no-follow-tags",
                "--",
                path,
                &format!("{approved_head}:{reference}"),
            ],
        )
        .map_err(|_| "reconcile")?;
        if head(bare, &reference)? != approved_head {
            return Err("reconcile".into());
        }
        Ok(())
    }
    pub fn draft(&self, registry: &mut impl DraftRegistry, approved_head: &str) -> Outcome<String> {
        if self.current()? != approved_head || approved_head == self.base {
            return Err("stale_target".into());
        }
        if let Some(receipt) = registry.find(&self.branch, approved_head)? {
            return Ok(receipt);
        }
        if let Err(reason) = registry.create(self.issue, &self.branch, approved_head) {
            if reason == "denied" {
                return Err(reason);
            }
            return registry
                .find(&self.branch, approved_head)?
                .ok_or("reconcile".into());
        }
        registry
            .find(&self.branch, approved_head)?
            .ok_or("reconcile".into())
    }
}

/// A registry must reject an existing branch at a different revision.
/// Its identity and scope are pinned when the application creates it.
pub trait DraftRegistry {
    fn find(&self, branch: &str, head: &str) -> Outcome<Option<String>>;
    fn create(&mut self, issue: u64, branch: &str, head: &str) -> Outcome<()>;
}
