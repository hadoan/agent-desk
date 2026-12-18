//! One live tab in one engine process for one profile. The same tab serves the
//! person and the agent. Switching control never reconnects, reloads or
//! creates a browser context. Everything read from the page is untrusted.
use super::{
    cdp::{Cdp, Frame},
    egress::{Egress, Origin, Policy},
    launch::{EnginePin, Process},
};
use serde_json::{Value, json};
use std::{
    future::Future,
    path::Path,
    pin::Pin,
    sync::{
        Mutex,
        atomic::{AtomicU64, Ordering},
    },
    time::Duration,
};

type Result<T> = std::result::Result<T, String>;
pub type Fut<'a, T> = Pin<Box<dyn Future<Output = Result<T>> + Send + 'a>>;

const CALL: Duration = Duration::from_secs(45);
const QUICK: Duration = Duration::from_secs(10);
pub const VIEWPORT: (u32, u32) = (1280, 800);
const MAX_SCRIPT_REPLY: usize = 256 * 1024;
pub const MAX_ITEMS: usize = 60;
pub const MAX_TEXT: usize = 4000;
pub const MAX_PROBE: usize = 64 * 1024;

/// Where the tab is. `url` has no query or fragment.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Location {
    pub origin: String,
    pub url: String,
    pub title: String,
    /// Changes whenever a new document loads.
    pub document: String,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Pointer {
    Move,
    Down,
    Up,
}

/// Human input. Pointer positions are fractions of the viewport, 0 to 1.
#[derive(Clone, Debug, PartialEq)]
pub enum Input {
    Pointer {
        kind: Pointer,
        x: f64,
        y: f64,
    },
    Wheel {
        x: f64,
        y: f64,
        dx: f64,
        dy: f64,
    },
    Key {
        down: bool,
        key: String,
        code: String,
        text: String,
        modifiers: u8,
    },
    Text(String),
}

