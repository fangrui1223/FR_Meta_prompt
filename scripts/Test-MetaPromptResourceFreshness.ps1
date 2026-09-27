[CmdletBinding()]
param(
    [Parameter(Mandatory = $true)][ValidatePattern('^MP-[A-Z0-9]+(?:-[A-Z0-9]+)+-\d{3}$')][string]$PromptId,
    [Parameter(Mandatory = $true)][ValidatePattern('^\d+\.\d+\.\d+(?:-[0-9A-Za-z.-]+)?$')][string]$Version,
    [string]$YuancipuExecutable,
    [string]$RepositoryRoot = (Split-Path -Parent $PSScriptRoot)
)
$ErrorActionPreference = 'Stop'
. (Join-Path $PSScriptRoot 'ResourceIteration.Common.ps1')
# This is an explicit completion gate for one newly created version, never a historical-library audit.
$result = Invoke-MetaPromptResourceCompiler -RepositoryRoot $RepositoryRoot -Operation verify -PromptId $PromptId -Version $Version -YuancipuExecutable $YuancipuExecutable
if ($result.valid -ne $true) {
    throw ('Resource freshness verification failed: ' + (@($result.errors) -join '; '))
}
Write-Output "RESOURCE FRESHNESS PASSED: $PromptId@$Version"
Write-Output ($result | ConvertTo-Json -Depth 30)
