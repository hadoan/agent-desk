//! Optional loopback-only team service. Actor and workspace are derived from
//! a server-side enrollment and never accepted from the request body.
mod auth;
mod service;
mod tls;

use auth::{Enrollment, enroll};
use engine::Desk;
use std::{io::Read, path::PathBuf};
use tokio::net::TcpListener;

fn main() -> Result<(), String> {
    let args = std::env::args().skip(1).collect::<Vec<_>>();
    match args.as_slice() {
        [cmd, workspace, actor] if cmd == "enroll" => {
            let mut secret = String::new();
            std::io::stdin()
                .take(128)
                .read_to_string(&mut secret)
                .map_err(|_| "invalid credential input")?;
            let row = enroll(workspace, actor, secret.trim())?;
            println!(
                "{}",
                serde_json::to_string(&row).map_err(|_| "encoding failed")?
            );
            Ok(())
        }
        [cmd] if cmd == "init-tls" => tls::init(&PathBuf::from(
            std::env::var_os("AGENTDESK_DATA_DIR").ok_or("select server data directory")?,
        )),
        [cmd] if cmd == "serve" || cmd == "serve-tls" => tokio::runtime::Runtime::new()
            .map_err(|_| "runtime unavailable")?
            .block_on(serve(cmd == "serve-tls")),
        [cmd] if cmd == "--help" => {
            println!(
                "agentdesk-team-server enroll <workspace> <actor>   # UUID v4 secret via stdin\nagentdesk-team-server init-tls   # create certificate and private key once\nagentdesk-team-server serve-tls   # pinned desktop loopback\nagentdesk-team-server serve   # HTTP loopback test clients only"
            );
            Ok(())
        }
        _ => Err("See --help for enroll and serve".into()),
    }
}

async fn serve(secure: bool) -> Result<(), String> {
    let root = PathBuf::from(
        std::env::var_os("AGENTDESK_DATA_DIR").ok_or("set an isolated team data directory")?,
    );
    if !root.is_absolute() {
        return Err("select an absolute data root".into());
    }
    let lock = std::fs::OpenOptions::new()
        .write(true)
        .create(true)
        .truncate(false)
        .open(root.join("server.lock.local"))
        .map_err(|_| "team directory unavailable")?;
    lock.try_lock().map_err(|_| "server already active")?;
    let config =
        std::fs::read_to_string(root.join("team.local")).map_err(|_| "missing team.local")?;
    let rows: Vec<Enrollment> = config
        .lines()
        .filter(|s| !s.trim().is_empty())
        .map(|s| serde_json::from_str(s).map_err(|_| "invalid team.local"))
        .collect::<Result<_, _>>()?;
    let desk = Desk::open().await?;
    let app = service::router(desk.clone(), rows)?;
    let listener = TcpListener::bind("127.0.0.1:39147")
        .await
        .map_err(|_| "cannot bind loopback port")?;
    eprintln!("Team service on 127.0.0.1:39147. Ctrl+C to stop.");
    let worker = tokio::spawn(async move {
        loop {
            desk.tick_all().await;
            tokio::time::sleep(std::time::Duration::from_secs(2)).await;
        }
    });
    if secure {
        return axum::serve(tls::Listener::new(listener, &root)?, app)
            .with_graceful_shutdown(async move {
                let _ = tokio::signal::ctrl_c().await;
                worker.abort()
            })
            .await
            .map_err(|_| "TLS service stopped".into());
    }
    axum::serve(listener, app)
        .with_graceful_shutdown(async move {
            let _ = tokio::signal::ctrl_c().await;
            worker.abort();
        })
        .await
        .map_err(|_| "team service stopped".into())
}

#[cfg(test)]
mod tests;
