[CmdletBinding()]
param(
    [string]$PromptId = 'MP-ECOM-TOPS-001',
    [string]$Version = '6.2.0',
    [string]$BuildId = 'BUILD-20260828-999'
)

$ErrorActionPreference = 'Stop'
$repositoryRoot = Split-Path -Parent (Split-Path -Parent $PSScriptRoot)
$versionRoot = Join-Path $repositoryRoot "prompts\$PromptId\versions\$Version"
$checks = [Collections.Generic.List[string]]::new()

function Require([bool]$Condition, [string]$Message) {
    if (-not $Condition) { throw $Message }
    $checks.Add($Message)
}

$assembly = Get-Content -Raw -LiteralPath (Join-Path $versionRoot 'source\assembly.json') | ConvertFrom-Json
$shot = Get-Content -Raw -LiteralPath (Join-Path $versionRoot 'source\data\shot-blueprint.json') | ConvertFrom-Json
$rotation = Get-Content -Raw -LiteralPath (Join-Path $versionRoot 'source\data\variation-rotation.json') | ConvertFrom-Json
$lock = Get-Content -Raw -LiteralPath (Join-Path $versionRoot 'source\resource-lock.json') | ConvertFrom-Json
$metadata = Get-Content -Raw -LiteralPath (Join-Path $versionRoot 'source\module-metadata.json') | ConvertFrom-Json
$impact = Get-Content -Raw -LiteralPath (Join-Path $versionRoot 'source\impact-report.json') | ConvertFrom-Json
$generated = Get-Content -Raw -LiteralPath (Join-Path $versionRoot 'source\generated-artifacts.json') | ConvertFrom-Json

Require ($assembly.schema_version -eq 2 -and $assembly.modular_state -eq 'shadow') 'assembly v2 remains shadow'
Require ($assembly.canonical_authorization.state -eq 'not_requested') 'canonical authorization remains not_requested'
Require (@($shot.slots).Count -eq 9 -and ((@($shot.slots.shot_id) -join ',') -eq '01,02,03,04,05,06,07,08,09')) 'shot blueprint contains ordered 01-09'
Require (@($rotation.codes).Count -eq 28 -and $rotation.codes[0] -eq 'V01' -and $rotation.codes[27] -eq 'V28') 'variation rotation contains V01-V28'
Require (@($rotation.pools.joint_ht.members).Count -eq 24 -and @($rotation.pools.back_b.members).Count -eq 8 -and @($rotation.pools.front_f.members).Count -eq 7) 'rotation pools contain 24/8/7 members'
Require (@($lock.action_set_references).Count -eq 1 -and @($lock.action_card_references).Count -eq 41 -and @($lock.source_assets).Count -eq 41) 'resource lock contains 1 set, 41 cards, and 41 sources'
Require (@($metadata.modules).Count -eq 8 -and @($metadata.modules | Where-Object sync_state -ne 'synced').Count -eq 0) 'eight modules are bilingual-synced'
Require (@($metadata.modules | Where-Object editable).Count -eq 6) 'six rule modules are directly editable'
Require ((@($metadata.modules | Where-Object source_kind -eq 'template_data').Count -eq 1) -and (@($metadata.modules | Where-Object source_kind -eq 'resource_render').Count -eq 1)) 'M40 and M60 are generated sources'
Require ($impact.bilingual_sync -eq 'synced' -and @($impact.blockers).Count -eq 0) 'impact report is synced with zero blockers'
Require ($generated.validation_state -eq 'passed' -and $generated.baseline_comparison.state -eq 'exact' -and -not $generated.direct_edit_detected -and @($generated.blockers).Count -eq 0) 'recorded build is exact with zero blockers'

$builder = Join-Path $repositoryRoot 'scripts\modular-prompt\Build-CanonicalPrepMetaPrompt.ps1'
$result = & $builder -PromptId $PromptId -Version $Version -BuildId $BuildId -WhatIf | ConvertFrom-Json
Require ($result.validation_state -eq 'passed' -and $result.baseline_comparison.state -eq 'exact' -and @($result.blockers).Count -eq 0) 'fresh deterministic build is exact with zero blockers'

[pscustomobject]@{ checks = $checks.Count; warnings = 0; errors = 0; result = 'passed'; details = @($checks) } | ConvertTo-Json -Depth 5
