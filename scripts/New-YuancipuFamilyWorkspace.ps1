[CmdletBinding(SupportsShouldProcess, ConfirmImpact = 'Medium')]
param(
    [Parameter(Mandatory)]
    [ValidatePattern('^MP-[A-Z0-9]+(?:-[A-Z0-9]+)+-[0-9]{3}$')]
    [string]$PromptId,

    [Parameter(Mandatory)]
    [ValidateLength(1, 160)]
    [string]$DisplayName,

    [string]$ChinesePromptPath,

    [string]$EnglishPromptPath,

    [string]$RepositoryRoot = (Split-Path -Parent $PSScriptRoot)
)

$ErrorActionPreference = 'Stop'

function Read-OptionalDraft {
    param([string]$Path, [string]$Label)
    if ([string]::IsNullOrWhiteSpace($Path)) { return '' }
    $resolved = (Resolve-Path -LiteralPath $Path).Path
    if ([IO.Path]::GetExtension($resolved).ToLowerInvariant() -notin @('.md', '.txt')) {
        throw "$Label must be a Markdown or text file: $resolved"
    }
    $content = Get-Content -LiteralPath $resolved -Raw -Encoding UTF8
    if ([string]::IsNullOrWhiteSpace($content)) {
        throw "$Label is empty: $resolved"
    }
    return $content.TrimEnd() + [Environment]::NewLine
}

function Write-Utf8Text {
    param([string]$Path, [string]$Text)
    [IO.File]::WriteAllText($Path, $Text, [Text.UTF8Encoding]::new($false))
}

function Write-Utf8Json {
    param([string]$Path, [object]$Value)
    Write-Utf8Text -Path $Path -Text (($Value | ConvertTo-Json -Depth 30) + [Environment]::NewLine)
}

$repositoryRootFull = (Resolve-Path -LiteralPath $RepositoryRoot).Path
$registryPath = Join-Path $repositoryRootFull 'registry.json'
$registry = Get-Content -LiteralPath $registryPath -Raw -Encoding UTF8 | ConvertFrom-Json
if (@($registry.prompt_families | Where-Object { $_.prompt_id -eq $PromptId }).Count -gt 0) {
    throw "Prompt family is already registered; use a new version workflow instead: $PromptId"
}

$zhContent = Read-OptionalDraft -Path $ChinesePromptPath -Label 'Chinese Prompt draft'
$enContent = Read-OptionalDraft -Path $EnglishPromptPath -Label 'English Prompt draft'
$workspaceRoot = Join-Path $repositoryRootFull '.fr-meta-prompt\yuancipu\workspaces\families'
$targetPath = Join-Path $workspaceRoot $PromptId
if (Test-Path -LiteralPath $targetPath) {
    throw "Family workspace already exists and will not be overwritten: $targetPath"
}

$zhState = if ([string]::IsNullOrWhiteSpace($zhContent)) { 'missing' } else { 'draft' }
$enState = if ([string]::IsNullOrWhiteSpace($enContent)) { 'pending_sync' } else { 'pending_semantic_review' }
$blockers = [System.Collections.Generic.List[string]]::new()
if ($zhState -eq 'missing') { $blockers.Add('中文母版缺失') }
if ($enState -eq 'pending_sync') { $blockers.Add('英文同步版待创建') }
if ($enState -eq 'pending_semantic_review') { $blockers.Add('英文同步版待语义复核') }

$now = [DateTimeOffset]::Now.ToString('o')
$workspace = [ordered]@{
    schema_version = 1
    workspace_id = "FAMILY-WORKSPACE-$PromptId"
    prompt_id = $PromptId
    display_name = $DisplayName
    initial_version = '1.0.0'
    content_type = 'prompt'
    registration_state = 'unregistered'
    created_at = $now
    updated_at = $now
    content_status = [ordered]@{
        'zh-CN' = $zhState
        'en-US' = $enState
    }
    files = [ordered]@{
        'zh-CN' = 'drafts/prompt.zh-CN.md'
        'en-US' = 'drafts/prompt.en-US.md'
        codex_task = 'codex-task.zh-CN.md'
    }
    publish_blockers = @($blockers)
    safety = [ordered]@{
        may_update_registry = $false
        may_publish = $false
        stable_reference_available = $false
    }
}

$taskAction = if ($zhState -eq 'missing') {
    '先与用户对话澄清用途、输入契约、输出格式和验收标准，再创建中文母版与语义等价英文版。'
}
elseif ($enState -eq 'pending_sync') {
    '保留中文母版规则、优先级、输入契约和输出格式，补齐适合英文模型理解的语义等价英文同步版。'
}
else {
    '复核现有中英文草稿是否语义等价，列出差异并修正英文版；未经用户确认不得发布。'
}
$task = @"
# Codex 任务：新 Prompt 家族双语首版

工作台：`FAMILY-WORKSPACE-$PromptId`
拟用 Prompt ID：`$PromptId`
拟用首版：`1.0.0`
名称：$DisplayName

## 任务

$taskAction

## 约束

- 中文 `drafts/prompt.zh-CN.md` 是 Prompt 内容母版。
- 英文 `drafts/prompt.en-US.md` 必须语义等价，不做机械逐字翻译。
- 当前工作台尚未登记，不得把 `$PromptId@1.0.0#zh-CN` 或 `#en-US` 当作正式稳定引用。
- 只修改本工作台草稿；不要更新 `registry.json`，不要发布，不要执行 Git 操作。
- 完成后说明变更、尚待用户确认的问题和建议的迭代总结。
"@

if (-not $PSCmdlet.ShouldProcess($targetPath, "Create unregistered family workspace for $PromptId")) {
    Write-Output "WhatIf: would create unregistered workspace $targetPath"
    Write-Output "Chinese state: $zhState"
    Write-Output "English state: $enState"
    Write-Output "Publish blockers: $($blockers -join '；')"
    Write-Output 'registry.json would not be changed.'
    return
}

$tempRoot = Join-Path $repositoryRootFull '.fr-meta-prompt\yuancipu\temp\family-workspaces'
$tempPath = Join-Path $tempRoot ([Guid]::NewGuid().ToString('N'))
try {
    New-Item -ItemType Directory -Path (Join-Path $tempPath 'drafts') -Force | Out-Null
    Write-Utf8Text -Path (Join-Path $tempPath 'drafts\prompt.zh-CN.md') -Text $zhContent
    Write-Utf8Text -Path (Join-Path $tempPath 'drafts\prompt.en-US.md') -Text $enContent
    Write-Utf8Text -Path (Join-Path $tempPath 'codex-task.zh-CN.md') -Text ($task.Trim() + [Environment]::NewLine)
    Write-Utf8Json -Path (Join-Path $tempPath 'workspace.json') -Value $workspace
    New-Item -ItemType Directory -Path $workspaceRoot -Force | Out-Null
    [IO.Directory]::Move($tempPath, $targetPath)
    Write-Output "Created unregistered family workspace: $targetPath"
    Write-Output "Publish blockers: $($blockers -join '；')"
    Write-Output 'registry.json was not changed.'
}
finally {
    if (Test-Path -LiteralPath $tempPath -PathType Container) {
        Remove-Item -LiteralPath $tempPath -Recurse -Force
    }
}
