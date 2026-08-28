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

执行要求：读取 AGENTS.md 和混合模块化计划书；先做影响分析，再以中文为母版完成英文语义同步；更新必要的数据、资源锁和 Manifest；用 canonical-prep 构建器渲染完整双语 Prompt；所有校验通过后才原子化创建新草稿。不得直接覆盖父版本，不得发布、推荐、切换 canonical 或删除历史。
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
