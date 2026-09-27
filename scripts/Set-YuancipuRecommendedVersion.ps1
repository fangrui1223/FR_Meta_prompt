[CmdletBinding(SupportsShouldProcess, ConfirmImpact = 'Medium')]
param(
    [Parameter(Mandatory)]
    [ValidatePattern('^MP-[A-Z0-9]+(?:-[A-Z0-9]+)+-[0-9]{3}$')]
    [string]$PromptId,

    [Parameter(Mandatory)]
    [ValidatePattern('^(0|[1-9][0-9]*)\.(0|[1-9][0-9]*)\.(0|[1-9][0-9]*)(?:-[0-9A-Za-z-]+(?:\.[0-9A-Za-z-]+)*)?$')]
    [string]$Version,

    [Parameter(Mandatory)]
    [ValidatePattern('^[0-9a-fA-F]{64}$')]
    [string]$ExpectedRegistrySha256,

    [Parameter(Mandatory)]
    [ValidatePattern('^[0-9a-fA-F]{64}$')]
    [string]$ExpectedManagementSha256,

    [Parameter(Mandatory)]
    [ValidatePattern('^[0-9a-fA-F]{40}(?:[0-9a-fA-F]{24})?$')]
    [string]$ExpectedGitHead,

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
        throw "$ScriptName failed after recommendation update.`n$($output -join [Environment]::NewLine)"
    }
    return @($output)
}

