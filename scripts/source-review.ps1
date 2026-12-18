#Requires -Version 7.2
# Read exact index blobs, never checkout filters, untracked data or symlink targets.
[CmdletBinding()]
param([switch]$FixturesOnly)
Set-StrictMode -Version Latest
$ErrorActionPreference = 'Stop'
$root = [IO.Path]::GetFullPath((Join-Path $PSScriptRoot '..'))
$utf8 = [Text.UTF8Encoding]::new($false,$true)
$limit = 16MB

# The vendored browser engine is reviewed as a whole. Every file under it must
# match the digest pinned in the manifest. Regenerate the manifest with
# scripts/obscura/pin-source.ps1 after reviewing a change to that tree.
$vendor = 'third_party/obscura/'
$vendorManifest = 'third_party/obscura.sha256'
$pinned = @{}

# These five reviewed images are the only binary source assets. Pin their
# bytes rather than accepting arbitrary data under an image extension.
$images = @{
    'apps/desktop/src-tauri/icons/icon.ico' = 'A6E6F207244A4101DAA2E342339E21E5F694ACE19602FBD02CFE727F84B2FC35'
    'docs/screens/organization.jpg' = '965FF57ABE574F78411A00FDA5ED071C306A84E7460A7B9EE87921B267CD5EDB'
    'docs/screens/preview.jpg' = '5DC360409534E8384944E30F3947A616B9722FC6F7CDA79A747DCF160D2F4CD7'
    'docs/screens/review.jpg' = '87BCD819DFC593F4AFE9F77F995858EE3ABDF217D928499E299F41CDBDDF5F61'
    'docs/screens/today.jpg' = '971D90B56EAD372074715DCE2941240E7635055566FF6A2A65A7C3A0CDCCB955'
}

function Test-SourceBlob([string]$Name,[byte[]]$Bytes,[string[]]$Terms) {
    if ($Name.StartsWith($vendor,[StringComparison]::Ordinal)) {
        if ($Name -match '[\x00-\x1f\x7f]|\.(?:exe|dll|msi|pdb|so|dylib)$') { return 'private-or-generated-path' }
        $digest = [Convert]::ToHexString([Security.Cryptography.SHA256]::HashData($Bytes)).ToLowerInvariant()
        if ($pinned[$Name] -cne $digest) { return 'vendor-review-required' }
        return
    }
    if ($Name -match '[\x00-\x1f\x7f]|(?:^|/)(?:\.env[^/]*|\.private|\.ssh|node_modules|target|dist|coverage|\.npmrc|\.netrc|id_rsa|id_ed25519)(?:/|$)|\.(?:local|adskill|sqlite\d*|db)(?:-(?:wal|shm|journal))?$|\.(?:log|pem|pfx|p12|key|exe|dll|msi|pdb|so|dylib|wasm|zip|7z|tar|gz|class|jar)$') {
        return 'private-or-generated-path'
    }
    foreach ($term in $Terms) {
        if ($Name.Contains($term,[StringComparison]::OrdinalIgnoreCase)) { return 'local-identifier' }
    }
    if ($images.ContainsKey($Name)) {
        if ([Convert]::ToHexString([Security.Cryptography.SHA256]::HashData($Bytes)) -cne $images[$Name]) {
            return 'image-review-required'
        }
        return
    }
    if ($Name -match '\.(?:ico|png|jpe?g|gif|webp)$' -or $Bytes -contains 0) { return 'unreviewed-binary' }
    try { $text = $utf8.GetString($Bytes) } catch { return 'non-utf8' }
    # Include the path itself in the pattern checks. Never print matched data.
    $text = $Name + [char]10 + $text
    foreach ($term in $Terms) {
        if ($text.Contains($term,[StringComparison]::OrdinalIgnoreCase)) { return 'local-identifier' }
    }
    if ($text -match '(?:[a-z]:[\\/]+(?:users|working|documents and settings)[\\/]+|/(?:home|Users)/)[\w.-]+' ) {
        return 'machine-path'
    }
    if ($text -match 'gh[pousr]_[a-z0-9]{36}|github_pat_[a-z0-9_]{65,}|sk-(?:proj-|ant-)?[a-z0-9_-]{35,}|npm_[a-z0-9]{36}|(?:AKIA|ASIA)[A-Z0-9]{16}|xox[baprs]-[a-z0-9-]{25,}|-----BEGIN (?:RSA |EC |OPENSSH |ENCRYPTED )?PRIVATE KEY-----\s+[a-z0-9+/]{40,}|https?://[^\s/:@]{1,128}:[^\s/@]{4,128}@|authorization:\s*bearer\s+[a-z0-9_.-]{20,}') {
        return 'possible-credential'
    }
    if ($text -match '(?i)\b(?:api[_-]?key|client[_-]?secret|password|access[_-]?token)["'']?\s*[:=]\s*["'']?[a-z0-9_+/-]{20,}') {
        return 'possible-credential'
    }
    if ($text -match 'google-analytics\.com|googletagmanager\.com|(?:^|[./@])(?:sentry\.io|posthog\.com|mixpanel\.com|segment\.io|applicationinsights\.azure\.com)|@[s]entry/|navigator\.sendBeacon\s*\(') {
        return 'telemetry-review'
    }
    if ($text -cmatch '\b(?:VITE|AGENTDESK)_(?:E2E|DEBUG|TEST|BYPASS|MOCK|FIXTURE)(?:_|\b)|__[T]AURI_MOCK|__[E]2E__') {
        return 'test-control-review'
    }
}

