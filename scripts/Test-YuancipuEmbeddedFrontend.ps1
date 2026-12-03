[CmdletBinding()]
param(
    [Parameter(Mandatory)][string]$Executable,
    [Parameter(Mandatory)][string]$ExpectedVersion
)
$ErrorActionPreference = 'Stop'
$resolvedExecutable = [IO.Path]::GetFullPath($Executable)
if (-not (Test-Path -LiteralPath $resolvedExecutable -PathType Leaf)) { throw "程序不存在：$resolvedExecutable" }
$receiptPath = Join-Path ([IO.Path]::GetTempPath()) ('yuancipu-embedded-' + [Guid]::NewGuid().ToString('N') + '.json')
$probeProcess = $null
try {
    $probeProcess = Start-Process -FilePath $resolvedExecutable -ArgumentList @('--portable-self-check', ('"' + $receiptPath + '"')) -WorkingDirectory (Split-Path -Parent $resolvedExecutable) -WindowStyle Hidden -PassThru
    if (-not $probeProcess.WaitForExit(15000)) { throw '程序没有完成内嵌资源检查；拒绝打包或验收。可能误用了开发构建。' }
    if (-not (Test-Path -LiteralPath $receiptPath -PathType Leaf)) { throw '程序没有提供内嵌资源检查回执；拒绝打包或验收。' }
    $report = Get-Content -LiteralPath $receiptPath -Raw -Encoding UTF8 | ConvertFrom-Json
    if ($probeProcess.ExitCode -ne 0 -or $report.passed -ne $true -or $report.production_protocol -ne $true -or $report.release_profile -ne $true -or $report.embedded_index -ne $true -or $report.javascript_assets -lt 1 -or $report.stylesheet_assets -lt 1) { throw '程序未内嵌完整生产页面资源，拒绝交付。' }
    if ($report.version -ne $ExpectedVersion) { throw "程序版本与包版本不一致：$($report.version) / $ExpectedVersion" }
    $report
} finally {
    if ($probeProcess -and -not $probeProcess.HasExited) {
        $probeProcess.Refresh()
        if ([IO.Path]::GetFullPath($probeProcess.Path) -ne $resolvedExecutable) { throw '拒绝关闭非本次创建的资源检查进程。' }
        Stop-Process -Id $probeProcess.Id -Force
        $probeProcess.WaitForExit(5000) | Out-Null
    }
    if (Test-Path -LiteralPath $receiptPath -PathType Leaf) { Remove-Item -LiteralPath $receiptPath -Force }
}
