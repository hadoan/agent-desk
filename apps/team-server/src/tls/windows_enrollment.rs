//! Opt-in Windows test only. The target and secret are generated in this
//! process. Never accept a credential target from the environment or CLI.
use super::{Listener, bind_test_port, init};
use crate::auth::{Enrollment, enroll};
use contracts::Request;
use engine::{Answer, Desk};
use serde_json::{Value, json};
use uuid::Uuid;
use windows_sys::Win32::{
    Foundation::{ERROR_NOT_FOUND, GetLastError},
    Security::Credentials::{
        CRED_PERSIST_SESSION, CRED_TYPE_GENERIC, CREDENTIALW, CredDeleteW, CredFree, CredReadW,
        CredWriteW,
    },
};
use zeroize::Zeroizing;

struct Fixture {
    device: String,
    target: Vec<u16>,
    blob: Zeroizing<Vec<u8>>,
    installed: bool,
}

impl Fixture {
    fn generate() -> Answer<(Self, Enrollment)> {
        let secret = Zeroizing::new(Uuid::new_v4().to_string());
        let row = enroll("lab", "dev-1", &secret)?;
        let device = row.device.clone();
        let target = format!("AgentDesk/team/private/{device}\0")
            .encode_utf16()
            .collect();
        let blob = Zeroizing::new(secret.encode_utf16().flat_map(u16::to_le_bytes).collect());
        Ok((
            Self {
                device,
                target,
                blob,
                installed: false,
            },
            row,
        ))
    }

    fn present(&self) -> Answer<bool> {
        let mut entry = std::ptr::null_mut();
        // SAFETY: target has a trailing NUL and lives throughout the call.
        // CredFree releases the single result returned by this exact lookup.
        unsafe {
            if CredReadW(self.target.as_ptr(), CRED_TYPE_GENERIC, 0, &mut entry) == 0 {
                return if GetLastError() == ERROR_NOT_FOUND {
                    Ok(false)
                } else {
                    Err("fixture lookup failed".into())
                };
            }
            if entry.is_null() {
                return Err("invalid fixture handle".into());
            }
            // Before creation, even an unexpected collision must be left
            // untouched. Only inspect the blob after our own successful write.
            let ours = !self.installed
                || ((*entry).Persist == CRED_PERSIST_SESSION
                    && (*entry).CredentialBlobSize as usize == self.blob.len()
                    && !(*entry).CredentialBlob.is_null()
                    && std::slice::from_raw_parts((*entry).CredentialBlob, self.blob.len())
                        == self.blob.as_slice());
            CredFree(entry.cast());
            if !ours {
                return Err("fixture replaced, refusing deletion".into());
            }
        }
        Ok(true)
    }

    fn install(&mut self) -> Answer<()> {
        if self.installed || self.present()? {
            return Err("generated credential already exists".into());
        }
        let mut username = "synthetic-dev-1\0".encode_utf16().collect::<Vec<_>>();
        let credential = CREDENTIALW {
            Type: CRED_TYPE_GENERIC,
            Persist: CRED_PERSIST_SESSION,
            TargetName: self.target.as_mut_ptr(),
            UserName: username.as_mut_ptr(),
            CredentialBlobSize: self.blob.len() as u32,
            CredentialBlob: self.blob.as_mut_ptr(),
            ..Default::default()
        };
        // SAFETY: both UTF-16 strings are NUL-terminated. The blob contains
        // only the generated UUID in UTF-16LE and lives through CredWriteW.
        if unsafe { CredWriteW(&credential, 0) } == 0 {
            return Err("session credential unavailable".into());
        }
        self.installed = true;
        if !self.present()? {
            return Err("session credential not readable".into());
        }
        Ok(())
    }

    fn remove(&mut self) -> Answer<()> {
        if !self.installed {
            return Ok(());
        }
        if self.present()? {
            // SAFETY: target is the same NUL-terminated random name checked
            // above, and removal is limited to this session's synthetic blob.
            if unsafe { CredDeleteW(self.target.as_ptr(), CRED_TYPE_GENERIC, 0) } == 0 {
                return Err("fixture removal failed".into());
            }
        }
        if self.present()? {
            return Err("session credential still exists".into());
        }
        self.installed = false;
        Ok(())
    }
}

