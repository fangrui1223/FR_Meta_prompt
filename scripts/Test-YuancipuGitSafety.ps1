[CmdletBinding()]
param(
    [string]$RepositoryRoot = (Split-Path -Parent $PSScriptRoot)
)

$ErrorActionPreference = 'Stop'

$checks = New-Object System.Collections.Generic.List[string]
$failures = New-Object System.Collections.Generic.List[string]
$utf8NoBom = New-Object System.Text.UTF8Encoding($false)

function Add-Check {
    param([bool]$Condition, [string]$Message)
    if ($Condition) {
        $script:checks.Add($Message)
        Write-Output "PASS: $Message"
    }
    else {
        $script:failures.Add($Message)
        Write-Output "FAIL: $Message"
    }
}

function Invoke-RepoGit {
    param(
        [Parameter(Mandatory)][string]$Root,
        [Parameter(Mandatory)][string[]]$Arguments,
        [int[]]$AllowedExitCodes = @(0)
    )
    $output = @(& $script:gitCommand -c core.safecrlf=false -c core.quotepath=false -C $Root @Arguments 2>&1)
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

function Write-Utf8Text {
    param([Parameter(Mandatory)][string]$Path, [Parameter(Mandatory)][string]$Text)
    [IO.File]::WriteAllText($Path, $Text, $script:utf8NoBom)
}

function Invoke-HistoryPreflight {
    param(
        [Parameter(Mandatory)][string]$HistoryScript,
        [Parameter(Mandatory)][string]$Root,
        [Parameter(Mandatory)][ValidateSet('recommendation', 'publication')][string]$Operation
    )
    $line = @(& $HistoryScript -Operation $Operation -Mode Preflight -PromptId 'MP-TEST-GIT-001' -Version '1.0.0' -RepositoryRoot $Root) | Select-Object -Last 1
    return ([string]$line | ConvertFrom-Json)
}

$repositoryRootFull = (Resolve-Path -LiteralPath $RepositoryRoot).Path.TrimEnd('\')
$gitCommand = (Get-Command git.exe -ErrorAction Stop).Source
$historyScript = Join-Path $repositoryRootFull 'scripts\New-YuancipuLocalHistory.ps1'
$attributesPath = Join-Path $repositoryRootFull '.gitattributes'
$planPath = Join-Path $repositoryRootFull 'docs\YUANCIPU_PROJECT_PLAN.md'

Add-Check (Test-Path -LiteralPath $historyScript -PathType Leaf) '本地历史写入器存在'
Add-Check (Test-Path -LiteralPath $attributesPath -PathType Leaf) 'Git 属性文件存在'

$gitRoot = (Invoke-RepoGit -Root $repositoryRootFull -Arguments @('rev-parse', '--show-toplevel')).Output[0].TrimEnd('/') -replace '/', '\'
Add-Check ($gitRoot.Equals($repositoryRootFull, [StringComparison]::OrdinalIgnoreCase)) '受测目录就是当前 Git 根目录'

$requiredImageExtensions = @('png', 'jpg', 'jpeg', 'webp', 'avif', 'heic', 'tif', 'tiff', 'bmp', 'psd')
$attributes = Get-Content -LiteralPath $attributesPath -Raw -Encoding UTF8
foreach ($extension in $requiredImageExtensions) {
    Add-Check ($attributes -match "(?m)^\*\.$([regex]::Escape($extension))\s+filter=lfs\s+diff=lfs\s+merge=lfs\s+-text\s*$") ".${extension} 明确由 Git LFS 跟踪"
}

$trackedImages = @((Invoke-RepoGit -Root $repositoryRootFull -Arguments @('ls-files')).Output | Where-Object {
        $_ -match '(?i)\.(png|jpg|jpeg|webp|avif|heic|tif|tiff|bmp|psd)$'
    } | Sort-Object -Unique)
$lfsImages = @((Invoke-RepoGit -Root $repositoryRootFull -Arguments @('lfs', 'ls-files', '-n')).Output | Sort-Object -Unique)
$missingLfs = @($trackedImages | Where-Object { $lfsImages -notcontains $_ })
$unexpectedLfs = @($lfsImages | Where-Object { $_ -match '(?i)\.(png|jpg|jpeg|webp|avif|heic|tif|tiff|bmp|psd)$' -and $trackedImages -notcontains $_ })
Add-Check ($trackedImages.Count -gt 0) "当前仓库包含已跟踪图片（$($trackedImages.Count) 个）"
Add-Check ($missingLfs.Count -eq 0) "所有已跟踪图片都有 LFS 指针（缺失 $($missingLfs.Count) 个）"
Add-Check ($unexpectedLfs.Count -eq 0) "LFS 图片清单与 Git 跟踪清单一致（多余 $($unexpectedLfs.Count) 个）"

$lfsFsck = Invoke-RepoGit -Root $repositoryRootFull -Arguments @('lfs', 'fsck', '--pointers') -AllowedExitCodes @(0, 1)
Add-Check ($lfsFsck.ExitCode -eq 0) '当前仓库 Git LFS 指针与本地对象通过 fsck'

if ($trackedImages.Count -gt 0) {
    $sample = $trackedImages[0]
    $sampleAttributes = (Invoke-RepoGit -Root $repositoryRootFull -Arguments @('check-attr', 'filter', 'diff', 'merge', 'text', '--', $sample)).Output -join [Environment]::NewLine
    Add-Check ($sampleAttributes -match 'filter: lfs') '真实图片的 filter 属性解析为 lfs'
    Add-Check ($sampleAttributes -match 'diff: lfs') '真实图片的 diff 属性解析为 lfs'
    Add-Check ($sampleAttributes -match 'merge: lfs') '真实图片的 merge 属性解析为 lfs'
    Add-Check ($sampleAttributes -match 'text: unset') '真实图片明确禁用文本规范化'
}

$plan = Get-Content -LiteralPath $planPath -Raw -Encoding UTF8
Add-Check ($plan.Contains('| 第一版网络 | 本机使用，不实现中央同步 |')) '第一版明确不实现中央同步'
Add-Check ($plan.Contains('同步冲突未来必须停止并由用户选择，不自动合并')) '未来同步冲突策略明确为停止并人工选择'

$tempBase = [IO.Path]::GetFullPath([IO.Path]::GetTempPath()).TrimEnd('\')
$tempRoot = Join-Path $tempBase ("yuancipu-p8-git-" + [Guid]::NewGuid().ToString('N'))
$tempRootFull = [IO.Path]::GetFullPath($tempRoot)
if (-not $tempRootFull.StartsWith($tempBase + '\', [StringComparison]::OrdinalIgnoreCase) -or
    -not ([IO.Path]::GetFileName($tempRootFull)).StartsWith('yuancipu-p8-git-', [StringComparison]::Ordinal)) {
    throw "Unsafe test directory: $tempRootFull"
}

try {
    New-Item -ItemType Directory -Path (Join-Path $tempRootFull 'prompts\MP-TEST-GIT-001\versions\1.0.0') -Force | Out-Null
    New-Item -ItemType Directory -Path (Join-Path $tempRootFull 'assets') -Force | Out-Null
    Copy-Item -LiteralPath $attributesPath -Destination (Join-Path $tempRootFull '.gitattributes')

    $registryBaseline = '{"prompt_families":[{"prompt_id":"MP-TEST-GIT-001","path":"prompts/MP-TEST-GIT-001","recommended_version":"1.0.0","versions":[{"version":"1.0.0","manifest":"prompts/MP-TEST-GIT-001/versions/1.0.0/manifest.json"}]}]}'
    $manifestBaseline = '{"prompt_id":"MP-TEST-GIT-001","version":"1.0.0","status":"draft"}'
    $managementBaseline = '{"prompt_id":"MP-TEST-GIT-001","marker":"baseline"}'
    Write-Utf8Text -Path (Join-Path $tempRootFull 'registry.json') -Text $registryBaseline
    Write-Utf8Text -Path (Join-Path $tempRootFull 'prompts\MP-TEST-GIT-001\versions\1.0.0\manifest.json') -Text $manifestBaseline
    Write-Utf8Text -Path (Join-Path $tempRootFull 'prompts\MP-TEST-GIT-001\management.json') -Text $managementBaseline
    Write-Utf8Text -Path (Join-Path $tempRootFull 'unrelated-staged.txt') -Text 'baseline'
    Write-Utf8Text -Path (Join-Path $tempRootFull 'conflict.txt') -Text 'baseline'
    [IO.File]::WriteAllBytes((Join-Path $tempRootFull 'assets\sample.png'), [Convert]::FromBase64String('iVBORw0KGgoAAAANSUhEUgAAAAEAAAABCAQAAAC1HAwCAAAAC0lEQVR42mNk+A8AAQUBAScY42YAAAAASUVORK5CYII='))

    Invoke-RepoGit -Root $tempRootFull -Arguments @('init') | Out-Null
    Invoke-RepoGit -Root $tempRootFull -Arguments @('config', 'user.name', 'Yuancipu P8 Test') | Out-Null
    Invoke-RepoGit -Root $tempRootFull -Arguments @('config', 'user.email', 'yuancipu-p8@local') | Out-Null
    Invoke-RepoGit -Root $tempRootFull -Arguments @('lfs', 'install', '--local') | Out-Null
    Invoke-RepoGit -Root $tempRootFull -Arguments @('add', '-A') | Out-Null
    Invoke-RepoGit -Root $tempRootFull -Arguments @('commit', '-m', 'test: baseline') | Out-Null

    $pointer = (Invoke-RepoGit -Root $tempRootFull -Arguments @('show', 'HEAD:assets/sample.png')).Output -join [Environment]::NewLine
    Add-Check ($pointer.StartsWith('version https://git-lfs.github.com/spec/v1')) '隔离仓库提交中的图片是 LFS 指针'
    Add-Check ($pointer -match '(?m)^oid sha256:[0-9a-f]{64}\r?$') '隔离 LFS 指针包含 SHA-256 对象 ID'
    Add-Check ((Invoke-RepoGit -Root $tempRootFull -Arguments @('lfs', 'ls-files', '-n')).Output -contains 'assets/sample.png') '隔离仓库 LFS 清单包含测试图片'

    Write-Utf8Text -Path (Join-Path $tempRootFull 'unrelated-staged.txt') -Text 'user staged change'
    Invoke-RepoGit -Root $tempRootFull -Arguments @('add', '--', 'unrelated-staged.txt') | Out-Null
    Write-Utf8Text -Path (Join-Path $tempRootFull 'unrelated-working.txt') -Text 'user untracked change'
    $unrelatedIndexBefore = (Invoke-RepoGit -Root $tempRootFull -Arguments @('rev-parse', ':unrelated-staged.txt')).Output[0]

    $preflight = Invoke-HistoryPreflight -HistoryScript $historyScript -Root $tempRootFull -Operation recommendation
    Add-Check ([bool]$preflight.ready) '无关改动不会错误阻断精确提交预检'
    Add-Check ([bool]$preflight.unrelated_changes_present) '预检会显式报告无关工作树改动'
    Add-Check ([int]$preflight.unrelated_change_count -ge 2) '预检统计已暂存和未跟踪的无关改动'
    Add-Check (@($preflight.target_files).Count -eq 2) '推荐操作只声明两个关键状态目标'

    Write-Utf8Text -Path (Join-Path $tempRootFull 'registry.json') -Text ($registryBaseline.TrimEnd('}') + ',"git_test_marker":"recommendation"}')
    Write-Utf8Text -Path (Join-Path $tempRootFull 'prompts\MP-TEST-GIT-001\management.json') -Text '{"prompt_id":"MP-TEST-GIT-001","marker":"recommendation"}'
    $historyOutput = @(& $historyScript -Operation recommendation -Mode Commit -PromptId 'MP-TEST-GIT-001' -Version '1.0.0' -ExpectedHead ([string]$preflight.head) -RepositoryRoot $tempRootFull)
    $historyCommitLine = @($historyOutput | Where-Object { [string]$_ -like 'YUANCIPU_HISTORY_COMMIT=*' }) | Select-Object -Last 1
    Add-Check (-not [string]::IsNullOrWhiteSpace([string]$historyCommitLine)) '精确本地历史提交返回稳定提交 ID'

    $commitFiles = @((Invoke-RepoGit -Root $tempRootFull -Arguments @('diff-tree', '--no-commit-id', '--name-only', '-r', 'HEAD')).Output | Sort-Object)
    $expectedCommitFiles = @('prompts/MP-TEST-GIT-001/management.json', 'registry.json') | Sort-Object
    Add-Check (($commitFiles -join '|') -eq ($expectedCommitFiles -join '|')) '推荐提交只包含 registry 与 management'
    $stagedAfter = @((Invoke-RepoGit -Root $tempRootFull -Arguments @('diff', '--cached', '--name-only')).Output)
    Add-Check ($stagedAfter.Count -eq 1 -and $stagedAfter[0] -eq 'unrelated-staged.txt') '用户原有暂存区在精确提交后保持不变'
    $unrelatedIndexAfter = (Invoke-RepoGit -Root $tempRootFull -Arguments @('rev-parse', ':unrelated-staged.txt')).Output[0]
    Add-Check ($unrelatedIndexAfter -eq $unrelatedIndexBefore) '无关暂存对象 ID 未被改写'
    Add-Check (Test-Path -LiteralPath (Join-Path $tempRootFull 'unrelated-working.txt') -PathType Leaf) '无关未跟踪文件未被删除或移动'

    $concurrencyPreflight = Invoke-HistoryPreflight -HistoryScript $historyScript -Root $tempRootFull -Operation publication
    $oldHead = [string]$concurrencyPreflight.head
    $branchRef = (Invoke-RepoGit -Root $tempRootFull -Arguments @('symbolic-ref', 'HEAD')).Output[0]
    $headTree = (Invoke-RepoGit -Root $tempRootFull -Arguments @('rev-parse', 'HEAD^{tree}')).Output[0]
    $advancedCommit = (("concurrent branch advance" | & $gitCommand -c user.name='Yuancipu P8 Test' -c user.email='yuancipu-p8@local' -C $tempRootFull commit-tree $headTree -p $oldHead 2>&1) | Select-Object -Last 1).ToString().Trim()
    if ($LASTEXITCODE -ne 0) { throw 'Cannot create isolated concurrent commit.' }
    Invoke-RepoGit -Root $tempRootFull -Arguments @('update-ref', $branchRef, $advancedCommit, $oldHead) | Out-Null
    Write-Utf8Text -Path (Join-Path $tempRootFull 'registry.json') -Text ($registryBaseline.TrimEnd('}') + ',"git_test_marker":"publication"}')
    Write-Utf8Text -Path (Join-Path $tempRootFull 'prompts\MP-TEST-GIT-001\versions\1.0.0\manifest.json') -Text '{"prompt_id":"MP-TEST-GIT-001","version":"1.0.0","status":"released"}'
    $concurrencyRejected = $false
    $concurrencyMessage = ''
    try {
        & $historyScript -Operation publication -Mode Commit -PromptId 'MP-TEST-GIT-001' -Version '1.0.0' -ExpectedHead $oldHead -RepositoryRoot $tempRootFull | Out-Null
    }
    catch {
        $concurrencyRejected = $true
        $concurrencyMessage = $_.Exception.Message
    }
    Add-Check $concurrencyRejected '预检后 HEAD 变化会阻止关键状态提交'
    Add-Check ($concurrencyMessage -match 'HEAD changed after preflight') '并发阻断给出明确的刷新确认提示'
    Add-Check (((Invoke-RepoGit -Root $tempRootFull -Arguments @('rev-parse', 'HEAD')).Output[0]) -eq $advancedCommit) '并发阻断不会回退或覆盖新 HEAD'

    Write-Utf8Text -Path (Join-Path $tempRootFull 'registry.json') -Text ($registryBaseline.TrimEnd('}') + ',"git_test_marker":"recommendation"}')
    Write-Utf8Text -Path (Join-Path $tempRootFull 'prompts\MP-TEST-GIT-001\versions\1.0.0\manifest.json') -Text $manifestBaseline
    Invoke-RepoGit -Root $tempRootFull -Arguments @('restore', '--staged', '--', 'unrelated-staged.txt') | Out-Null
    Invoke-RepoGit -Root $tempRootFull -Arguments @('checkout', '-b', 'p8-conflict-side') | Out-Null
    Write-Utf8Text -Path (Join-Path $tempRootFull 'conflict.txt') -Text 'side branch'
    Invoke-RepoGit -Root $tempRootFull -Arguments @('add', '--', 'conflict.txt') | Out-Null
    Invoke-RepoGit -Root $tempRootFull -Arguments @('commit', '-m', 'test: side conflict') | Out-Null
    Invoke-RepoGit -Root $tempRootFull -Arguments @('checkout', $branchRef.Replace('refs/heads/', '')) | Out-Null
    Write-Utf8Text -Path (Join-Path $tempRootFull 'conflict.txt') -Text 'main branch'
    Invoke-RepoGit -Root $tempRootFull -Arguments @('add', '--', 'conflict.txt') | Out-Null
    Invoke-RepoGit -Root $tempRootFull -Arguments @('commit', '-m', 'test: main conflict') | Out-Null
    $merge = Invoke-RepoGit -Root $tempRootFull -Arguments @('merge', '--no-edit', 'p8-conflict-side') -AllowedExitCodes @(0, 1)
    Add-Check ($merge.ExitCode -eq 1) '隔离仓库成功形成未解决合并冲突'
    $conflictPreflight = Invoke-HistoryPreflight -HistoryScript $historyScript -Root $tempRootFull -Operation recommendation
    Add-Check (-not [bool]$conflictPreflight.ready) '存在未解决冲突时预检停止'
    Add-Check ((@($conflictPreflight.blockers) -join ' ') -match 'Unresolved Git conflicts') '冲突停止原因被明确返回'

    $conflictHead = (Invoke-RepoGit -Root $tempRootFull -Arguments @('rev-parse', 'HEAD')).Output[0]
    $conflictRejected = $false
    try {
        & $historyScript -Operation recommendation -Mode Commit -PromptId 'MP-TEST-GIT-001' -Version '1.0.0' -ExpectedHead $conflictHead -RepositoryRoot $tempRootFull | Out-Null
    }
    catch {
        $conflictRejected = $_.Exception.Message -match 'Unresolved Git conflicts'
    }
    Add-Check $conflictRejected '提交阶段再次检查并拒绝未解决冲突'
    Add-Check (((Invoke-RepoGit -Root $tempRootFull -Arguments @('rev-parse', 'HEAD')).Output[0]) -eq $conflictHead) '冲突阻断不会移动分支 HEAD'
}
finally {
    if (Test-Path -LiteralPath $tempRootFull) {
        Remove-Item -LiteralPath $tempRootFull -Recurse -Force
    }
}

Write-Output "YUANCIPU GIT/LFS SAFETY RESULT: $($checks.Count) checks, $($failures.Count) failures."
if ($failures.Count -gt 0) {
    throw "Git/LFS safety verification failed: $($failures -join '; ')"
}
