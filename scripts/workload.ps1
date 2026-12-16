# Run in a child pwsh. Uses synthetic data and a previously built CLI.
param([string]$Cli='target/debug/agentdesk.exe',[switch]$Desktop)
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
    if(Get-Process -Name agentdesk-desktop -ErrorAction SilentlyContinue){throw 'Quit Agent Desk before this isolated trial'}
    $app=Join-Path (Split-Path (Resolve-Path $Cli) -Parent) 'agentdesk-desktop.exe'
    if(!(Test-Path -LiteralPath $app -PathType Leaf)){throw 'Build the desktop and CLI in the same profile first'}
}
$null=Invoke-LoadCommand demo init
$before=Get-DeskBytes
$roles=@('co-ceo','cto','cpo','cmo','seo','reddit','x','email')
$requests=foreach($role in $roles){
    $null=Invoke-LoadCommand action task "id=work-$role" "title=Brief $role"
    $null=Invoke-LoadCommand action claim "task=work-$role" "agent=$role"
    Invoke-LoadCommand run start --task "work-$role" --agent $role --runtime demo --key "run-$role"
}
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
        if($null -eq $visible -and $hostProcess.MainWindowTitle -eq 'Agent Desk'){$visible=$watch.ElapsedMilliseconds}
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
            if(@($state.runs|Where-Object status -eq 'succeeded').Count -eq 7){break}
        }
        $peak=[Math]::Max([long]$peak,$hostProcess.PrivateMemorySize64)
        Start-Sleep -Milliseconds 150
    }while($watch.Elapsed.TotalSeconds -lt 60)
    if($null -eq $connected -or $null -eq $visible -or $snapshots.Count -lt 2 -or $hostProcess.HasExited){throw 'Missing desktop workload evidence'}
    Write-Host "Inspect the temporary workspace and use Quit to exit."
    $desktopSample=[pscustomobject]@{LaunchUtcMs=$launch;WindowObservedMs=$visible;BrokerObservedMs=$connected;BrokerPid=$hostProcess.Id;LogSamples=$samples;DistinctCounts=$snapshots.Count;MaxLogReadMs=$maxRead;PeakSampledHostPrivateBytes=$peak}
}else{
    1..7|ForEach-Object {
        $null=Invoke-LoadCommand worker once
        $null=Invoke-LoadCommand logs
    }
}
$elapsed=$watch.ElapsedMilliseconds
$state=Invoke-LoadCommand action state
if(@($state.runs|Where-Object status -eq 'cancelled').Count -ne 1 -or @($state.runs|Where-Object status -eq 'succeeded').Count -ne 7){throw 'unexpected outcome'}
$report=[ordered]@{Queue=8;Drafts=7;Events=$state.events.Count;CancelMs=$cancel;DispatchWithLogReadsMs=$elapsed;InitialBytes=$before;FinalBytes=Get-DeskBytes}
if($Desktop){$report.Desktop=$desktopSample}
$report | ConvertTo-Json
