//! One pinned, self-contained Windows executable. No shell, arguments, inherited
//! environment, persistent profile reuse or broad package grants. Fail closed if
//! LPAC, explicit handles, child restrictions or atomic job placement fail.
pub(crate) mod recovery;
use sha2::{Digest, Sha256};
use std::{
    ffi::{OsStr, c_void},
    fs::OpenOptions,
    io::{Read, Write},
    mem::{size_of, size_of_val},
    os::windows::{
        ffi::OsStrExt,
        fs::OpenOptionsExt,
        io::{AsRawHandle, FromRawHandle, OwnedHandle},
    },
    path::Path,
    ptr::{null, null_mut},
    sync::{
        atomic::{AtomicBool, Ordering},
        mpsc,
    },
    time::{Duration, Instant},
};
use windows_sys::Win32::{
    Foundation::*,
    Security::{
        Authorization::*,
        Isolation::{CreateAppContainerProfile, DeleteAppContainerProfile},
        *,
    },
    System::{
        JobObjects::*,
        Threading::*,
        WindowsProgramming::{
            PROCESS_CREATION_ALL_APPLICATION_PACKAGES_OPT_OUT,
            PROCESS_CREATION_CHILD_PROCESS_RESTRICTED,
        },
    },
};
type Result<T> = std::result::Result<T, String>;
fn wide(s: impl AsRef<OsStr>) -> Vec<u16> {
    s.as_ref().encode_wide().chain([0]).collect()
}
fn check(ok: i32, label: &str) -> Result<()> {
    if ok == 0 {
        Err(format!(
            "{label} ({})",
            std::io::Error::last_os_error()
                .raw_os_error()
                .unwrap_or_default()
        ))
    } else {
        Ok(())
    }
}
struct Package(PSID);
impl Drop for Package {
    fn drop(&mut self) {
        unsafe {
            FreeSid(self.0);
        }
    }
}
struct Attributes(Vec<usize>);
impl Drop for Attributes {
    fn drop(&mut self) {
        unsafe { DeleteProcThreadAttributeList(self.0.as_mut_ptr().cast()) }
    }
}

