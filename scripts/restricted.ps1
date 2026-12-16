# Run in a child PowerShell. Only synthetic input and the bundled source fixtures.
param([string]$Cli='target/debug/agentdesk.exe',[switch]$Desktop,[switch]$Native)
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
    rustc --edition=2024 examples/native/draft.rs -o $local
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
    if(!$Desktop -and $worker.ExitCode){throw 'Worker failed'}
}
