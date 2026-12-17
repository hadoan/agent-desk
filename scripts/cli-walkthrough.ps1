#Requires -Version 7.2
param([string]$Cli = '.\target\release\agentdesk.exe')
$ErrorActionPreference = 'Stop'
Set-StrictMode -Version Latest
$Cli = (Resolve-Path -LiteralPath $Cli).Path
$prior = $env:AGENTDESK_DATA_DIR
$scratch = Join-Path ([IO.Path]::GetTempPath()) ("desk-lab-" + [guid]::NewGuid().ToString('N'))

function Invoke-LabRequest([string]$Action, [hashtable]$Fields = @{}) {
    $request = @{ workspace = 'lab'; action = $Action; args = $Fields }
    $raw = $request | ConvertTo-Json -Compress | & $Cli --workspace lab --json --envelope request
    if ($LASTEXITCODE) { throw "Request failed for $Action" }
    $reply = $raw | ConvertFrom-Json
    if ($reply.version -ne 1 -or $reply.action -cne $Action -or !$reply.correlation) {
        throw "Unexpected reply for $Action"
    }
    $reply.result
}

try {
    $env:AGENTDESK_DATA_DIR = $scratch
    $hostInfo = & $Cli host | ConvertFrom-Json
    if ($LASTEXITCODE -or !$hostInfo.compatible) { throw 'Incompatible workspace host' }
    $null = Invoke-LabRequest init @{ template = 'solo' }
    $selection = @{ agent = 'cpo'; task = 'DEMO-1' }
    $preview = Invoke-LabRequest preview $selection
    if ($preview.runtime -ne 'demo' -or !$preview.plan) { throw 'Expected an offline preview' }
    $fields = $selection + @{ runtime = $preview.runtime; plan = $preview.plan; key = [guid]::NewGuid().ToString() }
    $receipt = Invoke-LabRequest start $fields
    $replay = Invoke-LabRequest start $fields
    if (!$receipt.id -or $replay.id -ne $receipt.id) { throw 'Run replay mismatch' }
    $tick = & $Cli --workspace lab worker once | ConvertFrom-Json
    if ($LASTEXITCODE -or $tick.status -ne 'succeeded') { throw 'Demo run failed' }
    $pending = @(Invoke-LabRequest reviews | Where-Object id -EQ $receipt.id)
    if ($pending.Count -ne 1 -or !$pending[0].fingerprint) { throw 'Expected one draft for review' }
    $usage = Invoke-LabRequest usage-report @{ group = 'provider'; days = '7' }
    if ($usage.total.requests -ne 0) { throw 'Unexpected provider usage' }
    @{ run = $receipt.id; replay = $replay.id; pending = $pending.Count; requests = $usage.total.requests } | ConvertTo-Json
} finally {
    $env:AGENTDESK_DATA_DIR = $prior
    if (Test-Path -LiteralPath $scratch) {
        $resolved = (Resolve-Path -LiteralPath $scratch).Path
        if ($resolved -eq [IO.Path]::GetFullPath($scratch) -and (Split-Path $resolved -Leaf) -match '^desk-lab-[0-9a-f]{32}$') {
            Remove-Item -LiteralPath $resolved -Recurse -Force
        }
    }
}
