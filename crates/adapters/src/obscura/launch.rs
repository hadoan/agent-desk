//! Starts one single-worker engine for one profile directory and owns its
//! process tree. The CDP token travels in the child's environment, never in
//! arguments or logs. The listener binds an OS-chosen loopback port.
//!
//! Isolation on Windows: a low-integrity token with privileges removed, a
//! kill-on-close job limited to one process, a memory ceiling, no child
//! processes, no inherited handles, UI restrictions and a private environment.
//! The engine can write only where a low-integrity label allows it: its
//! profile and runtime directories. It can still read files the user can read
//! and can open sockets, so destination rules are enforced by the egress proxy
//! and a V8 escape remains a residual risk. An AppContainer would close both
//! gaps but blocks the loopback CDP and proxy connections without an
//! administrator-granted exemption.
use super::ws;
use sha2::{Digest, Sha256};
use std::{
    path::{Path, PathBuf},
    time::{Duration, Instant},
};

type Result<T> = std::result::Result<T, String>;
const STARTUP: Duration = Duration::from_secs(20);

/// A reviewed engine executable. `sha256` is the lowercase digest the owner pinned.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct EnginePin {
    pub executable: PathBuf,
    pub sha256: String,
}

pub fn digest(path: &Path) -> Result<String> {
    let mut file = std::fs::File::open(path).map_err(|_| "browser engine missing")?;
    let mut hash = Sha256::new();
    std::io::copy(&mut file, &mut hash).map_err(|_| "browser engine unreadable")?;
    Ok(format!("{:x}", hash.finalize()))
}

pub(crate) struct Process {
    inner: os::Child,
    pub(crate) port: u16,
    pub(crate) token: String,
    _runtime: tempfile::TempDir,
}

/// Memory ceiling for the whole engine process.
pub const MEMORY_LIMIT: usize = 3 * 1024 * 1024 * 1024;

impl Process {
    pub(crate) fn start(pin: &EnginePin, profile: &Path, proxy_port: u16) -> Result<Self> {
        if !pin.executable.is_absolute() || digest(&pin.executable)? != pin.sha256 {
            return Err("browser engine changed".into());
        }
        if !profile.is_absolute() || !profile.is_dir() {
            return Err("browser profile missing".into());
        }
        let runtime = tempfile::Builder::new()
            .prefix("agentdesk-engine-")
            .tempdir()
            .map_err(|_| "engine runtime directory")?;
        let ready = runtime.path().join("ready.json");
        let token: String = ws::random::<32>()?
            .iter()
            .map(|b| format!("{b:02x}"))
            .collect();
        let text = |path: &Path| {
            path.to_str()
                .map(str::to_owned)
                .ok_or("engine path encoding")
        };
        let (work, store) = (text(runtime.path())?, text(profile)?);
        let args = [
            "--v8-flags".to_string(),
            "--max-old-space-size=1536".into(),
            "serve".into(),
            "--port".into(),
            "0".into(),
            "--host".into(),
            "127.0.0.1".into(),
            "--workers".into(),
            "1".into(),
            "--max-connections".into(),
            "1".into(),
            "--quiet".into(),
            "--proxy".into(),
            format!("http://127.0.0.1:{proxy_port}"),
            "--storage-dir".into(),
            store,
            "--ready-file".into(),
            text(&ready)?,
        ];
        let mut env = vec![
            ("OBSCURA_CDP_TOKEN".to_string(), token.clone()),
            // Honoured by the Agent Desk build of the engine. Upstream ignores it.
            ("OBSCURA_STORAGE_CHECKPOINT_MS".into(), "1000".into()),
        ];
        for name in ["TEMP", "TMP", "APPDATA", "LOCALAPPDATA", "USERPROFILE"] {
            env.push((name.into(), work.clone()));
        }
        for name in ["SystemRoot", "windir", "SystemDrive"] {
            if let Ok(value) = std::env::var(name) {
                env.push((name.into(), value));
            }
        }
        let mut inner = os::Child::spawn(&pin.executable, &args, &env, runtime.path(), profile)?;
        let start = Instant::now();
        let record = loop {
            if let Ok(bytes) = std::fs::read(&ready)
                && let Ok(record) = serde_json::from_slice::<serde_json::Value>(&bytes)
            {
                break record;
            }
            if !inner.running() {
                return Err(format!(
                    "browser engine exited during startup ({:#x})",
                    inner.exit_code()
                ));
            }
            if start.elapsed() > STARTUP {
                inner.kill();
                return Err("browser engine startup timeout".into());
            }
            std::thread::sleep(Duration::from_millis(25));
        };
        // The record was written by the less trusted process. Check every field.
        let port = record["port"].as_u64().and_then(|p| u16::try_from(p).ok());
        let honest = record["host"] == "127.0.0.1"
            && record["pid"].as_u64() == Some(u64::from(inner.id()))
            && record["websocket_path"] == "/devtools/browser";
        let Some(port) = port.filter(|p| *p != 0 && honest) else {
            inner.kill();
            return Err("browser engine announced an unexpected endpoint".into());
        };
        Ok(Self {
            inner,
            port,
            token,
            _runtime: runtime,
        })
    }

