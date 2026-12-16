//! Disposable stdio server. No network, provider, or tool execution.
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
