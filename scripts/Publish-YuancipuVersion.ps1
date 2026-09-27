[CmdletBinding(SupportsShouldProcess, ConfirmImpact = 'Medium')]
param(
    [Parameter(Mandatory)]
    [ValidatePattern('^MP-[A-Z0-9]+(?:-[A-Z0-9]+)+-[0-9]{3}$')]
    [string]$PromptId,

    [Parameter(Mandatory)]
    [ValidatePattern('^(0|[1-9][0-9]*)\.(0|[1-9][0-9]*)\.(0|[1-9][0-9]*)$')]
    [string]$Version,

    [switch]$AllowInsufficientEvidence,

    [Parameter(Mandatory)]
    [ValidatePattern('^[0-9a-fA-F]{64}$')]
    [string]$ExpectedRegistrySha256,

    [Parameter(Mandatory)]
    [ValidatePattern('^[0-9a-fA-F]{64}$')]
    [string]$ExpectedManifestSha256,

    [Parameter(Mandatory)]
    [ValidatePattern('^[0-9a-fA-F]{64}$')]
    [string]$ExpectedManagementSha256,

    [Parameter(Mandatory)]
    [ValidatePattern('^[0-9a-fA-F]{40}(?:[0-9a-fA-F]{24})?$')]
    [string]$ExpectedGitHead,

    [switch]$Confirmed,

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
    param([object]$Value, [string]$Path)
    $json = $Value | ConvertTo-Json -Depth 100
    [IO.File]::WriteAllText($Path, $json + [Environment]::NewLine, [Text.UTF8Encoding]::new($false))
}

