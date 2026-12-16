//! Owner-managed local publisher keys. Verification is read-only. Only a
//! separate confirmed command can pin a key or revoke its fingerprint.
use super::*;
use adapters::skills::{
    Package,
    publisher::{self, Verified},
};
use contracts::responses::{PublisherKeys, PublisherProof};

const INVALID: &str = "invalid publisher proof";

pub(crate) fn unmanaged(keys: &PublisherKeys) -> bool {
    keys.revision == 0 && keys.trusted.is_empty() && keys.revoked.is_empty()
}

// A fingerprint cannot be reused under a different publisher. Likewise an
// existing publisher cannot switch keys until the old key has been revoked.
fn allow(keys: &PublisherKeys, proof: &Verified, import: bool) -> Answer<()> {
    let signer = &proof.key_fingerprint;
    let pin = keys.trusted.get(&proof.publisher);
    if keys.revoked.contains(signer)
        || pin.is_some_and(|key| key != signer)
        || keys
            .trusted
            .iter()
            .any(|(name, key)| key == signer && name != &proof.publisher)
        || (import && !unmanaged(keys) && pin.is_none())
    {
        return Err("permission denied".into());
    }
    Ok(())
}

pub(crate) fn check_import(keys: &PublisherKeys, args: &Args, package: &Package) -> Answer<()> {
    let archive = !get(args, "archive").is_empty();
    if !args.contains_key("manifest") && !args.contains_key("public_key") {
        // Preserve the unsigned archive workflow only before the workspace
        // opts into managing publisher keys. Other sources claim no proof.
        if archive && !unmanaged(keys) {
            return Err("permission denied".into());
        }
        return Ok(());
    }
    if !archive || args.get("expected_digest") != Some(&package.digest) {
        return Err(INVALID.into());
    }
    let proof = publisher::verify_package(package, get(args, "manifest"), get(args, "public_key"))
        .map_err(|_| INVALID)?;
    // The existing skill writer compares the workspace version at commit,
    // so an intervening revocation also invalidates a verified import.
    allow(keys, &proof, true)
}

async fn verify(args: Args) -> Answer<Verified> {
    let path = required(&args, "archive")?;
    if path.len() > 32768
        || get(&args, "manifest").len() > 2048
        || get(&args, "public_key").len() != 64
    {
        return Err(INVALID.into());
    }
    tokio::task::spawn_blocking(move || {
        publisher::verify(
            std::path::Path::new(get(&args, "archive")),
            get(&args, "manifest"),
            get(&args, "public_key"),
        )
    })
    .await
    .map_err(err)?
    .map_err(|_| INVALID.into())
}