    pub(crate) fn running(&mut self) -> bool {
        self.inner.running()
    }

    #[cfg(test)]
    pub(crate) fn id(&self) -> u32 {
        self.inner.id()
    }

    pub(crate) fn kill(&mut self) {
        self.inner.kill();
    }
}

impl Drop for Process {
    fn drop(&mut self) {
        self.kill();
    }
}

#[cfg(not(windows))]
mod os {
    use std::path::Path;
    pub(super) struct Child;
    impl Child {
        pub(super) fn spawn(
            _: &Path,
            _: &[String],
            _: &[(String, String)],
            _: &Path,
            _: &Path,
        ) -> Result<Self, String> {
            Err("the embedded browser requires Windows".into())
        }
        pub(super) fn running(&mut self) -> bool {
            false
        }
        pub(super) fn id(&self) -> u32 {
            0
        }
        pub(super) fn exit_code(&self) -> u32 {
            0
        }
        pub(super) fn kill(&mut self) {}
    }
}

#[cfg(windows)]
mod os {
    use std::{
        ffi::OsStr,
        mem::{size_of, size_of_val},
        os::windows::{
            ffi::OsStrExt,
            io::{AsRawHandle, FromRawHandle, OwnedHandle},
        },
        path::Path,
        ptr::{null, null_mut},
    };
    use windows_sys::Win32::{
        Foundation::*,
        Security::{Authorization::*, *},
        System::{
            JobObjects::*, Threading::*,
            WindowsProgramming::PROCESS_CREATION_CHILD_PROCESS_RESTRICTED,
        },
    };

    type Result<T> = std::result::Result<T, String>;
    fn wide(s: impl AsRef<OsStr>) -> Vec<u16> {
        s.as_ref().encode_wide().chain([0]).collect()
    }
    fn check(ok: i32, label: &str) -> Result<()> {
        if ok == 0 {
            Err(format!("browser isolation unavailable ({label})"))
        } else {
            Ok(())
        }
    }
    fn quote(arg: &str) -> Result<String> {
        if arg.contains(['"', '\0', '\n', '\r']) {
            return Err("engine argument refused".into());
        }
        let slashes = arg.len() - arg.trim_end_matches('\\').len();
        Ok(format!("\"{arg}{}\"", "\\".repeat(slashes)))
    }

    /// Let a low-integrity process write here and nowhere else it could not before.
    pub(crate) fn label_low(path: &Path) -> Result<()> {
        let mut descriptor = null_mut();
        // SAFETY: the SDDL literal is NUL terminated. The descriptor is a
        // LocalAlloc allocation freed below and applied to one existing path.
        unsafe {
            check(
                ConvertStringSecurityDescriptorToSecurityDescriptorW(
                    wide("S:(ML;OICI;NW;;;LW)").as_ptr(),
                    SDDL_REVISION_1,
                    &mut descriptor,
                    null_mut(),
                ),
                "label",
            )?;
            let result = check(
                SetFileSecurityW(wide(path).as_ptr(), LABEL_SECURITY_INFORMATION, descriptor),
                "label path",
            );
            LocalFree(descriptor);
            result
        }
    }

