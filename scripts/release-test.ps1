# Windows PowerShell 5.1 and PowerShell 7. Default mode is pure validation.
[CmdletBinding(DefaultParameterSetName='Checks')]
param(
    [Parameter(ParameterSetName='Checks')][switch]$SelfTest,
    [Parameter(Mandatory,ParameterSetName='Inspect')][switch]$Inspect,
    [Parameter(Mandatory,ParameterSetName='Stage')][switch]$Prepare,
    [Parameter(Mandatory,ParameterSetName='Rehearse')][switch]$RehearseCli,
    [Parameter(ParameterSetName='Rehearse')][Parameter(ParameterSetName='Stage')][Parameter(ParameterSetName='Inspect')]
    [string]$CandidateRoot='target\release',
    [Parameter(Mandatory,ParameterSetName='Rehearse')][Parameter(ParameterSetName='Stage')][string]$BaselineRoot,
    [Parameter(Mandatory,ParameterSetName='Stage')][string]$Output,
    [Parameter(Mandatory,ParameterSetName='Guest')][switch]$RunInSandbox
)
Set-StrictMode -Version Latest
$ErrorActionPreference='Stop'
$guestRoot='C:\AgentDeskTrial'
$registration='HKCU:\Software\Microsoft\Windows\CurrentVersion\Uninstall\Agent Desk'

