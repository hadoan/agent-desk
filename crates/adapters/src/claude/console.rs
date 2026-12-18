use std::{
    ffi::OsStr,
    io,
    os::windows::{
        ffi::OsStrExt,
        io::{AsRawHandle, FromRawHandle, OwnedHandle},
    },
    path::Path,
    process::Command,
    ptr::null,
};
use windows_sys::Win32::System::Threading::{
    CREATE_NEW_CONSOLE, CREATE_UNICODE_ENVIRONMENT, CreateProcessW, INFINITE, PROCESS_INFORMATION,
    STARTUPINFOW, WaitForSingleObject,
};

pub(super) fn spawn(command: &Command, directory: tempfile::TempDir) -> io::Result<()> {
    let program = wide(command.get_program());
    let cwd = wide(directory.path().as_os_str());
    let mut line = Vec::new();
    quote(command.get_program(), &mut line);
    for arg in command.get_args() {
        line.push(u16::from(b' '));
        quote(arg, &mut line);
    }
    line.push(0);

    let mut environment = Vec::new();
    let mut entries: Vec<_> = command
        .get_envs()
        .filter_map(|(key, value)| {
            value.map(|value| (key.to_string_lossy().to_ascii_uppercase(), value))
        })
        .collect();
    entries.sort_unstable_by(|a, b| a.0.cmp(&b.0));
    for (key, value) in entries {
        environment.extend(OsStr::new(&key).encode_wide());
        environment.push(u16::from(b'='));
        environment.extend(wide(value));
    }
    if environment.is_empty() {
        environment.push(0);
    }
    environment.push(0);
    if line[..line.len() - 1].contains(&0)
        || invalid_path(command.get_program(), &program)
        || invalid_path(directory.path().as_os_str(), &cwd)
    {
        return Err(io::Error::from(io::ErrorKind::InvalidInput));
    }

    let startup = STARTUPINFOW {
        cb: size_of::<STARTUPINFOW>() as u32,
        ..Default::default()
    };
    let mut process = PROCESS_INFORMATION::default();
    // Without STARTF_USESTDHANDLES, Windows gives the child the new console's
    // input and output handles instead of any redirected Agent Desk handles.
    let created = unsafe {
        CreateProcessW(
            program.as_ptr(),
            line.as_mut_ptr(),
            null(),
            null(),
            0,
            CREATE_NEW_CONSOLE | CREATE_UNICODE_ENVIRONMENT,
            environment.as_ptr().cast(),
            cwd.as_ptr(),
            &startup,
            &mut process,
        )
    };
    if created == 0 {
        return Err(io::Error::last_os_error());
    }
    let child = unsafe { OwnedHandle::from_raw_handle(process.hProcess) };
    drop(unsafe { OwnedHandle::from_raw_handle(process.hThread) });
    std::thread::spawn(move || {
        let _directory = directory;
        unsafe { WaitForSingleObject(child.as_raw_handle(), INFINITE) };
    });
    Ok(())
}

fn wide(text: &OsStr) -> Vec<u16> {
    text.encode_wide().chain([0]).collect()
}

fn invalid_path(path: &OsStr, terminated: &[u16]) -> bool {
    !Path::new(path).is_absolute() || terminated[..terminated.len() - 1].contains(&0)
}

// Match the Windows C runtime's argument parsing rules for quoted strings.
fn quote(arg: &OsStr, output: &mut Vec<u16>) {
    const QUOTE: u16 = b'"' as u16;
    const SLASH: u16 = b'\\' as u16;
    output.push(QUOTE);
    let mut slashes = 0;
    for ch in arg.encode_wide() {
        if ch == SLASH {
            slashes += 1;
            continue;
        }
        let count = if ch == QUOTE {
            slashes * 2 + 1
        } else {
            slashes
        };
        output.extend(std::iter::repeat_n(SLASH, count));
        slashes = 0;
        output.push(ch);
    }
    output.extend(std::iter::repeat_n(SLASH, slashes * 2));
    output.push(QUOTE);
}
