//! Optional GitHub adapter. This is intentionally outside desktop IPC.
//! The caller is responsible for durable grants, receipts and reconciliation.
pub mod handoff;
use crate::{
    git::DraftRegistry,
    process::{exchange, read_limited},
    tools::digest,
};
use serde_json::{Value, json};
use std::{
    collections::BTreeSet,
    io::Write,
    path::{Path, PathBuf},
    process::Command,
    sync::atomic::AtomicBool,
};
type Outcome<T> = Result<T, String>;

fn segment(value: &str) -> bool {
    !value.is_empty()
        && value.len() <= 100
        && value.starts_with(|c: char| c.is_ascii_alphanumeric())
        && value
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || matches!(c, '-' | '_' | '.'))
        && !value.contains("..")
}
fn sha(value: &str) -> bool {
    value.len() == 40 && value.chars().all(|c| c.is_ascii_hexdigit())
}

pub struct Connection {
    gh: PathBuf,
    hash: String,
    account: String,
}
impl Connection {
    /// Must be user initiated. Never searches for clients, changes the
    /// active account or inherits token overrides.
    pub fn connect(gh: &Path, hash: &str, account: &str) -> Outcome<Self> {
        if !gh.is_absolute()
            || gh.file_name().and_then(|v| v.to_str())
                != Some(if cfg!(windows) { "gh.exe" } else { "gh" })
            || !segment(account)
            || digest(gh)? != hash
        {
            return Err("invalid_connection".into());
        }
        let connection = Self {
            gh: gh.canonicalize().map_err(|_| "path")?,
            hash: hash.to_owned(),
            account: account.to_owned(),
        };
        connection.verify()?;
        Ok(connection)
    }
    fn api(&self, path: &str, payload: Option<Value>, select: &str) -> Outcome<Value> {
        if digest(&self.gh)? != self.hash {
            return Err("client_changed".into());
        }
        let dir = tempfile::tempdir().map_err(|_| "private_root")?;
        let mut command = Command::new(&self.gh);
        command.current_dir(dir.path()).env_clear();
        for key in [
            "SystemRoot",
            "HOME",
            "APPDATA",
            "LOCALAPPDATA",
            "USERPROFILE",
            "TEMP",
            "TMP",
        ] {
            if let Some(v) = std::env::var_os(key) {
                command.env(key, v);
            }
        }
        command
            .env("GH_PROMPT_DISABLED", "1")
            .env("GH_NO_UPDATE_NOTIFIER", "1")
            .env("GH_NO_EXTENSION_UPDATE_NOTIFIER", "1")
            .args([
                "api",
                "--hostname",
                "github.com",
                "--jq",
                select,
                "--method",
            ]);
        if payload.is_some() {
            command.args(["POST", "--input", "-"]);
        } else {
            command.arg("GET");
        }
        command.arg(path);
        let text = exchange(
            &mut command,
            &AtomicBool::new(false),
            move |mut stdin, stdout| {
                if let Some(body) = payload {
                    writeln!(stdin, "{body}").map_err(|_| "request")?
                }
                drop(stdin);
                read_limited(stdout)
            },
        )?;
        serde_json::from_str(&text).map_err(|_| "unexpected_response".into())
    }
    fn verify(&self) -> Outcome<()> {
        if self.api("user", None, "{login}")?["login"] != self.account {
            return Err("wrong_account".into());
        }
        Ok(())
    }
    pub fn repository(&self, owner: &str, name: &str) -> Outcome<Value> {
        if !segment(owner) || !segment(name) {
            return Err("invalid_repository".into());
        }
        self.verify()?;
        let mut repo = self.api(
            &format!("repos/{owner}/{name}"),
            None,
            "{id,full_name,private,default_branch,permissions,archived}",
        )?;
        let id = repository_id(&repo).ok_or("missing_id")?;
        if repo["full_name"] != format!("{owner}/{name}") {
            return Err("target_mismatch".into());
        }
        repo["id"] = Value::String(id);
        Ok(repo)
    }

