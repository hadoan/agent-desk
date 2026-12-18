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
$card=Invoke-DeskTest @common handoffs create --run $item.id --fingerprint $item.fingerprint --title 'Review in context'
if(!$card.id -or $card.status -ne 'pending' -or $card.run -ne $item.id){throw 'handoff source'}
$held=Invoke-DeskTest @common handoffs update --id $card.id --revision $card.revision --status hold --reason 'Check destination'
$cards=Invoke-DeskTest @common handoffs list --status hold
if($held.revision -ne 2 -or $cards.total -ne 1 -or $cards.items[0].id -ne $card.id){throw 'handoff queue'}
$browser=Invoke-DeskTest @common browser engine
if($browser.pinned){throw 'browser engine pinned in a fresh data directory'}
$shop=Invoke-DeskTest @common browser profile --name Shop --origins https://shop.example.com --account ada --check_url https://shop.example.com/whoami --check_pointer /account
$tabs=Invoke-DeskTest @common browser profiles
if($tabs.profiles.Count -ne 1 -or $tabs.profiles[0].id -ne $shop.id -or $tabs.profiles[0].live.open){throw 'browser profile'}
cargo run --locked -q -p agentdesk-cli -- @common browser open --profile $shop.id *> $null
if($LASTEXITCODE -eq 0){throw 'browser opened without a host or engine'}
$null=Invoke-DeskTest @common browser profile-remove --id $shop.id --revision $shop.revision --confirm $shop.id
if((Invoke-DeskTest @common handoffs list --status hold).total -ne 1){throw 'handoffs after browser'}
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
$newLimit = $active.limit + 2
$null=Invoke-DeskTest @common objective update --id $active.id --fingerprint $active.fingerprint --operation increase-limit --limit $newLimit --confirm increase-limit
$active=(Invoke-DeskTest @common objective list).objectives[0]
if($active.used -ne 1 -or $active.limit -ne $newLimit){throw 'objective limit increase'}
$null=Invoke-DeskTest @common action objective-update "id=$($active.id)" "fingerprint=$($active.fingerprint)" operation=record channel=reddit count=5 sample=40 'evidence=Offline fixture'
if((Invoke-DeskTest @common action objectives).objectives[0].status -ne 'achieved'){throw 'objective progress'}
$null=Invoke-DeskTest @common agent set --id planner --name Planner --manager owner --kind agent --status active --runtime manual --skills 'brief,engineering-delivery'
$null=Invoke-DeskTest @common task --id REVIEW --title 'Assess changes'
$null=Invoke-DeskTest @common claim --task REVIEW --agent planner
$methods=Invoke-DeskTest @common run preview --agent planner --task REVIEW
if(!$methods.input.Contains('Skills used:')){throw 'Agent choice missing'}
$scoped=Invoke-DeskTest @common run preview --agent planner --task REVIEW --skills engineering-delivery
if($methods.plan -eq $scoped.plan){throw 'Skill scope missing from plan'}
$multi=Invoke-DeskTest @common run start --agent planner --task REVIEW --runtime manual --key multi --plan $methods.plan
if((Invoke-DeskTest @common worker once).status -ne 'manual'){throw 'Multi-skill handoff'}
$null=Invoke-DeskTest @common result --id $multi.id --text 'Check the base revision' --skills engineering-delivery
$record=(Invoke-DeskTest @common state --view run --record $multi.id).runs[0]
if(!$record.skill_pins.brief -or !$record.skill_pins.'engineering-delivery' -or $record.used_skills[0] -ne 'engineering-delivery'){throw 'Run skill evidence'}
$null=Invoke-DeskTest @common agent set --id reader --name Reader --manager planner --kind agent --status active --runtime manual --skill brief
$nextGoal=@('title=Improve reviews','target=2','metric=cases','lead=planner',"due=$($board.sunday)",'limit=4','supervised=false')
$choicePlan=Invoke-DeskTest @common objective preview @nextGoal
$null=Invoke-DeskTest @common objective launch @nextGoal --fingerprint $choicePlan.fingerprint --confirm delegate
$null=Invoke-DeskTest @common worker once
$null=Invoke-DeskTest @common task --id EVIDENCE --title 'Compare coverage'
$aggregatePath=Join-Path $env:AGENTDESK_DATA_DIR 'synthetic.json'
[IO.File]::WriteAllText($aggregatePath,'{"accepted":4}')
$toolRecipe=@{metric="accepted";baseline=1;target=3;comparison="gte";tool=@{kind="measure";path=$aggregatePath;pointer="/accepted"}}|ConvertTo-Json -Compress -Depth 5
$null=Invoke-DeskTest @common harness grant --id measure --objective $choicePlan.id --agent reader --description 'Verify synthetic counts' --recipe $toolRecipe --confirm local --complete true
if((Invoke-DeskTest @common harness capabilities --agent reader).id -ne 'measure'){throw 'Missing measurement permission'}
$null=Invoke-DeskTest @common autonomy enable --agent reader --objective $choicePlan.id --limit 1 --confirm select
$null=Invoke-DeskTest @common worker once
$null=Invoke-DeskTest @common worker once
$choice=Invoke-DeskTest @common autonomy status
if($choice.state -ne 'choosing'){throw 'Missing task choice'}
$null=Invoke-DeskTest @common result --id $choice.selection --text '{"task":"EVIDENCE","reason":"Review gaps","messages":[{"to":"planner","text":"I will check coverage."}]}'
$null=Invoke-DeskTest @common worker once
$selected=Invoke-DeskTest @common autonomy status
if($selected.task -ne 'EVIDENCE' -or !$selected.run){throw 'Task not selected'}
$activity=((Invoke-DeskTest @common objective list).objectives | Where-Object id -eq $choicePlan.id).activity
if($activity.selection_runs -ne 1 -or $activity.work_runs -ne 1 -or $activity.work_tasks -ne 1 -or $activity.completed_tasks -ne 0){throw 'Selection counted as completed work'}
$message=Invoke-DeskTest @common message list --objective $choicePlan.id --agent planner
if($message.from -ne 'reader' -or $message.run -ne $choice.selection){throw 'Agent message missing'}
$null=Invoke-DeskTest @common message send --objective $choicePlan.id --from planner --to reader --reply $message.id --text 'Check the cutoff.'
$null=Invoke-DeskTest @common worker once
$null=Invoke-DeskTest @common result --id $selected.run --text '{"tool":"measure","hypothesis":"Higher acceptance"}'
$null=Invoke-DeskTest @common worker once
$proof=Invoke-DeskTest @common execution list --agent reader
if($proof.observed -ne '4' -or !$proof.completed -or $proof.status -ne 'passed'){throw 'Missing verified result'}
if((Invoke-DeskTest @common experiment results --id $proof.id).run -ne $selected.run){throw 'Wrong experiment run'}
$watched=Invoke-DeskTest @common objective watch --id $choicePlan.id
if($null -ne $watched.progress -or $watched.activity.completed_tasks -ne 1){throw 'Unexpected objective progress'}
$null=Invoke-DeskTest @common message send --objective $choicePlan.id --from owner --to team --text 'Agree the order of checks.'
$null=Invoke-DeskTest @common message send --objective $choicePlan.id --from planner --to team --plan true --text 'Reader measures first.'
if(((Invoke-DeskTest @common objective list).objectives | Where-Object id -eq $choicePlan.id).plan.text -ne 'Reader measures first.'){throw 'Team plan missing'}
$null=Invoke-DeskTest @common harness learn --id $proof.id --scope reader --confirm remember
$null=Invoke-DeskTest @common pause-all
'PASS doctor / templates / 3 calendar days / restart / replay / dispatch / approval / multi-skill selection / autonomous claims and messages / group chat plan / measured experiment / learning / pause'
