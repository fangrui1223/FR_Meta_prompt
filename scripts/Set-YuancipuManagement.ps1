[CmdletBinding(SupportsShouldProcess, ConfirmImpact = 'Medium')]
param(
    [Parameter(Mandatory)]
    [string]$InputPath,

    [string]$RepositoryRoot = (Split-Path -Parent $PSScriptRoot)
)

$ErrorActionPreference = 'Stop'

function Get-PropertyValue {
    param([object]$Object, [string]$Name)
    if ($null -eq $Object) { return $null }
    $property = $Object.PSObject.Properties[$Name]
    if ($null -eq $property) { return $null }
    return $property.Value
}

function Assert-SemanticVersion {
    param([string]$Value, [string]$Context)
    if ($Value -notmatch '^(0|[1-9][0-9]*)\.(0|[1-9][0-9]*)\.(0|[1-9][0-9]*)(?:-[0-9A-Za-z-]+(?:\.[0-9A-Za-z-]+)*)?$') {
        throw "Invalid semantic version in $Context`: $Value"
    }
}

function Write-Utf8Json {
    param([object]$Value, [string]$Path)
    $json = $Value | ConvertTo-Json -Depth 100
    [IO.File]::WriteAllText($Path, $json + [Environment]::NewLine, [Text.UTF8Encoding]::new($false))
}

function Invoke-ContractValidation {
    param([string]$Root)
    $validator = Join-Path $Root 'scripts\Test-YuancipuContracts.ps1'
    if (-not (Test-Path -LiteralPath $validator -PathType Leaf)) {
        throw "Contract validator is missing: $validator"
    }
    $shell = Join-Path $PSHOME 'pwsh.exe'
    if (-not (Test-Path -LiteralPath $shell -PathType Leaf)) {
        $shell = (Get-Command powershell.exe -ErrorAction Stop).Source
    }
    $output = & $shell -NoProfile -ExecutionPolicy Bypass -File $validator -RepositoryRoot $Root 2>&1
    if ($LASTEXITCODE -ne 0) {
        throw "Yuancipu contract validation failed after write.`n$($output -join [Environment]::NewLine)"
    }
    return @($output)
}

$repositoryRootFull = (Resolve-Path -LiteralPath $RepositoryRoot).Path
$inputFull = (Resolve-Path -LiteralPath $InputPath).Path
$registryPath = Join-Path $repositoryRootFull 'registry.json'
if (-not (Test-Path -LiteralPath $registryPath -PathType Leaf)) {
    throw "registry.json is missing: $registryPath"
}

try {
    $candidate = Get-Content -LiteralPath $inputFull -Raw -Encoding UTF8 | ConvertFrom-Json
}
catch {
    throw "Management candidate is not valid JSON: $inputFull — $($_.Exception.Message)"
}
$registry = Get-Content -LiteralPath $registryPath -Raw -Encoding UTF8 | ConvertFrom-Json

