[CmdletBinding(SupportsShouldProcess, ConfirmImpact = 'Medium')]
param(
    [Parameter(Mandatory)]
    [ValidatePattern('^MP-[A-Z0-9]+(?:-[A-Z0-9]+)+-[0-9]{3}$')]
    [string]$PromptId,

    [Parameter(Mandatory)]
    [ValidatePattern('^(0|[1-9][0-9]*)\.(0|[1-9][0-9]*)\.(0|[1-9][0-9]*)(?:-[0-9A-Za-z-]+(?:\.[0-9A-Za-z-]+)*)?$')]
    [string]$Version,

    [Parameter(Mandatory)]
    [ValidateSet('zh-CN', 'en-US', 'skill', 'skill-review-zh-CN')]
    [string]$Language,

    [Parameter(Mandatory)]
    [string]$CandidatePath,

    [Parameter(Mandatory)]
    [ValidatePattern('^[0-9a-f]{64}$')]
    [string]$ExpectedContentSha256,

    [Parameter(Mandatory)]
    [ValidatePattern('^[0-9a-f]{64}$')]
    [string]$ExpectedManifestSha256,

    [string]$RepositoryRoot = (Split-Path -Parent $PSScriptRoot)
)

$ErrorActionPreference = 'Stop'

function Read-JsonPreserveStrings {
    param([string]$Path)
    $raw = Get-Content -LiteralPath $Path -Raw -Encoding UTF8
    if ((Get-Command ConvertFrom-Json).Parameters.ContainsKey('DateKind')) {
        return $raw | ConvertFrom-Json -DateKind String
    }
    return $raw | ConvertFrom-Json
}

function Write-Utf8Json {
    param([string]$Path, [object]$Value)
    $json = $Value | ConvertTo-Json -Depth 100
    [IO.File]::WriteAllText($Path, $json + [Environment]::NewLine, [Text.UTF8Encoding]::new($false))
}

function Get-Sha256 {
    param([string]$Path)
    $stream = [IO.File]::OpenRead($Path)
    $algorithm = [Security.Cryptography.SHA256]::Create()
    try {
        $hash = $algorithm.ComputeHash($stream)
        return ([BitConverter]::ToString($hash) -replace '-', '').ToLowerInvariant()
    }
    finally {
        $algorithm.Dispose()
        $stream.Dispose()
    }
}

