[CmdletBinding(SupportsShouldProcess)]
param(
    [ValidatePattern('^[a-z0-9-]+$')]
    [string]$Revision
)

$ErrorActionPreference = 'Stop'
$repositoryRoot = Split-Path -Parent $PSScriptRoot
$appRoot = Join-Path $repositoryRoot 'apps\yuancipu-desktop'
$configPath = Join-Path $appRoot 'src-tauri\tauri.conf.json'
$sourceExecutable = Join-Path $appRoot 'src-tauri\target\release\yuancipu-desktop.exe'
$templateRoot = Join-Path $appRoot 'portable'
$outputRoot = Join-Path $appRoot 'output\portable'
$utf8Bom = New-Object System.Text.UTF8Encoding($true)

if (-not (Test-Path -LiteralPath $configPath -PathType Leaf)) {
    throw "Tauri 配置不存在：$configPath"
}
if (-not (Test-Path -LiteralPath $sourceExecutable -PathType Leaf)) {
    throw "release EXE 不存在。请先运行 npm run tauri -- build --no-bundle：$sourceExecutable"
}

$config = Get-Content -LiteralPath $configPath -Raw -Encoding UTF8 | ConvertFrom-Json
$version = [string]$config.version
if ($version -notmatch '^\d+\.\d+\.\d+$') {
    throw "Tauri 版本号不是三段语义化版本：$version"
}

$packageName = "元词谱-$version-Windows-x64"
if ($Revision) {
    $packageName = "$packageName-$Revision"
}
$packageDirectory = Join-Path $outputRoot $packageName
$zipPath = Join-Path $outputRoot "$packageName.zip"
$zipHashPath = "$zipPath.sha256.txt"

foreach ($path in @($packageDirectory, $zipPath, $zipHashPath)) {
    if (Test-Path -LiteralPath $path) {
        throw "为避免覆盖既有验收产物，目标已存在：$path"
    }
}

$requiredTemplates = @('启动元词谱.cmd', '检查运行环境.ps1', '使用说明.txt')
foreach ($name in $requiredTemplates) {
    $path = Join-Path $templateRoot $name
    if (-not (Test-Path -LiteralPath $path -PathType Leaf)) {
        throw "便携模板缺失：$path"
    }
}

if (-not $PSCmdlet.ShouldProcess($packageDirectory, "创建元词谱 $version Windows 便携包")) {
    return
}

& (Join-Path $PSScriptRoot 'Test-YuancipuEmbeddedFrontend.ps1') -Executable $sourceExecutable -ExpectedVersion $version | Out-Null

New-Item -ItemType Directory -Path $packageDirectory -Force | Out-Null
Copy-Item -LiteralPath $sourceExecutable -Destination (Join-Path $packageDirectory '元词谱.exe')
foreach ($name in $requiredTemplates) {
    $sourcePath = Join-Path $templateRoot $name
    $destinationPath = Join-Path $packageDirectory $name
    if ([IO.Path]::GetExtension($name) -in @('.ps1', '.txt')) {
        $content = Get-Content -LiteralPath $sourcePath -Raw -Encoding UTF8
        [IO.File]::WriteAllText($destinationPath, $content, $utf8Bom)
    } else {
        Copy-Item -LiteralPath $sourcePath -Destination $destinationPath
    }
}

$executablePath = Join-Path $packageDirectory '元词谱.exe'
$executable = Get-Item -LiteralPath $executablePath
$executableHash = (Get-FileHash -LiteralPath $executablePath -Algorithm SHA256).Hash
$metadata = [ordered]@{
    product = '元词谱'
    version = $version
    platform = 'windows-x64'
    package_type = 'portable'
    installer_required = $false
    bundled_webview2 = $false
    frontend_mode = 'embedded'
    frontend_assets_verified = $true
    executable = '元词谱.exe'
    executable_bytes = $executable.Length
    executable_sha256 = $executableHash
    generated_at = (Get-Date).ToString('o')
}
$metadataJson = $metadata | ConvertTo-Json -Depth 4
[IO.File]::WriteAllText(
    (Join-Path $packageDirectory '构建信息.json'),
    $metadataJson + [Environment]::NewLine,
    $utf8Bom
)

$hashLines = Get-ChildItem -LiteralPath $packageDirectory -File |
    Sort-Object Name |
    ForEach-Object {
        $hash = (Get-FileHash -LiteralPath $_.FullName -Algorithm SHA256).Hash
        "$hash *$($_.Name)"
    }
[IO.File]::WriteAllText(
    (Join-Path $packageDirectory 'SHA256SUMS.txt'),
    ($hashLines -join [Environment]::NewLine) + [Environment]::NewLine,
    $utf8Bom
)

Compress-Archive -Path (Join-Path $packageDirectory '*') -DestinationPath $zipPath -CompressionLevel Optimal
$zipHash = (Get-FileHash -LiteralPath $zipPath -Algorithm SHA256).Hash
[IO.File]::WriteAllText(
    $zipHashPath,
    "$zipHash *$(Split-Path -Leaf $zipPath)$([Environment]::NewLine)",
    $utf8Bom
)

[pscustomobject]@{
    package_directory = $packageDirectory
    zip_path = $zipPath
    zip_bytes = (Get-Item -LiteralPath $zipPath).Length
    zip_sha256 = $zipHash
    executable_bytes = $executable.Length
    executable_sha256 = $executableHash
}
