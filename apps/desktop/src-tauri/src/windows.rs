//! Device preferences are local to the interactive desktop. No broker, worker
//! or external client receives an operation for either Windows integration.
mod shortcut;
mod startup;

use contracts::DeskCommand;
use contracts::responses::{DesktopSettings, Reply};
use std::{path::PathBuf, sync::Mutex};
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

fn parse(command: &DeskCommand) -> Result<Request<'_>> {
    match command {
        DeskCommand::DesktopSettings {} => Ok(Request::Read),
        DeskCommand::DesktopShortcut { key } => Ok(Request::Shortcut(key)),
        DeskCommand::DesktopStartup { enabled, language } => {
            let enabled = match enabled.as_str() {
                "true" => true,
                "false" => false,
                _ => return Err(INVALID),
            };
            if !matches!(language.as_str(), "en" | "de" | "vi") {
                return Err(INVALID);
            }
            Ok(Request::Startup(enabled, language))
        }
        _ => Err(INVALID),
    }
}

fn execute(window: &WebviewWindow, command: &DeskCommand) -> Result<DesktopSettings> {
    let state = window.state::<Preferences>();
    let mut cancelled = false;
    match parse(command)? {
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
    Ok(DesktopSettings {
        shortcut: settings.requested().to_owned(),
        active: settings.active(),
        shortcut_available: settings.available(),
        startup: startup::status(),
        cancelled,
    })
}

pub(super) fn handle(
    window: &WebviewWindow,
    command: &DeskCommand,
) -> std::result::Result<Reply, contracts::Fault> {
    let settings = Box::new(execute(window, command)?);
    Ok(match command {
        DeskCommand::DesktopSettings {} => Reply::DesktopSettings(settings),
        DeskCommand::DesktopStartup { .. } => Reply::DesktopStartup(settings),
        DeskCommand::DesktopShortcut { .. } => Reply::DesktopShortcut(settings),
        _ => return Err(contracts::Fault::new(contracts::FaultCode::UnknownAction)),
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn desktop_commands_reject_parameters_outside_the_allowlist() {
        let startup = |enabled: &str, language: &str| DeskCommand::DesktopStartup {
            enabled: enabled.into(),
            language: language.into(),
        };
        assert!(matches!(
            parse(&startup("true", "vi")),
            Ok(Request::Startup(true, "vi"))
        ));
        assert!(parse(&startup("yes", "vi")).is_err());
        assert!(parse(&startup("true", "other")).is_err());
        assert!(parse(&DeskCommand::Quit {}).is_err());
    }
}
