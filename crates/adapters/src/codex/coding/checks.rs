//! Host checks selected by a local owner. No model-supplied paths, arguments,
//! environment, command lines or scripts cross this boundary.
use std::{path::Path, sync::atomic::AtomicBool};
#[cfg(windows)]
use std::{process::Command, time::Duration};

pub struct Receipt {
    pub passed: bool,
    pub failed_check: bool,
    pub summary: String,
}

pub fn verify(path: &Path, pin: &str) -> Result<(), String> {
    if !path.is_absolute()
        || path
            .extension()
            .is_none_or(|s| !s.eq_ignore_ascii_case("ps1"))
        || pin.len() != 64
        || !pin.bytes().all(|b| b.is_ascii_hexdigit())
        || !crate::tools::digest(path)?.eq_ignore_ascii_case(pin)
    {
        return Err("check_pin_mismatch".into());
    }
    Ok(())
}

#[cfg(windows)]
pub fn run(
    script: &Path,
    pin: &str,
    root: &Path,
    testing: bool,
    cancel: &AtomicBool,
) -> Result<Receipt, String> {
    use std::os::windows::fs::OpenOptionsExt;
    use windows_sys::Win32::Storage::FileSystem::FILE_SHARE_READ;
    // Keep the exact reviewed script locked against replacement through exit.
    let _guard = std::fs::File::options()
        .read(true)
        .share_mode(FILE_SHARE_READ)
        .open(script)
        .map_err(|_| "check_open")?;
    verify(script, pin)?;
    let system = super::super::windows::system()?;
    let win = system.parent().ok_or("windows_directory")?;
    let programs = std::env::var_os("ProgramFiles")
        .map(std::path::PathBuf::from)
        .ok_or("program_files")?;
    let local = std::env::var_os("LOCALAPPDATA")
        .map(std::path::PathBuf::from)
        .ok_or("local_data")?;
    let powershell = system.join("WindowsPowerShell/v1.0");
    let paths = std::env::join_paths([
        programs.join("nodejs"),
        programs.join("Docker/Docker/resources/bin"),
        programs.join("Git/cmd"),
        programs.join("Git/bin"),
        system.clone(),
        powershell.clone(),
        win.to_owned(),
        programs.join("Git/usr/bin"),
    ])
    .map_err(|_| "check_path")?;
    let isolated = tempfile::tempdir().map_err(|_| "check_temp")?;
    let mut cmd = Command::new(powershell.join("powershell.exe"));
    cmd.env_clear()
        .current_dir(script.parent().ok_or("check_directory")?)
        .env("PATH", paths)
        .env("SystemRoot", win)
        .env("WINDIR", win)
        .env("COMSPEC", system.join("cmd.exe"))
        .env("PATHEXT", ".COM;.EXE;.BAT;.CMD")
        .env("COREPACK_HOME", local.join("node/corepack"))
        .env("COREPACK_ENABLE_NETWORK", "0")
        .env("DOCKER_CONFIG", isolated.path())
        .env("DOCKER_HOST", "npipe:////./pipe/dockerDesktopLinuxEngine");
    for key in [
        "TEMP",
        "TMP",
        "USERPROFILE",
        "APPDATA",
        "LOCALAPPDATA",
        "ProgramFiles",
        "ProgramData",
        "HOMEDRIVE",
        "HOMEPATH",
        "USERNAME",
        "USERDOMAIN",
    ] {
        if let Some(value) = std::env::var_os(key) {
            cmd.env(key, value);
        }
    }
    cmd.args(["-NoLogo", "-NoProfile", "-NonInteractive", "-File"])
        .arg(script)
        .arg("-Checkout")
        .arg(root)
        .arg("-Stage")
        .arg(if testing { "qa" } else { "implementation" });
    let ((summary, stderr), ok) = crate::process::exchange_for(
        &mut cmd,
        cancel,
        Duration::from_secs(7200),
        true,
        |input, stdout, stderr| {
            drop(input);
            let stderr = stderr.ok_or("check_stderr")?;
            let drain =
                std::thread::spawn(move || std::io::copy(&mut { stderr }, &mut std::io::sink()));
            let text = crate::process::read_limited(stdout)?;
            let n = drain
                .join()
                .map_err(|_| "check_stderr")?
                .map_err(|_| "check_stderr")?;
            Ok((text, n))
        },
    )?;
    if summary.len() > 8192 || summary.trim().is_empty() {
        return Err("check_summary".into());
    }
    Ok(Receipt {
        passed: ok && stderr == 0,
        failed_check: !ok && stderr == 0,
        summary: crate::runtime::import(&summary)?,
    })
}

#[cfg(not(windows))]
pub fn run(_: &Path, _: &str, _: &Path, _: bool, _: &AtomicBool) -> Result<Receipt, String> {
    Err("unsupported".into())
}

#[test]
fn rejects_changed_driver_and_non_scripts() {
    let dir = tempfile::tempdir().unwrap();
    let script = dir.path().join("offline.ps1");
    std::fs::write(&script, "exit 0").unwrap();
    let pin = crate::tools::digest(&script).unwrap();
    verify(&script, &pin).unwrap();
    let other = dir.path().join("other.cmd");
    std::fs::copy(&script, &other).unwrap();
    assert!(verify(&other, &pin).is_err());
    std::fs::write(&script, "exit 1").unwrap();
    assert!(verify(&script, &pin).is_err());
}

#[cfg(windows)]
#[test]
fn approved_fixture_receives_only_selected_stage_and_local_tools() {
    let dir = tempfile::tempdir().unwrap();
    let script = dir.path().join("offline.ps1");
    std::fs::write(
        &script,
        r#"param($Checkout,$Stage)
if ($env:DOCKER_HOST -ne 'npipe:////./pipe/dockerDesktopLinuxEngine' -or
    $env:COREPACK_ENABLE_NETWORK -ne '0' -or !$env:COREPACK_HOME -or $env:OPENAI_API_KEY) {exit 2}
Write-Output $Stage
if ($Stage -eq 'qa') {exit 1}
"#,
    )
    .unwrap();
    let pin = crate::tools::digest(&script).unwrap();
    for qa in [true, false] {
        let r = run(&script, &pin, dir.path(), qa, &AtomicBool::new(false)).unwrap();
        assert_eq!(r.passed, !qa);
        assert_eq!(r.failed_check, qa);
        assert_eq!(r.summary.trim(), if qa { "qa" } else { "implementation" });
    }
}
