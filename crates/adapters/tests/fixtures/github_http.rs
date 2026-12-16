//! Exercise the real gh-backed Connection and DraftRegistry. The only fake
//! parts are the transport executable and an in-process HTTP/1.1 endpoint.
use super::{git_output, run};
use adapters::{
    git::{self, DraftRegistry, Ticket},
    github::Connection,
    tools::digest,
};
use serde_json::{Value, json};
use std::{
    collections::BTreeMap,
    fs,
    io::{BufRead, BufReader, Read, Write},
    net::{Ipv4Addr, SocketAddr, TcpListener, TcpStream},
    path::Path,
    process::Command,
    sync::{
        Arc, Mutex,
        atomic::{AtomicBool, Ordering},
    },
    thread,
    time::Duration,
};
type Refs = BTreeMap<String, String>;
const REPO: &str = "example/product";
const ROOT: &str = "/repos/example/product";
const ID: u64 = 831;
const LOGIN: &str = "fixture-account";

fn refs(bare: &Path) -> Refs {
    let output = git_output(
        bare,
        &[
            "for-each-ref",
            "--format=%(refname:short) %(objectname)",
            "refs/heads",
        ],
    );
    std::str::from_utf8(&output)
        .unwrap()
        .lines()
        .map(|line| {
            let (name, sha) = line.split_once(' ').unwrap();
            (name.to_owned(), sha.to_owned())
        })
        .collect()
}
#[derive(Default)]
struct Service {
    refs: Refs,
    pulls: BTreeMap<String, Value>,
    posts: usize,
    unavailable: bool,
    hidden: bool,
}
impl Service {
    fn handle(&mut self, mut stream: TcpStream, address: SocketAddr) {
        stream
            .set_read_timeout(Some(Duration::from_secs(8)))
            .unwrap();
        assert!(stream.peer_addr().unwrap().ip().is_loopback());
        let mut reader = BufReader::new(&stream);
        let mut line = String::new();
        reader.read_line(&mut line).unwrap();
        let args = line.split_whitespace().collect::<Vec<_>>();
        let [method, path, "HTTP/1.1"] = args.as_slice() else {
            panic!("invalid request")
        };
        let mut headers = BTreeMap::new();
        loop {
            let mut field = String::new();
            assert!(reader.read_line(&mut field).unwrap() > 0);
            if field == "\r\n" {
                break;
            }
            let (name, value) = field.trim_end().split_once(": ").unwrap();
            assert!(matches!(
                name,
                "Content-Type" | "Accept" | "Host" | "Connection" | "Content-Length"
            ));
            headers.insert(name.to_owned(), value.to_owned());
        }
        assert_eq!(headers["Host"], address.to_string());
        let length: usize = headers["Content-Length"].parse().unwrap();
        assert!(length <= 8192);
        let mut body = vec![0; length];
        reader.read_exact(&mut body).unwrap();
        if *method == "POST" {
            assert_eq!(*path, format!("{ROOT}/pulls"));
            let payload: Value = serde_json::from_slice(&body).unwrap();
            let branch = payload["head"].as_str().unwrap();
            let issue = branch
                .strip_prefix("desk/ticket-")
                .unwrap()
                .parse::<u64>()
                .unwrap();
            assert!(matches!(issue, 1 | 2));
            assert_eq!(
                payload,
                json!({
                    "draft":true,"base":"main","head":branch,
                    "title":format!("Review ticket #{issue}"),
                    "body":format!("Refs #{issue}\n\nReview scope, evidence and tests before approval.")
                })
            );
            self.posts += 1;
            let draft = json!({
                "number":100+issue,"title":payload["title"],"body":payload["body"],
                "head":{"repo":{"id":ID},"ref":branch,"sha":self.refs[branch]},
                "base":{"repo":{"id":ID},"ref":"main","sha":self.refs["main"]},
                "state":"open","draft":true
            });
            assert!(
                self.pulls.insert(branch.to_owned(), draft).is_none(),
                "duplicate POST"
            );
            // Accept and persist the draft, then close without a status line.
            // A second issue also simulates an eventually consistent listing.
            self.hidden = issue == 2;
            return;
        }
        assert_eq!(*method, "GET");
        assert!(body.is_empty());
        let (status, response) = if *path == "/user" {
            ("200 OK", json!({"login":LOGIN}))
        } else {
            let suffix = path.strip_prefix(ROOT).unwrap();
            if suffix.is_empty() {
                (
                    "200 OK",
                    json!({"id":ID,"full_name":REPO,"private":true,"default_branch":"main","permissions":{"push":true},"archived":false}),
                )
            } else if let Some(number) = suffix.strip_prefix("/issues/") {
                let number = number.parse::<u64>().unwrap();
                assert!(matches!(number, 1 | 2));
                (
                    "200 OK",
                    json!({"number":number,"state":"open","pull_request":null}),
                )
            } else if let Some(branch) = suffix.strip_prefix("/git/ref/heads/") {
                (
                    "200 OK",
                    json!({"ref":format!("refs/heads/{branch}"),"object":{"type":"commit","sha":self.refs[branch]}}),
                )
            } else {
                let branch = suffix
                    .strip_prefix("/pulls?state=all&head=example%3A")
                    .unwrap()
                    .strip_suffix("&per_page=2")
                    .unwrap();
                assert!(self.refs.contains_key(branch));
                if self.unavailable {
                    ("503 Service Unavailable", json!({"message":"unavailable"}))
                } else if let Some(row) = self.pulls.get(branch).filter(|_| !self.hidden) {
                    ("200 OK", json!([row]))
                } else {
                    ("200 OK", json!([]))
                }
            }
        };
        let payload = response.to_string();
        write!(stream,"HTTP/1.1 {status}\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{payload}",payload.len()).unwrap();
    }
}

