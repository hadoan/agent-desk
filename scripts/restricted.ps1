# Run in a child PowerShell. Only synthetic input and the bundled source fixtures.
param([string]$Cli='target/debug/agentdesk.exe',[switch]$Desktop,[switch]$Native,[switch]$ForceExit,[switch]$WaitForLease)
if($WaitForLease -and !$ForceExit){throw "WaitForLease requires ForceExit"}
if($ForceExit -and (!$Native -or $Desktop)){throw "ForceExit requires an isolated native headless worker"}
if($Desktop -and (Get-Process -Name agentdesk-desktop -ErrorAction SilentlyContinue)){throw 'Quit the existing desktop before the isolated launch'}
$ErrorActionPreference='Stop'
$env:AGENTDESK_DATA_DIR=Join-Path ([IO.Path]::GetTempPath()) ("desk-isolated-"+[guid]::NewGuid().ToString('N'))
function Invoke-DraftCommand {
    $out=& $Cli --workspace sample --json @args
    if($LASTEXITCODE){throw "CLI failed $args"}
    ($out -join "`n")|ConvertFrom-Json
}
$null=Invoke-DraftCommand demo init --template demo
$role=Invoke-DraftCommand agent list | Where-Object id -eq cpo
$role.runtime='manual'
$role | ConvertTo-Json -Compress | & $Cli --workspace sample action agent --stdin | Out-Null
if($LASTEXITCODE){throw 'Manual mode required'}
$bytes='0061736d0100000001060160017f017f030201000503010002071502066d656d6f727902000864726166745f763100000a120110004180800441002000fc0a000020000b'
$pin='d85620344aaf46af09c7574f939de8a743c2c390de7a05d2e02e3d233901a99b'
if($Native){
    $local=Join-Path $env:AGENTDESK_DATA_DIR 'test-draft.exe'
    $source=if($ForceExit){'crates/adapters/tests/fixtures/wait.rs'}else{'examples/native/draft.rs'}
    rustc --edition=2024 $source -o $local
    if($LASTEXITCODE){throw 'native example build failed'}
    $pin=(Get-FileHash -LiteralPath $local -Algorithm SHA256).Hash.ToLowerInvariant()
    $binary=Join-Path $env:AGENTDESK_DATA_DIR "native-sample-$pin.exe"
    Copy-Item -LiteralPath $local -Destination $binary
    $null=Invoke-DraftCommand action connect provider=native-v1 agent=cpo model=$pin confirm=pin-native
}else{
    $null=Invoke-DraftCommand action connect provider=wasm-v1 agent=cpo model=$pin confirm=pin-local
}
$id=(Invoke-DraftCommand run start --task DEMO-1 --agent cpo --runtime manual --key local).id
$null=Invoke-DraftCommand worker once
$worker=if($Desktop){
    $app=Join-Path (Split-Path (Resolve-Path $Cli) -Parent) 'agentdesk-desktop.exe'
    Start-Process -FilePath $app -PassThru
}else{
    Start-Process -FilePath $Cli -ArgumentList '--workspace','sample','worker','start' -WindowStyle Hidden -PassThru
}
try {
    for($i=0;$i -lt 50;$i++){
        Start-Sleep -Milliseconds 100
        $status=Invoke-DraftCommand worker status
        if($status.broker_pid -eq $worker.Id){break}
    }
    if($status.broker_pid -ne $worker.Id){throw "Unexpected broker $($status|ConvertTo-Json -Compress)"}
    $preview=Invoke-DraftCommand action supervised-preview id=$id
    if($preview.processing -ne 'local only'){throw 'unexpected endpoint'}
    $decision=@{id=$id;fingerprint=$preview.fingerprint;expires=$preview.expires;confirm='send-once';module=$bytes}
    $expected=$preview.input
    if($Native){
        $decision.Remove('module')
        $expected='Local fixture accepted a version 1 handoff.'
    }
    $decision | ConvertTo-Json -Compress | & $Cli --workspace sample action supervise --stdin | Out-Null
    if($LASTEXITCODE){throw 'Dispatch failed'}
    if($ForceExit){
        $folder=Join-Path $env:AGENTDESK_DATA_DIR 'native-runs'
        $guest=$null
        for($i=0;$i -lt 80;$i++){
            Start-Sleep -Milliseconds 75
            $stage=Get-ChildItem -LiteralPath $folder -Directory -ErrorAction SilentlyContinue|Where-Object Name -Match '^[0-9a-f]{32}$'
            if(!$stage){continue}
            $exe=Join-Path $stage.FullName 'provider.exe'
            $guest=Get-Process -Name provider -ErrorAction SilentlyContinue|Where-Object Path -EQ $exe
            if($guest){break}
        }
        if(!$guest -or $guest.Count -ne 1){throw "Missing isolated child at $folder"}
        $profile=Join-Path $env:LOCALAPPDATA ("Packages\AgentDesk.Run."+$stage.Name)
        $live=(Invoke-DraftCommand doctor).native_cleanup.current
        if($live.busy -ne 1 -or $guest.HasExited -or !(Test-Path -LiteralPath $profile)){throw "Active lease missing $profile"}
        # Kill only the worker this script started and verified by broker PID.
        $worker.Kill()
        if(!$worker.WaitForExit(5000) -or !$guest.WaitForExit(5000)){throw 'Job survived broker death'}
        if(!(Test-Path -LiteralPath $exe) -or !(Test-Path -LiteralPath $profile)){throw 'Missing crash artifacts'}
        $report=(Invoke-DraftCommand doctor).native_cleanup
        if($report.startup.recovered -ne 1 -or $report.current.pending -ne 0 -or (Test-Path -LiteralPath $profile) -or @(Get-ChildItem -LiteralPath $folder -Force).Count){throw "Recovery failed $folder $($report|ConvertTo-Json -Compress)"}
        $again=(Invoke-DraftCommand doctor).native_cleanup.startup
        if($again.recovered -or $again.pending){throw 'Repeated cleanup'}
        $state=Invoke-DraftCommand action state
        if($state.runs.Count -ne 1 -or $state.runs[0].attempt -ne 2){throw 'Unexpected replay'}
        if($WaitForLease){
            $deadline=[DateTime]::UtcNow.AddSeconds(125)
            while([DateTime]::UtcNow -lt $deadline){
                $outcome=Invoke-DraftCommand worker once
                if($outcome -eq 'failed'){break}
                if($outcome -ne 'idle'){throw 'Unexpected dispatch before expiry'}
                Start-Sleep -Seconds 3
            }
            $settled=Invoke-DraftCommand action state
            if($settled.runs.Count -ne 1 -or $settled.runs[0].attempt -ne 2 -or $settled.runs[0].status -ne 'failed' -or $settled.transmissions.$id.outcome -ne 'interrupted locally'){throw 'Interrupted attempt not fenced'}
            if((Invoke-DraftCommand worker once) -ne 'idle'){throw 'Unexpected retry'}
            Write-Output 'PASS expired attempt / no replay'
        }
        Write-Output 'PASS live lease / forced worker exit / job death / profile and stage recovery / idempotent restart'
        return
    }
    for($i=0;$i -lt 50;$i++){
        Start-Sleep -Milliseconds 100
        $run=(Invoke-DraftCommand action state).runs[0]
        if($run.status -ne 'supervising'){break}
    }
    if($run.status -ne 'succeeded' -or $run.decision -ne 'pending' -or $run.text -cne $expected){throw 'Draft mismatch'}
    [pscustomobject]@{Broker=$worker.Id;Provider=$preview.provider;Draft=$run.status;Review=$run.decision}
} finally {
    if($Desktop){
        Write-Host "Inspect the temporary workspace and use Quit to exit."
    }elseif(!$worker.HasExited){
        $null=Invoke-DraftCommand worker stop
        if(!$worker.WaitForExit(7000)){throw 'Headless stop failed'}
    }
    if(!$Desktop -and !$ForceExit -and $worker.ExitCode){throw 'Worker failed'}
}
