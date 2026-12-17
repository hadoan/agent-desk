use std::{
    ffi::OsString,
    fs::{self, File, OpenOptions},
    io::Read,
    os::windows::{
        ffi::OsStringExt,
        fs::{MetadataExt, OpenOptionsExt},
    },
    path::{Path, PathBuf},
    time::{Duration, Instant},
};
use windows_sys::Win32::{
    Storage::{
        FileSystem::{FILE_ATTRIBUTE_REPARSE_POINT, FILE_SHARE_READ},
        Packaging::Appx::{
            GetPackagePathByFullName, GetPackagesByPackageFamily, GetStagedPackageOrigin,
            PackageOrigin_Store,
        },
    },
    System::SystemInformation::GetSystemDirectoryW,
};

const MISSING: &str = "Codex Store package unavailable";
const FAMILY: windows_sys::core::PCWSTR = windows_sys::core::w!("OpenAI.Codex_2p2nqsd0c76g0");

pub(super) fn system() -> Result<PathBuf, String> {
    let mut buffer = [0u16; 512];
    // SAFETY: length counts writable UTF-16 code units in the supplied array.
    let len = unsafe { GetSystemDirectoryW(buffer.as_mut_ptr(), buffer.len() as u32) } as usize;
    if len == 0 || len >= buffer.len() {
        return Err(MISSING.into());
    }
    Ok(OsString::from_wide(&buffer[..len]).into())
}

fn executable() -> Result<PathBuf, String> {
    // No PATH lookup, registry command strings or app execution aliases.
    // An ambiguous package family or an unsupported install layout fails closed.
    let mut names = [std::ptr::null_mut(); 1];
    let mut count = 1;
    let mut storage = [0u16; 512];
    let mut size = storage.len() as u32;
    let mut path = [0u16; 1024];
    let mut len = path.len() as u32;
    let mut origin = 0;
    // SAFETY: each size matches its buffer. The API returns a pointer into
    // storage, which remains live throughout both subsequent OS calls.
    unsafe {
        if GetPackagesByPackageFamily(
            FAMILY,
            &mut count,
            names.as_mut_ptr(),
            &mut size,
            storage.as_mut_ptr(),
        ) != 0
            || count != 1
            || names[0].is_null()
            || GetStagedPackageOrigin(names[0], &mut origin) != 0
            || origin != PackageOrigin_Store
            || GetPackagePathByFullName(names[0], &mut len, path.as_mut_ptr()) != 0
            || len < 2
            || len as usize > path.len()
        {
            return Err(MISSING.into());
        }
    }
    let base = PathBuf::from(OsString::from_wide(&path[..len as usize - 1]));
    if !base.is_absolute()
        || base.parent().and_then(Path::file_name) != Some("WindowsApps".as_ref())
    {
        return Err(MISSING.into());
    }
    let exe = base.join("app").join("resources").join("codex.exe");
    for path in exe.ancestors().take(4) {
        if fs::symlink_metadata(path)
            .map_err(|_| MISSING)?
            .file_attributes()
            & FILE_ATTRIBUTE_REPARSE_POINT
            != 0
        {
            return Err(MISSING.into());
        }
    }
    Ok(exe)
}

pub(super) struct Binary {
    pub path: PathBuf,
    pub sha256: String,
    // Prevent replacement between hashing, authorization and process creation.
    _lock: File,
}

