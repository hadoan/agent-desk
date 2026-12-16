//! A single visible, user-confirmed current-user startup preference. Tests
//! exercise the decision logic without opening or writing a registry key.
use super::{Result, UNAVAILABLE, WebviewWindow};
use std::{io::ErrorKind, path::Path};
use windows_sys::Win32::UI::WindowsAndMessaging::{
    IDYES, MB_DEFBUTTON2, MB_ICONQUESTION, MB_YESNO, MessageBoxW,
};
use winreg::{
    RegKey, RegValue,
    enums::{HKEY_CURRENT_USER, KEY_QUERY_VALUE, KEY_SET_VALUE},
    types::ToRegValue,
};

const KEY: &str = r"Software\Microsoft\Windows\CurrentVersion\Run";
const NAME: &str = "Agent Desk";
const CONFLICT: &str = "Startup entry belongs to another installation";

#[derive(Debug, PartialEq, Eq)]
enum Entry {
    Missing,
    Own,
    Conflict,
}
#[derive(Debug, PartialEq, Eq)]
enum Mutation {
    None,
    Register,
    Remove,
}

fn command_for(exe: &Path) -> Result<String> {
    let path = exe.to_str().ok_or(UNAVAILABLE)?;
    if !exe.is_absolute()
        || path.starts_with(['\\', '/'])
        || path.contains(['"', '\r', '\n'])
        || path.encode_utf16().count() + 2 > 260
    {
        return Err(UNAVAILABLE);
    }
    Ok(format!("\"{path}\""))
}
fn command() -> Result<String> {
    // A login launch cannot reliably inherit a temporary data-root override.
    if cfg!(debug_assertions) || std::env::var_os("AGENTDESK_DATA_DIR").is_some() {
        return Err(UNAVAILABLE);
    }
    command_for(&std::env::current_exe().map_err(|_| UNAVAILABLE)?)
}

fn classify(value: Option<&RegValue<'_>>, command: &str) -> Entry {
    let expected = command.to_reg_value();
    match value {
        None => Entry::Missing,
        Some(v) if v.vtype == expected.vtype && v.bytes == expected.bytes => Entry::Own,
        Some(_) => Entry::Conflict,
    }
}
fn transition(entry: Entry, enabled: bool) -> Result<Mutation> {
    match (entry, enabled) {
        (Entry::Conflict, _) => Err(CONFLICT),
        (Entry::Missing, true) => Ok(Mutation::Register),
        (Entry::Own, false) => Ok(Mutation::Remove),
        _ => Ok(Mutation::None),
    }
}
fn inspect(key: &RegKey, command: &str) -> Result<Entry> {
    match key.get_raw_value(NAME) {
        Ok(v) => Ok(classify(Some(&v), command)),
        Err(e) if e.kind() == ErrorKind::NotFound => Ok(Entry::Missing),
        Err(_) => Err(UNAVAILABLE),
    }
}
fn current(command: &str) -> Result<Entry> {
    match RegKey::predef(HKEY_CURRENT_USER).open_subkey_with_flags(KEY, KEY_QUERY_VALUE) {
        Ok(key) => inspect(&key, command),
        Err(e) if e.kind() == ErrorKind::NotFound => Ok(Entry::Missing),
        Err(_) => Err(UNAVAILABLE),
    }
}
pub(super) fn status() -> contracts::responses::Startup {
    use contracts::responses::Startup;
    match command().and_then(|cmd| current(&cmd)) {
        Ok(Entry::Own) => Startup::Registered,
        Ok(Entry::Missing) => Startup::Off,
        Ok(Entry::Conflict) => Startup::Conflict,
        Err(_) => Startup::Unavailable,
    }
}

