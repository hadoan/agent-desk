//! Embedded browser profiles, tab control and agent steps.
//!
//! Policy lives here. A profile belongs to one workspace. One tab per open
//! profile has exactly one controller at a time: the person, an agent, or
//! nobody while paused. Every change of controller bumps a generation, and
//! anything prepared under an older generation is discarded before dispatch.
//! Pages, model text and site content are untrusted data.
use crate::*;
use adapters::harness::{Evidence, Tool};
use adapters::obscura::{
    self, Act, Engine, Input, Origin, Page, Pointer, Policy, Probe, Snapshot, profile,
};
use contracts::responses::{
    BrowserBoard, BrowserEngineView, BrowserEvent, BrowserFrameView, BrowserLive,
    BrowserProfileView,
};
use serde::{Deserialize, Serialize};
use std::collections::VecDeque;
use std::path::Path;
use std::sync::{Arc, Mutex};
use std::time::Duration;

const ACTIVITY: usize = 30;
/// The engine installed beside the program, accepted only with the digest
/// this program was built with.
fn bundled(folder: &Path, sha256: Option<&str>) -> Option<obscura::EnginePin> {
    let sha256 = sha256.filter(|s| s.len() == 64 && s.bytes().all(|b| b.is_ascii_hexdigit()))?;
    let executable = folder.join("browser-engine").join("obscura.exe");
    executable.is_file().then(|| obscura::EnginePin {
        executable,
        sha256: sha256.to_ascii_lowercase(),
    })
}

const ENGINE_FILE: &str = "browser-engine.json";
/// Set by the packaging script to the digest of the engine it bundles.
const BUNDLED_ENGINE_SHA256: Option<&str> = option_env!("AGENTDESK_BROWSER_ENGINE_SHA256");
pub(crate) const NO_PROGRESS: u32 = 3;

#[derive(Clone, Default, Serialize, Deserialize)]
pub(crate) struct Stored {
    id: String,
    name: String,
    origins: Vec<String>,
    account: String,
    check_url: String,
    check_selector: String,
    check_pointer: String,
    start: String,
    revision: u32,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    verified_at: Option<i64>,
}

#[derive(Clone, Default, Serialize, Deserialize, PartialEq)]
pub(crate) struct Seen {
    pub(crate) generation: u32,
    pub(crate) revision: u64,
    at: i64,
    origin: String,
    url: String,
    title: String,
    items: Vec<Value>,
    text: String,
}

#[derive(Clone, Default, Serialize, Deserialize)]
struct Progress {
    mark: String,
    repeats: u32,
}