    /// The caller must display truncation if the returned page contains 100
    /// items. An API error never means an absent ticket.
    pub fn open_work(&self, owner: &str, name: &str, page: u16) -> Outcome<Value> {
        self.repository(owner, name)?;
        if page == 0 {
            return Err("invalid_page".into());
        }
        self.api(
            &format!("repos/{owner}/{name}/issues?state=open&per_page=100&page={page}"),
            None,
            "[.[] | {number,title,state,is_pr:has(\"pull_request\"),updated_at}]",
        )
    }

    /// Personal private repositories only. Refuses incomplete inventory.
    /// No fallback creation after an inaccessible repository lookup.
    pub fn create_private(
        &self,
        name: &str,
        confirm: impl FnOnce(&Value) -> bool,
    ) -> Outcome<Value> {
        if !segment(name) {
            return Err("invalid_repository".into());
        }
        self.verify()?;
        let list = self.api(
            "user/repos?affiliation=owner&per_page=100",
            None,
            "[.[]|.name]",
        )?;
        let names = list.as_array().ok_or("inventory")?;
        if names.len() >= 100
            || names
                .iter()
                .any(|entry| entry.as_str().is_none_or(|v| v.eq_ignore_ascii_case(name)))
        {
            return Err("inventory_conflict".into());
        }
        let target = format!("{}/{name}", self.account);
        let payload = json!({"name":name,"private":true,"auto_init":false});
        if !confirm(&json!({"action":"create_private","target":target,"body":payload})) {
            return Err("denied".into());
        }
        self.verify()?;
        let created = self
            .api(
                "user/repos",
                Some(payload),
                "{id:(.id|tostring),full_name,private}",
            )
            .map_err(|_| "reconcile")?;
        if created["private"] != true || created["full_name"] != target {
            return Err("reconcile".into());
        }
        Ok(created)
    }

    pub fn drafts<'a, F: FnMut(&Value) -> bool>(
        &'a self,
        owner: &str,
        name: &str,
        base_sha: &str,
        confirm: F,
    ) -> Outcome<Drafts<'a, F>> {
        let repo = self.repository(owner, name)?;
        let base = repo["default_branch"].as_str().ok_or("missing_base")?;
        if !segment(base)
            || !sha(base_sha)
            || repo["permissions"]["push"] != true
            || repo["archived"] != false
        {
            return Err("target_denied".into());
        }
        Ok(Drafts {
            client: self,
            owner: owner.to_owned(),
            name: name.to_owned(),
            id: repo["id"].as_str().ok_or("missing_id")?.to_owned(),
            base: base.to_owned(),
            base_sha: base_sha.into(),
            confirm,
            attempted: BTreeSet::new(),
        })
    }
}

