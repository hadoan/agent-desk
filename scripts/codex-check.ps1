# Run in a child PowerShell. No user login, API key, model call or external request.
param([string]$Cli = 'target/release/agentdesk.exe')
$ErrorActionPreference = 'Stop'
$Cli = (Resolve-Path -LiteralPath $Cli).Path
$env:AGENTDESK_DATA_DIR = Join-Path ([IO.Path]::GetTempPath()) ("desk-subscription-" + [guid]::NewGuid().ToString("N"))

function Invoke-SubscriptionCheck([string]$Workspace, [string]$Action, [hashtable]$Fields = @{}, [string]$ExpectedFailure = '') {
    $PSNativeCommandUseErrorActionPreference = $false
    $raw = $Fields | ConvertTo-Json -Compress | & $Cli --workspace $Workspace --json --envelope action $Action --stdin 2>&1
    $code = $LASTEXITCODE
    $reply = ($raw -join [Environment]::NewLine) | ConvertFrom-Json
    if ($ExpectedFailure) {
        if ($code -ne 1 -or $reply.code -cne $ExpectedFailure) { throw "Wrong rejection for $Action" }
        return
    }
    if ($code -or $reply.version -ne 1 -or $reply.action -cne $Action) { throw "Invalid reply for $Action" }
    $reply.result
}

foreach ($w in 'first','second') {
    $null = Invoke-SubscriptionCheck $w init @{template='solo';seed='false'}
}
$worker = Start-Process -FilePath $Cli -WindowStyle Hidden -ArgumentList @('--workspace','first','worker','start') -PassThru
try {
    $deadline = (Get-Date).AddSeconds(15)
    do {
        Start-Sleep -Milliseconds 250
        $status = & $Cli --json --workspace first worker status | ConvertFrom-Json
        if ($worker.HasExited -or (Get-Date) -gt $deadline) { throw 'Worker did not start' }
    } while ($status.broker_pid -ne $worker.Id)
    foreach ($w in 'first','second') {
        $profile = Invoke-SubscriptionCheck $w codex-status
        if (!$profile.available -or $profile.authenticated -or $profile.sha256 -cnotmatch '^[a-f0-9]{64}$' -or
            $profile.version -notin @('0.177.4','0.178.0-alpha.5') -or !$profile.login_command.Contains("codex-$w.local") -or
            !$profile.login_command.Contains('forced_login_method="chatgpt"') -or
            !$profile.login_command.Contains('cli_auth_credentials_store="keyring"')) { throw 'Unexpected subscription state' }
        if ((Get-FileHash -LiteralPath $profile.path).Hash -ne $profile.sha256) { throw 'Store identity mismatch' }
        Invoke-SubscriptionCheck $w codex-connect @{agent='cpo';model='default';sha256=$profile.sha256} codex_unavailable
        Invoke-SubscriptionCheck $w codex-login @{sha256=$profile.sha256;confirm='declined'} approval_required
        Invoke-SubscriptionCheck $w codex-logout @{sha256=$profile.sha256;confirm='declined'} approval_required
        Invoke-SubscriptionCheck $w codex-status @{api_key='unsupported'} invalid_fields
        $state = Invoke-SubscriptionCheck $w state
        if (($state.agents | Where-Object id -eq cpo).runtime -ne 'demo' -or $state.connections.cpo -or
            $state.runs.Count -or $state.transmissions.PSObject.Properties.Name -or
            (Test-Path -LiteralPath (Join-Path $env:AGENTDESK_DATA_DIR "codex-$w.local/auth.json"))) { throw 'Unexpected side effect' }
    }
    Write-Output 'PASS two isolated Codex profiles, exact Store identity, signed-out refusal, confirmation and no dispatch'
} finally {
    if (!$worker.HasExited) {
        $null = & $Cli --workspace first worker stop
        if ($LASTEXITCODE -or !$worker.WaitForExit(7000)) { throw 'Worker did not stop' }
    }
}
