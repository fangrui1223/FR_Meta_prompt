[CmdletBinding()]
param(
    [string]$RepositoryRoot = (Split-Path -Parent $PSScriptRoot)
)

$ErrorActionPreference = 'Stop'
$script:Checks = 0
$script:Failures = New-Object System.Collections.Generic.List[string]

function Add-Check {
    param([bool]$Condition, [string]$Message)
    $script:Checks++
    if (-not $Condition) {
        $script:Failures.Add($Message)
    }
}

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

function Test-Contains {
    param([string]$Text, [string]$Pattern, [string]$Message)
    Add-Check -Condition ($Text -match $Pattern) -Message $Message
}

function Invoke-ExpectedFailure {
    param([scriptblock]$Action, [string]$Pattern, [string]$Label)
    $failed = $false
    $message = ''
    try {
        & $Action | Out-Null
    }
    catch {
        $failed = $true
        $message = [string]$_.Exception.Message
    }
    Add-Check -Condition $failed -Message "$Label did not reject the released version."
    Add-Check -Condition ($message -match $Pattern) -Message "$Label returned an unclear rejection: $message"
}

$root = (Resolve-Path -LiteralPath $RepositoryRoot).Path
$registryPath = Join-Path $root 'registry.json'
if (-not (Test-Path -LiteralPath $registryPath -PathType Leaf)) {
    throw "registry.json is missing: $registryPath"
}

$draftRust = Get-Content -LiteralPath (Join-Path $root 'apps\yuancipu-desktop\src-tauri\src\draft_editor.rs') -Raw -Encoding UTF8
$managementRust = Get-Content -LiteralPath (Join-Path $root 'apps\yuancipu-desktop\src-tauri\src\management.rs') -Raw -Encoding UTF8
$codexTaskRust = Get-Content -LiteralPath (Join-Path $root 'apps\yuancipu-desktop\src-tauri\src\codex_task.rs') -Raw -Encoding UTF8
$draftScriptPath = Join-Path $root 'scripts\Set-YuancipuPromptDraftContent.ps1'
$languageScriptPath = Join-Path $root 'scripts\Set-YuancipuLanguageWorkflow.ps1'
$publishScriptPath = Join-Path $root 'scripts\Publish-YuancipuVersion.ps1'
$managementScriptPath = Join-Path $root 'scripts\Set-YuancipuManagement.ps1'
$nextVersionScriptPath = Join-Path $root 'scripts\New-MetaPromptVersion.ps1'
$draftScript = Get-Content -LiteralPath $draftScriptPath -Raw -Encoding UTF8
$languageScript = Get-Content -LiteralPath $languageScriptPath -Raw -Encoding UTF8
$publishScript = Get-Content -LiteralPath $publishScriptPath -Raw -Encoding UTF8
$managementScript = Get-Content -LiteralPath $managementScriptPath -Raw -Encoding UTF8
$nextVersionScript = Get-Content -LiteralPath $nextVersionScriptPath -Raw -Encoding UTF8

Test-Contains -Text $draftRust -Pattern 'status.*Some\("draft"\)' -Message 'Rust editor resolver does not require registry lifecycle draft.'
Test-Contains -Text $draftRust -Pattern 'manifest.*status.*Some\("draft"\)' -Message 'Rust editor resolver does not require Manifest lifecycle draft.'
Test-Contains -Text $draftScript -Pattern "versionMatches\[0\]\.status\s+-ne\s+'draft'" -Message 'Fixed draft writer does not recheck registry lifecycle draft.'
Test-Contains -Text $draftScript -Pattern "manifest\.status\s+-ne\s+'draft'" -Message 'Fixed draft writer does not recheck Manifest lifecycle draft.'
Test-Contains -Text $managementRust -Pattern '"draft"\s*\|\s*"release-candidate"' -Message 'Language workflow does not restrict lifecycle mutations to mutable states.'
Test-Contains -Text $languageScript -Pattern "@\('draft',\s*'release-candidate'\).*currentManifest\.status" -Message 'Fixed language writer does not reject released lifecycle.'
Test-Contains -Text $publishScript -Pattern "manifest\.status\s+-eq\s+'released'" -Message 'Publication writer does not recognize already released versions.'
Test-Contains -Text $publishScript -Pattern "@\('draft',\s*'release-candidate'\).*manifest\.status" -Message 'Publication writer accepts unsupported lifecycle states.'
Test-Contains -Text $managementScript -Pattern 'targetPath\s*=\s*Join-Path\s+\$familyPath\s+''management\.json''' -Message 'Management writer target is not isolated to management.json.'
Test-Contains -Text $managementScript -Pattern 'registry\.json would not be changed' -Message 'Management preview does not declare registry isolation.'
Test-Contains -Text $nextVersionScript -Pattern 'ParentVersion\s+-eq\s+\$NewVersion' -Message 'Next-version writer does not reject an in-place target.'
Test-Contains -Text $nextVersionScript -Pattern "manifest\.status\s*=\s*'draft'" -Message 'Next-version writer does not force the child lifecycle to draft.'
Test-Contains -Text $nextVersionScript -Pattern 'manifest\.parent_version\s*=\s*\$ParentVersion' -Message 'Next-version writer does not retain the immutable parent reference.'
Test-Contains -Text $codexTaskRust -Pattern '已发布版本不可原地编辑' -Message 'Codex repair task does not preserve released immutability.'
Test-Contains -Text $codexTaskRust -Pattern '新版本只保持草稿' -Message 'Codex next-version task does not constrain the child to draft.'

