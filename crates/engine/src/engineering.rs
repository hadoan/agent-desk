//! Owner-mediated local ticket actions. Persist an exact intent before each
//! Git mutation. If saving the outcome races another command, recovery inspects
//! the existing worktree. No external operation is replayed automatically.
use super::*;
use adapters::git;
use adapters::github::handoff::{Journal, Observation, Project, Status, Target};
use serde::{Deserialize, Serialize};
use std::path::Path;

#[derive(Default, Serialize, Deserialize)]
pub struct Projects {
    tickets: Vec<Ticket>,
}

#[derive(Clone, Default, Serialize, Deserialize)]
struct Ticket {
    task: String,
    agent: String,
    path: String,
    parent: String,
    issue: String,
    base: String,
    branch: String,
    worktree: String,
    tests: String,
    file: String,
    evidence: String,
    tree: String,
    fingerprint: String,
    expires: i64,
    status: String,
    receipt: String,
    target: String,
    scope: String,
    revision: String,
    started: i64,
    reviewer: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    handoff: Option<Journal>,
}
impl Projects {
    pub fn freeze(&mut self) {
        for ticket in &mut self.tickets {
            if let Some(record) = &mut ticket.handoff {
                record.freeze()
            }
            ticket.fingerprint.clear();
            ticket.expires = 0;
        }
    }
    fn put(&mut self, ticket: &Ticket) {
        self.tickets.retain(|t| t.task != ticket.task);
        self.tickets.push(ticket.clone())
    }
}
impl Ticket {
    fn handoff(&mut self, scope: &str, args: &Args, now: i64) -> Answer<()> {
        if self.status != "committed" || self.receipt != required(args, "head")? {
            return Err("select the exact local commit".into());
        }
        let version = self.handoff.as_ref().map_or(0, |h| h.version);
        if required(args, "version")? != version.to_string() {
            return Err("refresh handoff evidence".into());
        }
        let ticket = self.open()?;
        if ticket.reconcile(&self.tree)?.as_deref() != Some(&self.receipt) {
            return Err("local head changed".into());
        }
        match required(args, "phase")? {
            "pin" if self.handoff.is_none() => {
                let project =
                    if get(args, "project").is_empty() && get(args, "project_id").is_empty() {
                        None
                    } else {
                        Some(Project {
                            number: required(args, "project")?.into(),
                            node: required(args, "project_id")?.into(),
                        })
                    };
                let base_branch = git::inspect(Path::new(&self.path))?["branch"]
                    .as_str()
                    .ok_or("missing base branch")?
                    .into();
                self.handoff = Some(Journal::new(Target {
                    account: required(args, "account")?.into(),
                    repository: required(args, "repository")?.into(),
                    repository_id: required(args, "repository_id")?.into(),
                    issue: self.issue.clone(),
                    branch: self.branch.clone(),
                    head: self.receipt.clone(),
                    base: self.base.clone(),
                    base_branch,
                    project,
                })?);
            }
            "unpin"
                if self
                    .handoff
                    .as_ref()
                    .is_some_and(|h| h.status == Status::Check) =>
            {
                self.handoff = None;
            }
            "observe" => {
                let evidence: Observation = serde_json::from_str(required(args, "observation")?)
                    .map_err(|_| "invalid handoff evidence")?;
                self.handoff
                    .as_mut()
                    .ok_or("pin the handoff first")?
                    .observe(scope, &evidence, now)?;
            }
            "mark" => {
                self.handoff.as_mut().ok_or("pin the handoff first")?.mark(
                    scope,
                    required(args, "fingerprint")?,
                    now,
                )?;
            }
            _ => return Err("unsupported handoff phase".into()),
        }
        Ok(())
    }

