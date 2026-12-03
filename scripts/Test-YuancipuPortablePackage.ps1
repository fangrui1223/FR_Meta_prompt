[CmdletBinding()]
param(
    [string]$PackageDirectory,
    [string]$ZipPath,
    [ValidateRange(3, 45)]
    [int]$IdleSeconds = 12
)

$ErrorActionPreference = 'Stop'
$repositoryRoot = Split-Path -Parent $PSScriptRoot
$portableRoot = Join-Path $repositoryRoot 'apps\yuancipu-desktop\output\portable'
if (-not $PackageDirectory) {
    $PackageDirectory = Join-Path $portableRoot '元词谱-0.1.0-Windows-x64'
}
if (-not $ZipPath) {
    $ZipPath = "$PackageDirectory.zip"
}

$checks = New-Object System.Collections.Generic.List[object]
function Add-Check([string]$Name, [object]$Value) {
    $checks.Add([pscustomobject]@{ name = $Name; value = $Value }) | Out-Null
}
function Require([bool]$Condition, [string]$Message) {
    if (-not $Condition) { throw $Message }
}
function Get-ProcessTree([int]$RootProcessId) {
    $all = @(Get-CimInstance Win32_Process)
    $ids = New-Object System.Collections.Generic.List[int]
    $ids.Add($RootProcessId)
    for ($index = 0; $index -lt $ids.Count; $index++) {
        $parent = $ids[$index]
        foreach ($row in $all | Where-Object { [int]$_.ParentProcessId -eq $parent }) {
            if (-not $ids.Contains([int]$row.ProcessId)) {
                $ids.Add([int]$row.ProcessId)
            }
        }
    }
    return @($all | Where-Object { $ids.Contains([int]$_.ProcessId) })
}
function Get-ProcessTreeWorkingSet([object[]]$Rows) {
    [long]$total = 0
    foreach ($row in $Rows) {
        try {
            $total += (Get-Process -Id ([int]$row.ProcessId) -ErrorAction Stop).WorkingSet64
        } catch {
            # A WebView helper can finish between the WMI snapshot and the process query.
        }
    }
    return $total
}
function Stop-ExactTestProcess([System.Diagnostics.Process]$Process, [string]$ExpectedExecutable) {
    if (-not $Process -or $Process.HasExited) { return }
    $Process.Refresh()
    Require ([IO.Path]::GetFullPath($Process.Path) -eq [IO.Path]::GetFullPath($ExpectedExecutable)) "拒绝停止非测试进程：$($Process.Path)"
    Stop-Process -Id $Process.Id -Force
    $Process.WaitForExit(5000) | Out-Null
}
function Measure-PortableLaunch([string]$Executable, [string]$WorkingDirectory, [int]$SettleSeconds) {
    $watch = [Diagnostics.Stopwatch]::StartNew()
    $startupReceipt = Join-Path $WorkingDirectory ('startup-' + [Guid]::NewGuid().ToString('N') + '.json')
    $process = Start-Process -FilePath $Executable -ArgumentList @('--portable-startup-check', ('"' + $startupReceipt + '"')) -WorkingDirectory $WorkingDirectory -WindowStyle Hidden -PassThru
    try {
        $ready = $false
        $tree = @()
        while ($watch.Elapsed.TotalSeconds -lt 15) {
            if ($process.HasExited) {
                throw "便携 EXE 在窗口就绪前退出，退出码 $($process.ExitCode)"
            }
            $process.Refresh()
            $tree = @(Get-ProcessTree $process.Id)
            # Evergreen WebView2 may broker renderer processes outside the Tauri root process tree.
            # Readiness requires both a main window and the real frontend IPC receipt.
            if ($process.MainWindowHandle -ne 0 -and (Test-Path -LiteralPath $startupReceipt -PathType Leaf)) {
                $ready = $true
                break
            }
            [Threading.Thread]::Sleep(100)
        }
        Require $ready '15 秒内未检测到真实页面启动回执；仅出现窗口不能算启动成功。'
        $startup = Get-Content -LiteralPath $startupReceipt -Raw -Encoding UTF8 | ConvertFrom-Json
        Require ($startup.frontend_ready -eq $true -and $startup.production_protocol -eq $true -and $startup.process_id -eq $process.Id) '启动回执未证明本次前端和IPC正常。'
        $loadedUri = [uri]$startup.page_url
        Require ($loadedUri.Host -eq 'tauri.localhost' -and $loadedUri.IsDefaultPort) "便携程序访问了非内嵌生产页面：$($startup.page_url)"
        $readyMilliseconds = [math]::Round($watch.Elapsed.TotalMilliseconds, 1)
        [Threading.Thread]::Sleep(2000)
        $treeBefore = @(Get-ProcessTree $process.Id)
        $rssBefore = Get-ProcessTreeWorkingSet $treeBefore
        [Threading.Thread]::Sleep($SettleSeconds * 1000)
        Require (-not $process.HasExited) '便携 EXE 在空闲观察期间退出。'
        $treeAfter = @(Get-ProcessTree $process.Id)
        $rssAfter = Get-ProcessTreeWorkingSet $treeAfter
        $unexpected = @($treeAfter | Where-Object { $_.Name -match '^(node|npm|cargo|rustc)(\.exe)?$' })
        Require ($unexpected.Count -eq 0) "便携运行不应启动 Node/npm/Cargo/rustc：$($unexpected.Name -join '、')"
        return [pscustomobject]@{
            ready_ms = $readyMilliseconds
            frontend_url = $startup.page_url
            frontend_ready = $startup.frontend_ready
            main_window_title = $process.MainWindowTitle
            process_count = $treeAfter.Count
            webview_process_count = @($treeAfter | Where-Object { $_.Name -ieq 'msedgewebview2.exe' }).Count
            rss_before_bytes = $rssBefore
            rss_after_bytes = $rssAfter
            rss_delta_bytes = $rssAfter - $rssBefore
        }
    } finally {
        Stop-ExactTestProcess $process $Executable
    }
}

