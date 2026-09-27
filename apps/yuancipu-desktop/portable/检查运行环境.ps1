[CmdletBinding()]
param(
    [switch]$Launch
)

$ErrorActionPreference = 'Stop'
$executable = Join-Path $PSScriptRoot '元词谱.exe'

function Find-WebView2Version {
    $roots = @(
        (Join-Path ${env:ProgramFiles(x86)} 'Microsoft\EdgeWebView\Application'),
        (Join-Path $env:ProgramFiles 'Microsoft\EdgeWebView\Application'),
        (Join-Path $env:LOCALAPPDATA 'Microsoft\EdgeWebView\Application')
    ) | Where-Object { $_ -and (Test-Path -LiteralPath $_ -PathType Container) }

    foreach ($root in $roots) {
        $candidate = Get-ChildItem -LiteralPath $root -Directory -ErrorAction SilentlyContinue |
            Sort-Object { try { [version]$_.Name } catch { [version]'0.0' } } -Descending |
            Where-Object { Test-Path -LiteralPath (Join-Path $_.FullName 'msedgewebview2.exe') -PathType Leaf } |
            Select-Object -First 1
        if ($candidate) {
            return $candidate.Name
        }
    }
    return $null
}

Write-Host '元词谱便携环境检查' -ForegroundColor Cyan
Write-Host '本检查只读取版本，不安装、下载或修改系统。'
Write-Host ''

$hardFailure = $false
$webViewVersion = Find-WebView2Version
if ($webViewVersion) {
    Write-Host "[通过] Microsoft Edge WebView2 $webViewVersion" -ForegroundColor Green
} else {
    Write-Host '[阻断] 未检测到 Microsoft Edge WebView2 Evergreen Runtime。' -ForegroundColor Red
    Write-Host '       请安装 WebView2 Evergreen Runtime 后重新运行；便携包没有内置固定运行时。'
    $hardFailure = $true
}

Write-Host "[通过] PowerShell $($PSVersionTable.PSVersion)" -ForegroundColor Green

$git = Get-Command git.exe -ErrorAction SilentlyContinue
if ($git) {
    $gitVersion = (& $git.Source --version 2>&1 | Select-Object -Last 1)
    Write-Host "[通过] $gitVersion" -ForegroundColor Green
    $lfsOutput = & $git.Source lfs version 2>&1
    if ($LASTEXITCODE -eq 0) {
        Write-Host "[通过] $($lfsOutput | Select-Object -Last 1)" -ForegroundColor Green
    } else {
        Write-Host '[警告] Git LFS 不可用；浏览仍可继续，但图片同步与 LFS 校验不可用。' -ForegroundColor Yellow
    }
} else {
    Write-Host '[警告] 未找到 Git for Windows；浏览仍可继续，但推荐、发布和本地历史不可用。' -ForegroundColor Yellow
    Write-Host '[警告] Git LFS 也无法检测。' -ForegroundColor Yellow
}

if (-not (Test-Path -LiteralPath $executable -PathType Leaf)) {
    Write-Host "[阻断] 便携目录缺少元词谱.exe：$executable" -ForegroundColor Red
    $hardFailure = $true
}

if ($hardFailure) {
    exit 2
}

if ($Launch) {
    Write-Host ''
    Write-Host '环境可启动，正在打开元词谱……' -ForegroundColor Cyan
    Start-Process -FilePath $executable -WorkingDirectory $PSScriptRoot
}

exit 0
