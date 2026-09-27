[CmdletBinding(SupportsShouldProcess, ConfirmImpact = 'Medium')]
param(
    [Parameter(Mandatory)]
    [ValidatePattern('^RUN-[0-9]{8}-[0-9]{3}$')]
    [string]$RunA,

    [Parameter(Mandatory)]
    [ValidatePattern('^RUN-[0-9]{8}-[0-9]{3}$')]
    [string]$RunB,

    [Parameter(Mandatory)]
    [string]$JudgmentsPath,

    [ValidateSet('draft', 'completed')]
    [string]$Status = 'draft',

    [string]$OverallNotes = '',

    [string]$ImprovementRequirements = '',

    [switch]$AcknowledgeRisks,

    [string]$RepositoryRoot = (Split-Path -Parent $PSScriptRoot)
)

$ErrorActionPreference = 'Stop'

function Read-JsonPreserveStrings {
    param([string]$Path)
    $raw = Get-Content -LiteralPath $Path -Raw -Encoding UTF8
    if ((Get-Command ConvertFrom-Json).Parameters.ContainsKey('DateKind')) { return $raw | ConvertFrom-Json -DateKind String }
    return $raw | ConvertFrom-Json
}

function Write-Utf8Text {
    param([string]$Path, [string]$Text)
    [IO.File]::WriteAllText($Path, $Text, [Text.UTF8Encoding]::new($false))
}

function Write-Utf8Json {
    param([string]$Path, [object]$Value)
    Write-Utf8Text -Path $Path -Text (($Value | ConvertTo-Json -Depth 100) + [Environment]::NewLine)
}