struct Endpoint {
    state: Arc<Mutex<Service>>,
    stop: Arc<AtomicBool>,
    thread: Option<thread::JoinHandle<()>>,
    address: SocketAddr,
}
impl Endpoint {
    fn new(snapshot: Refs) -> Self {
        let listener = TcpListener::bind((Ipv4Addr::LOCALHOST, 0)).unwrap();
        let address = listener.local_addr().unwrap();
        let state = Arc::new(Mutex::new(Service {
            refs: snapshot,
            ..Service::default()
        }));
        let stop = Arc::new(AtomicBool::new(false));
        let worker = state.clone();
        let quit = stop.clone();
        let thread = thread::spawn(move || {
            for socket in listener.incoming() {
                if quit.load(Ordering::Acquire) {
                    break;
                }
                worker.lock().unwrap().handle(socket.unwrap(), address);
            }
        });
        Self {
            state,
            stop,
            thread: Some(thread),
            address,
        }
    }
    fn client(&self, dir: &Path) -> Connection {
        let client = dir.join(format!("gh{}", std::env::consts::EXE_SUFFIX));
        let ok = Command::new("rustc")
            .env("FIXTURE_PORT", self.address.port().to_string())
            .args([
                "--cfg",
                "test",
                "--edition=2024",
                "tests/fixtures/gh.rs",
                "-o",
            ])
            .arg(&client)
            .status()
            .unwrap();
        assert!(ok.success());
        let sha = digest(&client).unwrap();
        assert!(Connection::connect(&client, "incorrect", LOGIN).is_err());
        assert!(Connection::connect(&client, &sha, "other-account").is_err());
        Connection::connect(&client, &sha, LOGIN).unwrap()
    }
}
impl Drop for Endpoint {
    fn drop(&mut self) {
        self.stop.store(true, Ordering::Release);
        let _ = TcpStream::connect_timeout(&self.address, Duration::from_secs(1));
        let joined = self.thread.take().unwrap().join();
        if !thread::panicking() {
            joined.unwrap()
        }
    }
}

