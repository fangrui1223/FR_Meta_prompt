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
    [string]$NewVersion,

    [string]$YuancipuExecutable
)

$ErrorActionPreference = 'Stop'
$repositoryRoot = Split-Path -Parent $PSScriptRoot
$familyPath = Join-Path $repositoryRoot "prompts\$PromptId"
$sourcePath = Join-Path $familyPath "versions\$ParentVersion"
$targetPath = Join-Path $familyPath "versions\$NewVersion"
$registryPath = Join-Path $repositoryRoot 'registry.json'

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
$expectedRegistrySha256 = Get-Sha256File -Path $registryPath
$family = @($registry.prompt_families | Where-Object { $_.prompt_id -eq $PromptId })
if ($family.Count -ne 1) {
    throw "Expected exactly one registry entry for $PromptId, found $($family.Count)."
}


$parentRecords = @($family[0].versions | Where-Object { $_.version -eq $ParentVersion })
if ($parentRecords.Count -ne 1) {
    throw "Parent version must be registered exactly once: $PromptId@$ParentVersion"
}
$registeredSourcePath = [IO.Path]::GetFullPath((Join-Path $repositoryRoot ([string]$parentRecords[0].path)))
if (-not $registeredSourcePath.Equals([IO.Path]::GetFullPath($sourcePath), [StringComparison]::OrdinalIgnoreCase)) {
    throw 'Registered parent path does not match the canonical version directory.'
}
$parentManifestPath = Join-Path $sourcePath 'manifest.json'
$parentManifest = [IO.File]::ReadAllText($parentManifestPath) | ConvertFrom-Json
if ($parentManifest.prompt_id -ne $PromptId -or $parentManifest.version -ne $ParentVersion) {
    throw 'Parent manifest identity does not match the requested version.'
}
$requiresResourceCompiler = (
    $null -ne $parentManifest.fusion -or
    $null -ne $parentManifest.resource_binding -or
    $null -ne $parentManifest.controlled_action_contract -or
    $null -ne $parentManifest.fit_card_contract -or
    $parentManifest.input_contract.embedded_fit_card_required -eq $true -or
    (Test-Path -LiteralPath (Join-Path $sourcePath 'source/resource-lock.json') -PathType Leaf)
)
if ($requiresResourceCompiler) {
    . (Join-Path $PSScriptRoot 'ResourceIteration.Common.ps1')
    $preflight = Invoke-MetaPromptResourceCompiler -RepositoryRoot $repositoryRoot -Operation preflight -PromptId $PromptId -ParentVersion $ParentVersion -YuancipuExecutable $YuancipuExecutable
    Assert-MetaPromptResourcePreflight -Result $preflight
    Write-Output ("Current selected resources: " + ((@($preflight.dependencies) | ForEach-Object { "$($_.id)#revision-$($_.revision)" }) -join ', '))
    if (-not $PSCmdlet.ShouldProcess($targetPath, "Compile $PromptId@$NewVersion from current resources and parent $ParentVersion")) {
        Write-Output "WhatIf: resource compatibility passed; would compile $PromptId@$NewVersion with current structured resources."
        Write-Output 'Parent version and source files would remain unchanged.'
        return
    }
    $result = Invoke-MetaPromptResourceCompiler -RepositoryRoot $repositoryRoot -Operation create -PromptId $PromptId -ParentVersion $ParentVersion -TargetVersion $NewVersion -ExpectedFingerprint ([string]$preflight.fingerprint) -YuancipuExecutable $YuancipuExecutable
    Write-Output "Created resource draft: $PromptId@$NewVersion"
    Write-Output ($result | ConvertTo-Json -Depth 30)
    Write-Output 'Next: edit only the new source/rules bilingual rule sources, run Complete-MetaPromptVersion.ps1, and run Test-MetaPromptResourceFreshness.ps1 before reporting completion, updating active context, or committing.'
    return
}

$targetDescription = "$PromptId@$NewVersion draft cloned from $ParentVersion"
if (-not $PSCmdlet.ShouldProcess($targetPath, "Create $targetDescription")) {
    Write-Output "WhatIf: would create $targetDescription"
    Write-Output "Registry: would add one draft record and set latest_draft to $NewVersion"
    Write-Output 'Parent version and source files would remain unchanged.'
    return
}

$operationId = [Guid]::NewGuid().ToString('N')
$stagingPath = Join-Path (Split-Path -Parent $targetPath) ".$NewVersion.$operationId.tmp"
$registryTemp = Join-Path $repositoryRoot ".registry.$operationId.tmp"
$registryBackup = Join-Path $repositoryRoot ".registry.$operationId.backup"
$directoryMoved = $false
$registryReplaced = $false

try {
    Copy-Item -LiteralPath $sourcePath -Destination $stagingPath -Recurse

    $manifestPath = Join-Path $stagingPath 'manifest.json'
    $manifest = Get-Content -LiteralPath $manifestPath -Raw | ConvertFrom-Json
    $manifest.version = $NewVersion
    $manifest.status = 'draft'
    $manifest.created_at = [DateTime]::UtcNow.ToString('yyyy-MM-dd')
    $manifest.parent_version = $ParentVersion
    $manifest.initial_evaluation_evidence_status = 'untested'
    $manifest.change_summary = "Draft cloned from $PromptId@$ParentVersion; describe changes before release."
    $manifest.PSObject.Properties.Remove('iteration_record')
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
    $registry | ConvertTo-Json -Depth 40 | Set-Content -LiteralPath $registryTemp -Encoding utf8

    $currentRegistrySha256 = Get-Sha256File -Path $registryPath
    if ($currentRegistrySha256 -ne $expectedRegistrySha256) {
        throw 'registry.json changed while the draft was being prepared. No version was created.'
    }

    [IO.Directory]::Move($stagingPath, $targetPath)
    $directoryMoved = $true
    [IO.File]::Replace($registryTemp, $registryPath, $registryBackup, $true)
    $registryReplaced = $true

    Remove-Item -LiteralPath $registryBackup -Force
    Write-Output "Created draft: $PromptId@$NewVersion"
    Write-Output "Parent remains unchanged: $PromptId@$ParentVersion"
    Write-Output 'Next: edit the Chinese source, synchronize English, write this iteration_record from confirmed conversation facts and the final diff, update CHANGELOG, calculate hashes, validate, and obtain release approval.'
}
catch {
    if ($registryReplaced -and (Test-Path -LiteralPath $registryBackup -PathType Leaf)) {
        [IO.File]::Replace($registryBackup, $registryPath, $null, $true)
    }
    if ($directoryMoved -and (Test-Path -LiteralPath $targetPath -PathType Container)) {
        Remove-Item -LiteralPath $targetPath -Recurse -Force
    }
    throw
}
finally {
    foreach ($path in @($stagingPath, $registryTemp, $registryBackup)) {
        if (Test-Path -LiteralPath $path -PathType Container) {
            Remove-Item -LiteralPath $path -Recurse -Force
        }
        elseif (Test-Path -LiteralPath $path -PathType Leaf) {
            Remove-Item -LiteralPath $path -Force
        }
    }
}