function Get-RunData {
    param([object]$Registry, [string]$RunId, [string]$Root)
    $records = @($Registry.evaluation_runs | Where-Object { $_.run_id -eq $RunId })
    if ($records.Count -ne 1) { throw "Run is not uniquely registered: $RunId" }
    $path = Join-Path $Root (($records[0].path + '/run.json') -replace '/', '\')
    if (-not (Test-Path -LiteralPath $path -PathType Leaf)) { throw "Run document is missing: $path" }
    return [pscustomobject]@{ Record = $records[0]; Document = (Read-JsonPreserveStrings -Path $path); Path = $path }
}

function Get-GeneratedShots {
    param([object]$Run)
    $shots = [System.Collections.Generic.List[string]]::new()
    foreach ($property in @($Run.shot_results.PSObject.Properties)) {
        if ([string]$property.Value.status -eq 'generated') { $shots.Add([string]$property.Name) }
    }
    return @($shots | Sort-Object)
}

function Get-ModelLabel {
    param([object]$Object)
    $provider = [string]$Object.provider
    $model = [string]$Object.model
    if ([string]::IsNullOrWhiteSpace($provider)) { return $model }
    return "$provider / $model"
}

function Add-Risk {
    param([System.Collections.Generic.List[object]]$List, [string]$Code, [string]$Message)
    $List.Add([pscustomobject]@{ code = $Code; message = $Message })
}

function Invoke-Validator {
    param([string]$Root, [string]$ScriptName)
    $validator = Join-Path $Root "scripts\$ScriptName"
    $shell = Join-Path $PSHOME 'pwsh.exe'
    if (-not (Test-Path -LiteralPath $shell -PathType Leaf)) { $shell = (Get-Command powershell.exe -ErrorAction Stop).Source }
    $output = & $shell -NoProfile -ExecutionPolicy Bypass -File $validator -RepositoryRoot $Root 2>&1
    if ($LASTEXITCODE -ne 0) { throw "$ScriptName failed after Comparison save.`n$($output -join [Environment]::NewLine)" }
    return @($output)
}

$repositoryRootFull = (Resolve-Path -LiteralPath $RepositoryRoot).Path
if ($RunA -eq $RunB) { throw 'A/B Comparison requires two distinct Run IDs.' }
$registryPath = Join-Path $repositoryRootFull 'registry.json'
$registry = Read-JsonPreserveStrings -Path $registryPath
$a = Get-RunData -Registry $registry -RunId $RunA -Root $repositoryRootFull
$b = Get-RunData -Registry $registry -RunId $RunB -Root $repositoryRootFull
$judgmentsFull = (Resolve-Path -LiteralPath $JudgmentsPath).Path
$judgmentsInput = Read-JsonPreserveStrings -Path $judgmentsFull

$shotsA = @(Get-GeneratedShots -Run $a.Document)
$shotsB = @(Get-GeneratedShots -Run $b.Document)
$commonShots = @($shotsA | Where-Object { $shotsB -contains $_ } | Sort-Object -Unique)
if ($commonShots.Count -eq 0) { throw 'The selected Runs have no commonly generated shots.' }
$allShots = @($shotsA + $shotsB | Sort-Object -Unique)

$judgments = [ordered]@{}
foreach ($property in @($judgmentsInput.PSObject.Properties | Sort-Object Name)) {
    $shot = [string]$property.Name
    if ($shot -notmatch '^[0-9]{2}$' -or $commonShots -notcontains $shot) { throw "Judgment is not a common generated shot: $shot" }
    $result = [string]$property.Value.result
    $reason = [string]$property.Value.reason
    if (@('a_better', 'b_better', 'equal') -notcontains $result) { throw "Invalid judgment result for shot $shot`: $result" }
    if ([string]::IsNullOrWhiteSpace($reason)) { throw "Judgment reason is required for shot $shot" }
    $judgments[$shot] = [ordered]@{ result = $result; reason = $reason.Trim() }
}
if ($Status -eq 'completed' -and @($judgments.Keys).Count -ne $commonShots.Count) {
    throw "Completed Comparison requires judgments for all common shots ($($commonShots.Count)); received $(@($judgments.Keys).Count)."
}

$nonComparable = [ordered]@{}
foreach ($shot in $allShots) {
    if ($commonShots -contains $shot) { continue }
    $available = if ($shotsA -contains $shot) { 'A' } else { 'B' }
    $nonComparable[$shot] = "仅 Run $available 存在已生成结果"
}

$risks = [System.Collections.Generic.List[object]]::new()
$familyA = ([string]$a.Document.prompt_reference -split '@')[0]
$familyB = ([string]$b.Document.prompt_reference -split '@')[0]
if ($familyA -ne $familyB) { Add-Risk -List $risks -Code 'different_prompt_family' -Message "Prompt 家族不同：$familyA / $familyB" }
if ([string]$a.Document.case_reference -ne [string]$b.Document.case_reference) { Add-Risk -List $risks -Code 'different_case' -Message "Case 不同：$($a.Document.case_reference) / $($b.Document.case_reference)" }
$reasoningA = Get-ModelLabel -Object $a.Document.reasoning_model
$reasoningB = Get-ModelLabel -Object $b.Document.reasoning_model
if ($reasoningA -ne $reasoningB) { Add-Risk -List $risks -Code 'different_reasoning_model' -Message "思考模型不同：$reasoningA / $reasoningB" }
if ([string]$a.Document.image_generation.platform -ne [string]$b.Document.image_generation.platform) { Add-Risk -List $risks -Code 'different_image_platform' -Message "生图平台不同：$($a.Document.image_generation.platform) / $($b.Document.image_generation.platform)" }
if ([string]$a.Document.image_generation.model -ne [string]$b.Document.image_generation.model) { Add-Risk -List $risks -Code 'different_image_model' -Message "生图模型不同：$($a.Document.image_generation.model) / $($b.Document.image_generation.model)" }
$coverageA = [double]$a.Document.shot_contract.coverage.ratio
$coverageB = [double]$b.Document.shot_contract.coverage.ratio
if ($coverageA -ne $coverageB) { Add-Risk -List $risks -Code 'different_coverage' -Message "覆盖率不同：$coverageA / $coverageB" }
if ($commonShots.Count -lt $allShots.Count) { Add-Risk -List $risks -Code 'partial_overlap' -Message "共同可比机位 $($commonShots.Count)/$($allShots.Count)" }
if ($risks.Count -gt 0 -and -not $AcknowledgeRisks) {
    throw "检测到非受控对比风险：$(@($risks.message) -join '；')。界面确认后使用 -AcknowledgeRisks 保存。"
}

$countA = @($judgments.Values | Where-Object { $_.result -eq 'a_better' }).Count
$countB = @($judgments.Values | Where-Object { $_.result -eq 'b_better' }).Count
$countEqual = @($judgments.Values | Where-Object { $_.result -eq 'equal' }).Count
$preferredRun = if ($countA -gt $countB) { $RunA } elseif ($countB -gt $countA) { $RunB } else { $null }

$datePart = [DateTime]::Now.ToString('yyyyMMdd')
$prefix = "CMP-$datePart-"
$usedNumbers = @(
    @($registry.comparisons) | ForEach-Object {
        if ([string]$_.comparison_id -match ('^' + [regex]::Escape($prefix) + '(\d{3})$')) { [int]$matches[1] }
    }
)
$comparisonsRoot = Join-Path $repositoryRootFull 'evaluations\comparisons'
if (Test-Path -LiteralPath $comparisonsRoot -PathType Container) {
    $usedNumbers += @(Get-ChildItem -LiteralPath $comparisonsRoot -Directory | ForEach-Object { if ($_.Name -match ('^' + [regex]::Escape($prefix) + '(\d{3})$')) { [int]$matches[1] } })
}
$next = if ($usedNumbers.Count -eq 0) { 1 } else { ($usedNumbers | Measure-Object -Maximum).Maximum + 1 }
$comparisonId = '{0}{1:000}' -f $prefix, $next
$targetPath = Join-Path $comparisonsRoot $comparisonId
$now = [DateTimeOffset]::Now.ToString('o')

$comparison = [ordered]@{
    '$schema' = '../../schemas/yuancipu/evaluation-comparison-v2.schema.json'
    schema_version = 2
    comparison_id = $comparisonId
    status = $Status
    created_at = $now
    updated_at = $now
    runs = [ordered]@{
        a = [ordered]@{ run_id = $RunA; prompt_reference = [string]$a.Document.prompt_reference; case_reference = [string]$a.Document.case_reference; reasoning_model = $reasoningA; image_generation = (Get-ModelLabel -Object $a.Document.image_generation); coverage = $coverageA }
        b = [ordered]@{ run_id = $RunB; prompt_reference = [string]$b.Document.prompt_reference; case_reference = [string]$b.Document.case_reference; reasoning_model = $reasoningB; image_generation = (Get-ModelLabel -Object $b.Document.image_generation); coverage = $coverageB }
    }
    common_shots = $commonShots
    non_comparable_shots = $nonComparable
    control_assessment = [ordered]@{ state = $(if ($risks.Count -eq 0) { 'controlled' } else { 'risk_acknowledged' }); acknowledged = ($risks.Count -gt 0); acknowledged_at = $(if ($risks.Count -gt 0) { $now } else { $null }); risks = @($risks) }
    shot_judgments = $judgments
    summary = [ordered]@{ counts = [ordered]@{ a_better = $countA; b_better = $countB; equal = $countEqual; unreviewed = $commonShots.Count - @($judgments.Keys).Count }; preferred_run = $preferredRun; overall_notes = $OverallNotes; improvement_requirements = $ImprovementRequirements }
}

$registryRecord = [pscustomobject]@{ comparison_id = $comparisonId; status = $Status; created_at = [DateTime]::Now.ToString('yyyy-MM-dd'); run_ids = @($RunA, $RunB); preferred_run = $preferredRun; risk_state = $comparison.control_assessment.state; path = "evaluations/comparisons/$comparisonId" }
$registry.comparisons = @($registry.comparisons) + $registryRecord
$registry.updated_at = [DateTime]::Now.ToString('yyyy-MM-dd')

if (-not $PSCmdlet.ShouldProcess($targetPath, "Create $comparisonId and register A/B Comparison")) {
    Write-Output "WhatIf: would create $comparisonId for $RunA vs $RunB"
    Write-Output "Common shots: $($commonShots -join ', ')"
    Write-Output "Risks: $($risks.Count)"
    Write-Output "Judged: $(@($judgments.Keys).Count)/$($commonShots.Count)"
    return
}

$tempRoot = Join-Path $repositoryRootFull '.fr-meta-prompt\yuancipu\temp\comparisons'
$tempPath = Join-Path $tempRoot ([Guid]::NewGuid().ToString('N'))
$registryTemp = Join-Path $tempRoot "registry-$([Guid]::NewGuid().ToString('N')).json"
$registryBackup = Join-Path $repositoryRootFull ".registry.$([Guid]::NewGuid().ToString('N')).backup"
$directoryMoved = $false
$registryReplaced = $false
try {
    New-Item -ItemType Directory -Path $tempPath -Force | Out-Null
    Write-Utf8Json -Path (Join-Path $tempPath 'comparison.json') -Value $comparison
    $conclusionLines = @("# $comparisonId", '', "- A：$RunA", "- B：$RunB", "- 可比机位：$($commonShots -join ', ')", "- 结论：A $countA / B $countB / 相当 $countEqual / 未评 $($comparison.summary.counts.unreviewed)", '', '## 总体备注', '', $OverallNotes, '', '## 下一版改进要求', '', $ImprovementRequirements)
    Write-Utf8Text -Path (Join-Path $tempPath 'conclusion.md') -Text (($conclusionLines -join [Environment]::NewLine).TrimEnd() + [Environment]::NewLine)
    Write-Utf8Json -Path $registryTemp -Value $registry
    [IO.Directory]::Move($tempPath, $targetPath)
    $directoryMoved = $true
    [IO.File]::Replace($registryTemp, $registryPath, $registryBackup, $true)
    $registryReplaced = $true
    $contractOutput = Invoke-Validator -Root $repositoryRootFull -ScriptName 'Test-YuancipuContracts.ps1'
    $repositoryOutput = Invoke-Validator -Root $repositoryRootFull -ScriptName 'Test-PromptRepository.ps1'
    Remove-Item -LiteralPath $registryBackup -Force
    Write-Output "Created Comparison: $comparisonId"
    Write-Output "Stable path: evaluations/comparisons/$comparisonId/comparison.json"
    Write-Output ($contractOutput -join [Environment]::NewLine)
    Write-Output ($repositoryOutput -join [Environment]::NewLine)
}
catch {
    if ($registryReplaced -and (Test-Path -LiteralPath $registryBackup -PathType Leaf)) { [IO.File]::Replace($registryBackup, $registryPath, $null, $true) }
    if ($directoryMoved -and (Test-Path -LiteralPath $targetPath -PathType Container)) { Remove-Item -LiteralPath $targetPath -Recurse -Force }
    throw
}
finally {
    foreach ($path in @($tempPath, $registryTemp, $registryBackup)) {
        if (Test-Path -LiteralPath $path -PathType Container) { Remove-Item -LiteralPath $path -Recurse -Force }
        elseif (Test-Path -LiteralPath $path -PathType Leaf) { Remove-Item -LiteralPath $path -Force }
    }
}