    fn seal(&mut self, scope: &str, time: i64) -> Answer<()> {
        self.scope = scope.into();
        self.revision = uid();
        self.expires = time + 900;
        self.fingerprint.clear();
        self.fingerprint = digest(serde_json::to_vec(self).map_err(err)?);
        Ok(())
    }
    fn verify(&self, scope: &str, time: i64, args: &Args) -> Answer<()> {
        let mut current = self.clone();
        let fingerprint = std::mem::take(&mut current.fingerprint);
        if scope != self.scope
            || time >= self.expires
            || required(args, "fingerprint")? != fingerprint
            || digest(serde_json::to_vec(&current).map_err(err)?) != fingerprint
        {
            return Err("expired or changed Git approval, preview again".into());
        }
        Ok(())
    }
    fn open(&self) -> Answer<git::Ticket> {
        let root = Path::new(&self.path);
        let parent = Path::new(&self.parent);
        let issue = self.issue.parse().map_err(err)?;
        if git::target(root, parent)? != (self.base.clone(), self.target.clone()) {
            return Err("repository or base changed".into());
        }
        git::Ticket::reopen(root, parent, issue, &self.base)
    }
    fn apply(&mut self, action: Action) -> Answer<Option<String>> {
        let mut diff = None;
        match action {
            Action::GitCheckout => {
                self.status = "planned".into();
                let root = Path::new(&self.path);
                let parent = Path::new(&self.parent);
                if git::target(root, parent)? != (self.base.clone(), self.target.clone()) {
                    return Err("repository changed".into());
                }
                let issue = self.issue.parse().map_err(err)?;
                git::available(root, parent, issue)?;
                self.status = "checking-out".into();
                git::Ticket::checkout(root, parent, issue, &self.base)?;
                self.status = "ready".into()
            }
            Action::GitStage => {
                let ticket = self.open()?;
                let (tree, change) = ticket.stage_selected(&self.file, &self.tree)?;
                self.tree = tree;
                self.status = "staged".into();
                diff = Some(change);
            }
            Action::GitCommit | Action::GitDiff => {
                if action == Action::GitCommit {
                    self.status = "ready".into()
                }
                let ticket = self.open()?;
                let (tree, change) = ticket.staged(&self.file)?;
                if self.tree != tree {
                    return Err("staged tree changed".into());
                }
                if action == Action::GitCommit {
                    self.status = "committing".into();
                    self.receipt = ticket.commit(&self.tree, true)?;
                    self.status = "committed".into()
                } else {
                    diff = Some(change)
                }
            }
            Action::GitReconcile => {
                if self.status == "checking-out" {
                    let root = Path::new(&self.path);
                    let parent = Path::new(&self.parent);
                    if git::target(root, parent)? == (self.base.clone(), self.target.clone())
                        && git::available(root, parent, self.issue.parse().map_err(err)?).is_ok()
                    {
                        self.status = "planned".into();
                        self.fingerprint.clear();
                        self.expires = 0;
                        return Ok(None);
                    }
                }
                let ticket = self.open()?;
                match ticket.reconcile(&self.tree)? {
                    Some(revision) if self.status == "committing" => {
                        self.status = "committed".into();
                        self.receipt = revision
                    }
                    None => self.status = "ready".into(),
                    _ => return Err("inspect unexpected Git history manually".into()),
                }
                self.fingerprint.clear();
                self.expires = 0;
            }
            _ => return Err("unsupported Git action".into()),
        }
        Ok(diff)
    }
}