fn consent(window: &WebviewWindow, enabled: bool, language: &str) -> Result<bool> {
    let text = match (enabled, language) {
        (true, "de") => {
            "Agent Desk bei jeder Windows-Anmeldung öffnen? Aktivierte Zeitpläne können dann im Hintergrund laufen."
        }
        (false, "de") => "Agent Desk aus dem Windows-Autostart entfernen?",
        (true, "vi") => {
            "Mở Agent Desk mỗi khi đăng nhập Windows? Các lịch đã bật có thể chạy dưới nền."
        }
        (false, "vi") => "Ngừng mở Agent Desk khi đăng nhập Windows?",
        (true, _) => {
            "Open Agent Desk every time you sign in to Windows? Enabled schedules can then run in the background."
        }
        (false, _) => "Remove Agent Desk from Windows startup?",
    };
    let message = text.encode_utf16().chain([0]).collect::<Vec<_>>();
    let title = NAME.encode_utf16().chain([0]).collect::<Vec<_>>();
    let owner = window.hwnd().map_err(|_| UNAVAILABLE)?;
    // SAFETY: the live requesting main window owns the modal dialog. Both
    // fixed UTF-16 strings remain terminated and alive until the call returns.
    let reply = unsafe {
        MessageBoxW(
            owner.0,
            message.as_ptr(),
            title.as_ptr(),
            MB_YESNO | MB_ICONQUESTION | MB_DEFBUTTON2,
        )
    };
    if reply == 0 {
        return Err(UNAVAILABLE);
    }
    Ok(reply == IDYES)
}

pub(super) fn change(window: &WebviewWindow, enabled: bool, language: &str) -> Result<bool> {
    let cmd = command()?;
    if transition(current(&cmd)?, enabled)? == Mutation::None {
        return Ok(true);
    }
    if !consent(window, enabled, language)? {
        return Ok(false);
    }
    let (key, _) = RegKey::predef(HKEY_CURRENT_USER)
        .create_subkey_with_flags(KEY, KEY_QUERY_VALUE | KEY_SET_VALUE)
        .map_err(|_| UNAVAILABLE)?;
    // Recheck after the human wait. Do not remove an entry belonging to
    // another installation or accept a path or arguments from the renderer.
    match transition(inspect(&key, &cmd)?, enabled)? {
        Mutation::Register => key.set_value(NAME, &cmd),
        Mutation::Remove => key.delete_value(NAME),
        Mutation::None => Ok(()),
    }
    .map_err(|_| UNAVAILABLE)?;
    if transition(inspect(&key, &cmd)?, enabled)? != Mutation::None {
        return Err(UNAVAILABLE);
    }
    Ok(true)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn quoted_local_executable_only() {
        let exe = Path::new(r"X:\Apps\Büro tools\Agent Desk.exe");
        assert_eq!(
            command_for(exe).unwrap(),
            r#""X:\Apps\Büro tools\Agent Desk.exe""#
        );
        for invalid in [
            "relative",
            r"\\example.invalid\app\desk.exe",
            r#"C:\a" --other"#,
        ] {
            assert!(command_for(Path::new(invalid)).is_err())
        }
        assert!(command_for(Path::new(&format!(r"X:\{}.exe", "a".repeat(256)))).is_err());
    }
    #[test]
    fn registration_is_idempotent_and_preserves_foreign_entries() {
        let cmd = r#""X:\Apps\Desk.exe""#;
        assert_eq!(classify(None, cmd), Entry::Missing);
        assert_eq!(classify(Some(&cmd.to_reg_value()), cmd), Entry::Own);
        let foreign = r#""X:\Apps\Desk.exe" --extra"#;
        assert_eq!(
            classify(Some(&foreign.to_reg_value()), cmd),
            Entry::Conflict
        );
        assert_eq!(classify(Some(&4u32.to_reg_value()), cmd), Entry::Conflict);
        assert_eq!(transition(Entry::Conflict, true), Err(CONFLICT));
        assert_eq!(transition(Entry::Conflict, false), Err(CONFLICT));
        assert_eq!(transition(Entry::Missing, false), Ok(Mutation::None));
        assert_eq!(transition(Entry::Missing, true), Ok(Mutation::Register));
        assert_eq!(transition(Entry::Own, true), Ok(Mutation::None));
        assert_eq!(transition(Entry::Own, false), Ok(Mutation::Remove));
    }
}
