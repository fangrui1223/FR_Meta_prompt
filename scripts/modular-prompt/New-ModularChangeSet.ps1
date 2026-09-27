[CmdletBinding(SupportsShouldProcess = $true)]
param(
    [Parameter(Mandatory = $true)]
    [ValidatePattern('^MP-[A-Z0-9]+(?:-[A-Z0-9]+)+-\d{3}$')]
    [string]$PromptId,

    [Parameter(Mandatory = $true)]
    [ValidatePattern('^\d+\.\d+\.\d+(?:-[0-9A-Za-z.-]+)?$')]
    [string]$ParentVersion,

    [Parameter(Mandatory = $true)]
    [ValidatePattern('^\d+\.\d+\.\d+(?:-[0-9A-Za-z.-]+)?$')]
    [string]$ProposedVersion,

    [Parameter(Mandatory = $true)]
    [ValidateSet('zh-CN', 'en-US')]
    [string]$Language,

    [Parameter(Mandatory = $true)]
    [ValidatePattern('^[0-9]{2}-[A-Za-z0-9._-]+\.md$')]
    [string]$ModuleName,

    [Parameter(Mandatory = $true)]
    [ValidateLength(1, 4000)]
    [string]$Summary,

    [string]$EditedBodyPath
)

$ErrorActionPreference = 'Stop'
$repositoryRoot = Split-Path -Parent (Split-Path -Parent $PSScriptRoot)
$parentRoot = Join-Path $repositoryRoot "prompts\$PromptId\versions\$ParentVersion"
$assemblyPath = Join-Path $parentRoot 'source\assembly.json'
if (-not (Test-Path -LiteralPath $assemblyPath -PathType Leaf)) { throw "Parent has no modular source package: $PromptId@$ParentVersion" }
if (Test-Path -LiteralPath (Join-Path $repositoryRoot "prompts\$PromptId\versions\$ProposedVersion")) { throw "Proposed version already exists: $PromptId@$ProposedVersion" }

$assembly = Get-Content -Raw -LiteralPath $assemblyPath | ConvertFrom-Json
if ($assembly.prompt_id -ne $PromptId -or $assembly.version -ne $ParentVersion) { throw 'Parent assembly identity mismatch.' }
$source = $assembly.module_sources.PSObject.Properties[$ModuleName]
if ($null -eq $source) { throw "Module is not registered: $ModuleName" }
if (-not [bool]$source.Value.editable) { throw "Module is generated and cannot be edited directly: $ModuleName" }
$relative = @($assembly.ordered_modules.$Language | Where-Object { [IO.Path]::GetFileName([string]$_) -eq $ModuleName })[0]
if (-not $relative) { throw "Module is not registered for ${Language}: $ModuleName" }
$sourcePath = Join-Path $parentRoot ([string]$relative).Replace('/', [IO.Path]::DirectorySeparatorChar)

if ($EditedBodyPath) {
    $resolvedBody = (Resolve-Path -LiteralPath $EditedBodyPath).Path
    if (-not (Test-Path -LiteralPath $resolvedBody -PathType Leaf)) { throw 'EditedBodyPath is not a file.' }
    $bodyBytes = [IO.File]::ReadAllBytes($resolvedBody)
} else {
    $bodyBytes = [IO.File]::ReadAllBytes($sourcePath)
}
[Text.UTF8Encoding]::new($false, $true).GetString($bodyBytes) | Out-Null

$changeId = 'CHANGE-' + [DateTime]::Now.ToString('yyyyMMdd') + '-' + ([Guid]::NewGuid().ToString('N').Substring(0, 6).ToUpperInvariant())
$workspaceRelative = ".fr-meta-prompt/yuancipu/pending/$changeId"
$workspace = Join-Path $repositoryRoot $workspaceRelative.Replace('/', [IO.Path]::DirectorySeparatorChar)
$bodyRelative = "modules/$Language/$ModuleName"
$bodyTarget = Join-Path $workspace $bodyRelative.Replace('/', [IO.Path]::DirectorySeparatorChar)
$now = [DateTimeOffset]::Now.ToString('o')
$changeSet = [ordered]@{
    '$schema' = '../../../../schemas/yuancipu/modular-resources/pending-change-set.schema.json'
    schema_version = 1
    resource_type = 'pending_modular_change_set'
    change_id = $changeId
    prompt_id = $PromptId
    parent_version = $ParentVersion
    proposed_version = $ProposedVersion
    status = 'pending'
    summary = $Summary
    changes = @([ordered]@{ kind = 'module'; target = $ModuleName; language = $Language; workspace_path = $bodyRelative })
    created_at = $now
    updated_at = $now
}
$task = @"
请在当前 FR_Meta_prompt 仓库中处理模块化 pending 变更集。

- 变更集：$changeId
- 工作台：$workspaceRelative
- 父版本：$PromptId@$ParentVersion#$Language
- 建议目标版本：$PromptId@$ProposedVersion
- 模块：$ModuleName
- 用户说明：$Summary

执行要求：读取 AGENTS.md 和混合模块化计划书；先做影响分析，再以中文为母版完成英文语义同步；更新必要的数据、资源锁和 Manifest；资源型父版本必须通过 scripts/New-MetaPromptVersion.ps1 的统一资源编译路径创建新草稿，采用明确绑定的当前动作卡、当前动作集成员和当前版型卡；卡片待补充、待复核、删除或不兼容时停止，不回退、不漏卡。新资源草稿只修改 source/rules/ 中的双语规则来源，再运行 scripts/Complete-MetaPromptVersion.ps1；完成、更新活动 Prompt 或提交前运行 scripts/Test-MetaPromptResourceFreshness.ps1 检查该新版本。禁止通过父版旧资源锁或旧构建器绕过当前资源检查。普通无资源版本仍按其 assembly 构建器处理。不得直接覆盖父版本，不得发布、推荐、切换 canonical 或删除历史。
"@

if ($PSCmdlet.ShouldProcess($workspace, "Create isolated pending change set $changeId")) {
    [IO.Directory]::CreateDirectory((Split-Path -Parent $bodyTarget)) | Out-Null
    [IO.File]::WriteAllBytes($bodyTarget, $bodyBytes)
    $utf8 = [Text.UTF8Encoding]::new($false)
    [IO.File]::WriteAllText((Join-Path $workspace 'change-set.json'), (($changeSet | ConvertTo-Json -Depth 20) + "`n"), $utf8)
    [IO.File]::WriteAllText((Join-Path $workspace 'codex-task.md'), $task.Replace("`r`n", "`n"), $utf8)
}

[pscustomobject]@{
    change_id = $changeId
    status = 'pending'
    workspace = $workspaceRelative
    change_set = "$workspaceRelative/change-set.json"
    task = "$workspaceRelative/codex-task.md"
} | ConvertTo-Json
