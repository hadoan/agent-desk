//! Disposable fixture. The isolation probe targets only its parent loopback listener.
use std::{
    fs,
    io::{self, BufRead},
    process::Command,
    thread,
    time::Duration,
};
fn main() {
    match std::env::args().nth(1).as_deref() {
        Some("parent") => {
            let mut child = Command::new(std::env::current_exe().unwrap())
                .arg("child")
                .spawn()
                .unwrap();
            child.wait().unwrap();
            return;
        }
        Some("child") => {
            fs::write("ready", b"").unwrap();
            thread::sleep(Duration::from_millis(1000));
            fs::write("late", b"").unwrap();
            return;
        }
        _ => (),
    }
    for line in io::stdin().lock().lines() {
        let line = line.unwrap();
        #[cfg(windows)]
        if line == "isolation-probe" {
            let path = env!("AD_FIXTURE_PRIVATE");
            let port = env!("AD_FIXTURE_PORT").parse::<u16>().unwrap();
            let read = fs::read(path).err();
            let write = fs::write("unexpected.txt", b"fixture").err();
            #[link(name = "ws2_32")]
            unsafe extern "system" {
                fn WSAStartup(version: u16, data: *mut u8) -> i32;
            }
            let mut data = [0usize; 128];
            let setup = unsafe { WSAStartup(0x0202, data.as_mut_ptr().cast()) };
            let socket = if setup != 0 {
                Some(std::io::Error::from_raw_os_error(setup))
            } else {
                std::net::TcpStream::connect_timeout(
                    &std::net::SocketAddr::from(([127, 0, 0, 1], port)),
                    Duration::from_secs(2),
                )
                .err()
            };
            let child = Command::new(std::env::current_exe().unwrap())
                .arg("nested")
                .spawn()
                .err();
            assert!(std::env::var_os("PATH").is_none());
            assert!(std::env::var_os("AGENTDESK_DATA_DIR").is_none());
            println!(
                "read={:?} write={:?} socket={:?} child={:?}",
                read.and_then(|e| e.raw_os_error()),
                write.and_then(|e| e.raw_os_error()),
                socket.and_then(|e| e.raw_os_error()),
                child.and_then(|e| e.raw_os_error())
            );
            break;
        }
        if line == "stall" {
            thread::sleep(Duration::from_secs(30));
            break;
        }
        if line == "overflow" {
            println!("{}", "a".repeat(262145));
            break;
        }
        if line.contains("\"version\":1") {
            println!(r#"{{"version":1,"draft":"fixture result"}}"#);
            break;
        } else if line.contains("\"initialize\"") {
            println!(
                r#"{{"jsonrpc":"2.0","id":1,"result":{{"protocolVersion":"2025-11-25","capabilities":{{"tools":{{}}}},"serverInfo":{{"name":"fixture","version":"1"}}}}}}"#
            )
        } else if line.contains("tools/list") {
            println!(
                r#"{{"jsonrpc":"2.0","id":2,"result":{{"tools":[{{"name":"echo","inputSchema":{{"type":"object","properties":{{"text":{{"type":"string"}}}},"required":["text"]}}}}]}}}}"#
            )
        } else if line.contains("tools/call") && line.contains("\"text\":\"hello\"") {
            println!(
                r#"{{"jsonrpc":"2.0","id":3,"result":{{"content":[{{"type":"text","text":"hello"}}]}}}}"#
            );
            break;
        }
    }
}
