use super::*;
#[cfg(windows)]
fn credential(device: &str) -> Answer<zeroize::Zeroizing<String>> {
    use windows_sys::Win32::Security::Credentials::{CRED_TYPE_GENERIC, CredFree, CredReadW};
    use zeroize::Zeroizing;
    let target = format!("AgentDesk/team/{device}\0")
        .encode_utf16()
        .collect::<Vec<_>>();
    let mut entry = std::ptr::null_mut();
    // SAFETY: target is terminated and the result belongs to CredFree. Read
    // only a 36-character UTF-16 device secret, never a user-selected target.
    unsafe {
        if CredReadW(target.as_ptr(), CRED_TYPE_GENERIC, 0, &mut entry) == 0 {
            return Err("device credential unavailable".into());
        }
        let result = if (*entry).CredentialBlobSize == 72 && !(*entry).CredentialBlob.is_null() {
            let raw = std::slice::from_raw_parts((*entry).CredentialBlob, 72);
            let mut wide = Zeroizing::new([0u16; 36]);
            for (i, pair) in raw.chunks_exact(2).enumerate() {
                wide[i] = u16::from_le_bytes([pair[0], pair[1]])
            }
            String::from_utf16(&*wide).ok().map(Zeroizing::new)
        } else {
            None
        };
        CredFree(entry.cast());
        result.ok_or("device credential unavailable".into())
    }
}
#[cfg(not(windows))]
fn credential(_: &str) -> Answer<zeroize::Zeroizing<String>> {
    Err("Windows Credential Manager required".into())
}
impl Desk {
    pub(crate) async fn team_call(&self, mut args: Args) -> Answer {
        let device = args.remove("device").ok_or("device required")?;
        let id = uuid::Uuid::parse_str(&device).map_err(|_| "invalid device ID")?;
        if id.get_version_num() != 4 || id.to_string() != device {
            return Err("invalid device ID".into());
        }
        let path = self.root.join(format!("team-{device}.pem"));
        let m = tokio::fs::symlink_metadata(&path)
            .await
            .map_err(|_| "missing team certificate")?;
        if !m.is_file() || m.len() > 16384 {
            return Err("invalid team certificate".into());
        }
        let cert = tokio::fs::read(path)
            .await
            .map_err(|_| "cannot read team certificate")?;
        let secret = credential(&device)?;
        team_client::call(&device, &secret, &args, &cert).await
    }
}