/// Browser data that belongs in the workspace record. No pixels, no input,
/// no cookies. Page observations are bounded, sanitized text.
#[derive(Default, Serialize, Deserialize)]
#[serde(default)]
pub struct Book {
    profiles: BTreeMap<String, Stored>,
    #[serde(skip_serializing_if = "BTreeMap::is_empty")]
    pub(crate) seen: BTreeMap<String, Seen>,
    #[serde(skip_serializing_if = "BTreeMap::is_empty")]
    writes: BTreeMap<String, String>,
    #[serde(skip_serializing_if = "BTreeMap::is_empty")]
    progress: BTreeMap<String, Progress>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct Step {
    pub(crate) action: String,
    #[serde(default)]
    element: String,
    #[serde(default)]
    text: String,
    #[serde(default)]
    url: String,
    #[serde(default)]
    amount: i32,
    #[serde(default)]
    reason: String,
}

impl Step {
    /// Shape and scope only. Authority is rechecked at dispatch.
    pub(crate) fn fits(&self, tool: &Tool) -> bool {
        let Tool::Browser { scope, .. } = tool else {
            return false;
        };
        let bounded = self.element.len() <= 32
            && self.text.len() <= 4000
            && self.url.len() <= 2048
            && self.reason.len() <= 300
            && self.amount.abs() <= 4000
            && !memory::contains_credential(&self.text);
        bounded
            && match (scope.as_str(), self.action.as_str()) {
                ("write", action) => action == "write",
                (_, "observe" | "check" | "assist" | "scroll" | "navigate") => true,
                ("interact", "click" | "fill") => !self.element.is_empty(),
                _ => false,
            }
    }
}

/// One reserved browser step as the harness hands it over.
pub(crate) struct StepCall<'a> {
    pub(crate) operation: &'a str,
    pub(crate) grant: &'a str,
    pub(crate) tool: &'a Tool,
    pub(crate) step: Option<&'a str>,
    pub(crate) page: &'a str,
    pub(crate) inspect: bool,
    pub(crate) now: i64,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Owner {
    Human,
    Agent,
    Paused,
}

struct Control {
    owner: Owner,
    generation: u32,
    private: bool,
    verified: bool,
    account: String,
    attention: String,
    activity: VecDeque<BrowserEvent>,
    location: obscura::Location,
}

impl Control {
    fn note(&mut self, at: i64, text: &str) {
        if self.activity.len() == ACTIVITY {
            self.activity.pop_front();
        }
        self.activity.push_back(BrowserEvent {
            at,
            text: text.chars().filter(|c| !c.is_control()).take(160).collect(),
        });
    }
    /// Every change of controller invalidates what was queued before it.
    fn hand(&mut self, owner: Owner, at: i64, text: &str) {
        self.owner = owner;
        self.generation = self.generation.wrapping_add(1);
        self.private = owner == Owner::Human;
        self.note(at, text);
    }
}

pub(crate) struct Live {
    page: Box<dyn Page>,
    _held: profile::Held,
    control: Mutex<Control>,
    /// One dispatch at a time, human or agent.
    turn: tokio::sync::Mutex<()>,
}

#[derive(Default)]
pub(crate) struct Host {
    engine: Mutex<Option<(Arc<dyn Engine>, bool)>>,
    live: tokio::sync::Mutex<BTreeMap<String, Arc<Live>>>,
    transient: std::sync::atomic::AtomicBool,
    notes: Mutex<BTreeMap<String, String>>,
}

fn key(w: &str, profile: &str) -> String {
    format!("{w}/{profile}")
}

fn scrub(text: &str, limit: usize) -> String {
    let clean: String = text
        .lines()
        .map(|line| {
            if memory::contains_credential(line) {
                "[redacted]"
            } else {
                line
            }
        })
        .collect::<Vec<_>>()
        .join("\n");
    clean.chars().take(limit).collect()
}

fn origin_of(raw: &str) -> Option<String> {
    reqwest::Url::parse(raw)
        .ok()
        .filter(|u| u.username().is_empty() && u.password().is_none())
        .and_then(|u| Origin::of(&u))
        .map(|o| o.to_string())
}

fn fixture_origin(raw: &str) -> Option<String> {
    let url = reqwest::Url::parse(raw).ok()?;
    let plain = url.scheme() == "http"
        && url.path() == "/"
        && url.query().is_none()
        && url.fragment().is_none()
        && url.port().is_none()
        && url.host_str()?.ends_with(".test");
    plain.then(|| origin_of(raw)).flatten()
}

impl Stored {
    fn approves(&self, url: &str) -> bool {
        url.len() <= 2048
            && !url.chars().any(|c| c.is_control() || c.is_whitespace())
            && origin_of(url).is_some_and(|o| self.origins.contains(&o))
    }
    fn can_browse(&self, url: &str) -> bool {
        self.approves(url) || Origin::public_https(url)
    }
    fn view(&self, live: BrowserLive) -> BrowserProfileView {
        BrowserProfileView {
            id: self.id.clone(),
            name: self.name.clone(),
            origins: self.origins.clone(),
            account: self.account.clone(),
            check_url: self.check_url.clone(),
            check_selector: self.check_selector.clone(),
            check_pointer: self.check_pointer.clone(),
            start: self.start.clone(),
            revision: self.revision,
            verified_at: self.verified_at,
            live,
        }
    }
}

impl Book {
    pub(crate) fn empty(&self) -> bool {
        self.profiles.is_empty()
    }
    pub(crate) fn freeze(&mut self) {
        self.seen.clear();
        self.progress.clear();
        for p in self.profiles.values_mut() {
            p.verified_at = None;
        }
    }
    fn profile(&self, id: &str) -> Answer<&Stored> {
        self.profiles.get(id).ok_or_else(|| "unknown record".into())
    }
    /// Bind a grant to the profile as reviewed: revision, account and origins.
    pub(crate) fn bind(&self, tool: &Tool, now: i64) -> Answer<String> {
        let Tool::Browser {
            profile,
            account,
            expires,
            destination,
            receipt,
            ..
        } = tool
        else {
            return Err("invalid tool authorization".into());
        };
        let p = self.profile(profile)?;
        let inside = [destination, receipt]
            .into_iter()
            .flatten()
            .all(|u| p.approves(u));
        if *account != p.account || p.check_url.is_empty() || *expires <= now || !inside {
            return Err("invalid tool authorization".into());
        }
        Ok(digest(
            json!([
                "public-https-v1",
                tool.pin()?,
                p.id,
                p.revision,
                p.account,
                p.origins
            ])
            .to_string(),
        ))
    }
    /// What an agent may be told about the page for this grant.
    pub(crate) fn offer(&self, tool: &Tool) -> Option<(Value, String)> {
        let Tool::Browser { profile, scope, .. } = tool else {
            return None;
        };
        let seen = self.seen.get(profile)?;
        let actions: &[&str] = match scope.as_str() {
            "read" => &["observe", "navigate", "scroll", "check", "assist"],
            "interact" => &[
                "observe", "navigate", "scroll", "check", "assist", "click", "fill",
            ],
            _ => &["write"],
        };
        Some((
            json!({"actions":actions,"page":{"origin":seen.origin,"url":seen.url,"title":seen.title,
                "elements":seen.items,"text":seen.text}}),
            format!("{}:{}", seen.generation, seen.revision),
        ))
    }
    fn see(&mut self, profile: &str, generation: u32, snapshot: &Snapshot, now: i64) {
        let items = snapshot
            .items
            .iter()
            .map(|i| {
                let mut can = Vec::new();
                if i.can_click {
                    can.push("click");
                }
                if i.can_fill {
                    can.push("fill");
                }
                json!({"element":i.id,"role":i.role,"label":scrub(&i.label, 120),"can":can})
            })
            .collect();
        self.seen.insert(
            profile.into(),
            Seen {
                generation,
                revision: snapshot.revision,
                at: now,
                origin: snapshot.location.origin.clone(),
                url: snapshot.location.url.clone(),
                title: scrub(&snapshot.location.title, 120),
                items,
                text: scrub(&snapshot.text, obscura::MAX_TEXT),
            },
        );
    }
}

impl Host {
    async fn get(&self, w: &str, profile: &str) -> Answer<Arc<Live>> {
        self.live
            .lock()
            .await
            .get(&key(w, profile))
            .cloned()
            .ok_or_else(|| "browser not open".into())
    }
    fn live_view(&self, w: &str, profile: &str, live: Option<&Live>) -> BrowserLive {
        let Some(live) = live else {
            let attention = self.notes.lock().unwrap().get(&key(w, profile)).cloned();
            return BrowserLive {
                owner: "none".into(),
                attention: attention.unwrap_or_default(),
                ..Default::default()
            };
        };
        let c = live.control.lock().unwrap();
        BrowserLive {
            open: true,
            owner: match c.owner {
                Owner::Human => "human",
                Owner::Agent => "agent",
                Owner::Paused => "paused",
            }
            .into(),
            generation: c.generation,
            private: c.private,
            verified: c.verified,
            account: if c.verified {
                c.account.clone()
            } else {
                String::new()
            },
            origin: c.location.origin.clone(),
            url: c.location.url.clone(),
            title: c.location.title.clone(),
            attention: c.attention.clone(),
            activity: c.activity.iter().cloned().collect(),
        }
    }
}

impl Desk {
    /// Replace the engine, for example with a fake or with the real engine
    /// behind the synthetic loopback site. `fixture` also accepts plain
    /// `http://<name>.test` origins. Reachable from Rust only, never from a command.
    #[doc(hidden)]
    pub fn browser_engine_override(&self, engine: Arc<dyn Engine>, fixture: bool) {
        *self.browser.engine.lock().unwrap() = Some((engine, fixture));
    }