impl Desk {
    pub(crate) async fn publisher_action(&self, w: &str, action: Action, args: Args) -> Answer {
        let (mut keys, version) = self.publisher_policy(w).await?;
        match action {
            Action::PublisherKeys => return Ok(json!(keys)),
            Action::VerifyPublisher => {
                let proof = verify(args).await?;
                allow(&keys, &proof, false)?;
                if self.snapshot_version(w).await? != version {
                    return Err("stale version".into());
                }
                return Ok(json!(PublisherProof {
                    publisher: proof.publisher,
                    version: proof.version,
                    name: proof.name,
                    digest: proof.digest,
                    key_fingerprint: proof.key_fingerprint,
                }));
            }
            Action::TrustPublisher | Action::RevokePublisher => {}
            _ => return Err("unknown action".into()),
        }
        if required(&args, "confirm")? != w {
            return Err("confirm workspace slug".into());
        }
        if required(&args, "revision")? != keys.revision.to_string() {
            return Err("stale version".into());
        }
        let fingerprint = required(&args, "fingerprint")?.to_owned();
        if fingerprint.len() != 64
            || !fingerprint
                .bytes()
                .all(|b| b.is_ascii_digit() || matches!(b, b'a'..=b'f'))
        {
            return Err(INVALID.into());
        }
        if keys.revoked.contains(&fingerprint) {
            return Err("permission denied".into());
        }
        if action == Action::TrustPublisher {
            let name = required(&args, "publisher")?.to_owned();
            let proof = verify(args).await?;
            if proof.key_fingerprint != fingerprint || proof.publisher != name {
                return Err(INVALID.into());
            }
            allow(&keys, &proof, false)?;
            if keys.trusted.insert(name, fingerprint).is_some() {
                return Err("already exists".into());
            }
        } else {
            // The owner can revoke a compromised key even before importing
            // an archive, or after losing the original signed package.
            keys.trusted.retain(|_, key| *key != fingerprint);
            keys.revoked.push(fingerprint);
        }
        keys.revision = keys.revision.checked_add(1).ok_or("stale version")?;
        self.save_publisher_policy(w, version, &keys, action)
            .await?;
        Ok(json!({"ok":true}))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn aliases_replacements_and_unknown_signers_cannot_authorize_imports() {
        let proof = |name: &str, key: &str| Verified {
            publisher: name.to_owned(),
            version: "1.2.3".into(),
            name: "example".into(),
            digest: "a".repeat(64),
            key_fingerprint: key.to_owned(),
        };
        let mut keys = PublisherKeys::default();
        let first = "b".repeat(64);
        let other = "c".repeat(64);
        keys.trusted.insert("press".into(), first.clone());
        assert!(allow(&keys, &proof("press", &first), true).is_ok());
        for importing in [false, true] {
            assert!(allow(&keys, &proof("alias", &first), importing).is_err());
            assert!(allow(&keys, &proof("press", &other), importing).is_err());
        }
        // A new publisher can be inspected before the owner opts to pin it.
        assert!(allow(&keys, &proof("other", &other), false).is_ok());
        assert!(allow(&keys, &proof("other", &other), true).is_err());
        keys.trusted.clear();
        keys.revoked.push(first.clone());
        assert!(allow(&keys, &proof("renamed", &first), false).is_err());
        assert!(allow(&keys, &proof("renamed", &first), true).is_err());
    }

    #[tokio::test]
    async fn concurrent_revocation_fences_a_pending_normalized_import() -> Answer<()> {
        let root = tempfile::tempdir().unwrap();
        let desk = Desk::at(root.path().to_owned(), || 100).await?;
        let mut state = Company::create("lab", &Args::from([("template".into(), "blank".into())]))?;
        state.data.tasks = (0..128)
            .map(|i| Task {
                id: format!("t{i}"),
                ..Default::default()
            })
            .collect();
        desk.save("lab", 0, &mut state, "init", "owner", 100)
            .await?;
        let (mut original, version) = desk.load("lab").await?.unwrap();
        let before = original.data.skills.len();
        let pkg = adapters::skills::author(
            "---\nname: proof\ndescription: Check evidence.\n---\nRead.\n",
        )?;
        let args = Args::from([
            ("archive".into(), "file.adskill".into()),
            ("id".into(), "sample".into()),
        ]);
        check_import(&original.publisher_keys, &args, &pkg)?;
        original.import_package(&args, pkg)?;
        let second = Desk::at(root.path().to_owned(), || 101).await?;
        let decision = Args::from([
            ("fingerprint".into(), "a".repeat(64)),
            ("confirm".into(), "lab".into()),
            ("revision".into(), "0".into()),
        ]);
        second
            .publisher_action("lab", Action::RevokePublisher, decision)
            .await?;
        assert!(
            desk.save("lab", version, &mut original, "skill", "owner", 102)
                .await
                .is_err()
        );
        let (mut state, v) = desk.load("lab").await?.unwrap();
        assert_eq!(state.data.skills.len(), before);
        assert_eq!(state.data.tasks.len(), 128);
        assert_eq!(state.publisher_keys.revoked, vec!["a".repeat(64)]);
        desk.save("lab", v, &mut state, "update", "owner", 103)
            .await?;
        assert_eq!(
            second.publisher_policy("lab").await?.0.revoked,
            state.publisher_keys.revoked
        );
        Ok(())
    }
}
