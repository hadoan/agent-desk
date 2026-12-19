//! The optional source repository of a workspace. The owner links a local Git
//! repository, and its committed root AGENTS.md and CLAUDE.md files open every
//! agent's input as their first requirement.
use crate::{Answer, coding::Guides, err, knowledge};
use std::fs;
use std::io::{Read, Write};
use std::path::Path;
use std::sync::OnceLock;

pub(super) const FILE: &str = "repository";
pub(crate) const UNUSABLE: &str = "workspace repository unusable";
const LIMIT: usize = 1024;

#[derive(Clone, Debug, Default)]
struct Linked {
    names: Vec<String>,
    block: String,
}

/// The link as it was when the workspace was loaded. Never persisted with it.
#[derive(Clone, Debug, Default)]
pub(super) struct Repository {
    path: String,
    unreadable: bool,
    // Git runs only when a command needs the guides, at most once per load.
    linked: OnceLock<Result<Linked, &'static str>>,
}

fn pointer(dir: &Path) -> Option<String> {
    let path = dir.join(FILE);
    knowledge::regular(dir).ok()?;
    knowledge::regular(&path).ok()?;
    let mut text = String::new();
    fs::File::open(path)
        .ok()?
        .take(LIMIT as u64 + 1)
        .read_to_string(&mut text)
        .ok()?;
    let text = text.trim_start_matches('\u{feff}').trim();
    (text.len() <= LIMIT && !text.chars().any(char::is_control)).then(|| text.to_owned())
}

fn load(path: &str) -> Result<Linked, &'static str> {
    let root = Path::new(path);
    adapters::git::repository_root(root).map_err(|_| "unavailable")?;
    let files = adapters::git::root_instruction_files(root).map_err(|why| {
        if why == "instructions_changed" {
            "uncommitted"
        } else {
            "invalid"
        }
    })?;
    let guides = Guides::select(files).map_err(|_| "sensitive")?;
    Ok(Linked {
        names: guides.names(),
        block: guides.linked(),
    })
}

impl Repository {
    pub(super) fn read(dir: &Path) -> Self {
        if matches!(fs::symlink_metadata(dir.join(FILE)), Err(e) if e.kind() == std::io::ErrorKind::NotFound)
        {
            return Self::default();
        }
        match pointer(dir) {
            Some(path) => Self {
                path,
                ..Default::default()
            },
            None => Self {
                unreadable: true,
                ..Default::default()
            },
        }
    }

    pub(super) fn path(&self) -> &str {
        &self.path
    }

    fn linked(&self) -> Result<Option<&Linked>, &'static str> {
        if self.unreadable {
            return Err("unavailable");
        }
        if self.path.is_empty() {
            return Ok(None);
        }
        match self.linked.get_or_init(|| load(&self.path)) {
            Ok(linked) => Ok(Some(linked)),
            Err(problem) => Err(problem),
        }
    }

    /// The block that opens an agent's input. A linked repository that cannot
    /// be read stops the run, so no agent works without its first requirement.
    pub(super) fn prompt(&self) -> Answer<String> {
        match self.linked() {
            Ok(linked) => Ok(linked.map(|l| l.block.clone()).unwrap_or_default()),
            Err(_) => Err(UNUSABLE.into()),
        }
    }

    /// Supplied guide names and the reason none can be supplied.
    pub(super) fn guides(&self) -> (Vec<String>, &'static str) {
        match self.linked() {
            Ok(linked) => (linked.map(|l| l.names.clone()).unwrap_or_default(), ""),
            Err(problem) => (Vec::new(), problem),
        }
    }
}

/// Accept only the top folder of a local repository outside the data directory.
/// An empty path removes the link.
pub(super) fn check(data: &Path, path: &str) -> Answer<()> {
    if path.is_empty() {
        return Ok(());
    }
    if path.len() > LIMIT || path.chars().any(char::is_control) {
        return Err(UNUSABLE.into());
    }
    let root = Path::new(path);
    adapters::git::repository_root(root).map_err(|_| UNUSABLE)?;
    let (data, root) = (
        data.canonicalize().map_err(err)?,
        root.canonicalize().map_err(err)?,
    );
    if root.starts_with(&data) || data.starts_with(&root) {
        return Err(UNUSABLE.into());
    }
    Ok(())
}

pub(super) fn write(dir: &Path, path: &str) -> Answer<()> {
    let target = dir.join(FILE);
    if path.is_empty() {
        return match fs::remove_file(target) {
            Err(e) if e.kind() != std::io::ErrorKind::NotFound => Err(err(e)),
            _ => Ok(()),
        };
    }
    fs::create_dir_all(dir).map_err(err)?;
    knowledge::regular(dir)?;
    let temporary = dir.join(format!("{FILE}.{}.tmp", uuid::Uuid::new_v4()));
    let written = (|| {
        let mut file = fs::File::options()
            .write(true)
            .create_new(true)
            .open(&temporary)?;
        file.write_all(path.as_bytes())?;
        file.sync_all()?;
        fs::rename(&temporary, &target)
    })();
    if written.is_err() {
        let _ = fs::remove_file(&temporary);
    }
    written.map_err(err)
}