$registry = Get-Content -LiteralPath $registryPath -Raw -Encoding UTF8 | ConvertFrom-Json
$releasedFixture = $null
foreach ($family in @($registry.prompt_families)) {
    foreach ($version in @($family.versions)) {
        if ([string]$version.status -ne 'released') { continue }
        $sourceManifestPath = Join-Path $root ([string]$version.manifest -replace '/', '\')
        if (-not (Test-Path -LiteralPath $sourceManifestPath -PathType Leaf)) { continue }
        $manifest = Get-Content -LiteralPath $sourceManifestPath -Raw -Encoding UTF8 | ConvertFrom-Json
        $contentType = [string]$manifest.content_type
        if ([string]::IsNullOrWhiteSpace($contentType)) { $contentType = 'prompt' }
        if ($contentType -eq 'prompt') {
            $releasedFixture = [pscustomobject]@{
                Family = $family
                Version = $version
                ManifestPath = $sourceManifestPath
            }
            break
        }
    }
    if ($null -ne $releasedFixture) { break }
}
Add-Check -Condition ($null -ne $releasedFixture) -Message 'Current repository has no released Prompt fixture.'
if ($null -eq $releasedFixture) {
    throw 'P8-04 cannot continue without a released Prompt fixture.'
}

$tempBase = [IO.Path]::GetFullPath([IO.Path]::GetTempPath()).TrimEnd('\') + '\'
$temporary = Join-Path $tempBase ("yuancipu-p8-04-{0}-{1}" -f $PID, [Guid]::NewGuid().ToString('N'))
$temporaryFull = [IO.Path]::GetFullPath($temporary)
if (-not $temporaryFull.StartsWith($tempBase, [StringComparison]::OrdinalIgnoreCase)) {
    throw "Unsafe temporary test path: $temporaryFull"
}

try {
    New-Item -ItemType Directory -Path $temporaryFull -Force | Out-Null
    Copy-Item -LiteralPath $registryPath -Destination (Join-Path $temporaryFull 'registry.json')
    $relativeManifest = [string]$releasedFixture.Version.manifest
    $isolatedManifestPath = Join-Path $temporaryFull ($relativeManifest -replace '/', '\')
    New-Item -ItemType Directory -Path (Split-Path -Parent $isolatedManifestPath) -Force | Out-Null
    Copy-Item -LiteralPath $releasedFixture.ManifestPath -Destination $isolatedManifestPath

    $promptId = [string]$releasedFixture.Family.prompt_id
    $version = [string]$releasedFixture.Version.version
    $registryBefore = Get-Sha256 -Path (Join-Path $temporaryFull 'registry.json')
    $manifestBefore = Get-Sha256 -Path $isolatedManifestPath

    $draftCandidateRoot = Join-Path $temporaryFull '.fr-meta-prompt\yuancipu\temp\prompt-drafts'
    New-Item -ItemType Directory -Path $draftCandidateRoot -Force | Out-Null
    $draftCandidate = Join-Path $draftCandidateRoot 'candidate.md'
    [IO.File]::WriteAllText($draftCandidate, "immutable rejection candidate`n", [Text.UTF8Encoding]::new($false))
    $zeroHash = '0' * 64
    Invoke-ExpectedFailure -Label 'Prompt draft fixed writer' -Pattern 'Only lifecycle draft content can be edited' -Action {
        & $draftScriptPath -PromptId $promptId -Version $version -Language 'zh-CN' -CandidatePath $draftCandidate -ExpectedContentSha256 $zeroHash -ExpectedManifestSha256 $zeroHash -RepositoryRoot $temporaryFull -Confirm:$false
    }
    Add-Check -Condition ((Get-Sha256 -Path (Join-Path $temporaryFull 'registry.json')) -eq $registryBefore) -Message 'Prompt draft rejection changed registry.json.'
    Add-Check -Condition ((Get-Sha256 -Path $isolatedManifestPath) -eq $manifestBefore) -Message 'Prompt draft rejection changed the released Manifest.'

    $languageCandidateRoot = Join-Path $temporaryFull '.fr-meta-prompt\yuancipu\temp\language-workflow'
    New-Item -ItemType Directory -Path $languageCandidateRoot -Force | Out-Null
    $manifestCandidate = Join-Path $languageCandidateRoot 'manifest.json'
    $managementCandidate = Join-Path $languageCandidateRoot 'management.json'
    Copy-Item -LiteralPath $isolatedManifestPath -Destination $manifestCandidate
    [IO.File]::WriteAllText($managementCandidate, "{}`n", [Text.UTF8Encoding]::new($false))
    Invoke-ExpectedFailure -Label 'Language workflow fixed writer' -Pattern 'Only draft or release-candidate can change language workflow' -Action {
        & $languageScriptPath -ManifestCandidatePath $manifestCandidate -ManagementCandidatePath $managementCandidate -ExpectedManifestSha256 $manifestBefore -ExpectedManagementSha256 'missing' -RepositoryRoot $temporaryFull -Confirm:$false
    }
    Add-Check -Condition ((Get-Sha256 -Path $isolatedManifestPath) -eq $manifestBefore) -Message 'Language workflow rejection changed the released Manifest.'
    $isolatedManagementPath = Join-Path $temporaryFull (([string]$releasedFixture.Family.path + '/management.json') -replace '/', '\')
    Add-Check -Condition (-not (Test-Path -LiteralPath $isolatedManagementPath)) -Message 'Language workflow rejection created management.json.'

    $publishOutput = @(& $publishScriptPath -PromptId $promptId -Version $version -ExpectedRegistrySha256 $zeroHash -ExpectedManifestSha256 $zeroHash -ExpectedManagementSha256 $zeroHash -ExpectedGitHead ('0' * 40) -Confirmed -RepositoryRoot $temporaryFull -WhatIf -Confirm:$false)
    Add-Check -Condition (($publishOutput -join [Environment]::NewLine) -match 'Version is already released') -Message 'Publication did not return the already released result.'
    Add-Check -Condition ((Get-Sha256 -Path (Join-Path $temporaryFull 'registry.json')) -eq $registryBefore) -Message 'Repeated publication changed registry.json.'
    Add-Check -Condition ((Get-Sha256 -Path $isolatedManifestPath) -eq $manifestBefore) -Message 'Repeated publication changed the released Manifest.'

    $isolatedScripts = Join-Path $temporaryFull 'scripts'
    New-Item -ItemType Directory -Path $isolatedScripts -Force | Out-Null
    $isolatedNextVersionScript = Join-Path $isolatedScripts 'New-MetaPromptVersion.ps1'
    Copy-Item -LiteralPath $nextVersionScriptPath -Destination $isolatedNextVersionScript
    $parentPath = Join-Path $temporaryFull ("prompts\{0}\versions\{1}" -f $promptId, $version)
    New-Item -ItemType Directory -Path $parentPath -Force | Out-Null
    $targetVersion = ([version]$version).ToString(2) + '.1'
    if ($targetVersion -eq $version) { $targetVersion = '999.0.1' }
    $targetPath = Join-Path $temporaryFull ("prompts\{0}\versions\{1}" -f $promptId, $targetVersion)
    $nextOutput = @(& $isolatedNextVersionScript -PromptId $promptId -ParentVersion $version -NewVersion $targetVersion -WhatIf -Confirm:$false)
    Add-Check -Condition (-not (Test-Path -LiteralPath $targetPath)) -Message 'Next-version WhatIf created a child directory.'
    Add-Check -Condition (($nextOutput -join [Environment]::NewLine) -match 'Parent version and source files would remain unchanged') -Message 'Next-version preview does not state parent immutability.'
    Add-Check -Condition ((Get-Sha256 -Path (Join-Path $temporaryFull 'registry.json')) -eq $registryBefore) -Message 'Next-version WhatIf changed registry.json.'
    Add-Check -Condition ((Get-Sha256 -Path $isolatedManifestPath) -eq $manifestBefore) -Message 'Next-version WhatIf changed the released Manifest.'
}
finally {
    if (Test-Path -LiteralPath $temporaryFull -PathType Container) {
        $resolvedCleanup = [IO.Path]::GetFullPath($temporaryFull)
        if (-not $resolvedCleanup.StartsWith($tempBase, [StringComparison]::OrdinalIgnoreCase)) {
            throw "Refusing unsafe cleanup path: $resolvedCleanup"
        }
        Remove-Item -LiteralPath $resolvedCleanup -Recurse -Force
    }
}

if ($script:Failures.Count -gt 0) {
    Write-Host "YUANCIPU RELEASED IMMUTABILITY FAILED: $($script:Checks) checks, $($script:Failures.Count) failures."
    foreach ($failure in $script:Failures) { Write-Host "- $failure" }
    exit 1
}

Write-Host "YUANCIPU RELEASED IMMUTABILITY PASSED: $($script:Checks) checks, 0 failures."
