[CmdletBinding()]
param(
    [string]$RepositoryRoot='',
    [Parameter(Mandatory=$true)][string]$PromptId,
    [Parameter(Mandatory=$true)][string]$Version
)
[Console]::OutputEncoding=New-Object System.Text.UTF8Encoding($false)
$ErrorActionPreference='Stop'
if([string]::IsNullOrWhiteSpace($RepositoryRoot)){$RepositoryRoot=Split-Path -Parent (Split-Path -Parent $PSScriptRoot)}
. (Join-Path $PSScriptRoot 'BatchPlanner.Core.ps1')
$package=Get-BPPackage $RepositoryRoot $PromptId $Version
$cards=@(foreach($entry in $package.Fits.cards){
    $fit=Get-BPFit $package $entry.fit_reference
    @{fitReference=$entry.fit_reference;title=$fit.title.'zh-CN';kind=$fit.kind;notes=$fit.notes.'zh-CN'}
})
@{cards=$cards;variationCodes=@($package.Rotation.codes);defaultVariationCode=$package.Assembly.default_variation_code;awaitingReference=($package.Fits.first_reference_based_fit_status -eq 'awaiting_user_reference')} | ConvertTo-Json -Depth 6 -Compress