    pub(crate) fn browser_transient(&self) {
        self.browser
            .transient
            .store(true, std::sync::atomic::Ordering::Release);
    }

    fn browser_engine(&self) -> Answer<(Arc<dyn Engine>, bool)> {
        if self
            .browser
            .transient
            .load(std::sync::atomic::Ordering::Acquire)
        {
            return Err("browser host required".into());
        }
        if let Some(found) = self.browser.engine.lock().unwrap().clone() {
            return Ok(found);
        }
        let pin = self.browser_pin().ok_or("browser engine missing")?;
        Ok((Arc::new(obscura::Obscura { pin }), false))
    }

    /// The owner's explicit pin wins. Otherwise the engine shipped beside
    /// the program, whose digest was fixed when this program was built.
    fn browser_pin(&self) -> Option<obscura::EnginePin> {
        let chosen = std::fs::read(self.root.join(ENGINE_FILE))
            .ok()
            .and_then(|raw| serde_json::from_slice::<Value>(&raw).ok())
            .and_then(|record| {
                Some(obscura::EnginePin {
                    executable: PathBuf::from(record["path"].as_str()?),
                    sha256: record["sha256"].as_str()?.to_string(),
                })
            });
        chosen.or_else(|| {
            bundled(
                std::env::current_exe().ok()?.parent()?,
                BUNDLED_ENGINE_SHA256,
            )
        })
    }

    pub(crate) async fn browser_engine_reply(&self, a: &Args) -> Answer {
        Ok(json!(self.browser_engine_view(a).await?))
    }

    async fn browser_engine_view(&self, a: &Args) -> Answer<BrowserEngineView> {
        if let Some(raw) = a.get("path") {
            let path = PathBuf::from(raw);
            if !path.is_absolute() || !path.is_file() {
                return Err("browser engine missing".into());
            }
            let file = path.clone();
            let sha256 = tokio::task::spawn_blocking(move || obscura::digest(&file))
                .await
                .map_err(err)??;
            let pinned = a.get("confirm").is_some_and(|c| *c == sha256);
            if a.contains_key("confirm") && !pinned {
                return Err("stale version".into());
            }
            if pinned {
                let record = json!({"path": path, "sha256": sha256});
                std::fs::write(self.root.join(ENGINE_FILE), record.to_string()).map_err(err)?;
            }
            return Ok(BrowserEngineView {
                pinned,
                available: true,
                path: raw.clone(),
                sha256,
            });
        }
        let overridden = self.browser.engine.lock().unwrap().is_some();
        Ok(match self.browser_pin() {
            Some(pin) => BrowserEngineView {
                pinned: true,
                available: pin.executable.is_file(),
                path: pin.executable.to_string_lossy().into_owned(),
                sha256: pin.sha256,
            },
            None => BrowserEngineView {
                pinned: overridden,
                available: overridden,
                ..Default::default()
            },
        })
    }

    async fn browser_view(&self, w: &str, p: &Stored) -> BrowserProfileView {
        let live = self.browser.live.lock().await.get(&key(w, &p.id)).cloned();
        p.view(self.browser.live_view(w, &p.id, live.as_deref()))
    }

    /// Pixels and human input. Nothing here is saved, audited or logged.
    pub(crate) async fn browser_stream(&self, w: &str, action: Action, a: &Args) -> Answer {
        let profile = required(a, "profile")?;
        let Ok(live) = self.browser.get(w, profile).await else {
            if action == Action::BrowserInput {
                return Err("browser not open".into());
            }
            return Ok(json!(BrowserFrameView::default()));
        };
        if action == Action::BrowserFrame {
            let after = get(a, "after").parse::<u64>().unwrap_or(0);
            let frame = live
                .page
                .frame_after(after, Duration::from_millis(1500))
                .await?;
            let c = live.control.lock().unwrap();
            let mut view = BrowserFrameView {
                owner: match c.owner {
                    Owner::Human => "human",
                    Owner::Agent => "agent",
                    Owner::Paused => "paused",
                }
                .into(),
                generation: c.generation,
                open: live.page.alive(),
                ..Default::default()
            };
            if let Some(frame) = frame {
                view.sequence = frame.sequence as u32;
                view.data = frame.data.to_string();
                view.width = frame.width;
                view.height = frame.height;
            }
            return Ok(json!(view));
        }
        let generation = required(a, "generation")?
            .parse::<u32>()
            .map_err(|_| "invalid generation")?;
        let events: Vec<Value> =
            serde_json::from_str(required(a, "events")?).map_err(|_| "invalid events")?;
        if events.len() > 64 {
            return Err("invalid events".into());
        }
        let _turn = live.turn.lock().await;
        for event in events {
            let text = |k: &str| event[k].as_str().unwrap_or_default().to_string();
            let number = |k: &str| event[k].as_f64().unwrap_or(-1.0);
            let input = match event["t"].as_str() {
                Some("p") => Input::Pointer {
                    kind: match event["k"].as_str() {
                        Some("d") => Pointer::Down,
                        Some("u") => Pointer::Up,
                        _ => Pointer::Move,
                    },
                    x: number("x"),
                    y: number("y"),
                },
                Some("w") => Input::Wheel {
                    x: number("x"),
                    y: number("y"),
                    dx: event["dx"].as_f64().unwrap_or(0.0),
                    dy: event["dy"].as_f64().unwrap_or(0.0),
                },
                Some("k") => Input::Key {
                    down: event["d"].as_bool().unwrap_or(false),
                    key: text("key"),
                    code: text("code"),
                    text: text("text"),
                    modifiers: event["m"].as_u64().unwrap_or(0) as u8,
                },
                Some("t") => Input::Text(text("text")),
                _ => return Err("invalid events".into()),
            };
            // Ownership is checked immediately before each dispatch.
            {
                let c = live.control.lock().unwrap();
                if c.owner != Owner::Human || c.generation != generation {
                    return Err("browser control changed".into());
                }
            }
            live.page.input(input).await?;
        }
        Ok(json!({"ok":true}))
    }

