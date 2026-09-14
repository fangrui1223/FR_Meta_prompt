[CmdletBinding()]
param(
    [string]$RepositoryRoot='',
    [Parameter(Mandatory=$true)][string]$PromptId,
    [Parameter(Mandatory=$true)][string]$Version,
    [Parameter(Mandatory=$true)][string]$FitReference,
    [Parameter(Mandatory=$true)][string]$VariationCode,
    [Parameter(Mandatory=$true)][ValidateSet('zh-CN','en-US')][string]$Language
)
[Console]::OutputEncoding=New-Object System.Text.UTF8Encoding($false)
$ErrorActionPreference='Stop'
if([string]::IsNullOrWhiteSpace($RepositoryRoot)){$RepositoryRoot=Split-Path -Parent (Split-Path -Parent $PSScriptRoot)}
. (Join-Path $PSScriptRoot 'BatchPlanner.Core.ps1')
$package=Get-BPPackage $RepositoryRoot $PromptId $Version
$render=Get-BPRender $package $FitReference $VariationCode $Language
$hash=Get-BPHash $script:BPUtf8.GetBytes($render.Text)
$fingerprint=Get-BPFingerprint $package.InputHashes
$key=(Get-BPHash $script:BPUtf8.GetBytes("$hash|$fingerprint")).Substring(7)
$relative=".fr-meta-prompt/exports/$PromptId/$Version/$key"
$directory=Resolve-BPPath $package.Root $relative
$promptPath=Join-Path $directory "prompt.$Language.md"
$recordPath=Join-Path $directory 'batch.json'
if(Test-Path -LiteralPath $directory){
    Assert-BP ((Test-Path -LiteralPath $promptPath -PathType Leaf) -and (Test-Path -LiteralPath $recordPath -PathType Leaf)) 'Existing batch directory is incomplete.'
    Assert-BP ((Get-BPFileHash $promptPath) -ceq $hash) 'Existing batch was modified; export was not overwritten.'
    $existing=Read-BPJson $recordPath
    Assert-BP ($existing.input_fingerprint -ceq $fingerprint -and $existing.prompt_sha256 -ceq $hash -and $existing.fit_reference -ceq $FitReference -and $existing.variation_code -ceq $VariationCode -and $existing.prompt_reference -ceq "$PromptId@$Version#$Language") 'Existing batch provenance mismatch.'
}else{
    $stage=Resolve-BPPath $package.Root ($relative+'.tmp.'+[Guid]::NewGuid().ToString('N'))
    [IO.Directory]::CreateDirectory($stage)|Out-Null
    Write-BPText (Join-Path $stage "prompt.$Language.md") $render.Text
    $record=@{schema_version=1;batch_id="BATCH-$($key.Substring(0,16))";prompt_reference="$PromptId@$Version#$Language";fit_reference=$FitReference;variation_code=$VariationCode;prompt_sha256=$hash;created_at=[DateTimeOffset]::Now.ToString('o');input_hashes=$package.InputHashes;input_fingerprint=$fingerprint;fit_kind=$render.Fit.kind;visual_validation='not_assessed';canvas_settings='generation_ui'}
    Write-BPJson (Join-Path $stage 'batch.json') $record
    [IO.Directory]::Move($stage,$directory)
}
[pscustomobject]@{batchId="BATCH-$($key.Substring(0,16))";promptReference="$PromptId@$Version#$Language";fitReference=$FitReference;variationCode=$VariationCode;path=$promptPath;recordPath=$recordPath;sha256=$hash;text=$render.Text;fitKind=$render.Fit.kind} | ConvertTo-Json -Depth 4 -Compress