$repositoryRootFull = (Resolve-Path -LiteralPath $RepositoryRoot).Path
$registryPath = Join-Path $repositoryRootFull 'registry.json'
if (-not (Test-Path -LiteralPath $registryPath -PathType Leaf)) {
    throw "registry.json is missing: $registryPath"
}
$registry = Read-JsonPreserveStrings -Path $registryPath
$familyMatches = @($registry.prompt_families | Where-Object { $_.prompt_id -eq $PromptId })
if ($familyMatches.Count -ne 1) {
    throw "Prompt family is not uniquely registered: $PromptId"
}
$family = $familyMatches[0]
$versionMatches = @($family.versions | Where-Object { $_.version -eq $Version })
if ($versionMatches.Count -ne 1) {
    throw "Prompt version is not registered: $PromptId@$Version"
}
$manifestPath = Join-Path $repositoryRootFull ($versionMatches[0].manifest -replace '/', '\')
if (-not (Test-Path -LiteralPath $manifestPath -PathType Leaf)) {
    throw "Version manifest is missing: $manifestPath"
}
$manifest = Read-JsonPreserveStrings -Path $manifestPath
if ([string]$manifest.prompt_id -ne $PromptId -or [string]$manifest.version -ne $Version) {
    throw "Manifest identity does not match target: $manifestPath"
}

$managementPath = Join-Path $repositoryRootFull (($family.path + '/management.json') -replace '/', '\')
if (-not (Test-Path -LiteralPath $managementPath -PathType Leaf)) {
    throw "Management annotations must exist before setting a recommendation: $managementPath"
}
$management = Read-JsonPreserveStrings -Path $managementPath
if ([string]$management.prompt_id -ne $PromptId) {
    throw "Management prompt_id does not match target: $managementPath"
}
if ($null -eq $management.versions.PSObject.Properties[$Version]) {
    throw "Management annotations do not contain target version: $PromptId@$Version"
}
if ([string]$management.versions.$Version.visibility -ne 'visible') {
    throw "Hidden or archived versions cannot be recommended: $PromptId@$Version"
}

$actualRegistrySha256 = Get-FileSha256 -Path $registryPath
$actualManagementSha256 = Get-FileSha256 -Path $managementPath
if ($actualRegistrySha256 -ne $ExpectedRegistrySha256.ToLowerInvariant() -or
    $actualManagementSha256 -ne $ExpectedManagementSha256.ToLowerInvariant()) {
    throw 'Recommendation context changed after preflight. Refresh and confirm again.'
}

$historyScript = Join-Path $repositoryRootFull 'scripts\New-YuancipuLocalHistory.ps1'
if (-not (Test-Path -LiteralPath $historyScript -PathType Leaf)) {
    throw "Local history script is missing: $historyScript"
}
$historyJson = (& $historyScript -Operation recommendation -Mode Preflight -PromptId $PromptId -Version $Version -RepositoryRoot $repositoryRootFull -Confirm:$false | Out-String)
$historyPreflight = $historyJson | ConvertFrom-Json
if (-not $historyPreflight.ready) {
    throw "Local history preflight failed: $(@($historyPreflight.blockers) -join '; ')"
}
if ([string]$historyPreflight.head -ne $ExpectedGitHead.ToLowerInvariant()) {
    throw 'Git HEAD changed after recommendation preflight. Refresh and confirm again.'
}

$oldVersion = [string]$family.recommended_version
if ($oldVersion -eq $Version -and [string]$management.family.recommended_version -eq $Version) {
    Write-Output "Recommended version already set: $PromptId@$Version"
    return
}
if ([string]$versionMatches[0].status -ne 'released') {
    Write-Warning "Target version status is '$($versionMatches[0].status)'. This is allowed by policy, but the UI must clearly identify it as not released."
}

$now = [DateTimeOffset]::Now
$family.recommended_version = $Version
$registry.updated_at = $now.ToString('yyyy-MM-dd')
$management.family.recommended_version = $Version
$management.updated_at = $now.ToString('o')

$tempRoot = Join-Path $repositoryRootFull '.fr-meta-prompt\yuancipu\temp\recommendation'
$operationId = [Guid]::NewGuid().ToString('N')
$registryTemp = Join-Path $tempRoot "registry-$operationId.json"
$managementTemp = Join-Path $tempRoot "management-$operationId.json"
$registryBackup = Join-Path $repositoryRootFull ".registry.$operationId.backup"
$managementBackup = Join-Path (Split-Path -Parent $managementPath) ".management.$operationId.backup"

if (-not $PSCmdlet.ShouldProcess("$PromptId@$Version", "Atomically update recommendation in registry.json and management.json")) {
    Write-Output "WhatIf: would change recommendation from $oldVersion to $Version"
    Write-Output "Registry: $registryPath"
    Write-Output "Management: $managementPath"
    return
}

New-Item -ItemType Directory -Path $tempRoot -Force | Out-Null
Write-Utf8Json -Value $registry -Path $registryTemp
Write-Utf8Json -Value $management -Path $managementTemp
$registryReplaced = $false
$managementReplaced = $false
$historyCommitted = $false
try {
    [IO.File]::Replace($registryTemp, $registryPath, $registryBackup, $true)
    $registryReplaced = $true
    [IO.File]::Replace($managementTemp, $managementPath, $managementBackup, $true)
    $managementReplaced = $true

    $contractOutput = Invoke-Validator -Root $repositoryRootFull -ScriptName 'Test-YuancipuContracts.ps1'
    $repositoryOutput = Invoke-Validator -Root $repositoryRootFull -ScriptName 'Test-PromptRepository.ps1'

    $historyOutput = @(& $historyScript -Operation recommendation -Mode Commit -PromptId $PromptId -Version $Version -ExpectedHead $ExpectedGitHead -RepositoryRoot $repositoryRootFull -Confirm:$false)
    $historyMarker = @($historyOutput | Where-Object { [string]$_ -match '^YUANCIPU_HISTORY_COMMIT=[0-9a-fA-F]{40}(?:[0-9a-fA-F]{24})?$' }) | Select-Object -Last 1
    if ([string]::IsNullOrWhiteSpace([string]$historyMarker)) { throw 'Local history commit did not return a verifiable object ID.' }
    $historyCommitted = $true

    Remove-Item -LiteralPath $registryBackup -Force -ErrorAction SilentlyContinue
    Remove-Item -LiteralPath $managementBackup -Force -ErrorAction SilentlyContinue
    Write-Output "Recommended version updated: $PromptId@$Version"
    Write-Output ($contractOutput -join [Environment]::NewLine)
    Write-Output ($repositoryOutput -join [Environment]::NewLine)
    Write-Output $historyMarker
}
catch {
    if (-not $historyCommitted) {
        if ($managementReplaced -and (Test-Path -LiteralPath $managementBackup -PathType Leaf)) {
            [IO.File]::Replace($managementBackup, $managementPath, $null, $true)
        }
        if ($registryReplaced -and (Test-Path -LiteralPath $registryBackup -PathType Leaf)) {
            [IO.File]::Replace($registryBackup, $registryPath, $null, $true)
        }
    }
    throw
}
finally {
    foreach ($path in @($registryTemp, $managementTemp, $registryBackup, $managementBackup)) {
        if (Test-Path -LiteralPath $path -PathType Leaf) {
            Remove-Item -LiteralPath $path -Force
        }
    }
}