function Assert-DeskTrialGuest($Name,$Sid,$Vendor,$Model,$Location) {
    if ($Name -notmatch '\\WDAGUtilityAccount$' -or
        $Sid -notmatch '^S-1-5-21-\d+-\d+-\d+-504$' -or
        $Vendor -ne 'Microsoft Corporation' -or $Model -ne 'Virtual Machine' -or
        $Location -ne 'C:\AgentDeskTrial\release-test.ps1') {
        throw 'Blocked outside the designated Windows Sandbox guest.'
    }
}
function Assert-DeskUpgrade($Old,$New) {
    foreach($item in @($Old,$New)) {
        if ($item.version -notmatch '^\d+\.\d+\.\d+$') {throw 'Expected a stable three-component version'}
    }
    if ([version]$Old.version -ge [version]$New.version -or
        $Old.installer -eq $New.installer -or $Old.desktop -eq $New.desktop) {
        throw 'Upgrade requires an earlier installer and a distinct desktop binary.'
    }
}
function ConvertFrom-DeskTrialManifest([string]$Json) {
    # Windows PowerShell returns a JSON array as one pipeline item. PowerShell
    # 7 enumerates its members. Assign first, then enumerate exactly once.
    if (!$Json.TrimStart().StartsWith('[')) {throw 'Expected a release list'}
    $decoded=ConvertFrom-Json -InputObject $Json
    $records=@($decoded)
    if ($records.Count -notin 1,2) {throw 'Expected one or two reviewed releases'}
    foreach ($record in $records) {
        if ($record -isnot [pscustomobject] -or $record.version -isnot [string] -or
            $record.version -notmatch '^\d+\.\d+\.\d+$') {throw 'Invalid release entry'}
        foreach ($field in 'desktop','installer','cli') {
            if ($record.$field -isnot [string] -or $record.$field -notmatch '^[A-F0-9]{64}$') {
                throw "Invalid release digest: $field"
            }
        }
    }
    if ($records.Count -eq 2) {Assert-DeskUpgrade $records[0] $records[1]}
    foreach ($record in $records) { $record }
}
function Assert-DeskTrialRegistration($Entry,$Version,$Directory,$Uninstaller) {
    # Tauri NSIS quotes the directory and uninstall executable in HKCU.
    if ($Entry.DisplayName -ne 'Agent Desk' -or $Entry.DisplayVersion -ne $Version -or
        $Entry.MainBinaryName -ne 'agentdesk-desktop.exe' -or
        $Entry.InstallLocation.Trim('"') -ne $Directory -or
        $Entry.UninstallString.Trim('"') -ne $Uninstaller) {
        throw 'Installed application registration mismatch'
    }
}
function Assert-DeskTrialAttempt($Attempt,$ExpectedId) {
    if (!$ExpectedId -or $Attempt -isnot [pscustomobject] -or
        $Attempt.id -cne $ExpectedId -or $Attempt.status -cne 'succeeded') {
        throw 'Expected the synthetic demo run to finish successfully'
    }
}
function Assert-DeskTrialWorkspace($State,$ExpectedId) {
    if ($State.runs -isnot [array] -or $State.runs.Count -ne 1) {
        throw 'Unexpected synthetic run count'
    }
    $run=$State.runs[0]
    Assert-DeskTrialAttempt $run $ExpectedId
    if ($run.task -cne 'DEMO-1' -or $run.agent -cne 'cpo' -or $run.runtime -cne 'demo' -or
        $run.decision -cne 'pending') {throw 'Synthetic workspace or decision changed'}
}
function Assert-DeskTrialData($Expected,$Actual) {
    foreach($field in 'sentinel','database','wal') {
        if (!$Expected.$field -or $Expected.$field -ne $Actual.$field) {
            throw "Data changed during installer operation: $field"
        }
    }
}
function Assert-DeskTrialFailure([scriptblock]$Case) {
    try { & $Case } catch {return}
    throw 'Negative test unexpectedly passed'
}
function ConvertTo-DeskSandboxXml([string]$Files) {
    $escaped=[Security.SecurityElement]::Escape($Files)
    @"
<Configuration>
  <Networking>Disable</Networking>
  <ClipboardRedirection>Disable</ClipboardRedirection>
  <PrinterRedirection>Disable</PrinterRedirection>
  <AudioInput>Disable</AudioInput>
  <VideoInput>Disable</VideoInput>
  <MappedFolders>
    <MappedFolder>
      <HostFolder>$escaped</HostFolder>
      <SandboxFolder>$guestRoot</SandboxFolder>
      <ReadOnly>true</ReadOnly>
    </MappedFolder>
  </MappedFolders>
</Configuration>
"@
}
function Test-DeskTrialRules {
    $account='guest\WDAGUtilityAccount'
    $sid='S-1-5-21-1-2-3-504'
    $path='C:\AgentDeskTrial\release-test.ps1'
    Assert-DeskTrialGuest $account $sid 'Microsoft Corporation' 'Virtual Machine' $path
    Assert-DeskTrialFailure {Assert-DeskTrialGuest 'host\ordinary' $sid 'Microsoft Corporation' 'Virtual Machine' $path}
    Assert-DeskTrialFailure {Assert-DeskTrialGuest $account 'S-1-5-21-1-2-3-1001' 'Microsoft Corporation' 'Virtual Machine' $path}
    Assert-DeskTrialFailure {Assert-DeskTrialGuest $account $sid 'OEM' 'Other' $path}
    Assert-DeskTrialFailure {Assert-DeskTrialGuest $account $sid 'Microsoft Corporation' 'Virtual Machine' 'C:\other.ps1'}
    $old=@{version='0.9.9';installer='a';desktop='b'}
    $new=@{version='0.10.0';installer='c';desktop='d'}
    Assert-DeskUpgrade $old $new
    Assert-DeskTrialFailure {Assert-DeskUpgrade $new $old}
    Assert-DeskTrialFailure {Assert-DeskUpgrade $new $new}
    $baseline=@{version='0.9.9';installer='A'*64;desktop='B'*64;cli='C'*64}
    $candidate=@{version='0.10.0';installer='D'*64;desktop='E'*64;cli='F'*64}
    foreach ($case in @(@{items=@($candidate)},@{items=@($baseline,$candidate)})) {
        $json=ConvertTo-Json -InputObject $case.items
        $parsed=@(ConvertFrom-DeskTrialManifest $json)
        if ($parsed.Count -ne $case.items.Count -or $parsed[-1].version -ne $candidate.version -or
            $parsed[0].cli -ne $case.items[0].cli) {throw 'Release manifest array mismatch'}
    }
    Assert-DeskTrialFailure {ConvertFrom-DeskTrialManifest '[]'}
    Assert-DeskTrialFailure {ConvertFrom-DeskTrialManifest (ConvertTo-Json -InputObject @($candidate,$baseline))}
    Assert-DeskTrialFailure {ConvertFrom-DeskTrialManifest (ConvertTo-Json -InputObject @($old))}
    $folder='C:\Trial\Agent Desk'
    $remove="$folder\uninstall.exe"
    $entry=@{DisplayName='Agent Desk';DisplayVersion='0.10.0';MainBinaryName='agentdesk-desktop.exe';
        InstallLocation='"'+$folder+'"';UninstallString='"'+$remove+'"'}
    Assert-DeskTrialRegistration $entry $candidate.version $folder $remove
    $entry.UninstallString+=' /S'
    Assert-DeskTrialFailure {Assert-DeskTrialRegistration $entry $candidate.version $folder $remove}
    $demo=ConvertFrom-Json '{"runs":[{"id":"trial-id","task":"DEMO-1","agent":"cpo","runtime":"demo","status":"succeeded","decision":"pending"}]}'
    Assert-DeskTrialWorkspace $demo 'trial-id'
    Assert-DeskTrialFailure {Assert-DeskTrialWorkspace $demo 'wrong-id'}
    Assert-DeskTrialFailure {Assert-DeskTrialAttempt 'idle' 'trial-id'}
    $demo.runs[0].decision='approved'
    Assert-DeskTrialFailure {Assert-DeskTrialWorkspace $demo 'trial-id'}
    $data=@{sentinel='one';database='two';wal='absent'}
    Assert-DeskTrialData $data $data
    foreach($key in $data.Keys) {
        $changed=$data.Clone()
        $changed[$key]='unexpected'
        Assert-DeskTrialFailure {Assert-DeskTrialData $data $changed}
    }
    $sample='D:\Synthetic Trial & QA\payload'
    $xml=[xml](ConvertTo-DeskSandboxXml $sample)
    $mapping=$xml.Configuration.MappedFolders.MappedFolder
    if ($mapping.HostFolder -cne $sample -or $mapping.SandboxFolder -cne $guestRoot -or
        $mapping.ReadOnly -ne 'true' -or $xml.Configuration.Networking -ne 'Disable' -or
        $xml.Configuration.ClipboardRedirection -ne 'Disable' -or $xml.SelectSingleNode('//LogonCommand')) {
        throw 'Unexpected sandbox configuration'
    }
    'PASS offline guard, mapping, manifest, registration, CLI fixtures, upgrade ordering and data comparisons. No installation.'
}
function Get-DeskTrialDigest([string]$File) {
    $item=Get-Item -LiteralPath $File
    if ($item.PSIsContainer -or ($item.Attributes -band [IO.FileAttributes]::ReparsePoint)) {
        throw 'Expected an ordinary file'
    }
    (Get-FileHash -LiteralPath $File -Algorithm SHA256).Hash
}
function Assert-DeskTrialX64([string]$File) {
    $reader=[IO.BinaryReader]::new([IO.File]::OpenRead($File))
    try {
        if ($reader.ReadUInt16() -ne 0x5a4d) {throw 'Invalid executable'}
        $reader.BaseStream.Position=60
        $reader.BaseStream.Position=$reader.ReadUInt32()
        if ($reader.ReadUInt32() -ne 0x4550 -or $reader.ReadUInt16() -ne 0x8664) {
            throw 'Expected Windows x64 binary'
        }
    } finally { $reader.Dispose() }
}
function Get-DeskTrialRelease([string]$Root,[switch]$IncludeCli) {
    $desktop=Get-Item -LiteralPath (Join-Path $Root 'agentdesk-desktop.exe')
    $version=$desktop.VersionInfo.ProductVersion
    if ($version -notmatch '^\d+\.\d+\.\d+$' -or $desktop.VersionInfo.ProductName -ne 'Agent Desk') {
        throw 'Unrecognized desktop release'
    }
    Assert-DeskTrialX64 $desktop.FullName
    $setup=Get-Item -LiteralPath (Join-Path $Root "bundle\nsis\Agent Desk_$($version)_x64-setup.exe")
    if ($setup.VersionInfo.ProductVersion -ne $version -or $setup.VersionInfo.ProductName -ne 'Agent Desk') {
        throw 'Installer metadata does not match the desktop'
    }
    $release=[ordered]@{
        version=$version
        standalone=Get-DeskTrialDigest $desktop.FullName
        desktop=& (Join-Path $PSScriptRoot 'nsis-payload.ps1') -Desktop $desktop.FullName -Installer $setup.FullName
        installer=Get-DeskTrialDigest $setup.FullName
    }
    if ($IncludeCli) {
        $cli=(Get-Item -LiteralPath (Join-Path $Root 'agentdesk.exe')).FullName
        Assert-DeskTrialX64 $cli
        $release.cli=Get-DeskTrialDigest $cli
    }
    [pscustomobject]$release
}
function New-DeskTrialKit {
    $candidate=Get-DeskTrialRelease $CandidateRoot -IncludeCli
    $releases=@()
    if ($BaselineRoot) {
        $baseline=Get-DeskTrialRelease $BaselineRoot -IncludeCli
        Assert-DeskUpgrade $baseline $candidate
        $releases+=@{root=$BaselineRoot;manifest=$baseline}
    }
    $releases+=@{root=$CandidateRoot;manifest=$candidate}
    if ($Output -notmatch '^[A-Za-z]:\\' -or (Test-Path -LiteralPath $Output)) {
        throw 'Choose a new absolute local staging directory.'
    }
    $parent=Split-Path -Path $Output -Parent
    if (!(Test-Path -LiteralPath $parent -PathType Container)) {throw 'Missing staging parent'}
    $kit=(New-Item -ItemType Directory -Path $Output).FullName
    $files=(New-Item -ItemType Directory -Path (Join-Path $kit 'payload')).FullName
    Copy-Item -LiteralPath $PSCommandPath -Destination $files
    for ($i=0;$i -lt $releases.Count;$i++) {
        $item=$releases[$i]
        $setup=Join-Path $item.root "bundle\nsis\Agent Desk_$($item.manifest.version)_x64-setup.exe"
        Copy-Item -LiteralPath $setup -Destination (Join-Path $files "setup-$i.exe")
        Copy-Item -LiteralPath (Join-Path $item.root 'agentdesk.exe') -Destination (Join-Path $files "cli-$i.exe")
    }
    $records=@($releases | ForEach-Object {$_.manifest})
    ConvertTo-Json -InputObject $records -Depth 4 | Set-Content -LiteralPath (Join-Path $files 'manifest.json') -Encoding ASCII
    ConvertTo-DeskSandboxXml $files | Set-Content -LiteralPath (Join-Path $kit 'AgentDeskTrial.wsb') -Encoding UTF8
    $records
}