impl Drop for Fixture {
    fn drop(&mut self) {
        if self.remove().is_err() {
            if std::thread::panicking() {
                eprintln!("Synthetic session credential cleanup could not be verified");
            } else {
                panic!("Synthetic session credential cleanup could not be verified");
            }
        }
    }
}

fn request(workspace: &str, action: &str, fields: Value) -> Request {
    Request {
        workspace: workspace.into(),
        action: action.into(),
        args: serde_json::from_value(fields).unwrap(),
    }
}

#[tokio::test]
#[ignore = "opt-in Windows session credential and isolated TLS server on 127.0.0.1:39147"]
async fn credential_manager_device() -> Answer<()> {
    // Reserve the fixed port before any OS credential operation. An existing
    // service must never receive test requests or be stopped by this test.
    let tcp = bind_test_port()
        .await
        .map_err(|_| "test port unavailable")?;
    let server = tempfile::tempdir().map_err(|_| "temporary server root unavailable")?;
    let client = tempfile::tempdir().map_err(|_| "temporary client root unavailable")?;
    init(server.path())?;
    let listener = Listener::new(tcp, server.path())?;
    let shared = Desk::at(server.path().to_owned(), || 1234).await?;
    let local = Desk::at(client.path().to_owned(), || 1234).await?;
    shared
        .call(request("lab", "init", json!({"template":"existing"})))
        .await?;
    shared
        .call(request(
            "lab",
            "grant",
            json!({"id":"dev-1","role":"worker"}),
        ))
        .await?;
    shared
        .call(request(
            "lab",
            "task",
            json!({"id":"fixture","title":"Synthetic team record"}),
        ))
        .await?;
    local
        .call(request("private", "init", json!({"template":"blank"})))
        .await?;
    let (mut fixture, row) = Fixture::generate()?;
    let device = fixture.device.clone();
    local
        .call(request("other", "init", json!({"template":"blank"})))
        .await?;
    let pinned = client.path().join(format!("team-private-{device}.pem"));
    let other_pin = client.path().join(format!("team-other-{device}.pem"));
    let legacy_pin = client.path().join(format!("team-{device}.pem"));
    std::fs::copy(server.path().join("team.pem"), legacy_pin).map_err(|_| "test certificate")?;
    std::fs::copy(server.path().join("team.pem"), pinned)
        .map_err(|_| "cannot pin test certificate")?;
    let router = crate::service::router(shared, vec![row])?;
    let handle = tokio::spawn(async move { axum::serve(listener, router).await });
    let call = |op: &str| {
        request(
            "private",
            "team-call",
            json!({"device":device,"operation":op}),
        )
    };
    let result: Answer<()> = async {
        fixture.install()?;
        let mut other = call("tasks");
        other.workspace = "other".into();
        let problem = local.submit(other.clone().try_into()?).await.unwrap_err();
        if problem.code != contracts::FaultCode::InvalidCertificate {
            return Err("global pin reused".into());
        }
        // Even a manually copied certificate is insufficient. The other
        // workspace must have its own explicit credential enrollment.
        std::fs::copy(server.path().join("team.pem"), other_pin).map_err(|_| "test certificate")?;
        let problem = local.submit(other.try_into()?).await.unwrap_err();
        if problem.code != contracts::FaultCode::InvalidCredential {
            return Err("credential crossed workspaces".into());
        }
        let tasks = local.call(call("tasks")).await?;
        if tasks.as_array().map(Vec::len) != Some(1) || tasks[0]["id"] != "fixture" {
            return Err("unexpected team response".into());
        }
        let denied = local.submit(call("reviews").try_into()?).await.unwrap_err();
        if denied.code != contracts::FaultCode::Denied {
            return Err("worker grant boundary failed".into());
        }
        Ok(())
    }
    .await;
    // Check deletion before propagating *any* request error. Drop is a
    // second line of defense for unwinding and discarded futures.
    let cleanup = fixture.remove();
    handle.abort();
    let _ = handle.await;
    cleanup?;
    if fixture.present()? {
        return Err("expected generated target to be absent".into());
    }
    result?;
    let missing = local.submit(call("tasks").try_into()?).await.unwrap_err();
    if missing.code != contracts::FaultCode::InvalidCredential {
        return Err("credential removal not observed by client".into());
    }
    Ok(())
}