function Test-ReviewFixtures {
    $cases = @(
        @('a.txt','ordinary UTF-8 ä字', ''),
        @('notes.md','sk-proj- is only a prefix', ''),
        @('folder/.env.local','', 'private-or-generated-path'),
        @('work.db-wal','', 'private-or-generated-path'),
        @('lib.exe','', 'private-or-generated-path'),
        @('other.jpg','', 'unreviewed-binary'),
        @('docs/screens/today.jpg','replacement', 'image-review-required'),
        @('a.md', ('X:' + '\Users\' + 'example'), 'machine-path'),
        @('a.md', ('gh' + 'p_' + 'a' * 36), 'possible-credential'),
        @('a.md', ('sk-' + 'proj-' + 'b' * 40), 'possible-credential'),
        @('a.md', ('client_secret=' + 'c' * 32), 'possible-credential'),
        @('a.md', ('-----BEGIN PRIVATE KEY-----' + [char]10 + 'd' * 48), 'possible-credential'),
        @('a.md','fixture-tenant', 'local-identifier'),
        @('fixture-tenant/code.rs','', 'local-identifier'),
        @('app.ts', ('@sen' + 'try/browser'), 'telemetry-review'),
        @('main.ts', ('navigator.' + 'sendBeacon()'), 'telemetry-review'),
        @('main.ts', ('VITE_' + 'E2E_MODE'), 'test-control-review'),
        @('third_party/obscura/unpinned.rs','fn main() {}', 'vendor-review-required')
    )
    $i = 0
    foreach ($case in $cases) {
        $i++
        $actual = Test-SourceBlob $case[0] ($utf8.GetBytes($case[1])) @('FIXTURE-TENANT')
        if ("$actual" -cne $case[2]) { throw "Source review fixture $i failed" }
    }
    if ((Test-SourceBlob 'x.rs' ([byte[]](0xff,0xff)) @()) -ne 'non-utf8') { throw 'Encoding fixture failed' }
    if ((Test-SourceBlob 'x.rs' ([byte[]](1,0,2)) @()) -ne 'unreviewed-binary') { throw 'Binary fixture failed' }
    Write-Output "Source review fixtures passed ($($i + 2))"
}

function Start-LocalGit([string[]]$Arguments) {
    $info = [Diagnostics.ProcessStartInfo]::new('git')
    $info.WorkingDirectory = $root
    $info.UseShellExecute = $false
    $info.RedirectStandardInput = $true
    $info.RedirectStandardOutput = $true
    $info.RedirectStandardError = $true
    $info.StandardOutputEncoding = $utf8
    $info.StandardInputEncoding = $utf8
    $info.Environment['GIT_NO_LAZY_FETCH'] = '1'
    $info.Environment['GIT_NO_REPLACE_OBJECTS'] = '1'
    $info.Environment['GIT_ALLOW_PROTOCOL'] = ''
    [void]$info.Environment.Remove('AGENTDESK_REVIEW_TERMS')
    foreach ($arg in (@('-c','core.fsmonitor=false') + $Arguments)) { $info.ArgumentList.Add($arg) }
    $process = [Diagnostics.Process]::Start($info)
    $process.BeginErrorReadLine()
    return $process
}

function Read-IndexBlob($Process,[string]$ObjectId) {
    $Process.StandardInput.Write($ObjectId + [char]10)
    $Process.StandardInput.Flush()
    $stream = $Process.StandardOutput.BaseStream
    $header = ''
    while ($true) {
        $byte = $stream.ReadByte()
        if ($byte -eq 10) { break }
        if ($byte -lt 0 -or $header.Length -gt 100) { throw 'Incomplete Git header' }
        $header += [char]$byte
    }
    if ($header -cnotmatch "^$ObjectId blob ([0-9]+)$" -or [long]$Matches[1] -gt $limit) {
        throw 'Missing or oversized Git blob'
    }
    $bytes = [byte[]]::new([int]$Matches[1])
    $offset = 0
    while ($offset -lt $bytes.Length) {
        $count = $stream.Read($bytes,$offset,$bytes.Length-$offset)
        if ($count -le 0) { throw 'Incomplete Git blob' }
        $offset += $count
    }
    if ($stream.ReadByte() -ne 10) { throw 'Invalid Git framing' }
    return ,$bytes
}

Test-ReviewFixtures
if ($FixturesOnly) { return }
$ordinal = 0
$findings = 0
$private = @(([string]$env:AGENTDESK_REVIEW_TERMS) -split '\r?\n' | Where-Object { $_.Trim() })
$terms = @($private)
foreach ($path in @($root,$HOME)) {
    if ($path.Length -gt 4) {
        $terms += @($path,$path.Replace('\','/'),$path.Replace('\','\\')) | Select-Object -Unique
    }
}
try {
    $listing = Start-LocalGit @('ls-files','--stage','--full-name','-z')
    try {
        $listing.StandardInput.Close()
        $entries = $listing.StandardOutput.ReadToEnd()
        $listing.WaitForExit()
        if ($listing.ExitCode -ne 0 -or !$entries.EndsWith([char]0)) { throw 'Invalid index listing' }
    } finally { $listing.Dispose() }
    $batch = Start-LocalGit @('cat-file','--batch')
    try {
        foreach ($entry in $entries.Split([char]0,[StringSplitOptions]::RemoveEmptyEntries)) {
            if ($entry -cmatch '(?s)^100644 ([0-9a-f]{40}|[0-9a-f]{64}) 0\t(.+)$' -and $Matches[2] -ceq $vendorManifest) {
                foreach ($line in $utf8.GetString((Read-IndexBlob $batch $Matches[1])).Split([char]10)) {
                    if ($line -cmatch '^([0-9a-f]{64})  (\S.*)$') { $pinned[$vendor + $Matches[2]] = $Matches[1] }
                }
            }
        }
        foreach ($entry in $entries.Split([char]0,[StringSplitOptions]::RemoveEmptyEntries)) {
            $ordinal++
            if ($entry -cnotmatch '(?s)^100(?:644|755) ([0-9a-f]{40}|[0-9a-f]{64}) 0\t(.+)$') {
                $reason = 'nonregular-or-unmerged'
            } else {
                $name = $Matches[2]
                $bytes = Read-IndexBlob $batch $Matches[1]
                $reason = Test-SourceBlob $name $bytes $terms
            }
            if ($reason) {
                $findings++
                Write-Output "Index entry $ordinal flagged ($reason)"
            }
        }
        $batch.StandardInput.Close()
        $batch.WaitForExit()
        if ($batch.ExitCode -ne 0 -or $ordinal -eq 0) { throw 'Incomplete review' }
    } finally {
        if (!$batch.HasExited) { $batch.Kill() }
        $batch.Dispose()
    }
} catch {
    [Console]::Error.WriteLine("Source review incomplete at index entry $ordinal. Check Git availability, local blobs, encoding and file size.")
    exit 1
}
if ($findings) {
    [Console]::Error.WriteLine("Source review requires attention ($findings findings across $ordinal entries)")
    exit 1
}
Write-Output "Source review passed ($ordinal index entries, $($private.Count) optional private terms)"
