# Third-party review

[Frontend license notices](docs/frontend-notices.txt) are generated from the installed production dependencies.

See [locked Windows inventory](docs/dependencies.tsv) for package names, versions and license expressions. It includes Rust build and test dependencies for Windows plus frontend production packages. This review is preliminary. No model clients, model weights, paid fonts or vendor credentials are distributed. The app icon is original geometric artwork. The renderer uses system fonts and Lucide React icons. Preserve the Lucide ISC and inherited Feather notices.

Before distribution collect exact upstream notices from package sources, including copyright and attribution texts for MIT, BSD, ISC, Zlib, Unicode and Apache components. Preserve required changes and NOTICE information. Review MPL file-level source obligations and bundled data rights separately. Review the Windows WebView2 runtime terms, NSIS runtime and any installer plugins before shipping. The installer expects the installed WebView2 runtime. No project license is final.

Regenerate the inventory in PowerShell 7 from the root. Intermediate files contain machine paths and must remain ignored.

```powershell
cargo metadata --locked --format-version 1 --filter-platform x86_64-pc-windows-msvc > rust.local
if ($LASTEXITCODE) {throw 'metadata'}
pnpm --dir apps/desktop licenses list --prod --json > web.local
if ($LASTEXITCODE) {throw 'licenses'}
node scripts/inventory.mjs
if ($LASTEXITCODE) {throw 'inventory'}
```

After refreshing the inventory and rebuilding all four Windows files, run `node scripts/sbom.mjs` from the repository root. This offline generator writes two [CycloneDX 1.6](https://cyclonedx.org/docs/1.6/json/) JSON documents under target/release.

- `source.cdx.json` lists the Windows Rust inventory and production frontend dependencies with package URLs. It preserves each reported license string in agentdesk:reported-license, including legacy syntax. This is a flat list without transitive edges.
- `artifacts.cdx.json` gives release file names, version and SHA-256 values for the desktop, installer, CLI and team server. It covers the four complete files. It does not enumerate resources inside the installer.

The [official schema](https://raw.githubusercontent.com/CycloneDX/specification/1.6/schema/bom-1.6.schema.json) is suitable for independent validation. The reports exclude build paths and generation times for repeatability. They establish inventory and file identity only. Keep the redistribution review separate.

With a reviewed Syft installation use `syft dir:. -o cyclonedx-json=target/source.cdx.json` on a clean locked checkout for a source SBOM. Generate an additional SBOM of staged release files. Review generated identifiers and paths before sharing.

## Verify the local Windows artifacts

Use PowerShell 7 from the repository root. Packaging builds the desktop and unsigned installer. The following commands build the CLI and team server separately with the same compiler path remaps. The child process keeps those overrides out of the parent session.

~~~powershell
pwsh -NoProfile -File scripts/package.ps1
if ($LASTEXITCODE) {throw 'packaging failed'}
pwsh -NoProfile -Command {
    $env:CARGO_ENCODED_RUSTFLAGS = @("--remap-path-prefix=$env:USERPROFILE=/user","--remap-path-prefix=$PWD=/source") -join [char]31
    cargo build --locked --release -p agentdesk-cli -p agentdesk-team-server
    exit $LASTEXITCODE
}
if ($LASTEXITCODE) {throw 'headless release failed'}
pwsh -NoProfile -File scripts/artifacts.ps1
if ($LASTEXITCODE) {throw 'artifact review failed'}
~~~

Use -DesktopOnly when only the installer and desktop have been built. The check looks for known machine paths and a limited set of secret patterns in direct binary bytes, including both UTF-16LE alignments. It prints each SHA-256. It cannot certify the absence of sensitive content or inspect compressed payloads. Complete installer and license review before redistribution.

## Windows source notice bundle

After refreshing the Cargo and frontend inventories above, run these commands from the project root.

~~~powershell
node scripts/notices.mjs --fetch
if ($LASTEXITCODE) {throw 'source notice collection failed'}
node scripts/notices.mjs
if ($LASTEXITCODE) {throw 'offline notice replay failed'}
Get-Content target/release/notices/missing.tsv
~~~

The default run reads only installed package files and the local hash cache. The opt-in fetch reads a small set of public upstream license files for crates whose published packages omit root licenses. The file [notice-sources.json](scripts/notice-sources.json) pins repositories, original release commits, filenames and SHA-256 values. The collector matches those commits to Cargo package provenance. For selectors it includes the [Mozilla Public License 2.0 text](https://www.mozilla.org/media/MPL/2.0/index.815ca599c9df.txt) referenced in the package source. No provider, credential or application setting is involved.

Under target/release/notices, rust.txt contains grouped source notices, sources.tsv lists provenance and byte hashes, missing.tsv flags crates without a collected license file, and frontend.txt contains frontend notices. An empty missing list reports file coverage only. Review exact component inclusion, attribution and distribution terms separately. This directory also covers build-time and test dependencies. It is a local review artifact outside the installer.

## Obscura browser engine

`third_party/obscura` is a copy of [Obscura](https://github.com/h4ckf0r0day/obscura) at upstream commit `96b49561f5682443c560bd602829360d81b7b25f` (tag `v0.2.9`). Obscura is licensed under Apache-2.0. Its license text is `third_party/obscura/LICENSE`. The copy includes the crates that upstream vendors under `vendor/` (taffy, cosmic-text and wreq-util, with their own license files and bundled fonts) and fonts under `crates/obscura-render/assets`.

Agent Desk changed `crates/obscura-cdp/src/server.rs`. `third_party/obscura/AGENTDESK.md` lists what was copied, what was left out and every change. `third_party/obscura.sha256` pins each file. The engine is built as a separate program and is not linked into Agent Desk.

`scripts/package.ps1` adds the built engine to the installer with the Apache-2.0 license text, the change notice and `DEPENDENCIES.tsv`, a list of the name, version, declared license and source of each crate in the engine's dependency graph. The engine links V8 and many other crates with their own notices. Their full license texts are not collected by this build, and the fonts' licenses have not been reviewed individually. Complete that review before distributing an installer. See [the browser guide](docs/browser.md).