function Invoke-DeskTrialCli {
    $response=& $cli --json --workspace trial @args
    if ($LASTEXITCODE) {throw 'CLI verification failed'}
    ($response -join "`n") | ConvertFrom-Json
}

function Test-DeskTrialCliUpgrade {
    $old=Get-DeskTrialRelease $BaselineRoot -IncludeCli
    $new=Get-DeskTrialRelease $CandidateRoot -IncludeCli
    Assert-DeskUpgrade $old $new
    $original=$env:AGENTDESK_DATA_DIR
    $scratch=Join-Path ([IO.Path]::GetTempPath()) ('desk-upgrade-'+[guid]::NewGuid().ToString('N'))
    $null=New-Item -ItemType Directory -Path $scratch
    try {
        $env:AGENTDESK_DATA_DIR=$scratch
        $runId=$null
        foreach ($root in $BaselineRoot,$CandidateRoot) {
            $release=if ($root -eq $BaselineRoot) {$old} else {$new}
            $cli=(Get-Item -LiteralPath (Join-Path $root 'agentdesk.exe')).FullName
            if ((Get-DeskTrialDigest $cli) -ne $release.cli) {throw 'CLI changed'}
            $health=Invoke-DeskTrialCli doctor
            if ($health.root -ne $scratch -or $health.version -ne $release.version -or $health.health -ne 'ok') {
                throw 'Mismatched CLI, data directory or database health'
            }
            if (!$runId) {
                $null=Invoke-DeskTrialCli demo init --template demo
                $runId=(Invoke-DeskTrialCli run start --task DEMO-1 --agent cpo --runtime demo --key lifecycle).id
                Assert-DeskTrialAttempt (Invoke-DeskTrialCli worker once) $runId
            }
            Assert-DeskTrialWorkspace (Invoke-DeskTrialCli action state) $runId
            $receipt=Invoke-DeskTrialCli run start --task DEMO-1 --agent cpo --runtime demo --key lifecycle
            if ($receipt.id -cne $runId) {throw 'Lost idempotency receipt'}
            Assert-DeskTrialWorkspace (Invoke-DeskTrialCli action state) $runId
        }
        "PASS CLI $($old.version) to $($new.version) with one pending review and stable receipt. No installation."
    } finally {
        $env:AGENTDESK_DATA_DIR=$original
    }
}
if ($RehearseCli) {Test-DeskTrialCliUpgrade; return}
if ($PSCmdlet.ParameterSetName -eq 'Checks') {Test-DeskTrialRules;return}
if ($Inspect) {Get-DeskTrialRelease $CandidateRoot | ConvertTo-Json;return}
if ($Prepare) {New-DeskTrialKit;return}

