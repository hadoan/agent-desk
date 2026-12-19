//! Git operations on explicitly selected, trusted local repositories. Never
//! promotes a network remote or a value from a ticket into an executable.
use crate::process::{exchange, read_limited};
use serde_json::{Value, json};
use sha2::{Digest, Sha256};
use std::{
    collections::BTreeSet,
    fs::{File, OpenOptions},
    io::Read,
    path::{Path, PathBuf},
    process::Command,
    sync::atomic::AtomicBool,
};
type Outcome<T> = Result<T, String>;
mod instructions;
pub mod publication;
pub use instructions::{instruction_files, repository_root, root_instruction_files};
const MAX_PATHS: usize = 16;
const MAX_FILE_BYTES: usize = 1024 * 1024;
const MAX_TOTAL_BYTES: usize = 4 * MAX_FILE_BYTES;

/// One UTF-8 repository-relative path per line. Use literal pathspecs when
/// passing them to Git. In particular, never accept pathspec magic, Windows
/// drive syntax, NTFS streams, DOS devices, hidden names, or escaping links.
pub(crate) fn validate_path(path: &str) -> Outcome<()> {
    if path.len() > 240 || path.split('/').count() > 8 {
        return Err("path exceeds 240 bytes or 8 components".into());
    }
    for part in path.split('/') {
        let upper = part.to_uppercase();
        let stem = upper.split('.').next().unwrap_or_default().trim_end();
        let device = matches!(stem, "CON" | "AUX" | "PRN" | "NUL")
            || stem
                .strip_prefix("COM")
                .or_else(|| stem.strip_prefix("LPT"))
                .is_some_and(|tail| {
                    matches!(
                        tail,
                        "0" | "1" | "2" | "3" | "4" | "5" | "6" | "7" | "8" | "9" | "¹" | "²" | "³"
                    )
                });
        if part.len() > 128
            || !part.starts_with(|c: char| c.is_alphanumeric() || c == '_')
            || part.ends_with(['.', ' '])
            || !part
                .chars()
                .all(|c| c.is_alphanumeric() || matches!(c, '-' | '_' | '.' | ' '))
            || device
            || matches!(
                stem,
                "CREDENTIALS" | "SECRETS" | "ID_RSA" | "ID_ED25519" | "ID_ECDSA"
            )
            || ["KEY", "PEM", "PFX", "P12", "DB", "SQLITE", "SQLITE3", "ENV"]
                .contains(&upper.rsplit('.').next().unwrap_or_default())
        {
            return Err("unsupported or sensitive repository path".into());
        }
    }
    Ok(())
}
pub fn selection(input: &str) -> Outcome<Vec<&str>> {
    if input.is_empty() || input.len() > 4096 {
        return Err("select 1 to 16 text files".into());
    }
    let mut keys = BTreeSet::new();
    let mut paths = Vec::new();
    for name in input.lines() {
        validate_path(name)?;
        if paths.len() >= MAX_PATHS || !keys.insert(name.to_uppercase()) {
            return Err("select at most 16 distinct paths".into());
        }
        paths.push(name);
    }
    paths.sort_unstable();
    Ok(paths)
}

#[cfg(windows)]
fn ordinary(file: &File) -> Outcome<bool> {
    use std::os::windows::io::AsRawHandle;
    use windows_sys::Win32::Storage::FileSystem::{
        BY_HANDLE_FILE_INFORMATION, GetFileInformationByHandle,
    };
    let mut info = std::mem::MaybeUninit::<BY_HANDLE_FILE_INFORMATION>::uninit();
    // SAFETY: the File owns a live native handle for the duration of this
    // call and the destination has the layout required by Win32.
    if unsafe { GetFileInformationByHandle(file.as_raw_handle(), info.as_mut_ptr()) } == 0 {
        return Err("cannot verify file links".into());
    }
    // SAFETY: GetFileInformationByHandle initialized the structure on success.
    let info = unsafe { info.assume_init() };
    Ok(info.nNumberOfLinks == 1 && info.dwFileAttributes & 0x400 == 0)
}
#[cfg(unix)]
fn ordinary(file: &File) -> Outcome<bool> {
    use std::os::unix::fs::MetadataExt;
    let info = file.metadata().map_err(|_| "cannot verify file links")?;
    Ok(info.is_file() && info.nlink() == 1)
}
fn visible(text: &str) -> bool {
    !text.chars().any(|c|(c.is_control() && !matches!(c,'\n'|'\r'|'\t')) ||
        matches!(c,'\u{061c}'|'\u{200e}'|'\u{200f}'|'\u{202a}'..='\u{202e}'|'\u{2066}'..='\u{2069}'))
}
fn validate_sources(root: &Path, paths: &[&str]) -> Outcome<()> {
    let mut remaining = MAX_TOTAL_BYTES;
    let resolved = local(root)?;
    for name in paths {
        remaining -= read_source(&resolved, &root.join(name), MAX_FILE_BYTES.min(remaining))?.len();
    }
    Ok(())
}
fn read_source(resolved: &Path, path: &Path, limit: usize) -> Outcome<String> {
    let parent = path.parent().ok_or("invalid path")?;
    if !local(parent)?.starts_with(resolved) || !path.symlink_metadata().is_ok_and(|m| m.is_file())
    {
        return Err("ordinary worktree files only".into());
    }
    let mut options = OpenOptions::new();
    options.read(true);
    #[cfg(windows)]
    {
        use std::os::windows::fs::OpenOptionsExt;
        options.custom_flags(0x00200000).share_mode(1);
    }
    let file = options.open(path).map_err(|_| "file unavailable")?;
    if !ordinary(&file)? {
        return Err("linked file rejected".into());
    }
    let mut text = String::new();
    file.take(limit as u64 + 1)
        .read_to_string(&mut text)
        .map_err(|_| "UTF-8 text files only")?;
    if text.len() > limit || !visible(&text) || text.contains("PRIVATE KEY-----") {
        return Err("oversized, binary, hidden or sensitive content".into());
    }
    Ok(text)
}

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
pub(crate) fn raw(root: &Path, args: &[&str]) -> Outcome<String> {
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
    reject_custom_commands(&config, false)
}

