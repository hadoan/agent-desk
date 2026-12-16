# Run in a child pwsh. Uses synthetic data and a previously built CLI.
param([string]$Cli='target/debug/agentdesk.exe')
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
1..7|ForEach-Object {
    $null=Invoke-LoadCommand worker once
    $null=Invoke-LoadCommand logs
}
$elapsed=$watch.ElapsedMilliseconds
$state=Invoke-LoadCommand action state
if(@($state.runs|Where-Object status -eq 'cancelled').Count -ne 1 -or @($state.runs|Where-Object status -eq 'succeeded').Count -ne 7){throw 'unexpected outcome'}
[pscustomobject]@{Queue=8;Drafts=7;Events=$state.events.Count;CancelMs=$cancel;DispatchWithLogReadsMs=$elapsed;InitialBytes=$before;FinalBytes=Get-DeskBytes} | ConvertTo-Json
