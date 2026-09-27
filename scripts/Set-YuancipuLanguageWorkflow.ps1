[CmdletBinding(SupportsShouldProcess, ConfirmImpact = 'Medium')]
param(
    [Parameter(Mandatory)]
    [string]$ManifestCandidatePath,

    [Parameter(Mandatory)]
    [string]$ManagementCandidatePath,

    [Parameter(Mandatory)]
    [ValidatePattern('^[0-9a-fA-F]{64}$')]
    [string]$ExpectedManifestSha256,

    [Parameter(Mandatory)]
    [string]$ExpectedManagementSha256,

    [string]$RepositoryRoot = (Split-Path -Parent $PSScriptRoot)
)

$ErrorActionPreference = 'Stop'

function Get-Sha256 {
    param([Parameter(Mandatory)][string]$Path)
    $stream = [IO.File]::OpenRead($Path)
    try {
        $algorithm = [Security.Cryptography.SHA256]::Create()
        try {
            return ([BitConverter]::ToString($algorithm.ComputeHash($stream))).Replace('-', '').ToLowerInvariant()
        }
        finally {
            $algorithm.Dispose()
        }
    }
    finally {
        $stream.Dispose()
    }
}

function Read-Json {
    param([Parameter(Mandatory)][string]$Path, [Parameter(Mandatory)][string]$Label)
    try {
        return Get-Content -LiteralPath $Path -Raw -Encoding UTF8 | ConvertFrom-Json
    }
    catch {
        throw "$Label is not valid JSON: $Path — $($_.Exception.Message)"
    }
}

function ConvertTo-CanonicalJson {
    param([Parameter(Mandatory)][object]$Value)
    return (ConvertTo-SortedJsonValue -Value $Value) | ConvertTo-Json -Depth 100 -Compress
}

function ConvertTo-SortedJsonValue {
    param([AllowNull()][object]$Value)
    if ($null -eq $Value -or $Value -is [string] -or $Value -is [ValueType]) {
        return $Value
    }
    if ($Value -is [System.Collections.IDictionary]) {
        $ordered = [ordered]@{}
        foreach ($key in @($Value.Keys | Sort-Object)) {
            $ordered[[string]$key] = ConvertTo-SortedJsonValue -Value $Value[$key]
        }
        return [pscustomobject]$ordered
    }
    if ($Value -is [System.Collections.IEnumerable] -and $Value -isnot [pscustomobject]) {
        return @($Value | ForEach-Object { ConvertTo-SortedJsonValue -Value $_ })
    }
    $result = [ordered]@{}
    foreach ($property in @($Value.PSObject.Properties | Sort-Object Name)) {
        $result[$property.Name] = ConvertTo-SortedJsonValue -Value $property.Value
    }
    return [pscustomobject]$result
}

function Copy-JsonObject {
    param([Parameter(Mandatory)][object]$Value)
    return (ConvertTo-CanonicalJson -Value $Value) | ConvertFrom-Json
}

