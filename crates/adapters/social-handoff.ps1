#requires -Version 7.2
# Writes a static local preview without interacting with a browser.
[CmdletBinding()]
param(
    [Parameter(Mandatory)][ValidatePattern('^[a-z0-9][a-z0-9-]{0,47}$')][string]$Workspace,
    [Parameter(Mandatory,ParameterSetName='Preview')][guid]$Run,
    [Parameter(Mandatory,ParameterSetName='Queue')][switch]$List,
    [Parameter(Mandatory,ParameterSetName='Inbox')][switch]$Inbox,
    [Parameter(ParameterSetName='Inbox')][switch]$Watch,
    [Parameter(ParameterSetName='Inbox')][ValidateSet('reddit','x')][string]$QueueRepliesFor
)
$ErrorActionPreference = 'Stop'
$root = Join-Path $env:LOCALAPPDATA "AgentDesk\$Workspace-tools\social-handoff"
function Write-LocalInbox([string]$content) {
    $temp = Join-Path $root ([guid]::NewGuid().ToString() + '.tmp')
    [IO.File]::WriteAllText($temp,$content)
    [IO.File]::Move($temp,(Join-Path $root 'inbox.html'),$true)
}
if ($Watch) {
    $queueOptions = @{}
    if ($QueueRepliesFor) { $queueOptions.QueueRepliesFor = $QueueRepliesFor }
    $lock=[IO.File]::Open("$root\inbox.lock",'OpenOrCreate','ReadWrite','None')
    try {
        while ($true) {
            try {
                $null = & $PSCommandPath -Workspace $Workspace -Inbox @queueOptions
            } catch {
                Write-LocalInbox '<!doctype html><meta charset="utf-8"><title>Agent Desk</title><p>Inbox paused. Check the workspace, profile and local binding.</p>'
                throw
            }
            Start-Sleep -Seconds 60
        }
    } finally { $lock.Dispose() }
}
$binding = Get-Content -LiteralPath "$root\binding.json" -Raw | ConvertFrom-Json
$now = [DateTimeOffset]::UtcNow.ToUnixTimeSeconds()
if ($binding.workspace -cne $Workspace -or $binding.until -le $now -or
    $binding.profile -cnotmatch '^(Default|Profile [0-9]+)$' -or
    (Test-Path -LiteralPath "$root\STOP") -or (Test-Path -LiteralPath "$root\..\STOP") -or
    (Get-FileHash -LiteralPath $binding.agentdesk).Hash -cne $binding.digest) {
    throw 'Check the local handoff binding and expiry.'
}
function Read-DeskRecord {
    $raw = & $binding.agentdesk --workspace $Workspace @args
    if ($LASTEXITCODE) { throw 'Agent Desk read failed.' }
    ($raw -join [Environment]::NewLine) | ConvertFrom-Json -Depth 100
}
$goal = Read-DeskRecord objective watch --id $binding.objective
$method = 'social-computer-handoff'
if ($List -or $Inbox) { $state = Read-DeskRecord state }
else {
    $rid = $Run.ToString()
    $state = Read-DeskRecord state --view run --record $rid
}
if ($goal.id -cne $binding.objective -or $goal.status -ne 'active' -or $state.paused -or !$binding.skillDigest) {
    throw 'Check the objective and workspace.'
}
$pending = @($state.runs | Where-Object {
    $_.agent -cin $binding.participants -and $_.status -eq 'succeeded' -and
    $_.expires -gt $now -and $_.decision -in 'pending','approved' -and !$_.receipt -and
    $_.id -in $goal.steps.run_id -and $method -cin $_.used_skills -and
    $_.skill_pins.$method -ceq $binding.skillDigest
})
if ($List) {
    ConvertTo-Json -InputObject @($pending | Select-Object id,agent,decision,expires) -Compress
    return
}
function Read-Handoff($record) {
$payload = $record.text.Trim()
$embedded = $false
if ($payload -match '(?im)^[ \t]*```json\b') {
    $blocks = [regex]::Matches($payload, '(?ms)^```json[ \t]*\r?\n(.*?)\r?\n```[ \t]*\r?$')
    if ($blocks.Count -ne 1 -or [regex]::Matches($payload, '(?im)^[ \t]*```json\b').Count -ne 1) {
        throw 'Expected a single JSON handoff.'
    }
    $payload = $blocks[0].Groups[1].Value
} elseif (!$payload.StartsWith('{') -or !$payload.EndsWith('}')) {
    # A query may be surrounded by notes. Never extract a write from free text.
    $objects = [regex]::Matches($payload,'(?ms)^\{[^{}]*\}[ \t]*\r?$')
    if ($objects.Count -ne 1 -or $payload -match '```') {throw 'Expected one request.'}
    $payload = $objects[0].Value
    $embedded = $true
}
$doc = [System.Text.Json.JsonDocument]::Parse([string]$payload)
try {
    $data = @{}
    foreach ($field in $doc.RootElement.EnumerateObject()) {
        if ($data.ContainsKey($field.Name) -or $field.Value.ValueKind -ne 'String') {
            throw 'Invalid or duplicate field.'
        }
        $data.Add($field.Name, $field.Value.GetString())
    }
} finally { $doc.Dispose() }
if ($data -isnot [System.Collections.IDictionary] -or
    @($data.Keys | Where-Object { $_ -cnotin 'channel','action','target','text','title' }).Count -or
    @($data.Values | Where-Object { $_ -isnot [string] }).Count -or
    $data.channel -cnotin 'x','reddit' -or $data.action -cnotin 'search','reply','post' -or
    ($embedded -and $data.action -cne 'search') -or
    !$data.ContainsKey('target') -or !$data.text.Trim() -or
    $data.text.Length -gt 5000 -or $data.title.Length -gt 300 -or
    $data.target -match '[\x00-\x1f]' -or
    ($data.title -and !($data.channel -ceq 'reddit' -and $data.action -ceq 'post'))) {
    throw 'Unsupported handoff.'
}
$x = $data.channel -ceq 'x'
switch ($data.action) {
    'search' {
        if ($data.target -or $data.text.Length -gt 512) { throw 'Invalid search.' }
        $url = if ($x) { 'https://x.com/search' } else { 'https://www.reddit.com/search/' }
        $url += '?q=' + [uri]::EscapeDataString($data.text)
    }
    'post' {
        if ($x) {
            if ($data.target) { throw 'Unexpected X target.' }
            $url = 'https://x.com/compose/post'
        } else {
            if ($data.target -cnotmatch '^r/[A-Za-z0-9_]{2,21}$' -or !$data.title.Trim()) {
                throw 'Expected a community and title.'
            }
            $url = "https://www.reddit.com/$($data.target)/submit"
        }
    }
    'reply' {
        $pattern = if ($x) { '^https://x\.com/[A-Za-z0-9_]{1,15}/status/[0-9]{1,24}$' }
        else { '^https://(www\.)?reddit\.com/r/[A-Za-z0-9_]{2,21}/comments/[a-z0-9]+(/[A-Za-z0-9_-]+){0,2}/?$' }
        if ($data.target -cnotmatch $pattern) { throw 'Invalid public reply destination.' }
        $url = $data.target
    }
}
return [pscustomobject]@{data=$data;url=$url}
}
function Encode-HandoffText([string]$value) { [Net.WebUtility]::HtmlEncode($value) }
function Sync-ReplyCards($rows) {
    $replies = @($rows | Where-Object { $_.channel -eq $QueueRepliesFor -and $_.action -ceq 'reply' -and $_.review -ceq 'pending' })
    if (!$replies.Count) { return 0 }
    $lock = [IO.File]::Open("$root\reply-cards.lock",'OpenOrCreate','ReadWrite','None')
    try {
        $runs = [Collections.Generic.HashSet[string]]::new()
        $targets = [Collections.Generic.HashSet[string]]::new([StringComparer]::OrdinalIgnoreCase)
        $offset = 0
        do {
            $page = Read-DeskRecord handoffs list --offset $offset
            foreach ($card in $page.items) {
                $null = $runs.Add($card.run)
                $null = $targets.Add($card.destination.TrimEnd('/'))
            }
            if (!$page.items.Count -and $offset -lt $page.total) { throw 'Refresh the handoff queue.' }
            $offset += $page.items.Count
        } while ($offset -lt $page.total)
        $added = 0
        foreach ($row in $replies) {
            if ($runs.Contains($row.id) -or $targets.Contains($row.target.TrimEnd('/'))) { continue }
            $source = $pending | Where-Object id -ceq $row.id
            if (!$source.fingerprint -or $source.expires -le [DateTimeOffset]::UtcNow.ToUnixTimeSeconds()) { continue }
            $parts = ([uri]$row.target).Segments
            $label = if ($row.channel -eq 'reddit') { $parts[2].TrimEnd('/') } else { $parts[3].TrimEnd('/') }
            $reference = if ($row.channel -eq 'reddit') { "https://www.reddit.com/r/$($parts[2])about/rules/" } else { $row.target }
            $fields = @{
                run=$row.id; fingerprint=$source.fingerprint; text=$row.text; destination=$row.target
                title="$($row.channel) reply · $label"; reference=$reference
                reason='Check the conversation, account and current rules before requesting owner approval.'
            }
            $request = @{workspace=$Workspace;action='handoffs-create';args=$fields} | ConvertTo-Json -Compress
            $response = $request | & $binding.agentdesk --workspace $Workspace --json --envelope request
            if ($LASTEXITCODE) { throw 'Check the local reply card before retrying.' }
            $created = ($response | ConvertFrom-Json).result
            if ($created.run -cne $row.id -or $created.status -cne 'pending') { throw 'Unexpected handoff response.' }
            $null = $targets.Add($row.target.TrimEnd('/'))
            $added++
        }
        return $added
    } finally { $lock.Dispose() }
}
if ($Inbox) {
    $rows = [Collections.Generic.List[object]]::new()
    $seen = [Collections.Generic.HashSet[string]]::new()
    $held = 0
    foreach ($item in ($pending | Sort-Object created -Descending)) {
        try { $parsed = Read-Handoff $item } catch { $held++; continue }
        $d = $parsed.data
        $key = ConvertTo-Json -Compress -InputObject @($d.channel,$d.action,$d.target,$d.title,$d.text)
        if (!$seen.Add($key)) {continue}
        $rows.Add([ordered]@{
            id=$item.id;channel=$d.channel;action=$d.action;text=$d.text;title=$d.title
            url=$parsed.url;target=$d.target;expires=$item.expires;created=$item.created
            review=$item.decision
        })
    }
    $page = Get-Content -LiteralPath (Join-Path $PSScriptRoot 'social-inbox.html') -Raw
    $model = [ordered]@{
        workspace=$Workspace;profile=$binding.profile;items=$rows.ToArray();held=$held
        updated=$now;until=$binding.until
    } | ConvertTo-Json -Depth 6 -Compress -EscapeHandling EscapeHtml
    Write-LocalInbox ($page.Replace('<!--DATA-->', $model))
    $added = if ($QueueRepliesFor) { Sync-ReplyCards $rows } else { 0 }
    [pscustomobject]@{ready=$rows.Count;held=$held;queued=$added;path=(Join-Path $root 'inbox.html')} | ConvertTo-Json -Compress
    return
}
$record = @($pending | Where-Object id -eq $rid)
if ($record.Count -ne 1) {
    throw 'This run is not an eligible, undelivered social handoff.'
}
$record = $record[0]
$parsed = Read-Handoff $record
$data = $parsed.data
$url = $parsed.url
$title = "Agent Desk $Workspace $rid"
$html = @"
<!doctype html><html lang="en"><meta charset="utf-8"><title>$title</title>
<meta http-equiv="Content-Security-Policy" content="default-src 'none'; style-src 'unsafe-inline'; base-uri 'none'; form-action 'none'">
<meta name="referrer" content="no-referrer">
<style>body{max-width:42rem;margin:10vh auto;padding:1rem;font:18px/1.6 system-ui;color:#172135;overflow-wrap:anywhere}article{padding:1.5rem;background:#edf3fa;border-radius:12px;white-space:pre-wrap}small{color:#486078}a{color:#0845a1}</style>
<small>$(Encode-HandoffText $Workspace) · $(Encode-HandoffText $record.agent) · Local preview · $(Encode-HandoffText $binding.profile)</small>
<h1>$(Encode-HandoffText $data.channel) · $(Encode-HandoffText $data.action)</h1>
<strong>$(Encode-HandoffText $data.title)</strong><article>$(Encode-HandoffText $data.text)</article>
<p>Check the signed-in account and channel rules. Nothing has been sent.</p>
<a rel="noreferrer noopener" href="$(Encode-HandoffText $url)">Open $(Encode-HandoffText $data.action) on $(Encode-HandoffText ([uri]$url).Host)</a>
<p><small>$rid</small></p></html>
"@
$file = Join-Path $root "$rid.html"
if (Test-Path -LiteralPath $file) {
    if ([IO.File]::ReadAllText($file) -cne $html) { throw 'Existing preview differs.' }
} else {
    $stream = [IO.File]::Open($file,'CreateNew','Write','None')
    try { $stream.Write([Text.Encoding]::UTF8.GetBytes($html)) } finally { $stream.Dispose() }
}
[pscustomobject]@{run=$rid;status='preview';channel=$data.channel;action=$data.action;path=$file} | ConvertTo-Json -Compress
