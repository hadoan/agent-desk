use super::*;
#[cfg(windows)]
pub(crate) fn credential(target: &str, team: bool) -> Answer<zeroize::Zeroizing<String>> {
    use windows_sys::Win32::Security::Credentials::{CRED_TYPE_GENERIC, CredFree, CredReadW};
    use zeroize::Zeroizing;
    let target = format!("{target}\0").encode_utf16().collect::<Vec<_>>();
    let mut entry = std::ptr::null_mut();
    // SAFETY: target is terminated and the result belongs to CredFree. Read
    // only an internal team UUID or a bounded UTF-16 MCP bearer credential.
    unsafe {
        if CredReadW(target.as_ptr(), CRED_TYPE_GENERIC, 0, &mut entry) == 0 {
            return Err("device credential unavailable".into());
        }
        let size = (*entry).CredentialBlobSize as usize;
        let result = if ((team && size == 72)
            || (!team && (2..=4096).contains(&size) && size.is_multiple_of(2)))
            && !(*entry).CredentialBlob.is_null()
        {
            let raw = std::slice::from_raw_parts((*entry).CredentialBlob, size);
            let mut wide = Zeroizing::new(vec![0u16; size / 2]);
            for (i, pair) in raw.chunks_exact(2).enumerate() {
                wide[i] = u16::from_le_bytes([pair[0], pair[1]])
            }
            String::from_utf16(&wide).ok().map(Zeroizing::new)
        } else {
            None
        };
        CredFree(entry.cast());
        result.ok_or("device credential unavailable".into())
    }
}
#[cfg(not(windows))]
pub(crate) fn credential(_: &str, _: bool) -> Answer<zeroize::Zeroizing<String>> {
    Err("Windows Credential Manager required".into())
}
impl Desk {
    pub(crate) async fn team_call(
        &self,
        workspace: &str,
        mut args: Args,
    ) -> Result<Value, contracts::Fault> {
        if !slug(workspace) {
            return Err(Fault::new(FaultCode::InvalidWorkspace));
        }
        let device = args.remove("device").ok_or("device required")?;
        let id = uuid::Uuid::parse_str(&device).map_err(|_| "invalid device ID")?;
        if id.get_version_num() != 4 || id.to_string() != device {
            return Err("invalid device ID".into());
        }
        let path = self.root.join(format!("team-{workspace}-{device}.pem"));
        let m = tokio::fs::symlink_metadata(&path)
            .await
            .map_err(|_| "missing team certificate")?;
        #[cfg(windows)]
        {
            use std::os::windows::fs::MetadataExt;
            if m.file_attributes() & 0x400 != 0 {
                return Err(Fault::new(FaultCode::InvalidCertificate));
            }
        }
        if !m.is_file() || m.len() == 0 || m.len() > 16384 {
            return Err("invalid team certificate".into());
        }
        let cert = tokio::fs::read(path)
            .await
            .map_err(|_| "missing team certificate")?;
        let secret = credential(&format!("AgentDesk/team/{workspace}/{device}"), true)?;
        team_client::call_checked(&device, &secret, &args, &cert).await
    }
}
