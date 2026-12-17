$ErrorActionPreference='Stop'
$env:AGENTDESK_DATA_DIR=Join-Path ([IO.Path]::GetTempPath()) ("Agent Desk Đ-"+[guid]::NewGuid().ToString('N'))
function Invoke-DeskTest {
    $out=cargo run --locked -q -p agentdesk-cli -- @args
    if ($LASTEXITCODE -ne 0) {throw "CLI failed $args"}
    ($out -join "`n") | ConvertFrom-Json
}
$doctor=Invoke-DeskTest doctor --json
if($doctor.health -ne 'ok'){throw 'health'}
$null=Invoke-DeskTest demo init --template solo --workspace demo
$common=@('--workspace','demo')
$people=Invoke-DeskTest @common agent list --json
if($people.Count -ne 9){throw 'agents'}
$null=Invoke-DeskTest @common skill list
foreach ($date in '2026-03-29','2026-10-25','2026-03-24') {
    $slots=Invoke-DeskTest @common schedule preview --date $date
    if ($slots.Count -ne 22 -or @($slots | Where-Object brief).Count -ne 1){throw 'schedule'}
}
$null=Invoke-DeskTest @common run preview --agent cpo --task DEMO-1
$start=@('run','start','--agent','cpo','--task','DEMO-1','--runtime','demo','--key','demo-1')
$r=Invoke-DeskTest @common @start
$second=Invoke-DeskTest @common @start
if(!$r.id -or $second.id -ne $r.id){throw 'replay'}
$done=Invoke-DeskTest @common worker once
if($done.status -ne 'succeeded'){throw 'dispatch'}
$usage=Invoke-DeskTest @common action usage-report group=provider days=30
if($usage.total.requests -ne 0 -or $null -ne $usage.total.estimated_usd){throw 'demo counted as paid usage'}
$inbox=Invoke-DeskTest @common inbox list
$item=$inbox.reviews[0]
$null=Invoke-DeskTest @common action decide "id=$($item.id)" "fingerprint=$($item.fingerprint)" decision=approved
$null=Invoke-DeskTest @common brief
$null=Invoke-DeskTest @common action agent id=planner name=Planner manager=owner kind=agent status=active runtime=manual skill=brief
$board=Invoke-DeskTest @common action objectives
$goal=@('title=Trial signups','target=5','metric=signups','base=visitors','lead=planner',"due=$($board.sunday)",'limit=1','supervised=false')
$plan=Invoke-DeskTest @common action objective-preview @goal
if($plan.steps.Count -ne 1 -or !$plan.steps[0].planning -or !$plan.fingerprint){throw 'objective preview'}
$null=Invoke-DeskTest @common action objective-launch @goal "fingerprint=$($plan.fingerprint)" confirm=delegate
$active=(Invoke-DeskTest @common action objectives).objectives[0]
if($active.used -ne 1 -or $active.status -ne 'active'){throw 'objective run limit'}
$null=Invoke-DeskTest @common action objective-update "id=$($active.id)" "fingerprint=$($active.fingerprint)" operation=record channel=reddit count=5 sample=40 'evidence=Offline fixture'
if((Invoke-DeskTest @common action objectives).objectives[0].status -ne 'achieved'){throw 'objective progress'}
$null=Invoke-DeskTest @common pause-all
'PASS doctor / templates / 3 calendar days / restart / replay / dispatch / approval / pause'
