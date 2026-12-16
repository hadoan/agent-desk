//! Detached publisher proof for a validated skill package. A successful
//! check does not import content, authorize tools or review a revision.
use super::{Package, decode, encode, from_archive};
use ring::signature::{ED25519, UnparsedPublicKey};
use serde::Deserialize;
use sha2::{Digest, Sha256};
use std::path::Path;

const MAX_MANIFEST: usize = 2048;
const DOMAIN: &[u8] = b"agentdesk-publisher-v1\0";

#[derive(Debug)]
pub struct Verified {
    pub publisher: String,
    pub version: String,
    pub name: String,
    pub digest: String,
    pub key_fingerprint: String,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Manifest {
    schema: u8,
    publisher: String,
    version: String,
    name: String,
    digest: String,
    signature: String,
}

fn hex<const N: usize>(value: &str) -> Option<[u8; N]> {
    if value.len() != 2 * N {
        return None;
    }
    decode(value, N).ok()?.try_into().ok()
}

// ring checks the point and the signature equation. Also reject noncanonical
// y coordinates and the eight small-order public keys, including the identity.
// Each order-eight y satisfies d*y^4 + 2*y^2 - 1 = 0 on Edwards25519.
fn valid_pin(key: &[u8; 32]) -> bool {
    let mut y = *key;
    y[31] &= 0x7f;
    let mut minus_one = [0xff; 32];
    minus_one[31] = 0x7f;
    minus_one[0] = 0xec; // p - 1, little endian
    if y.iter().rev().ge(minus_one.iter().rev()) || (y[0] <= 1 && y[1..].iter().all(|&b| b == 0)) {
        return false;
    }
    !matches!(
        encode(&y).as_str(),
        "26e8958fc2b227b045c3f489f2ef98f0d5dfac05d3c63339b13802886d53fc05"
            | "c7176a703d4dd84fba3c0b760d10670f2a2053fa2c39ccc64ec7fd7792ac037a"
    )
}

fn valid_publisher(s: &str) -> bool {
    (1..=64).contains(&s.len())
        && !s.starts_with('-')
        && !s.ends_with('-')
        && !s.contains("--")
        && s.bytes()
            .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'-')
}

fn valid_version(s: &str) -> bool {
    s.len() <= 32
        && s.split('.').count() == 3
        && s.split('.')
            .all(|part| part.parse::<u32>().is_ok_and(|n| n.to_string() == part))
}

fn message(digest: &[u8; 32], manifest: &Manifest) -> Vec<u8> {
    let mut out = DOMAIN.to_vec();
    out.extend_from_slice(digest);
    for value in [&manifest.name, &manifest.version, &manifest.publisher] {
        out.extend_from_slice(&(value.len() as u64).to_le_bytes());
        out.extend_from_slice(value.as_bytes());
    }
    out
}

/// The caller must obtain the raw public key independently of the untrusted
/// archive and manifest. Before later use, match the selected package digest
/// against the receipt again. This function never stores a trust decision.
pub fn verify(archive: &Path, manifest: &str, public_key: &str) -> Result<Verified, String> {
    let claim = verify_manifest(manifest, public_key)?;
    match_package(claim, &from_archive(archive)?)
}

/// Verify the exact in-memory package selected for import. Never reopen the
/// archive between verifying its signed digest and accepting its bytes.
pub fn verify_package(
    package: &Package,
    manifest: &str,
    public_key: &str,
) -> Result<Verified, String> {
    let claim = verify_manifest(manifest, public_key)?;
    package.validate()?;
    match_package(claim, package)
}

fn match_package(claim: Verified, package: &Package) -> Result<Verified, String> {
    if package.name != claim.name || package.digest != claim.digest {
        return Err("signed release does not match the selected package".into());
    }
    Ok(claim)
}

