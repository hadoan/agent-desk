$ErrorActionPreference='Stop'
# Keep machine paths out of compiler diagnostics in distributed artifacts.
$separator=[char]31
$flags=@("--remap-path-prefix=$env:USERPROFILE=/user","--remap-path-prefix=$PWD=/source")
$env:CARGO_ENCODED_RUSTFLAGS= $flags -join $separator
$env:CARGO_BUILD_JOBS='8'
pnpm --dir apps/desktop exec tauri build --bundles nsis
if($LASTEXITCODE){throw 'Windows packaging failed'}
$target=(cargo metadata --no-deps --format-version 1 | ConvertFrom-Json).target_directory
if($LASTEXITCODE){throw 'Cargo metadata failed'}
$exe=Join-Path $target 'release/agentdesk-desktop.exe'
$installer=Join-Path $target 'release/bundle/nsis/Agent Desk_0.1.0_x64-setup.exe'
foreach($file in $exe,$installer){
  $bytes=[IO.File]::ReadAllBytes($file)
  foreach($text in [Text.Encoding]::ASCII.GetString($bytes),[Text.Encoding]::Unicode.GetString($bytes)){
    if($text.Contains($env:USERPROFILE) -or $text.Contains($PWD.Path)){throw 'Build path in package'}
  }
  Get-FileHash $file -Algorithm SHA256 | Format-List
}
