//! Obscura browser engine adapter. Rust drives the engine directly over CDP.
//! No Chrome, Chromium, Playwright, Node.js or Python is involved.
mod cdp;
pub mod egress;
mod launch;
pub mod profile;
#[cfg(test)]
mod real;
mod session;
mod ws;

pub use cdp::Frame;
pub use egress::{Origin, Policy};
pub use launch::{EnginePin, digest};
pub use session::{
    Act, Engine, Fut, Input, Item, Location, MAX_ITEMS, MAX_PROBE, MAX_TEXT, Obscura, Page,
    Pointer, Probe, Probed, Session, Snapshot, VIEWPORT, public_url,
};
