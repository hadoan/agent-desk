# Run in a child pwsh. Exercise public CLI responses without touching user data.
param([string]$Cli='target/debug/agentdesk.exe')
$ErrorActionPreference='Stop'
$env:AGENTDESK_DATA_DIR=Join-Path ([IO.Path]::GetTempPath()) ("desk-replies-"+[guid]::NewGuid().ToString('N'))
$refs=[Collections.Generic.HashSet[guid]]::new()

function Invoke-ReplyCheck([string]$Action,[hashtable]$Fields=@{},[string]$Failure='') {
    $PSNativeCommandUseErrorActionPreference=$false
    $data=$Fields | ConvertTo-Json -Compress
    $raw=$data | & $Cli --workspace replies --json --envelope action $Action --stdin 2>&1
    $exitCode=$LASTEXITCODE
    $body=($raw -join "`n") | ConvertFrom-Json
    if($body.version -ne 1 -or !$refs.Add([guid]::ParseExact($body.correlation,'D'))){
        throw "Invalid version or reused correlation on $Action"
    }
    $keys=($body.PSObject.Properties.Name | Sort-Object) -join ','
    if($Failure){
        if($exitCode -ne 1 -or $body.code -cne $Failure -or !$body.message -or
            $keys -cne 'code,correlation,message,version' -or ($raw -join '').Contains('private-marker')){
            throw "Unexpected error contract on $Action"
        }
        return
    }
    if($exitCode -ne 0 -or $body.action -cne $Action -or $keys -cne 'action,correlation,result,version'){
        throw "Unexpected result on $Action ($($body.code))"
    }
    $body.result
}

# Public test vector in docs/publishers.md. No signing key is needed.
$key='e3c5ed598a0078da8de942d188adee1e1b09d7a9ce15a4932d87541828197183'
$manifest=@{
    schema=1
    publisher='demo-press'
    version='1.2.3'
    name='proof'
    digest='175c14589afb8f0bac5a5e3c54e8179dcd5abc59b4fa632a31a9c7b66d98ce6f'
    signature='d1035fdf84ac970df63c6cc4d1388c12576adabe2e609ab1af8b2bae806db1e3547d76252eeb19f54c294862c61bc1ddab4bdb4404814512127fe021fe4c1e04'
}
if((Invoke-ReplyCheck doctor).health -cne 'ok'){throw 'Unhealthy temporary root'}
if(!(Invoke-ReplyCheck init @{template='blank'}).ok){throw 'Missing acknowledgement'}
Invoke-ReplyCheck state @{actor='private-marker'} invalid_fields
Invoke-ReplyCheck next @{id='private-marker'} not_found
$null=Invoke-ReplyCheck skill @{id='source';text="---`nname: proof`ndescription: Check evidence.`n---`nRead the notes.`n"}
$null=Invoke-ReplyCheck review-skill @{id='source';digest=$manifest.digest}
$export=Invoke-ReplyCheck export-skill @{id='source';digest=$manifest.digest}
if($export.source_digest -cne $manifest.digest -or $export.files.'SKILL.md' -cnotmatch 'Read the notes'){throw 'Wrong skill revision'}
Invoke-ReplyCheck export-skill @{id='source';digest=('0'*64)} refresh_required
$file=Invoke-ReplyCheck archive-skill @{id='source';digest=$manifest.digest;parent=$env:AGENTDESK_DATA_DIR}
$check=@{archive=$file.path;manifest=($manifest | ConvertTo-Json -Compress);public_key=$key}
$proof=Invoke-ReplyCheck verify-publisher $check
if($proof.digest -cne $manifest.digest -or $proof.publisher -cne $manifest.publisher -or
    $proof.key_fingerprint -cne '23d6e04f25ecc68e2ac5ea114957f44552fdf0bf93dd7e618187490c65ae6c33'){
    throw 'Wrong proof'
}
$check.manifest=$check.manifest.Replace('demo-press','private-marker')
Invoke-ReplyCheck verify-publisher $check invalid_publisher
$check.manifest=$manifest | ConvertTo-Json -Compress
$policy=Invoke-ReplyCheck publisher-keys
if($policy.revision -ne 0){throw 'Unexpected trust policy in a fresh workspace'}
$trust=$check+@{publisher=$proof.publisher;confirm='replies';revision='0';fingerprint=$proof.key_fingerprint}
$null=Invoke-ReplyCheck trust-publisher $trust
Invoke-ReplyCheck skill @{id='unsigned';archive=$file.path;expected_digest=$proof.digest} denied
$signed=$check+@{id='checked';expected_digest=$proof.digest}
$null=Invoke-ReplyCheck skill $signed
$null=Invoke-ReplyCheck revoke-publisher @{fingerprint=$proof.key_fingerprint;revision='1';confirm='replies'}
Invoke-ReplyCheck verify-publisher $check denied
$signed.id='after-revocation'
Invoke-ReplyCheck skill $signed denied
$policy=Invoke-ReplyCheck publisher-keys
if($policy.revision -ne 2 -or $policy.revoked.Count -ne 1 -or $policy.revoked[0] -cne $proof.key_fingerprint){throw 'Missing revocation'}
$state=Invoke-ReplyCheck state
if($state.skills.Count -ne 2 -or $state.skills[1].reviewed -or $state.skills[1].digest -cne $proof.digest -or $state.runs.Count){
    throw 'Verification must not grant approval or start work'
}
$package=$state.manifests.($manifest.digest)
if($package.sources.source.trust -cne 'unreviewed' -or
   $package.sources.checked.origin.archive -cne $file.path -or $package.origin.archive){
    throw 'Package provenance crossed skill identities'
}
$first=Invoke-ReplyCheck state @{page_size='1'}
if($first.page.index -ne 0 -or !$first.page.next -or $first.page.unchanged -or $first.page.workspace -cne 'replies'){throw 'Invalid first page'}
$second=Invoke-ReplyCheck state @{page_size='1';cursor=$first.page.next}
if($second.page.index -ne 1 -or $second.page.token -cne $first.page.token){throw 'Invalid continuation'}
$poll=Invoke-ReplyCheck state @{page_size='1';known=$first.page.token}
if(!$poll.page.unchanged -or $poll.skills.Count -or $poll.agents.Count){throw 'Unchanged projection resent'}
Invoke-ReplyCheck state @{page_size='0'} invalid_fields
$null=Invoke-ReplyCheck note @{id='source';text='hello';status='active';source='fixture';scope='private'}
Invoke-ReplyCheck state @{page_size='1';cursor=$first.page.next} refresh_required
$overview=Invoke-ReplyCheck state @{view='overview'}
$token=$overview.window.token
if(!$token -or $overview.window.scope -ne 'overview' -or $overview.notes.Count){throw 'Invalid overview'}
$matchesFound=Invoke-ReplyCheck state @{view='search';query='HeLLo';known=$token}
if($matchesFound.window.total -ne 1 -or $matchesFound.notes[0].id -cne 'source'){throw 'Indexed search mismatch'}
$record=Invoke-ReplyCheck state @{view='note';record='source';known=$token}
if($record.notes[0].text -cne 'hello'){throw 'Incorrect record'}
Invoke-ReplyCheck state @{view='memory';offset='-1'} invalid_fields
Invoke-ReplyCheck state @{view='search';known='older'} refresh_required
$null=Invoke-ReplyCheck agent @{id="cpo";name="Product";kind="agent";status="active";runtime="demo"}
$null=Invoke-ReplyCheck task @{id='chain';title='Review';criteria='One sample'}
$transfer=@{task='chain';agent='cpo';previous='';text='Verify the example';evidence='Sample A'}
$null=Invoke-ReplyCheck handoff $transfer
Invoke-ReplyCheck handoff $transfer refresh_required
$task=Invoke-ReplyCheck state @{view='task';record='chain'}
$message=$task.messages[0]
if($message.sender -cne 'owner' -or $message.correlation -cne $message.id -or
   $message.criteria -cne 'One sample' -or $message.evidence -cne 'Sample A'){throw 'Missing custody record'}
