#requires -Version 7.2
# Run in a child pwsh process. No real data, profiles or browser activity.
param([string]$CliPath = '.\target\debug\agentdesk.exe')
$ErrorActionPreference='Stop'
function Test-HandoffCase([string]$body, [string]$destination) {
    $env:AGENTDESK_DATA_DIR=Join-Path $env:TEMP ("desk-social-lab-"+[guid]::NewGuid().ToString("N"))
    $cli=(Resolve-Path $CliPath).Path
    function Invoke-LabDesk {
        $out=& $cli --workspace lab @args
        if($LASTEXITCODE){throw "Lab action failed"}
        ($out -join "`n")|ConvertFrom-Json -Depth 80
    }
    $null=Invoke-LabDesk action init template=solo seed=false
    $null=Invoke-LabDesk agent set --id manager --name Lead --kind agent --status active --manager owner --runtime manual --skill brief
    $env:LOCALAPPDATA=Join-Path $env:AGENTDESK_DATA_DIR 'testhome'
    $root=Join-Path $env:LOCALAPPDATA 'AgentDesk\lab-tools\social-handoff'
    $null=New-Item $root -ItemType Directory -Force
    $method='social-computer-handoff'
    $null=Invoke-LabDesk action skill "id=$method" "text=---`nname: social-computer-handoff`ndescription: Check evidence.`n---`nRead the notes.`n"
    $digest=((Invoke-LabDesk state).skills|Where-Object id -eq $method).digest
    $null=Invoke-LabDesk action review-skill "id=$method" "digest=$digest"
    $null=Invoke-LabDesk agent set --id reviewer --name Reviewer --kind agent --manager manager --runtime manual --skills "brief,social-computer-handoff" --status active
    $until=(Invoke-LabDesk objective list).sunday
    $fields=@('title=Check local previews','lead=manager','metric=signups','target=5','limit=10',"due=$until",'supervised=false')
    $plan=Invoke-LabDesk objective preview @fields
    $null=Invoke-LabDesk objective launch @fields --fingerprint $plan.fingerprint --confirm delegate
    $null=Invoke-LabDesk worker once
    $null=Invoke-LabDesk task --id SOCIAL --title 'Prepare a marketing handoff'
    $null=Invoke-LabDesk autonomy enable --agent reviewer --limit 2 --objective $plan.id --confirm select
    $null=Invoke-LabDesk worker once
    $null=Invoke-LabDesk worker once
    $choice=(Invoke-LabDesk autonomy status).selection
    $null=Invoke-LabDesk result --id $choice --text '{"task":"SOCIAL","reason":"Review a local social handoff"}'
    $null=Invoke-LabDesk worker once
    $null=Invoke-LabDesk worker once
    $work=(Invoke-LabDesk autonomy status).run


    $null=Invoke-LabDesk result --id $work --text $body --skills social-computer-handoff
    $conf=@{workspace='lab';objective=$plan.id;profile='Profile 2';label='Demo';participants=@('reviewer');until=[DateTimeOffset]::UtcNow.AddHours(1).ToUnixTimeSeconds();agentdesk=$cli;digest=(Get-FileHash $cli).Hash;skillDigest=$digest}
    [IO.File]::WriteAllText("$root\binding.json",($conf|ConvertTo-Json -Depth 6))

    $listed = & .\crates\adapters\social-handoff.ps1 -Workspace lab -List | ConvertFrom-Json
    if ($listed.id -ne $work) {throw 'Queue mismatch'}
    $inbox = & .\crates\adapters\social-handoff.ps1 -Workspace lab -Inbox | ConvertFrom-Json
    if ($inbox.queued -or (Invoke-LabDesk handoffs list).total) {throw 'Default preview created a card'}
    $queue = & .\crates\adapters\social-handoff.ps1 -Workspace lab -Inbox -QueueRepliesFor reddit | ConvertFrom-Json
    $cards = Invoke-LabDesk handoffs list
    if ($destination -eq 'https://www.reddit.com/r/test/comments/abc/') {
        $card = $cards.items[0]
        if ($queue.queued -ne 1 -or $cards.total -ne 1 -or $card.run -ne $work -or
            $card.status -ne 'pending' -or $card.destination -cne $destination -or
            $card.text -cne 'Test <script>' -or $card.reference -cne 'https://www.reddit.com/r/test/about/rules/') {throw 'Reply did not reach Handoffs'}
        $null = Invoke-LabDesk handoffs update --id $card.id --revision 1 --status skipped --reason 'Already handled'
        $retry = & .\crates\adapters\social-handoff.ps1 -Workspace lab -Inbox -QueueRepliesFor reddit | ConvertFrom-Json
        $saved = Invoke-LabDesk handoffs list
        if ($retry.queued -or $saved.total -ne 1 -or $saved.items[0].status -ne 'skipped') {throw 'Re-import changed a decision'}
    } elseif ($queue.queued -or $cards.total) {throw 'Wrong channel, action or invalid destination imported'}
    $html = [IO.File]::ReadAllText($inbox.path)
    if ($html.Contains('Test <script>') -or $html.Contains('<!--DATA-->')) {throw 'Unsafe inbox'}
    if ($destination) {
        if ($inbox.ready -ne 1 -or $inbox.held -ne 0 -or !$html.Contains($work)) {throw 'Missing inbox entry'}
    } elseif ($inbox.ready -ne 0 -or $inbox.held -ne 1 -or $html.Contains($work)) {throw 'Invalid inbox entry'}
    $failure=$null
    try {
        $preview=& .\crates\adapters\social-handoff.ps1 -Workspace lab -Run $work|ConvertFrom-Json
    } catch { $failure=$_ }
    if (!$destination) {
        if (!$failure -or (Test-Path "$root\$work.html")) {throw 'Unsafe request accepted'}
        return
    }
    if ($failure) {throw $failure}
    $html=[IO.File]::ReadAllText($preview.path)
    if($preview.status -ne 'preview' -or $html.Contains('<script>') -or !$html.Contains($destination) -or !$html.Contains('&lt;script&gt;')){throw 'Wrong preview'}
    $conf.skillDigest='wrong'
    [IO.File]::WriteAllText("$root\binding.json",($conf|ConvertTo-Json -Depth 6))
    $queue=& .\crates\adapters\social-handoff.ps1 -Workspace lab -List
    if($queue -ne '[]'){throw 'Changed skill still eligible'}
}

