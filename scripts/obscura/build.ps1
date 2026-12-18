# Build the vendored browser engine in third_party/obscura and stage it for
# the desktop bundle. Binaries stay in ignored folders and never enter Git.
# Usage: pwsh -NoProfile -File scripts/obscura/build.ps1
$ErrorActionPreference='Stop'
if(-not $IsWindows){throw 'The embedded browser engine is built on Windows x64 only'}
$root=[IO.Path]::GetFullPath((Join-Path $PSScriptRoot '..\..'))
$source=Join-Path $root 'third_party\obscura'
$stage=Join-Path $root 'apps\desktop\src-tauri\gen\browser-engine'
Push-Location -LiteralPath $source
try{
    # Standard rendering build. No stealth or anti-detection features.
    cargo build --release --locked -p obscura-cli --bin obscura --features render
    if($LASTEXITCODE -ne 0){throw 'engine build failed'}
    $target=(cargo metadata --locked --no-deps --format-version 1 | ConvertFrom-Json).target_directory
    if($LASTEXITCODE -ne 0){throw 'engine metadata failed'}
    $packages=(cargo metadata --locked --format-version 1 --filter-platform x86_64-pc-windows-msvc | ConvertFrom-Json).packages
    if($LASTEXITCODE -ne 0){throw 'engine dependency listing failed'}
} finally { Pop-Location }
$built=Join-Path $target 'release\obscura.exe'
New-Item -ItemType Directory -Force -Path $stage | Out-Null
Copy-Item -LiteralPath $built -Destination (Join-Path $stage 'obscura.exe') -Force
Copy-Item -LiteralPath (Join-Path $source 'LICENSE') -Destination (Join-Path $stage 'LICENSE.txt') -Force
Copy-Item -LiteralPath (Join-Path $source 'AGENTDESK.md') -Destination (Join-Path $stage 'NOTICE.md') -Force
# Names, versions and declared licenses of everything the engine links.
# Full license texts of these dependencies are not collected here.
$list=$packages | Sort-Object name,version | ForEach-Object { "$($_.name)`t$($_.version)`t$($_.license)`t$($_.repository)" }
[IO.File]::WriteAllText((Join-Path $stage 'DEPENDENCIES.tsv'),(($list -join "`n")+"`n"),[Text.UTF8Encoding]::new($false))
[pscustomobject]@{
    executable=Join-Path $stage 'obscura.exe'
    sha256=(Get-FileHash -Algorithm SHA256 -LiteralPath (Join-Path $stage 'obscura.exe')).Hash.ToLowerInvariant()
    rustc=(rustc --version)
    dependencies=$list.Count
} | ConvertTo-Json