/// One visible interactive element. No values, hidden fields or link targets.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Item {
    pub id: String,
    pub role: String,
    pub label: String,
    pub can_click: bool,
    pub can_fill: bool,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Snapshot {
    pub location: Location,
    pub revision: u64,
    pub items: Vec<Item>,
    pub text: String,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Act {
    Click,
    Fill(String),
}

/// A reviewed read of one fixed URL in a separate short-lived tab.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Probe {
    pub url: String,
    /// CSS selector for an HTML page. Empty reads the whole body text.
    pub selector: String,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Probed {
    /// Final URL without query or fragment, as reported by the engine.
    pub landed: String,
    pub text: String,
}

/// The surface the engine crate drives. A fake implements it for fast tests.
pub trait Page: Send + Sync {
    fn navigate<'a>(&'a self, url: &'a str) -> Fut<'a, Location>;
    fn location(&self) -> Fut<'_, Location>;
    fn frame_after(&self, after: u64, within: Duration) -> Fut<'_, Option<Frame>>;
    fn input(&self, input: Input) -> Fut<'_, ()>;
    fn snapshot(&self) -> Fut<'_, Snapshot>;
    fn act<'a>(&'a self, item: &'a str, revision: u64, act: Act) -> Fut<'a, ()>;
    fn scroll(&self, dy: f64) -> Fut<'_, ()>;
    fn probe<'a>(&'a self, probe: &'a Probe) -> Fut<'a, Probed>;
    /// Close stray tabs and report refused destinations. Origins only.
    fn guard(&self) -> Fut<'_, Vec<String>>;
    /// Drop buffered pixels and events held by the controller.
    fn forget(&self);
    fn alive(&self) -> bool;
    /// Disconnect, wait for the engine to save storage, then stop it.
    fn close(&self) -> Fut<'_, ()>;
    /// Stop the engine at once without waiting for storage.
    fn kill(&self);
}

pub trait Engine: Send + Sync {
    fn open<'a>(&'a self, profile: &'a Path, policy: Policy) -> Fut<'a, Box<dyn Page>>;
}

/// The real engine behind a pinned executable.
pub struct Obscura {
    pub pin: EnginePin,
}

impl Engine for Obscura {
    fn open<'a>(&'a self, profile: &'a Path, policy: Policy) -> Fut<'a, Box<dyn Page>> {
        Box::pin(async move {
            let session = Session::open(&self.pin, profile, policy).await?;
            Ok(Box::new(session) as Box<dyn Page>)
        })
    }
}

struct Seen {
    revision: u64,
    document: String,
    items: Vec<(String, Value, String)>,
}

pub struct Session {
    pub(super) cdp: Cdp,
    pub(super) process: Mutex<Process>,
    egress: Egress,
    policy: Policy,
    target: String,
    pub(super) session: String,
    seen: Mutex<Option<Seen>>,
    revision: AtomicU64,
}

const OBSERVE: &str = r#"(() => {
  const sens = /pass|otp|one-time|code|token|secret|card|cvv|cvc|ssn|pin/i;
  const clean = s => String(s || '').replace(/\s+/g, ' ').trim().slice(0, 120);
  const shown = el => { const r = el.getBoundingClientRect(); const st = getComputedStyle(el);
    return r.width > 1 && r.height > 1 && st.visibility !== 'hidden' && st.display !== 'none'
      && r.bottom > 0 && r.right > 0 && r.top < innerHeight && r.left < innerWidth; };
  const path = el => { const p = []; while (el && el !== document.documentElement) {
    p.unshift(Array.prototype.indexOf.call(el.parentNode.children, el)); el = el.parentNode; } return p; };
  const items = [];
  for (const el of document.querySelectorAll('a[href],button,input,textarea,select,[role=button],[role=link]')) {
    if (items.length >= 60) break;
    const tag = el.tagName.toLowerCase(); const type = (el.getAttribute('type') || '').toLowerCase();
    if (type === 'hidden' || type === 'file' || el.disabled || !shown(el)) continue;
    const sensitive = type === 'password' || sens.test(el.getAttribute('autocomplete') || '')
      || sens.test(el.getAttribute('name') || '') || sens.test(el.id || '');
    const r = el.getBoundingClientRect();
    const role = (tag === 'a' || el.getAttribute('role') === 'link') ? 'link'
      : (tag === 'button' || type === 'submit' || type === 'button' || el.getAttribute('role') === 'button') ? 'button'
      : tag === 'select' ? 'select' : 'field';
    const label = sensitive ? '' : clean(el.getAttribute('aria-label')
      || (el.labels && el.labels[0] && el.labels[0].firstChild && el.labels[0].firstChild.textContent)
      || el.getAttribute('placeholder') || (role === 'field' ? '' : el.textContent) || el.getAttribute('title'));
    items.push({ path: path(el), role, label, sensitive, href: tag === 'a' ? String(el.href) : '',
      blank: el.getAttribute('target') === '_blank',
      sig: [tag, type, role, label, Math.round(r.x), Math.round(r.y), Math.round(r.width), Math.round(r.height)].join('|') });
  }
  const text = (document.body ? document.body.innerText : '').replace(/[ \t]+/g, ' ').slice(0, 4000);
  return JSON.stringify({ items, text });
})()"#;

const RESOLVE: &str = r#"((path, sig, focus) => {
  let el = document.documentElement;
  for (const i of path) { el = el && el.children[i]; }
  if (!el) return 'gone';
  const tag = el.tagName.toLowerCase(); const type = (el.getAttribute('type') || '').toLowerCase();
  const r = el.getBoundingClientRect(); const st = getComputedStyle(el);
  if (!(r.width > 1 && r.height > 1 && st.visibility !== 'hidden' && st.display !== 'none'
    && r.bottom > 0 && r.right > 0 && r.top < innerHeight && r.left < innerWidth) || el.disabled) return 'hidden';
  const parts = sig.split('|');
  const now = [tag, type, parts[2], parts[3], Math.round(r.x), Math.round(r.y), Math.round(r.width), Math.round(r.height)].join('|');
  if (now !== sig) return 'changed';
  const x = r.x + r.width / 2, y = r.y + r.height / 2;
  const hit = document.elementFromPoint(x, y);
  if (!hit || !(hit === el || el.contains(hit) || (hit.control === el))) return 'covered';
  if (focus) { el.focus(); if (el.select) el.select(); if (document.activeElement !== el) return 'unfocused'; }
  return JSON.stringify([x, y]);
})"#;

fn sanitize(text: &str, limit: usize) -> String {
    text.chars()
        .filter(|c| !c.is_control() || *c == '\n')
        .take(limit)
        .collect()
}