Test-HandoffCase '{"text":"Test <script> and &","channel":"reddit","target":"r/example","action":"post","title":"Only a test"}' 'https://www.reddit.com/r/example/submit'
$request='{"text":"Test <script>","channel":"x","action":"search","target":""}'
$fenced='\n```json\n'+$request+'\n```\n'
$fenced=$fenced.Replace('\n',[Environment]::NewLine)
Test-HandoffCase ("Notes"+$fenced+"End") 'https://x.com/search?q=Test%20%3Cscript%3E'
Test-HandoffCase ("Notes"+[Environment]::NewLine+$request+[Environment]::NewLine+"End") 'https://x.com/search?q=Test%20%3Cscript%3E'
Test-HandoffCase ("Notes"+[Environment]::NewLine+'{"text":"Test <script>","channel":"x","action":"post","target":""}') ''
Test-HandoffCase ($fenced+$fenced) ''
Test-HandoffCase '{"text":"Test <script>","channel":"x","action":"reply","target":"https://x.com/example/status/123"}' 'https://x.com/example/status/123'
Test-HandoffCase '{"text":"Test <script>","channel":"reddit","action":"reply","target":"https://www.reddit.com/r/test/comments/abc/"}' 'https://www.reddit.com/r/test/comments/abc/'
Test-HandoffCase '{"text":"Invalid link","channel":"reddit","action":"reply","target":"https://www.reddit.com.example.org/r/test/comments/abc/"}' ''
'PASS local queue, Reddit and X previews, escaping, drift, ambiguous input and invalid target'
