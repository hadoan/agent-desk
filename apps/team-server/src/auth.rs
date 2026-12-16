use argon2::{Argon2, PasswordHash, PasswordHasher, PasswordVerifier, password_hash::SaltString};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use uuid::Uuid;

#[derive(Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Enrollment {
    pub device: String,
    pub actor: String,
    pub workspace: String,
    hash: String,
}

impl Enrollment {
    fn valid(&self) -> bool {
        self.actor != "owner"
            && engine::slug(&self.actor)
            && engine::slug(&self.workspace)
            && v4(&self.device)
            && PasswordHash::new(&self.hash).is_ok_and(|hash| {
                hash.algorithm.as_str() == "argon2id"
                    && hash.params.get_decimal("m") == Some(19456)
                    && hash.params.get_decimal("t") == Some(2)
                    && hash.params.get_decimal("p") == Some(1)
            })
    }

    pub fn verify(&self, secret: &str) -> bool {
        v4(secret)
            && PasswordHash::new(&self.hash).is_ok_and(|hash| {
                Argon2::default()
                    .verify_password(secret.as_bytes(), &hash)
                    .is_ok()
            })
    }
}

fn v4(value: &str) -> bool {
    Uuid::parse_str(value).is_ok_and(|id| id.get_version_num() == 4 && id.to_string() == value)
}

pub fn enroll(workspace: &str, actor: &str, secret: &str) -> Result<Enrollment, String> {
    if !v4(secret) {
        return Err("supply a unique randomly generated lowercase UUID v4 via stdin".into());
    }
    let salt =
        SaltString::encode_b64(Uuid::new_v4().as_bytes()).map_err(|_| "salt generation failed")?;
    let hash = Argon2::default()
        .hash_password(secret.as_bytes(), &salt)
        .map_err(|_| "cannot hash credential")?
        .to_string();
    let entry = Enrollment {
        device: Uuid::new_v4().to_string(),
        actor: actor.into(),
        workspace: workspace.into(),
        hash,
    };
    if !entry.valid() {
        return Err("invalid or privileged enrollment".into());
    }
    Ok(entry)
}

pub fn registry(rows: Vec<Enrollment>) -> Result<BTreeMap<String, Enrollment>, String> {
    let mut devices = BTreeMap::new();
    if rows.is_empty() || rows.len() > 256 {
        return Err("expected 1 to 256 devices".into());
    }
    for row in rows {
        if !row.valid() || devices.insert(row.device.clone(), row).is_some() {
            return Err("invalid or repeated enrollment".into());
        }
    }
    Ok(devices)
}