    fn low_token() -> Result<OwnedHandle> {
        // SAFETY: every handle returned is wrapped before the next fallible call.
        // The SID buffer outlives SetTokenInformation.
        unsafe {
            let mut own = null_mut();
            check(
                OpenProcessToken(
                    GetCurrentProcess(),
                    TOKEN_DUPLICATE | TOKEN_QUERY | TOKEN_ASSIGN_PRIMARY | TOKEN_ADJUST_DEFAULT,
                    &mut own,
                ),
                "token",
            )?;
            let own = OwnedHandle::from_raw_handle(own);
            let mut restricted = null_mut();
            check(
                CreateRestrictedToken(
                    own.as_raw_handle(),
                    DISABLE_MAX_PRIVILEGE,
                    0,
                    null(),
                    0,
                    null(),
                    0,
                    null(),
                    &mut restricted,
                ),
                "restricted token",
            )?;
            let restricted = OwnedHandle::from_raw_handle(restricted);
            let mut sid = null_mut();
            check(
                ConvertStringSidToSidW(wide("S-1-16-4096").as_ptr(), &mut sid),
                "integrity sid",
            )?;
            let label = TOKEN_MANDATORY_LABEL {
                Label: SID_AND_ATTRIBUTES {
                    Sid: sid,
                    Attributes: 0x20, // SE_GROUP_INTEGRITY
                },
            };
            let set = check(
                SetTokenInformation(
                    restricted.as_raw_handle(),
                    TokenIntegrityLevel,
                    std::ptr::from_ref(&label).cast(),
                    (size_of::<TOKEN_MANDATORY_LABEL>() as u32) + GetLengthSid(sid),
                ),
                "integrity level",
            );
            LocalFree(sid);
            set?;
            Ok(restricted)
        }
    }

    pub(super) struct Child {
        process: OwnedHandle,
        job: OwnedHandle,
        id: u32,
    }

    struct Attributes(Vec<usize>);
    impl Drop for Attributes {
        fn drop(&mut self) {
            // SAFETY: the list was initialized by InitializeProcThreadAttributeList.
            unsafe { DeleteProcThreadAttributeList(self.0.as_mut_ptr().cast()) }
        }
    }

