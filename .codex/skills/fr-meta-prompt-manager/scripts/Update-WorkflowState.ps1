[CmdletBinding()]
param(
    [string]$PromptReference,
    [string]$CaseReference,

    [ValidatePattern('^RUN-\d{8}-\d{3}$')]
    [string]$LastRunId,

    [ValidatePattern('^RUN-\d{8}-\d{3}$')]
    [string]$LastEvaluatedRunId,

    [ValidatePattern('^RUN-\d{8}-\d{3}$')]
    [string]$RemovePendingRunId
)

$ErrorActionPreference = 'Stop'
$skillRoot = Split-Path -Parent $PSScriptRoot
$repositoryRoot = [IO.Path]::GetFullPath((Join-Path $skillRoot '..\..\..'))
$registryPath = Join-Path $repositoryRoot 'registry.json'
$configPath = Join-Path $repositoryRoot 'config\fr-meta-prompt-workflow.json'
$config = Get-Content -LiteralPath $configPath -Raw | ConvertFrom-Json
$registry = Get-Content -LiteralPath $registryPath -Raw | ConvertFrom-Json
$statePath = Join-Path $repositoryRoot $config.state_file

function Set-StateProperty {
    param(
        [object]$State,
        [string]$Name,
        [object]$Value
    )

    if ($State.PSObject.Properties.Name -contains $Name) {
        $State.$Name = $Value
    }
    else {
        $State | Add-Member -NotePropertyName $Name -NotePropertyValue $Value
    }
}

$state = if (Test-Path -LiteralPath $statePath -PathType Leaf) {
    Get-Content -LiteralPath $statePath -Raw | ConvertFrom-Json
}
else {
    [PSCustomObject]@{
        schema_version = 1
        active_prompt_reference = $null
        active_case_reference = $null
        active_language = $config.defaults.initial_language
        last_run_id = $null
        last_evaluated_run_id = $null
        pending_run_ids = @()
        pending_git_commit = $false
        updated_at = $null
    }
}

if ($PSBoundParameters.ContainsKey('PromptReference')) {
    if ($PromptReference -notmatch '^(MP-[A-Z0-9]+(?:-[A-Z0-9]+)+-\d{3})@(\d+\.\d+\.\d+(?:-[0-9A-Za-z.-]+)?)#(zh-CN|en-US)$') {
        throw "Invalid Prompt reference: $PromptReference"
    }
    $promptId = $matches[1]
    $version = $matches[2]
    $language = $matches[3]
    $family = @($registry.prompt_families | Where-Object { $_.prompt_id -eq $promptId })
    if ($family.Count -ne 1 -or @($family[0].versions.version) -notcontains $version -or @($family[0].languages) -notcontains $language) {
        throw "Prompt reference is not registered: $PromptReference"
    }
    Set-StateProperty -State $state -Name 'active_prompt_reference' -Value $PromptReference
    Set-StateProperty -State $state -Name 'active_language' -Value $language
}

if ($PSBoundParameters.ContainsKey('CaseReference')) {
    if ($CaseReference -notmatch '^(CASE-[A-Z0-9]+(?:-[A-Z0-9]+)+-\d{3})@(\d+\.\d+\.\d+(?:-[0-9A-Za-z.-]+)?)$') {
        throw "Invalid Case reference: $CaseReference"
    }
    $registeredCases = @($registry.evaluation_cases | ForEach-Object { "$($_.case_id)@$($_.version)" })
    if ($registeredCases -notcontains $CaseReference) {
        throw "Case reference is not registered: $CaseReference"
    }
    Set-StateProperty -State $state -Name 'active_case_reference' -Value $CaseReference
}

if ($PSBoundParameters.ContainsKey('LastRunId')) {
    if (-not (Test-Path -LiteralPath (Join-Path $repositoryRoot "evaluations\runs\$LastRunId\run.json") -PathType Leaf)) {
        throw "Run does not exist: $LastRunId"
    }
    Set-StateProperty -State $state -Name 'last_run_id' -Value $LastRunId
}

if ($PSBoundParameters.ContainsKey('LastEvaluatedRunId')) {
    if (-not (Test-Path -LiteralPath (Join-Path $repositoryRoot "evaluations\runs\$LastEvaluatedRunId\run.json") -PathType Leaf)) {
        throw "Run does not exist: $LastEvaluatedRunId"
    }
    Set-StateProperty -State $state -Name 'last_evaluated_run_id' -Value $LastEvaluatedRunId
}

$pendingRunIds = @($state.pending_run_ids)
if ($PSBoundParameters.ContainsKey('RemovePendingRunId')) {
    $pendingRunIds = @($pendingRunIds | Where-Object { $_ -ne $RemovePendingRunId })
}
Set-StateProperty -State $state -Name 'pending_run_ids' -Value $pendingRunIds
Set-StateProperty -State $state -Name 'pending_git_commit' -Value ($pendingRunIds.Count -gt 0)
Set-StateProperty -State $state -Name 'updated_at' -Value ([DateTimeOffset]::Now.ToString('o'))

$stateDirectory = Split-Path -Parent $statePath
New-Item -ItemType Directory -Force -Path $stateDirectory | Out-Null
$stateJson = $state | ConvertTo-Json -Depth 20
[IO.File]::WriteAllText($statePath, $stateJson + [Environment]::NewLine, [Text.UTF8Encoding]::new($false))

Write-Output "Active Prompt: $($state.active_prompt_reference)"
Write-Output "Active Case: $($state.active_case_reference)"
Write-Output "Last Run: $($state.last_run_id)"
Write-Output "Last Evaluated Run: $($state.last_evaluated_run_id)"
Write-Output "Pending Runs: $((@($state.pending_run_ids)) -join ', ')"
