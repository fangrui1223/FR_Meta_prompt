[CmdletBinding(SupportsShouldProcess, ConfirmImpact = 'Medium')]
param(
    [Parameter(Mandatory)]
    [string]$SourceDirectory,

    [Parameter(Mandatory)]
    [ValidatePattern('^MP-[A-Z0-9]+(?:-[A-Z0-9]+)+-[0-9]{3}$')]
    [string]$PromptId,

    [Parameter(Mandatory)]
    [ValidatePattern('^(0|[1-9][0-9]*)\.(0|[1-9][0-9]*)\.(0|[1-9][0-9]*)$')]
    [string]$Version,

    [ValidatePattern('^(0|[1-9][0-9]*)\.(0|[1-9][0-9]*)\.(0|[1-9][0-9]*)$')]
    [string]$SourcePromptVersion,

    [ValidatePattern('^(0|[1-9][0-9]*)\.(0|[1-9][0-9]*)\.(0|[1-9][0-9]*)$')]
    [string]$ParentVersion,

    [string]$RepositoryRoot = (Split-Path -Parent $PSScriptRoot)
)

$ErrorActionPreference = 'Stop'

function Read-JsonPreserveStrings {
    param([string]$Path)
    $raw = Get-Content -LiteralPath $Path -Raw -Encoding UTF8
    if ((Get-Command ConvertFrom-Json).Parameters.ContainsKey('DateKind')) { return $raw | ConvertFrom-Json -DateKind String }
    return $raw | ConvertFrom-Json
}

function Write-Utf8Text {
    param([string]$Path, [string]$Text)
    $parent = Split-Path -Parent $Path
    if (-not [string]::IsNullOrWhiteSpace($parent)) { New-Item -ItemType Directory -Path $parent -Force | Out-Null }
    [IO.File]::WriteAllText($Path, $Text, [Text.UTF8Encoding]::new($false))
}

function Write-Utf8Json {
    param([string]$Path, [object]$Value)
    Write-Utf8Text -Path $Path -Text (($Value | ConvertTo-Json -Depth 50) + [Environment]::NewLine)
}

