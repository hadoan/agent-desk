//! User-initiated external navigation. Never evaluate agent text as a command.
use reqwest::Url;
use std::path::Path;

pub fn https(raw: &str) -> Result<Url, String> {
    let invalid = "invalid handoff link";
    if !raw.starts_with("https://")
        || raw.len() > 2048
        || raw.contains(['\\', '"', '<', '>'])
        || raw.chars().any(|c| c.is_control() || c.is_whitespace())
        || raw[8..]
            .split(['/', '?', '#'])
            .next()
            .is_none_or(|a| a.is_empty() || a.contains('@'))
    {
        return Err(invalid.into());
    }
    let url = Url::parse(raw).map_err(|_| invalid)?;
    if url.domain().is_none()
        || url.scheme() != "https"
        || !url.username().is_empty()
        || url.password().is_some()
    {
        return Err(invalid.into());
    }
    Ok(url)
}

#[cfg(windows)]
pub fn open(root: &Path, workspace: &str, url: &Url, now: i64) -> Result<(), String> {
    use windows_sys::Win32::UI::{Shell::ShellExecuteW, WindowsAndMessaging::SW_SHOWNORMAL};
    let url = https(url.as_str())?;
    let folder = root
        .join(format!("{workspace}-tools"))
        .join("social-handoff");
    let file = folder.join("binding.json");
    let error = "invalid browser binding";
    if file.try_exists().map_err(|_| error)? {
        let config: serde_json::Value =
            serde_json::from_slice(&std::fs::read(&file).map_err(|_| error)?).map_err(|_| error)?;
        let profile = config["profile"].as_str().ok_or(error)?;
        if config["workspace"] != workspace
            || config["until"].as_i64().unwrap_or(0) <= now
            || folder.join("STOP").exists()
            || folder.parent().unwrap().join("STOP").exists()
            || !(profile == "Default"
                || profile
                    .strip_prefix("Profile ")
                    .is_some_and(|s| !s.is_empty() && s.bytes().all(|b| b.is_ascii_digit())))
        {
            return Err(error.into());
        }
        let chrome = ["ProgramFiles", "ProgramFiles(x86)", "LOCALAPPDATA"]
            .into_iter()
            .filter_map(std::env::var_os)
            .map(|dir| Path::new(&dir).join(r"Google\Chrome\Application\chrome.exe"))
            .find(|path| path.is_absolute() && path.is_file())
            .ok_or(error)?;
        std::process::Command::new(chrome)
            .arg(format!("--profile-directory={profile}"))
            .arg(url.as_str())
            .spawn()
            .map_err(|_| "browser unavailable")?;
        return Ok(());
    }
    let target: Vec<u16> = url.as_str().encode_utf16().chain([0]).collect();
    // SAFETY: target is a live NUL-terminated UTF-16 HTTPS URL, no shell arguments.
    let result = unsafe {
        ShellExecuteW(
            std::ptr::null_mut(),
            std::ptr::null(),
            target.as_ptr(),
            std::ptr::null(),
            std::ptr::null(),
            SW_SHOWNORMAL,
        )
    };
    if result as isize <= 32 {
        return Err("browser unavailable".into());
    }
    Ok(())
}

#[cfg(not(windows))]
pub fn open(_: &Path, _: &str, _: &Url, _: i64) -> Result<(), String> {
    Err("Windows only".into())
}

#[test]
fn accepts_web_links_only() {
    assert!(https("https://example.org/r/help/about/rules/").is_ok());
    for bad in [
        "file:///tmp/x",
        "javascript:alert(1)",
        "https://user@example.com",
        "https://a.com\\other",
        "https://example.com/ --flag",
        "https:///host",
        "https://127.0.0.1/",
        "https://a.com/\"",
    ] {
        assert!(https(bad).is_err());
    }
}
