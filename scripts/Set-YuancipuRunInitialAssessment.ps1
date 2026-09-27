[CmdletBinding(SupportsShouldProcess, ConfirmImpact = 'Medium')]
param(
    [Parameter(Mandatory)]
    [string]$InputPath,

    [Parameter(Mandatory)]
    [ValidatePattern('^RUN-\d{8}-\d{3}$')]
    [string]$RunId,

    [Parameter(Mandatory)]
    [ValidatePattern('^[0-9a-f]{64}$')]
    [string]$ExpectedSha256,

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

function Get-Sha256File {
    param([string]$Path)
    $stream = [IO.File]::OpenRead($Path)
    $sha = [Security.Cryptography.SHA256]::Create()
    try {
        return ([BitConverter]::ToString($sha.ComputeHash($stream))).Replace('-', '').ToLowerInvariant()
    }
    finally {
        $sha.Dispose()
        $stream.Dispose()
    }
}

function Write-Utf8Json {
    param([object]$Value, [string]$Path)
    $json = $Value | ConvertTo-Json -Depth 100
    [IO.File]::WriteAllText($Path, $json + [Environment]::NewLine, [Text.UTF8Encoding]::new($false))
}

function Invoke-RepositoryValidation {
    param([string]$Root)
    $validator = Join-Path $Root 'scripts\Test-PromptRepository.ps1'
    if (-not (Test-Path -LiteralPath $validator -PathType Leaf)) {
        throw "Repository validator is missing: $validator"
    }
    $shell = Join-Path $PSHOME 'pwsh.exe'
    if (-not (Test-Path -LiteralPath $shell -PathType Leaf)) {
        $shell = (Get-Command powershell.exe -ErrorAction Stop).Source
    }
    $output = & $shell -NoProfile -ExecutionPolicy Bypass -File $validator -RepositoryRoot $Root 2>&1
    if ($LASTEXITCODE -ne 0) {
        throw "Repository validation failed after initial assessment write.`n$($output -join [Environment]::NewLine)"
    }
    return @($output)
}

$repositoryRootFull = (Resolve-Path -LiteralPath $RepositoryRoot).Path
$inputFull = (Resolve-Path -LiteralPath $InputPath).Path
$registryPath = Join-Path $repositoryRootFull 'registry.json'
if (-not (Test-Path -LiteralPath $registryPath -PathType Leaf)) {
    throw "registry.json is missing: $registryPath"
}

$allowedInputRoot = [IO.Path]::GetFullPath((Join-Path $repositoryRootFull '.fr-meta-prompt\yuancipu\temp\run-initial-assessment')).TrimEnd('\') + '\'
if (-not $inputFull.StartsWith($allowedInputRoot, [StringComparison]::OrdinalIgnoreCase)) {
    throw 'Initial assessment candidate must stay inside the application transaction directory.'
}

try {
    $candidate = Get-Content -LiteralPath $inputFull -Raw -Encoding UTF8 | ConvertFrom-Json
}
catch {
    throw "Initial assessment candidate is not valid JSON: $($_.Exception.Message)"
}
if ([int](Get-PropertyValue -Object $candidate -Name 'schema_version') -ne 1 -or [string]$candidate.run_id -ne $RunId) {
    throw 'Initial assessment candidate identity is invalid.'
}
$notes = [string](Get-PropertyValue -Object $candidate -Name 'notes')
if ($notes.Length -gt 10000) {
    throw 'Initial assessment notes cannot exceed 10000 characters.'
}
$notes = $notes.Trim()

$registry = Get-Content -LiteralPath $registryPath -Raw -Encoding UTF8 | ConvertFrom-Json
$runMatches = @($registry.evaluation_runs | Where-Object { $_.run_id -eq $RunId })
if ($runMatches.Count -ne 1) {
    throw "Run is not uniquely registered: $RunId"
}
$runRoot = [IO.Path]::GetFullPath((Join-Path $repositoryRootFull ([string]$runMatches[0].path -replace '/', '\')))
$expectedRunRoot = [IO.Path]::GetFullPath((Join-Path $repositoryRootFull "evaluations\runs\$RunId"))
if ($runRoot -ne $expectedRunRoot -or -not (Test-Path -LiteralPath $runRoot -PathType Container)) {
    throw "Registered Run path is not canonical: $RunId"
}
$runJsonPath = Join-Path $runRoot 'run.json'
$targetPath = Join-Path $runRoot 'evaluation\human-score.json'
if (-not (Test-Path -LiteralPath $runJsonPath -PathType Leaf) -or -not (Test-Path -LiteralPath $targetPath -PathType Leaf)) {
    throw "Run or human-score.json is missing: $RunId"
}
$run = Get-Content -LiteralPath $runJsonPath -Raw -Encoding UTF8 | ConvertFrom-Json
if ([string]$run.run_id -ne $RunId) {
    throw "Run identity differs from registry: $RunId"
}

$currentSha256 = Get-Sha256File -Path $targetPath
if ($currentSha256 -ne $ExpectedSha256) {
    throw 'Initial assessment was modified externally; saving stopped. Refresh to compare both versions.'
}
$score = Get-Content -LiteralPath $targetPath -Raw -Encoding UTF8 | ConvertFrom-Json
if ([int]$score.schema_version -ne 1 -or [string]$score.run_id -ne $RunId -or [string]$score.reviewer_type -ne 'human') {
    throw "human-score.json identity or schema is invalid: $RunId"
}

$now = [DateTimeOffset]::Now.ToString('o')
$existing = Get-PropertyValue -Object $score -Name 'initial_assessment'
$createdAt = Get-PropertyValue -Object $existing -Name 'created_at'
if ([string]::IsNullOrWhiteSpace([string]$createdAt) -and -not [string]::IsNullOrWhiteSpace($notes)) {
    $createdAt = $now
}
$assessment = [ordered]@{
    schema_version = 1
    status = if ([string]::IsNullOrWhiteSpace($notes)) { 'not_started' } else { 'draft' }
    notes = $notes
    created_at = if ([string]::IsNullOrWhiteSpace([string]$createdAt)) { $null } else { [string]$createdAt }
    updated_at = $now
}
if ($score.PSObject.Properties.Name -contains 'initial_assessment') {
    $score.initial_assessment = $assessment
}
else {
    $score | Add-Member -NotePropertyName initial_assessment -NotePropertyValue $assessment
}

$tempRoot = Join-Path $repositoryRootFull '.fr-meta-prompt\yuancipu\temp\run-initial-assessment'
$operationId = [Guid]::NewGuid().ToString('N')
$tempPath = Join-Path $tempRoot "$RunId-$operationId.json"
$backupPath = Join-Path $runRoot "evaluation\.human-score.$operationId.backup"

if (-not $PSCmdlet.ShouldProcess($targetPath, "Save whole-Run initial assessment for $RunId")) {
    Write-Output "WhatIf: would update initial_assessment in $targetPath"
    Write-Output 'Final human scores and AI scores would not be changed.'
    return
}

New-Item -ItemType Directory -Path $tempRoot -Force | Out-Null
Write-Utf8Json -Value $score -Path $tempPath
$written = $false
try {
    [IO.File]::Replace($tempPath, $targetPath, $backupPath, $true)
    $written = $true
    $validationOutput = Invoke-RepositoryValidation -Root $repositoryRootFull
    if (Test-Path -LiteralPath $backupPath -PathType Leaf) {
        Remove-Item -LiteralPath $backupPath -Force
    }
    Write-Output "Updated Run initial assessment: $RunId"
    Write-Output ($validationOutput -join [Environment]::NewLine)
}
catch {
    if ($written -and (Test-Path -LiteralPath $backupPath -PathType Leaf)) {
        [IO.File]::Replace($backupPath, $targetPath, $null, $true)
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
