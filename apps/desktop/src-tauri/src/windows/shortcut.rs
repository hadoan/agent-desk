use super::{AppHandle, INVALID, Result, UNAVAILABLE};
use std::{
    fs,
    io::{ErrorKind, Write},
    os::windows::fs::MetadataExt,
    path::{Path, PathBuf},
    ptr::null_mut,
    sync::mpsc::sync_channel,
    thread::{Builder, JoinHandle},
};
use windows_sys::Win32::{
    Foundation::{ERROR_HOTKEY_ALREADY_REGISTERED, GetLastError},
    Storage::FileSystem::FILE_ATTRIBUTE_REPARSE_POINT,
    System::Threading::GetCurrentThreadId,
    UI::{
        Input::KeyboardAndMouse::{
            MOD_CONTROL, MOD_NOREPEAT, MOD_SHIFT, RegisterHotKey, UnregisterHotKey, VK_F9, VK_F10,
            VK_F11,
        },
        WindowsAndMessaging::{
            GetMessageW, MSG, PM_NOREMOVE, PeekMessageW, PostThreadMessageW, WM_HOTKEY, WM_QUIT,
        },
    },
};

const COLLISION: &str = "Shortcut already in use";
const ID: i32 = 1;
const OFF: &str = "off";

fn key_code(key: &str) -> Result<Option<u16>> {
    match key {
        OFF => Ok(None),
        "Ctrl+Shift+F9" => Ok(Some(VK_F9)),
        "Ctrl+Shift+F10" => Ok(Some(VK_F10)),
        "Ctrl+Shift+F11" => Ok(Some(VK_F11)),
        _ => Err(INVALID),
    }
}

// Each registration owns its message queue. RegisterHotKey and UnregisterHotKey
// must run on the same thread. No polling, hook, or general keyboard capture.
struct Binding {
    thread_id: u32,
    thread: Option<JoinHandle<()>>,
}
impl Binding {
    fn new(code: u16, on_press: impl Fn() + Send + 'static) -> Result<Self> {
        let (send, recv) = sync_channel(1);
        let thread = Builder::new()
            .name("desktop-shortcut".into())
            .spawn(move || {
                let mut msg = MSG::default();
                // SAFETY: msg lives on this thread. Null HWND binds the key to
                // this thread's queue, which PeekMessage creates before publication.
                unsafe {
                    PeekMessageW(&mut msg, null_mut(), 0, 0, PM_NOREMOVE);
                    if RegisterHotKey(
                        null_mut(),
                        ID,
                        MOD_CONTROL | MOD_SHIFT | MOD_NOREPEAT,
                        u32::from(code),
                    ) == 0
                    {
                        let reason = if GetLastError() == ERROR_HOTKEY_ALREADY_REGISTERED {
                            COLLISION
                        } else {
                            UNAVAILABLE
                        };
                        let _ = send.send(Err(reason));
                        return;
                    }
                    if send.send(Ok(GetCurrentThreadId())).is_ok() {
                        while GetMessageW(&mut msg, null_mut(), 0, 0) > 0 {
                            if msg.message == WM_HOTKEY && msg.wParam == ID as usize {
                                on_press()
                            }
                        }
                    }
                    UnregisterHotKey(null_mut(), ID);
                }
            })
            .map_err(|_| UNAVAILABLE)?;
        let thread_id = recv.recv().map_err(|_| UNAVAILABLE)??;
        Ok(Self {
            thread_id,
            thread: Some(thread),
        })
    }
    fn bind(app: &AppHandle, key: &str) -> Result<Option<Self>> {
        let Some(code) = key_code(key)? else {
            return Ok(None);
        };
        let app = app.clone();
        Self::new(code, move || {
            let main = app.clone();
            let _ = app.run_on_main_thread(move || crate::show(&main));
        })
        .map(Some)
    }
}
impl Drop for Binding {
    fn drop(&mut self) {
        if let Some(thread) = self.thread.take() {
            // SAFETY: the live thread published its own queue ID. WM_QUIT
            // has no pointer arguments and cleanly ends the blocking read.
            if thread.is_finished()
                || unsafe { PostThreadMessageW(self.thread_id, WM_QUIT, 0, 0) } != 0
            {
                let _ = thread.join();
            }
        }
    }
}

fn read(path: &Path) -> Result<String> {
    match path.symlink_metadata() {
        Err(e) if e.kind() == ErrorKind::NotFound => Ok(OFF.into()),
        Ok(m)
            if m.is_file()
                && m.file_attributes() & FILE_ATTRIBUTE_REPARSE_POINT == 0
                && m.len() <= 24 =>
        {
            let name = fs::read_to_string(path).map_err(|_| UNAVAILABLE)?;
            key_code(&name)?;
            Ok(name)
        }
        _ => Err(UNAVAILABLE),
    }
}
fn save(path: &Path, previous: &str, key: &str) -> Result<()> {
    if read(path)? != previous {
        return Err(UNAVAILABLE);
    }
    let temp = path.with_extension(format!("{}.partial.local", std::process::id()));
    let mut file = fs::File::create_new(&temp).map_err(|_| UNAVAILABLE)?;
    let result = file.write_all(key.as_bytes()).and_then(|_| file.sync_all());
    drop(file);
    if result.and_then(|_| fs::rename(&temp, path)).is_err() {
        let _ = fs::remove_file(temp);
        return Err(UNAVAILABLE);
    }
    Ok(())
}

