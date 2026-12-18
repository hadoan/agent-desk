//! One controller connection to one engine. The connection owns the tab:
//! Obscura v0.2.9 gives each connection its own targets and discards them on
//! disconnect, so this handle must live as long as the page does.
use super::ws::{self, Incoming};
use serde_json::{Value, json};
use std::{
    collections::HashMap,
    sync::{
        Arc, Mutex,
        atomic::{AtomicBool, AtomicU64, Ordering},
    },
    time::Duration,
};
use tokio::sync::{Mutex as AsyncMutex, Notify, oneshot};

type Result<T> = std::result::Result<T, String>;

/// Latest viewport image. Held in memory only and replaced by newer frames.
#[derive(Clone, Debug)]
pub struct Frame {
    pub sequence: u64,
    /// Base64 JPEG exactly as the engine produced it.
    pub data: Arc<str>,
    pub width: u32,
    pub height: u32,
}

#[derive(Default)]
struct Shared {
    pending: Mutex<HashMap<u64, oneshot::Sender<Result<Value>>>>,
    frame: Mutex<Option<Frame>>,
    frames: AtomicU64,
    changed: Notify,
    closed: AtomicBool,
}

pub(crate) struct Cdp {
    writer: Arc<AsyncMutex<ws::Writer>>,
    shared: Arc<Shared>,
    next: AtomicU64,
    reader: tokio::task::JoinHandle<()>,
}

impl Cdp {
    pub(crate) async fn connect(port: u16, token: &str) -> Result<Self> {
        let (mut reader, writer) = ws::connect(port, "/devtools/browser", token).await?;
        let writer = Arc::new(AsyncMutex::new(writer));
        let shared = Arc::new(Shared::default());
        let (w, s) = (writer.clone(), shared.clone());
        let reader = tokio::spawn(async move {
            // Acknowledgements use ids from the top half of the range.
            let mut ack = 1u64 << 52;
            loop {
                let text = match reader.next().await {
                    Ok(Incoming::Text(text)) => text,
                    Ok(Incoming::Ping(payload)) => {
                        let _ = w.lock().await.pong(&payload).await;
                        continue;
                    }
                    _ => break,
                };
                let Ok(mut message) = serde_json::from_str::<Value>(&text) else {
                    break;
                };
                if let Some(id) = message["id"].as_u64() {
                    let waiter = s.pending.lock().unwrap().remove(&id);
                    if let Some(waiter) = waiter {
                        let _ = waiter.send(match message.get("error") {
                            Some(error) => Err(format!(
                                "engine refused: {}",
                                error["message"].as_str().unwrap_or("unknown")
                            )),
                            None => Ok(message["result"].take()),
                        });
                    }
                    continue;
                }
                let Some(method) = message["method"].as_str().map(str::to_owned) else {
                    continue;
                };
                let session = message["sessionId"].as_str().map(str::to_owned);
                let mut params = message["params"].take();
                if method == "Page.screencastFrame" {
                    ack += 1;
                    let reply = json!({"id": ack, "method": "Page.screencastFrameAck",
                        "params": {"sessionId": params["sessionId"]}, "sessionId": session});
                    let _ = w.lock().await.text(&reply.to_string()).await;
                    if let Value::String(data) = params["data"].take() {
                        let meta = &params["metadata"];
                        let frame = Frame {
                            sequence: s.frames.fetch_add(1, Ordering::AcqRel) + 1,
                            data: data.into(),
                            width: meta["deviceWidth"].as_f64().unwrap_or(0.0) as u32,
                            height: meta["deviceHeight"].as_f64().unwrap_or(0.0) as u32,
                        };
                        // Only the newest frame is kept. Older ones are dropped.
                        *s.frame.lock().unwrap() = Some(frame);
                    }
                }
                s.changed.notify_waiters();
            }
            s.closed.store(true, Ordering::Release);
            for (_, waiter) in s.pending.lock().unwrap().drain() {
                let _ = waiter.send(Err("engine connection lost".into()));
            }
            s.changed.notify_waiters();
        });
        Ok(Self {
            writer,
            shared,
            next: AtomicU64::new(1),
            reader,
        })
    }

    pub(crate) fn closed(&self) -> bool {
        self.shared.closed.load(Ordering::Acquire)
    }

    pub(crate) async fn call(
        &self,
        session: Option<&str>,
        method: &str,
        params: Value,
        within: Duration,
    ) -> Result<Value> {
        if self.closed() {
            return Err("engine connection lost".into());
        }
        let id = self.next.fetch_add(1, Ordering::AcqRel);
        let (tx, rx) = oneshot::channel();
        self.shared.pending.lock().unwrap().insert(id, tx);
        let mut message = json!({"id": id, "method": method, "params": params});
        if let Some(session) = session {
            message["sessionId"] = session.into();
        }
        let sent = self.writer.lock().await.text(&message.to_string()).await;
        let outcome = match sent {
            Err(error) => Err(error),
            Ok(()) => match tokio::time::timeout(within, rx).await {
                Ok(Ok(reply)) => reply,
                Ok(Err(_)) => Err("engine connection lost".into()),
                Err(_) => Err("engine timeout".into()),
            },
        };
        self.shared.pending.lock().unwrap().remove(&id);
        outcome
    }

    pub(crate) fn frame(&self) -> Option<Frame> {
        self.shared.frame.lock().unwrap().clone()
    }

    /// Wait until a frame newer than `after` exists, a connection ends or time runs out.
    pub(crate) async fn frame_after(&self, after: u64, within: Duration) -> Option<Frame> {
        let deadline = tokio::time::Instant::now() + within;
        loop {
            let changed = self.shared.changed.notified();
            if let Some(frame) = self.frame().filter(|f| f.sequence > after) {
                return Some(frame);
            }
            if self.closed() || tokio::time::timeout_at(deadline, changed).await.is_err() {
                return None;
            }
        }
    }

    /// Forget buffered pixels and events, for example after private input.
    pub(crate) fn clear(&self) {
        *self.shared.frame.lock().unwrap() = None;
    }

    pub(crate) async fn close(&self) {
        self.writer.lock().await.close().await;
    }
}

impl Drop for Cdp {
    fn drop(&mut self) {
        self.reader.abort();
    }
}