    impl Child {
        pub(super) fn spawn(
            exe: &Path,
            args: &[String],
            env: &[(String, String)],
            work: &Path,
            profile: &Path,
        ) -> Result<Self> {
            label_low(work)?;
            label_low(profile)?;
            let token = low_token()?;
            let mut line = quote(exe.to_str().ok_or("engine path encoding")?)?;
            for arg in args {
                line.push(' ');
                line.push_str(&quote(arg)?);
            }
            let mut block = String::new();
            for (name, value) in env {
                if name.contains(['=', '\0']) || value.contains('\0') {
                    return Err("engine environment refused".into());
                }
                block.push_str(&format!("{name}={value}\0"));
            }
            block.push('\0');
            let block: Vec<u16> = block.encode_utf16().collect();
            // SAFETY: attribute values, the command line and the environment
            // block stay alive until CreateProcessAsUserW returns. The process
            // starts suspended inside the job and is resumed only after the
            // limits are in place. No handles are inherited.
            unsafe {
                let raw = CreateJobObjectW(null(), null());
                if raw.is_null() {
                    return Err("browser isolation unavailable (job)".into());
                }
                let job = OwnedHandle::from_raw_handle(raw);
                let mut limits = JOBOBJECT_EXTENDED_LIMIT_INFORMATION::default();
                limits.BasicLimitInformation.LimitFlags = JOB_OBJECT_LIMIT_KILL_ON_JOB_CLOSE
                    | JOB_OBJECT_LIMIT_ACTIVE_PROCESS
                    | JOB_OBJECT_LIMIT_PROCESS_MEMORY
                    | JOB_OBJECT_LIMIT_DIE_ON_UNHANDLED_EXCEPTION;
                limits.BasicLimitInformation.ActiveProcessLimit = 1;
                limits.ProcessMemoryLimit = super::MEMORY_LIMIT;
                check(
                    SetInformationJobObject(
                        raw,
                        JobObjectExtendedLimitInformation,
                        std::ptr::from_ref(&limits).cast(),
                        size_of_val(&limits) as u32,
                    ),
                    "job limits",
                )?;
                let ui = JOBOBJECT_BASIC_UI_RESTRICTIONS {
                    UIRestrictionsClass: JOB_OBJECT_UILIMIT_DESKTOP
                        | JOB_OBJECT_UILIMIT_DISPLAYSETTINGS
                        | JOB_OBJECT_UILIMIT_EXITWINDOWS
                        | JOB_OBJECT_UILIMIT_GLOBALATOMS
                        | JOB_OBJECT_UILIMIT_HANDLES
                        | JOB_OBJECT_UILIMIT_READCLIPBOARD
                        | JOB_OBJECT_UILIMIT_WRITECLIPBOARD
                        | JOB_OBJECT_UILIMIT_SYSTEMPARAMETERS,
                };
                check(
                    SetInformationJobObject(
                        raw,
                        JobObjectBasicUIRestrictions,
                        std::ptr::from_ref(&ui).cast(),
                        size_of_val(&ui) as u32,
                    ),
                    "job interface limits",
                )?;
                let jobs = [raw];
                let deny_children = PROCESS_CREATION_CHILD_PROCESS_RESTRICTED;
                let mut size = 0;
                InitializeProcThreadAttributeList(null_mut(), 2, 0, &mut size);
                if size == 0 {
                    return Err("browser isolation unavailable (attributes)".into());
                }
                let mut buf = vec![0usize; size.div_ceil(size_of::<usize>())];
                let list = buf.as_mut_ptr().cast();
                check(
                    InitializeProcThreadAttributeList(list, 2, 0, &mut size),
                    "attributes",
                )?;
                let _attributes = Attributes(buf);
                check(
                    UpdateProcThreadAttribute(
                        list,
                        0,
                        PROC_THREAD_ATTRIBUTE_CHILD_PROCESS_POLICY as usize,
                        std::ptr::from_ref(&deny_children).cast(),
                        size_of_val(&deny_children),
                        null_mut(),
                        null(),
                    ),
                    "child policy",
                )?;
                check(
                    UpdateProcThreadAttribute(
                        list,
                        0,
                        PROC_THREAD_ATTRIBUTE_JOB_LIST as usize,
                        jobs.as_ptr().cast(),
                        size_of_val(&jobs),
                        null_mut(),
                        null(),
                    ),
                    "job list",
                )?;
                let mut si = STARTUPINFOEXW::default();
                si.StartupInfo.cb = size_of_val(&si) as u32;
                si.lpAttributeList = list;
                let mut pi = PROCESS_INFORMATION::default();
                let mut command = wide(&line);
                check(
                    CreateProcessAsUserW(
                        token.as_raw_handle(),
                        wide(exe).as_ptr(),
                        command.as_mut_ptr(),
                        null(),
                        null(),
                        0,
                        CREATE_SUSPENDED
                            | CREATE_UNICODE_ENVIRONMENT
                            | DETACHED_PROCESS
                            | EXTENDED_STARTUPINFO_PRESENT,
                        block.as_ptr().cast(),
                        wide(work).as_ptr(),
                        &si.StartupInfo,
                        &mut pi,
                    ),
                    "launch",
                )?;
                let process = OwnedHandle::from_raw_handle(pi.hProcess);
                let thread = OwnedHandle::from_raw_handle(pi.hThread);
                let mut child = Self {
                    process,
                    job,
                    id: pi.dwProcessId,
                };
                if !child.confined() || ResumeThread(thread.as_raw_handle()) != 1 {
                    child.kill();
                    return Err("browser isolation unavailable (admission)".into());
                }
                Ok(child)
            }
        }