Require (Test-Path -LiteralPath $PackageDirectory -PathType Container) "便携目录不存在：$PackageDirectory"
Require (Test-Path -LiteralPath $ZipPath -PathType Leaf) "便携 ZIP 不存在：$ZipPath"
$expectedFiles = @('元词谱.exe', '启动元词谱.cmd', '检查运行环境.ps1', '使用说明.txt', '构建信息.json', 'SHA256SUMS.txt')
foreach ($name in $expectedFiles) {
    Require (Test-Path -LiteralPath (Join-Path $PackageDirectory $name) -PathType Leaf) "便携目录缺少：$name"
}
Add-Check 'package_files' $expectedFiles.Count

$sumPath = Join-Path $PackageDirectory 'SHA256SUMS.txt'
$sumLines = Get-Content -LiteralPath $sumPath -Encoding UTF8
foreach ($line in $sumLines) {
    Require ($line -match '^([A-F0-9]{64}) \*(.+)$') "SHA256SUMS 格式错误：$line"
    $expected = $matches[1]
    $name = $matches[2]
    $actual = (Get-FileHash -LiteralPath (Join-Path $PackageDirectory $name) -Algorithm SHA256).Hash
    Require ($actual -eq $expected) "便携文件哈希不一致：$name"
}
Add-Check 'internal_hashes' $sumLines.Count

$zipHashPath = "$ZipPath.sha256.txt"
Require (Test-Path -LiteralPath $zipHashPath -PathType Leaf) "缺少 ZIP 哈希文件：$zipHashPath"
$zipHashLine = (Get-Content -LiteralPath $zipHashPath -Encoding UTF8 | Select-Object -First 1)
Require ($zipHashLine -match '^([A-F0-9]{64}) \*') 'ZIP 哈希文件格式错误。'
$zipHash = (Get-FileHash -LiteralPath $ZipPath -Algorithm SHA256).Hash
Require ($zipHash -eq $matches[1]) 'ZIP SHA-256 不一致。'
Add-Check 'zip_sha256' $zipHash