/// Strip query, fragment and userinfo. Query strings often carry tokens.
pub fn public_url(raw: &str) -> (String, String) {
    match reqwest::Url::parse(raw) {
        Ok(url) if matches!(url.scheme(), "http" | "https") => {
            let origin = Origin::of(&url).map(|o| o.to_string()).unwrap_or_default();
            (origin.clone(), format!("{origin}{}", url.path()))
        }
        Ok(url) if url.as_str() == "about:blank" => (String::new(), "about:blank".into()),
        _ => (String::new(), String::new()),
    }
}

impl Session {
    pub async fn open(pin: &EnginePin, profile: &Path, policy: Policy) -> Result<Self> {
        let egress = Egress::start(policy.clone()).await?;
        let (pin, dir, port) = (pin.clone(), profile.to_path_buf(), egress.port());
        let process = tokio::task::spawn_blocking(move || Process::start(&pin, &dir, port))
            .await
            .map_err(|_| "browser engine unavailable")??;
        let cdp = Cdp::connect(process.port, &process.token).await?;
        let created = cdp
            .call(
                None,
                "Target.createTarget",
                json!({"url": "about:blank"}),
                CALL,
            )
            .await?;
        let target = created["targetId"]
            .as_str()
            .ok_or("engine target")?
            .to_string();
        let attached = cdp
            .call(
                None,
                "Target.attachToTarget",
                json!({"targetId": target, "flatten": true}),
                CALL,
            )
            .await?;
        let session = attached["sessionId"]
            .as_str()
            .ok_or("engine session")?
            .to_string();
        let this = Self {
            cdp,
            process: Mutex::new(process),
            egress,
            policy,
            target,
            session,
            seen: Mutex::new(None),
            revision: AtomicU64::new(0),
        };
        this.page("Page.enable", json!({})).await?;
        this.page(
            "Emulation.setDeviceMetricsOverride",
            json!({"width": VIEWPORT.0, "height": VIEWPORT.1, "deviceScaleFactor": 1, "mobile": false}),
        )
        .await?;
        this.page(
            "Page.startScreencast",
            json!({"format": "jpeg", "quality": 70, "everyNthFrame": 1}),
        )
        .await?;
        Ok(this)
    }

    async fn page(&self, method: &str, params: Value) -> Result<Value> {
        self.cdp
            .call(Some(&self.session), method, params, CALL)
            .await
    }

    pub(super) async fn script(&self, session: &str, expression: &str) -> Result<String> {
        let reply = self
            .cdp
            .call(
                Some(session),
                "Runtime.evaluate",
                json!({"expression": expression, "returnByValue": true}),
                CALL,
            )
            .await?;
        if reply.get("exceptionDetails").is_some() {
            return Err("page script failed".into());
        }
        match &reply["result"]["value"] {
            Value::String(text) if text.len() <= MAX_SCRIPT_REPLY => Ok(text.clone()),
            Value::Null => Ok(String::new()),
            _ => Err("page reply refused".into()),
        }
    }

    async fn locate(&self) -> Result<Location> {
        let tree = self.page("Page.getFrameTree", json!({})).await?;
        let frame = &tree["frameTree"]["frame"];
        let info = self
            .cdp
            .call(
                None,
                "Target.getTargetInfo",
                json!({"targetId": self.target}),
                QUICK,
            )
            .await?;
        let (origin, url) = public_url(frame["url"].as_str().unwrap_or_default());
        Ok(Location {
            origin,
            url,
            title: sanitize(
                info["targetInfo"]["title"].as_str().unwrap_or_default(),
                120,
            ),
            document: frame["loaderId"].as_str().unwrap_or_default().to_string(),
        })
    }

    fn approved(&self, raw: &str) -> Result<reqwest::Url> {
        let url = reqwest::Url::parse(raw).map_err(|_| "destination not approved")?;
        let allowed = url.username().is_empty()
            && url.password().is_none()
            && Origin::of(&url).is_some_and(|o| self.policy.allows(&o));
        allowed
            .then_some(url)
            .ok_or("destination not approved".into())
    }