pub(super) struct Setting {
    path: Option<PathBuf>,
    requested: String,
    binding: Option<Binding>,
}
impl Setting {
    pub(super) fn load(app: &AppHandle, root: Option<PathBuf>) -> Self {
        let path = root.map(|p| p.join("desktop-shortcut-v1.local"));
        let requested = path.as_deref().and_then(|p| read(p).ok());
        let path = path.filter(|_| requested.is_some());
        let requested = requested.unwrap_or_else(|| OFF.into());
        // A collision during launch must not break startup or silently choose
        // a different combination. Settings exposes wanted and active states.
        let binding = Binding::bind(app, &requested).ok().flatten();
        Self {
            path,
            requested,
            binding,
        }
    }
    pub(super) fn available(&self) -> bool {
        self.path.is_some()
    }
    pub(super) fn requested(&self) -> &str {
        &self.requested
    }
    pub(super) fn active(&self) -> bool {
        self.binding
            .as_ref()
            .is_some_and(|b| b.thread.as_ref().is_some_and(|t| !t.is_finished()))
    }
    pub(super) fn release(&mut self) {
        self.binding = None
    }
    pub(super) fn replace(&mut self, app: &AppHandle, key: &str) -> Result<()> {
        self.update(key, |key| Binding::bind(app, key))
    }
    fn update(
        &mut self,
        key: &str,
        bind: impl FnOnce(&str) -> Result<Option<Binding>>,
    ) -> Result<()> {
        let path = self.path.as_ref().ok_or(UNAVAILABLE)?;
        key_code(key)?;
        if key == self.requested && (self.active() || key == OFF) {
            return Ok(());
        }
        // Acquire and persist before replacing the old binding. A collision or
        // failed save drops only the candidate, leaving the old key usable.
        let candidate = bind(key)?;
        save(path, &self.requested, key)?;
        self.requested = key.into();
        self.binding = candidate;
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn fixed_choices_only() {
        assert_eq!(key_code(OFF), Ok(None));
        assert_eq!(key_code("Ctrl+Shift+F9"), Ok(Some(VK_F9)));
        assert_eq!(key_code("Ctrl+Shift+F10"), Ok(Some(VK_F10)));
        assert_eq!(key_code("Ctrl+Shift+F11"), Ok(Some(VK_F11)));
        assert!(key_code("Ctrl+Shift+F12").is_err());
        assert!(key_code("A").is_err());
    }
    #[test]
    fn invalid_storage_is_never_replaced() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("shortcut.local");
        assert_eq!(read(&path).unwrap(), OFF);
        save(&path, OFF, "Ctrl+Shift+F9").unwrap();
        assert_eq!(read(&path).unwrap(), "Ctrl+Shift+F9");
        assert!(save(&path, OFF, "Ctrl+Shift+F11").is_err());
        fs::write(&path, "foreign data").unwrap();
        assert!(save(&path, "Ctrl+Shift+F9", OFF).is_err());
        assert_eq!(fs::read(&path).unwrap(), b"foreign data");
    }
    #[test]
    #[ignore = "temporarily reserves one global Windows shortcut with a no-op handler"]
    fn transient_windows_collision_and_release() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("shortcut.local");
        let mut settings = Setting {
            path: Some(path.clone()),
            requested: OFF.into(),
            binding: None,
        };
        let bind = |key: &str| {
            key_code(key)?
                .map(|code| Binding::new(code, || {}))
                .transpose()
        };
        let key = ["Ctrl+Shift+F11", "Ctrl+Shift+F10", "Ctrl+Shift+F9"]
            .into_iter()
            .find(|k| settings.update(k, bind).is_ok())
            .expect("no available shortcut for live test");
        assert!(settings.active());
        assert!(matches!(bind(key), Err(COLLISION)));
        let other = if key == "Ctrl+Shift+F11" {
            "Ctrl+Shift+F9"
        } else {
            "Ctrl+Shift+F11"
        };
        assert_eq!(settings.update(other, |_| Err(COLLISION)), Err(COLLISION));
        assert_eq!(read(&path).unwrap(), key);
        assert!(settings.active());
        settings.update(OFF, bind).unwrap();
        assert!(!settings.active());
        assert_eq!(read(&path).unwrap(), OFF);
        drop(bind(key).unwrap().unwrap());
    }
}