impl Binary {
    pub fn open() -> Result<Self, String> {
        const LIMIT: u64 = 512 * 1024 * 1024;
        let path = executable()?;
        let mut file = OpenOptions::new()
            .read(true)
            .share_mode(FILE_SHARE_READ)
            .open(&path)
            .map_err(|_| MISSING)?;
        let stat = file.metadata().map_err(|_| MISSING)?;
        if !stat.is_file() || !(1..=LIMIT).contains(&stat.len()) {
            return Err(MISSING.into());
        }
        let mut digest = ring::digest::Context::new(&ring::digest::SHA256);
        let mut bytes = vec![0u8; 256 * 1024];
        let mut read = 0;
        let start = Instant::now();
        loop {
            let n = file.read(&mut bytes).map_err(|_| MISSING)?;
            if n == 0 {
                break;
            }
            read += n as u64;
            if read > LIMIT || start.elapsed() > Duration::from_secs(15) {
                return Err(MISSING.into());
            }
            digest.update(&bytes[..n]);
        }
        if read != stat.len() {
            return Err(MISSING.into());
        }
        let sha256 = digest
            .finish()
            .as_ref()
            .iter()
            .map(|b| format!("{b:02x}"))
            .collect();
        Ok(Self {
            path,
            sha256,
            _lock: file,
        })
    }
}

// An interactive login needs its own console handles, even if Agent Desk
// itself was launched by a terminal with redirected standard streams.
pub(super) fn launch_login(binary: Binary, profile: super::profile::Profile) -> Result<(), String> {
    use std::{
        os::windows::{
            ffi::OsStrExt,
            io::{AsRawHandle, FromRawHandle, OwnedHandle},
        },
        ptr,
    };
    use windows_sys::Win32::System::Threading::{
        CREATE_NEW_CONSOLE, CREATE_UNICODE_ENVIRONMENT, CreateProcessW, PROCESS_INFORMATION,
        STARTUPINFOW, TerminateProcess, WaitForSingleObject,
    };
    const FAILED: &str = "Codex login unavailable";
    let command = profile.login(&binary.path)?;
    let wide = |value: &std::ffi::OsStr| value.encode_wide().chain([0]).collect::<Vec<_>>();
    let exe = wide(command.get_program());
    let cwd = wide(command.get_current_dir().ok_or(FAILED)?.as_os_str());
    // Arguments are fixed by Profile::login, with no executable, model,
    // credential or other caller-provided string in the command line.
    let mut line = String::from("codex.exe");
    for arg in command.get_args() {
        let arg = arg.to_str().ok_or(FAILED)?;
        if arg.contains([' ', '\\', '\0']) {
            return Err(FAILED.into());
        }
        line.push(' ');
        line.push_str(&arg.replace('"', "\\\""));
    }
    let mut line = wide(line.as_ref());
    let mut env = Vec::new();
    for (name, value) in command.get_envs() {
        env.extend(name.encode_wide());
        env.push(b'=' as u16);
        env.extend(wide(value.ok_or(FAILED)?));
    }
    env.push(0);
    let info = STARTUPINFOW {
        cb: std::mem::size_of::<STARTUPINFOW>() as u32,
        ..Default::default()
    };
    let mut process = PROCESS_INFORMATION::default();
    // SAFETY: all pointers are live, nul-terminated UTF-16 buffers. No
    // inherited handles, shell, or parent console is supplied to the login.
    let handle = unsafe {
        if CreateProcessW(
            exe.as_ptr(),
            line.as_mut_ptr(),
            ptr::null(),
            ptr::null(),
            0,
            CREATE_NEW_CONSOLE | CREATE_UNICODE_ENVIRONMENT,
            env.as_ptr().cast(),
            cwd.as_ptr(),
            &info,
            &mut process,
        ) == 0
        {
            return Err(FAILED.into());
        }
        drop(OwnedHandle::from_raw_handle(process.hThread));
        OwnedHandle::from_raw_handle(process.hProcess)
    };
    let handle = std::sync::Arc::new(handle);
    let wait = handle.clone();
    std::thread::Builder::new()
        .name("codex-login".into())
        .spawn(move || {
            // SAFETY: owned process handle remains open until this thread exits.
            unsafe {
                if WaitForSingleObject(wait.as_raw_handle(), 300_000) != 0 {
                    TerminateProcess(wait.as_raw_handle(), 1);
                }
            }
            drop((binary, profile));
        })
        .map_err(|_| {
            // SAFETY: the original process handle is still owned here.
            unsafe {
                TerminateProcess(handle.as_raw_handle(), 1);
            }
            FAILED
        })?;
    Ok(())
}