function Get-FileSha256 {
    param([string]$Path)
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

function Resolve-ContainedFile {
    param([string]$BaseDirectory, [string]$RelativePath, [string]$Context)
    if ([string]::IsNullOrWhiteSpace($RelativePath) -or [IO.Path]::IsPathRooted($RelativePath) -or $RelativePath.Contains('\')) {
        throw "Unsafe relative path in $Context`: $RelativePath"
    }
    $baseFull = [IO.Path]::GetFullPath($BaseDirectory).TrimEnd('\')
    $candidate = [IO.Path]::GetFullPath((Join-Path $baseFull ($RelativePath -replace '/', '\')))
    if (-not $candidate.StartsWith($baseFull + '\', [StringComparison]::OrdinalIgnoreCase)) {
        throw "Path escaped version directory in $Context`: $RelativePath"
    }
    if (-not (Test-Path -LiteralPath $candidate -PathType Leaf)) {
        throw "Required file is missing in $Context`: $candidate"
    }
    return $candidate
}

function Assert-ContentHash {
    param([string]$Path, [string]$Expected, [string]$Context)
    if ($Expected -notmatch '^sha256:[0-9a-f]{64}$') {
        throw "Missing or invalid content hash in $Context`: $Expected"
    }
    $actual = 'sha256:' + (Get-FileSha256 -Path $Path)
    if ($actual -ne $Expected) {
        throw "Content hash mismatch in $Context`: $Path"
    }
}

function Invoke-Validator {
    param([string]$Root, [string]$ScriptName)
    $validator = Join-Path $Root "scripts\$ScriptName"
    $shell = Join-Path $PSHOME 'pwsh.exe'
    if (-not (Test-Path -LiteralPath $shell -PathType Leaf)) {
        $shell = (Get-Command powershell.exe -ErrorAction Stop).Source
    }
    $output = & $shell -NoProfile -ExecutionPolicy Bypass -File $validator -RepositoryRoot $Root 2>&1
    if ($LASTEXITCODE -ne 0) {
        throw "$ScriptName failed after publication update.`n$($output -join [Environment]::NewLine)"
    }
    return @($output)
}

$repositoryRootFull = (Resolve-Path -LiteralPath $RepositoryRoot).Path
$registryPath = Join-Path $repositoryRootFull 'registry.json'
$registry = Read-JsonPreserveStrings -Path $registryPath
$familyMatches = @($registry.prompt_families | Where-Object { $_.prompt_id -eq $PromptId })
if ($familyMatches.Count -ne 1) { throw "Prompt family is not uniquely registered: $PromptId" }
$family = $familyMatches[0]
$recordMatches = @($family.versions | Where-Object { $_.version -eq $Version })
if ($recordMatches.Count -ne 1) { throw "Version is not uniquely registered: $PromptId@$Version" }
$record = $recordMatches[0]
$manifestPath = Join-Path $repositoryRootFull ($record.manifest -replace '/', '\')
$versionDirectory = Split-Path -Parent $manifestPath
$manifest = Read-JsonPreserveStrings -Path $manifestPath

if ([string]$manifest.prompt_id -ne $PromptId -or [string]$manifest.version -ne $Version) {
    throw "Manifest identity does not match target: $manifestPath"
}
if ([string]$record.status -ne [string]$manifest.status) {
    throw "Registry and Manifest lifecycle status differ for $PromptId@$Version"
}
if ([string]$manifest.status -eq 'released') {
    Write-Output "Version is already released: $PromptId@$Version"
    return
}
if (@('draft', 'release-candidate') -notcontains [string]$manifest.status) {
    throw "Only draft or release-candidate can be published; current status is '$($manifest.status)'."
}

$contentType = [string]$manifest.content_type
if ([string]::IsNullOrWhiteSpace($contentType)) { $contentType = 'prompt' }
if (@('prompt', 'skill') -notcontains $contentType) { throw "Unsupported content_type: $contentType" }

$managementPath = Join-Path $repositoryRootFull (($family.path + '/management.json') -replace '/', '\')
if (-not (Test-Path -LiteralPath $managementPath -PathType Leaf)) {
    throw "Management annotations are required before publication: $managementPath"
}
$management = Read-JsonPreserveStrings -Path $managementPath
$annotationProperty = $management.versions.PSObject.Properties[$Version]
if ($null -eq $annotationProperty) { throw "Version iteration summary is missing from management.json: $PromptId@$Version" }
$annotation = $annotationProperty.Value
if ([string]::IsNullOrWhiteSpace([string]$annotation.iteration_summary.reason) -or @($annotation.iteration_summary.solved_issues).Count -eq 0) {
    throw "Publication requires an iteration reason and at least one solved issue: $PromptId@$Version"
}
if ([string]$annotation.language_workflow.semantic_review -ne 'passed') {
    throw "Publication requires semantic review state 'passed': $PromptId@$Version"
}

$actualRegistrySha256 = Get-FileSha256 -Path $registryPath
$actualManifestSha256 = Get-FileSha256 -Path $manifestPath
$actualManagementSha256 = Get-FileSha256 -Path $managementPath
if ($actualRegistrySha256 -ne $ExpectedRegistrySha256.ToLowerInvariant() -or
    $actualManifestSha256 -ne $ExpectedManifestSha256.ToLowerInvariant() -or
    $actualManagementSha256 -ne $ExpectedManagementSha256.ToLowerInvariant()) {
    throw 'Publication context changed after preflight. Refresh and confirm again.'
}
if (-not $Confirmed -and -not $PSBoundParameters.ContainsKey('WhatIf')) {
    throw 'Publication requires explicit confirmation.'
}

$changeLogPath = Join-Path $repositoryRootFull (($family.path + '/CHANGELOG.md') -replace '/', '\')
if (-not (Test-Path -LiteralPath $changeLogPath -PathType Leaf)) { throw "CHANGELOG.md is missing: $changeLogPath" }
$changeLog = Get-Content -LiteralPath $changeLogPath -Raw -Encoding UTF8
if ($changeLog -notmatch ('(?m)^##\s+\[?' + [regex]::Escape($Version) + '\]?\b')) {
    throw "CHANGELOG.md has no heading for version $Version."
}

if ($contentType -eq 'prompt') {
    if ([string]$manifest.source_language -ne 'zh-CN' -or @($manifest.synced_languages) -notcontains 'en-US') {
        throw 'Prompt publication requires Chinese master and synchronized English language declaration.'
    }
    if ([string]$annotation.language_workflow.secondary_languages.'en-US' -ne 'synced') {
        throw 'Prompt English version is not marked synced in management annotations.'
    }
    foreach ($language in @('zh-CN', 'en-US')) {
        $relativePath = [string]$manifest.files.$language
        $contentPath = Resolve-ContainedFile -BaseDirectory $versionDirectory -RelativePath $relativePath -Context "Prompt $language"
        Assert-ContentHash -Path $contentPath -Expected ([string]$manifest.content_hashes.$relativePath) -Context "Prompt $language"
    }
}
else {
    if ([string]$manifest.authority.master_language -ne 'en-US' -or [string]$manifest.authority.review_language -ne 'zh-CN') {
        throw 'Skill publication requires English SKILL.md authority and Chinese review.'
    }
    foreach ($policyName in @('manager_may_install', 'manager_may_invoke', 'manager_may_execute_scripts')) {
        if ($manifest.execution_policy.$policyName -ne $false) {
            throw "Skill execution policy must set $policyName to false."
        }
    }
    if ([string]$manifest.static_validation.state -ne 'passed' -or [string]$manifest.release_readiness.semantic_review -ne 'passed' -or $manifest.release_readiness.source_traceability -ne $true -or $manifest.release_readiness.iteration_summary_complete -ne $true) {
        throw 'Skill release readiness is incomplete.'
    }
    $requiredSkillFiles = @(
        [string]$manifest.package.entrypoint,
        [string]$manifest.package.review_file,
        [string]$manifest.package.source_prompt_files.'zh-CN',
        [string]$manifest.package.source_prompt_files.'en-US'
    )
    foreach ($relativePath in $requiredSkillFiles) {
        $contentPath = Resolve-ContainedFile -BaseDirectory $versionDirectory -RelativePath $relativePath -Context 'Skill package'
        Assert-ContentHash -Path $contentPath -Expected ([string]$manifest.content_hashes.$relativePath) -Context "Skill package $relativePath"
    }
    foreach ($file in @(Get-ChildItem -LiteralPath $versionDirectory -Recurse -File | Where-Object { $_.FullName -ne $manifestPath })) {
        $basePrefix = $versionDirectory.TrimEnd('\') + '\'
        if (-not $file.FullName.StartsWith($basePrefix, [StringComparison]::OrdinalIgnoreCase)) {
            throw "Skill package file escaped version directory: $($file.FullName)"
        }
        $relativePath = $file.FullName.Substring($basePrefix.Length).Replace('\', '/')
        $hashProperty = $manifest.content_hashes.PSObject.Properties[$relativePath]
        if ($null -eq $hashProperty) { throw "Skill package file is not covered by content_hashes: $relativePath" }
        Assert-ContentHash -Path $file.FullName -Expected ([string]$hashProperty.Value) -Context "Skill package $relativePath"
    }
}

$matchingRuns = @($registry.evaluation_runs | Where-Object { [string]$_.prompt_reference -match ('^' + [regex]::Escape("$PromptId@$Version") + '#') })
$insufficientEvidence = $matchingRuns.Count -eq 0
if ($insufficientEvidence -and -not $AllowInsufficientEvidence) {
    throw "Insufficient evaluation evidence: $PromptId@$Version has no registered Run. Confirm the risk and use -AllowInsufficientEvidence."
}
if ($insufficientEvidence) {
    Write-Warning "Insufficient evaluation evidence: publishing $PromptId@$Version under explicit authorization."
}

$finalRegistrySha256 = Get-FileSha256 -Path $registryPath
$finalManifestSha256 = Get-FileSha256 -Path $manifestPath
$finalManagementSha256 = Get-FileSha256 -Path $managementPath
if ($finalRegistrySha256 -ne $ExpectedRegistrySha256.ToLowerInvariant() -or
    $finalManifestSha256 -ne $ExpectedManifestSha256.ToLowerInvariant() -or
    $finalManagementSha256 -ne $ExpectedManagementSha256.ToLowerInvariant()) {
    throw 'Publication context changed immediately before write. Refresh and confirm again.'
}

$historyScript = Join-Path $repositoryRootFull 'scripts\New-YuancipuLocalHistory.ps1'
if (-not (Test-Path -LiteralPath $historyScript -PathType Leaf)) {
    throw "Local history script is missing: $historyScript"
}
$historyJson = (& $historyScript -Operation publication -Mode Preflight -PromptId $PromptId -Version $Version -RepositoryRoot $repositoryRootFull -Confirm:$false | Out-String)
$historyPreflight = $historyJson | ConvertFrom-Json
if (-not $historyPreflight.ready) {
    throw "Local history preflight failed: $(@($historyPreflight.blockers) -join '; ')"
}
if ([string]$historyPreflight.head -ne $ExpectedGitHead.ToLowerInvariant()) {
    throw 'Git HEAD changed after publication preflight. Refresh and confirm again.'
}

$manifest.status = 'released'
$record.status = 'released'
$releasedRecords = @($family.versions | Where-Object { $_.status -eq 'released' })
$family.latest_release = @($releasedRecords | Sort-Object { [version]$_.version } -Descending)[0].version
$draftRecords = @($family.versions | Where-Object { $_.status -in @('draft', 'release-candidate') })
$family.latest_draft = if ($draftRecords.Count -eq 0) { $null } else { @($draftRecords | Sort-Object { [version]$_.version } -Descending)[0].version }
$registry.updated_at = [DateTime]::Now.ToString('yyyy-MM-dd')

$tempRoot = Join-Path $repositoryRootFull '.fr-meta-prompt\yuancipu\temp\publication'
$operationId = [Guid]::NewGuid().ToString('N')
$registryTemp = Join-Path $tempRoot "registry-$operationId.json"
$manifestTemp = Join-Path $tempRoot "manifest-$operationId.json"
$registryBackup = Join-Path $repositoryRootFull ".registry.$operationId.backup"
$manifestBackup = Join-Path $versionDirectory ".manifest.$operationId.backup"

if (-not $PSCmdlet.ShouldProcess("$PromptId@$Version", "Publish $contentType version and update registry lifecycle pointers")) {
    Write-Output "WhatIf: would publish $PromptId@$Version ($contentType)"
    Write-Output "latest_release would be $($family.latest_release)"
    Write-Output "latest_draft would be $($family.latest_draft)"
    return
}

New-Item -ItemType Directory -Path $tempRoot -Force | Out-Null
Write-Utf8Json -Value $registry -Path $registryTemp
Write-Utf8Json -Value $manifest -Path $manifestTemp
$registryReplaced = $false
$manifestReplaced = $false
$historyCommitted = $false
try {
    [IO.File]::Replace($manifestTemp, $manifestPath, $manifestBackup, $true)
    $manifestReplaced = $true
    [IO.File]::Replace($registryTemp, $registryPath, $registryBackup, $true)
    $registryReplaced = $true
    $contractOutput = Invoke-Validator -Root $repositoryRootFull -ScriptName 'Test-YuancipuContracts.ps1'
    $repositoryOutput = Invoke-Validator -Root $repositoryRootFull -ScriptName 'Test-PromptRepository.ps1'

    $historyOutput = @(& $historyScript -Operation publication -Mode Commit -PromptId $PromptId -Version $Version -ExpectedHead $ExpectedGitHead -RepositoryRoot $repositoryRootFull -Confirm:$false)
    $historyMarker = @($historyOutput | Where-Object { [string]$_ -match '^YUANCIPU_HISTORY_COMMIT=[0-9a-fA-F]{40}(?:[0-9a-fA-F]{24})?$' }) | Select-Object -Last 1
    if ([string]::IsNullOrWhiteSpace([string]$historyMarker)) { throw 'Local history commit did not return a verifiable object ID.' }
    $historyCommitted = $true

    Remove-Item -LiteralPath $manifestBackup -Force -ErrorAction SilentlyContinue
    Remove-Item -LiteralPath $registryBackup -Force -ErrorAction SilentlyContinue
    Write-Output "Published: $PromptId@$Version ($contentType)"
    Write-Output ($contractOutput -join [Environment]::NewLine)
    Write-Output ($repositoryOutput -join [Environment]::NewLine)
    Write-Output $historyMarker
}
catch {
    if (-not $historyCommitted) {
        if ($registryReplaced -and (Test-Path -LiteralPath $registryBackup -PathType Leaf)) {
            [IO.File]::Replace($registryBackup, $registryPath, $null, $true)
        }
        if ($manifestReplaced -and (Test-Path -LiteralPath $manifestBackup -PathType Leaf)) {
            [IO.File]::Replace($manifestBackup, $manifestPath, $null, $true)
        }
    }
    throw
}
finally {
    foreach ($path in @($registryTemp, $manifestTemp, $registryBackup, $manifestBackup)) {
        if (Test-Path -LiteralPath $path -PathType Leaf) { Remove-Item -LiteralPath $path -Force }
    }
}