fn verify_manifest(manifest: &str, public_key: &str) -> Result<Verified, String> {
    if manifest.len() > MAX_MANIFEST || !manifest.trim_start().starts_with('{') {
        return Err("expected a publisher JSON object of at most 2048 bytes".into());
    }
    let m: Manifest = serde_json::from_str(manifest).map_err(|_| "invalid publisher manifest")?;
    if m.schema != 1
        || !valid_publisher(&m.publisher)
        || !valid_version(&m.version)
        || !(1..=64).contains(&m.name.chars().count())
    {
        return Err("unsupported publisher schema or invalid release identity".into());
    }
    let key = hex::<32>(public_key)
        .filter(valid_pin)
        .ok_or("invalid pinned Ed25519 public key")?;
    let digest = hex::<32>(&m.digest).ok_or("invalid package digest")?;
    let signature = hex::<64>(&m.signature).ok_or("invalid Ed25519 signature encoding")?;
    UnparsedPublicKey::new(&ED25519, key)
        .verify(&message(&digest, &m), &signature)
        .map_err(|_| "publisher signature does not match the pinned key and release")?;

    Ok(Verified {
        publisher: m.publisher,
        version: m.version,
        name: m.name,
        digest: m.digest,
        key_fingerprint: encode(&Sha256::digest(key)),
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::skills::{Package, author};
    use ring::{
        rand::SystemRandom,
        signature::{Ed25519KeyPair, KeyPair},
    };
    use serde_json::json;
    use std::fs;

    const TEXT: &str = "---\nname: proof\ndescription: Check evidence.\n---\nRead the notes.\n";

    fn ephemeral() -> Ed25519KeyPair {
        let der = Ed25519KeyPair::generate_pkcs8(&SystemRandom::new()).unwrap();
        Ed25519KeyPair::from_pkcs8(der.as_ref()).unwrap()
    }

    fn signed(key: &Ed25519KeyPair, package: &Package) -> String {
        // Construct the signed bytes independently of the verification path.
        let mut bytes = b"agentdesk-publisher-v1\0".to_vec();
        bytes.extend(decode(&package.digest, 32).unwrap());
        for value in [package.name.as_str(), "1.2.3", "demo-press"] {
            bytes.extend_from_slice(&(value.len() as u64).to_le_bytes());
            bytes.extend_from_slice(value.as_bytes());
        }
        json!({
            "schema":1,"publisher":"demo-press","version":"1.2.3",
            "name":package.name,"digest":package.digest,"signature":encode(key.sign(&bytes).as_ref())
        }).to_string()
    }

    #[test]
    fn published_fixture() {
        let base = tempfile::tempdir().unwrap();
        let package = author(TEXT).unwrap();
        let archive = package.archive(base.path()).unwrap();
        // Public verification vector in docs/publishers.md. The temporary
        // signing key was discarded when the vector was generated.
        let public = "e3c5ed598a0078da8de942d188adee1e1b09d7a9ce15a4932d87541828197183";
        let manifest = r#"{"digest":"175c14589afb8f0bac5a5e3c54e8179dcd5abc59b4fa632a31a9c7b66d98ce6f","name":"proof","publisher":"demo-press","schema":1,"signature":"d1035fdf84ac970df63c6cc4d1388c12576adabe2e609ab1af8b2bae806db1e3547d76252eeb19f54c294862c61bc1ddab4bdb4404814512127fe021fe4c1e04","version":"1.2.3"}"#;
        let receipt = verify(&archive, manifest, public).unwrap();
        assert_eq!(
            receipt.key_fingerprint,
            "23d6e04f25ecc68e2ac5ea114957f44552fdf0bf93dd7e618187490c65ae6c33"
        );
        assert_eq!(receipt.digest, package.digest);
        assert_eq!(receipt.publisher, "demo-press");
        assert_eq!(receipt.version, "1.2.3");
        assert_eq!(receipt.name, "proof");
        let changed_signature = manifest.replace("d1035fdf", "c1035fdf");
        assert!(verify(&archive, &changed_signature, public).is_err());
    }

    #[test]
    fn binds_pin_release_identity_and_all_archive_contents() {
        let base = tempfile::tempdir().unwrap();
        let package = author(TEXT).unwrap();
        let archive = package.archive(base.path()).unwrap();
        let key = ephemeral();
        let public = encode(key.public_key().as_ref());
        let manifest = signed(&key, &package);
        verify(&archive, &manifest, &public).unwrap();
        let other = encode(ephemeral().public_key().as_ref());
        assert!(verify(&archive, &manifest, &other).is_err());
        let reordered = serde_json::to_string_pretty(
            &serde_json::from_str::<serde_json::Value>(&manifest).unwrap(),
        )
        .unwrap();
        verify(&archive, &reordered, &public).unwrap();
        for changed in [
            manifest.replace("demo-press", "other-press"),
            manifest.replace("1.2.3", "1.2.4"),
            manifest.replace("proof", "other"),
            manifest.replace(&package.digest, &"0".repeat(64)),
        ] {
            assert!(verify(&archive, &changed, &public).is_err());
        }

        let mut files = package.files.clone();
        files.insert("references/example.txt".into(), b"one".to_vec());
        let with_asset = super::super::package("proof", files.clone()).unwrap();
        let first = with_asset.archive(base.path()).unwrap();
        let signed_asset = signed(&key, &with_asset);
        verify(&first, &signed_asset, &public).unwrap();
        files.insert("references/example.txt".into(), b"two".to_vec());
        let changed = super::super::package("proof", files).unwrap();
        let second = changed.archive(base.path()).unwrap();
        assert!(verify(&second, &signed_asset, &public).is_err());
        assert!(verify(&first, &manifest, &public).is_err());
        let tampered = fs::read_to_string(&first)
            .unwrap()
            .replace("6f6e65", "74776f");
        fs::write(&first, tampered).unwrap();
        assert!(verify(&first, &signed_asset, &public).is_err());
    }

    #[test]
    fn rejects_invalid_schema_ambiguous_json_and_bad_keys() {
        let base = tempfile::tempdir().unwrap();
        let package = author(TEXT).unwrap();
        let archive = package.archive(base.path()).unwrap();
        let key = ephemeral();
        let public = encode(key.public_key().as_ref());
        let manifest = signed(&key, &package);
        for bad in [
            manifest.replace(r#""schema":1"#, r#""schema":2"#),
            manifest.replace(r#""schema":1"#, r#""schema":1,"schema":1"#),
            manifest.replace('{', r#"{"key":"injected","#),
            manifest.replace("1.2.3", "01.2.3"),
            manifest.replace("demo-press", "demo--press"),
            manifest.replace(&package.digest, &package.digest.to_ascii_uppercase()),
            manifest.replace(r#""signature":""#, r#""signature":"0"#),
            format!("{manifest} {{}}"),
            format!("{manifest}{}", " ".repeat(MAX_MANIFEST)),
            json!([
                1,
                "demo-press",
                "1.2.3",
                "proof",
                package.digest,
                encode(key.sign(&[]).as_ref())
            ])
            .to_string(),
        ] {
            assert!(verify(&archive, &bad, &public).is_err());
        }
        for bad in [
            String::new(),
            "0".repeat(63),
            "A".repeat(64),
            "f".repeat(64),
            "g".repeat(64),
        ] {
            assert!(verify(&archive, &manifest, &bad).is_err());
        }
        for version in ["", "1.0", "1.0.0.1", "1.2.3-rc", "0.+1.2", "1.2.4294967296"] {
            assert!(!valid_version(version));
        }
        assert!(valid_version("0.0.4294967295"));
        assert!(!valid_publisher(&"a".repeat(65)));
        assert!(!valid_publisher("non-ascii-é"));
    }

    #[test]
    fn rejects_weak_key_encodings_with_either_sign_bit() {
        for encoded in [
            "00".repeat(32),
            format!("01{}", "00".repeat(31)),
            format!("ec{}7f", "ff".repeat(30)),
            format!("ed{}7f", "ff".repeat(30)),
            "26e8958fc2b227b045c3f489f2ef98f0d5dfac05d3c63339b13802886d53fc05".into(),
            "c7176a703d4dd84fba3c0b760d10670f2a2053fa2c39ccc64ec7fd7792ac037a".into(),
        ] {
            let mut raw = hex::<32>(&encoded).unwrap();
            assert!(!valid_pin(&raw));
            raw[31] |= 0x80;
            assert!(!valid_pin(&raw));
        }
    }
}
