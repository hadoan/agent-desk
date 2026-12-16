# Run in a child pwsh. Uses synthetic data and a previously built CLI.
param(
    [string]$Cli='target/debug/agentdesk.exe',
    [switch]$Desktop,
    [ValidateRange(1,6)][int]$Rounds=1,
    [string]$DesktopExe
)
$ErrorActionPreference='Stop'
$env:AGENTDESK_DATA_DIR=Join-Path ([IO.Path]::GetTempPath()) ("desk-load-"+[guid]::NewGuid().ToString('N'))
function Invoke-LoadCommand {
    $json=& $Cli --workspace load --json @args
    if ($LASTEXITCODE) {throw "load command failed $args"}
    ($json -join "`n")|ConvertFrom-Json
}
function Get-DeskBytes {
    (Get-ChildItem -LiteralPath $env:AGENTDESK_DATA_DIR -File|Measure-Object -Property Length -Sum).Sum
}
if($Desktop) {
    $app=if($DesktopExe){(Resolve-Path -LiteralPath $DesktopExe).Path}else{
        Join-Path (Split-Path (Resolve-Path -LiteralPath $Cli) -Parent) 'agentdesk-desktop.exe'
    }
    if(!(Test-Path -LiteralPath $app -PathType Leaf) -or [IO.Path]::GetExtension($app) -ne '.exe'){throw 'Build the desktop first'}
    $processName=[IO.Path]::GetFileNameWithoutExtension($app)
    if(Get-Process -Name $processName -ErrorAction SilentlyContinue){throw 'Quit the selected Agent Desk build before this isolated trial'}
}
$null=Invoke-LoadCommand demo init
$before=Get-DeskBytes
$roles=@('co-ceo','cto','cpo','cmo','seo','reddit','x','email')
foreach($round in 1..$Rounds){
    foreach($role in $roles){
        $task="work-$role-$round"
        $null=Invoke-LoadCommand action task "id=$task" "title=Brief $role $round"
        $null=Invoke-LoadCommand action claim "task=$task" "agent=$role"
    }
}
# One active run per role, eight total. Wait for the previous batch to finish.
function Start-LoadRound([int]$Number) {
    foreach($role in $roles){
        Invoke-LoadCommand run start --task "work-$role-$Number" --agent $role --runtime demo --key "run-$role-$Number"
    }
}
$queuedRounds=1
$requests=Start-LoadRound $queuedRounds
$expected=$roles.Count*$Rounds-1
$watch=[Diagnostics.Stopwatch]::StartNew()
$null=Invoke-LoadCommand run cancel --id $requests[0].id
$cancel=$watch.ElapsedMilliseconds
$watch.Restart()
if($Desktop){
    $launch=[DateTimeOffset]::UtcNow.ToUnixTimeMilliseconds()
    $hostProcess=Start-Process -FilePath $app -PassThru
    $samples=0
    $maxRead=0
    $peak=0
    $visible=$null
    $connected=$null
    $snapshots=[Collections.Generic.HashSet[int]]::new()
    do {
        $hostProcess.Refresh()
        if($hostProcess.HasExited){throw 'Test desktop exited early'}
        if($null -eq $visible -and $hostProcess.MainWindowTitle -like 'Agent Desk*'){$visible=$watch.ElapsedMilliseconds}
        if($null -eq $connected){
            $status=Invoke-LoadCommand worker status
            if($status.broker_pid -eq $hostProcess.Id){$connected=$watch.ElapsedMilliseconds}
        }else{
            $timer=[Diagnostics.Stopwatch]::StartNew()
            $rows=@(Invoke-LoadCommand logs)
            $maxRead=[Math]::Max([long]$maxRead,$timer.ElapsedMilliseconds)
            if($rows.Count -gt 250){throw 'Log projection exceeded bound'}
            $null=$snapshots.Add($rows.Count)
            $samples++
            $state=Invoke-LoadCommand action state
            $completed=@($state.runs|Where-Object status -eq 'succeeded').Count
            if($completed -eq $expected){break}
            if($completed -eq ($roles.Count*$queuedRounds-1) -and $queuedRounds -lt $Rounds){
                $queuedRounds++
                $null=Start-LoadRound $queuedRounds
            }
        }
        $peak=[Math]::Max([long]$peak,$hostProcess.PrivateMemorySize64)
        Start-Sleep -Milliseconds 150
    }while($watch.Elapsed.TotalSeconds -lt (60*$Rounds))
    if($null -eq $connected -or $null -eq $visible -or $snapshots.Count -lt 2 -or $hostProcess.HasExited){throw 'Missing desktop workload evidence'}
    Write-Host "Inspect the temporary workspace and use Quit to exit."
    $desktopSample=[pscustomobject]@{LaunchUtcMs=$launch;WindowObservedMs=$visible;BrokerObservedMs=$connected;BrokerPid=$hostProcess.Id;LogSamples=$samples;DistinctCounts=$snapshots.Count;MaxLogReadMs=$maxRead;PeakSampledHostPrivateBytes=$peak}
}else{
    foreach($round in 1..$Rounds){
        if($round -gt 1){$null=Start-LoadRound $round}
        $jobs=if($round -eq 1){$roles.Count-1}else{$roles.Count}
        foreach($job in 1..$jobs){
            $null=Invoke-LoadCommand worker once
            $null=Invoke-LoadCommand logs
        }
    }
}
$elapsed=$watch.ElapsedMilliseconds
$state=Invoke-LoadCommand action state
if(@($state.runs|Where-Object status -eq 'cancelled').Count -ne 1 -or @($state.runs|Where-Object status -eq 'succeeded').Count -ne $expected){throw 'unexpected outcome'}
$report=[ordered]@{Queue=($expected+1);Drafts=$expected;Events=$state.events.Count;CancelMs=$cancel;DispatchWithLogReadsMs=$elapsed;InitialBytes=$before;FinalBytes=Get-DeskBytes}
if($Desktop){$report.Desktop=$desktopSample}
$report | ConvertTo-Json
