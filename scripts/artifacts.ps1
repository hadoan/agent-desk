# Check direct artifact bytes, including both UTF-16LE alignments. This is
# complementary to source review. It does not unpack compressed installers.
param([switch]$DesktopOnly)
$ErrorActionPreference='Stop'
$metadata=cargo metadata --locked --no-deps --format-version 1 | ConvertFrom-Json
if($LASTEXITCODE){throw 'Cargo metadata failed'}
$release=Join-Path $metadata.target_directory 'release'
$desktop=($metadata.packages | Where-Object name -eq 'agentdesk-desktop').version
if(!$desktop){throw 'Missing desktop manifest'}
$names=@('agentdesk-desktop.exe',"bundle/nsis/Agent Desk_$($desktop)_x64-setup.exe")
if(!$DesktopOnly){$names+=@('agentdesk.exe','agentdesk-team-server.exe')}
$roots=@($env:USERPROFILE,$PWD.Path) | Where-Object {$_} | ForEach-Object {$_; $_.Replace('\','/'); $_.Replace('\','\\')}
foreach($name in $names){
    $path=Join-Path $release $name
    $bytes=[IO.File]::ReadAllBytes($path)
    if($bytes.Length -lt 1024 -or $bytes[0] -ne 77 -or $bytes[1] -ne 90){throw "Missing executable header in $name"}
    foreach($offset in -1,0,1){
        $text=if($offset -lt 0){[Text.Encoding]::UTF8.GetString($bytes)}else{[Text.Encoding]::Unicode.GetString($bytes,$offset,$bytes.Length-$offset)}
        foreach($candidate in $roots){
            if($text.Contains($candidate,[StringComparison]::OrdinalIgnoreCase)){throw "Local path in $name"}
        }
        if($text -cmatch 'gh[pousr]_[A-Za-z0-9]{36}|github_pat_[A-Za-z0-9_]{65,}|sk-(proj-|ant-)[A-Za-z0-9_-]{35,}|-----BEGIN (RSA |EC |OPENSSH )?PRIVATE KEY-----[\r\n]+[A-Za-z0-9+/]{40,}'){
            throw "Possible private material in $name"
        }
    }
    Get-FileHash -LiteralPath $path -Algorithm SHA256 | Format-List Path,Hash
}
