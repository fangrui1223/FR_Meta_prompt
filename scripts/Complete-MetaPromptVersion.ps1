[CmdletBinding(SupportsShouldProcess = $true, ConfirmImpact = 'Medium')]
param(
    [Parameter(Mandatory = $true)][ValidatePattern('^MP-[A-Z0-9]+(?:-[A-Z0-9]+)+-\d{3}$')][string]$PromptId,
    [Parameter(Mandatory = $true)][ValidatePattern('^\d+\.\d+\.\d+(?:-[0-9A-Za-z.-]+)?$')][string]$Version,
    [string]$YuancipuExecutable,
    [string]$RepositoryRoot = (Split-Path -Parent $PSScriptRoot)
)
$ErrorActionPreference = 'Stop'
. (Join-Path $PSScriptRoot 'ResourceIteration.Common.ps1')
$preflight = Invoke-MetaPromptResourceCompiler -RepositoryRoot $RepositoryRoot -Operation preflight -PromptId $PromptId -ParentVersion $Version -YuancipuExecutable $YuancipuExecutable
Assert-MetaPromptResourcePreflight -Result $preflight
if ([string]::IsNullOrWhiteSpace([string]$preflight.finalize_fingerprint)) {
    throw 'This version has no current-resource rule workspace to finalize. Create a new resource draft from the confirmed parent first.'
}
if (-not $PSCmdlet.ShouldProcess("$PromptId@$Version", 'Compile edited bilingual rules with the current selected resources and verify final dependency freshness')) {
    Write-Output "WhatIf: would finalize $PromptId@$Version with current resources."
    return
}
$result = Invoke-MetaPromptResourceCompiler -RepositoryRoot $RepositoryRoot -Operation finalize -PromptId $PromptId -Version $Version -ExpectedFingerprint ([string]$preflight.finalize_fingerprint) -YuancipuExecutable $YuancipuExecutable
$verification = Invoke-MetaPromptResourceCompiler -RepositoryRoot $RepositoryRoot -Operation verify -PromptId $PromptId -Version $Version -YuancipuExecutable $YuancipuExecutable
if ($verification.valid -ne $true) {
    throw ('The resource draft was built but changed before final verification; it is not complete: ' + (@($verification.errors) -join '; '))
}
Write-Output "Finalized current-resource draft: $PromptId@$Version#zh-CN and $PromptId@$Version#en-US"
Write-Output ($result | ConvertTo-Json -Depth 30)
Write-Output 'Run repository validation, review iteration_record and the actual bilingual diff, then run Test-MetaPromptResourceFreshness.ps1 immediately before updating active context or committing.'
