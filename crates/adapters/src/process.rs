//! Internal process boundary for trusted, fixed programs only. A job object
//! controls lifetime, not filesystem or network access.
use command_group::CommandGroup;
use std::{
    io::Read,
    process::{ChildStderr, ChildStdin, ChildStdout, Command, Stdio},
    sync::{
        atomic::{AtomicBool, Ordering},
        mpsc,
    },
    thread,
    time::{Duration, Instant},
};

pub(crate) fn exchange<T: Send + 'static>(
    command: &mut Command,
    cancel: &AtomicBool,
    protocol: impl FnOnce(ChildStdin, ChildStdout) -> Result<T, String> + Send + 'static,
) -> Result<T, String> {
    exchange_for(
        command,
        cancel,
        Duration::from_secs(15),
        false,
        move |stdin, stdout, _| protocol(stdin, stdout),
    )
    .map(|(value, _)| value)
}

pub(crate) fn exchange_for<T: Send + 'static>(
    command: &mut Command,
    cancel: &AtomicBool,
    timeout: Duration,
    status_stderr: bool,
    protocol: impl FnOnce(ChildStdin, ChildStdout, Option<ChildStderr>) -> Result<T, String>
    + Send
    + 'static,
) -> Result<(T, bool), String> {
    if cancel.load(Ordering::Acquire) {
        return Err("cancelled".into());
    }
    command
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(if status_stderr {
            Stdio::piped()
        } else {
            Stdio::null()
        });
    let mut group = command.group();
    #[cfg(windows)]
    group.kill_on_drop(true).creation_flags(0x08000000);
    let mut process = group.spawn().map_err(|_| "process_unavailable")?;
    let stdin = process.inner().stdin.take().ok_or("stdin")?;
    let stdout = process.inner().stdout.take().ok_or("stdout")?;
    let stderr = process.inner().stderr.take();
    let (tx, rx) = mpsc::sync_channel(1);
    let start = Instant::now();
    thread::spawn(move || {
        let _ = tx.send(protocol(stdin, stdout, stderr));
    });
    let mut output = None;
    let result = loop {
        if cancel.load(Ordering::Acquire) {
            break Err("cancelled".into());
        }
        if start.elapsed() > timeout {
            break Err("timeout".into());
        }
        if output.is_none() {
            match rx.recv_timeout(Duration::from_millis(10)) {
                Ok(Ok(value)) => output = Some(value),
                Ok(Err(e)) => break Err(e),
                Err(mpsc::RecvTimeoutError::Disconnected) => break Err("protocol".into()),
                Err(mpsc::RecvTimeoutError::Timeout) => continue,
            }
        }
        match process.try_wait() {
            Ok(Some(exit)) if exit.success() || status_stderr && exit.code() == Some(1) => {
                return Ok((output.ok_or("protocol")?, exit.success()));
            }
            Ok(None) => thread::sleep(Duration::from_millis(10)),
            _ => break Err("process_failed".into()),
        }
    };
    let _ = process.kill();
    let _ = process.wait();
    result
}

pub(crate) fn read_limited(input: impl Read) -> Result<String, String> {
    let mut out = String::new();
    input
        .take(262145)
        .read_to_string(&mut out)
        .map_err(|_| "invalid_output")?;
    if out.len() > 262144 {
        return Err("output_limit".into());
    }
    Ok(out)
}