# All installer, uninstaller and desktop launches start below this guard. Identity,
# virtualization and mapped path come from the guest, never from parameters.
if (!$RunInSandbox -or [Environment]::OSVersion.Platform -ne 'Win32NT' -or ![Environment]::Is64BitProcess) {
    throw 'Windows Sandbox with 64-bit PowerShell is required'
}
$principal=[Security.Principal.WindowsIdentity]::GetCurrent()
$machine=Get-CimInstance -ClassName Win32_ComputerSystem
Assert-DeskTrialGuest $principal.Name $principal.User.Value $machine.Manufacturer $machine.Model $PSCommandPath
if ($env:AGENTDESK_DATA_DIR) {throw 'Use a fresh guest with the default application data path'}
$local=[Environment]::GetFolderPath('LocalApplicationData')
$appDir=Join-Path $local 'Agent Desk'
$app=Join-Path $appDir 'agentdesk-desktop.exe'
$uninstall=Join-Path $appDir 'uninstall.exe'
$dataRoot=Join-Path $local 'AgentDesk'
if ((Test-Path -LiteralPath $appDir) -or (Test-Path -LiteralPath $dataRoot) -or
    (Test-Path -LiteralPath $registration) -or (Get-Process -Name agentdesk-desktop -ErrorAction SilentlyContinue)) {
    throw 'Existing installation or data. Discard this guest.'
}
$webview=@(${env:ProgramFiles(x86)},$local) | ForEach-Object {
    Get-ChildItem -Path (Join-Path $_ 'Microsoft\EdgeWebView\Application\*\msedgewebview2.exe') -File -ErrorAction SilentlyContinue
}
if (!$webview) {throw 'WebView2 unavailable. No installation attempted.'}
$manifest=@(ConvertFrom-DeskTrialManifest (Get-Content -Raw -LiteralPath (Join-Path $guestRoot 'manifest.json')))
for ($i=0;$i -lt $manifest.Count;$i++) {
    $record=$manifest[$i]
    if ((Get-DeskTrialDigest (Join-Path $guestRoot "setup-$i.exe")) -ne $record.installer -or
        (Get-DeskTrialDigest (Join-Path $guestRoot "cli-$i.exe")) -ne $record.cli) {throw 'Artifact hash mismatch'}
}
$manifest | Format-List | Out-Host
if ((Read-Host 'Verify these hashes against the trusted release. Type SANDBOX to run the visible wizards') -cne 'SANDBOX') {
    throw 'Cancelled before installation'
}
function Get-DeskTrialData {
    $database=Join-Path $dataRoot 'desk.sqlite'
    $wal=if(Test-Path -LiteralPath "$database-wal"){Get-DeskTrialDigest "$database-wal"}else{'absent'}
    @{sentinel=Get-DeskTrialDigest (Join-Path $dataRoot 'preserve.local');database=Get-DeskTrialDigest $database;wal=$wal}
}
function Invoke-DeskTrialWizard([string]$File) {
    # Interactive installers are intentional. Never supply silent flags or
    # click the option to erase application data.
    $wizard=Start-Process -FilePath $File -PassThru
    if (!$wizard.WaitForExit(300000) -or $wizard.ExitCode -ne 0) {throw 'Wizard failed or timed out'}
}
function Test-DeskTrialWorkspace {
    Assert-DeskTrialWorkspace (Invoke-DeskTrialCli action state) $runId
}
function Test-DeskTrialWindow([string]$Phase) {
    $window=Start-Process -FilePath $app -PassThru
    $deadline=[DateTime]::UtcNow.AddSeconds(45)
    do {
        Start-Sleep -Milliseconds 250
        $window.Refresh()
        if ($window.HasExited) {throw "Unexpected exit in $Phase"}
        if ($window.MainWindowHandle -ne [IntPtr]::Zero -and $window.MainWindowTitle -eq 'Agent Desk') {break}
    } while ([DateTime]::UtcNow -lt $deadline)
    if ($window.MainWindowHandle -eq [IntPtr]::Zero -or $window.MainWindowTitle -ne 'Agent Desk') {throw 'No native window'}
    if ($Phase -ne 'First launch') {
        $deadline=[DateTime]::UtcNow.AddSeconds(15)
        do {
            $status=Invoke-DeskTrialCli worker status
            if ($status.broker_pid -eq $window.Id) {break}
            Start-Sleep -Milliseconds 250
        } while ([DateTime]::UtcNow -lt $deadline)
        if ($status.broker_pid -ne $window.Id) {throw 'The installed desktop did not serve the CLI request'}
        Test-DeskTrialWorkspace
    }
    $expected=if ($Phase -eq 'First launch') {'workspace setup screen'}else{'trial workspace and pending decision'}
    if ((Read-Host "$Phase - inspect the $expected. Choose Quit from the tray, then type PASS") -cne 'PASS') {
        throw 'Visual check failed'
    }
    if (!$window.WaitForExit(15000) -or $window.ExitCode -ne 0) {throw 'Explicit Quit failed'}
}
$runId=$null
for ($i=0;$i -lt $manifest.Count;$i++) {
    $record=$manifest[$i]
    $cli=Join-Path $guestRoot "cli-$i.exe"
    Write-Host "Install $($record.version) at the default location. Disable automatic launch on Finish."
    Invoke-DeskTrialWizard (Join-Path $guestRoot "setup-$i.exe")
    $registered=Get-ItemProperty -LiteralPath $registration
    Assert-DeskTrialRegistration $registered $record.version $appDir $uninstall
    if ((Get-DeskTrialDigest $app) -ne $record.desktop) {throw 'Installed binary mismatch'}
    $uninstallerHash=Get-DeskTrialDigest $uninstall
    if ($i -eq 0) {
        Test-DeskTrialWindow 'First launch'
        $null=Invoke-DeskTrialCli demo init --template demo
        $runId=(Invoke-DeskTrialCli run start --task DEMO-1 --agent cpo --runtime demo --key lifecycle).id
        if (!$runId) {throw 'Missing synthetic run receipt'}
        Assert-DeskTrialAttempt (Invoke-DeskTrialCli worker once) $runId
        [IO.File]::WriteAllText((Join-Path $dataRoot 'preserve.local'),[guid]::NewGuid().ToString())
        Test-DeskTrialWindow 'Relaunch'
    } else {
        Assert-DeskTrialData $saved (Get-DeskTrialData)
        Test-DeskTrialWindow 'Upgraded launch'
    }
    $saved=Get-DeskTrialData
}
if ((Get-DeskTrialDigest $uninstall) -ne $uninstallerHash) {throw 'Uninstaller changed'}
Write-Host 'Remove the app. Leave application data deletion unchecked.'
Invoke-DeskTrialWizard $uninstall
$deadline=[DateTime]::UtcNow.AddMinutes(3)
while ((Test-Path -LiteralPath $app) -or (Test-Path -LiteralPath $uninstall) -or (Test-Path -LiteralPath $registration)) {
    if ([DateTime]::UtcNow -gt $deadline) {throw 'Removal incomplete'}
    Start-Sleep -Milliseconds 500
}
Assert-DeskTrialData $saved (Get-DeskTrialData)
Test-DeskTrialWorkspace
if ((Invoke-DeskTrialCli doctor).health -ne 'ok') {throw 'Database integrity check failed'}
$upgrade=if ($manifest.Count -eq 2) {'passed'}else{'not exercised'}
[ordered]@{
    releases=$manifest
    install='passed'
    firstLaunch='operator confirmed'
    relaunch='operator confirmed and broker verified'
    upgrade=$upgrade
    removal='passed'
    dataPreserved=$true
} | ConvertTo-Json -Depth 5