    async fn resolve(&self, item: &str, revision: u64, focus: bool) -> Result<(f64, f64, String)> {
        let (path, signature, href) = {
            let seen = self.seen.lock().unwrap();
            let seen = seen.as_ref().filter(|s| s.revision == revision);
            let seen = seen.ok_or("stale element")?;
            let entry = seen.items.iter().find(|(id, _, _)| id == item);
            let (_, entry, href) = entry.ok_or("stale element")?;
            (entry["path"].clone(), entry["sig"].clone(), href.clone())
        };
        let document = self
            .seen
            .lock()
            .unwrap()
            .as_ref()
            .map(|s| s.document.clone());
        if Some(self.locate().await?.document) != document {
            return Err("stale element".into());
        }
        let found = self
            .script(
                &self.session,
                &format!("{RESOLVE}({path},{signature},{focus})"),
            )
            .await?;
        let point: Vec<f64> = serde_json::from_str(&found).map_err(|_| match found.as_str() {
            "hidden" | "covered" => "element not visible",
            _ => "stale element",
        })?;
        match point[..] {
            [x, y] if x.is_finite() && y.is_finite() => Ok((x, y, href)),
            _ => Err("stale element".into()),
        }
    }

    async fn click_at(&self, x: f64, y: f64) -> Result<()> {
        for kind in ["mouseMoved", "mousePressed", "mouseReleased"] {
            self.page(
                "Input.dispatchMouseEvent",
                json!({"type": kind, "x": x, "y": y, "button": "left", "clickCount": 1}),
            )
            .await?;
        }
        Ok(())
    }
}

impl Page for Session {
    fn navigate<'a>(&'a self, url: &'a str) -> Fut<'a, Location> {
        Box::pin(async move {
            let url = self.approved(url)?;
            *self.seen.lock().unwrap() = None;
            self.page("Page.navigate", json!({"url": url.as_str()}))
                .await
                .map_err(|e| {
                    if e.contains("403") || e.contains("blocked") {
                        "destination not approved".to_string()
                    } else {
                        "navigation failed".to_string()
                    }
                })?;
            self.locate().await
        })
    }

