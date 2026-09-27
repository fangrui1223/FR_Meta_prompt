[CmdletBinding()]
param(
    [Parameter(Mandatory)]
    [string]$SourceDirectory,

    [string]$OutputPath,

    [int]$MaximumFiles = 500,

    [long]$MaximumBytes = 104857600
)

$ErrorActionPreference = 'Stop'

function Write-Utf8Text {
    param([string]$Path, [string]$Text)
    $parent = Split-Path -Parent $Path
    if (-not [string]::IsNullOrWhiteSpace($parent)) { New-Item -ItemType Directory -Path $parent -Force | Out-Null }
    [IO.File]::WriteAllText($Path, $Text, [Text.UTF8Encoding]::new($false))
}

function Get-RelativePathCompatible {
    param([string]$BasePath, [string]$ChildPath)
    if ([IO.Path].GetMethod('GetRelativePath', [type[]]@([string], [string]))) {
        return [IO.Path]::GetRelativePath($BasePath, $ChildPath)
    }
    $baseFull = [IO.Path]::GetFullPath($BasePath).TrimEnd([IO.Path]::DirectorySeparatorChar, [IO.Path]::AltDirectorySeparatorChar) + [IO.Path]::DirectorySeparatorChar
    $childFull = [IO.Path]::GetFullPath($ChildPath)
    $baseUri = [Uri]$baseFull
    $childUri = [Uri]$childFull
    return [Uri]::UnescapeDataString($baseUri.MakeRelativeUri($childUri).ToString()).Replace('/', [IO.Path]::DirectorySeparatorChar)
}

function Get-Sha256Hex {
    param([string]$Path)
    $stream = [IO.File]::OpenRead($Path)
    try {
        $sha = [Security.Cryptography.SHA256]::Create()
        try {
            return ([BitConverter]::ToString($sha.ComputeHash($stream))).Replace('-', '').ToLowerInvariant()
        }
        finally { $sha.Dispose() }
    }
    finally { $stream.Dispose() }
}

$root = (Resolve-Path -LiteralPath $SourceDirectory).Path
if (-not (Test-Path -LiteralPath $root -PathType Container)) { throw "Skill source is not a directory: $root" }
$errors = [System.Collections.Generic.List[string]]::new()
$warnings = [System.Collections.Generic.List[string]]::new()
$safetyBlockers = [System.Collections.Generic.List[string]]::new()

$reparseItems = @(Get-ChildItem -LiteralPath $root -Recurse -Force | Where-Object { $_.Attributes -band [IO.FileAttributes]::ReparsePoint })
foreach ($item in $reparseItems) { $safetyBlockers.Add("不允许符号链接、联接或其他重解析点：$($item.FullName)") }

$files = @(Get-ChildItem -LiteralPath $root -Recurse -Force -File | Sort-Object FullName)
if ($files.Count -gt $MaximumFiles) { $safetyBlockers.Add("文件数量 $($files.Count) 超过上限 $MaximumFiles。") }
$totalBytes = [long](($files | Measure-Object -Property Length -Sum).Sum)
if ($totalBytes -gt $MaximumBytes) { $safetyBlockers.Add("文件包大小 $totalBytes 字节超过上限 $MaximumBytes。") }

$secretNamePattern = '(?i)(^|[._-])(\.env|id_rsa|id_ed25519|credentials?|secrets?|api[-_.]?keys?|access[-_.]?tokens?)([._-]|$)'
$scriptExtensions = @('.ps1', '.psm1', '.py', '.js', '.mjs', '.cjs', '.ts', '.sh', '.bat', '.cmd')
$textExtensions = @('.md', '.txt', '.json', '.yaml', '.yml', '.toml', '.xml', '.csv', '.ps1', '.psm1', '.py', '.js', '.mjs', '.cjs', '.ts', '.sh', '.bat', '.cmd')
$inventory = [System.Collections.Generic.List[object]]::new()
foreach ($file in $files) {
    $relative = (Get-RelativePathCompatible -BasePath $root -ChildPath $file.FullName).Replace('\', '/')
    if ([IO.Path]::IsPathRooted($relative) -or $relative -match '(^|/)\.\.(/|$)') { $safetyBlockers.Add("文件路径逃逸来源目录：$relative"); continue }
    if ($file.Name -match $secretNamePattern) { $safetyBlockers.Add("疑似秘密文件不得导入：$relative") }
    $extension = $file.Extension.ToLowerInvariant()
    $classification = if ($scriptExtensions -contains $extension) { 'script' } elseif ($textExtensions -contains $extension) { 'text' } else { 'binary' }
    $inventory.Add([ordered]@{
        path = $relative
        bytes = [long]$file.Length
        sha256 = Get-Sha256Hex -Path $file.FullName
        classification = $classification
    })
}

$skillPath = Join-Path $root 'SKILL.md'
if (-not (Test-Path -LiteralPath $skillPath -PathType Leaf)) {
    $errors.Add('根目录缺少 SKILL.md。')
}
else {
    $lines = @(Get-Content -LiteralPath $skillPath -Encoding UTF8)
    if ($lines.Count -lt 4 -or $lines[0].Trim() -ne '---') {
        $errors.Add('SKILL.md 必须以 YAML front matter 开始。')
    }
    else {
        $end = -1
        for ($i = 1; $i -lt $lines.Count; $i++) { if ($lines[$i].Trim() -eq '---') { $end = $i; break } }
        if ($end -lt 2) {
            $errors.Add('SKILL.md front matter 未闭合。')
        }
        else {
            $frontMatter = @($lines[1..($end - 1)])
            if (@($frontMatter | Where-Object { $_ -match '^name\s*:\s*\S+' }).Count -ne 1) { $errors.Add('SKILL.md front matter 必须有且仅有一个非空 name。') }
            if (@($frontMatter | Where-Object { $_ -match '^description\s*:\s*\S+' }).Count -ne 1) { $errors.Add('SKILL.md front matter 必须有且仅有一个非空 description。') }
        }
    }
}

$reviewPath = Join-Path $root 'references\skill-review.zh-CN.md'
if (-not (Test-Path -LiteralPath $reviewPath -PathType Leaf)) { $warnings.Add('缺少中文审阅文件 references/skill-review.zh-CN.md；可以保留草稿，但禁止发布。') }
$scriptPaths = [System.Collections.Generic.List[string]]::new()
foreach ($inventoryItem in $inventory) {
    if ($inventoryItem.classification -eq 'script') { $scriptPaths.Add([string]$inventoryItem.path) }
}
$scripts = @($scriptPaths)
if ($scripts.Count -gt 0) { $warnings.Add("检测到 $($scripts.Count) 个脚本文件；元词谱只保存和显示，永不执行。") }

$state = if ($safetyBlockers.Count -gt 0 -or $errors.Count -gt 0) { 'failed' } else { 'passed' }
$report = [ordered]@{
    schema_version = 1
    checked_at = [DateTimeOffset]::Now.ToString('o')
    source_directory = $root
    state = $state
    safety_blockers = @($safetyBlockers)
    errors = @($errors)
    warnings = @($warnings)
    summary = [ordered]@{ file_count = $files.Count; total_bytes = $totalBytes; script_count = $scripts.Count }
    scripts_detected_but_not_executed = $scripts
    files = @($inventory)
    execution = [ordered]@{ installed = $false; invoked = $false; scripts_executed = $false }
}
$json = $report | ConvertTo-Json -Depth 30
if (-not [string]::IsNullOrWhiteSpace($OutputPath)) { Write-Utf8Text -Path $OutputPath -Text ($json + [Environment]::NewLine) }
Write-Output $json
