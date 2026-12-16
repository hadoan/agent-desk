//! A durable Windows handle lease. No PID reuse, directory age or path supplied
//! by a guest is used to infer ownership. The parent data root is user-private.
use super::{DeleteAppContainerProfile, wide};
use sha2::{Digest, Sha256};
use std::{
    fs::{self, File, OpenOptions},
    io::{self, Read, Seek, Write},
    os::windows::{fs::OpenOptionsExt, io::AsRawHandle},
    path::{Path, PathBuf},
};
use windows_sys::Win32::{
    Foundation::{ERROR_SHARING_VIOLATION, GENERIC_READ, GENERIC_WRITE},
    Storage::FileSystem::*,
};

#[derive(Default, Debug, serde::Serialize)]
pub struct Recovery {
    pub recovered: usize,
    pub busy: usize,
    pub pending: usize,
}
fn invalid() -> io::Error {
    io::Error::other("unverified native recovery object")
}
fn identity(file: &File, directory: bool) -> io::Result<String> {
    let mut info = BY_HANDLE_FILE_INFORMATION::default();
    // SAFETY: the live file handle and the output buffer span the call.
    if unsafe { GetFileInformationByHandle(file.as_raw_handle(), &mut info) } == 0 {
        return Err(io::Error::last_os_error());
    }
    if info.dwFileAttributes & FILE_ATTRIBUTE_REPARSE_POINT != 0
        || (info.dwFileAttributes & FILE_ATTRIBUTE_DIRECTORY != 0) != directory
        || (!directory && info.nNumberOfLinks != 1)
    {
        return Err(invalid());
    }
    Ok(format!(
        "{:08x}{:08x}{:08x}{:08x}{:08x}",
        info.dwVolumeSerialNumber,
        info.nFileIndexHigh,
        info.nFileIndexLow,
        info.ftCreationTime.dwHighDateTime,
        info.ftCreationTime.dwLowDateTime
    ))
}
fn directory(path: &Path, remove: bool) -> io::Result<File> {
    let file = OpenOptions::new()
        .access_mode(FILE_READ_ATTRIBUTES | if remove { DELETE } else { 0 })
        .share_mode(FILE_SHARE_READ | FILE_SHARE_WRITE)
        .custom_flags(FILE_FLAG_BACKUP_SEMANTICS | FILE_FLAG_OPEN_REPARSE_POINT)
        .open(path)?;
    identity(&file, true)?;
    Ok(file)
}
fn dispose(file: &File) -> io::Result<()> {
    let info = FILE_DISPOSITION_INFO { DeleteFile: true };
    // SAFETY: delete only on close of the exact checked handle, never follow a path.
    if unsafe {
        SetFileInformationByHandle(
            file.as_raw_handle(),
            FileDispositionInfo,
            std::ptr::from_ref(&info).cast(),
            size_of_val(&info) as u32,
        )
    } == 0
    {
        return Err(io::Error::last_os_error());
    }
    Ok(())
}
fn bind(label: &str, id: &str) -> String {
    format!(
        "{:x}",
        Sha256::digest(format!("agentdesk-native-v1/{label}/{id}"))
    )
}
fn record(path: &Path, new: bool) -> io::Result<File> {
    let mut options = OpenOptions::new();
    options
        .read(true)
        .write(true)
        .create_new(new)
        .share_mode(0)
        .access_mode(GENERIC_READ | GENERIC_WRITE | DELETE)
        .custom_flags(FILE_FLAG_OPEN_REPARSE_POINT);
    options.open(path)
}
fn persist(f: &mut File, hash: &str) -> io::Result<()> {
    f.write_all(hash.as_bytes())?;
    f.sync_all()
}
const FOLDER: &str = "native-runs";
pub(super) struct Lease {
    _parent: File,
    journal: File,
    key: String,
    stage: PathBuf,
    finished: bool,
}
impl Lease {
    fn from_file(parent: &Path, folder: File, journal: File, nonce: &str) -> io::Result<Self> {
        let id = format!(
            "{}-{}-{nonce}",
            identity(&folder, true)?,
            identity(&journal, false)?
        );
        let key = bind("lease", &id);
        let stage = parent.join(&key[..32]);
        Ok(Self {
            _parent: folder,
            journal,
            key,
            stage,
            finished: false,
        })
    }
    pub(super) fn begin(root: &Path) -> io::Result<Self> {
        let parent = root.join(FOLDER);
        if let Err(e) = fs::create_dir(&parent)
            && e.kind() != io::ErrorKind::AlreadyExists
        {
            return Err(e);
        }
        let folder = directory(&parent, false)?;
        let mut bytes = [0u8; 16];
        getrandom::fill(&mut bytes).map_err(|_| invalid())?;
        let nonce = format!("{:032x}", u128::from_le_bytes(bytes));
        let f = record(&parent.join(format!("{nonce}.lease")), true)?;
        let mut lease = Self::from_file(&parent, folder, f, &nonce)?;
        persist(&mut lease.journal, &lease.key)?;
        fs::create_dir(&lease.stage)?;
        let dir = directory(&lease.stage, false)?;
        let stage_id = bind(&lease.key, &identity(&dir, true)?);
        persist(&mut lease.journal, &stage_id)?;
        Ok(lease)
    }
    pub(super) fn create_image(&mut self) -> io::Result<File> {
        let file = OpenOptions::new()
            .write(true)
            .create_new(true)
            .share_mode(0)
            .open(self.stage.join("provider.exe"))?;
        let image_id = bind(&self.key, &identity(&file, false)?);
        persist(&mut self.journal, &image_id)?;
        Ok(file)
    }
    pub(super) fn path(&self) -> &Path {
        &self.stage
    }
    pub(super) fn profile(&self) -> Vec<u16> {
        wide(format!("AgentDesk.Run.{}", &self.key[..32]))
    }
    pub(super) fn arm_profile(&mut self) -> io::Result<()> {
        persist(&mut self.journal, &bind("profile", &self.key))
    }
    pub(super) fn disarm_profile(&mut self) -> io::Result<()> {
        self.journal.set_len(192)?;
        self.journal.sync_all()
    }
    fn cleanup(&mut self) -> io::Result<()> {
        self.journal.rewind()?;
        let mut data = String::new();
        (&mut self.journal).take(257).read_to_string(&mut data)?;
        if !data.is_ascii()
            || !matches!(data.len(), 64 | 128 | 192 | 256)
            || !data.starts_with(&self.key)
        {
            return Err(invalid());
        }
        if data.len() == 256 {
            if data[192..] != bind("profile", &self.key) {
                return Err(invalid());
            }
            // SAFETY: deterministic NUL-terminated name from the locked file's
            // identity. Never accept names from directory listings or JSON.
            let hr = unsafe { DeleteAppContainerProfile(self.profile().as_ptr()) };
            if !matches!(hr as u32, 0 | 0x80070002 | 0x80070490) {
                return Err(io::Error::from_raw_os_error(hr));
            }
        }
        match directory(&self.stage, true) {
            Ok(dir) => {
                if data.len() >= 128 && data[64..128] != bind(&self.key, &identity(&dir, true)?) {
                    return Err(invalid());
                }
                let mut entries = fs::read_dir(&self.stage)?;
                if let Some(item) = entries.next() {
                    if item?.file_name() != "provider.exe"
                        || entries.next().is_some()
                        || data.len() < 128
                    {
                        return Err(invalid());
                    }
                    drop(entries);
                    let image = OpenOptions::new()
                        .access_mode(DELETE | FILE_READ_ATTRIBUTES)
                        .share_mode(0)
                        .custom_flags(FILE_FLAG_OPEN_REPARSE_POINT)
                        .open(self.stage.join("provider.exe"))?;
                    let actual = identity(&image, false)?;
                    if data.len() < 192 {
                        if image.metadata()?.len() != 0 {
                            return Err(invalid());
                        }
                    } else if data[128..192] != bind(&self.key, &actual) {
                        return Err(invalid());
                    }
                    dispose(&image)?;
                }
                dispose(&dir)?;
            }
            Err(e) if e.kind() == io::ErrorKind::NotFound => (),
            Err(e) => return Err(e),
        }
        dispose(&self.journal)
    }
    pub(super) fn finish(&mut self) -> io::Result<()> {
        self.finished = true;
        self.cleanup()
    }
}
impl Drop for Lease {
    fn drop(&mut self) {
        if !self.finished {
            let _ = self.finish();
        }
    }
}
pub fn recover(root: &Path) -> Recovery {
    let mut report = Recovery::default();
    let parent = root.join(FOLDER);
    let sweep = || -> io::Result<Recovery> {
        let mut result = Recovery::default();
        let _dir = directory(&parent, false)?;
        for entry in fs::read_dir(&parent)? {
            let entry = entry?;
            let name = entry.file_name();
            let Some(nonce) = name.to_str().and_then(|s| s.strip_suffix(".lease")) else {
                continue;
            };
            if nonce.len() != 32
                || !nonce
                    .bytes()
                    .all(|b| b.is_ascii_hexdigit() && !b.is_ascii_uppercase())
            {
                continue;
            }
            let cleanup = || -> io::Result<()> {
                let journal = record(&entry.path(), false)?;
                let mut lease =
                    Lease::from_file(&parent, directory(&parent, false)?, journal, nonce)?;
                lease.finish()
            };
            match cleanup() {
                Ok(()) => result.recovered += 1,
                Err(e) if e.raw_os_error() == Some(ERROR_SHARING_VIOLATION as i32) => {
                    result.busy += 1
                }
                Err(_) => result.pending += 1,
            }
        }
        Ok(result)
    };
    match sweep() {
        Ok(r) => r,
        Err(e) => {
            if e.kind() != io::ErrorKind::NotFound {
                report.pending += 1
            }
            report
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn detached(root: &Path) -> PathBuf {
        let mut lease = Lease::begin(root).unwrap();
        lease.create_image().unwrap().write_all(b"fixture").unwrap();
        lease.finished = true; // simulate handles closing without cleanup
        lease.stage.clone()
    }
    #[test]
    fn active_and_abandoned_do_not_interfere() {
        let root = tempfile::tempdir().unwrap();
        let live = Lease::begin(root.path()).unwrap();
        let stale = detached(root.path());
        let report = recover(root.path());
        assert_eq!((report.busy, report.recovered, report.pending), (1, 1, 0));
        assert!(live.stage.exists());
        assert!(!stale.exists());
        drop(live);
        assert_eq!(recover(root.path()).recovered, 0);
    }
    #[test]
    fn replaced_image_and_hardlinks_are_not_owned() {
        let root = tempfile::tempdir().unwrap();
        let dir = detached(root.path());
        let image = dir.join("provider.exe");
        let saved = root.path().join("original");
        fs::rename(&image, &saved).unwrap();
        fs::write(&image, b"different file").unwrap();
        assert_eq!(recover(root.path()).pending, 1);
        assert_eq!(fs::read(&image).unwrap(), b"different file");
        fs::remove_file(&image).unwrap();
        fs::hard_link(&saved, &image).unwrap();
        assert_eq!(recover(root.path()).pending, 1);
        assert!(image.exists());
        fs::remove_file(saved).unwrap();
        assert_eq!(recover(root.path()).recovered, 1);
    }
    #[test]
    fn malformed_records_only_report_pending() {
        let root = tempfile::tempdir().unwrap();
        let dir = detached(root.path());
        let folder = root.path().join(FOLDER);
        let journal = fs::read_dir(&folder)
            .unwrap()
            .map(|e| e.unwrap().path())
            .find(|p| p.extension().is_some_and(|x| x == "lease"))
            .unwrap();
        let bytes = fs::read(&journal).unwrap();
        let fake = folder.join(format!("{}.lease", "a".repeat(32)));
        fs::write(&fake, bytes).unwrap();
        fs::write(&journal, b"../do-not-follow").unwrap();
        assert_eq!(recover(root.path()).pending, 2);
        assert_eq!(fs::read(dir.join("provider.exe")).unwrap(), b"fixture");
        assert!(journal.exists() && fake.exists());
    }
    #[test]
    fn retry_after_partial_profile_cleanup() {
        let root = tempfile::tempdir().unwrap();
        let mut lease = Lease::begin(root.path()).unwrap();
        drop(lease.create_image().unwrap());
        drop(super::super::Package::new(&mut lease).unwrap());
        let extra = lease.stage.join("unknown");
        fs::write(&extra, b"preserve").unwrap();
        assert!(lease.finish().is_err());
        drop(lease);
        assert_eq!(fs::read(&extra).unwrap(), b"preserve");
        fs::remove_file(&extra).unwrap();
        let report = recover(root.path());
        assert_eq!(report.recovered, 1, "{report:?}");
        assert_eq!(recover(root.path()).recovered, 0);
    }
    #[test]
    fn unrelated_stage_content_is_preserved() {
        let root = tempfile::tempdir().unwrap();
        let original = detached(root.path());
        let elsewhere = root.path().join("moved");
        fs::rename(&original, &elsewhere).unwrap();
        fs::create_dir(&original).unwrap();
        assert_eq!(recover(root.path()).pending, 1);
        assert!(original.exists() && elsewhere.join("provider.exe").is_file());
    }
    #[test]
    fn simultaneous_sweeps_only_clean_once() {
        let root = tempfile::tempdir().unwrap();
        let stage = detached(root.path());
        std::thread::scope(|s| {
            let other = s.spawn(|| recover(root.path()));
            let report = recover(root.path());
            assert_eq!(report.recovered + other.join().unwrap().recovered, 1);
        });
        assert!(!stage.exists());
    }
    #[test]
    fn journaled_before_profile_creation() {
        let root = tempfile::tempdir().unwrap();
        let mut lease = Lease::begin(root.path()).unwrap();
        drop(lease.create_image().unwrap());
        lease.arm_profile().unwrap();
        lease.finished = true;
        drop(lease);
        assert_eq!(recover(root.path()).recovered, 1);
    }
}