fn reject_custom_commands(config: &str, publication: bool) -> Outcome<()> {
    for line in config.lines() {
        let key = line.to_ascii_lowercase();
        if publication && matches!(key.as_str(), "core.hookspath" | "extensions.worktreeconfig") {
            // Publication checks the effective worktree config and hook paths separately.
            continue;
        }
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

    /// Enumerate candidate paths only. Selection never follows automatically.
    pub fn changes(&self) -> Outcome<Value> {
        if self.current()? != self.base {
            return Err("stale_target".into());
        }
        let rows = raw(
            &self.worktree,
            &[
                "status",
                "--porcelain=v1",
                "-z",
                "--no-renames",
                "--untracked-files=all",
            ],
        )?;
        let mut files = vec![];
        let mut unsupported = 0;
        for (i, row) in rows.split_terminator('\0').enumerate() {
            if i >= 256 {
                return Err("too many changes to inspect safely".into());
            }
            let path = row.get(3..).ok_or("invalid status")?;
            let code = row.get(..2).ok_or("invalid status")?;
            if validate_path(path).is_err()
                || !matches!(code, "??" | " M" | "M " | "MM" | "A " | "AM")
            {
                unsupported += 1;
                continue;
            }
            files.push(
                json!({"path":path,"kind":if code.starts_with(['?','A']){"added"}else{"modified"},
                "staged":code.starts_with(['M','A'])}),
            );
        }
        Ok(json!({"files":files,"unsupported":unsupported}))
    }

    fn changed(&self, tree: &str) -> Outcome<Vec<String>> {
        let raw = raw(
            &self.worktree,
            &[
                "diff",
                "--no-renames",
                "--no-ext-diff",
                "--no-textconv",
                "--name-only",
                "-z",
                &self.base,
                tree,
            ],
        )?;
        let mut paths = raw
            .split_terminator('\0')
            .map(String::from)
            .collect::<Vec<_>>();
        paths.sort_unstable();
        Ok(paths)
    }

    fn dirty(&self, paths: &[&str]) -> Outcome<bool> {
        let mut args = vec![
            "--literal-pathspecs",
            "diff",
            "--no-ext-diff",
            "--no-textconv",
            "--name-only",
            "-z",
            "--",
        ];
        args.extend_from_slice(paths);
        Ok(!raw(&self.worktree, &args)?.is_empty())
    }

    pub fn staged(&self, file: &str) -> Outcome<(String, String)> {
        let paths = selection(file)?;
        validate_sources(&self.worktree, &paths)?;
        let tree = self.tree()?;
        if self.current()? != self.base || self.changed(&tree)? != paths || self.dirty(&paths)? {
            return Err("selected files changed or index includes unrelated files".into());
        }
        let diff = raw(
            &self.worktree,
            &[
                "diff",
                "--no-ext-diff",
                "--no-textconv",
                "--binary",
                "--no-renames",
                &self.base,
                &tree,
            ],
        )?;
        if diff.is_empty()
            || diff.contains("GIT binary patch")
            || self.tree()? != tree
            || !visible(&diff)
            || diff.contains("PRIVATE KEY-----")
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
    /// Stage only explicitly selected paths, preserving any unrelated index.
    pub fn stage(&self, file: &str) -> Outcome<String> {
        self.stage_selected(file, "").map(|(_, diff)| diff)
    }

    /// One exact edit in a newly created worktree. No glob or patch paths
    /// are accepted from the agent. Never execute the modified source.
    pub(crate) fn replace_once(&self, file: &str, find: &str, replacement: &str) -> Outcome<()> {
        use std::io::Write;
        validate_path(file)?;
        if self.current()? != self.base || !clean(&self.worktree)? {
            return Err("stale_target".into());
        }
        validate_sources(&self.worktree, &[file])?;
        let mut options = OpenOptions::new();
        options.read(true).write(true);
        #[cfg(windows)]
        {
            use std::os::windows::fs::OpenOptionsExt;
            options.custom_flags(0x00200000).share_mode(0);
        }
        let mut f = options
            .open(self.worktree.join(file))
            .map_err(|_| "unavailable")?;
        if !ordinary(&f)? {
            return Err("linked file rejected".into());
        }
        let mut text = String::new();
        (&mut f)
            .take(MAX_FILE_BYTES as u64 + 1)
            .read_to_string(&mut text)
            .map_err(|_| "read")?;
        if text.len() > MAX_FILE_BYTES
            || find.is_empty()
            || text.matches(find).count() != 1
            || find == replacement
        {
            return Err("edit context changed".into());
        }
        let after = text.replacen(find, replacement, 1);
        if after.len() > MAX_FILE_BYTES || !visible(&after) {
            return Err("invalid edit".into());
        }
        use std::io::Seek;
        f.rewind()
            .and_then(|_| f.write_all(after.as_bytes()))
            .and_then(|_| f.set_len(after.len() as u64))
            .and_then(|_| f.sync_all())
            .map_err(|_| "write")?;
        Ok(())
    }

    pub(crate) fn verify_change(
        &self,
        file: &str,
        expected: &str,
    ) -> Outcome<(String, Option<String>)> {
        validate_path(file)?;
        validate_sources(&self.worktree, &[file])?;
        if format!(
            "{:x}",
            Sha256::digest(raw(&self.worktree, &["show", &format!(":{file}")])?)
        ) != expected
        {
            return Err("unexpected file".into());
        }
        let tree = self.tree()?;
        if self.changed(&tree)? != [file] || self.dirty(&[file])? {
            return Err("unexpected tree".into());
        }
        let head = self.reconcile(&tree)?;
        Ok((tree, head))
    }

    pub fn stage_selected(&self, file: &str, previous: &str) -> Outcome<(String, String)> {
        let paths = selection(file)?;
        if self.current()? != self.base {
            return Err("stale_target".into());
        }
        validate_sources(&self.worktree, &paths)?;
        let tree = self.tree()?;
        let indexed = self.changed(&tree)?;
        if indexed.iter().any(|p| !paths.contains(&p.as_str()))
            || (!indexed.is_empty()
                && tree != previous
                && self.dirty(&indexed.iter().map(String::as_str).collect::<Vec<_>>())?)
        {
            return Err("inspect unrelated or partially staged edits before continuing".into());
        }
        let mut args = vec!["--literal-pathspecs", "ls-tree", "-z", &self.base, "--"];
        args.extend_from_slice(&paths);
        let entries = raw(&self.worktree, &args)?;
        for record in entries.split_terminator('\0') {
            if !record.starts_with("100644 blob ") && !record.starts_with("100755 blob ") {
                return Err("only ordinary files may be edited".into());
            }
        }
        let mut add = vec!["--literal-pathspecs", "add", "--"];
        add.extend_from_slice(&paths);
        if tree != self.tree()? {
            return Err("index changed".into());
        }
        git(&self.worktree, &add)?;
        self.staged(file)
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

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;

    #[test]
    fn path_boundaries() {
        assert_eq!(
            selection("src/main.rs\r\ndocs/đồ mới.md").unwrap(),
            ["docs/đồ mới.md", "src/main.rs"]
        );
        for name in [
            "",
            "../secret",
            "src/../../file",
            "assets\\file",
            "C:/test.md",
            "//host/a",
            "a//b",
            "a/b.",
            "a/b ",
            ".git/config",
            "a/.env",
            "a/private.pem",
            "src/credentials.json",
            "com1.md",
            "tmp/NUL.txt",
            ":(exclude)foo",
            "--all",
            "a/*.rs",
            "a.txt\nA.TXT",
            "a/b/c/d/e/f/g/h/i",
            "src/\u{202e}other",
        ] {
            assert!(selection(name).is_err(), "accepted {name}");
        }
        let too_many = (0..17)
            .map(|i| format!("file{i}"))
            .collect::<Vec<_>>()
            .join("\n");
        assert!(selection(&too_many).is_err());
    }
    #[test]
    fn only_ordinary_bounded_reviewable_files() {
        let dir = tempfile::tempdir().unwrap();
        let base = dir.path();
        fs::create_dir(base.join("src")).unwrap();
        let file = base.join("src/fixture.md");
        for bad in [
            b"bad\0data".as_slice(),
            b"\xff",
            b"-----BEGIN PRIVATE KEY-----",
        ] {
            fs::write(&file, bad).unwrap();
            assert!(validate_sources(base, &["src/fixture.md"]).is_err());
        }
        File::create(&file)
            .unwrap()
            .set_len(MAX_FILE_BYTES as u64 + 1)
            .unwrap();
        assert!(validate_sources(base, &["src/fixture.md"]).is_err());
        fs::write(&file, b"ordinary").unwrap();
        validate_sources(base, &["src/fixture.md"]).unwrap();
        fs::hard_link(&file, base.join("alias")).unwrap();
        assert!(validate_sources(base, &["src/fixture.md"]).is_err());
    }
}
