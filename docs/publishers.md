# Verify a skill publisher offline

Use `adapters::skills::publisher::verify(archive, manifest, public_key)` to check a detached release manifest against a local `.adskill` package and an independently trusted Ed25519 public key. The verifier reads the archive and returns the signed publisher, version, skill name and package digest, plus the SHA-256 fingerprint of the raw public key in lowercase hex. It makes no network requests and stores no trust decisions.

Obtain the key and its association with the intended publisher through a separate authenticated channel. Anyone can create a key and sign an arbitrary publisher name. Never paste a private key or access token. A matching signature authenticates the release under the supplied pin. Check the expected publisher and version yourself, including whether the release has been superseded or the key revoked. This offline protocol has no revocation service or rollback protection.

Keep the digest with the review. Compare it with the actual package digest again if the file is reopened for import. Review the instructions, assets, license and requested tools before enabling a skill. Verification grants no permission, approval or execution rights.

The verifier uses [ring’s Ed25519 verification interface](https://docs.rs/ring/0.17.14/ring/signature/static.ED25519.html). The signed message layout below is specific to Agent Desk.

## Workspace publisher keys

Each workspace has its own local list of trusted publishers and revoked fingerprints. Only the owner can inspect or change it. **The first trust or revocation permanently enables signed archive imports only.** Every subsequent `.adskill` import requires the expected digest, detached manifest and public key for a trusted publisher. Until then, ordinary unsigned archive imports remain available. Local Markdown, folders and Git sources have separate review paths and carry no publisher proof.

In the Skills editor, open **Check publisher signature offline** and select **Load publisher keys**. To trust a publisher, [verify the release](skills.md#verify-an-archive-before-import), compare the publisher name and key through an independent channel, then enter the exact lowercase SHA-256 fingerprint and workspace slug. Choose **Trust publisher**. Verification alone can inspect a previously unknown signer. Import checks the signature again against the actual package and enforces the current workspace policy.

To block a key, open **Revoke a publisher key**, enter its fingerprint and the workspace slug, then choose **Revoke key permanently**. You can revoke a key before receiving an archive. This removes its trust entry and blocks verification and import under any publisher name. Each publisher can use one key and each key can represent one publisher. To rotate keys, revoke the old fingerprint first, then verify and trust the replacement.

Both operations are audited. If another change intervenes, reload the list and review it again. Restoring a workspace backup preserves the destination's current policy. Existing skills, assignments, approvals and run evidence stay intact. Review affected skills and assignments separately. Keep clients updated together. The local policy cannot protect against older binaries, direct database replacement or a publisher signing an older release. There is no remote key directory or revocation feed.

### CLI

Use the variables from the [verification example](skills.md#verify-an-archive-before-import). The list shows a revision number, a map from publisher names to trusted fingerprints and an array of revoked fingerprints.

~~~powershell
$keys = & $cli --workspace sample action publisher-keys | ConvertFrom-Json
if ($LASTEXITCODE) {throw 'Could not load publisher keys'}
$keys
~~~

After checking the proof and list, confirm a new trust entry with the fingerprint and workspace slug.

~~~powershell
@{
    archive=$archive; manifest=$manifest; public_key=$key
    publisher=$proof.publisher; revision=[string]$keys.revision
    fingerprint=(Read-Host 'Independently checked fingerprint')
    confirm=(Read-Host 'Workspace slug')
} | ConvertTo-Json -Compress | & $cli --workspace sample action trust-publisher --stdin
if ($LASTEXITCODE) {throw 'Trust change failed'}
~~~

For permanent revocation, reload and inspect the list first. This operation requires no archive or manifest.

~~~powershell
@{
    revision=[string]$keys.revision
    fingerprint=(Read-Host 'Fingerprint to revoke permanently')
    confirm=(Read-Host 'Workspace slug')
} | ConvertTo-Json -Compress | & $cli --workspace sample action revoke-publisher --stdin
if ($LASTEXITCODE) {throw 'Revocation failed'}
~~~

## Detached manifest v1

The manifest is one UTF-8 JSON object of at most 2,048 bytes including whitespace. All six fields are required exactly once. Unknown fields, nested credentials, embedded public keys and trailing data are rejected. The separate public key is exactly 64 lowercase hex characters encoding the raw 32-byte Ed25519 key.

| Field | Accepted value |
| --- | --- |
| `schema` | JSON integer 1 |
| `publisher` | 1–64 lowercase ASCII letters or digits with optional single internal hyphens |
| `version` | Three decimal numbers separated by dots, each 0–4294967295. No leading zeroes, signs or suffixes |
| `name` | Exact validated package name from `SKILL.md`, at most 64 Unicode scalar values |
| `digest` | 64 lowercase hex characters encoding the SHA-256 package digest |
| `signature` | 128 lowercase hex characters encoding the raw 64-byte Ed25519 signature |

## Byte protocol

Verify plain Ed25519 over these concatenated bytes, without a separate prehash. String lengths count UTF-8 bytes. Do not normalize text or include a byte order mark.

1. ASCII `agentdesk-publisher-v1` followed by one zero byte.
2. The 32 decoded digest bytes.
3. The length of `name` as an unsigned 64-bit little-endian integer, then the UTF-8 name.
4. The length of `version` in the same format, then the UTF-8 version.
5. The length of `publisher` in the same format, then the UTF-8 publisher.

JSON field order and whitespace are immaterial. The schema fixes the signature algorithm and domain prefix. The verifier rejects noncanonical and small-order public key encodings.

The digest binds the complete [skill package](skills.md). Hash ASCII `agentdesk-skill-v1` followed by one zero byte, then every file in ascending UTF-8 relative-path byte order. For each file append its path length, UTF-8 path using forward slashes, content length and original content bytes. Both lengths use the same unsigned 64-bit little-endian encoding. The verifier independently validates the archive structure and checks the package digest and name against the signed values.

## Synthetic verification vector

Use this public fixture only for interoperability tests. The ephemeral test signing key was discarded. There are no additional assets. The exact `SKILL.md` contents below use JSON string escaping to show the final newline.

```json
"---\nname: proof\ndescription: Check evidence.\n---\nRead the notes.\n"
```

The test public key is `e3c5ed598a0078da8de942d188adee1e1b09d7a9ce15a4932d87541828197183`. The expected key fingerprint is `23d6e04f25ecc68e2ac5ea114957f44552fdf0bf93dd7e618187490c65ae6c33`.

```json
{
  "digest": "175c14589afb8f0bac5a5e3c54e8179dcd5abc59b4fa632a31a9c7b66d98ce6f",
  "name": "proof",
  "publisher": "demo-press",
  "schema": 1,
  "signature": "d1035fdf84ac970df63c6cc4d1388c12576adabe2e609ab1af8b2bae806db1e3547d76252eeb19f54c294862c61bc1ddab4bdb4404814512127fe021fe4c1e04",
  "version": "1.2.3"
}
```