    async fn browser_identity(&self, p: &Stored, live: &Live) -> bool {
        if p.check_url.is_empty() || p.account.is_empty() {
            return false;
        }
        let probe = Probe {
            url: p.check_url.clone(),
            selector: p.check_selector.clone(),
        };
        let Ok(found) = live.page.probe(&probe).await else {
            return false;
        };
        // A redirect, for example to a sign-in page, is not the reviewed page.
        if found.landed != obscura::public_url(&p.check_url).1 {
            return false;
        }
        if p.check_pointer.is_empty() {
            found
                .text
                .split_whitespace()
                .any(|token| token == p.account)
        } else {
            serde_json::from_str::<Value>(&found.text)
                .ok()
                .and_then(|v| {
                    v.pointer(&p.check_pointer)
                        .and_then(Value::as_str)
                        .map(str::to_owned)
                })
                .is_some_and(|account| account == p.account)
        }
    }

    /// Recheck the account. A mismatch returns the tab to the person.
    async fn browser_recheck(&self, p: &Stored, live: &Live, now: i64) -> bool {
        let ok = self.browser_identity(p, live).await;
        let mut c = live.control.lock().unwrap();
        c.verified = ok;
        if ok {
            c.account = p.account.clone();
        } else {
            c.attention = "Sign in again to continue. The task is kept.".into();
            if c.owner != Owner::Human {
                c.hand(
                    Owner::Human,
                    now,
                    "Automation suspended: account not verified",
                );
            }
        }
        ok
    }

    async fn browser_close(&self, w: &str, profile: &str, save: bool, note: &str) {
        let live = self.browser.live.lock().await.remove(&key(w, profile));
        if let Some(live) = live {
            live.control.lock().unwrap().generation += 1;
            if !save || live.page.close().await.is_err() {
                live.page.kill();
            }
        }
        let mut notes = self.browser.notes.lock().unwrap();
        if note.is_empty() {
            notes.remove(&key(w, profile));
        } else {
            notes.insert(key(w, profile), note.into());
        }
    }

    async fn browser_start(&self, w: &str, p: &Stored, url: &str, now: i64) -> Answer<Arc<Live>> {
        let mut all = self.browser.live.lock().await;
        if let Some(live) = all.get(&key(w, &p.id)) {
            return Ok(live.clone());
        }
        let (engine, fixture) = self.browser_engine()?;
        let (root, workspace, id) = (self.root.clone(), w.to_string(), p.id.clone());
        let held = tokio::task::spawn_blocking(move || {
            profile::hold(&root, &workspace, &id, "Agent Desk")
        })
        .await
        .map_err(err)?
        .map_err(|e| {
            if e.starts_with("browser profile in use") {
                "browser profile in use".to_string()
            } else {
                e
            }
        })?;
        let policy = if fixture {
            Policy::new(vec![])?
        } else {
            Policy::browsing(
                p.origins
                    .iter()
                    .map(|o| Origin::parse(o))
                    .collect::<Result<_, _>>()?,
            )?
        };
        let page = engine.open(&held.directory, policy).await?;
        let mut control = Control {
            owner: Owner::Human,
            generation: 1,
            private: true,
            verified: false,
            account: String::new(),
            attention: String::new(),
            activity: VecDeque::new(),
            location: Default::default(),
        };
        control.note(now, "Opened in human-only mode");
        match page.navigate(url).await {
            Ok(location) => control.location = location,
            Err(_) => control.attention = "The start page could not be opened.".into(),
        }
        let live = Arc::new(Live {
            page,
            _held: held,
            control: Mutex::new(control),
            turn: Default::default(),
        });
        self.browser.notes.lock().unwrap().remove(&key(w, &p.id));
        all.insert(key(w, &p.id), live.clone());
        Ok(live)
    }

