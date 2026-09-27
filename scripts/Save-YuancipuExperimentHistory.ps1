[CmdletBinding()]
param(
    [Parameter(Mandatory)][string]$RepositoryRoot,
    [Parameter(Mandatory)][string]$PlanPath,
    [switch]$ReleasePreparedLock
)

# A private, resumable transaction. The caller builds an immutable file plan;
# this script never stages the working tree or consumes the user's index.
$ErrorActionPreference = 'Stop'
$env:GIT_OPTIONAL_LOCKS = '0'
$env:PSModulePath = (Join-Path $PSHOME 'Modules') + [IO.Path]::PathSeparator + $env:PSModulePath
$utf8 = New-Object Text.UTF8Encoding($false)
$OutputEncoding = $utf8
[Console]::OutputEncoding = $utf8
$gitExecutable = (Get-Command git.exe -CommandType Application -ErrorAction Stop | Select-Object -First 1).Source
function Read-Json([string]$Path) {
    $raw = [IO.File]::ReadAllText($Path)
    if ((Get-Command ConvertFrom-Json).Parameters.ContainsKey('DateKind')) { return $raw | ConvertFrom-Json -DateKind String }
    return $raw | ConvertFrom-Json
}
function Write-Json([string]$Path, $Value) {
    $tmp = "$Path.new"
    [IO.File]::WriteAllText($tmp, ($Value | ConvertTo-Json -Depth 100), $utf8)
    # Windows PowerShell coerces a null string to an empty path for this
    # overload. A private backup also preserves the last journal on failure.
    if ([IO.File]::Exists($Path)) { [IO.File]::Replace($tmp, $Path, "$Path.previous") } else { [IO.File]::Move($tmp, $Path) }
}
function Git([string[]]$Arguments, [int[]]$Allowed = @(0)) {
    $text = @(& $script:gitExecutable -c core.safecrlf=false -c core.quotepath=false -c core.longpaths=true -C $script:root @Arguments 2>&1)
    $code = $LASTEXITCODE
    if ($Allowed -notcontains $code) { throw "Git $($Arguments[0]) 失败：$($text -join [Environment]::NewLine)" }
    return [pscustomobject]@{ Code=$code; Lines=@($text | ForEach-Object { [string]$_ }) }
}
function Safe-Relative([string]$Path) {
    if (-not $Path -or [IO.Path]::IsPathRooted($Path) -or $Path.Contains('\') -or $Path.Contains(':') -or
        $Path.Contains([char]0) -or $Path.Contains("`n") -or $Path.Contains("`r") -or
        @($Path.Split('/')) -contains '..' -or @($Path.Split('/')) -contains '.' -or $Path.StartsWith('.git/')) {
        throw "不安全的归档路径：$Path"
    }
    return $Path
}
function Safe-File([string]$Base, [string]$Relative) {
    $null = Safe-Relative $Relative
    $current = $Base
    foreach ($part in $Relative.Split('/')) {
        $current = Join-Path $current $part
        if (Test-Path -LiteralPath $current) {
            if ((Get-Item -LiteralPath $current -Force).Attributes -band [IO.FileAttributes]::ReparsePoint) {
                throw "归档路径包含链接：$Relative"
            }
        }
    }
    return $current
}
function File-Hash([string]$Path) {
    if (-not [IO.File]::Exists($Path)) { return '' }
    $stream=[IO.File]::OpenRead($Path)
    $sha=[Security.Cryptography.SHA256]::Create()
    try { return ([BitConverter]::ToString($sha.ComputeHash($stream))).Replace('-','').ToLowerInvariant() }
    finally { $sha.Dispose(); $stream.Dispose() }
}
function Assert-TargetIndex([string[]]$Paths, [string]$Head) {
    foreach ($path in $Paths) {
        if ((Git @('diff','--cached','--quiet',$Head,'--',$path) @(0,1)).Code -ne 0) {
            throw "目标已有暂存内容，请先处理后重试：$path"
        }
    }
}
function Release-OwnPreparedLock {
    if (-not (Test-Path -LiteralPath $indexLock)) { return }
    if (-not $journal -or $journal.phase -ne 'prepared') { throw '索引锁不属于可恢复的准备事务，不能自动解除。' }
    if ((Git @('rev-parse','HEAD')).Lines[0] -ne $journal.parent -or (Git @('symbolic-ref','--quiet','HEAD')).Lines[0] -ne $journal.branch -or (File-Hash $index) -ne $journal.oldIndexHash -or (File-Hash $indexLock) -ne $journal.newIndexHash) { throw '索引锁归属无法确认，未修改任何 Git 状态。' }
    if ((Get-Item -LiteralPath $indexLock -Force).Attributes -band [IO.FileAttributes]::ReparsePoint) { throw '索引锁不能是链接。' }
    $probe=[IO.File]::Open($indexLock,[IO.FileMode]::Open,[IO.FileAccess]::ReadWrite,[IO.FileShare]::None)
    $probe.Dispose()
    Remove-Item -LiteralPath $indexLock
}
function Assert-CurrentEvidence {
    if (-not $plan.PSObject.Properties['immutablePaths']) { throw '保留计划缺少资料一致性检查，请继续修改为新的试验后保留。' }
    foreach ($relative in @($plan.immutablePaths)) {
        $expected=@($plan.files | Where-Object { $_.path -eq $relative })
        if ($expected.Count -ne 1 -or (File-Hash (Safe-File $root ([string]$relative))) -ne ([string]$expected[0].sha256).Replace('sha256:','')) {
            Release-OwnPreparedLock
            throw "保留所需资料已改变，旧计划仍保留；请继续修改为新的试验后保留：$relative"
        }
    }
}

$root = (Resolve-Path -LiteralPath $RepositoryRoot).Path.TrimEnd('\','/')
$planFull = (Resolve-Path -LiteralPath $PlanPath).Path
$localPrefix = (Join-Path $root '.fr-meta-prompt').TrimEnd('\') + '\'
if (-not $planFull.StartsWith($localPrefix, [StringComparison]::OrdinalIgnoreCase)) { throw '归档计划必须位于仓库本机状态目录。' }
$plan = Read-Json $planFull
$folder = Split-Path -Parent $planFull
$stage = (Resolve-Path -LiteralPath $plan.stageRoot).Path
if (-not $stage.StartsWith($localPrefix,[StringComparison]::OrdinalIgnoreCase)) { throw '归档暂存目录不在本机状态范围。' }
$gitRoot = (Git @('rev-parse','--show-toplevel')).Lines[0]
if (-not ([IO.Path]::GetFullPath($gitRoot).TrimEnd('\','/')).Equals($root,[StringComparison]::OrdinalIgnoreCase)) { throw '选择的目录不是 Git 根目录。' }
$branch = (Git @('symbolic-ref','--quiet','HEAD')).Lines[0]
$gitDir = (Git @('rev-parse','--absolute-git-dir')).Lines[0]
$index = Join-Path $gitDir 'index'
$indexLock = "$index.lock"
$savedEnv = $env:GIT_INDEX_FILE
if ($savedEnv) { throw '检测到外部 GIT_INDEX_FILE，请结束外部暂存操作后重试。' }
$paths = @($plan.files | ForEach-Object { Safe-Relative ([string]$_.path) })
if ($paths.Count -eq 0 -or @($paths | Sort-Object -Unique).Count -ne $paths.Count) { throw '归档文件计划为空或重复。' }
$journalPath = Join-Path $folder 'git-journal.json'
$journal = if (Test-Path -LiteralPath $journalPath) { Read-Json $journalPath } else { $null }
$ownedLock = $false
try {
    if ($journal -and $journal.branch -and $journal.branch -ne $branch) { throw '恢复记录属于另一 Git 分支，请切回原分支后重试。' }
    if ($journal -and $journal.archiveId -ne $plan.archiveId) { throw '恢复日志不属于当前归档。' }
    if ($journal -and $journal.ownerPid -and [int]$journal.ownerPid -ne $PID -and $journal.phase -ne 'complete') {
        $owner=Get-Process -Id ([int]$journal.ownerPid) -ErrorAction SilentlyContinue
        if ($owner -and $owner.StartTime.ToUniversalTime().Ticks -eq [long]$journal.ownerStartTicks) { throw '原历史保存进程仍在运行，请稍后重试。' }
    }
    $alreadyCommitted=$journal -and $journal.commit -and (Git @('merge-base','--is-ancestor',[string]$journal.commit,'HEAD') @(0,1)).Code -eq 0
    if (-not $alreadyCommitted) {
        if ($ReleasePreparedLock) {
            Release-OwnPreparedLock
            @{released=$true;commit=$null} | ConvertTo-Json -Compress
            exit 0
        }
        Assert-CurrentEvidence
    }
    # A crash before update-ref can leave our fully written index.lock. Only
    # resume a lock whose complete bytes, parent, branch and original index
    # match this journal; an arbitrary stale lock is never removed.
    if ($journal -and $journal.phase -eq 'prepared' -and (Test-Path -LiteralPath $indexLock) -and (Git @('rev-parse','HEAD')).Lines[0] -eq $journal.parent) {
        if ((Git @('rev-parse','HEAD')).Lines[0] -ne $journal.parent -or (File-Hash $index) -ne $journal.oldIndexHash -or (File-Hash $indexLock) -ne $journal.newIndexHash) { throw '发现不属于本次恢复状态的索引锁，请先核对其他 Git 操作。' }
        if ((Get-Item -LiteralPath $indexLock -Force).Attributes -band [IO.FileAttributes]::ReparsePoint) { throw '索引锁不能是链接。' }
        $probe=[IO.File]::Open($indexLock,[IO.FileMode]::Open,[IO.FileAccess]::ReadWrite,[IO.FileShare]::None)
        $probe.Dispose()
        if ((Git @('symbolic-ref','--quiet','HEAD')).Lines[0] -ne $branch) { throw '恢复前 Git 分支发生变化。' }
        $null=Git @('update-ref',$branch,[string]$journal.commit,[string]$journal.parent)
        $journal.phase='committed'
        Write-Json $journalPath $journal
    }
    # Recover a successful ref update even if the app or this script died before
    # reconciling the main index or writing the Experiment's completion state.
    if ($journal -and $journal.commit) {
        $onBranch = (Git @('merge-base','--is-ancestor',[string]$journal.commit,'HEAD') @(0,1)).Code -eq 0
        if ($onBranch) {
            $actualTree = (Git @('rev-parse',"$($journal.commit)^{tree}")).Lines[0]
            if ($actualTree -ne $journal.tree) { throw '恢复提交的树与归档日志不一致。' }
            $mainHash = File-Hash $index
            if ($mainHash -eq $journal.oldIndexHash -and $mainHash -ne $journal.newIndexHash) {
                if ((Git @('rev-parse','HEAD')).Lines[0] -ne $journal.commit) { throw '提交已保存，但主索引恢复前出现后续提交；请检查 Git 索引。' }
                if ((Test-Path -LiteralPath $indexLock) -and (File-Hash $indexLock) -ne $journal.newIndexHash) { throw '其他 Git 操作占用索引，历史已保存，请稍后重试。' }
                if (-not (Test-Path -LiteralPath $indexLock)) { [IO.File]::Copy([string]$journal.nextIndex,$indexLock,$false) }
                $ownedLock = $true
                [IO.File]::Replace($indexLock,$index,(Join-Path $folder 'index-before-replace'))
                $ownedLock = $false
            } elseif ($mainHash -ne $journal.newIndexHash -and $journal.phase -ne 'complete') {
                throw '提交已保存，但主索引已有后续修改，不能自动覆盖；请检查 Git 索引后重试。'
            }
            $journal.phase = 'complete'
            Write-Json $journalPath $journal
            @{commit=$journal.commit;tree=$journal.tree;recovered=$true} | ConvertTo-Json -Compress
            return
        }
    }
    if ($ReleasePreparedLock) { throw '无法证明旧事务的完成状态，未改动 Git。' }
    $head = (Git @('rev-parse','HEAD')).Lines[0]
    if ($head -ne $plan.expectedHead) { throw 'conflict：Git HEAD 在准备后改变，请重试以重新核对。' }
    if ((Git @('diff','--name-only','--diff-filter=U')).Lines.Count) { throw 'Git 存在未解决冲突。' }
    Assert-TargetIndex $paths $head
    $oldIndexHash = File-Hash $index
    $commitIndex = Join-Path $folder ('commit-index-' + [guid]::NewGuid().ToString('N'))
    $nextIndex = Join-Path $folder ('next-index-' + [guid]::NewGuid().ToString('N'))
    [IO.File]::Copy($index,$nextIndex,$false)
    $env:GIT_INDEX_FILE = $commitIndex
    $null = Git @('read-tree',$head)
    $entries = @()
    foreach ($file in $plan.files) {
        $relative = [string]$file.path
        $source = Safe-File $stage $relative
        if ((File-Hash $source) -ne ([string]$file.sha256).Replace('sha256:','')) { throw "归档源文件发生变化：$relative" }
        $oid = (Git @("--work-tree=$stage",'hash-object','-w',"--path=$relative",'--',$source)).Lines[-1]
        if ($relative -match '\.(png|jpe?g|webp|avif|heic|tiff?|bmp|psd)$') {
            if ((Git @("--work-tree=$stage",'check-attr','filter','--',$relative)).Lines[-1] -notmatch ': filter: lfs$') { throw "图片没有配置 Git LFS：$relative" }
            $pointer = (Git @('cat-file','blob',$oid)).Lines -join "`n"
            if ($pointer -notmatch 'oid sha256:([0-9a-f]{64})' -or $Matches[1] -ne ([string]$file.sha256).Replace('sha256:','')) { throw "图片 LFS 指针与原图不符：$relative" }
            $lfsHash = $Matches[1]
            $lfsPath = Join-Path $gitDir ('lfs/objects/' + $lfsHash.Substring(0,2) + '/' + $lfsHash.Substring(2,2) + '/' + $lfsHash)
            if ((File-Hash $lfsPath) -ne $lfsHash) { throw "图片 LFS 对象缺失或损坏：$relative" }
        }
        $entry = "100644,$oid,$relative"
        $null = Git @('update-index','--add','--cacheinfo',$entry)
        $entries += $entry
    }
    $tree = (Git @('write-tree')).Lines[0]
    if (@((Git @('ls-tree','-r',$tree)).Lines | Where-Object { $_ -match '^120000 ' }).Count) { throw '候选树包含文件链接，不能安全导出校验。' }
    $validation = Join-Path $folder ('verify-' + [guid]::NewGuid().ToString('N'))
    $null = [IO.Directory]::CreateDirectory($validation)
    $tarPath = Join-Path $folder ('verify-' + [guid]::NewGuid().ToString('N') + '.tar')
    # Keep the export archive small. The read-only verification directory uses
    # links to local LFS objects rather than another copy of all past images.
    $savedSmudge=$env:GIT_LFS_SKIP_SMUDGE
    try { $env:GIT_LFS_SKIP_SMUDGE='1'; $null = Git @('archive','--format=tar',"--output=$tarPath",$tree) }
    finally { $env:GIT_LFS_SKIP_SMUDGE=$savedSmudge }
    $tarOutput = @(& tar -xf $tarPath -C $validation 2>&1)
    if ($LASTEXITCODE -ne 0) { throw "候选提交导出失败：$($tarOutput -join ' ')" }
    # Materialize actual LFS bytes before checking references and content hashes.
    foreach ($image in Get-ChildItem -LiteralPath $validation -Recurse -File | Where-Object { $_.Extension -match '^\.(png|jpe?g|webp|avif|heic|tiff?|bmp|psd)$' }) {
        $relative=$image.FullName.Substring($validation.Length+1).Replace('\','/')
        $treeObject="${tree}:$relative"
        if ([long](Git @('cat-file','-s',$treeObject)).Lines[0] -gt 1024) { throw "提交树图片不是 LFS 指针：$relative" }
        $pointer=(Git @('cat-file','blob',$treeObject)).Lines -join "`n"
        if ($pointer -notmatch 'oid sha256:([0-9a-f]{64})') { throw "提交树图片不是 LFS 指针：$($image.FullName)" }
        $oid = $Matches[1]
        $objectPath = Join-Path $gitDir ('lfs/objects/' + $oid.Substring(0,2) + '/' + $oid.Substring(2,2) + '/' + $oid)
        if ((File-Hash $objectPath) -ne $oid) { throw "提交树所需历史 LFS 对象缺失：$oid" }
        # git archive may already apply the local LFS smudge filter.
        if ((File-Hash $image.FullName) -eq $oid) { continue }
        if ($image.Length -gt 1024 -or [IO.File]::ReadAllText($image.FullName) -notmatch [regex]::Escape("oid sha256:$oid")) { throw "导出图片与 LFS 对象不一致：$relative" }
        # The validation export is private and read-only. Hard links avoid
        # duplicating all historical images for every retain operation.
        $imagePath = $image.FullName
        Remove-Item -LiteralPath $imagePath
        try { $null = New-Item -ItemType HardLink -Path $imagePath -Target $objectPath -ErrorAction Stop }
        catch { [IO.File]::Copy($objectPath,$imagePath,$true) }
    }
    foreach ($file in $plan.files) {
        $exported = Safe-File $validation ([string]$file.path)
        # Git text normalization is intentional; JSON and binary integrity are
        # checked semantically / by the repository validator after hydration.
        if ([string]$file.path -match '\.json$') { $null = Read-Json $exported }
    }
    $validator = Join-Path $root 'scripts/Test-PromptRepository.ps1'
    if (-not (Test-Path -LiteralPath $validator)) { throw '缺少项目校验脚本。' }
    $validationOutput = @(& powershell.exe -NoProfile -ExecutionPolicy Bypass -File $validator -RepositoryRoot $validation 2>&1)
    if ($LASTEXITCODE -ne 0) { throw "候选提交未通过仓库校验：$($validationOutput -join [Environment]::NewLine)" }
    if ($plan.resourceBound -eq $true) {
        $freshness = Join-Path $root 'scripts/Test-MetaPromptResourceFreshness.ps1'
        if (-not (Test-Path -LiteralPath $freshness) -or -not (Test-Path -LiteralPath $plan.executable)) { throw '缺少当前资源校验器，未提交过期候选。' }
        $freshnessOutput = @(& powershell.exe -NoProfile -ExecutionPolicy Bypass -File $freshness -RepositoryRoot $validation -PromptId $plan.promptId -Version $plan.version -YuancipuExecutable $plan.executable 2>&1)
        if ($LASTEXITCODE -ne 0) { throw "候选提交资源已过期或不可复现：$($freshnessOutput -join [Environment]::NewLine)" }
    }
    $env:GIT_INDEX_FILE = $nextIndex
    foreach ($entry in $entries) { $null = Git @('update-index','--add','--cacheinfo',$entry) }
    $nextIndexHash = File-Hash $nextIndex
    $env:GIT_INDEX_FILE = $null
    Assert-TargetIndex $paths $head
    if ((File-Hash $index) -ne $oldIndexHash -or (Git @('rev-parse','HEAD')).Lines[0] -ne $head -or (Git @('symbolic-ref','--quiet','HEAD')).Lines[0] -ne $branch) { throw 'conflict：校验期间 Git 状态发生变化，请重试。' }
    Assert-CurrentEvidence
    $messagePath = Join-Path $folder 'commit-message.txt'
    [IO.File]::WriteAllText($messagePath,"Retain experiment $($plan.archiveId)`n`nYuancipu-Archive: $($plan.archiveId)`n",$utf8)
    $commit = (Git @('commit-tree',$tree,'-p',$head,'-F',$messagePath)).Lines[0]
    $journal = [ordered]@{schemaVersion=1;archiveId=$plan.archiveId;phase='prepared';commit=$commit;tree=$tree;parent=$head;branch=$branch;ownerPid=$PID;ownerStartTicks=(Get-Process -Id $PID).StartTime.ToUniversalTime().Ticks;oldIndexHash=$oldIndexHash;newIndexHash=$nextIndexHash;nextIndex=$nextIndex}
    Write-Json $journalPath $journal
    $stream = [IO.File]::Open($indexLock,[IO.FileMode]::CreateNew,[IO.FileAccess]::Write,[IO.FileShare]::None)
    $ownedLock = $true
    try { $bytes = [IO.File]::ReadAllBytes($nextIndex); $stream.Write($bytes,0,$bytes.Length); $stream.Flush($true) } finally { $stream.Dispose() }
    if ((File-Hash $index) -ne $oldIndexHash -or (Git @('symbolic-ref','--quiet','HEAD')).Lines[0] -ne $branch) { throw 'conflict：取得索引锁前主索引或分支发生变化。' }
    Assert-CurrentEvidence
    $null = Git @('update-ref',$branch,$commit,$head)
    $journal.phase = 'committed'
    Write-Json $journalPath $journal
    [IO.File]::Replace($indexLock,$index,(Join-Path $folder 'index-before-replace'))
    $ownedLock = $false
    $journal.phase = 'complete'
    Write-Json $journalPath $journal
    @{commit=$commit;tree=$tree;recovered=$false} | ConvertTo-Json -Compress
} finally {
    $env:GIT_INDEX_FILE = $savedEnv
    # A lock containing the prepared index is intentionally retained if HEAD
    # advanced: the recovery branch verifies it before finishing the replace.
    if ($ownedLock -and $journal -and (Git @('rev-parse','HEAD')).Lines[0] -eq $journal.parent) {
        if ((File-Hash $indexLock) -eq $journal.newIndexHash) { Remove-Item -LiteralPath $indexLock }
    }
}