$summary=Invoke-ReplyCheck brief
if(!$summary.decision.Contains($message.id)){throw 'Missing handoff reference'}
$null=Invoke-ReplyCheck ack @{id=$message.id}
$followup=Invoke-ReplyCheck brief
if($followup.decision){throw 'Acknowledged message remained in the brief'}
Invoke-ReplyCheck draft-history @{id='private-marker';fingerprint='unknown'} not_found
$null=Invoke-ReplyCheck spend-config @{currency="EUR";monthly="2000";per_run="100"}
$hold=Invoke-ReplyCheck spend-reserve @{currency="EUR";agent="cpo";run="trial-1";bound="99"}
$statement=@{workspace="replies";currency="EUR";rows=@(@{run="trial-1";reference="fixture-1";agent="cpo";month=$hold.month;actual="84"})}|ConvertTo-Json -Depth 4 -Compress
$review=Invoke-ReplyCheck spend-preview @{statement=$statement}
if($review.total -cne "84" -or $review.rows[0].already_matched -or $review.fingerprint.Length -ne 64){throw "Unexpected preview"}
$approval=@{statement=$statement;fingerprint=$review.fingerprint;confirm="replies"}
$null=Invoke-ReplyCheck spend-reconcile $approval
Invoke-ReplyCheck spend-reconcile $approval refresh_required
$matched=Invoke-ReplyCheck spend-preview @{statement=$statement}
if(!$matched.rows[0].already_matched){throw 'Missing statement evidence'}
$charge=Invoke-ReplyCheck spend-entry @{run="trial-1"}
if($charge.actual -cne "84" -or $charge.status -cne "settled"){throw 'Settlement mismatch'}
"PASS $($refs.Count) versioned CLI replies / typed failures / publisher proof / separate unapproved import / statement review"