if ((Get-PropertyValue -Object $candidate -Name 'schema_version') -ne 1) {
    throw 'Management candidate requires schema_version 1.'
}
$promptId = [string](Get-PropertyValue -Object $candidate -Name 'prompt_id')
if ($promptId -notmatch '^MP-[A-Z0-9]+(?:-[A-Z0-9]+)+-[0-9]{3}$') {
    throw "Invalid management prompt_id: $promptId"
}
$familyMatches = @($registry.prompt_families | Where-Object { $_.prompt_id -eq $promptId })
if ($familyMatches.Count -ne 1) {
    throw "Prompt family is not uniquely registered: $promptId"
}
$family = $familyMatches[0]
$familyPath = Join-Path $repositoryRootFull ($family.path -replace '/', '\')
$expectedFamilyPath = Join-Path $repositoryRootFull "prompts\$promptId"
if ([IO.Path]::GetFullPath($familyPath) -ne [IO.Path]::GetFullPath($expectedFamilyPath)) {
    throw "Registered family path is not the canonical Prompt family path: $($family.path)"
}
if (-not (Test-Path -LiteralPath $familyPath -PathType Container)) {
    throw "Prompt family directory is missing: $familyPath"
}

$expectedSchemaReference = '../../schemas/yuancipu/management-annotations.schema.json'
if ([string](Get-PropertyValue -Object $candidate -Name '$schema') -ne $expectedSchemaReference) {
    throw "management.json must use schema reference: $expectedSchemaReference"
}
if ($null -eq $candidate.family -or $null -eq $candidate.versions) {
    throw 'Management candidate requires family and versions objects.'
}
if ([string]$candidate.family.recommended_version -ne [string]$family.recommended_version) {
    throw 'This command cannot change recommended_version. Use Set-YuancipuRecommendedVersion.ps1 so registry.json and management.json stay atomic.'
}
if (-not [string]::IsNullOrWhiteSpace([string]$family.recommended_version) -and $null -eq $candidate.versions.PSObject.Properties[[string]$family.recommended_version]) {
    throw "Management candidate must include the registered recommended version: $($family.recommended_version)"
}

$allowedGrades = @('', 'C', 'B', 'A', 'S', 'SS', 'SSS')
foreach ($versionProperty in @($candidate.versions.PSObject.Properties)) {
    $version = [string]$versionProperty.Name
    $annotation = $versionProperty.Value
    Assert-SemanticVersion -Value $version -Context 'management versions'
    $versionMatches = @($family.versions | Where-Object { $_.version -eq $version })
    if ($versionMatches.Count -ne 1) {
        throw "Management candidate points to an unregistered version: $promptId@$version"
    }
    $manifestPath = Join-Path $repositoryRootFull ($versionMatches[0].manifest -replace '/', '\')
    if (-not (Test-Path -LiteralPath $manifestPath -PathType Leaf)) {
        throw "Version manifest is missing: $manifestPath"
    }
    $manifest = Get-Content -LiteralPath $manifestPath -Raw -Encoding UTF8 | ConvertFrom-Json
    $manifestType = [string](Get-PropertyValue -Object $manifest -Name 'content_type')
    if ([string]::IsNullOrWhiteSpace($manifestType)) { $manifestType = 'prompt' }
    if ([string]$annotation.content_type -ne $manifestType) {
        throw "Management content_type differs from manifest for $promptId@$version"
    }
    if ($allowedGrades -notcontains [string]$annotation.satisfaction_grade) {
        throw "Invalid satisfaction grade for $promptId@$version"
    }
    $expectedMaster = if ($manifestType -eq 'skill') { 'en-US' } else { 'zh-CN' }
    if ([string]$annotation.language_workflow.master_language -ne $expectedMaster) {
        throw "Wrong master language for $promptId@$version; expected $expectedMaster"
    }
    $representativeRun = [string]$annotation.representative_run
    if (-not [string]::IsNullOrWhiteSpace($representativeRun)) {
        $runMatches = @($registry.evaluation_runs | Where-Object { $_.run_id -eq $representativeRun })
        if ($runMatches.Count -ne 1) {
            throw "Representative Run is not registered: $representativeRun"
        }
        if ([string]$runMatches[0].prompt_reference -notmatch ('^' + [regex]::Escape("$promptId@$version") + '#')) {
            throw "Representative Run does not belong to $promptId@$version`: $representativeRun"
        }
    }
}

$candidate.updated_at = [DateTimeOffset]::Now.ToString('o')
$targetPath = Join-Path $familyPath 'management.json'
$tempRoot = Join-Path $repositoryRootFull '.fr-meta-prompt\yuancipu\temp\management'
$operationId = [Guid]::NewGuid().ToString('N')
$tempPath = Join-Path $tempRoot "$promptId-$operationId.json"
$backupPath = Join-Path $familyPath ".management.$operationId.backup"

if (-not $PSCmdlet.ShouldProcess($targetPath, "Validate and atomically replace management annotations for $promptId")) {
    Write-Output "WhatIf: would write $targetPath"
    Write-Output "Versions: $(@($candidate.versions.PSObject.Properties).Count)"
    Write-Output 'registry.json would not be changed.'
    return
}

New-Item -ItemType Directory -Path $tempRoot -Force | Out-Null
Write-Utf8Json -Value $candidate -Path $tempPath
$written = $false
$hadOriginal = Test-Path -LiteralPath $targetPath -PathType Leaf
try {
    if ($hadOriginal) {
        [IO.File]::Replace($tempPath, $targetPath, $backupPath, $true)
    }
    else {
        [IO.File]::Move($tempPath, $targetPath)
    }
    $written = $true
    $validationOutput = Invoke-ContractValidation -Root $repositoryRootFull
    if (Test-Path -LiteralPath $backupPath -PathType Leaf) {
        Remove-Item -LiteralPath $backupPath -Force
    }
    Write-Output "Updated management annotations: $targetPath"
    Write-Output ($validationOutput -join [Environment]::NewLine)
}
catch {
    if ($written) {
        if ($hadOriginal -and (Test-Path -LiteralPath $backupPath -PathType Leaf)) {
            [IO.File]::Replace($backupPath, $targetPath, $null, $true)
        }
        elseif (-not $hadOriginal -and (Test-Path -LiteralPath $targetPath -PathType Leaf)) {
            Remove-Item -LiteralPath $targetPath -Force
        }
    }
    throw
}
finally {
    if (Test-Path -LiteralPath $tempPath -PathType Leaf) {
        Remove-Item -LiteralPath $tempPath -Force
    }
    if (Test-Path -LiteralPath $backupPath -PathType Leaf) {
        Remove-Item -LiteralPath $backupPath -Force
    }
}
