$ErrorActionPreference='Stop'
# Keep machine paths out of compiler diagnostics in distributed artifacts.
$separator=[char]31
$flags=@("--remap-path-prefix=$env:USERPROFILE=/user","--remap-path-prefix=$PWD=/source")
$env:CARGO_ENCODED_RUSTFLAGS= $flags -join $separator
$env:CARGO_BUILD_JOBS='8'
# Build the vendored browser engine first. Its digest is compiled into the app,
# which then accepts only this exact file from its own install folder.
$engine=pwsh -NoProfile -File scripts/obscura/build.ps1 | ConvertFrom-Json
if($LASTEXITCODE -or $engine.sha256 -notmatch '^[0-9a-f]{64}$'){throw 'Browser engine build failed'}
$env:AGENTDESK_BROWSER_ENGINE_SHA256=$engine.sha256
pnpm --dir apps/desktop exec tauri build --bundles nsis --config src-tauri/tauri.engine.conf.json
if($LASTEXITCODE){throw 'Windows packaging failed'}
$metadata=cargo metadata --locked --no-deps --format-version 1 | ConvertFrom-Json
$target=$metadata.target_directory
$version=($metadata.packages | Where-Object name -eq 'agentdesk-desktop').version
if($LASTEXITCODE){throw 'Cargo metadata failed'}
$exe=Join-Path $target 'release/agentdesk-desktop.exe'
$installer=Join-Path $target "release/bundle/nsis/Agent Desk_$($version)_x64-setup.exe"
foreach($file in $exe,$installer){
  $bytes=[IO.File]::ReadAllBytes($file)
  foreach($text in [Text.Encoding]::ASCII.GetString($bytes),[Text.Encoding]::Unicode.GetString($bytes)){
    if($text.Contains($env:USERPROFILE) -or $text.Contains($PWD.Path)){throw 'Build path in package'}
  }
  Get-FileHash $file -Algorithm SHA256 | Format-List
}
