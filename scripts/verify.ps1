param([switch]$Package)
$ErrorActionPreference='Stop'
function Invoke-Verified {
    $cmd=$args[0]
    $params=$args[1..($args.Length-1)]
    & $cmd @params
    if($LASTEXITCODE -ne 0){throw "Failed $cmd $params"}
}
if($IsWindows){Invoke-Verified pwsh -NoProfile -File scripts/source-review.ps1}
Invoke-Verified pnpm install --frozen-lockfile
Invoke-Verified cargo fmt --all '--' --check
Invoke-Verified cargo clippy --workspace --all-targets --locked '--' -D warnings
Invoke-Verified cargo test --workspace --locked
Invoke-Verified pwsh -NoProfile -File scripts/smoke.ps1
if($IsWindows){
    Invoke-Verified cargo build --locked -p agentdesk-cli
    $target=(cargo metadata --locked --no-deps --format-version 1 | ConvertFrom-Json).target_directory
    if($LASTEXITCODE){throw 'Cargo metadata failed'}
    Invoke-Verified pwsh -NoProfile -File scripts/cli-walkthrough.ps1 -Cli (Join-Path $target 'debug/agentdesk.exe')
    Invoke-Verified pwsh -NoProfile -File scripts/replies.ps1 -Cli (Join-Path $target 'debug/agentdesk.exe')
    Invoke-Verified pwsh -NoProfile -File scripts/restricted.ps1 -Cli (Join-Path $target 'debug/agentdesk.exe')
    Invoke-Verified pwsh -NoProfile -File scripts/restricted.ps1 -Cli (Join-Path $target 'debug/agentdesk.exe') -Native
    Invoke-Verified pwsh -NoProfile -File scripts/restricted.ps1 -Cli (Join-Path $target 'debug/agentdesk.exe') -Native -ForceExit
}
foreach($job in 'check:contracts','typecheck','lint','test','build'){Invoke-Verified pnpm run $job}
Invoke-Verified pnpm --dir apps/desktop exec tauri info
if($Package){
    Invoke-Verified cargo test --release --locked -p agentdesk-cli
    Invoke-Verified cargo build --release --locked -p agentdesk-cli
    if($IsWindows){
        Invoke-Verified pwsh -NoProfile -File scripts/cli-walkthrough.ps1 -Cli (Join-Path $target 'release/agentdesk.exe')
    }
    Invoke-Verified pnpm --dir apps/desktop exec tauri build --no-bundle
    Invoke-Verified pwsh -NoProfile -File scripts/package.ps1
}