function Resolve-ContainedPath {
    param([string]$BaseDirectory, [string]$RelativePath, [string]$Context)
    if ([string]::IsNullOrWhiteSpace($RelativePath) -or [IO.Path]::IsPathRooted($RelativePath) -or $RelativePath.Contains('\') -or $RelativePath -match '(^|/)\.\.(/|$)') {
        throw ("Invalid relative path in {0}: {1}" -f $Context, $RelativePath)
    }
    $baseFull = [IO.Path]::GetFullPath($BaseDirectory).TrimEnd('\') + '\'
    $resolved = [IO.Path]::GetFullPath((Join-Path $BaseDirectory ($RelativePath -replace '/', '\')))
    if (-not $resolved.StartsWith($baseFull, [StringComparison]::OrdinalIgnoreCase)) {
        throw ("Path escapes {0}: {1}" -f $Context, $RelativePath)
    }
    return $resolved
}

function Invoke-Validator {
    param([string]$Root, [string]$ScriptName)
    $validator = Join-Path $Root "scripts\$ScriptName"
    if (-not (Test-Path -LiteralPath $validator -PathType Leaf)) {
        throw "Validator is missing: $validator"
    }
    $shell = Join-Path $PSHOME 'pwsh.exe'
    if (-not (Test-Path -LiteralPath $shell -PathType Leaf)) {
        $shell = (Get-Command powershell.exe -ErrorAction Stop).Source
    }
    $output = & $shell -NoProfile -ExecutionPolicy Bypass -File $validator -RepositoryRoot $Root 2>&1
    if ($LASTEXITCODE -ne 0) {
        throw ("{0} failed after Prompt draft save.{1}{2}" -f $ScriptName, [Environment]::NewLine, ($output -join [Environment]::NewLine))
    }
    return @($output)
}

$repositoryRootFull = [IO.Path]::GetFullPath($RepositoryRoot)
if (-not (Test-Path -LiteralPath $repositoryRootFull -PathType Container)) {
    throw "Repository root does not exist: $repositoryRootFull"
}
$registryPath = Join-Path $repositoryRootFull 'registry.json'
if (-not (Test-Path -LiteralPath $registryPath -PathType Leaf)) {
    throw "registry.json is missing: $registryPath"
}
$registry = Read-JsonPreserveStrings -Path $registryPath
$familyMatches = @($registry.prompt_families | Where-Object { $_.prompt_id -eq $PromptId })
if ($familyMatches.Count -ne 1) {
    throw "Prompt family is not uniquely registered: $PromptId"
}
$versionMatches = @($familyMatches[0].versions | Where-Object { $_.version -eq $Version })
if ($versionMatches.Count -ne 1) {
    throw "Prompt version is not uniquely registered: $PromptId@$Version"
}
if ([string]$versionMatches[0].status -ne 'draft') {
    throw "Only lifecycle draft content can be edited; current status is '$($versionMatches[0].status)'."
}

$manifestPath = Resolve-ContainedPath -BaseDirectory $repositoryRootFull -RelativePath ([string]$versionMatches[0].manifest) -Context 'registered Manifest'
if (-not (Test-Path -LiteralPath $manifestPath -PathType Leaf)) {
    throw "Manifest is missing: $manifestPath"
}
$manifest = Read-JsonPreserveStrings -Path $manifestPath
if ($manifest.source_architecture_contract.modular_state -eq 'canonical') {
    throw 'Complete prompt is generated from canonical modules; create a modular change set instead.'
}
$contentType = [string]$manifest.content_type
if ([string]::IsNullOrWhiteSpace($contentType)) { $contentType = 'prompt' }
if (@('prompt', 'skill') -notcontains $contentType -or [string]$manifest.prompt_id -ne $PromptId -or [string]$manifest.version -ne $Version -or [string]$manifest.status -ne 'draft') {
    throw "Manifest identity, lifecycle, or content type does not permit version draft editing: $PromptId@$Version"
}

$versionDirectory = Split-Path -Parent $manifestPath
$relativeContentPath = if ($contentType -eq 'prompt') {
    if (@('zh-CN', 'en-US') -notcontains $Language) { throw "Prompt draft selector is invalid: $Language" }
    [string]$manifest.files.$Language
}
else {
    if ($Language -eq 'skill') {
        if ([string]$manifest.package.entrypoint -ne 'SKILL.md') { throw 'Skill package entrypoint must be SKILL.md.' }
        [string]$manifest.package.entrypoint
    }
    elseif ($Language -eq 'skill-review-zh-CN') {
        [string]$manifest.package.review_file
    }
    else {
        throw "Skill draft selector is invalid: $Language"
    }
}
$contentPath = Resolve-ContainedPath -BaseDirectory $versionDirectory -RelativePath $relativeContentPath -Context 'version draft content'
if (-not (Test-Path -LiteralPath $contentPath -PathType Leaf)) {
    throw "Version draft content file is missing: $contentPath"
}

$candidateFull = [IO.Path]::GetFullPath($CandidatePath)
if (-not (Test-Path -LiteralPath $candidateFull -PathType Leaf)) {
    throw "Version draft candidate is missing: $candidateFull"
}
$allowedCandidateRoot = [IO.Path]::GetFullPath((Join-Path $repositoryRootFull '.fr-meta-prompt\yuancipu\temp\prompt-drafts')).TrimEnd('\') + '\'
if (-not $candidateFull.StartsWith($allowedCandidateRoot, [StringComparison]::OrdinalIgnoreCase)) {
    throw 'Candidate content must be inside the repository-local version draft temp directory.'
}
$candidateItem = Get-Item -LiteralPath $candidateFull
if ($candidateItem.Length -gt 10MB) {
    throw 'Version draft exceeds the 10 MB safety limit.'
}
$strictUtf8 = [Text.UTF8Encoding]::new($false, $true)
$candidateText = [IO.File]::ReadAllText($candidateFull, $strictUtf8)
if ([string]::IsNullOrWhiteSpace($candidateText)) {
    throw 'Version draft cannot be empty.'
}
if ($candidateText.IndexOf([char]0) -ge 0) {
    throw 'Version draft contains a NUL character.'
}

$currentContentHash = Get-Sha256 -Path $contentPath
$currentManifestHash = Get-Sha256 -Path $manifestPath
if ($currentContentHash -ne $ExpectedContentSha256 -or $currentManifestHash -ne $ExpectedManifestSha256) {
    throw 'External change detected: version content or Manifest changed after the editor loaded it. No file was overwritten.'
}

$candidateHash = Get-Sha256 -Path $candidateFull
if ($null -eq $manifest.content_hashes) {
    $manifest | Add-Member -MemberType NoteProperty -Name content_hashes -Value ([pscustomobject]@{})
}
$hashProperty = $manifest.content_hashes.PSObject.Properties[$relativeContentPath]
if ($null -eq $hashProperty) {
    $manifest.content_hashes | Add-Member -MemberType NoteProperty -Name $relativeContentPath -Value "sha256:$candidateHash"
}
else {
    $hashProperty.Value = "sha256:$candidateHash"
}

# Any direct edit invalidates the previous semantic synchronization claim. Skill edits
# also invalidate the last package scan because its inventory and hashes are now stale.
if ($contentType -eq 'prompt') {
    $manifest.synced_languages = @($manifest.synced_languages | Where-Object { [string]$_ -ne 'en-US' })
}
else {
    $manifest.static_validation.state = 'pending'
    $manifest.static_validation.checked_at = $null
    $manifest.static_validation.errors = @()
    $manifest.static_validation.warnings = @('Content changed after the last static validation; run a new static check before publication.')
    $manifest.release_readiness.semantic_review = 'pending'
}

$operationId = [Guid]::NewGuid().ToString('N')
$contentTemp = Join-Path $versionDirectory ".$([IO.Path]::GetFileName($contentPath)).$operationId.tmp"
$manifestTemp = Join-Path $versionDirectory ".manifest.$operationId.tmp"
$contentBackup = Join-Path $versionDirectory ".$([IO.Path]::GetFileName($contentPath)).$operationId.backup"
$manifestBackup = Join-Path $versionDirectory ".manifest.$operationId.backup"
$contentReplaced = $false
$manifestReplaced = $false

if (-not $PSCmdlet.ShouldProcess("$PromptId@$Version#$Language", 'Atomically replace version draft content and update its Manifest hash')) {
    Write-Output "WhatIf: would update $contentPath and $manifestPath"
    Write-Output "Candidate SHA-256: $candidateHash"
    Write-Output 'registry.json would not be changed.'
    return
}

try {
    [IO.File]::Copy($candidateFull, $contentTemp, $true)
    Write-Utf8Json -Path $manifestTemp -Value $manifest
    [IO.File]::Replace($contentTemp, $contentPath, $contentBackup, $true)
    $contentReplaced = $true
    [IO.File]::Replace($manifestTemp, $manifestPath, $manifestBackup, $true)
    $manifestReplaced = $true

    $contractOutput = Invoke-Validator -Root $repositoryRootFull -ScriptName 'Test-YuancipuContracts.ps1'
    $repositoryOutput = Invoke-Validator -Root $repositoryRootFull -ScriptName 'Test-PromptRepository.ps1'

    foreach ($backup in @($contentBackup, $manifestBackup)) {
        if (Test-Path -LiteralPath $backup -PathType Leaf) { Remove-Item -LiteralPath $backup -Force }
    }
    Write-Output "Updated $contentType draft: $PromptId@$Version#$Language"
    Write-Output "Content SHA-256: $candidateHash"
    if ($contentType -eq 'skill') {
        Write-Output 'Skill static validation and Chinese semantic review are now pending.'
    }
    else {
        Write-Output 'English semantic synchronization is now pending.'
    }
    Write-Output ($contractOutput -join [Environment]::NewLine)
    Write-Output ($repositoryOutput -join [Environment]::NewLine)
}
catch {
    if ($manifestReplaced -and (Test-Path -LiteralPath $manifestBackup -PathType Leaf)) {
        [IO.File]::Replace($manifestBackup, $manifestPath, $null, $true)
    }
    if ($contentReplaced -and (Test-Path -LiteralPath $contentBackup -PathType Leaf)) {
        [IO.File]::Replace($contentBackup, $contentPath, $null, $true)
    }
    throw
}
finally {
    foreach ($path in @($contentTemp, $manifestTemp, $contentBackup, $manifestBackup)) {
        if (Test-Path -LiteralPath $path -PathType Leaf) { Remove-Item -LiteralPath $path -Force }
    }
}
