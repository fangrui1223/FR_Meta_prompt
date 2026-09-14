[CmdletBinding()]
param([string]$RepositoryRoot='')
if([string]::IsNullOrWhiteSpace($RepositoryRoot)){$RepositoryRoot=Split-Path -Parent (Split-Path -Parent $PSScriptRoot)}
. (Join-Path $PSScriptRoot 'BatchPlanner.Core.ps1')
$count=0
function Check([bool]$Condition,[string]$Label){ Assert-BP $Condition $Label; $script:count++ }
function Reject([scriptblock]$Action,[string]$Pattern){
    $message=$null
    try { $null=& $Action } catch { $message=$_.Exception.Message }
    Check ($null -ne $message -and $message -match $Pattern) "Expected rejection '$Pattern', received '$message'"
}
$package=Get-BPPackage $RepositoryRoot 'MP-ECOM-TOPS-001' '8.0.0'
$fit='FIT-TOPS-BASE-001@1.0.0'
$eligible=@('joint_ht','back_b','front_f' | ForEach-Object {$package.Rotation.pools.$_.members})
$q=Get-BPQueues $package 'V28'
Check ($q.joint_ht.initial[0] -ceq 'P18' -and $q.back_b.initial[0] -ceq 'B02' -and $q.front_f.initial[0] -ceq 'P31') 'Known V28 candidate sequence'
foreach($code in $package.Rotation.codes){
    $q=Get-BPQueues $package $code
    foreach($key in @('joint_ht','back_b','front_f')){
        Check ((@($q.$key.initial | Sort-Object -Unique) -join ',') -ceq (@($package.Rotation.pools.$key.members | Sort-Object) -join ',')) "Complete fallback pool $code/$key"
    }
    foreach($lang in @('zh-CN','en-US')){
        $r=Get-BPRender $package $fit $code $lang
        Check ($r.Text.Contains("BATCH_VARIATION_CODE: $code") -and $r.Text.Contains("FIT_REFERENCE: $fit")) "Resolved batch selection $code/$lang"
        Check ($r.Text -notmatch '(?i)\b3\s*[:：]\s*4\b|\b\d{3,5}\s*[x×]\s*\d{3,5}\b|\b(?:4k|8k)\b') "No canvas size $code/$lang"
        Check ($r.Text.Contains('1:7.5') -and $r.Text.Contains('4:6')) "Preserve body ratios $code/$lang"
    }
    $plan=@(Find-BPPlan $package $code $eligible)
    Check ($plan.Count -eq 9 -and @($plan | Sort-Object -Unique).Count -eq 9) "Nine distinct feasible actions $code"
    foreach($pair in @(@('hair_touch',2),@('locomotion',1),@('two_hand_waist_or_hip',2))){ Check (@($plan | Where-Object {$package.Conditions[$_].($pair[0])}).Count -le $pair[1]) "Batch quota $code/$($pair[0])" }
    Check (-not ($package.Conditions[$plan[5]].native_framing -eq 'full_body' -and $package.Conditions[$plan[6]].native_framing -eq 'full_body')) "Back detail coverage $code"
}
$skipped=@(Find-BPPlan $package 'V01' @($eligible | Where-Object {$_ -notin @('B01','P05')}))
Check ($skipped[5] -ceq 'B02' -and $skipped[6] -ceq 'B05') '07 follows actually selected 06 after fallback'
Check ($skipped[7] -ceq 'P25' -and $skipped[8] -ceq 'P30') '09 follows actually selected 08 after fallback'
Check (@(Find-BPPlan $package 'V01' @('P01','B01')).Count -eq 0) 'Infeasible pool returns no plan'
# A real backtracking case: later two hair-touch B cards force the H/T search
# to skip its earlier hair-touch choice instead of returning a broken batch.
$subset=@('P01','P02','P03','P06','P07','P10','B06','B07','P25','P31')
$backtracked=@(Find-BPPlan $package 'V01' $subset)
Check ($backtracked.Count -eq 9 -and $backtracked -notcontains 'P03') 'Backtrack for later mandatory quota consumption'
foreach($code in @('V00','V29','v01','V1','V01;bad')){Reject {Get-BPQueues $package $code} 'V01 through V28'}
Reject {Get-BPRender $package 'FIT-TOPS-LOOSE-001@0.1.0' 'V01' 'zh-CN'} 'not locked'
Reject {Resolve-BPPath $RepositoryRoot '../outside'} 'Unsafe'
Reject {Get-BPRender $package $fit 'V01' 'fr-FR'} 'Language'