#[test]
fn ad08_http_ambiguous_draft_reconciles_exact_remote_head_once() {
    let temp = tempfile::Builder::new()
        .prefix("GitHub offline ")
        .tempdir()
        .unwrap();
    let dir = temp.path();
    let root = dir.join("product");
    let bare = dir.join("private.git");
    run(dir, &["init", "-b", "main", "product"]);
    run(&root, &["config", "user.name", "Test fixture"]);
    run(&root, &["config", "user.email", "fixture@example.invalid"]);
    fs::write(root.join("record.md"), "initial\n").unwrap();
    run(&root, &["add", "record.md"]);
    run(&root, &["commit", "-m", "fixture"]);
    run(dir, &["clone", "--bare", "product", "private.git"]);
    fs::write(root.join("record.md"), "dirty primary").unwrap();
    let base = refs(&bare)["main"].clone();
    let mut tickets = vec![];
    for (issue, role) in [(1, "product"), (2, "engineering")] {
        let ticket = Ticket::checkout(&root, dir, issue, &base).unwrap();
        assert!(Ticket::checkout(&root, dir, issue, &base).is_err());
        fs::write(ticket.worktree().join("record.md"), format!("{role}\n")).unwrap();
        let (tree, diff) = ticket.stage_selected("record.md", "").unwrap();
        assert!(diff.contains(role));
        assert!(ticket.commit(&tree, false).is_err());
        let head = ticket.commit(&tree, true).unwrap();
        ticket.deliver_local(&bare, &head).unwrap();
        tickets.push((ticket, head));
    }
    let snapshot = refs(&bare);
    assert_eq!(snapshot["main"], base);
    assert_eq!(snapshot["desk/ticket-1"], tickets[0].1);
    assert_eq!(snapshot["desk/ticket-2"], tickets[1].1);
    assert_ne!(tickets[0].1, tickets[1].1);
    let server = Endpoint::new(snapshot.clone());
    let client = server.client(dir);
    let mut approvals = 0;
    let mut registry = client
        .drafts("example", "product", &base, |preview| {
            assert_eq!(preview["repository"], REPO);
            assert_eq!(preview["account"], LOGIN);
            assert_eq!(preview["base"], base);
            let branch = preview["body"]["head"].as_str().unwrap();
            assert_eq!(preview["head"], snapshot[branch]);
            approvals += 1;
            true
        })
        .unwrap();
    let (one, head) = &tickets[0];
    server.state.lock().unwrap().unavailable = true;
    assert!(one.draft(&mut registry, head).is_err());
    assert_eq!(server.state.lock().unwrap().posts, 0);
    server.state.lock().unwrap().unavailable = false;
    let url = one.draft(&mut registry, head).unwrap();
    assert_eq!(url, "https://github.com/example/product/pull/101");
    assert_eq!(one.draft(&mut registry, head).unwrap(), url);
    let (two, second) = &tickets[1];
    assert_eq!(two.draft(&mut registry, second).unwrap_err(), "reconcile");
    assert_eq!(two.draft(&mut registry, second).unwrap_err(), "reconcile");
    assert_eq!(server.state.lock().unwrap().posts, 2);
    server.state.lock().unwrap().hidden = false;
    assert_eq!(
        two.draft(&mut registry, second).unwrap(),
        "https://github.com/example/product/pull/102"
    );
    assert!(registry.find("desk/ticket-1", second).is_err());
    let branch = "desk/ticket-1";
    let pristine = server.state.lock().unwrap().pulls[branch].clone();
    for (pointer, value) in [
        ("/head/sha", json!(second)),
        ("/base/sha", json!(head)),
        ("/head/repo/id", json!(77)),
        ("/body", json!("changed")),
    ] {
        let mut changed = pristine.clone();
        *changed.pointer_mut(pointer).unwrap() = value;
        server
            .state
            .lock()
            .unwrap()
            .pulls
            .insert(branch.into(), changed);
        assert_eq!(
            registry.find(branch, head).unwrap_err(),
            "existing_pr_conflict"
        );
    }
    assert_eq!(approvals, 2);
    assert_eq!(server.state.lock().unwrap().posts, 2);
    assert_eq!(refs(&bare), snapshot);
    assert_eq!(git::inspect(&root).unwrap()["head"], base);
    assert_eq!(
        fs::read_to_string(root.join("record.md")).unwrap(),
        "dirty primary"
    );
}