    fn location(&self) -> Fut<'_, Location> {
        Box::pin(self.locate())
    }

    fn frame_after(&self, after: u64, within: Duration) -> Fut<'_, Option<Frame>> {
        Box::pin(async move { Ok(self.cdp.frame_after(after, within).await) })
    }

    fn input(&self, input: Input) -> Fut<'_, ()> {
        Box::pin(async move {
            let unit = |v: f64| v.is_finite() && (0.0..=1.0).contains(&v);
            let (method, params) = match input {
                Input::Pointer { kind, x, y } if unit(x) && unit(y) => (
                    "Input.dispatchMouseEvent",
                    json!({"type": match kind {
                        Pointer::Move => "mouseMoved",
                        Pointer::Down => "mousePressed",
                        Pointer::Up => "mouseReleased",
                    }, "x": (x * f64::from(VIEWPORT.0)).round(), "y": (y * f64::from(VIEWPORT.1)).round(),
                    "button": if kind == Pointer::Move { "none" } else { "left" }, "clickCount": 1}),
                ),
                Input::Wheel { x, y, dx, dy }
                    if unit(x) && unit(y) && dx.abs() <= 4000.0 && dy.abs() <= 4000.0 =>
                {
                    (
                        "Input.dispatchMouseEvent",
                        json!({"type": "mouseWheel", "x": (x * f64::from(VIEWPORT.0)).round(),
                        "y": (y * f64::from(VIEWPORT.1)).round(), "deltaX": dx, "deltaY": dy}),
                    )
                }
                Input::Key {
                    down,
                    key,
                    code,
                    text,
                    modifiers,
                } if key.chars().count() <= 32 && code.len() <= 32 && text.chars().count() <= 8 => {
                    (
                        "Input.dispatchKeyEvent",
                        json!({"type": if down { "keyDown" } else { "keyUp" }, "key": key, "code": code,
                    "text": if down { text } else { String::new() }, "modifiers": modifiers & 15}),
                    )
                }
                Input::Text(text) if text.len() <= 16 * 1024 => {
                    ("Input.insertText", json!({"text": text}))
                }
                _ => return Err("invalid input".into()),
            };
            *self.seen.lock().unwrap() = None;
            self.page(method, params).await.map(|_| ())
        })
    }

    fn snapshot(&self) -> Fut<'_, Snapshot> {
        Box::pin(async move {
            let location = self.locate().await?;
            let raw = self.script(&self.session, OBSERVE).await?;
            let parsed: Value = serde_json::from_str(&raw).map_err(|_| "page reply refused")?;
            let revision = self.revision.fetch_add(1, Ordering::AcqRel) + 1;
            let mut items = Vec::new();
            let mut held = Vec::new();
            for (n, entry) in parsed["items"]
                .as_array()
                .ok_or("page reply refused")?
                .iter()
                .take(MAX_ITEMS)
                .enumerate()
            {
                let role = match entry["role"].as_str() {
                    Some(role @ ("link" | "button" | "field" | "select")) => role,
                    _ => continue,
                };
                let path_ok = entry["path"]
                    .as_array()
                    .is_some_and(|p| p.len() <= 64 && p.iter().all(Value::is_u64));
                if !path_ok || !entry["sig"].is_string() {
                    continue;
                }
                let sensitive = entry["sensitive"].as_bool().unwrap_or(true);
                let href = entry["href"].as_str().unwrap_or_default();
                let leaves = role == "link"
                    && (entry["blank"].as_bool().unwrap_or(true) || self.approved(href).is_err());
                let id = format!("e{revision}-{n}");
                items.push(Item {
                    id: id.clone(),
                    role: role.to_string(),
                    label: sanitize(entry["label"].as_str().unwrap_or_default(), 120),
                    can_click: role != "field" && role != "select" && !leaves && !sensitive,
                    can_fill: role == "field" && !sensitive,
                });
                held.push((id, entry.clone(), href.to_string()));
            }
            *self.seen.lock().unwrap() = Some(Seen {
                revision,
                document: location.document.clone(),
                items: held,
            });
            Ok(Snapshot {
                location,
                revision,
                items,
                text: sanitize(parsed["text"].as_str().unwrap_or_default(), MAX_TEXT),
            })
        })
    }

    fn act<'a>(&'a self, item: &'a str, revision: u64, act: Act) -> Fut<'a, ()> {
        Box::pin(async move {
            let fill = matches!(act, Act::Fill(_));
            let (x, y, href) = self.resolve(item, revision, fill).await?;
            // The element list is single use. Any action invalidates it.
            let entry = self.seen.lock().unwrap().take();
            let entry = entry
                .and_then(|s| s.items.into_iter().find(|(id, _, _)| id == item))
                .ok_or("stale element")?;
            let role = entry.1["role"].as_str().unwrap_or_default().to_string();
            let sensitive = entry.1["sensitive"].as_bool().unwrap_or(true);
            match act {
                Act::Click if role == "link" => {
                    if entry.1["blank"].as_bool().unwrap_or(true) || self.approved(&href).is_err() {
                        return Err("destination not approved".into());
                    }
                    self.click_at(x, y).await
                }
                Act::Click if role == "button" && !sensitive => self.click_at(x, y).await,
                Act::Fill(text) if role == "field" && !sensitive && text.len() <= 8 * 1024 => self
                    .page("Input.insertText", json!({"text": text}))
                    .await
                    .map(|_| ()),
                _ => Err("action not allowed on this element".into()),
            }
        })
    }

    fn scroll(&self, dy: f64) -> Fut<'_, ()> {
        Box::pin(async move {
            if !dy.is_finite() || dy.abs() > 4000.0 {
                return Err("invalid input".into());
            }
            *self.seen.lock().unwrap() = None;
            self.page(
                "Input.dispatchMouseEvent",
                json!({"type": "mouseWheel", "x": VIEWPORT.0 / 2, "y": VIEWPORT.1 / 2, "deltaX": 0, "deltaY": dy}),
            )
            .await
            .map(|_| ())
        })
    }

    fn probe<'a>(&'a self, probe: &'a Probe) -> Fut<'a, Probed> {
        Box::pin(async move {
            let url = self.approved(&probe.url)?;
            if probe.selector.len() > 120 || probe.selector.chars().any(char::is_control) {
                return Err("invalid check".into());
            }
            let created = self
                .cdp
                .call(
                    None,
                    "Target.createTarget",
                    json!({"url": url.as_str()}),
                    CALL,
                )
                .await
                .map_err(|_| "check unavailable")?;
            let target = created["targetId"]
                .as_str()
                .ok_or("engine target")?
                .to_string();
            let outcome = async {
                let attached = self
                    .cdp
                    .call(
                        None,
                        "Target.attachToTarget",
                        json!({"targetId": target, "flatten": true}),
                        CALL,
                    )
                    .await?;
                let session = attached["sessionId"].as_str().ok_or("engine session")?;
                let info = self
                    .cdp
                    .call(
                        None,
                        "Target.getTargetInfo",
                        json!({"targetId": target}),
                        QUICK,
                    )
                    .await?;
                let expression = if probe.selector.is_empty() {
                    "(document.body ? document.body.innerText : '').slice(0, 65536)".to_string()
                } else {
                    format!(
                        "((document.querySelector({}) || {{}}).textContent || '').slice(0, 65536)",
                        serde_json::to_string(&probe.selector).map_err(|_| "invalid check")?
                    )
                };
                let text = self.script(session, &expression).await?;
                Ok::<_, String>(Probed {
                    landed: public_url(info["targetInfo"]["url"].as_str().unwrap_or_default()).1,
                    text: sanitize(&text, MAX_PROBE),
                })
            }
            .await;
            let _ = self
                .cdp
                .call(
                    None,
                    "Target.closeTarget",
                    json!({"targetId": target}),
                    QUICK,
                )
                .await;
            outcome
        })
    }

    fn guard(&self) -> Fut<'_, Vec<String>> {
        Box::pin(async move {
            let mut notices: Vec<String> = self
                .egress
                .take_blocked()
                .into_iter()
                .map(|origin| format!("Blocked {origin}"))
                .collect();
            let targets = self
                .cdp
                .call(None, "Target.getTargets", json!({}), QUICK)
                .await?;
            for info in targets["targetInfos"].as_array().into_iter().flatten() {
                if let Some(id) = info["targetId"].as_str().filter(|id| *id != self.target) {
                    let _ = self
                        .cdp
                        .call(None, "Target.closeTarget", json!({"targetId": id}), QUICK)
                        .await;
                    notices.push("Closed an extra tab".into());
                }
            }
            Ok(notices)
        })
    }

    fn forget(&self) {
        self.cdp.clear();
        *self.seen.lock().unwrap() = None;
    }

    fn alive(&self) -> bool {
        !self.cdp.closed() && self.process.lock().unwrap().running()
    }

    fn close(&self) -> Fut<'_, ()> {
        Box::pin(async move {
            let (port, token) = {
                let process = self.process.lock().unwrap();
                (process.port, process.token.clone())
            };
            self.cdp.close().await;
            // The engine frees its only controller slot after it has merged and
            // saved this connection's storage. A new connection being accepted
            // therefore proves the profile is on disk.
            let deadline = tokio::time::Instant::now() + Duration::from_secs(8);
            let mut saved = false;
            while tokio::time::Instant::now() < deadline && self.process.lock().unwrap().running() {
                if let Ok(probe) = Cdp::connect(port, &token).await {
                    probe.close().await;
                    saved = true;
                    break;
                }
                tokio::time::sleep(Duration::from_millis(25)).await;
            }
            tokio::time::sleep(Duration::from_millis(50)).await;
            self.process.lock().unwrap().kill();
            if saved {
                Ok(())
            } else {
                Err("browser session may not be saved".into())
            }
        })
    }

    fn kill(&self) {
        self.process.lock().unwrap().kill();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn shared_urls_lose_queries_fragments_and_userinfo() {
        assert_eq!(
            public_url("https://shop.example/a/b?token=secret#frag"),
            (
                "https://shop.example".into(),
                "https://shop.example/a/b".into()
            )
        );
        assert_eq!(public_url("about:blank").1, "about:blank");
        assert_eq!(
            public_url("file:///c:/private/x"),
            (String::new(), String::new())
        );
        assert_eq!(public_url("javascript:alert(1)").1, "");
    }

    #[test]
    fn page_text_loses_control_characters_and_is_bounded() {
        assert_eq!(sanitize("a\u{0}b\u{1b}[31m\nc", 100), "ab[31m\nc");
        assert_eq!(sanitize(&"x".repeat(10_000), MAX_TEXT).len(), MAX_TEXT);
    }
}
