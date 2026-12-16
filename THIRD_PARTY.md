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

With a reviewed Syft installation use `syft dir:. -o cyclonedx-json=target/source.cdx.json` on a clean locked checkout for a source SBOM. Generate an additional SBOM of staged release files. Review generated identifiers and paths before sharing.