pub struct Drafts<'a, F> {
    client: &'a Connection,
    owner: String,
    name: String,
    id: String,
    base: String,
    base_sha: String,
    confirm: F,
    // A caller must also persist its intent before submitting. Retain the
    // session fence even if a later listing temporarily omits the draft.
    attempted: BTreeSet<String>,
}
fn repository_id(repo: &Value) -> Option<String> {
    repo["id"]
        .as_u64()
        .filter(|id| *id > 0)
        .map(|id| id.to_string())
}
fn draft_payload(issue: &str, branch: &str, base: &str) -> Value {
    json!({"draft":true,"base":base,"head":branch,"title":format!("Review ticket #{issue}"),"body":format!("Refs #{issue}\n\nReview scope, evidence and tests before approval.")})
}
impl<F> Drafts<'_, F> {
    fn verify(&self, branch: &str, head: &str) -> Outcome<String> {
        if !sha(head)
            || head == self.base_sha
            || !branch
                .strip_prefix("desk/ticket-")
                .is_some_and(|s| s.parse::<u64>().is_ok_and(|n| n > 0 && n.to_string() == s))
        {
            return Err("target_denied".into());
        }
        let repo = self.client.repository(&self.owner, &self.name)?;
        if repo["id"] != self.id
            || repo["default_branch"] != self.base
            || repo["permissions"]["push"] != true
            || repo["archived"] != false
        {
            return Err("target_changed".into());
        }
        let root = format!("repos/{}/{}", self.owner, self.name);
        let issue = branch
            .strip_prefix("desk/ticket-")
            .ok_or("invalid_ticket")?;
        let ticket = self.client.api(
            &format!("{root}/issues/{issue}"),
            None,
            "{number,state,pull_request}",
        )?;
        if ticket["number"].as_u64() != issue.parse().ok()
            || ticket["state"] != "open"
            || !ticket["pull_request"].is_null()
        {
            return Err("ticket_changed".into());
        }
        for (reference, expected) in [(&self.base[..], &self.base_sha[..]), (branch, head)] {
            let current = self.client.api(
                &format!("{root}/git/ref/heads/{reference}"),
                None,
                "{ref,object}",
            )?;
            if current["ref"] != format!("refs/heads/{reference}")
                || current["object"]["type"] != "commit"
                || current["object"]["sha"] != expected
            {
                return Err("target_changed".into());
            }
        }
        Ok(root)
    }
}
impl<F: FnMut(&Value) -> bool> DraftRegistry for Drafts<'_, F> {
    fn find(&self, branch: &str, head: &str) -> Outcome<Option<String>> {
        let root = self.verify(branch, head)?;
        let rows = self.client.api(
            &format!(
                "{root}/pulls?state=all&head={}%3A{}&per_page=2",
                self.owner, branch
            ),
            None,
            "[.[]|{number,state,draft,title,body,head:{sha:.head.sha,ref:.head.ref,repo:{id:.head.repo.id}},base:{sha:.base.sha,ref:.base.ref,repo:{id:.base.repo.id}}}]",
        )?;
        let issue = branch
            .strip_prefix("desk/ticket-")
            .ok_or("invalid_ticket")?;
        let expected = draft_payload(issue, branch, &self.base);
        match rows.as_array().ok_or("invalid_response")?.as_slice() {
            [] if self.attempted.contains(branch) => Err("reconcile".into()),
            [] => Ok(None),
            [row]
                if row["head"]["sha"] == head
                    && row["head"]["ref"] == branch
                    && row["base"]["sha"] == self.base_sha
                    && row["base"]["ref"] == self.base
                    && repository_id(&row["head"]["repo"]).as_ref() == Some(&self.id)
                    && repository_id(&row["base"]["repo"]).as_ref() == Some(&self.id)
                    && row["title"] == expected["title"]
                    && row["body"] == expected["body"]
                    && row["state"] == "open"
                    && row["draft"] == true =>
            {
                let number = row["number"]
                    .as_u64()
                    .filter(|n| *n > 0)
                    .ok_or("invalid_response")?;
                Ok(Some(format!(
                    "https://github.com/{}/{}/pull/{number}",
                    self.owner, self.name
                )))
            }
            _ => Err("existing_pr_conflict".into()),
        }
    }
    fn create(&mut self, issue: u64, branch: &str, head: &str) -> Outcome<()> {
        if branch != format!("desk/ticket-{issue}") || self.find(branch, head)?.is_some() {
            return Err("existing_pr_conflict".into());
        }
        let body = draft_payload(&issue.to_string(), branch, &self.base);
        let preview = json!({"action":"create_draft","account":self.client.account,"repository":format!("{}/{}",self.owner,self.name),"head":head,"base":self.base_sha,"body":body});
        if !(self.confirm)(&preview) {
            return Err("denied".into());
        }
        // A person may take time to confirm. Check the listing as well as
        // the branch tips again after the wait and fence before the POST.
        if self.find(branch, head)?.is_some() || !self.attempted.insert(branch.to_owned()) {
            return Err("existing_pr_conflict".into());
        }
        let root = format!("repos/{}/{}", self.owner, self.name);
        self.client
            .api(&format!("{root}/pulls"), Some(body), "{number}")
            .map_err(|_| "reconcile")?;
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    #[test]
    fn path_components() {
        for value in [
            "../other",
            "owner/repo",
            "-x",
            "name?private=false",
            "file:stream",
            "{owner}",
        ] {
            assert!(!super::segment(value))
        }
        assert!(super::segment("project-ops"))
    }
}
