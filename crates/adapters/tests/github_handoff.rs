//! Only in-memory transports. No account or network is consulted.
use adapters::github::handoff::{
    Action, Board, Journal, Observation, Project, Pull, Status, Target,
};

struct Fixture {
    observed: Observation,
    requests: Vec<Action>,
}
impl Fixture {
    fn new() -> Self {
        Self {
            observed: Observation {
                target: Target {
                    account: "owner".into(),
                    repository: "example/product".into(),
                    repository_id: "123".into(),
                    issue: "8".into(),
                    branch: "desk/ticket-8".into(),
                    base_branch: "main".into(),
                    base: "a".repeat(40),
                    head: "b".repeat(40),
                    project: Some(Project {
                        number: "7".into(),
                        node: "PVT_test".into(),
                    }),
                },
                complete: true,
                may_write: true,
                issue_open: true,
                pulls: vec![],
                board: Some(Board {
                    private: true,
                    editable: true,
                    linked: false,
                    items: vec![],
                }),
            },
            requests: vec![],
        }
    }
    fn lost_response(&mut self, operation: Action) -> Result<(), &'static str> {
        self.requests.push(operation);
        let board = self.observed.board.as_mut().unwrap();
        match operation {
            Action::Draft => self.observed.pulls.push(Pull {
                url: "https://github.com/example/product/pull/42".into(),
                open: true,
                draft: true,
                base: self.observed.target.base.clone(),
                head: self.observed.target.head.clone(),
            }),
            Action::LinkProject => board.linked = true,
            Action::AddIssue => board.items.push("PVTI_test".into()),
        }
        Err("lost_response")
    }
}
#[test]
fn three_uncertain_operations_recover_without_repeating() {
    let mut remote = Fixture::new();
    let mut journal = Journal::new(remote.observed.target.clone()).unwrap();
    journal.observe("one", &remote.observed, 100).unwrap();
    for action in [Action::Draft, Action::LinkProject, Action::AddIssue] {
        let now = journal.checked_at + 1;
        assert_eq!(journal.status, Status::Preview);
        let authorization = journal.fingerprint.clone();
        assert!(journal.mark("other", &authorization, now).is_err());
        assert!(journal.mark("one", &authorization, 2000).is_err());
        assert_eq!(journal.mark("one", &authorization, now).unwrap(), action);
        let previous = remote.observed.clone();
        assert!(remote.lost_response(action).is_err());
        journal = serde_json::from_slice(&serde_json::to_vec(&journal).unwrap()).unwrap();
        journal.observe("one", &previous, now + 1).unwrap();
        assert_eq!(journal.status, Status::Escalate);
        assert_eq!(journal.pending, Some(action));
        assert!(journal.mark("one", &authorization, now + 2).is_err());
        journal.observe("one", &remote.observed, now + 3).unwrap();
        assert!(journal.pending.is_none());
        assert!(journal.mark("one", &authorization, now + 4).is_err());
    }
    assert_eq!(
        remote.requests,
        [Action::Draft, Action::LinkProject, Action::AddIssue]
    );
    assert_eq!(journal.status, Status::Recorded);
    assert_eq!(journal.item, "PVTI_test");
    assert_eq!(journal.pull, "https://github.com/example/product/pull/42");
    journal.observe("one", &remote.observed, 115).unwrap();
    assert_eq!(journal.status, Status::Recorded);
    remote.observed.pulls.clear();
    journal.observe("one", &remote.observed, 116).unwrap();
    assert_eq!(journal.status, Status::Escalate);
    assert!(journal.next.is_none());
}

#[test]
fn incomplete_or_conflicting_inventory_requires_human_review() {
    let mut remote = Fixture::new();
    let mut journal = Journal::new(remote.observed.target.clone()).unwrap();
    remote.lost_response(Action::Draft).unwrap_err();
    for case in 0..15 {
        let mut candidate = remote.observed.clone();
        let board = candidate.board.as_mut().unwrap();
        match case {
            0 => candidate.complete = false,
            1 => candidate.target.account = "other".into(),
            2 => candidate.target.repository_id = "999".into(),
            3 => candidate.target.base = "d".repeat(40),
            4 => candidate.pulls[0].head = "f".repeat(40),
            5 => candidate.pulls[0].draft = false,
            6 => candidate.pulls[0].open = false,
            7 => candidate.pulls.push(candidate.pulls[0].clone()),
            8 => candidate.pulls[0].url.push_str("?bad"),
            9 => board.private = false,
            10 => board.editable = false,
            11 => board.items = vec!["one".into(), "two".into()],
            12 => candidate.issue_open = false,
            13 => candidate.target.project.as_mut().unwrap().node = "other".into(),
            _ => candidate.may_write = false,
        }
        journal.observe("one", &candidate, 101).unwrap();
        assert_eq!(journal.status, Status::Escalate);
        assert!(journal.fingerprint.is_empty());
        assert!(journal.next.is_none());
    }
    journal.observe("one", &remote.observed, 102).unwrap();
    let previous = journal.fingerprint.clone();
    journal.freeze();
    journal.observe("one", &remote.observed, 103).unwrap();
    assert!(journal.mark("one", &previous, 104).is_err());
    assert_eq!(journal.reason, "restored_history");
}
