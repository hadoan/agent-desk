//! Private on-disk home of one browser profile. Paths come from trusted IDs
//! only. One process at a time may hold a profile, enforced by an OS file lock
//! that the system releases when the holder exits, plus a lease note that
//! tells a refused caller who holds it.
//!
//! The directory holds live session cookies in plaintext, as written by the
//! engine. It is restricted to the current user and SYSTEM. Anything running
//! as the same user, an administrator or someone with the disk can read it.
use std::{
    fs::File,
    path::{Path, PathBuf},
};

type Result<T> = std::result::Result<T, String>;
pub const FOLDER: &str = "browser-profiles";

fn plain(id: &str) -> bool {
    !id.is_empty()
        && id.len() <= 48
        && id
            .bytes()
            .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'-')
}

/// A real directory, never a link or junction that could point elsewhere.
fn real_dir(path: &Path) -> Result<()> {
    let meta = path
        .symlink_metadata()
        .map_err(|_| "browser profile storage")?;
    #[cfg(windows)]
    let reparse = {
        use std::os::windows::fs::MetadataExt;
        meta.file_attributes() & 0x400 != 0
    };
    #[cfg(not(windows))]
    let reparse = false;
    if !meta.is_dir() || meta.file_type().is_symlink() || reparse {
        return Err("browser profile storage redirected".into());
    }
    Ok(())
}

#[cfg(windows)]
fn restrict(path: &Path) -> Result<()> {
    use std::os::windows::ffi::OsStrExt;
    use windows_sys::Win32::{
        Foundation::LocalFree,
        Security::{
            Authorization::{
                ConvertStringSecurityDescriptorToSecurityDescriptorW, SDDL_REVISION_1,
            },
            DACL_SECURITY_INFORMATION, PROTECTED_DACL_SECURITY_INFORMATION, SetFileSecurityW,
        },
    };
    let wide = |s: &std::ffi::OsStr| s.encode_wide().chain([0]).collect::<Vec<u16>>();
    let mut descriptor = std::ptr::null_mut();
    // SAFETY: both strings are NUL terminated. The descriptor is a LocalAlloc
    // allocation that is freed below and applied to one existing directory.
    unsafe {
        if ConvertStringSecurityDescriptorToSecurityDescriptorW(
            wide("D:P(A;OICI;FA;;;OW)(A;OICI;FA;;;SY)".as_ref()).as_ptr(),
            SDDL_REVISION_1,
            &mut descriptor,
            std::ptr::null_mut(),
        ) == 0
        {
            return Err("browser profile permissions".into());
        }
        let ok = SetFileSecurityW(
            wide(path.as_os_str()).as_ptr(),
            DACL_SECURITY_INFORMATION | PROTECTED_DACL_SECURITY_INFORMATION,
            descriptor,
        );
        LocalFree(descriptor);
        if ok == 0 {
            return Err("browser profile permissions".into());
        }
    }
    Ok(())
}
#[cfg(not(windows))]
fn restrict(path: &Path) -> Result<()> {
    use std::os::unix::fs::PermissionsExt;
    std::fs::set_permissions(path, std::fs::Permissions::from_mode(0o700))
        .map_err(|_| "browser profile permissions".into())
}

fn folder(root: &Path, workspace: &str, profile: &str) -> Result<PathBuf> {
    if !root.is_absolute() || !plain(workspace) || !plain(profile) {
        return Err("invalid browser profile".into());
    }
    Ok(root.join(FOLDER).join(workspace).join(profile))
}

/// Held for as long as a process owns the profile.
pub struct Held {
    pub directory: PathBuf,
    lease: PathBuf,
    _lock: File,
}

impl Drop for Held {
    fn drop(&mut self) {
        let _ = std::fs::remove_file(&self.lease);
    }
}