impl Package {
    fn new(lease: &mut recovery::Lease) -> Result<Self> {
        let name = lease.profile();
        lease.arm_profile().map_err(|_| "profile journal")?;
        let mut sid = null_mut();
        // SAFETY: name is NUL terminated. A successful call transfers a FreeSid allocation.
        let hr = unsafe {
            CreateAppContainerProfile(
                name.as_ptr(),
                name.as_ptr(),
                name.as_ptr(),
                null(),
                0,
                &mut sid,
            )
        };
        if hr as u32 == 0x800700b7 {
            // A pre-existing profile is never our cleanup target.
            lease
                .disarm_profile()
                .map_err(|_| "profile collision journal")?;
            return Err("existing package refused".into());
        }
        if hr != 0 || sid.is_null() {
            return Err("package sid".into());
        }
        Ok(Self(sid))
    }
    fn sid(&self) -> Result<String> {
        let mut encoded = null_mut();

        // SAFETY: both conversion APIs return LocalFree allocations. The SID is
        // live and each descriptor is applied only to a newly staged local object.
        unsafe {
            check(
                ConvertSidToStringSidW(self.0, &mut encoded),
                "package encoding",
            )?;
            let mut len = 0;
            while *encoded.add(len) != 0 {
                len += 1
            }
            let sid = String::from_utf16_lossy(std::slice::from_raw_parts(encoded, len));
            LocalFree(encoded.cast());
            Ok(sid)
        }
    }
    fn readonly(&self, path: &Path) -> Result<()> {
        let mut descriptor = null_mut();
        let sid = self.sid()?;
        unsafe {
            let acl = wide(format!("D:P(A;;FA;;;OW)(A;;FA;;;SY)(A;;FRFX;;;{sid})"));
            check(
                ConvertStringSecurityDescriptorToSecurityDescriptorW(
                    acl.as_ptr(),
                    SDDL_REVISION_1,
                    &mut descriptor,
                    null_mut(),
                ),
                "package ACL",
            )?;
            let result = check(
                SetFileSecurityW(
                    wide(path).as_ptr(),
                    DACL_SECURITY_INFORMATION | PROTECTED_DACL_SECURITY_INFORMATION,
                    descriptor,
                ),
                "restrict file",
            );
            LocalFree(descriptor);
            result
        }
    }
}
fn check_token(process: HANDLE, package: &Package) -> Result<()> {
    let mut token = null_mut();
    // SAFETY: only query the suspended process. Fixed-width fields use DWORD,
    // the SID is copied into an aligned variable-size reply owned here.
    unsafe {
        check(
            OpenProcessToken(process, TOKEN_QUERY | TOKEN_DUPLICATE, &mut token),
            "open token",
        )?;
        let _owned = OwnedHandle::from_raw_handle(token);
        let mut n = 0;
        {
            let kind = TokenIsAppContainer;
            let mut value = 0u32;
            check(
                GetTokenInformation(token, kind, (&mut value as *mut u32).cast(), 4, &mut n),
                "isolation token",
            )?;
            if value != 1 {
                return Err("LPAC required".into());
            }
        }
        // Compare two descriptors with identical ordinary-user access.
        // Only the explicit package SID may satisfy the restricted token.
        let mut copy = null_mut();
        check(
            DuplicateToken(token, SecurityImpersonation, &mut copy),
            "token copy",
        )?;
        let _copy = OwnedHandle::from_raw_handle(copy);
        for (sid, expected) in [(package.sid()?, true), ("S-1-15-2-1".into(), false)] {
            let acl = wide(format!("O:SYG:SYD:(A;;0x1;;;WD)(A;;0x1;;;{sid})"));
            let mut sd = null_mut();
            check(
                ConvertStringSecurityDescriptorToSecurityDescriptorW(
                    acl.as_ptr(),
                    SDDL_REVISION_1,
                    &mut sd,
                    null_mut(),
                ),
                "access descriptor",
            )?;
            let mut privileges = [0usize; 128];
            let mut len = size_of_val(&privileges) as u32;
            let mut granted = 0;
            let mut allowed = 0;
            let result = AccessCheck(
                sd,
                copy,
                1,
                &GENERIC_MAPPING::default(),
                privileges.as_mut_ptr().cast(),
                &mut len,
                &mut granted,
                &mut allowed,
            );
            let result = check(result, "isolation check");
            LocalFree(sd);
            result?;
            if (allowed != 0) != expected || granted != u32::from(expected) {
                return Err("package access check failed".into());
            }
        }
        let mut buf = [0usize; 128];
        for kind in [TokenAppContainerSid, TokenCapabilities] {
            check(
                GetTokenInformation(
                    token,
                    kind,
                    buf.as_mut_ptr().cast(),
                    size_of_val(&buf) as u32,
                    &mut n,
                ),
                "capability token",
            )?;
            if kind == TokenAppContainerSid {
                let actual =
                    (*(buf.as_ptr().cast::<TOKEN_APPCONTAINER_INFORMATION>())).TokenAppContainer;
                check(EqualSid(actual, package.0), "package mismatch")?;
            } else if (*(buf.as_ptr().cast::<TOKEN_GROUPS>())).GroupCount != 0 {
                return Err("unexpected capabilities".into());
            }
        }
    }
    Ok(())
}