    fn browser_grants<'a>(
        c: &'a Company,
        profile: &'a str,
    ) -> impl Iterator<Item = &'a contracts::responses::HarnessGrantView> {
        c.harness.browser_grants(profile)
    }

    pub(crate) async fn browser_action(
        &self,
        w: &str,
        mut c: Company,
        v: i64,
        action: Action,
        a: &Args,
        now: i64,
    ) -> Answer {
        let fixture = self
            .browser
            .engine
            .lock()
            .unwrap()
            .as_ref()
            .is_some_and(|e| e.1);
        match action {
            Action::BrowserProfiles => {
                let mut profiles = Vec::new();
                for p in c.browser.profiles.values() {
                    profiles.push(self.browser_view(w, p).await);
                }
                let grants = c
                    .harness
                    .browser_grants("")
                    .cloned()
                    .map(|mut grant| {
                        grant.active &= grant.remaining > 0
                            && c.harness.browser_bound(&grant.id, &c.browser, now);
                        grant
                    })
                    .collect();
                return Ok(json!(BrowserBoard {
                    engine: self.browser_engine_view(&Args::new()).await?,
                    profiles,
                    grants,
                }));
            }
            Action::BrowserProfile => {
                let text = |k: &str, max: usize| -> Answer<String> {
                    let s = get(a, k).trim();
                    if s.len() > max
                        || s.chars().any(char::is_control)
                        || memory::contains_credential(s)
                    {
                        return Err(format!("invalid {k}"));
                    }
                    Ok(s.into())
                };
                let name = text("name", 80)?;
                let mut origins = Vec::new();
                for raw in required(a, "origins")?
                    .split([',', ' ', '\n'])
                    .filter(|s| !s.is_empty())
                {
                    // Public DNS names only. Never a local or internal name.
                    let origin = Origin::parse(raw)
                        .ok()
                        .filter(Origin::public_name)
                        .map(|o| o.to_string())
                        .or_else(|| fixture.then(|| fixture_origin(raw)).flatten())
                        .ok_or("invalid origins")?;
                    if !origins.contains(&origin) {
                        origins.push(origin);
                    }
                }
                if name.is_empty() || origins.is_empty() || origins.len() > 8 {
                    return Err("invalid origins".into());
                }
                let mut next = Stored {
                    name,
                    origins,
                    account: text("account", 160)?,
                    check_url: text("check_url", 2048)?,
                    check_selector: text("check_selector", 120)?,
                    check_pointer: text("check_pointer", 120)?,
                    start: text("start", 2048)?,
                    ..Default::default()
                };
                if next.start.is_empty() {
                    next.start = format!("{}/", next.origins[0]);
                }
                let urls_ok = next.approves(&next.start)
                    && (next.check_url.is_empty() || next.approves(&next.check_url))
                    && (next.check_pointer.is_empty() || next.check_pointer.starts_with('/'))
                    && (next.check_pointer.is_empty() || next.check_selector.is_empty());
                if !urls_ok {
                    return Err("invalid check_url".into());
                }
                match a.get("id") {
                    None => {
                        if c.browser.profiles.len() >= 24 {
                            return Err("invalid count".into());
                        }
                        next.id = uid()[..13].to_string();
                        next.revision = 1;
                    }
                    Some(id) => {
                        let old = c.browser.profile(id)?;
                        if required(a, "revision")? != old.revision.to_string() {
                            return Err("stale version".into());
                        }
                        if self.browser.live.lock().await.contains_key(&key(w, id)) {
                            return Err("browser control changed".into());
                        }
                        next.id = old.id.clone();
                        // Any reviewed property change invalidates grants and verification.
                        next.revision = old.revision.checked_add(1).ok_or("stale version")?;
                    }
                }
                c.browser.seen.remove(&next.id);
                c.browser.profiles.insert(next.id.clone(), next.clone());
                self.save(w, v, &mut c, action.name(), "owner", now).await?;
                return Ok(json!(self.browser_view(w, &next).await));
            }
            _ => {}
        }
        let id = required(
            a,
            if action == Action::BrowserProfileRemove {
                "id"
            } else {
                "profile"
            },
        )?;
        let p = c.browser.profile(id)?.clone();
        match action {
            Action::BrowserProfileRemove | Action::BrowserClear => {
                if required(a, "confirm")? != p.id
                    || (action == Action::BrowserProfileRemove
                        && required(a, "revision")? != p.revision.to_string())
                {
                    return Err("stale version".into());
                }
                // Deleting local data cannot sign the account out on the website.
                self.browser_close(w, &p.id, false, "").await;
                let (root, workspace, profile) = (self.root.clone(), w.to_string(), p.id.clone());
                let remove = action == Action::BrowserProfileRemove;
                tokio::task::spawn_blocking(move || {
                    if remove {
                        profile::remove(&root, &workspace, &profile)
                    } else {
                        profile::hold(&root, &workspace, &profile, "cleanup")
                            .and_then(|held| profile::clear(&held))
                    }
                })
                .await
                .map_err(err)??;
                c.harness.revoke_browser(&p.id);
                c.browser.seen.remove(&p.id);
                if remove {
                    c.browser.profiles.remove(&p.id);
                } else if let Some(stored) = c.browser.profiles.get_mut(&p.id) {
                    stored.revision = stored.revision.checked_add(1).ok_or("stale version")?;
                    stored.verified_at = None;
                }
                self.save(w, v, &mut c, action.name(), "owner", now).await?;
                if remove {
                    return Ok(json!({"ok":true}));
                }
            }
            Action::BrowserOpen => {
                let url = a.get("url").map(String::as_str).unwrap_or(&p.start);
                if !p.can_browse(url) {
                    return Err("destination not approved".into());
                }
                self.browser_start(w, &p, url, now).await?;
            }
            Action::BrowserStatus => {
                if let Ok(live) = self.browser.get(w, &p.id).await {
                    if !live.page.alive() {
                        self.browser_close(
                            w,
                            &p.id,
                            false,
                            "The browser stopped. Open it again. Work is kept.",
                        )
                        .await;
                    } else if let Ok(_turn) = live.turn.try_lock() {
                        let location = live.page.location().await;
                        let notices = live.page.guard().await.unwrap_or_default();
                        let mut control = live.control.lock().unwrap();
                        if let Ok(location) = location {
                            control.location = location;
                        }
                        for notice in notices {
                            control.note(now, &notice);
                        }
                    }
                }
            }
            Action::BrowserStop => {
                self.browser_close(w, &p.id, true, "").await;
                if c.browser.seen.remove(&p.id).is_some() {
                    self.save(w, v, &mut c, action.name(), "owner", now).await?;
                }
            }
            Action::BrowserNavigate => {
                let live = self.browser.get(w, &p.id).await?;
                let url = required(a, "url")?;
                if !p.can_browse(url) {
                    return Err("destination not approved".into());
                }
                let _turn = live.turn.lock().await;
                if live.control.lock().unwrap().owner != Owner::Human {
                    return Err("browser control changed".into());
                }
                let location = live.page.navigate(url).await?;
                live.control.lock().unwrap().location = location;
            }
            Action::BrowserVerify => {
                let live = self.browser.get(w, &p.id).await?;
                let _turn = live.turn.lock().await;
                let ok = self.browser_identity(&p, &live).await;
                // Sensitive buffers go before anything else may look at the page.
                live.page.forget();
                {
                    let mut control = live.control.lock().unwrap();
                    control.verified = ok;
                    control.account = if ok { p.account.clone() } else { String::new() };
                    control.attention = if ok {
                        String::new()
                    } else {
                        "The expected account could not be verified. The tab stays in human-only mode.".into()
                    };
                    control.note(
                        now,
                        if ok {
                            "Account verified"
                        } else {
                            "Account not verified"
                        },
                    );
                }
                if let Some(stored) = c.browser.profiles.get_mut(&p.id) {
                    stored.verified_at = ok.then_some(now);
                }
                self.save(w, v, &mut c, action.name(), "owner", now).await?;
            }
            Action::BrowserRevoke => {
                c.harness.revoke_browser(&p.id);
                c.browser.seen.remove(&p.id);
                if let Ok(live) = self.browser.get(w, &p.id).await {
                    let mut control = live.control.lock().unwrap();
                    if control.owner != Owner::Human {
                        control.hand(Owner::Human, now, "Agent access revoked");
                    } else {
                        control.generation += 1;
                        control.note(now, "Agent access revoked");
                    }
                }
                self.save(w, v, &mut c, action.name(), "owner", now).await?;
            }
            Action::BrowserControl => {
                let live = self.browser.get(w, &p.id).await?;
                let to = required(a, "to")?;
                let _turn = live.turn.lock().await;
                let owner = live.control.lock().unwrap().owner;
                match (to, owner) {
                    ("agent", Owner::Human) | ("resume", Owner::Paused) => {
                        // Giving or returning control always needs current authority.
                        if get(a, "confirm") != "agent" {
                            return Err("stale authorization".into());
                        }
                        if c.data.paused {
                            return Err("workspace paused".into());
                        }
                        let granted = Self::browser_grants(&c, &p.id).any(|g| {
                            g.active
                                && g.remaining > 0
                                && c.harness.browser_bound(&g.id, &c.browser, now)
                        });
                        if !granted {
                            return Err("permission denied".into());
                        }
                        if !self.browser_recheck(&p, &live, now).await {
                            return Err("browser identity unverified".into());
                        }
                        live.page.forget();
                        let mut control = live.control.lock().unwrap();
                        control.attention.clear();
                        control.hand(Owner::Agent, now, "Control given to the agent");
                    }
                    ("pause", Owner::Agent) => {
                        live.control
                            .lock()
                            .unwrap()
                            .hand(Owner::Paused, now, "Paused");
                    }
                    ("human", _) => {
                        live.control
                            .lock()
                            .unwrap()
                            .hand(Owner::Human, now, "The owner took over");
                    }
                    _ => return Err("browser control changed".into()),
                }
                // An observation made for an earlier controller is never offered
                // again. Every change of controller is recorded.
                c.browser.seen.remove(&p.id);
                self.save(w, v, &mut c, action.name(), "owner", now).await?;
            }
            _ => return Err("unknown action".into()),
        }
        let current = c.browser.profile(&p.id)?.clone();
        Ok(json!(self.browser_view(w, &current).await))
    }

    pub(crate) async fn browser_grant(
        &self,
        w: &str,
        mut c: Company,
        v: i64,
        a: &Args,
        now: i64,
    ) -> Answer {
        let profile = required(a, "profile")?;
        let p = c.browser.profile(profile)?.clone();
        let scope = required(a, "scope")?;
        let minutes = if a.contains_key("minutes") {
            required(a, "minutes")?
                .parse::<i64>()
                .ok()
                .filter(|m| (1..=1440).contains(m))
                .ok_or("invalid minutes")?
        } else {
            60
        };
        let mut tool = json!({"kind":"browser","profile":p.id,"account":p.account,"scope":scope,
            "expires": now + minutes * 60});
        let confirm = match scope {
            "read" | "interact" if required(a, "confirm")? == "browser" => "local",
            "write" if required(a, "confirm")? == "external" => {
                // A write names its exact destination, account and content.
                let text = required(a, "text")?;
                if text.len() > 4000 || memory::contains_credential(text) {
                    return Err("invalid text".into());
                }
                for key in ["destination", "field", "submit", "receipt"] {
                    tool[key] = json!(required(a, key)?);
                }
                tool["content_sha256"] = json!(digest(text));
                c.browser
                    .writes
                    .insert(required(a, "id")?.into(), text.into());
                "external"
            }
            _ => return Err("invalid tool authorization".into()),
        };
        let mut fields = Args::from([
            ("id".into(), required(a, "id")?.into()),
            ("agent".into(), required(a, "agent")?.into()),
            ("objective".into(), required(a, "objective")?.into()),
            (
                "description".into(),
                a.get("description").cloned().unwrap_or_else(|| {
                    format!(
                        "Browser {scope} as {} on public HTTPS. Account and write sites: {}",
                        p.account,
                        p.origins.join(" ")
                    )
                }),
            ),
            (
                "recipe".into(),
                json!({"tool":tool,"metric":"browser_step","comparison":"eq","target":1})
                    .to_string(),
            ),
            ("confirm".into(), confirm.into()),
        ]);
        if let Some(uses) = a.get("uses") {
            fields.insert("uses".into(), uses.clone());
        }
        Box::pin(self.harness_action(w, c, v, Action::HarnessGrant, &fields, now)).await
    }

    /// Capture the page for the agent when it has none for this controller.
    pub(crate) async fn browser_refresh(&self, w: &str, c: &mut Company, now: i64) -> bool {
        let live: Vec<(String, Arc<Live>)> = self
            .browser
            .live
            .lock()
            .await
            .iter()
            .filter_map(|(k, l)| {
                k.strip_prefix(&format!("{w}/"))
                    .map(|p| (p.to_string(), l.clone()))
            })
            .collect();
        for (profile, live) in live {
            let (owner, generation) = {
                let control = live.control.lock().unwrap();
                (control.owner, control.generation)
            };
            if owner != Owner::Agent
                || c.browser
                    .seen
                    .get(&profile)
                    .is_some_and(|s| s.generation == generation)
            {
                continue;
            }
            let _turn = live.turn.lock().await;
            let Ok(snapshot) = live.page.snapshot().await else {
                continue;
            };
            // Control may have changed while the page was read.
            if live.control.lock().unwrap().generation != generation {
                continue;
            }
            c.browser.see(&profile, generation, &snapshot, now);
            return true;
        }
        false
    }

    /// Run or inspect one authorized browser step. `Err` beginning with
    /// "uncertain" means the site may have received an effect.
    pub(crate) async fn browser_execute(
        &self,
        w: &str,
        c: &Company,
        call: StepCall<'_>,
    ) -> (Answer<Evidence>, Option<(String, u32, Snapshot)>) {
        let StepCall {
            operation,
            grant,
            tool,
            step,
            page: page_pin,
            inspect,
            now,
        } = call;
        let Tool::Browser {
            profile,
            account,
            scope,
            expires,
            destination,
            field,
            submit,
            receipt,
            content_sha256,
        } = tool
        else {
            return (Err("invalid tool".into()), None);
        };
        let done = |r: Answer<Evidence>| (r, None);
        let Ok(p) = c.browser.profile(profile).cloned() else {
            return done(Err("revoked".into()));
        };
        let Some(step) = step.and_then(|s| serde_json::from_str::<Step>(s).ok()) else {
            return done(Err("invalid step".into()));
        };
        let write = scope == "write";
        let receipt_of = |found: &Value, live_account: &str| -> Answer<Evidence> {
            let content = found["content"].as_str().unwrap_or_default();
            let matches = found["account"].as_str() == Some(account)
                && Some(digest(content)) == *content_sha256;
            Ok(Evidence {
                baseline: None,
                observed: i64::from(matches),
                receipt: json!({"operation":operation,"action":"write","account":live_account,
                    "destination":destination.as_deref().map(|d| obscura::public_url(d).1),
                    "content_sha256":digest(content),"verified":"readback"})
                .to_string(),
            })
        };
        let readback = |live: Arc<Live>| {
            let url = format!("{}?op={operation}", receipt.clone().unwrap_or_default());
            async move {
                let probe = Probe {
                    url,
                    selector: String::new(),
                };
                let found = live.page.probe(&probe).await.ok()?;
                if found.landed != obscura::public_url(&probe.url).1 {
                    return None;
                }
                serde_json::from_str::<Value>(&found.text)
                    .ok()
                    .filter(|v| v["found"] == true)
            }
        };
        if inspect {
            if !write {
                return done(Err(if matches!(step.action.as_str(), "click" | "fill") {
                    "uncertain: interrupted after dispatch may have started".into()
                } else {
                    "interrupted".to_string()
                }));
            }
            // Never repeat the write. Only look for the original result.
            let open = self.browser.get(w, profile).await.ok();
            if open.as_ref().is_some_and(|live| !live.page.alive()) {
                self.browser_close(w, profile, false, "").await;
            }
            let live = match open.filter(|live| live.page.alive()) {
                Some(live) => live,
                None => match self.browser_start(w, &p, &p.start, now).await {
                    Ok(live) => live,
                    Err(_) => {
                        return done(Err("uncertain: browser unavailable for inspection".into()));
                    }
                },
            };
            let _turn = live.turn.lock().await;
            return done(match readback(live.clone()).await {
                Some(found) => receipt_of(&found, account),
                None => Err("uncertain: no result found on the site".into()),
            });
        }
        let Ok(live) = self.browser.get(w, profile).await else {
            return done(Err("browser not open".into()));
        };
        let _turn = live.turn.lock().await;
        let (generation, revision) = page_pin
            .split_once(':')
            .and_then(|(g, r)| Some((g.parse::<u32>().ok()?, r.parse::<u64>().ok()?)))
            .unwrap_or((0, 0));
        // Immediately before dispatch: controller, generation, expiry and account.
        let current = |live: &Live| {
            let control = live.control.lock().unwrap();
            control.owner == Owner::Agent && control.generation == generation
        };
        if !current(&live) {
            return done(Err("browser control changed".into()));
        }
        if *expires <= now || c.data.paused {
            return done(Err("revoked".into()));
        }
        if !self.browser_recheck(&p, &live, now).await || *account != p.account {
            return done(Err("browser identity unverified".into()));
        }
        if !current(&live) {
            return done(Err("browser control changed".into()));
        }
        let page = &live.page;
        let label = |action: &str, detail: &str| format!("Agent {action} {detail}");
        let outcome: Answer<Evidence> = async {
            let ok = |action: &str, extra: Value| {
                Ok(Evidence {
                    baseline: None,
                    observed: 1,
                    receipt: json!({"operation":operation,"action":action,"account":account,"detail":extra})
                        .to_string(),
                })
            };
            match step.action.as_str() {
                "observe" => ok("observe", Value::Null),
                "navigate" => {
                    if !p.can_browse(&step.url) {
                        return Err("destination not approved".into());
                    }
                    let at = page.navigate(&step.url).await?;
                    ok("navigate", json!(at.url))
                }
                "scroll" => {
                    page.scroll(f64::from(step.amount)).await?;
                    ok("scroll", json!(step.amount))
                }
                "check" => {
                    // The account was just reread from the reviewed page.
                    ok("check", json!(p.account))
                }
                "assist" => {
                    let mut control = live.control.lock().unwrap();
                    control.attention = format!(
                        "The agent asked for help: {}",
                        scrub(&step.reason, 200)
                    );
                    control.hand(Owner::Paused, now, "Agent requested human assistance");
                    Ok(Evidence {
                        baseline: None,
                        observed: 0,
                        receipt: json!({"operation":operation,"action":"assist"}).to_string(),
                    })
                }
                "click" | "fill" => {
                    let act = if step.action == "click" {
                        Act::Click
                    } else {
                        Act::Fill(step.text.clone())
                    };
                    match page.act(&step.element, revision, act).await {
                        Ok(()) => ok(&step.action, json!(step.element)),
                        Err(e)
                            if matches!(
                                e.as_str(),
                                "stale element"
                                    | "element not visible"
                                    | "destination not approved"
                                    | "action not allowed on this element"
                                    | "invalid input"
                            ) =>
                        {
                            Err(e)
                        }
                        // Sent or possibly sent. A click can save through autosave.
                        Err(_) => Err("uncertain: the page may have received the action".into()),
                    }
                }
                "write" => {
                    let text = c.browser.writes.get(grant).ok_or("revoked")?;
                    if Some(digest(text)) != *content_sha256 {
                        return Err("revoked".into());
                    }
                    let destination = destination.as_deref().unwrap_or_default();
                    page.navigate(&format!("{destination}?op={operation}")).await?;
                    let find = |snapshot: &Snapshot, wanted: &Option<String>, fill: bool| {
                        let mut hits = snapshot.items.iter().filter(|i| {
                            Some(&i.label) == wanted.as_ref()
                                && if fill { i.can_fill } else { i.can_click }
                        });
                        match (hits.next(), hits.next()) {
                            (Some(one), None) => Ok(one.id.clone()),
                            _ => Err("write target missing or ambiguous".to_string()),
                        }
                    };
                    let seen = page.snapshot().await?;
                    if seen.location.url != obscura::public_url(destination).1 {
                        return Err("destination not approved".into());
                    }
                    let target = find(&seen, field, true)?;
                    page.act(&target, seen.revision, Act::Fill(text.clone())).await?;
                    let seen = page.snapshot().await?;
                    if seen.location.url != obscura::public_url(destination).1 {
                        return Err("destination not approved".into());
                    }
                    let button = find(&seen, submit, false)?;
                    if !current(&live) {
                        return Err("browser control changed".into());
                    }
                    // From here the site may hold the write. Never send it twice.
                    let sent = page.act(&button, seen.revision, Act::Click).await;
                    for _ in 0..10 {
                        if let Some(found) = readback(live.clone()).await {
                            return receipt_of(&found, account);
                        }
                        tokio::time::sleep(Duration::from_millis(300)).await;
                    }
                    Err(match sent {
                        Err(e) if e == "stale element" || e == "element not visible" => e,
                        _ => "uncertain: no result found on the site".into(),
                    })
                }
                _ => Err("invalid step".into()),
            }
        }
        .await;
        let _ = page.guard().await;
        live.control.lock().unwrap().note(
            now,
            &label(
                &step.action,
                if outcome.is_ok() {
                    "done"
                } else {
                    "not completed"
                },
            ),
        );
        let snapshot = if current(&live) {
            page.snapshot().await.ok()
        } else {
            None
        };
        if let Some(snapshot) = &snapshot {
            live.control.lock().unwrap().location = snapshot.location.clone();
        }
        (outcome, snapshot.map(|s| (profile.clone(), generation, s)))
    }

    /// Store the page seen after a step and stop loops that make no progress.
    pub(crate) async fn browser_after(
        &self,
        w: &str,
        c: &mut Company,
        grant: &str,
        step: Option<&str>,
        seen: Option<(String, u32, Snapshot)>,
        now: i64,
    ) {
        let Some((profile, generation, snapshot)) = seen else {
            return;
        };
        c.browser.see(&profile, generation, &snapshot, now);
        let mark = digest(json!([step, snapshot.location.url, snapshot.text]).to_string());
        let progress = c.browser.progress.entry(grant.into()).or_default();
        if progress.mark == mark {
            progress.repeats += 1;
        } else {
            *progress = Progress { mark, repeats: 1 };
        }
        if progress.repeats >= NO_PROGRESS {
            progress.repeats = 0;
            c.browser.seen.remove(&profile);
            if let Ok(live) = self.browser.get(w, &profile).await {
                let mut control = live.control.lock().unwrap();
                if control.owner == Owner::Agent {
                    control.attention =
                        "Automation paused: repeated steps made no progress.".into();
                    control.hand(
                        Owner::Paused,
                        now,
                        "Paused after repeated steps without progress",
                    );
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn public_browsing_requires_a_new_grant_and_keeps_writes_scoped() {
        let p = Stored {
            id: "shop".into(),
            origins: vec!["https://shop.example.com".into()],
            account: "ada".into(),
            check_url: "https://shop.example.com/me".into(),
            revision: 1,
            ..Default::default()
        };
        let mut book = Book::default();
        book.profiles.insert(p.id.clone(), p.clone());
        let read: Tool = serde_json::from_value(json!({
            "kind":"browser","scope":"read","profile":p.id,"account":p.account,"expires":60
        }))
        .unwrap();
        let old = digest(
            json!([read.pin().unwrap(), p.id, p.revision, p.account, p.origins]).to_string(),
        );
        assert_ne!(book.bind(&read, 1).unwrap(), old);
        let other = "https://other.example.com/submit";
        assert!(p.can_browse(other));
        let write: Tool = serde_json::from_value(json!({
            "kind":"browser","scope":"write","profile":p.id,"account":p.account,"expires":60,
            "destination":other,"receipt":p.check_url,"field":"Text","submit":"Send",
            "content_sha256":"ab".repeat(32)
        }))
        .unwrap();
        assert!(write.pin().is_ok());
        assert!(book.bind(&write, 1).is_err());
    }

    #[test]
    fn bundled_engine_needs_a_built_in_digest_and_the_file_beside_the_program() {
        let folder = tempfile::tempdir().unwrap();
        let digest = "ab".repeat(32);
        assert!(bundled(folder.path(), Some(&digest)).is_none());
        std::fs::create_dir(folder.path().join("browser-engine")).unwrap();
        std::fs::write(folder.path().join("browser-engine/obscura.exe"), b"x").unwrap();
        assert!(bundled(folder.path(), None).is_none());
        assert!(bundled(folder.path(), Some("")).is_none());
        assert!(bundled(folder.path(), Some("not a digest")).is_none());
        let pin = bundled(folder.path(), Some(&digest)).unwrap();
        assert_eq!(pin.sha256, digest);
        assert!(pin.executable.ends_with("browser-engine/obscura.exe"));
    }
}
