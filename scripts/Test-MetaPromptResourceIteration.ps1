[CmdletBinding()]
param(
    [Parameter(Mandatory = $true)][string]$YuancipuExecutable,
    [string]$RepositoryRoot = (Split-Path -Parent $PSScriptRoot),
    [string]$ParentVersion = '8.1.2',
    [switch]$KeepFixture
)
$ErrorActionPreference = 'Stop'
$sourceRoot = [IO.Path]::GetFullPath($RepositoryRoot)
$compiler = [IO.Path]::GetFullPath($YuancipuExecutable)
$fixture = Join-Path ([IO.Path]::GetTempPath()) ('fr-resource-iteration-test-' + [Guid]::NewGuid().ToString('N'))
$promptId = 'MP-ECOM-TOPS-001'
$childVersion = '99.0.1'
$nextVersion = '99.0.2'
$script:checks = 0
function Assert-Iteration {
    param([bool]$Condition, [string]$Message)
    $script:checks++
    if (-not $Condition) { throw $Message }
}
function Write-FixtureJson {
    param([string]$Path, $Value)
    [IO.Directory]::CreateDirectory((Split-Path -Parent $Path)) | Out-Null
    [IO.File]::WriteAllText($Path, ($Value | ConvertTo-Json -Depth 70), [Text.UTF8Encoding]::new($false))
}
function Copy-FixturePath {
    param([string]$Relative)
    $target = Join-Path $fixture $Relative
    [IO.Directory]::CreateDirectory((Split-Path -Parent $target)) | Out-Null
    Copy-Item -LiteralPath (Join-Path $sourceRoot $Relative) -Destination $target -Recurse
}
function File-Hash {
    param([string]$Path)
    return (Get-FileHash -LiteralPath $Path -Algorithm SHA256).Hash
}
function Assert-Rejected {
    param([scriptblock]$Action, [string]$Message)
    $failed = $false
    try { & $Action | Out-Null } catch { $failed = $true }
    Assert-Iteration $failed $Message
}
try {
    [IO.Directory]::CreateDirectory($fixture) | Out-Null
    $registry = [IO.File]::ReadAllText((Join-Path $sourceRoot 'registry.json')) | ConvertFrom-Json
    $family = @($registry.prompt_families | Where-Object { $_.prompt_id -eq $promptId })[0]
    $parent = @($family.versions | Where-Object { $_.version -eq $ParentVersion })[0]
    if ($null -eq $parent) { throw 'The explicitly selected parent must be registered.' }
    $family.versions = @($family.versions | Where-Object { $_.version -in @('8.0.0', $ParentVersion) })
    $family.latest_draft = $ParentVersion
    $registry.prompt_families = @($family)
    $registry.evaluation_runs = @()
    $registry.evaluation_cases = @()
    $registry.comparisons = @()
    foreach ($relative in @('AGENTS.md', 'scripts/Test-PromptRepository.ps1', 'scripts/New-MetaPromptVersion.ps1', 'scripts/ResourceIteration.Common.ps1', 'scripts/Complete-MetaPromptVersion.ps1', 'scripts/Test-MetaPromptResourceFreshness.ps1', "prompts/$promptId/README.md", "prompts/$promptId/CHANGELOG.md", "prompts/$promptId/versions/8.0.0", [string]$parent.path, 'config/resource-card-standard.json', 'schemas/yuancipu/resource-card-standard.schema.json', 'schemas/yuancipu/modular-resources/current-resource.schema.json')) {
        Copy-FixturePath $relative
    }
    $standard = [IO.File]::ReadAllText((Join-Path $sourceRoot 'config/resource-card-standard.json')) | ConvertFrom-Json
    Copy-FixturePath ([string]$standard.specification_path)
    if (Test-Path -LiteralPath (Join-Path $sourceRoot 'config/tops-fusion-rules.json')) {
        Copy-FixturePath 'config/tops-fusion-rules.json'
        Copy-FixturePath 'config/prompt-rules'
    }
    [IO.Directory]::CreateDirectory((Join-Path $fixture 'evaluations/runs')) | Out-Null
    $parentRoot = Join-Path $fixture ([string]$parent.path)
    $parentManifest = [IO.File]::ReadAllText((Join-Path $parentRoot 'manifest.json')) | ConvertFrom-Json
    $compositionId = [string]$parentManifest.fusion.composition_id
    $registry.compositions = @($registry.compositions | Where-Object { $_.id -eq $compositionId })
    foreach ($composition in @($registry.compositions)) { Copy-FixturePath ([string]$composition.path) }
    $cardIds = @($parentManifest.controlled_action_contract.action_card_ids)
    foreach ($setId in @($parentManifest.controlled_action_contract.action_set_ids)) {
        Copy-FixturePath "resources/action-sets/$setId/current.json"
        $set = [IO.File]::ReadAllText((Join-Path $sourceRoot "resources/action-sets/$setId/current.json")) | ConvertFrom-Json
        $cardIds += @($set.members)
    }
    foreach ($cardId in @($cardIds | Sort-Object -Unique)) { Copy-FixturePath "resources/action-cards/$cardId/current.json" }
    $fitId = [string]$parentManifest.fit_card_contract.selected_fit_id
    Copy-FixturePath "resources/fit-cards/$fitId/current.json"
    $registryPath = Join-Path $fixture 'registry.json'
    Write-FixtureJson $registryPath $registry
    . (Join-Path $fixture 'scripts/ResourceIteration.Common.ps1')
    $newScript = Join-Path $fixture 'scripts/New-MetaPromptVersion.ps1'
    $completeScript = Join-Path $fixture 'scripts/Complete-MetaPromptVersion.ps1'
    $verifyScript = Join-Path $fixture 'scripts/Test-MetaPromptResourceFreshness.ps1'
    $parentHash = File-Hash (Join-Path $parentRoot 'prompt.zh-CN.md')
    $parentManifestHash = File-Hash (Join-Path $parentRoot 'manifest.json')
    $fitPath = Join-Path $fixture "resources/fit-cards/$fitId/current.json"
    $fit = [IO.File]::ReadAllText($fitPath) | ConvertFrom-Json
    $fit.revision++
    $fit.fit.features.body_ease = [pscustomobject]@{'zh-CN' = '第一次脚本验收：衣身在胸腰处保留自然离体松量。'; 'en-US' = 'SCRIPT_FIT_FIRST: the body retains natural ease away from the chest and waist.'}
    Write-FixtureJson $fitPath $fit
    $actionPath = Join-Path $fixture "resources/action-cards/$($cardIds[0])/current.json"
    $action = [IO.File]::ReadAllText($actionPath) | ConvertFrom-Json
    $action.revision++
    $action.facts.head_gaze = [pscustomobject]@{'zh-CN' = '动作脚本验收：头部相对躯干自然侧转，视线朝侧前方。'; 'en-US' = 'SCRIPT_ACTION_CURRENT: the head turns naturally relative to the torso and the gaze points forward to the side.'}
    Write-FixtureJson $actionPath $action
    $registryBefore = File-Hash $registryPath
    & $newScript -PromptId $promptId -ParentVersion $ParentVersion -NewVersion $childVersion -YuancipuExecutable $compiler -WhatIf | Out-Null
    $childRoot = Join-Path $fixture "prompts/$promptId/versions/$childVersion"
    Assert-Iteration (-not (Test-Path -LiteralPath $childRoot)) 'WhatIf created the child directory.'
    Assert-Iteration ((File-Hash $registryPath) -eq $registryBefore) 'WhatIf changed the registry.'
    & $newScript -PromptId $promptId -ParentVersion $ParentVersion -NewVersion $childVersion -YuancipuExecutable $compiler -Confirm:$false | Out-Null
    $childEnglishPath = Join-Path $childRoot 'prompt.en-US.md'
    $childEnglish = [IO.File]::ReadAllText($childEnglishPath)
    Assert-Iteration ($childEnglish.Contains('SCRIPT_FIT_FIRST')) 'The newly created version did not use the current fit fields.'
    Assert-Iteration ($childEnglish.Contains('SCRIPT_ACTION_CURRENT')) 'The newly created version did not use the current action fields.'
    $childChinesePath = Join-Path $childRoot 'prompt.zh-CN.md'
    $childChinese = [IO.File]::ReadAllText($childChinesePath)
    Assert-Iteration ($childChinese.Contains('第一次脚本验收') -and $childChinese.Contains('动作脚本验收')) 'Current action and fit fields did not reach the Chinese body.'
    Assert-Iteration ((File-Hash (Join-Path $parentRoot 'prompt.zh-CN.md')) -eq $parentHash) 'Creating the child modified the parent body.'
    Assert-Iteration ((File-Hash (Join-Path $parentRoot 'manifest.json')) -eq $parentManifestHash) 'Creating the child modified the parent manifest.'
    & $verifyScript -PromptId $promptId -Version $childVersion -RepositoryRoot $fixture -YuancipuExecutable $compiler | Out-Null
    $script:checks++
    foreach ($language in @('zh-CN', 'en-US')) {
        $rulePath = Join-Path $childRoot "source/rules/$language/70-camera-and-realism.md"
        $ruleAddition = if ($language -eq 'zh-CN') { '独立规则脚本验收：保持自然成年体态与真实皮肤细节。' } else { 'SCRIPT_RULE_CURRENT: retain natural adult physique and real skin detail.' }
        [IO.File]::AppendAllText($rulePath, ([Environment]::NewLine + $ruleAddition + [Environment]::NewLine), [Text.UTF8Encoding]::new($false))
    }
    $fit.revision++
    $fit.fit.features.body_ease = [pscustomobject]@{'zh-CN' = '第二次脚本验收：衣身保留明显离体松量，不压成贴身轮廓。'; 'en-US' = 'SCRIPT_FIT_SECOND: keep clear body ease rather than compressing the garment into a close silhouette.'}
    Write-FixtureJson $fitPath $fit
    Assert-Rejected { & $verifyScript -PromptId $promptId -Version $childVersion -RepositoryRoot $fixture -YuancipuExecutable $compiler } 'The target freshness gate missed a resource/rule update.'
    Assert-Iteration ([IO.File]::ReadAllText($childEnglishPath).Contains('SCRIPT_FIT_FIRST')) 'Resource update automatically changed the existing artifact.'
    & $completeScript -PromptId $promptId -Version $childVersion -RepositoryRoot $fixture -YuancipuExecutable $compiler -Confirm:$false | Out-Null
    $childEnglish = [IO.File]::ReadAllText($childEnglishPath)
    Assert-Iteration ($childEnglish.Contains('SCRIPT_FIT_SECOND') -and -not $childEnglish.Contains('SCRIPT_FIT_FIRST')) 'Finalize kept the old fit content.'
    Assert-Iteration ($childEnglish.Contains('SCRIPT_RULE_CURRENT')) 'Finalize lost the edited non-resource rule.'
    $childChinese = [IO.File]::ReadAllText($childChinesePath)
    Assert-Iteration ($childChinese.Contains('第二次脚本验收') -and -not $childChinese.Contains('第一次脚本验收')) 'Finalize kept the old Chinese fit fields.'
    Assert-Iteration ($childChinese.Contains('独立规则脚本验收')) 'Finalize lost the Chinese non-resource rule.'
    & $verifyScript -PromptId $promptId -Version $childVersion -RepositoryRoot $fixture -YuancipuExecutable $compiler | Out-Null
    $script:checks++
    $readyFitBytes = [IO.File]::ReadAllBytes($fitPath)
    $fit.readiness = 'needs_information'
    $fit.revision++
    Write-FixtureJson $fitPath $fit
    $registryBefore = File-Hash $registryPath
    $childHash = File-Hash $childEnglishPath
    Assert-Rejected { & $newScript -PromptId $promptId -ParentVersion $childVersion -NewVersion $nextVersion -YuancipuExecutable $compiler -Confirm:$false } 'A pending current card was accepted for a new version.'
    Assert-Iteration (-not (Test-Path -LiteralPath (Join-Path $fixture "prompts/$promptId/versions/$nextVersion"))) 'Blocked iteration left a target directory.'
    Assert-Iteration ((File-Hash $registryPath) -eq $registryBefore) 'Blocked iteration changed the registry.'
    Assert-Rejected { & $completeScript -PromptId $promptId -Version $childVersion -RepositoryRoot $fixture -YuancipuExecutable $compiler -Confirm:$false } 'Finalize accepted a pending current card.'
    Assert-Iteration ((File-Hash $childEnglishPath) -eq $childHash) 'Failed finalization changed the existing body.'
    [IO.File]::WriteAllBytes($fitPath, $readyFitBytes)
    $preflight = Invoke-MetaPromptResourceCompiler -RepositoryRoot $fixture -Operation preflight -PromptId $promptId -ParentVersion $childVersion -YuancipuExecutable $compiler
    Assert-MetaPromptResourcePreflight $preflight
    $action.revision++
    $action.facts.head_gaze.'en-US' = 'SCRIPT_ACTION_CHANGED_AGAIN: keep the revised natural side-forward gaze.'
    $action.facts.head_gaze.'zh-CN' = '动作再次更新验收：保持修订后的自然侧前方视线。'
    Write-FixtureJson $actionPath $action
    Assert-Rejected { Invoke-MetaPromptResourceCompiler -RepositoryRoot $fixture -Operation create -PromptId $promptId -ParentVersion $childVersion -TargetVersion $nextVersion -ExpectedFingerprint ([string]$preflight.fingerprint) -YuancipuExecutable $compiler } 'A stale preflight fingerprint was accepted.'
    Assert-Iteration (-not (Test-Path -LiteralPath (Join-Path $fixture "prompts/$promptId/versions/$nextVersion"))) 'Stale preflight created a target.'
    Write-Output "RESOURCE ITERATION SCRIPT INTEGRATION PASSED: $script:checks checks."
    if ($KeepFixture) { Write-Output "Fixture retained: $fixture" }
}
finally {
    if (-not $KeepFixture -and (Test-Path -LiteralPath $fixture -PathType Container)) {
        $resolvedFixture = [IO.Path]::GetFullPath($fixture)
        $tempBase = [IO.Path]::GetFullPath([IO.Path]::GetTempPath()).TrimEnd('\') + '\'
        if (-not $resolvedFixture.StartsWith($tempBase, [StringComparison]::OrdinalIgnoreCase) -or [IO.Path]::GetFileName($resolvedFixture) -notlike 'fr-resource-iteration-test-*') {
            throw "Refusing unsafe fixture cleanup: $resolvedFixture"
        }
        Remove-Item -LiteralPath $resolvedFixture -Recurse -Force
    }
}
