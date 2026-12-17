# Use a child PowerShell and synthetic data only. The optional desktop
# trial leaves its window open for the operator to inspect and quit.
param([string]$Cli="target/debug/agentdesk.exe",[switch]$Desktop,[switch]$Portable)
$ErrorActionPreference="Stop"
$cli=(Resolve-Path -LiteralPath $Cli).Path
$app=Join-Path (Split-Path -Parent $cli) 'agentdesk-desktop.exe'
if($Desktop -and (!(Test-Path -LiteralPath $app) -or (Get-Process agentdesk-desktop -ErrorAction SilentlyContinue))){throw 'Build the desktop and quit existing instances first'}
$env:AGENTDESK_DATA_DIR=Join-Path ([IO.Path]::GetTempPath()) ("desk-companies-"+[guid]::NewGuid().ToString("N"))
function Invoke-SourceTrial([string]$Workspace,[string]$Action,[hashtable]$Fields=@{}) {
 $out=($Fields|ConvertTo-Json -Compress)| & $cli --json --workspace $Workspace --envelope action $Action --stdin
 if($LASTEXITCODE){throw "failed $Workspace $Action $out"}
 ($out|ConvertFrom-Json -Depth 40).result
}

$null=Invoke-SourceTrial practice init @{template="solo";seed="true"}
$fields=@{agent="cpo";task="DEMO-1";runtime="demo";key="practice-first"}
$one=Invoke-SourceTrial practice start $fields
$two=Invoke-SourceTrial practice start $fields
if(!$one.id -or $one.id -ne $two.id){throw "Duplicate run"}
if($Desktop){
 $trial=Start-Process -FilePath $app -PassThru
 $deadline=(Get-Date).AddSeconds(35)
 do{
   if($trial.HasExited){throw "Desktop exited"}
   Start-Sleep -Milliseconds 250
   $status=& $cli --workspace practice worker status | ConvertFrom-Json
   if($LASTEXITCODE){throw 'Status failed'}
   if($status.broker_pid -eq $trial.Id){
     $current=Invoke-SourceTrial practice state
     if($current.runs[0].decision -eq "pending"){break}
   }
 }while((Get-Date) -lt $deadline)
 if($status.broker_pid -ne $trial.Id -or $current.runs[0].decision -ne "pending"){throw "Desktop worker missing"}
 # Let the first workspace render before introducing earlier names.
 Start-Sleep -Seconds 2
}else{
 $done=& $cli --workspace practice worker once|ConvertFrom-Json
 if($LASTEXITCODE -or $done.id -ne $one.id){throw 'Offline worker failed'}
}
$null=Invoke-SourceTrial practice agent @{id="reports";kind="agent";name="Offline reports";manager="cpo";status="active";runtime="demo";skill="brief";role="Report analyst"}
$null=Invoke-SourceTrial practice permission @{scope="agent";id="reports";capability="Scheduled runs";allow="false";version="0"}
$null=Invoke-SourceTrial practice note @{id="private-demo";scope="private";source="trial";status="active";text="Marker for the first local workspace"}
$null=Invoke-SourceTrial peers init @{template="existing";seed="false"}
$definition=Invoke-SourceTrial practice export-template
if($definition.Contains("Marker for") -or $definition.Contains("Offline reports")){throw 'private template material'}
$null=Invoke-SourceTrial copied init @{definition=$definition;seed="false"}
$source=Invoke-SourceTrial practice state
$peer=Invoke-SourceTrial peers state
$copy=Invoke-SourceTrial copied state
if(@($source.agents|Where-Object kind -eq 'agent').Count -ne 9 -or @($source.agents|Where-Object manager -eq 'cpo').Count -ne 1 -or $source.policy.restrictions.Count -ne 1 -or $source.runs.Count -ne 1){throw 'source mismatch'}
foreach($other in $peer,$copy){
 if($other.notes.Count -or $other.runs.Count -or $other.policy.restrictions.Count -or @($other.schedules|Where-Object enabled).Count -or $other.connections.PSObject.Properties.Name -or $other.grants.PSObject.Properties.Name){throw 'isolation'}
}
if(@($peer.agents|Where-Object kind -eq 'agent').Count -ne 1 -or @($peer.agents|Where-Object kind -eq 'human').Count -lt 6 -or $copy.agents.Count -ne 10){throw 'template'}
if($Portable){
 $manual=@(
   @{id="source-analysis";title="Internal review";actor="reports"}
   @{id="owner-gate";title="Owner decision";actor="owner";gate=$true;after=@("source-analysis")}
 )
 $bound=@(
   @{id="source-draft";title="Original result";actor="cpo";automation="approved_run";task="DEMO-1";run=$one.id}
 )
 foreach($graph in @(@{name="Review original";steps=$manual},@{name="Check original";steps=$bound})){
   $null=Invoke-SourceTrial practice flow_create @{name=$graph.name;steps=(ConvertTo-Json -InputObject $graph.steps -Depth 8 -Compress)}
 }
 $portableText=Invoke-SourceTrial practice export-template @{workflows="true";restrictions="true"}
 $v2=$portableText | ConvertFrom-Json -Depth 40
 if($v2.version -ne 2 -or $v2.workflows.Count -ne 2 -or $v2.restrictions.Count -ne 1){throw 'Portable sections missing'}
 foreach($marker in @('source-analysis','Internal review','Owner decision','reports','DEMO-1',$one.id,'private-demo','Review original')){
   if($portableText.Contains($marker)){throw 'Source data in portable definition'}
 }
 $argsPreview=@{template='personal';definition=$portableText}
 $preview=Invoke-SourceTrial practice template-preview $argsPreview
 if($preview.workflows[0].status -ne 'draft' -or $preview.restrictions[0].id -ne 'seat-9'){throw 'Missing import preview'}
 if((Invoke-SourceTrial practice workspaces) -contains 'portable'){throw 'Preview persisted data'}
 $null=Invoke-SourceTrial portable init $argsPreview
 $target=Invoke-SourceTrial portable state
 if($target.tasks.Count -or $target.runs.Count -or $target.notes.Count -or $target.grants.PSObject.Properties.Name -or
   $target.schedules.Count -ne 22 -or @($target.schedules|Where-Object enabled).Count){throw 'Unexpected imported data'}
 $rule=$target.policy.restrictions[0]
 if($rule.id -ne 'seat-9' -or $rule.scope -ne 'agent' -or $rule.capability -ne 'Scheduled runs'){throw 'Wrong target for restriction'}
 $drafts=$target.board.flows
 if($drafts.Count -ne 2 -or $drafts[0].steps[0].actor -ne $rule.id -or !$drafts[0].steps[1].gate -or
   $drafts[0].steps[1].after[0] -ne 's1' -or $drafts[1].steps[0].automation -ne 'approved_run'){throw 'Workflow structure lost'}
 foreach($flow in $drafts){
   if($flow.status -ne 'draft' -or $flow.revision -ne 1){throw 'Imported workflow started'}
   foreach($step in $flow.steps){
     if($step.status -ne 'waiting' -or $step.task -or $step.run -or $step.evidence -or $step.recorded_by){throw 'Unexpected source evidence'}
   }
 }
 $brief=Invoke-SourceTrial portable brief
 if($brief.decision){throw 'Imported gate became actionable'}
 Write-Output 'PASS v2 preview, two draft workflows, cleared bindings and one remapped denial'

 $example=Get-Content -Raw -Encoding utf8 -LiteralPath (Join-Path $PSScriptRoot '../templates/research-review.json')
 $null=Invoke-SourceTrial research init @{definition=$example}
 $plan=($example|ConvertFrom-Json -Depth 30).workflows[0]
 $instance=Invoke-SourceTrial research flow_create @{name='New decision';steps=(ConvertTo-Json -InputObject $plan.steps -Depth 20 -Compress)}
 # Finish the parallel reviews in reverse order, then check the joined gate.
 foreach($n in 1,2,4,3){
   $instance=Invoke-SourceTrial research flow_advance @{id=$instance.id;revision=[string]$instance.revision;step="s$n";evidence="Example $n";decision="done"}
 }
 if((Invoke-SourceTrial research brief).decision -notmatch 'flow-2'){throw 'Missing owner gate'}
 $null=Invoke-SourceTrial research flow_advance @{id=$instance.id;revision=[string]$instance.revision;step="s5";evidence="Reviewed";decision="approve"}
 $review=Invoke-SourceTrial research state @{view='workflows'}
 if($review.board.flows[0].status -ne 'draft' -or $review.board.flows[1].status -ne 'completed' -or
   $review.board.flows[1].revision -ne 6){throw 'Source draft or local decision changed'}
 Write-Output 'PASS human-led example, parallel reviews, owner gate and preserved original draft'
}
foreach($s in $source,$peer,$copy){
 [pscustomobject]@{Workspace=$s.board.workspace;Agents=@($s.agents|Where-Object kind -eq 'agent').Count;Humans=@($s.agents|Where-Object kind -eq 'human').Count;Schedules=$s.schedules.Count;Notes=$s.notes.Count;Restrictions=$s.policy.restrictions.Count;Runs=$s.runs.Count}
}
if($source.notes.Count -ne 1 -or $source.runs[0].id -ne $one.id -or $source.runs[0].decision -ne "pending" -or $copy.schedules.Count -ne 22){throw "Unexpected content"}
if($Desktop){
 Write-Output "Temporary data: $env:AGENTDESK_DATA_DIR"
 Write-Output 'Expect practice to stay active. Inspect copied and peers in the switcher, then use Quit.'
}
Write-Output 'PASS request replay, ninth agent, private note, authority isolation, human-led workspace and copied schedules.'
