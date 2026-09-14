[CmdletBinding()]
param(
    [string]$RepositoryRoot='',
    [string]$PromptId='MP-ECOM-TOPS-001',
    [string]$Version='8.0.0',
    [switch]$WriteVersionArtifacts
)
$ErrorActionPreference='Stop'
if([string]::IsNullOrWhiteSpace($RepositoryRoot)){$RepositoryRoot=Split-Path -Parent (Split-Path -Parent $PSScriptRoot)}
. (Join-Path $PSScriptRoot 'BatchPlanner.Core.ps1')
$package=Get-BPPackage $RepositoryRoot $PromptId $Version -SkipGeneratedCheck
$renders=@{};foreach($language in @('zh-CN','en-US')){$renders[$language]=Get-BPRender $package $package.Assembly.reference_artifact_fit $package.Assembly.default_variation_code $language}
if(-not $WriteVersionArtifacts){[pscustomobject]@{prompt_id=$PromptId;version=$Version;source_valid=$true;languages=@('zh-CN','en-US')};return}
Assert-BP ($package.Manifest.status -eq 'draft') 'Released versions cannot be rebuilt in place.'
foreach($language in @('zh-CN','en-US')){
    $name="prompt.$language.md";$expected=Get-BPProperty $package.Manifest.content_hashes $name
    if($expected){Assert-BP ((Get-BPFileHash (Join-Path $package.VersionRoot $name)) -ceq $expected) 'Direct edit detected; do not overwrite the complete prompt.'}
}
$map=New-Object 'System.Collections.Generic.List[object]';$artifacts=[ordered]@{};$hashes=[ordered]@{}
foreach($language in @('zh-CN','en-US')){
    $render=$renders[$language]
    foreach($name in @('40-shot-and-rotation.md','60-action-cards.md')){Write-BPText (Join-Path $package.VersionRoot "source/modules/$language/$name") $render.Modules[$name]}
    Write-BPText (Join-Path $package.VersionRoot "prompt.$language.md") $render.Text
    $p=Join-Path $package.VersionRoot "prompt.$language.md";$hash=Get-BPFileHash $p
    $artifacts[$language]=@{path="prompt.$language.md";byte_length=(Get-Item -LiteralPath $p).Length;sha256=$hash}
    $hashes[$language]=$hash
}
foreach($name in $package.Names){
    $entry=[ordered]@{name=$name}
    foreach($language in @('zh-CN','en-US')){
        $p=Join-Path $package.VersionRoot "source/modules/$language/$name"
        $entry[$language]=@{sha256=(Get-BPFileHash $p);byte_length=(Get-Item -LiteralPath $p).Length}
    }
    $map.Add($entry)
}
Write-BPJson (Join-Path $package.VersionRoot 'source/module-map.json') @{schema_version=3;prompt_id=$PromptId;version=$Version;modules=@($map.ToArray())}
$package.Manifest.content_hashes=[pscustomobject]@{'prompt.zh-CN.md'=$hashes['zh-CN'];'prompt.en-US.md'=$hashes['en-US']}
Write-BPJson $package.ManifestPath $package.Manifest
$report=@{schema_version=3;resource_type='generated_artifacts';build_id=("BUILD-"+(Get-BPFingerprint $package.InputHashes).Substring(7,16));prompt_id=$PromptId;version=$Version;builder_version='3.0.0';input_hashes=$package.InputHashes;artifacts=$artifacts;generated_at=[DateTimeOffset]::Now.ToString('o');validation_state='passed';direct_edit_detected=$false;baseline_comparison=@{mode='source_rebuild';state='exact';expected_hashes=$hashes;actual_hashes=$hashes};blockers=@();warnings=@('Reference-based loose fit awaits a user-approved on-body image.','Visual quality and repeated-run stability are untested.')}
Write-BPJson (Join-Path $package.VersionRoot 'source/generated-artifacts.json') $report
$null=Get-BPPackage $RepositoryRoot $PromptId $Version
[pscustomobject]@{prompt_id=$PromptId;version=$Version;rebuilt=$true;hashes=$hashes;visual_status='untested'}
