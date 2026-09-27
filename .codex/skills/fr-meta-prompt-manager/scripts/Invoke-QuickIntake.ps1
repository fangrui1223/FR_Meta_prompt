[CmdletBinding(SupportsShouldProcess = $true, ConfirmImpact = 'Medium')]
param(
    [Parameter(Mandatory = $true)]
    [string]$InboxPath,

    [ValidatePattern('^RUN-\d{8}-\d{3}$')]
    [string]$RunId,

    [string]$PromptReference,
    [string]$CaseReference,
    [switch]$UnlinkedCase,
    [string]$ReasoningModel,
    [string]$ImagePlatform,
    [string]$ImageModel
)

$ErrorActionPreference = 'Stop'
$skillRoot = Split-Path -Parent $PSScriptRoot
$repositoryRoot = [IO.Path]::GetFullPath((Join-Path $skillRoot '..\..\..'))
$registryPath = Join-Path $repositoryRoot 'registry.json'
$configPath = Join-Path $repositoryRoot 'config\fr-meta-prompt-workflow.json'
$importScript = Join-Path $repositoryRoot 'scripts\Import-EvaluationRun.ps1'
$validatorScript = Join-Path $repositoryRoot 'scripts\Test-PromptRepository.ps1'
$inboxRoot = [IO.Path]::GetFullPath((Join-Path $repositoryRoot 'inbox'))
$resolvedInbox = (Resolve-Path -LiteralPath $InboxPath).Path

function Write-JsonFile {
    param(
        [string]$Path,
        [object]$Value,
        [int]$Depth = 50
    )

    $json = $Value | ConvertTo-Json -Depth $Depth
    [IO.File]::WriteAllText($Path, $json + [Environment]::NewLine, [Text.UTF8Encoding]::new($false))
}

function Read-InfoFile {
    param([string]$Path)

    $result = @{}
    if (-not (Test-Path -LiteralPath $Path -PathType Leaf)) {
        return $result
    }
    foreach ($line in Get-Content -LiteralPath $Path -Encoding utf8) {
        if ($line -match '^\s*([^：:]+)[：:]\s*(.*)\s*$') {
            $result[$matches[1].Trim()] = $matches[2].Trim()
        }
    }
    return $result
}

function Get-NonEmptyValue {
    param([object[]]$Candidates)

    foreach ($candidate in $Candidates) {
        if ($null -ne $candidate -and -not [string]::IsNullOrWhiteSpace([string]$candidate)) {
            return [string]$candidate
        }
    }
    return $null
}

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

function Get-NextRunId {
    param([string]$Root)

    $datePart = [DateTime]::Now.ToString('yyyyMMdd')
    $numbers = @(
        Get-ChildItem -LiteralPath $Root -Directory -ErrorAction SilentlyContinue |
            ForEach-Object {
                if ($_.Name -match "^RUN-$datePart-(\d{3})$") {
                    [int]$matches[1]
                }
            }
    )
    $next = if ($numbers.Count -eq 0) { 1 } else { ($numbers | Measure-Object -Maximum).Maximum + 1 }
    return ('RUN-{0}-{1:000}' -f $datePart, $next)
}

function Get-ChildDirectoryNames {
    param([string]$Root)

    if (-not (Test-Path -LiteralPath $Root -PathType Container)) {
        return @()
    }
    return @(
        Get-ChildItem -LiteralPath $Root -Directory -ErrorAction Stop |
            ForEach-Object { $_.Name }
    )
}