function Assert-CandidatePath {
    param([Parameter(Mandatory)][string]$Path, [Parameter(Mandatory)][string]$TempRoot)
    $full = [IO.Path]::GetFullPath($Path)
    $rootWithSeparator = [IO.Path]::GetFullPath($TempRoot).TrimEnd('\', '/') + [IO.Path]::DirectorySeparatorChar
    if (-not $full.StartsWith($rootWithSeparator, [StringComparison]::OrdinalIgnoreCase)) {
        throw "Candidate path is outside the controlled language-workflow directory: $full"
    }
    if (-not (Test-Path -LiteralPath $full -PathType Leaf)) {
        throw "Candidate file is missing: $full"
    }
    return $full
}

function Resolve-ContainedFile {
    param(
        [Parameter(Mandatory)][string]$BaseDirectory,
        [Parameter(Mandatory)][string]$RelativePath,
        [Parameter(Mandatory)][string]$Context
    )
    if ([IO.Path]::IsPathRooted($RelativePath) -or @($RelativePath -split '[\\/]' | Where-Object { $_ -eq '..' }).Count -gt 0) {
        throw "$Context path escapes the version directory: $RelativePath"
    }
    $base = [IO.Path]::GetFullPath($BaseDirectory).TrimEnd('\', '/')
    $target = [IO.Path]::GetFullPath((Join-Path $base ($RelativePath -replace '/', '\')))
    if (-not $target.StartsWith($base + [IO.Path]::DirectorySeparatorChar, [StringComparison]::OrdinalIgnoreCase)) {
        throw "$Context path escapes the version directory: $RelativePath"
    }
    if (-not (Test-Path -LiteralPath $target -PathType Leaf)) {
        throw "$Context file is missing: $RelativePath"
    }
    return $target
}

function Assert-DeclaredHash {
    param(
        [Parameter(Mandatory)][object]$Manifest,
        [Parameter(Mandatory)][string]$VersionDirectory,
        [Parameter(Mandatory)][string]$RelativePath,
        [Parameter(Mandatory)][string]$Context
    )
    $property = $Manifest.content_hashes.PSObject.Properties[$RelativePath]
    if ($null -eq $property -or [string]$property.Value -notmatch '^sha256:[0-9a-f]{64}$') {
        throw "$Context has no valid content hash: $RelativePath"
    }
    $target = Resolve-ContainedFile -BaseDirectory $VersionDirectory -RelativePath $RelativePath -Context $Context
    $actual = 'sha256:' + (Get-Sha256 -Path $target)
    if ($actual -ne [string]$property.Value) {
        throw "$Context content hash mismatch: $RelativePath"
    }
}

function Invoke-Validation {
    param([Parameter(Mandatory)][string]$Root)
    $shell = Join-Path $PSHOME 'pwsh.exe'
    if (-not (Test-Path -LiteralPath $shell -PathType Leaf)) {
        $shell = (Get-Command powershell.exe -ErrorAction Stop).Source
    }
    foreach ($relative in @('scripts\Test-YuancipuContracts.ps1', 'scripts\Test-PromptRepository.ps1')) {
        $validator = Join-Path $Root $relative
        if (-not (Test-Path -LiteralPath $validator -PathType Leaf)) {
            throw "Validation script is missing: $validator"
        }
        $previousPreference = $ErrorActionPreference
        try {
            $ErrorActionPreference = 'Continue'
            $output = & $shell -NoProfile -ExecutionPolicy Bypass -File $validator -RepositoryRoot $Root 2>&1
            $validationExitCode = $LASTEXITCODE
        }
        finally {
            $ErrorActionPreference = $previousPreference
        }
        if ($validationExitCode -ne 0) {
            throw ("Validation failed after language-workflow write: $relative" + [Environment]::NewLine + ($output -join [Environment]::NewLine))
        }
    }
}

$repositoryRootFull = (Resolve-Path -LiteralPath $RepositoryRoot).Path
$registryPath = Join-Path $repositoryRootFull 'registry.json'
if (-not (Test-Path -LiteralPath $registryPath -PathType Leaf)) {
    throw "registry.json is missing: $registryPath"
}
$tempRoot = Join-Path $repositoryRootFull '.fr-meta-prompt\yuancipu\temp\language-workflow'
$manifestCandidateFull = Assert-CandidatePath -Path $ManifestCandidatePath -TempRoot $tempRoot
$managementCandidateFull = Assert-CandidatePath -Path $ManagementCandidatePath -TempRoot $tempRoot
$manifestCandidate = Read-Json -Path $manifestCandidateFull -Label 'Manifest candidate'
$managementCandidate = Read-Json -Path $managementCandidateFull -Label 'Management candidate'
$registry = Read-Json -Path $registryPath -Label 'registry.json'

$promptId = [string]$manifestCandidate.prompt_id
$version = [string]$manifestCandidate.version
$familyMatches = @($registry.prompt_families | Where-Object { [string]$_.prompt_id -eq $promptId })
if ($familyMatches.Count -ne 1) {
    throw "Prompt family is not uniquely registered: $promptId"
}
$family = $familyMatches[0]
$versionMatches = @($family.versions | Where-Object { [string]$_.version -eq $version })
if ($versionMatches.Count -ne 1) {
    throw "Version is not uniquely registered: $promptId@$version"
}
$record = $versionMatches[0]
$manifestPath = [IO.Path]::GetFullPath((Join-Path $repositoryRootFull ($record.manifest -replace '/', '\')))
$familyPath = [IO.Path]::GetFullPath((Join-Path $repositoryRootFull ($family.path -replace '/', '\')))
$expectedFamilyPath = [IO.Path]::GetFullPath((Join-Path $repositoryRootFull "prompts\$promptId"))
if ($familyPath -ne $expectedFamilyPath -or -not (Test-Path -LiteralPath $manifestPath -PathType Leaf)) {
    throw "Registered Prompt family or Manifest path is not canonical: $promptId@$version"
}
$managementPath = Join-Path $familyPath 'management.json'
$currentManifestHash = Get-Sha256 -Path $manifestPath
if ($currentManifestHash -ne $ExpectedManifestSha256.ToLowerInvariant()) {
    throw 'Language state changed externally: Manifest fingerprint no longer matches.'
}
$hadManagement = Test-Path -LiteralPath $managementPath -PathType Leaf
if ($ExpectedManagementSha256 -eq 'missing') {
    if ($hadManagement) {
        throw 'Language state changed externally: management.json now exists.'
    }
}
elseif ($ExpectedManagementSha256 -notmatch '^[0-9a-fA-F]{64}$') {
    throw 'ExpectedManagementSha256 must be a SHA-256 value or missing.'
}
elseif (-not $hadManagement -or (Get-Sha256 -Path $managementPath) -ne $ExpectedManagementSha256.ToLowerInvariant()) {
    throw 'Language state changed externally: management.json fingerprint no longer matches.'
}

$currentManifest = Read-Json -Path $manifestPath -Label 'Current Manifest'
if ([string]$currentManifest.prompt_id -ne $promptId -or [string]$currentManifest.version -ne $version) {
    throw "Current Manifest identity does not match: $promptId@$version"
}
if ([string]$manifestCandidate.status -ne [string]$currentManifest.status -or [string]$record.status -ne [string]$currentManifest.status) {
    throw "Language workflow cannot change lifecycle status: $promptId@$version"
}
if (@('draft', 'release-candidate') -notcontains [string]$currentManifest.status) {
    throw "Only draft or release-candidate can change language workflow: $promptId@$version"
}
$contentType = [string]$currentManifest.content_type
if ([string]::IsNullOrWhiteSpace($contentType)) { $contentType = 'prompt' }
if ([string]$manifestCandidate.content_type -ne [string]$currentManifest.content_type) {
    throw 'Language workflow cannot change content_type.'
}
if ([string]$managementCandidate.prompt_id -ne $promptId) {
    throw 'Management candidate identity does not match Manifest.'
}
$annotationProperty = $managementCandidate.versions.PSObject.Properties[$version]
if ($null -eq $annotationProperty) {
    throw "Management candidate is missing version: $promptId@$version"
}
$annotation = $annotationProperty.Value
if ([string]$annotation.content_type -ne $contentType) {
    throw 'Management candidate content_type does not match Manifest.'
}
if ([string]$managementCandidate.family.recommended_version -ne [string]$family.recommended_version) {
    throw 'Language workflow cannot change the recommended version mirror.'
}

$versionDirectory = Split-Path -Parent $manifestPath
if ($contentType -eq 'skill') {
    if ([string]$manifestCandidate.authority.master_language -ne 'en-US' -or
        [string]$manifestCandidate.authority.entrypoint -ne 'SKILL.md' -or
        [string]$manifestCandidate.authority.review_language -ne 'zh-CN') {
        throw 'Skill language authority must remain English SKILL.md with Chinese review.'
    }
    foreach ($relativePath in @(
        [string]$manifestCandidate.package.entrypoint,
        [string]$manifestCandidate.package.review_file,
        [string]$manifestCandidate.package.source_prompt_files.'zh-CN',
        [string]$manifestCandidate.package.source_prompt_files.'en-US'
    )) {
        Assert-DeclaredHash -Manifest $manifestCandidate -VersionDirectory $versionDirectory -RelativePath $relativePath -Context 'Skill package'
    }
    $semantic = [string]$annotation.language_workflow.semantic_review
    $secondary = [string]$annotation.language_workflow.secondary_languages.'zh-CN'
    if ([string]$annotation.language_workflow.master_language -ne 'en-US' -or
        [string]$manifestCandidate.release_readiness.semantic_review -ne $semantic) {
        throw 'Skill Manifest and management language states are inconsistent.'
    }
    if (($semantic -eq 'passed' -and $secondary -ne 'synced') -or
        ($semantic -eq 'pending' -and $secondary -ne 'pending_semantic_review') -or
        ($semantic -eq 'failed' -and $secondary -ne 'pending_semantic_review')) {
        throw 'Skill secondary-language state does not match semantic review.'
    }
    $allowedManifest = Copy-JsonObject -Value $currentManifest
    $allowedManifest.release_readiness.semantic_review = $manifestCandidate.release_readiness.semantic_review
}
elseif ($contentType -eq 'prompt') {
    if ([string]$manifestCandidate.source_language -ne 'zh-CN') {
        throw 'Prompt source language must remain zh-CN.'
    }
    foreach ($language in @('zh-CN', 'en-US')) {
        $relativePath = [string]$manifestCandidate.files.$language
        Assert-DeclaredHash -Manifest $manifestCandidate -VersionDirectory $versionDirectory -RelativePath $relativePath -Context "Prompt $language"
    }
    $semantic = [string]$annotation.language_workflow.semantic_review
    $secondary = [string]$annotation.language_workflow.secondary_languages.'en-US'
    $englishDeclared = @($manifestCandidate.synced_languages) -contains 'en-US'
    if ([string]$annotation.language_workflow.master_language -ne 'zh-CN') {
        throw 'Prompt management master language must remain zh-CN.'
    }
    if (($semantic -eq 'passed' -and ($secondary -ne 'synced' -or -not $englishDeclared)) -or
        ($semantic -eq 'pending' -and ($secondary -ne 'pending_semantic_review' -or $englishDeclared)) -or
        ($semantic -eq 'failed' -and ($secondary -ne 'pending_sync' -or $englishDeclared))) {
        throw 'Prompt Manifest and management language states are inconsistent.'
    }
    $allowedManifest = Copy-JsonObject -Value $currentManifest
    $allowedManifest.source_language = $manifestCandidate.source_language
    $allowedManifest.synced_languages = $manifestCandidate.synced_languages
}
else {
    throw "Unsupported content_type: $contentType"
}
if ((ConvertTo-CanonicalJson -Value $allowedManifest) -ne (ConvertTo-CanonicalJson -Value $manifestCandidate)) {
    throw 'Manifest candidate changes fields outside the language workflow.'
}

if ($hadManagement) {
    $currentManagement = Read-Json -Path $managementPath -Label 'Current management.json'
    $allowedManagement = Copy-JsonObject -Value $currentManagement
    $allowedManagement.updated_at = $managementCandidate.updated_at
    $allowedVersion = $allowedManagement.versions.PSObject.Properties[$version].Value
    $allowedVersion.language_workflow = $annotation.language_workflow
    $allowedVersion.updated_at = $annotation.updated_at
    if ((ConvertTo-CanonicalJson -Value $allowedManagement) -ne (ConvertTo-CanonicalJson -Value $managementCandidate)) {
        throw 'Management candidate changes fields outside the target language workflow.'
    }
}

$operationId = [Guid]::NewGuid().ToString('N')
$manifestBackup = Join-Path $versionDirectory ".manifest.language-$operationId.backup"
$managementBackup = Join-Path $familyPath ".management.language-$operationId.backup"
$manifestWritten = $false
$managementWritten = $false

if (-not $PSCmdlet.ShouldProcess("$promptId@$version", "Atomically update Manifest and management language workflow")) {
    Write-Output "WhatIf: would update language workflow for $promptId@$version ($contentType)"
    Write-Output "Semantic review: $semantic"
    return
}

try {
    try {
        [IO.File]::Replace([string]$manifestCandidateFull, [string]$manifestPath, [string]$manifestBackup, $true)
    }
    catch {
        throw ("Manifest atomic replace failed. candidate=[" + [string]$manifestCandidateFull + "] length=" + ([string]$manifestCandidateFull).Length +
            "; target=[" + [string]$manifestPath + "] length=" + ([string]$manifestPath).Length +
            "; backup=[" + [string]$manifestBackup + "] length=" + ([string]$manifestBackup).Length +
            "; reason=" + $_.Exception.GetBaseException().Message)
    }
    $manifestWritten = $true
    if ($hadManagement) {
        [IO.File]::Replace([string]$managementCandidateFull, [string]$managementPath, [string]$managementBackup, $true)
    }
    else {
        [IO.File]::Move($managementCandidateFull, $managementPath)
    }
    $managementWritten = $true
    Invoke-Validation -Root $repositoryRootFull
    if (Test-Path -LiteralPath $manifestBackup -PathType Leaf) {
        Remove-Item -LiteralPath $manifestBackup -Force
    }
    if (Test-Path -LiteralPath $managementBackup -PathType Leaf) {
        Remove-Item -LiteralPath $managementBackup -Force
    }
    Write-Output "Updated language workflow: $promptId@$version ($semantic)"
}
catch {
    $operationError = $_
    if ($managementWritten) {
        if ($hadManagement -and (Test-Path -LiteralPath $managementBackup -PathType Leaf)) {
            [IO.File]::Copy($managementBackup, $managementPath, $true)
            Remove-Item -LiteralPath $managementBackup -Force
        }
        elseif (-not $hadManagement -and (Test-Path -LiteralPath $managementPath -PathType Leaf)) {
            Remove-Item -LiteralPath $managementPath -Force
        }
    }
    if ($manifestWritten -and (Test-Path -LiteralPath $manifestBackup -PathType Leaf)) {
        [IO.File]::Copy($manifestBackup, $manifestPath, $true)
        Remove-Item -LiteralPath $manifestBackup -Force
    }
    throw $operationError
}
finally {
    foreach ($path in @($manifestCandidateFull, $managementCandidateFull, $manifestBackup, $managementBackup)) {
        if (Test-Path -LiteralPath $path -PathType Leaf) {
            Remove-Item -LiteralPath $path -Force
        }
    }
}
