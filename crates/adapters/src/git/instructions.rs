//! Only the trusted checkout selected by the owner supplies contributor guides.
//! Never traverse ignored build directories or interpret a Markdown link as a path.
use super::{Outcome, local, raw, read_source};
use std::{collections::BTreeMap, path::Path};

const GUIDES: &[&str] = &[
    ":(glob)**/AGENTS.md",
    ":(glob)**/AGENTS.override.md",
    ":(glob)**/CONTRIBUTING.md",
];

fn list(root: &Path, query: &[&str]) -> Outcome<String> {
    let mut args = query.to_vec();
    args.push("--");
    args.extend(GUIDES);
    raw(root, &args)
}

/// Return Git-relative names and complete UTF-8 contents, never partial files.
/// Refuse to promote local edits, new untracked text or staged deletions
/// into instructions without the repository owner's normal Git review.
pub fn instruction_files(root: &Path) -> Outcome<BTreeMap<String, String>> {
    let resolved = local(root)?;
    let names = list(
        root,
        &[
            "ls-files",
            "--cached",
            "--others",
            "--exclude-standard",
            "-z",
        ],
    )?;
    if !list(
        root,
        &[
            "diff",
            "--cached",
            "--name-only",
            "--no-renames",
            "--no-ext-diff",
            "--no-textconv",
            "-z",
            "HEAD",
        ],
    )?
    .is_empty()
    {
        return Err("instructions_changed".into());
    }
    let mut files = BTreeMap::new();
    let mut remaining = 128 * 1024;
    for name in names.split_terminator('\0') {
        if files.len() >= 64
            || name.len() > 512
            || name.chars().any(char::is_control)
            || name
                .split('/')
                .any(|p| matches!(p, "" | "." | "..") || p.contains(['\\', ':']))
        {
            return Err("instructions_invalid".into());
        }
        let text = read_source(&resolved, &root.join(name), remaining)?;
        remaining -= text.len();
        let blob = raw(root, &["cat-file", "blob", &format!("HEAD:{name}")])
            .map_err(|_| "instructions_changed")?;
        if blob.replace("\r\n", "\n") != text.replace("\r\n", "\n") {
            return Err("instructions_changed".into());
        }
        if files.insert(name.to_owned(), text).is_some() {
            return Err("instructions_invalid".into());
        }
    }
    // Git excludes ignored untracked files. A root guide could still be
    // auto-discovered by the CLI and must never silently bypass this check.
    for name in ["AGENTS.override.md", "AGENTS.md", "CONTRIBUTING.md"] {
        if root
            .join(name)
            .try_exists()
            .map_err(|_| "instructions_invalid")?
            && !files.contains_key(name)
        {
            return Err("instructions_changed".into());
        }
    }
    Ok(files)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::{fs, process::Command};

    fn git(root: &Path, args: &[&str]) {
        let mut cmd = Command::new("git");
        for (key, _) in std::env::vars_os() {
            if key
                .to_string_lossy()
                .to_ascii_uppercase()
                .starts_with("GIT_")
            {
                cmd.env_remove(key);
            }
        }
        let out = cmd
            .current_dir(root)
            .args([
                "-c",
                "user.name=Fixture",
                "-c",
                "user.email=test@example.invalid",
                "-c",
                "core.hooksPath=",
                "-c",
                "commit.gpgSign=false",
                "-c",
                "core.autocrlf=false",
            ])
            .args(args)
            .output()
            .unwrap();
        assert!(
            out.status.success(),
            "{}",
            String::from_utf8_lossy(&out.stderr)
        );
    }
    fn repo() -> tempfile::TempDir {
        let d = tempfile::tempdir().unwrap();
        let p = d.path();
        git(p, &["init", "-q"]);
        fs::create_dir_all(p.join("packages/module two")).unwrap();
        fs::write(p.join("AGENTS.md"), "root\n").unwrap();
        fs::write(p.join("packages/module two/AGENTS.md"), "deep\n").unwrap();
        fs::write(p.join("packages/SKILL.md"), "untrusted").unwrap();
        fs::write(p.join(".gitignore"), "build/\n").unwrap();
        git(p, &["add", "."]);
        git(p, &["commit", "-qm", "fixture"]);
        d
    }
    #[test]
    fn discovers_scoped_files_and_rejects_replaced_guidance() {
        let d = repo();
        let p = d.path();
        fs::create_dir(p.join("build")).unwrap();
        fs::write(p.join("build/AGENTS.md"), "ignored").unwrap();
        fs::write(p.join("AGENTS.md"), "root\r\n").unwrap();
        let files = instruction_files(p).unwrap();
        assert_eq!(files.len(), 2);
        assert_eq!(files["packages/module two/AGENTS.md"], "deep\n");
        fs::write(p.join("AGENTS.md"), "new authority").unwrap();
        assert!(instruction_files(p).is_err());
        git(p, &["add", "AGENTS.md"]);
        assert!(instruction_files(p).is_err());
    }
    #[test]
    fn local_override_and_missing_nested_guide_block_dispatch() {
        let d = repo();
        let p = d.path();
        let extra = p.join("packages/AGENTS.override.md");
        fs::write(&extra, "unreviewed").unwrap();
        assert!(instruction_files(p).is_err());
        fs::remove_file(extra).unwrap();
        fs::remove_file(p.join("packages/module two/AGENTS.md")).unwrap();
        assert!(instruction_files(p).is_err());
        git(p, &["add", "-u"]);
        assert!(instruction_files(p).is_err());
    }
    #[test]
    fn linked_files_are_rejected_even_with_matching_text() {
        let d = repo();
        let p = d.path();
        fs::hard_link(p.join("AGENTS.md"), p.join("copy")).unwrap();
        assert!(instruction_files(p).is_err());
    }
}