$tempBase = [IO.Path]::GetFullPath([IO.Path]::GetTempPath())
$tempRoot = Join-Path $tempBase ("yuancipu-p8-10-元词谱 便携测试-" + [Guid]::NewGuid().ToString('N'))
$resolvedTempRoot = [IO.Path]::GetFullPath($tempRoot)
Require ($resolvedTempRoot.StartsWith($tempBase, [StringComparison]::OrdinalIgnoreCase)) "临时目录越界：$resolvedTempRoot"
New-Item -ItemType Directory -Path $tempRoot | Out-Null
$testPassed = $false
try {
    Expand-Archive -LiteralPath $ZipPath -DestinationPath $tempRoot
    $extractedExecutable = Join-Path $tempRoot '元词谱.exe'
    Require (Test-Path -LiteralPath $extractedExecutable -PathType Leaf) 'ZIP 解压后缺少元词谱.exe。'
    Add-Check 'unicode_extract_path' $tempRoot
    $packageMetadata = Get-Content -LiteralPath (Join-Path $tempRoot '构建信息.json') -Raw -Encoding UTF8 | ConvertFrom-Json
    $assetReport = & (Join-Path $PSScriptRoot 'Test-YuancipuEmbeddedFrontend.ps1') -Executable $extractedExecutable -ExpectedVersion $packageMetadata.version
    Add-Check 'embedded_frontend_assets' $assetReport.passed

    $checker = Join-Path $tempRoot '检查运行环境.ps1'
    $checkerOutput = & 'C:\WINDOWS\System32\WindowsPowerShell\v1.0\powershell.exe' -NoLogo -NoProfile -ExecutionPolicy Bypass -File $checker 2>&1
    $checkerExitCode = $LASTEXITCODE
    Require ($checkerExitCode -eq 0) "中文环境检查失败：$($checkerOutput -join [Environment]::NewLine)"
    Require (($checkerOutput -join [Environment]::NewLine) -match 'WebView2') '环境检查没有报告 WebView2。'
    Require (($checkerOutput -join [Environment]::NewLine) -match 'PowerShell') '环境检查没有报告 PowerShell。'
    Require (($checkerOutput -join [Environment]::NewLine) -match 'Git') '环境检查没有报告 Git。'
    Add-Check 'windows_powershell_5_1_preflight' 'passed'

    $isolatedAppData = Join-Path $tempRoot '隔离 AppData'
    $isolatedLocalAppData = Join-Path $tempRoot '隔离 LocalAppData'
    New-Item -ItemType Directory -Path $isolatedAppData, $isolatedLocalAppData | Out-Null
    $savedTaskPath = $env:PATH
    $savedTaskAppData = $env:APPDATA
    $savedTaskLocalAppData = $env:LOCALAPPDATA
    try {
        $env:APPDATA = $isolatedAppData
        $env:LOCALAPPDATA = $isolatedLocalAppData
        $pathParts = @((Join-Path $env:SystemRoot 'System32'), $env:SystemRoot)
        $gitCommand = Get-Command git.exe -ErrorAction SilentlyContinue
        if ($gitCommand) { $pathParts += (Split-Path -Parent $gitCommand.Source) }
        $env:PATH = ($pathParts -join ';')
        Require (-not (Get-Command node.exe -ErrorAction SilentlyContinue)) '隔离 PATH 不应包含 Node。'
        Require (-not (Get-Command cargo.exe -ErrorAction SilentlyContinue)) '隔离 PATH 不应包含 Cargo。'

        $cold = Measure-PortableLaunch $extractedExecutable $tempRoot $IdleSeconds
        $warm = Measure-PortableLaunch $extractedExecutable $tempRoot 3
    } finally {
        $env:PATH = $savedTaskPath
        $env:APPDATA = $savedTaskAppData
        $env:LOCALAPPDATA = $savedTaskLocalAppData
    }
    Add-Check 'cold_ready_ms' $cold.ready_ms
    Add-Check 'cold_frontend_url' $cold.frontend_url
    Add-Check 'warm_frontend_url' $warm.frontend_url
    Add-Check 'frontend_ipc_ready' ($cold.frontend_ready -and $warm.frontend_ready)
    Add-Check 'warm_ready_ms' $warm.ready_ms
    Add-Check 'cold_rss_after_bytes' $cold.rss_after_bytes
    Add-Check 'cold_rss_delta_bytes' $cold.rss_delta_bytes
    Add-Check 'webview_process_count' $cold.webview_process_count
    Add-Check 'development_runtime_required' $false
    $testPassed = $true
} finally {
    if ($testPassed -and (Test-Path -LiteralPath $tempRoot)) {
        $verified = [IO.Path]::GetFullPath($tempRoot)
        Require ($verified.StartsWith($tempBase, [StringComparison]::OrdinalIgnoreCase)) "拒绝清理非临时目录：$verified"
        Remove-Item -LiteralPath $tempRoot -Recurse -Force
    }
}

$checks
