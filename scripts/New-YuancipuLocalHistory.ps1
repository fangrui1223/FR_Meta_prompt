[CmdletBinding(SupportsShouldProcess, ConfirmImpact = 'Medium')]
param(
    [Parameter(Mandatory)]
    [ValidateSet('recommendation', 'publication')]
    [string]$Operation,

    [Parameter(Mandatory)]
    [ValidateSet('Preflight', 'Commit')]
    [string]$Mode,

    [Parameter(Mandatory)]
    [ValidatePattern('^MP-[A-Z0-9]+(?:-[A-Z0-9]+)+-[0-9]{3}$')]
    [string]$PromptId,

    [Parameter(Mandatory)]
    [ValidatePattern('^(0|[1-9][0-9]*)\.(0|[1-9][0-9]*)\.(0|[1-9][0-9]*)(?:-[0-9A-Za-z-]+(?:\.[0-9A-Za-z-]+)*)?$')]
    [string]$Version,

    [ValidatePattern('^[0-9a-fA-F]{40}(?:[0-9a-fA-F]{24})?$')]
    [string]$ExpectedHead,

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

function Invoke-Git {
    param([string[]]$Arguments, [int[]]$AllowedExitCodes = @(0))
    $output = @(& $script:gitCommand -c core.safecrlf=false -C $script:repositoryRootFull @Arguments 2>&1)
    $exitCode = $LASTEXITCODE
    if ($AllowedExitCodes -notcontains $exitCode) {
        $detail = ($output | ForEach-Object { [string]$_ }) -join [Environment]::NewLine
        throw "Git command failed ($exitCode): git $($Arguments -join ' ')$([Environment]::NewLine)$detail"
    }
    return [pscustomobject]@{
        ExitCode = $exitCode
        Output = @($output | ForEach-Object { [string]$_ })
    }
}

function Resolve-TrackedRelativePath {
    param([string]$RelativePath, [string]$Label)
    if ([string]::IsNullOrWhiteSpace($RelativePath) -or
        [IO.Path]::IsPathRooted($RelativePath) -or
        $RelativePath.Contains('\') -or
        @($RelativePath.Split('/')) -contains '..') {
        throw "Unsafe $Label path: $RelativePath"
    }
    $rootPrefix = $script:repositoryRootFull.TrimEnd('\') + '\'
    $fullPath = [IO.Path]::GetFullPath((Join-Path $script:repositoryRootFull ($RelativePath -replace '/', '\')))
    if (-not $fullPath.StartsWith($rootPrefix, [StringComparison]::OrdinalIgnoreCase)) {
        throw "$Label path escaped repository: $RelativePath"
    }
    return $RelativePath
}

function Get-TreeEntry {
    param([string]$Treeish, [string]$RelativePath)
    $result = Invoke-Git -Arguments @('ls-tree', $Treeish, '--', $RelativePath)
    if ($result.Output.Count -ne 1 -or $result.Output[0] -notmatch '^([0-9]{6})\s+\w+\s+([0-9a-fA-F]{40}(?:[0-9a-fA-F]{24})?)\t(.+)$') {
        throw "Cannot resolve tracked tree entry: $Treeish $RelativePath"
    }
    return [pscustomobject]@{ Mode = $Matches[1]; Object = $Matches[2]; Path = $Matches[3] }
}

function Set-IndexEntry {
    param([object]$Entry)
    $cacheInfo = "$($Entry.Mode),$($Entry.Object),$($Entry.Path)"
    Invoke-Git -Arguments @('update-index', '--add', '--cacheinfo', $cacheInfo) | Out-Null
}

$repositoryRootFull = (Resolve-Path -LiteralPath $RepositoryRoot).Path.TrimEnd('\')
$gitCommand = (Get-Command git.exe -ErrorAction Stop).Source
$gitRootResult = Invoke-Git -Arguments @('rev-parse', '--show-toplevel')
$gitRoot = [IO.Path]::GetFullPath($gitRootResult.Output[0]).TrimEnd('\')
if (-not $gitRoot.Equals($repositoryRootFull, [StringComparison]::OrdinalIgnoreCase)) {
    throw "Repository root does not match Git root: $gitRoot"
}

$registryPath = Join-Path $repositoryRootFull 'registry.json'
$registry = Read-JsonPreserveStrings -Path $registryPath
$familyMatches = @($registry.prompt_families | Where-Object { $_.prompt_id -eq $PromptId })
if ($familyMatches.Count -ne 1) { throw "Prompt family is not uniquely registered: $PromptId" }
$family = $familyMatches[0]
$recordMatches = @($family.versions | Where-Object { $_.version -eq $Version })
if ($recordMatches.Count -ne 1) { throw "Version is not uniquely registered: $PromptId@$Version" }
$record = $recordMatches[0]

$secondPath = if ($Operation -eq 'recommendation') {
    ([string]$family.path).TrimEnd('/') + '/management.json'
}
else {
    [string]$record.manifest
}
$targetFiles = @(
    Resolve-TrackedRelativePath -RelativePath 'registry.json' -Label 'registry'
    Resolve-TrackedRelativePath -RelativePath $secondPath -Label $Operation
)

$head = (Invoke-Git -Arguments @('rev-parse', '--verify', 'HEAD')).Output[0].Trim()
$branchResult = Invoke-Git -Arguments @('symbolic-ref', '--quiet', 'HEAD') -AllowedExitCodes @(0, 1)
$branchRef = if ($branchResult.ExitCode -eq 0 -and $branchResult.Output.Count -eq 1) { $branchResult.Output[0].Trim() } else { $null }
$conflicts = (Invoke-Git -Arguments @('diff', '--name-only', '--diff-filter=U')).Output

if ($Mode -eq 'Preflight') {
    $blockers = New-Object System.Collections.Generic.List[string]
    if ([string]::IsNullOrWhiteSpace($branchRef)) {
        $blockers.Add('Detached HEAD cannot receive critical-state history; switch to a local branch.')
    }
    if ($conflicts.Count -gt 0) {
        $blockers.Add('Unresolved Git conflicts block critical-state history.')
    }
    foreach ($relativePath in $targetFiles) {
        $tracked = Invoke-Git -Arguments @('ls-files', '--error-unmatch', '--', $relativePath) -AllowedExitCodes @(0, 1)
        if ($tracked.ExitCode -ne 0) {
            $blockers.Add("Critical-state target is not tracked: $relativePath")
            continue
        }
        $working = Invoke-Git -Arguments @('diff', '--quiet', '--', $relativePath) -AllowedExitCodes @(0, 1)
        $staged = Invoke-Git -Arguments @('diff', '--cached', '--quiet', '--', $relativePath) -AllowedExitCodes @(0, 1)
        if ($working.ExitCode -ne 0 -or $staged.ExitCode -ne 0) {
            $blockers.Add("Critical-state target already has changes outside this operation: $relativePath")
        }
    }
    $statusLines = (Invoke-Git -Arguments @('status', '--porcelain=v1', '--untracked-files=normal')).Output
    $result = [ordered]@{
        ready = $blockers.Count -eq 0
        head = $head
        branch = $branchRef
        target_files = $targetFiles
        unrelated_changes_present = $statusLines.Count -gt 0 -and $blockers.Count -eq 0
        unrelated_change_count = if ($blockers.Count -eq 0) { $statusLines.Count } else { [Math]::Max(0, $statusLines.Count - $blockers.Count) }
        blockers = @($blockers)
    }
    $result | ConvertTo-Json -Depth 10 -Compress
    return
}

if ([string]::IsNullOrWhiteSpace($ExpectedHead)) {
    throw 'Commit mode requires ExpectedHead from the confirmed preflight.'
}
if ($head -ne $ExpectedHead.ToLowerInvariant()) {
    throw 'Git HEAD changed after preflight. Refresh and confirm again.'
}
if ([string]::IsNullOrWhiteSpace($branchRef)) {
    throw 'Detached HEAD cannot receive a critical-state history commit.'
}
if ($conflicts.Count -gt 0) {
    throw 'Unresolved Git conflicts block critical-state history.'
}
foreach ($relativePath in $targetFiles) {
    $tracked = Invoke-Git -Arguments @('ls-files', '--error-unmatch', '--', $relativePath) -AllowedExitCodes @(0, 1)
    if ($tracked.ExitCode -ne 0) { throw "Critical-state target is not tracked: $relativePath" }
    $staged = Invoke-Git -Arguments @('diff', '--cached', '--quiet', $ExpectedHead, '--', $relativePath) -AllowedExitCodes @(0, 1)
    if ($staged.ExitCode -ne 0) { throw "Critical-state target index changed after preflight: $relativePath" }
}
$changedFiles = (Invoke-Git -Arguments (@('diff', '--name-only', '--') + $targetFiles)).Output | Sort-Object
$expectedFiles = @($targetFiles | Sort-Object)
if (($changedFiles -join "`n") -ne ($expectedFiles -join "`n")) {
    throw "Critical-state working diff is not the exact expected file set. Expected: $($expectedFiles -join ', '); actual: $($changedFiles -join ', ')"
}

$subject = if ($Operation -eq 'recommendation') {
    "yuancipu: recommend $PromptId@$Version"
}
else {
    "yuancipu: publish $PromptId@$Version"
}
if (-not $PSCmdlet.ShouldProcess("$PromptId@$Version", "Create isolated local Git history commit: $subject")) {
    Write-Output "WhatIf: would create local history for $Operation $PromptId@$Version"
    return
}

$tempRoot = Join-Path $repositoryRootFull '.fr-meta-prompt\yuancipu\temp\git-history'
New-Item -ItemType Directory -Path $tempRoot -Force | Out-Null
$tempIndex = Join-Path $tempRoot ("index-" + [Guid]::NewGuid().ToString('N'))
$oldEntries = @{}
$newEntries = @{}
foreach ($relativePath in $targetFiles) {
    $oldEntries[$relativePath] = Get-TreeEntry -Treeish $ExpectedHead -RelativePath $relativePath
}

$previousIndex = $env:GIT_INDEX_FILE
try {
    $env:GIT_INDEX_FILE = $tempIndex
    Invoke-Git -Arguments @('read-tree', $ExpectedHead) | Out-Null
    Invoke-Git -Arguments (@('add', '--') + $targetFiles) | Out-Null
    $tree = (Invoke-Git -Arguments @('write-tree')).Output[0].Trim()
}
finally {
    if ($null -eq $previousIndex) { Remove-Item Env:GIT_INDEX_FILE -ErrorAction SilentlyContinue } else { $env:GIT_INDEX_FILE = $previousIndex }
    if (Test-Path -LiteralPath $tempIndex -PathType Leaf) { Remove-Item -LiteralPath $tempIndex -Force }
}

$commitResult = Invoke-Git -Arguments @(
    '-c', 'user.name=Yuancipu',
    '-c', 'user.email=yuancipu@local',
    'commit-tree', $tree,
    '-p', $ExpectedHead,
    '-m', $subject
)
$commit = $commitResult.Output[0].Trim()
if ($commit -notmatch '^[0-9a-fA-F]{40}(?:[0-9a-fA-F]{24})?$') { throw 'git commit-tree returned an invalid object ID.' }
foreach ($relativePath in $targetFiles) {
    $newEntries[$relativePath] = Get-TreeEntry -Treeish $commit -RelativePath $relativePath
}

$indexUpdated = $false
$refUpdated = $false
try {
    foreach ($relativePath in $targetFiles) { Set-IndexEntry -Entry $newEntries[$relativePath] }
    $indexUpdated = $true
    Invoke-Git -Arguments @('update-ref', $branchRef, $commit, $ExpectedHead) | Out-Null
    $refUpdated = $true

    $actualParent = (Invoke-Git -Arguments @('rev-parse', "$commit^" )).Output[0].Trim()
    $actualFiles = (Invoke-Git -Arguments @('diff-tree', '--no-commit-id', '--name-only', '-r', $commit)).Output | Sort-Object
    if ($actualParent -ne $ExpectedHead.ToLowerInvariant() -or ($actualFiles -join "`n") -ne ($expectedFiles -join "`n")) {
        throw 'Critical-state history commit verification failed.'
    }
    foreach ($relativePath in $targetFiles) {
        $working = Invoke-Git -Arguments @('diff', '--quiet', '--', $relativePath) -AllowedExitCodes @(0, 1)
        $staged = Invoke-Git -Arguments @('diff', '--cached', '--quiet', '--', $relativePath) -AllowedExitCodes @(0, 1)
        if ($working.ExitCode -ne 0 -or $staged.ExitCode -ne 0) { throw "Target is not clean after local history commit: $relativePath" }
    }
}
catch {
    $failure = $_
    if ($refUpdated) { Invoke-Git -Arguments @('update-ref', $branchRef, $ExpectedHead, $commit) | Out-Null }
    if ($indexUpdated) { foreach ($relativePath in $targetFiles) { Set-IndexEntry -Entry $oldEntries[$relativePath] } }
    throw $failure
}

Write-Output "YUANCIPU_HISTORY_COMMIT=$commit"
