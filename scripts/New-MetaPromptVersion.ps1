[CmdletBinding(SupportsShouldProcess = $true, ConfirmImpact = 'Medium')]
param(
    [Parameter(Mandatory = $true)]
    [ValidatePattern('^MP-[A-Z0-9]+(?:-[A-Z0-9]+)+-\d{3}$')]
    [string]$PromptId,

    [Parameter(Mandatory = $true)]
    [ValidatePattern('^\d+\.\d+\.\d+(?:-[0-9A-Za-z.-]+)?$')]
    [string]$ParentVersion,

    [Parameter(Mandatory = $true)]
    [ValidatePattern('^\d+\.\d+\.\d+(?:-[0-9A-Za-z.-]+)?$')]
    [string]$NewVersion
)

$ErrorActionPreference = 'Stop'
$repositoryRoot = Split-Path -Parent $PSScriptRoot
$familyPath = Join-Path $repositoryRoot "prompts\$PromptId"
$sourcePath = Join-Path $familyPath "versions\$ParentVersion"
$targetPath = Join-Path $familyPath "versions\$NewVersion"
$registryPath = Join-Path $repositoryRoot 'registry.json'

if ($ParentVersion -eq $NewVersion) {
    throw 'ParentVersion and NewVersion must be different.'
}

if (-not (Test-Path -LiteralPath $sourcePath -PathType Container)) {
    throw "Parent version does not exist: $sourcePath"
}

if (Test-Path -LiteralPath $targetPath) {
    throw "Target version already exists and will not be overwritten: $targetPath"
}

if (-not (Test-Path -LiteralPath $registryPath -PathType Leaf)) {
    throw "Registry does not exist: $registryPath"
}

$registry = Get-Content -LiteralPath $registryPath -Raw | ConvertFrom-Json
$family = @($registry.prompt_families | Where-Object { $_.prompt_id -eq $PromptId })
if ($family.Count -ne 1) {
    throw "Expected exactly one registry entry for $PromptId, found $($family.Count)."
}

$targetDescription = "$PromptId@$NewVersion draft cloned from $ParentVersion"
if (-not $PSCmdlet.ShouldProcess($targetPath, "Create $targetDescription")) {
    Write-Output "WhatIf: would create $targetDescription"
    return
}

Copy-Item -LiteralPath $sourcePath -Destination $targetPath -Recurse

$manifestPath = Join-Path $targetPath 'manifest.json'
$manifest = Get-Content -LiteralPath $manifestPath -Raw | ConvertFrom-Json
$manifest.version = $NewVersion
$manifest.status = 'draft'
$manifest.created_at = [DateTime]::UtcNow.ToString('yyyy-MM-dd')
$manifest.parent_version = $ParentVersion
$manifest.initial_evaluation_evidence_status = 'untested'
$manifest.change_summary = "Draft cloned from $PromptId@$ParentVersion; describe changes before release."
$manifest.content_hashes = [PSCustomObject]@{}
$manifest | ConvertTo-Json -Depth 30 | Set-Content -LiteralPath $manifestPath -Encoding utf8

$relativeVersionPath = "prompts/$PromptId/versions/$NewVersion"
$newVersionRecord = [PSCustomObject]@{
    version = $NewVersion
    status = 'draft'
    created_at = [DateTime]::UtcNow.ToString('yyyy-MM-dd')
    path = $relativeVersionPath
    manifest = "$relativeVersionPath/manifest.json"
}

$family[0].versions = @($family[0].versions) + $newVersionRecord
$family[0].latest_draft = $NewVersion
$registry.updated_at = [DateTime]::UtcNow.ToString('yyyy-MM-dd')
$registry | ConvertTo-Json -Depth 40 | Set-Content -LiteralPath $registryPath -Encoding utf8

Write-Output "Created draft: $PromptId@$NewVersion"
Write-Output "Parent remains unchanged: $PromptId@$ParentVersion"
Write-Output 'Next: edit the Chinese source, synchronize English, update CHANGELOG, calculate hashes, validate, and obtain release approval.'
