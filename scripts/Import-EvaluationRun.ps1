[CmdletBinding(SupportsShouldProcess = $true, ConfirmImpact = 'Medium')]
param(
    [Parameter(Mandatory = $true)]
    [string]$InboxPath,

    [ValidatePattern('^RUN-\d{8}-\d{3}$')]
    [string]$RunId,

    [string]$PromptReference,
    [string]$CaseReference,
    [string]$ReasoningModel,
    [string]$ImagePlatform,
    [string]$ImageModel
)

$ErrorActionPreference = 'Stop'
$repositoryRoot = Split-Path -Parent $PSScriptRoot
$resolvedInbox = (Resolve-Path -LiteralPath $InboxPath).Path
$runsRoot = Join-Path $repositoryRoot 'evaluations\runs'
$templateRoot = Join-Path $repositoryRoot 'templates\evaluation'
$registryPath = Join-Path $repositoryRoot 'registry.json'

function Read-InfoFile {
    param([string]$Path)

    $result = @{}
    if (-not (Test-Path -LiteralPath $Path -PathType Leaf)) {
        return $result
    }

    foreach ($line in Get-Content -LiteralPath $Path) {
        if ($line -match '^\s*([^：:]+)[：:]\s*(.*)\s*$') {
            $result[$matches[1].Trim()] = $matches[2].Trim()
        }
    }
    return $result
}

function Get-NextRunId {
    param([string]$Root)

    $datePart = [DateTime]::Now.ToString('yyyyMMdd')
    $numbers = @(
        Get-ChildItem -LiteralPath $Root -Directory -ErrorAction SilentlyContinue |
            ForEach-Object {
                if ($_.Name -match "^RUN-$datePart-(\d{3})$") {
                    [int]$matches[1]
                }
            }
    )
    $next = if ($numbers.Count -eq 0) { 1 } else { ($numbers | Measure-Object -Maximum).Maximum + 1 }
    return ('RUN-{0}-{1:000}' -f $datePart, $next)
}

$infoPath = Join-Path $resolvedInbox 'info.txt'
$info = Read-InfoFile -Path $infoPath

if ([string]::IsNullOrWhiteSpace($RunId)) {
    $RunId = Get-NextRunId -Root $runsRoot
}

if ([string]::IsNullOrWhiteSpace($PromptReference) -and $info.ContainsKey('元提示词版本')) {
    $PromptReference = $info['元提示词版本']
}
if ([string]::IsNullOrWhiteSpace($CaseReference) -and $info.ContainsKey('参考案例')) {
    $CaseReference = $info['参考案例']
}
if ([string]::IsNullOrWhiteSpace($ReasoningModel) -and $info.ContainsKey('思考模型')) {
    $ReasoningModel = $info['思考模型']
}
if ([string]::IsNullOrWhiteSpace($ImagePlatform) -and $info.ContainsKey('生图平台')) {
    $ImagePlatform = $info['生图平台']
}
if ([string]::IsNullOrWhiteSpace($ImageModel) -and $info.ContainsKey('生图模型')) {
    $ImageModel = $info['生图模型']
}

$allowedExtensions = @('.png', '.jpg', '.jpeg', '.webp', '.avif', '.heic', '.tif', '.tiff', '.bmp')
$imageFiles = @(
    Get-ChildItem -LiteralPath $resolvedInbox -File |
        Where-Object { $allowedExtensions -contains $_.Extension.ToLowerInvariant() }
)

$shotFiles = @{}
foreach ($file in $imageFiles) {
    if ($file.BaseName -notmatch '^(0[1-9])(?:\D|$)') {
        continue
    }
    $shot = $matches[1]
    if ($shotFiles.ContainsKey($shot)) {
        throw "More than one image maps to shot $shot. Rename or remove duplicates before import."
    }
    $shotFiles[$shot] = $file
}

if ($shotFiles.Count -eq 0) {
    throw 'No image filenames beginning with shot IDs 01 through 09 were found.'
}

$targetPath = Join-Path $runsRoot $RunId
if (Test-Path -LiteralPath $targetPath) {
    throw "Run already exists and will not be overwritten: $targetPath"
}

$promptsPath = Join-Path $resolvedInbox 'prompts.md'
$runDescription = "$RunId with $($shotFiles.Count) generated shot(s)"
if (-not $PSCmdlet.ShouldProcess($targetPath, "Import $runDescription")) {
    Write-Output "WhatIf: would import $runDescription from $resolvedInbox"
    Write-Output "Shots: $((@($shotFiles.Keys) | Sort-Object) -join ', ')"
    return
}

$reasoningOutputPath = Join-Path $targetPath 'reasoning-output'
$individualPromptsPath = Join-Path $reasoningOutputPath 'individual-prompts'
$generatedImagesPath = Join-Path $targetPath 'generated-images'
$evaluationPath = Join-Path $targetPath 'evaluation'