function Remove-NewChildDirectories {
    param(
        [string]$Root,
        [string[]]$Before
    )

    if (-not (Test-Path -LiteralPath $Root -PathType Container)) {
        return
    }
    $rootFull = [IO.Path]::GetFullPath($Root).TrimEnd('\')
    foreach ($entry in @(Get-ChildItem -LiteralPath $rootFull -Directory -ErrorAction Stop)) {
        if ($Before -contains $entry.Name) {
            continue
        }
        $entryFull = [IO.Path]::GetFullPath($entry.FullName)
        if ([IO.Path]::GetDirectoryName($entryFull).TrimEnd('\') -ne $rootFull) {
            throw "Rollback refused a non-child path: $entryFull"
        }
        Remove-Item -LiteralPath $entryFull -Recurse -Force
    }
}

if (-not (Test-Path -LiteralPath $configPath -PathType Leaf)) {
    throw "Workflow defaults are missing: $configPath"
}
if (-not (Test-Path -LiteralPath $registryPath -PathType Leaf)) {
    throw "Registry is missing: $registryPath"
}

$inboxPrefix = $inboxRoot.TrimEnd('\') + '\'
if (-not ($resolvedInbox.Equals($inboxRoot, [StringComparison]::OrdinalIgnoreCase) -or $resolvedInbox.StartsWith($inboxPrefix, [StringComparison]::OrdinalIgnoreCase))) {
    throw "Quick intake only accepts folders inside the repository inbox: $inboxRoot"
}

$config = Get-Content -LiteralPath $configPath -Raw -Encoding utf8 | ConvertFrom-Json
$registry = Get-Content -LiteralPath $registryPath -Raw -Encoding utf8 | ConvertFrom-Json
$statePath = Join-Path $repositoryRoot $config.state_file
$state = if (Test-Path -LiteralPath $statePath -PathType Leaf) {
    Get-Content -LiteralPath $statePath -Raw -Encoding utf8 | ConvertFrom-Json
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

$infoPath = Join-Path $resolvedInbox 'info.txt'
$info = Read-InfoFile -Path $infoPath
$warnings = [Collections.Generic.List[string]]::new()

$infoPrompt = if ($info.ContainsKey('元提示词版本')) { $info['元提示词版本'] } else { $null }
$infoCase = if ($info.ContainsKey('参考案例')) { $info['参考案例'] } else { $null }
$infoReasoning = if ($info.ContainsKey('思考模型')) { $info['思考模型'] } else { $null }
$infoPlatform = if ($info.ContainsKey('生图平台')) { $info['生图平台'] } else { $null }
$infoImageModel = if ($info.ContainsKey('生图模型')) { $info['生图模型'] } else { $null }

if ($PSBoundParameters.ContainsKey('PromptReference') -and $infoPrompt -and $PromptReference -ne $infoPrompt) {
    $warnings.Add("User PromptReference '$PromptReference' overrides info.txt '$infoPrompt'.")
}
if ($PSBoundParameters.ContainsKey('CaseReference') -and $infoCase -and $CaseReference -ne $infoCase) {
    $warnings.Add("User CaseReference '$CaseReference' overrides info.txt '$infoCase'.")
}
if ($PSBoundParameters.ContainsKey('ReasoningModel') -and $infoReasoning -and $ReasoningModel -ne $infoReasoning) {
    $warnings.Add("User ReasoningModel '$ReasoningModel' overrides info.txt '$infoReasoning'.")
}
if ($PSBoundParameters.ContainsKey('ImagePlatform') -and $infoPlatform -and $ImagePlatform -ne $infoPlatform) {
    $warnings.Add("User ImagePlatform '$ImagePlatform' overrides info.txt '$infoPlatform'.")
}
if ($PSBoundParameters.ContainsKey('ImageModel') -and $infoImageModel -and $ImageModel -ne $infoImageModel) {
    $warnings.Add("User ImageModel '$ImageModel' overrides info.txt '$infoImageModel'.")
}

$resolvedPrompt = Get-NonEmptyValue -Candidates @(
    $(if ($PSBoundParameters.ContainsKey('PromptReference')) { $PromptReference }),
    $infoPrompt,
    $state.active_prompt_reference
)

if (-not $resolvedPrompt) {
    $families = @($registry.prompt_families | Where-Object { $_.family_status -eq 'active' })
    if ($families.Count -ne 1) {
        throw 'No active Prompt reference is available and the registry does not contain exactly one active family.'
    }
    $resolvedPrompt = "$($families[0].prompt_id)@$($families[0].latest_draft)#$($config.defaults.initial_language)"
}

if ($resolvedPrompt -match '^(MP-[A-Z0-9]+(?:-[A-Z0-9]+)+-\d{3})@(\d+\.\d+\.\d+(?:-[0-9A-Za-z.-]+)?)#(?:zh-CN|en-US)$') {
    $resolvedPromptId = $matches[1]
    $resolvedPromptVersion = $matches[2]
    $resolvedFamily = @($registry.prompt_families | Where-Object { $_.prompt_id -eq $resolvedPromptId })
    if ($resolvedFamily.Count -eq 1) {
        $resolvedVersionRecord = @($resolvedFamily[0].versions | Where-Object { $_.version -eq $resolvedPromptVersion })
        if ($resolvedVersionRecord.Count -eq 1) {
            $resolvedManifestPath = Join-Path $repositoryRoot ($resolvedVersionRecord[0].manifest -replace '/', '\')
            if (Test-Path -LiteralPath $resolvedManifestPath -PathType Leaf) {
                $resolvedManifest = Get-Content -LiteralPath $resolvedManifestPath -Raw -Encoding utf8 | ConvertFrom-Json
                if ($null -ne $resolvedManifest.output_contract -and $resolvedManifest.output_contract.PSObject.Properties.Name -contains 'standalone_prompt_count') {
                    $expectedPromptCount = [int]$resolvedManifest.output_contract.standalone_prompt_count
                    $infoRemark = if ($info.ContainsKey('备注')) { [string]$info['备注'] } else { '' }
                    $remarkCounts = @([regex]::Matches($infoRemark, '(?<count>\d+)\s*(?:段提示词|段|张)') | ForEach-Object { [int]$_.Groups['count'].Value } | Select-Object -Unique)
                    $conflictingRemarkCounts = @($remarkCounts | Where-Object { $_ -ne $expectedPromptCount })
                    if ($conflictingRemarkCounts.Count -gt 0) {
                        $warnings.Add("info.txt 备注 mentions prompt/image total(s) '$($conflictingRemarkCounts -join ', ')' but the family configuration suggests $expectedPromptCount; source evidence is preserved and intake uses the explicit Run plan.")
                    }
                }
            }
        }
    }
}

$referencesPath = Join-Path $resolvedInbox 'references'
$hasReferences = Test-Path -LiteralPath $referencesPath -PathType Container
$resolvedCase = $null
if ($UnlinkedCase) {
    if ($hasReferences) {
        throw 'UnlinkedCase cannot be used when the package contains references.'
    }
}
elseif ($PSBoundParameters.ContainsKey('CaseReference') -and -not [string]::IsNullOrWhiteSpace($CaseReference)) {
    $resolvedCase = $CaseReference
}
elseif ($hasReferences) {
    if ($infoCase) {
        $warnings.Add("Package references are used to create or reuse the Case; info.txt CaseReference '$infoCase' is retained only as source evidence.")
    }
}
else {
    $resolvedCase = Get-NonEmptyValue -Candidates @($infoCase, $state.active_case_reference)
}

$resolvedReasoning = if ($PSBoundParameters.ContainsKey('ReasoningModel')) {
    [string]$ReasoningModel
}
else {
    Get-NonEmptyValue -Candidates @($infoReasoning, $config.defaults.reasoning_model)
}
$resolvedPlatform = if ($PSBoundParameters.ContainsKey('ImagePlatform')) {
    [string]$ImagePlatform
}
else {
    Get-NonEmptyValue -Candidates @($infoPlatform, $config.defaults.image_platform)
}
$resolvedImageModel = if ($PSBoundParameters.ContainsKey('ImageModel')) {
    [string]$ImageModel
}
else {
    Get-NonEmptyValue -Candidates @($infoImageModel, $config.defaults.image_model)
}

if (-not $RunId) {
    $RunId = Get-NextRunId -Root (Join-Path $repositoryRoot 'evaluations\runs')
}

$importParams = @{
    InboxPath = $resolvedInbox
    RunId = $RunId
    PromptReference = $resolvedPrompt
    ReasoningModel = $resolvedReasoning
    ImagePlatform = $resolvedPlatform
    ImageModel = $resolvedImageModel
}
if ($resolvedCase) {
    $importParams.CaseReference = $resolvedCase
}

foreach ($warningText in $warnings) {
    Write-Warning $warningText
}

if ($WhatIfPreference) {
    & $importScript @importParams -WhatIf
    Write-Output "Resolved Prompt: $resolvedPrompt"
    Write-Output "Resolved Case: $(if ($resolvedCase) { $resolvedCase } elseif ($hasReferences) { 'create-or-reuse-from-references' } else { 'unlinked' })"
    Write-Output "Models: $resolvedReasoning | $resolvedPlatform | $resolvedImageModel"
    Write-Output 'WhatIf: local state, analysis, Git staging, and Git commit remain unchanged.'
    return
}

$runsRoot = Join-Path $repositoryRoot 'evaluations\runs'
$casesRoot = Join-Path $repositoryRoot 'evaluations\cases'
$registrySnapshot = [IO.File]::ReadAllBytes($registryPath)
$stateExisted = Test-Path -LiteralPath $statePath -PathType Leaf
$stateSnapshot = if ($stateExisted) { [IO.File]::ReadAllBytes($statePath) } else { $null }
$runsBefore = @(Get-ChildDirectoryNames -Root $runsRoot)
$casesBefore = @(Get-ChildDirectoryNames -Root $casesRoot)

try {
& $importScript @importParams

$runPath = Join-Path $repositoryRoot "evaluations\runs\$RunId\run.json"
if (-not (Test-Path -LiteralPath $runPath -PathType Leaf)) {
    throw "Run import did not create the expected record: $runPath"
}
$run = Get-Content -LiteralPath $runPath -Raw -Encoding utf8 | ConvertFrom-Json

if ($warnings.Count -gt 0) {
    $auditNote = 'Quick-intake metadata warnings: ' + ($warnings -join ' ')
    $existingNotes = [string]$run.notes
    $run.notes = if ([string]::IsNullOrWhiteSpace($existingNotes)) { $auditNote } else { "$existingNotes $auditNote" }
    Write-JsonFile -Path $runPath -Value $run -Depth 50
}

Set-StateProperty -State $state -Name 'active_prompt_reference' -Value $run.prompt_reference
if ($run.prompt_reference -match '#(zh-CN|en-US)$') {
    Set-StateProperty -State $state -Name 'active_language' -Value $matches[1]
}
if ($run.case_reference) {
    Set-StateProperty -State $state -Name 'active_case_reference' -Value $run.case_reference
}
Set-StateProperty -State $state -Name 'last_run_id' -Value $RunId
$pendingRunIds = @($state.pending_run_ids)
if ($pendingRunIds -notcontains $RunId) {
    $pendingRunIds += $RunId
}
Set-StateProperty -State $state -Name 'pending_run_ids' -Value $pendingRunIds
Set-StateProperty -State $state -Name 'pending_git_commit' -Value ($pendingRunIds.Count -gt 0)
Set-StateProperty -State $state -Name 'updated_at' -Value ([DateTimeOffset]::Now.ToString('o'))

$stateDirectory = Split-Path -Parent $statePath
New-Item -ItemType Directory -Force -Path $stateDirectory | Out-Null
$stateJson = $state | ConvertTo-Json -Depth 20
[IO.File]::WriteAllText($statePath, $stateJson + [Environment]::NewLine, [Text.UTF8Encoding]::new($false))

& $validatorScript

$generatedCount = [int]$run.shot_contract.coverage.generated_count
$contractTotal = [int]$run.shot_contract.coverage.contract_total
Write-Output 'QUICK INTAKE COMPLETE'
Write-Output "Run: $RunId"
Write-Output "Prompt: $($run.prompt_reference)"
Write-Output "Case: $(if ($run.case_reference) { $run.case_reference } else { 'unlinked' })"
Write-Output "Coverage: $generatedCount/$contractTotal"
Write-Output "Prompt artifacts: $($run.prompt_artifacts.completeness)"
Write-Output 'Evaluation: pending'
Write-Output 'Git commit: pending'
}
catch {
    $failure = $_
    try {
        [IO.File]::WriteAllBytes($registryPath, $registrySnapshot)
        if ($stateExisted) {
            [IO.File]::WriteAllBytes($statePath, $stateSnapshot)
        }
        elseif (Test-Path -LiteralPath $statePath -PathType Leaf) {
            Remove-Item -LiteralPath $statePath -Force
        }
        Remove-NewChildDirectories -Root $runsRoot -Before $runsBefore
        Remove-NewChildDirectories -Root $casesRoot -Before $casesBefore
    }
    catch {
        throw "Quick intake failed and rollback was incomplete. Original error: $($failure.Exception.Message) Rollback error: $($_.Exception.Message)"
    }
    throw $failure
}