impl Desk {
    pub(crate) async fn engineering(
        &self,
        w: &str,
        mut company: Company,
        mut v: i64,
        action: Action,
        args: &Args,
        time: i64,
    ) -> Answer {
        let task = required(args, "task")?;
        let work = company
            .data
            .tasks
            .iter()
            .find(|t| t.id == task && t.status == "claimed")
            .ok_or("claim task first")?;
        let member = company.agent(&work.owner)?;
        if company.workspace != w
            || company.data.paused
            || company.agent("owner")?.kind != "human"
            || !member.assigned_skills().iter().all(|key| {
                company
                    .policy
                    .allows(&member.id, task, key, access::Capability::Git)
            })
        {
            return Err("workspace paused or approval restricted".into());
        }
        let scope = digest(serde_json::to_vec(&(w, work, member, &company.policy)).map_err(err)?);
        let existing = company
            .engineering
            .tickets
            .iter()
            .find(|t| t.task == task)
            .cloned();
        if action == Action::GitPlan {
            if existing.is_some_and(|t| t.status != "planned") {
                return Err("ticket already reserved".into());
            }
            let path = PathBuf::from(required(args, "path")?);
            let parent = PathBuf::from(required(args, "parent")?);
            let issue = required(args, "issue")?
                .parse::<u64>()
                .map_err(|_| "positive ticket number required")?;
            let tests = required(args, "tests")?;
            if tests.len() > 4096
                || issue == 0
                || path.as_os_str().len() > 1024
                || parent.as_os_str().len() > 1024
            {
                return Err("invalid ticket details".into());
            }
            let worktree = parent.join(format!("ticket-{issue}"));
            let mut item = Ticket {
                agent: work.owner.clone(),
                task: task.into(),
                path: required(args, "path")?.into(),
                parent: required(args, "parent")?.into(),
                issue: issue.to_string(),
                branch: format!("desk/ticket-{issue}"),
                tests: tests.into(),
                worktree: worktree.to_str().ok_or("invalid path")?.into(),
                status: "planned".into(),
                ..Default::default()
            };
            (item.base, item.target) = tokio::task::spawn_blocking(move || {
                let pin = git::target(&path, &parent)?;
                git::available(&path, &parent, issue)?;
                Ok::<_, String>(pin)
            })
            .await
            .map_err(err)??;
            if company
                .engineering
                .tickets
                .iter()
                .any(|t| t.task != task && t.issue == item.issue && t.path == item.path)
            {
                return Err("issue already reserved".into());
            }
            item.seal(&scope, time)?;
            company.engineering.put(&item);
            self.save(w, v, &mut company, action.name(), "owner", time)
                .await?;
            return Ok(json!(item));
        }
        let mut item = existing.ok_or("plan a ticket first")?;
        if item.agent != work.owner {
            return Err("ticket belongs to another claimant".into());
        }
        if action == Action::GitHandoff {
            let fields = args.clone();
            let operation = format!("{}-{}", action.name(), required(args, "phase")?);
            let updated = tokio::task::spawn_blocking(move || {
                item.handoff(&scope, &fields, time)?;
                Ok::<_, String>(item)
            })
            .await
            .map_err(err)??;
            company.engineering.put(&updated);
            self.save(w, v, &mut company, &operation, "owner", time)
                .await?;
            return Ok(json!(updated.handoff));
        }
        if action == Action::GitDiff
            && get(args, "list") == "true"
            && matches!(item.status.as_str(), "ready" | "staged")
        {
            return tokio::task::spawn_blocking(move || item.open()?.changes())
                .await
                .map_err(err)?;
        }
        let pending = match (action, item.status.as_str()) {
            (Action::GitCheckout, "planned") | (Action::GitCommit, "staged") => {
                item.verify(&scope, time, args)?;
                item.reviewer = "owner".into();
                if action == Action::GitCheckout {
                    "checking-out"
                } else {
                    "committing"
                }
            }
            (Action::GitStage, "ready" | "staged") => {
                item.file = git::selection(required(args, "file")?)?.join("\n");
                item.evidence = required(args, "evidence")?.into();
                if item.evidence.len() > 4096 {
                    return Err("evidence too long".into());
                }
                item.reviewer.clear();
                item.fingerprint.clear();
                "staging"
            }
            (Action::GitDiff, "staged") => "",
            (Action::GitReconcile, "checking-out" | "committing" | "staging") => {
                if time < item.started + 120 {
                    return Err(
                        "operation may still be running, reconcile after two minutes".into(),
                    );
                }
                ""
            }
            (Action::GitCommit, "committed") | (Action::GitCheckout, "ready")
                if !item.fingerprint.is_empty() && get(args, "fingerprint") == item.fingerprint =>
            {
                return Ok(json!(item));
            }
            _ => return Err("invalid ticket transition".into()),
        };
        if !pending.is_empty() {
            item.started = time;
            item.status = pending.into();
            company.engineering.put(&item);
            self.save(
                w,
                v,
                &mut company,
                &format!("{}-intent", action.name()),
                "owner",
                time,
            )
            .await?;
            v += 1;
        }

        let (mut item, result) = tokio::task::spawn_blocking(move || {
            let result = item.apply(action);
            (item, result)
        })
        .await
        .map_err(err)?;
        let diff = match result {
            Ok(change) => change,
            Err(reason)
                if action == Action::GitStage
                    || (!pending.is_empty()
                        && matches!(item.status.as_str(), "planned" | "ready")) =>
            {
                if action == Action::GitStage {
                    item.status = "ready".into();
                }
                item.fingerprint.clear();
                item.expires = 0;
                company.engineering.put(&item);
                self.save(
                    w,
                    v,
                    &mut company,
                    &format!("{}-failed", action.name()),
                    "owner",
                    time,
                )
                .await?;
                return Err(reason);
            }
            Err(reason) => return Err(reason),
        };
        if action == Action::GitStage {
            item.seal(&scope, time)?
        }
        if action != Action::GitDiff {
            company.engineering.put(&item);
            self.save(w, v, &mut company, action.name(), "owner", time)
                .await?;
        }
        Ok(if let Some(diff) = diff {
            json!({"ticket":item,"diff":diff})
        } else {
            json!(item)
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;
    fn request(action: Action, args: &[(&str, &str)]) -> Request {
        Request {
            workspace: "lab".into(),
            action: action.name().into(),
            args: args
                .iter()
                .map(|(k, v)| (k.to_string(), v.to_string()))
                .collect(),
        }
    }

    // One deterministic synthetic Git commit containing record.md. Keeping
    // the fixture as loose objects avoids any shell entry point in engine.
    fn make_repo(path: &Path) {
        let git = path.join(".git");
        fs::create_dir_all(git.join("refs/heads")).unwrap();
        fs::write(git.join("config"),"[core]\n\trepositoryformatversion = 0\n\tbare = false\n[user]\n\tname = Fixture\n\temail = fixture@example.invalid\n").unwrap();
        fs::write(git.join("HEAD"), "ref: refs/heads/main\n").unwrap();
        fs::write(
            git.join("refs/heads/main"),
            "de40ca0dd6763351d6aeb8ff90d205f0b782d257\n",
        )
        .unwrap();
        for (hash, encoded) in [
            (
                "e79c5e8f964493290a409888d5413a737e8e5dd5",
                "789c4bcac94f52b060c8cccb2cc94ccce10200282d04ec",
            ),
            (
                "b46b6137546382e31bccf9966d058ba9a35af50b",
                "789c2b294a4d5530366730343030333151284a4dce2f4ad1cb4d61783e27ae7f9acb644d2e87191d571dad8aebfa62af02004ba11079",
            ),
            (
                "de40ca0dd6763351d6aeb8ff90d205f0b782d257",
                "789c4bcecfcdcd2c513034376128294a4d554832314b3233343637353133b6304a35364c4a4e4eb3b434334b3130b5484ab44c34364d4c333548e24a2c2dc9c82f5270cbac28292d4a55b04983301c522b12730b7252f532f3ca12733253ec140ccd0da040411b44722583ad2c49254b331754291700dd4c3972",
            ),
        ] {
            let directory = git.join("objects").join(&hash[..2]);
            fs::create_dir_all(&directory).unwrap();
            let bytes = (0..encoded.len())
                .step_by(2)
                .map(|p| u8::from_str_radix(&encoded[p..p + 2], 16).unwrap())
                .collect::<Vec<_>>();
            fs::write(directory.join(&hash[2..]), bytes).unwrap()
        }
        fs::write(path.join("record.md"), b"dirty primary").unwrap()
    }

    #[tokio::test]
    async fn local_ticket_is_scoped_and_exact() {
        let folder = tempfile::tempdir().unwrap();
        let base = folder.path();
        let repo = base.join("primary");
        make_repo(&repo);
        let db = Desk::at(base.join("data"), || 1234).await.unwrap();
        db.call(request(Action::Init, &[("template", "demo")]))
            .await
            .unwrap();
        let plan = request(
            Action::GitPlan,
            &[
                ("task", "DEMO-1"),
                ("path", repo.to_str().unwrap()),
                ("parent", base.to_str().unwrap()),
                ("tests", "Review fixture"),
                ("issue", "115"),
            ],
        );
        assert!(db.as_member(plan.clone(), "cpo").await.is_err());
        let target = db.call(plan).await.unwrap();
        let decide = |action: Action, ticket: &Value| {
            request(
                action,
                &[
                    ("task", "DEMO-1"),
                    ("fingerprint", ticket["fingerprint"].as_str().unwrap()),
                ],
            )
        };
        let created = db.call(decide(Action::GitCheckout, &target)).await.unwrap();
        let checkout = Path::new(created["worktree"].as_str().unwrap());
        let file = checkout.join("record.md");
        fs::create_dir(checkout.join("tests")).unwrap();
        let extra = checkout.join("tests/review case.md");
        fs::write(&extra, b"additional coverage\n").unwrap();
        fs::write(checkout.join("unrelated.txt"), b"keep this out\n").unwrap();
        fs::write(checkout.join(".env"), b"ignored fixture\n").unwrap();
        fs::write(&file, b"new work\n").unwrap();
        let list = db
            .call(request(
                Action::GitDiff,
                &[("task", "DEMO-1"), ("list", "true")],
            ))
            .await
            .unwrap();
        assert_eq!(list["unsupported"], 1);
        assert!(
            list["files"]
                .as_array()
                .unwrap()
                .iter()
                .any(|entry| entry["path"] == "tests/review case.md" && entry["kind"] == "added")
        );
        let stage = request(
            Action::GitStage,
            &[
                ("task", "DEMO-1"),
                ("file", "tests/review case.md\r\nrecord.md"),
                ("evidence", "Reviewed fixture against acceptance criteria"),
            ],
        );
        let first = db.call(stage.clone()).await.unwrap();
        assert!(first["diff"].as_str().unwrap().contains("+new work"));
        assert!(
            first["diff"]
                .as_str()
                .unwrap()
                .contains("+additional coverage")
        );
        assert!(!first["diff"].as_str().unwrap().contains("keep this out"));
        assert_eq!(first["ticket"]["file"], "record.md\ntests/review case.md");
        fs::write(&extra, b"edited after review\n").unwrap();
        assert!(
            db.call(decide(Action::GitCommit, &first["ticket"]))
                .await
                .is_err()
        );
        let second = db.call(stage).await.unwrap();
        assert!(
            db.call(decide(Action::GitCommit, &first["ticket"]))
                .await
                .is_err()
        );
        let commit = decide(Action::GitCommit, &second["ticket"]);
        let receipt = db.call(commit.clone()).await.unwrap();
        assert_eq!(receipt["status"], "committed");
        assert_eq!(receipt["receipt"].as_str().unwrap().len(), 40);
        let reopened = Desk::at(base.join("data"), || 1234).await.unwrap();
        assert_eq!(reopened.call(commit).await.unwrap(), receipt);
        assert_eq!(fs::read(repo.join("record.md")).unwrap(), b"dirty primary");
        let (mut state, v) = reopened.load("lab").await.unwrap().unwrap();
        let item = &mut state.engineering.tickets[0];
        item.status = "committing".into();
        item.receipt.clear();
        item.started = 0;
        reopened
            .save("lab", v, &mut state, "interrupted", "owner", 100)
            .await
            .unwrap();
        let found = reopened
            .call(request(Action::GitReconcile, &[("task", "DEMO-1")]))
            .await
            .unwrap();
        assert_eq!(found["receipt"], receipt["receipt"]);
        let head = found["receipt"].as_str().unwrap();
        let handoff = |phase: &str, version: &str, other: &[(&str, &str)]| {
            let mut fields = vec![
                ("task", "DEMO-1"),
                ("head", head),
                ("version", version),
                ("phase", phase),
            ];
            fields.extend_from_slice(other);
            request(Action::GitHandoff, &fields)
        };
        let pin = handoff(
            "pin",
            "0",
            &[
                ("repository", "example/project"),
                ("account", "fixture"),
                ("repository_id", "42"),
            ],
        );
        assert!(reopened.as_member(pin.clone(), "cpo").await.is_err());
        let initial = reopened.call(pin).await.unwrap();
        assert_eq!(initial["status"], "check");
        let evidence=json!({"target":initial["target"],"complete":true,"may_write":true,"issue_open":true,"pulls":[],"board":null}).to_string();
        let preview = reopened
            .call(handoff("observe", "1", &[("observation", &evidence)]))
            .await
            .unwrap();
        let mark = handoff(
            "mark",
            "2",
            &[("fingerprint", preview["fingerprint"].as_str().unwrap())],
        );
        let pending = reopened.call(mark.clone()).await.unwrap();
        assert_eq!(pending["status"], "pending");
        let db = Desk::at(base.join("data"), || 1235).await.unwrap();
        assert!(db.call(mark).await.is_err());
        let unknown = db
            .call(handoff("observe", "3", &[("observation", &evidence)]))
            .await
            .unwrap();
        assert_eq!(unknown["reason"], "outcome_unknown");
        assert_eq!(unknown["pending"], "draft");
    }

    #[test]
    fn exact_owner_approval_expires() {
        let mut item = Ticket::default();
        item.seal("lab", 10).unwrap();
        let args = Args::from([("fingerprint".into(), item.fingerprint.clone())]);
        assert!(item.verify("lab", 909, &args).is_ok());
        assert!(item.verify("lab", 910, &args).is_err());
        assert!(item.verify("other", 11, &args).is_err());
        item.evidence = "edited".into();
        assert!(item.verify("lab", 11, &args).is_err());
    }
}