/// Create the directory if needed, verify it, restrict it and take the lock.
pub fn hold(root: &Path, workspace: &str, profile: &str, holder: &str) -> Result<Held> {
    let directory = folder(root, workspace, profile)?;
    let mut current = root.to_path_buf();
    real_dir(&current)?;
    for part in [FOLDER, workspace, profile] {
        current.push(part);
        if !current.exists() {
            std::fs::create_dir(&current).map_err(|_| "browser profile storage")?;
            restrict(&current)?;
        }
        real_dir(&current)?;
    }
    let lock = File::options()
        .create(true)
        .truncate(false)
        .write(true)
        .open(directory.with_extension("lock"))
        .map_err(|_| "browser profile storage")?;
    let lease = directory.with_extension("lease");
    match lock.try_lock() {
        Ok(()) => {}
        Err(std::fs::TryLockError::WouldBlock) => {
            // The note is advice only. The lock decides.
            let who = std::fs::read_to_string(&lease).unwrap_or_default();
            let who: String = who.chars().filter(|c| !c.is_control()).take(80).collect();
            return Err(if who.is_empty() {
                "browser profile in use".to_string()
            } else {
                format!("browser profile in use by {who}")
            });
        }
        Err(_) => return Err("browser profile storage".into()),
    }
    // A leftover note from a holder that exited is stale. Replace it.
    let _ = std::fs::write(&lease, format!("{holder} (process {})", std::process::id()));
    Ok(Held {
        directory,
        lease,
        _lock: lock,
    })
}

/// Delete local session data. This does not sign out on the website.
pub fn clear(held: &Held) -> Result<()> {
    real_dir(&held.directory)?;
    for entry in std::fs::read_dir(&held.directory).map_err(|_| "browser profile storage")? {
        let path = entry.map_err(|_| "browser profile storage")?.path();
        let meta = path
            .symlink_metadata()
            .map_err(|_| "browser profile storage")?;
        if meta.is_dir() && !meta.file_type().is_symlink() {
            std::fs::remove_dir_all(&path)
        } else {
            std::fs::remove_file(&path)
        }
        .map_err(|_| "browser profile storage")?;
    }
    Ok(())
}

/// Remove an unheld profile completely.
pub fn remove(root: &Path, workspace: &str, profile: &str) -> Result<()> {
    let held = hold(root, workspace, profile, "removal")?;
    clear(&held)?;
    let directory = held.directory.clone();
    drop(held);
    let _ = std::fs::remove_file(directory.with_extension("lock"));
    std::fs::remove_dir(&directory).map_err(|_| "browser profile storage".into())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ids_cannot_escape_and_one_holder_wins() {
        let root = tempfile::tempdir().unwrap();
        for bad in ["..", "a/b", "a\\b", "", "A", "con.", "x y", &"a".repeat(49)] {
            assert!(hold(root.path(), "solo", bad, "t").is_err(), "{bad}");
            assert!(hold(root.path(), bad, "p1", "t").is_err(), "{bad}");
        }
        assert!(hold(Path::new("relative"), "solo", "p1", "t").is_err());
        let first = hold(root.path(), "solo", "p1", "desktop").unwrap();
        assert!(
            first
                .directory
                .starts_with(root.path().join(FOLDER).join("solo"))
        );
        let refused = hold(root.path(), "solo", "p1", "worker").err().unwrap();
        assert!(
            refused.starts_with("browser profile in use by desktop"),
            "{refused}"
        );
        // Another profile and another workspace are independent.
        let other = hold(root.path(), "solo", "p2", "desktop").unwrap();
        let foreign = hold(root.path(), "team", "p1", "desktop").unwrap();
        assert_ne!(other.directory, first.directory);
        assert_ne!(foreign.directory, first.directory);
        std::fs::write(first.directory.join("cookies.json"), "[]").unwrap();
        std::fs::create_dir(first.directory.join("localStorage")).unwrap();
        clear(&first).unwrap();
        assert_eq!(std::fs::read_dir(&first.directory).unwrap().count(), 0);
        drop(first);
        // The lock is released with the holder, so a stale note cannot block.
        std::fs::write(
            root.path().join(FOLDER).join("solo").join("p1.lease"),
            "ghost",
        )
        .unwrap();
        hold(root.path(), "solo", "p1", "worker").unwrap();
        remove(root.path(), "solo", "p1").unwrap();
        assert!(!root.path().join(FOLDER).join("solo").join("p1").exists());
    }

    #[cfg(windows)]
    #[test]
    fn a_junction_in_place_of_the_profile_is_refused() {
        let root = tempfile::tempdir().unwrap();
        let outside = tempfile::tempdir().unwrap();
        std::fs::create_dir_all(root.path().join(FOLDER).join("solo")).unwrap();
        let link = root.path().join(FOLDER).join("solo").join("p1");
        let made = std::process::Command::new("cmd")
            .args(["/C", "mklink", "/J"])
            .arg(&link)
            .arg(outside.path())
            .output()
            .unwrap();
        assert!(made.status.success());
        assert_eq!(
            hold(root.path(), "solo", "p1", "t").err().unwrap(),
            "browser profile storage redirected"
        );
        assert_eq!(std::fs::read_dir(outside.path()).unwrap().count(), 0);
    }
}