$repositoryRootFull = (Resolve-Path -LiteralPath $RepositoryRoot).Path
$sourceFull = (Resolve-Path -LiteralPath $SourceDirectory).Path
$registry = Read-JsonPreserveStrings -Path (Join-Path $repositoryRootFull 'registry.json')
$families = @($registry.prompt_families | Where-Object { $_.prompt_id -eq $PromptId })
if ($families.Count -ne 1) { throw "Prompt family is not uniquely registered: $PromptId" }
$family = $families[0]
if (@($family.versions.version) -contains $Version) { throw "Target version is already registered: $PromptId@$Version" }
$resolvedParentVersion = if ([string]::IsNullOrWhiteSpace($ParentVersion)) { $SourcePromptVersion } else { $ParentVersion }
if ([string]::IsNullOrWhiteSpace($resolvedParentVersion)) { throw 'ParentVersion is required.' }
$parentRecords = @($family.versions | Where-Object { $_.version -eq $resolvedParentVersion })
if ($parentRecords.Count -ne 1) { throw "Parent version is not registered: $PromptId@$resolvedParentVersion" }
$parentManifestPath = Join-Path $repositoryRootFull ($parentRecords[0].manifest -replace '/', '\')
$parentManifest = Read-JsonPreserveStrings -Path $parentManifestPath
$parentType = if ($parentManifest.PSObject.Properties.Name -contains 'content_type') { [string]$parentManifest.content_type } else { 'prompt' }
if ($parentType -notin @('prompt', 'skill')) { throw "Parent version has unsupported content type: $parentType" }
$parentSelector = if ($parentType -eq 'skill') { 'skill' } else { 'zh-CN' }

if ($parentType -eq 'prompt') {
    $derivedSourcePromptVersion = $resolvedParentVersion
}
else {
    $sourceReference = [string]$parentManifest.source_prompt_references.'zh-CN'
    if ($sourceReference -notmatch ('^' + [regex]::Escape($PromptId) + '@(?<version>[0-9]+\.[0-9]+\.[0-9]+)#zh-CN$')) {
        throw "Parent Skill does not contain a valid source Prompt reference: $PromptId@$resolvedParentVersion"
    }
    $derivedSourcePromptVersion = $Matches.version
}
if (-not [string]::IsNullOrWhiteSpace($SourcePromptVersion) -and $SourcePromptVersion -ne $derivedSourcePromptVersion) {
    throw "SourcePromptVersion conflicts with the parent lineage: expected $derivedSourcePromptVersion"
}
$SourcePromptVersion = $derivedSourcePromptVersion
$sourceRecords = @($family.versions | Where-Object { $_.version -eq $SourcePromptVersion })
if ($sourceRecords.Count -ne 1) { throw "Source Prompt version is not registered: $PromptId@$SourcePromptVersion" }
$sourceManifestPath = Join-Path $repositoryRootFull ($sourceRecords[0].manifest -replace '/', '\')
$sourceManifest = Read-JsonPreserveStrings -Path $sourceManifestPath
$sourceType = if ($sourceManifest.PSObject.Properties.Name -contains 'content_type') { [string]$sourceManifest.content_type } else { 'prompt' }
if ($sourceType -ne 'prompt') { throw "SourcePromptVersion must identify a Prompt version, not $sourceType."
}
$sourceVersionDirectory = Split-Path -Parent $sourceManifestPath
$sourcePromptFiles = [ordered]@{}
foreach ($language in @('zh-CN', 'en-US')) {
    $relative = [string]$sourceManifest.files.$language
    $path = Join-Path $sourceVersionDirectory ($relative -replace '/', '\')
    if (-not (Test-Path -LiteralPath $path -PathType Leaf)) { throw "Source Prompt file is missing: $path" }
    $sourcePromptFiles[$language] = $path
}

$checker = Join-Path $repositoryRootFull 'scripts\Test-YuancipuSkillPackage.ps1'
$reportJson = & $checker -SourceDirectory $sourceFull
$report = $reportJson | ConvertFrom-Json
if (@($report.safety_blockers).Count -gt 0) { throw "Skill import safety blockers: $(@($report.safety_blockers) -join '；')" }

$workspaceRoot = Join-Path $repositoryRootFull '.fr-meta-prompt\yuancipu\workspaces\skill-imports'
$workspaceName = "$PromptId@$Version"
$targetPath = Join-Path $workspaceRoot $workspaceName
if (Test-Path -LiteralPath $targetPath) { throw "Skill import workspace already exists and will not be overwritten: $targetPath" }
$staticState = [string]$report.state
$semanticReview = if (Test-Path -LiteralPath (Join-Path $sourceFull 'references\skill-review.zh-CN.md') -PathType Leaf) { 'pending' } else { 'missing' }
$blockers = [System.Collections.Generic.List[string]]::new()
foreach ($item in @($report.errors)) { $blockers.Add([string]$item) }
if ($semanticReview -eq 'missing') { $blockers.Add('中文 Skill 审阅文件缺失') }
$blockers.Add('中文审阅尚未标记通过')
$blockers.Add('当前为未登记导入工作台')

$workspace = [ordered]@{
    schema_version = 1
    workspace_id = "SKILL-IMPORT-$PromptId@$Version"
    prompt_id = $PromptId
    version = $Version
    parent_version = $resolvedParentVersion
    parent_reference = "$PromptId@$resolvedParentVersion#$parentSelector"
    content_type = 'skill'
    registration_state = 'unregistered'
    created_at = [DateTimeOffset]::Now.ToString('o')
    source_prompt_references = [ordered]@{
        'zh-CN' = "$PromptId@$SourcePromptVersion#zh-CN"
        'en-US' = "$PromptId@$SourcePromptVersion#en-US"
    }
    authority = [ordered]@{ master_language = 'en-US'; entrypoint = 'package/SKILL.md'; review_language = 'zh-CN'; review_file = 'package/references/skill-review.zh-CN.md' }
    static_validation = [ordered]@{ state = $staticState; report = 'source-validation.json' }
    semantic_review = $semanticReview
    publish_blockers = @($blockers)
    safety = [ordered]@{ may_install = $false; may_invoke = $false; may_execute_scripts = $false; may_publish = $false }
}

if (-not $PSCmdlet.ShouldProcess($targetPath, "Copy Skill package into an unregistered, non-executable workspace")) {
    Write-Output "WhatIf: would import Skill package to $targetPath"
    Write-Output "Static validation: $staticState"
    Write-Output "Files: $($report.summary.file_count); scripts detected but not executed: $($report.summary.script_count)"
    Write-Output "Publish blockers: $($blockers -join '；')"
    Write-Output 'registry.json would not be changed.'
    return
}

$tempRoot = Join-Path $repositoryRootFull '.fr-meta-prompt\yuancipu\temp\skill-imports'
$tempPath = Join-Path $tempRoot ([Guid]::NewGuid().ToString('N'))
try {
    $packagePath = Join-Path $tempPath 'package'
    New-Item -ItemType Directory -Path $packagePath -Force | Out-Null
    foreach ($item in @(Get-ChildItem -LiteralPath $sourceFull -Force)) { Copy-Item -LiteralPath $item.FullName -Destination $packagePath -Recurse -Force }
    $referencesPath = Join-Path $packagePath 'references'
    New-Item -ItemType Directory -Path $referencesPath -Force | Out-Null
    Copy-Item -LiteralPath $sourcePromptFiles['zh-CN'] -Destination (Join-Path $referencesPath 'source-prompt.zh-CN.md') -Force
    Copy-Item -LiteralPath $sourcePromptFiles['en-US'] -Destination (Join-Path $referencesPath 'source-prompt.en-US.md') -Force
    if ($semanticReview -eq 'missing') {
        Write-Utf8Text -Path (Join-Path $referencesPath 'skill-review.zh-CN.md') -Text "# Skill 中文审阅草稿`r`n`r`n> 待人工补齐并完成语义复核；此占位文件不能用于发布。`r`n"
    }
    Write-Utf8Json -Path (Join-Path $tempPath 'source-validation.json') -Value $report
    Write-Utf8Json -Path (Join-Path $tempPath 'workspace.json') -Value $workspace
    $task = "# Codex 任务：修复并登记 Skill 草稿`r`n`r`n工作台：$($workspace.workspace_id)`r`n父版本：$($workspace.parent_reference)`r`n来源 Prompt：$PromptId@$SourcePromptVersion#zh-CN / #en-US`r`n`r`n只在该工作台内修复静态错误、补齐中文审阅并核对来源追溯。不得安装、调用或执行 Skill 及 package/scripts 中任何程序；不得直接更新 registry.json 或发布。完成后给出迭代原因、已解决问题和剩余问题。`r`n"
    Write-Utf8Text -Path (Join-Path $tempPath 'codex-task.zh-CN.md') -Text $task
    New-Item -ItemType Directory -Path $workspaceRoot -Force | Out-Null
    [IO.Directory]::Move($tempPath, $targetPath)
    Write-Output "Imported non-executable Skill workspace: $targetPath"
    Write-Output "Static validation: $staticState"
    Write-Output "Publish blockers: $($blockers -join '；')"
    Write-Output 'registry.json was not changed; no Skill script was executed.'
}
finally {
    if (Test-Path -LiteralPath $tempPath -PathType Container) { Remove-Item -LiteralPath $tempPath -Recurse -Force }
}