New-Item -ItemType Directory -Path $individualPromptsPath -Force | Out-Null
New-Item -ItemType Directory -Path $generatedImagesPath -Force | Out-Null
New-Item -ItemType Directory -Path $evaluationPath -Force | Out-Null

if (Test-Path -LiteralPath $promptsPath -PathType Leaf) {
    Copy-Item -LiteralPath $promptsPath -Destination (Join-Path $reasoningOutputPath 'complete-output.md')
}
if (Test-Path -LiteralPath $infoPath -PathType Leaf) {
    Copy-Item -LiteralPath $infoPath -Destination (Join-Path $targetPath 'source-info.txt')
}

foreach ($shot in @($shotFiles.Keys)) {
    Copy-Item -LiteralPath $shotFiles[$shot].FullName -Destination (Join-Path $generatedImagesPath $shotFiles[$shot].Name)
}

$runTemplatePath = Join-Path $templateRoot 'run.template.json'
$run = Get-Content -LiteralPath $runTemplatePath -Raw | ConvertFrom-Json
$generatedShots = @($shotFiles.Keys | Sort-Object)
$run.run_id = $RunId
$run.status = 'complete'
$run.run_mode = if ($generatedShots.Count -eq 9) { 'full' } else { 'partial' }
$run.created_at = [DateTime]::Now.ToString('yyyy-MM-dd')
$run.prompt_reference = if ($PromptReference) { $PromptReference } else { '' }
$run.case_reference = if ($CaseReference) { $CaseReference } else { '' }
$run.reasoning_model.model = if ($ReasoningModel) { $ReasoningModel } else { '' }
$run.image_generation.platform = if ($ImagePlatform) { $ImagePlatform } else { '' }
$run.image_generation.model = if ($ImageModel) { $ImageModel } else { '' }
$run.prompt_artifacts.completeness = if (Test-Path -LiteralPath $promptsPath) { 'unknown-until-reviewed' } else { 'missing' }
$run.shot_contract.selected_for_test = $generatedShots
$run.shot_contract.generated_shots = $generatedShots
$run.shot_contract.coverage.generated_count = $generatedShots.Count
$run.shot_contract.coverage.ratio = [Math]::Round($generatedShots.Count / 9, 4)

foreach ($shot in $generatedShots) {
    $file = $shotFiles[$shot]
    $run.shot_results.$shot.status = 'generated'
    $run.shot_results.$shot.image = "generated-images/$($file.Name)"
}

$run.evaluation.evidence_status = if ($generatedShots.Count -eq 9) { 'full-visual-tested' } else { 'partial-visual-tested' }
$run.source_inbox = $resolvedInbox
$run | ConvertTo-Json -Depth 40 | Set-Content -LiteralPath (Join-Path $targetPath 'run.json') -Encoding utf8

$aiScore = Get-Content -LiteralPath (Join-Path $templateRoot 'ai-score.template.json') -Raw | ConvertFrom-Json
$aiScore.run_id = $RunId
$aiScore.scope = $run.run_mode
$aiScore.coverage.generated_shots = $generatedShots
$aiScore.coverage.generated_count = $generatedShots.Count
$aiScore.coverage.ratio = [Math]::Round($generatedShots.Count / 9, 4)
$aiScore.categories.cross_image_consistency.applicable = ($generatedShots.Count -ge 2)
$aiScore | ConvertTo-Json -Depth 30 | Set-Content -LiteralPath (Join-Path $evaluationPath 'ai-score.json') -Encoding utf8

$humanScore = Get-Content -LiteralPath (Join-Path $templateRoot 'human-score.template.json') -Raw | ConvertFrom-Json
$humanScore.run_id = $RunId
$humanScore.categories.cross_image_consistency.applicable = ($generatedShots.Count -ge 2)
$humanScore | ConvertTo-Json -Depth 30 | Set-Content -LiteralPath (Join-Path $evaluationPath 'human-score.json') -Encoding utf8

Copy-Item -LiteralPath (Join-Path $templateRoot 'review.template.md') -Destination (Join-Path $evaluationPath 'review.md')

$registry = Get-Content -LiteralPath $registryPath -Raw | ConvertFrom-Json
$runRecord = [PSCustomObject]@{
    run_id = $RunId
    created_at = $run.created_at
    status = $run.status
    run_mode = $run.run_mode
    prompt_reference = $run.prompt_reference
    case_reference = $run.case_reference
    generated_shots = $generatedShots
    coverage = $run.shot_contract.coverage.ratio
    path = "evaluations/runs/$RunId"
}
$registry.evaluation_runs = @($registry.evaluation_runs) + $runRecord
$registry.updated_at = [DateTime]::Now.ToString('yyyy-MM-dd')
$registry | ConvertTo-Json -Depth 50 | Set-Content -LiteralPath $registryPath -Encoding utf8

Write-Output "Imported run: $RunId"
Write-Output "Mode: $($run.run_mode); coverage: $($generatedShots.Count)/9"
Write-Output "Shots: $($generatedShots -join ', ')"
Write-Output 'Source files were copied, not deleted.'