pub(super) fn exchange(exe: &Path, pin: &str, body: String, cancel: &AtomicBool) -> Result<String> {
    if cancel.load(Ordering::Acquire) {
        return Err("cancelled".into());
    }
    let root = exe.parent().ok_or("provider root")?;
    let mut dir = recovery::Lease::begin(root).map_err(|_| "native journal")?;
    let file = dir.path().join("provider.exe");
    let source = OpenOptions::new()
        .read(true)
        .share_mode(1)
        .open(exe)
        .map_err(|_| "provider unavailable")?;
    let mut staged = dir.create_image().map_err(|_| "staging")?;
    let n = std::io::copy(&mut source.take(134217729), &mut staged).map_err(|_| "copy")?;
    drop(staged);
    if n == 0 || n > 134217728 {
        return Err("executable size".into());
    }
    let package = Package::new(&mut dir)?;
    package.readonly(&file)?;
    package.readonly(dir.path())?;
    let mut guard = OpenOptions::new()
        .read(true)
        .share_mode(1)
        .open(&file)
        .map_err(|_| "pin lock")?;
    let mut hash = Sha256::new();
    std::io::copy(&mut guard, &mut hash).map_err(|_| "hash")?;
    if format!("{:x}", hash.finalize()) != pin {
        return Err("executable_mismatch".into());
    }
    let (reader, mut input) = std::io::pipe().map_err(|_| "stdin")?;
    let (output, writer) = std::io::pipe().map_err(|_| "stdout")?;
    let handles = [reader.as_raw_handle(), writer.as_raw_handle()];
    let capabilities = SECURITY_CAPABILITIES {
        AppContainerSid: package.0,
        ..Default::default()
    };
    let deny_children = PROCESS_CREATION_CHILD_PROCESS_RESTRICTED;
    let lpac = PROCESS_CREATION_ALL_APPLICATION_PACKAGES_OPT_OUT;
    let mut pi = PROCESS_INFORMATION::default();
    let job;
    let process;
    let thread;
    // SAFETY: all attribute values and pipe handles are live until CreateProcessW
    // returns. Only these two pipe ends are inherited. The process is placed in
    // the kill-on-close job at creation and validated before the first instruction.
    unsafe {
        let raw = CreateJobObjectW(null(), null());
        if raw.is_null() {
            return Err("job unavailable".into());
        }
        job = OwnedHandle::from_raw_handle(raw);
        let mut limits = JOBOBJECT_EXTENDED_LIMIT_INFORMATION::default();
        limits.BasicLimitInformation.LimitFlags = JOB_OBJECT_LIMIT_KILL_ON_JOB_CLOSE
            | JOB_OBJECT_LIMIT_ACTIVE_PROCESS
            | JOB_OBJECT_LIMIT_PROCESS_MEMORY
            | JOB_OBJECT_LIMIT_DIE_ON_UNHANDLED_EXCEPTION;
        limits.BasicLimitInformation.ActiveProcessLimit = 1;
        limits.ProcessMemoryLimit = 256 * 1024 * 1024;
        check(
            SetInformationJobObject(
                raw,
                JobObjectExtendedLimitInformation,
                (&limits as *const JOBOBJECT_EXTENDED_LIMIT_INFORMATION).cast(),
                size_of_val(&limits) as u32,
            ),
            "job limits",
        )?;
        for handle in handles {
            check(
                SetHandleInformation(handle, HANDLE_FLAG_INHERIT, HANDLE_FLAG_INHERIT),
                "pipe inheritance",
            )?
        }
        let jobs = [raw];
        let mut size = 0;
        InitializeProcThreadAttributeList(null_mut(), 5, 0, &mut size);
        if size == 0 {
            return Err("attribute list".into());
        }
        let mut buf = vec![0usize; size.div_ceil(size_of::<usize>())];
        let list = buf.as_mut_ptr().cast();
        check(
            InitializeProcThreadAttributeList(list, 5, 0, &mut size),
            "attribute list",
        )?;
        let _attributes = Attributes(buf);
        let add = |id: u32, p: *const c_void, n: usize| {
            check(
                UpdateProcThreadAttribute(list, 0, id as usize, p, n, null_mut(), null()),
                "process attribute",
            )
        };
        macro_rules! attr {
            ($key:ident,$v:ident) => {
                add($key, std::ptr::from_ref(&$v).cast(), size_of_val(&$v))?
            };
        }
        attr!(PROC_THREAD_ATTRIBUTE_SECURITY_CAPABILITIES, capabilities);
        attr!(PROC_THREAD_ATTRIBUTE_ALL_APPLICATION_PACKAGES_POLICY, lpac);
        attr!(PROC_THREAD_ATTRIBUTE_CHILD_PROCESS_POLICY, deny_children);
        attr!(PROC_THREAD_ATTRIBUTE_HANDLE_LIST, handles);
        attr!(PROC_THREAD_ATTRIBUTE_JOB_LIST, jobs);
        let mut si = STARTUPINFOEXW::default();
        si.StartupInfo.cb = size_of_val(&si) as u32;
        si.StartupInfo.dwFlags = STARTF_USESTDHANDLES;
        si.StartupInfo.hStdInput = handles[0];
        si.StartupInfo.hStdOutput = handles[1];
        si.StartupInfo.hStdError = handles[1];
        si.lpAttributeList = list;
        let root = std::env::var("SystemRoot").map_err(|_| "system root")?;
        let work = dir.path().to_str().ok_or("stage")?;
        let env = wide(format!(
            "APPDATA={work}\0LOCALAPPDATA={work}\0SystemRoot={root}\0TEMP={work}\0TMP={work}\0USERPROFILE={work}\0windir={root}\0"
        ));
        let mut cmd = wide("provider.exe");
        check(
            CreateProcessW(
                wide(&file).as_ptr(),
                cmd.as_mut_ptr(),
                null(),
                null(),
                1,
                CREATE_SUSPENDED
                    | CREATE_UNICODE_ENVIRONMENT
                    | DETACHED_PROCESS
                    | EXTENDED_STARTUPINFO_PRESENT,
                env.as_ptr().cast(),
                wide(dir.path()).as_ptr(),
                &si.StartupInfo,
                &mut pi,
            ),
            "isolated launch",
        )?;
        process = OwnedHandle::from_raw_handle(pi.hProcess);
        thread = OwnedHandle::from_raw_handle(pi.hThread);
        drop(reader);
        drop(writer);
        let admission = check_token(process.as_raw_handle(), &package).and_then(|_| {
            if cancel.load(Ordering::Acquire) {
                Err("cancelled".into())
            } else if ResumeThread(thread.as_raw_handle()) != 1 {
                Err("resume refused".into())
            } else {
                Ok(())
            }
        });
        if let Err(failure) = admission {
            drop(job);
            WaitForSingleObject(process.as_raw_handle(), 2000);
            return Err(failure);
        }
    }
    let start = Instant::now();
    let (tx, rx) = mpsc::sync_channel(1);
    let send = std::thread::spawn(move || writeln!(input, "{body}"));
    let receive = std::thread::spawn(move || {
        let _ = tx.send(crate::process::read_limited(output));
    });
    let mut response = None;
    let result = loop {
        if cancel.load(Ordering::Acquire) {
            break Err("cancelled".into());
        }
        if start.elapsed() >= Duration::from_secs(15) {
            break Err("timeout".into());
        }
        if response.is_none()
            && let Ok(value) = rx.try_recv()
        {
            match value {
                Ok(v) => response = Some(v),
                Err(e) => break Err(e),
            }
        }
        // SAFETY: the owned process handle is held through termination.
        match unsafe { WaitForSingleObject(process.as_raw_handle(), 10) } {
            WAIT_TIMEOUT => continue,
            WAIT_OBJECT_0 => {
                let mut code = 0;
                let exit_ok = unsafe { GetExitCodeProcess(process.as_raw_handle(), &mut code) }
                    != 0
                    && code == 0;
                // A writer may exit with a broken pipe after we reject its
                // oversized response. Preserve the protocol error in that race.
                let output = response.map(Ok).unwrap_or_else(|| {
                    rx.recv_timeout(Duration::from_secs(1))
                        .unwrap_or_else(|_| Err("missing output".into()))
                });
                if !exit_ok && output.is_ok() {
                    break Err(format!("provider exited ({code:x})"));
                }
                break output;
            }
            _ => break Err("process wait".into()),
        }
    };
    drop(job);
    unsafe {
        WaitForSingleObject(process.as_raw_handle(), 2000);
    }
    let sent = send.join();
    let _ = receive.join();
    if result.is_ok() && !matches!(sent, Ok(Ok(()))) {
        return Err("input delivery".into());
    }
    drop((thread, process, guard));
    drop(package);
    dir.finish()
        .map_err(|e| format!("stage cleanup ({:?})", e.raw_os_error()))?;
    result
}