# Negative integration checks use a private fixture, never mutate source/history.
$fixture=Join-Path $RepositoryRoot ('.fr-meta-prompt/tops8-test-'+[Guid]::NewGuid().ToString('N'))
[IO.Directory]::CreateDirectory($fixture)|Out-Null
$versionRelative='prompts/MP-ECOM-TOPS-001/versions/8.0.0'
foreach($entry in $package.InputHashes.Keys){
    $source=Resolve-BPPath $RepositoryRoot $entry -MustExist
    $destination=Resolve-BPPath $fixture $entry
    [IO.Directory]::CreateDirectory((Split-Path -Parent $destination))|Out-Null
    [IO.File]::Copy($source,$destination)
}
foreach($name in @('manifest.json','prompt.zh-CN.md','prompt.en-US.md')){
    [IO.File]::Copy((Join-Path $package.VersionRoot $name),(Join-Path $fixture "$versionRelative/$name"))
}
Write-BPJson (Join-Path $fixture 'registry.json') @{prompt_families=@(@{prompt_id='MP-ECOM-TOPS-001';versions=@(@{version='8.0.0';manifest="$versionRelative/manifest.json"})})}
function MutateCheck([string]$Relative,[scriptblock]$Mutation,[string]$Pattern){
    $path=Resolve-BPPath $fixture $Relative -MustExist;$before=[IO.File]::ReadAllBytes($path)
    try { & $Mutation $path; Reject {Get-BPPackage $fixture 'MP-ECOM-TOPS-001' '8.0.0'} $Pattern }
    finally {[IO.File]::WriteAllBytes($path,$before)}
}
MutateCheck "$versionRelative/prompt.zh-CN.md" {param($p) [IO.File]::AppendAllText($p,'drift')} 'edited directly'
MutateCheck "$versionRelative/source/modules/en-US/30-product-structure.md" {param($p) [IO.File]::AppendAllText($p,'drift')} 'review is stale'
MutateCheck $package.Fits.cards[0].path {param($p) [IO.File]::AppendAllText($p,' ')} 'Locked resource changed'
MutateCheck "$versionRelative/source/data/variation-rotation.json" {param($p) $j=Read-BPJson $p;$j.pools.back_b.shots=@('07','06');Write-BPJson $p $j} 'assignments disagree'
# Verify readiness even when a new manifest is consistently hash-locked.
$fitPath=Join-Path $fixture $package.Fits.cards[0].path
$fitDoc=Read-BPJson $fitPath;$fitDoc.status='awaiting_reference';Write-BPJson $fitPath $fitDoc
$hash=Get-BPFileHash $fitPath
$catalogPath=Join-Path $fixture "$versionRelative/source/data/fit-catalog.json"
$catalog=Read-BPJson $catalogPath;$catalog.cards[0].sha256=$hash;Write-BPJson $catalogPath $catalog
$lockPath=Join-Path $fixture "$versionRelative/source/resource-lock.json"
$lock=Read-BPJson $lockPath;$lock.files.($package.Fits.cards[0].path)=$hash;Write-BPJson $lockPath $lock
Reject {Get-BPPackage $fixture 'MP-ECOM-TOPS-001' '8.0.0'} 'incomplete or awaiting'

$export=Join-Path $PSScriptRoot 'Export-BatchMetaPrompt.ps1'
$first=(& $export -RepositoryRoot $RepositoryRoot -PromptId MP-ECOM-TOPS-001 -Version 8.0.0 -FitReference $fit -VariationCode V13 -Language en-US) | ConvertFrom-Json
$time=(Get-Item -LiteralPath $first.path).LastWriteTimeUtc
$second=(& $export -RepositoryRoot $RepositoryRoot -PromptId MP-ECOM-TOPS-001 -Version 8.0.0 -FitReference $fit -VariationCode V13 -Language en-US) | ConvertFrom-Json
Check ($first.sha256 -ceq $second.sha256 -and $first.path -ceq $second.path -and $time -eq (Get-Item -LiteralPath $second.path).LastWriteTimeUtc) 'Repeated export is byte-identical without overwriting'
[pscustomobject]@{checks=$count;variation_codes=28;languages=2;status='passed';visual_quality='not_assessed';isolated_fixture=$fixture}