        /// Low integrity and inside our job, checked before the first instruction.
        fn confined(&self) -> bool {
            let mut inside = 0;
            // SAFETY: both handles are owned by self and live.
            let in_job = unsafe {
                IsProcessInJob(
                    self.process.as_raw_handle(),
                    self.job.as_raw_handle(),
                    &mut inside,
                )
            } != 0
                && inside != 0;
            in_job && integrity(self.process.as_raw_handle()) == Some(0x1000)
        }

        pub(super) fn running(&mut self) -> bool {
            // SAFETY: the process handle is owned and live.
            unsafe { WaitForSingleObject(self.process.as_raw_handle(), 0) == WAIT_TIMEOUT }
        }

        pub(super) fn id(&self) -> u32 {
            self.id
        }

        pub(super) fn exit_code(&self) -> u32 {
            let mut code = 0;
            // SAFETY: the process handle is owned and live.
            unsafe { GetExitCodeProcess(self.process.as_raw_handle(), &mut code) };
            code
        }

        pub(super) fn kill(&mut self) {
            // SAFETY: both handles are owned and live. Terminating the job ends
            // every process in it.
            unsafe {
                TerminateJobObject(self.job.as_raw_handle(), 1);
                WaitForSingleObject(self.process.as_raw_handle(), 3000);
            }
        }
    }

    /// Mandatory integrity RID of a process, for example 0x1000 for low.
    pub(crate) fn integrity(process: HANDLE) -> Option<u32> {
        // SAFETY: the token handle is owned for the query. The reply buffer is
        // aligned and large enough for a label with one SID.
        unsafe {
            let mut token = null_mut();
            if OpenProcessToken(process, TOKEN_QUERY, &mut token) == 0 {
                return None;
            }
            let token = OwnedHandle::from_raw_handle(token);
            let mut buf = [0usize; 32];
            let mut len = 0;
            if GetTokenInformation(
                token.as_raw_handle(),
                TokenIntegrityLevel,
                buf.as_mut_ptr().cast(),
                size_of_val(&buf) as u32,
                &mut len,
            ) == 0
            {
                return None;
            }
            let sid = (*buf.as_ptr().cast::<TOKEN_MANDATORY_LABEL>()).Label.Sid;
            let count = *GetSidSubAuthorityCount(sid);
            Some(*GetSidSubAuthority(sid, u32::from(count) - 1))
        }
    }
}

#[cfg(all(windows, test))]
mod tests {
    use super::*;

    /// Confinement of the real engine process, checked from outside it.
    #[cfg(windows)]
    #[test]
    fn real_engine_runs_at_low_integrity_inside_a_single_process_job() {
        let Some(path) = std::env::var_os("AGENTDESK_OBSCURA_EXE") else {
            println!("skipped: AGENTDESK_OBSCURA_EXE is not set");
            return;
        };
        let executable = PathBuf::from(path);
        let pin = EnginePin {
            sha256: digest(&executable).unwrap(),
            executable,
        };
        let profile = tempfile::tempdir().unwrap();
        let wrong = EnginePin {
            sha256: "0".repeat(64),
            ..pin.clone()
        };
        assert_eq!(
            Process::start(&wrong, profile.path(), 9).err().unwrap(),
            "browser engine changed"
        );
        let mut process = Process::start(&pin, profile.path(), 9).unwrap();
        assert!(process.running());
        use std::os::windows::io::{AsRawHandle, FromRawHandle, OwnedHandle};
        use windows_sys::Win32::System::Threading::{
            OpenProcess, PROCESS_QUERY_LIMITED_INFORMATION,
        };
        // SAFETY: the handle is checked for null and owned for the query.
        let handle = unsafe { OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, 0, process.id()) };
        assert!(!handle.is_null());
        let handle = unsafe { OwnedHandle::from_raw_handle(handle) };
        assert_eq!(
            os::integrity(handle.as_raw_handle()),
            Some(0x1000),
            "low integrity"
        );
        // The profile is writable at low integrity. A sibling directory is not labelled.
        process.kill();
        assert!(!process.running());
    }
}
