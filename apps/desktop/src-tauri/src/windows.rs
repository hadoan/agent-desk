//! Device preferences are local to the interactive desktop. No broker, worker
//! or external client receives an operation for either Windows integration.
mod shortcut;
mod startup;

use serde_json::{Value, json};
use std::{collections::BTreeMap, path::PathBuf, sync::Mutex};
use tauri::{AppHandle, Manager, WebviewWindow};

type Result<T> = std::result::Result<T, &'static str>;
const UNAVAILABLE: &str = "Windows settings unavailable";
const INVALID: &str = "Invalid desktop preference";

struct Preferences {
    shortcut: Mutex<shortcut::Setting>,
    startup: Mutex<()>,
}

pub(super) fn initialize(app: &AppHandle) {
    let root = std::env::var_os("AGENTDESK_DATA_DIR")
        .map(PathBuf::from)
        .or_else(|| {
            app.path()
                .local_data_dir()
                .ok()
                .map(|p| p.join("AgentDesk"))
        });
    app.manage(Preferences {
        shortcut: Mutex::new(shortcut::Setting::load(app, root)),
        startup: Mutex::new(()),
    });
}

pub(super) fn release(app: &AppHandle) {
    if let Some(state) = app.try_state::<Preferences>()
        && let Ok(mut shortcut) = state.shortcut.lock()
    {
        shortcut.release();
    }
}

enum Request<'a> {
    Read,
    Shortcut(&'a str),
    Startup(bool, &'a str),
}

fn parse<'a>(action: &str, args: &'a BTreeMap<String, String>) -> Result<Request<'a>> {
    match action {
        "desktop-settings" if args.is_empty() => Ok(Request::Read),
        "desktop-shortcut" if args.len() == 1 => {
            Ok(Request::Shortcut(args.get("key").ok_or(INVALID)?))
        }
        "desktop-startup" if args.len() == 2 => {
            let enabled = match args.get("enabled").map(String::as_str) {
                Some("true") => true,
                Some("false") => false,
                _ => return Err(INVALID),
            };
            let language = args.get("language").ok_or(INVALID)?.as_str();
            if !matches!(language, "en" | "de" | "vi") {
                return Err(INVALID);
            }
            Ok(Request::Startup(enabled, language))
        }
        _ => Err(INVALID),
    }
}

fn execute(window: &WebviewWindow, action: &str, args: &BTreeMap<String, String>) -> Result<Value> {
    let state = window.state::<Preferences>();
    let mut cancelled = false;
    match parse(action, args)? {
        Request::Read => (),
        Request::Shortcut(key) => state
            .shortcut
            .try_lock()
            .map_err(|_| UNAVAILABLE)?
            .replace(window.app_handle(), key)?,
        Request::Startup(enabled, language) => {
            let _guard = state.startup.try_lock().map_err(|_| UNAVAILABLE)?;
            cancelled = !startup::change(window, enabled, language)?;
        }
    }
    let settings = state.shortcut.lock().map_err(|_| UNAVAILABLE)?;
    Ok(
        json!({"shortcut":settings.requested(),"active":settings.active(),"shortcutAvailable":settings.available(),"startup":startup::status(),"cancelled":cancelled}),
    )
}

pub(super) fn handle(
    window: &WebviewWindow,
    action: &str,
    args: &BTreeMap<String, String>,
) -> std::result::Result<Value, String> {
    execute(window, action, args).map_err(String::from)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn desktop_commands_reject_parameters_outside_the_allowlist() {
        let mut args = BTreeMap::from([
            ("enabled".into(), "true".into()),
            ("language".into(), "vi".into()),
        ]);
        assert!(matches!(
            parse("desktop-startup", &args),
            Ok(Request::Startup(true, "vi"))
        ));
        args.insert("path".into(), "other".into());
        assert!(parse("desktop-startup", &args).is_err());
        assert!(parse("desktop-shortcut", &args).is_err());
        assert!(parse("desktop-settings", &args).is_err());
        assert!(parse("desktop-startup", &BTreeMap::new()).is_err());
        assert!(parse("desktop-exec", &BTreeMap::new()).is_err());
    }
}
