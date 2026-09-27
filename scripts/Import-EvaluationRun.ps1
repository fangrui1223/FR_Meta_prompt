[CmdletBinding(SupportsShouldProcess = $true, ConfirmImpact = 'Medium')]
param(
    [Parameter(Mandatory = $true)]
    [string]$InboxPath,

    [ValidatePattern('^RUN-\d{8}-\d{3}$')]
    [string]$RunId,

    [string]$PromptReference,
    [string]$CaseReference,
    [string]$ReasoningModel,
    [string]$ImagePlatform,
    [string]$ImageModel
)

$ErrorActionPreference = 'Stop'
$repositoryRoot = Split-Path -Parent $PSScriptRoot
$resolvedInbox = (Resolve-Path -LiteralPath $InboxPath).Path
$runsRoot = Join-Path $repositoryRoot 'evaluations\runs'
$templateRoot = Join-Path $repositoryRoot 'templates\evaluation'
$registryPath = Join-Path $repositoryRoot 'registry.json'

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

function Test-IsPlaceholderReference {
    param([AllowNull()][string]$Reference)

    if ([string]::IsNullOrWhiteSpace($Reference)) {
        return $true
    }
    return ($Reference -match '\.\.\.' -or $Reference -match '@0\.0\.0(?:#|$)')
}

function Split-StandalonePrompts {
    param(
        [string]$Content,
        [string]$Destination,
        [int]$ContractTotal
    )

    $blocks = @{}
    # Some reasoning models Markdown-escape the opening bracket as \[PROMPT ...].
    # Accept both forms and normalize the copied standalone prompt heading.
    $englishPattern = '(?ms)^\\?\[PROMPT\s+(\d{2})\s+(?:—|\|)[^\]]+\]\s*\r?\n(.*?)(?=^\\?\[PROMPT\s+\d{2}\s+(?:—|\|)|\z)'
    $chinesePattern = '(?ms)^(?:\\?\[|【)提示词\s*(\d{2})\s*(?:｜|\|)[^\]】]+(?:\]|】)\s*\r?\n(.*?)(?=^(?:\\?\[|【)提示词\s*\d{2}\s*(?:｜|\|)|\z)'

    foreach ($match in [regex]::Matches($Content, $englishPattern)) {
        $normalizedBlock = [regex]::Replace($match.Value.Trim(), '^\\(?=\[PROMPT)', '')
        $blocks[$match.Groups[1].Value] = $normalizedBlock + "`n"
    }
    if ($blocks.Count -eq 0) {
        foreach ($match in [regex]::Matches($Content, $chinesePattern)) {
            $blocks[$match.Groups[1].Value] = $match.Value.Trim() + "`n"
        }
    }

    # A single-output contract accepts a plain paragraph without synthetic shot headings.
    if ($ContractTotal -eq 1 -and $blocks.Count -eq 0 -and -not [string]::IsNullOrWhiteSpace($Content)) {
        $blocks['01'] = $Content.Trim() + "`n"
    }
    $invalidBlocks = @($blocks.Keys | Where-Object { [int]$_ -lt 1 -or [int]$_ -gt $ContractTotal })
    if ($invalidBlocks.Count -gt 0) { throw "Prompt text contains IDs outside the version contract: $($invalidBlocks -join ', ')" }
    $encoding = [Text.UTF8Encoding]::new($false)
    foreach ($shot in @($blocks.Keys)) {
        $path = Join-Path $Destination "prompt-$shot.md"
        [IO.File]::WriteAllText($path, $blocks[$shot], $encoding)
    }
    return $blocks
}

function Get-ImageMetadata {
    param([string]$Path)

    Add-Type -AssemblyName System.Drawing
    $image = [Drawing.Image]::FromFile($Path)
    try {
        return [PSCustomObject]@{
            Width = $image.Width
            Height = $image.Height
        }
    }
    finally {
        $image.Dispose()
    }
}

function New-ContactSheet {
    param(
        [hashtable]$Files,
        [string]$Destination
    )

    Add-Type -AssemblyName System.Drawing
    $shots = @($Files.Keys | Sort-Object)
    $columns = [Math]::Min(3, $shots.Count)
    $rows = [Math]::Ceiling($shots.Count / $columns)
    $padding = 20
    $labelHeight = 34
    $imageWidth = 360
    $imageHeight = 480
    $cellWidth = $imageWidth + $padding
    $cellHeight = $imageHeight + $labelHeight + $padding
    $sheetWidth = ($columns * $cellWidth) + $padding
    $sheetHeight = ([int]$rows * $cellHeight) + $padding

    $bitmap = [Drawing.Bitmap]::new($sheetWidth, $sheetHeight)
    $graphics = [Drawing.Graphics]::FromImage($bitmap)
    $font = [Drawing.Font]::new('Arial', 15, [Drawing.FontStyle]::Bold)
    $brush = [Drawing.SolidBrush]::new([Drawing.Color]::FromArgb(30, 30, 30))
    try {
        $graphics.Clear([Drawing.Color]::FromArgb(245, 245, 245))
        $graphics.InterpolationMode = [Drawing.Drawing2D.InterpolationMode]::HighQualityBicubic
        $graphics.SmoothingMode = [Drawing.Drawing2D.SmoothingMode]::HighQuality
        $graphics.PixelOffsetMode = [Drawing.Drawing2D.PixelOffsetMode]::HighQuality

        for ($index = 0; $index -lt $shots.Count; $index++) {
            $shot = $shots[$index]
            $row = [Math]::Floor($index / $columns)
            $column = $index % $columns
            $x = $padding + ($column * $cellWidth)
            $y = $padding + ([int]$row * $cellHeight)
            $graphics.DrawString("SHOT $shot", $font, $brush, $x, $y)

            $image = [Drawing.Image]::FromFile($Files[$shot].FullName)
            try {
                $scale = [Math]::Min($imageWidth / $image.Width, $imageHeight / $image.Height)
                $drawWidth = [int]($image.Width * $scale)
                $drawHeight = [int]($image.Height * $scale)
                $drawX = $x + [int](($imageWidth - $drawWidth) / 2)
                $drawY = $y + $labelHeight + [int](($imageHeight - $drawHeight) / 2)
                $graphics.DrawImage($image, $drawX, $drawY, $drawWidth, $drawHeight)
            }
            finally {
                $image.Dispose()
            }
        }
        $bitmap.Save($Destination, [Drawing.Imaging.ImageFormat]::Jpeg)
    }
    finally {
        $brush.Dispose()
        $font.Dispose()
        $graphics.Dispose()
        $bitmap.Dispose()
    }
}

$infoPath = Join-Path $resolvedInbox 'info.txt'
$info = Read-InfoFile -Path $infoPath

if ([string]::IsNullOrWhiteSpace($RunId)) {
    $RunId = Get-NextRunId -Root $runsRoot
}

if ([string]::IsNullOrWhiteSpace($PromptReference) -and $info.ContainsKey('元提示词版本')) {
    $PromptReference = $info['元提示词版本']
}
if ([string]::IsNullOrWhiteSpace($CaseReference) -and $info.ContainsKey('参考案例')) {
    $CaseReference = $info['参考案例']
}
if ([string]::IsNullOrWhiteSpace($ReasoningModel) -and $info.ContainsKey('思考模型')) {
    $ReasoningModel = $info['思考模型']
}
if ([string]::IsNullOrWhiteSpace($ImagePlatform) -and $info.ContainsKey('生图平台')) {
    $ImagePlatform = $info['生图平台']
}
if ([string]::IsNullOrWhiteSpace($ImageModel) -and $info.ContainsKey('生图模型')) {
    $ImageModel = $info['生图模型']
}

if ([string]::IsNullOrWhiteSpace($PromptReference)) {
    throw 'A valid prompt reference is required in info.txt or -PromptReference.'
}
if ($PromptReference -notmatch '^(MP-[A-Z0-9]+(?:-[A-Z0-9]+)+-\d{3})@(\d+\.\d+\.\d+(?:-[0-9A-Za-z.-]+)?)#(zh-CN|en-US)$') {
    throw "Invalid prompt reference: $PromptReference"
}
$promptId = $matches[1]
$promptVersion = $matches[2]
$promptLanguage = $matches[3]

$registryForValidation = Get-Content -LiteralPath $registryPath -Raw -Encoding utf8 | ConvertFrom-Json
$matchingFamily = @($registryForValidation.prompt_families | Where-Object { $_.prompt_id -eq $promptId })
if ($matchingFamily.Count -ne 1) {
    throw "Prompt family is not registered: $promptId"
}
if (-not (@($matchingFamily[0].versions.version) -contains $promptVersion)) {
    throw "Prompt version is not registered: $promptId@$promptVersion"
}
if (-not (@($matchingFamily[0].languages) -contains $promptLanguage)) {
    throw "Prompt language is not registered for ${promptId}: $promptLanguage"
}

$matchingVersion = @($matchingFamily[0].versions | Where-Object { $_.version -eq $promptVersion })
if ($matchingVersion.Count -ne 1) {
    throw "Expected exactly one registered version record for $promptId@$promptVersion, found $($matchingVersion.Count)."
}
$promptManifestPath = Join-Path $repositoryRoot ($matchingVersion[0].manifest -replace '/', '\')
if (-not (Test-Path -LiteralPath $promptManifestPath -PathType Leaf)) {
    throw "Prompt manifest does not exist: $promptManifestPath"
}
$promptManifest = Get-Content -LiteralPath $promptManifestPath -Raw -Encoding utf8 | ConvertFrom-Json
$manifestContractTotal = $null
if ($null -ne $promptManifest.output_contract -and $promptManifest.output_contract.PSObject.Properties.Name -contains 'standalone_prompt_count') {
    $candidateManifestTotal = [int]$promptManifest.output_contract.standalone_prompt_count
    if ($candidateManifestTotal -ge 1) { $manifestContractTotal = $candidateManifestTotal }
}
$contractTotal = $manifestContractTotal
if ($info.ContainsKey('收件输出总数') -and -not [string]::IsNullOrWhiteSpace([string]$info['收件输出总数'])) {
    if ([string]$info['收件输出总数'] -notmatch '^\d+$') {
        throw "Intake output total must be an integer: $($info['收件输出总数'])"
    }
    $contractTotal = [int]$info['收件输出总数']
}
elseif ($null -eq $contractTotal -and $info.ContainsKey('计划测试机位')) {
    $candidatePlannedNumbers = @(([string]$info['计划测试机位'] -split '[,，、;；\s]+') | Where-Object { $_ -match '^\d{2}$' } | ForEach-Object { [int]$_ })
    if ($candidatePlannedNumbers.Count -gt 0) { $contractTotal = ($candidatePlannedNumbers | Measure-Object -Maximum).Maximum }
}
if ($null -eq $contractTotal) { $contractTotal = 1 }
if ($contractTotal -lt 1 -or $contractTotal -gt 60) {
    throw "Intake output total must be between 1 and 60: $contractTotal"
}
if ($null -eq $manifestContractTotal) {
    Write-Warning "Prompt Manifest does not declare standalone_prompt_count; intake uses this Run's $contractTotal-output plan."
}
elseif ($manifestContractTotal -ne $contractTotal) {
    Write-Warning "Prompt Manifest declares $manifestContractTotal output(s), while this Run declares $contractTotal; intake preserves the Run plan without blocking."
}

function Get-Sha256File {
    param([string]$Path)

    $stream = [IO.File]::OpenRead($Path)
    $sha = [Security.Cryptography.SHA256]::Create()
    try {
        return ([BitConverter]::ToString($sha.ComputeHash($stream))).Replace('-', '').ToLowerInvariant()
    }
    finally {
        $sha.Dispose()
        $stream.Dispose()
    }
}
$contractShots = @(1..$contractTotal | ForEach-Object { '{0:00}' -f $_ })
$plannedShots = $contractShots
if ($info.ContainsKey('计划测试机位') -and -not [string]::IsNullOrWhiteSpace([string]$info['计划测试机位'])) {
    $plannedTokens = @(([string]$info['计划测试机位'] -split '[,，、;；\s]+') | Where-Object { -not [string]::IsNullOrWhiteSpace($_) })
    $invalidPlannedShots = @($plannedTokens | Where-Object { $_ -notmatch '^\d{2}$' -or $contractShots -notcontains $_ })
    if ($invalidPlannedShots.Count -gt 0) {
        throw "Planned output IDs are invalid for this Run's $contractTotal-output scope: $($invalidPlannedShots -join ', ')"
    }
    $plannedShots = @($plannedTokens | Select-Object -Unique)
    if ($plannedShots.Count -eq 0) {
        throw 'At least one planned shot is required.'
    }
}

if (Test-IsPlaceholderReference -Reference $CaseReference) {
    $CaseReference = $null
}
elseif ($CaseReference -notmatch '^(CASE-[A-Z0-9]+(?:-[A-Z0-9]+)+-\d{3})@(\d+\.\d+\.\d+(?:-[0-9A-Za-z.-]+)?)$') {
    throw "Invalid case reference: $CaseReference"
}
elseif (-not (@($registryForValidation.evaluation_cases | ForEach-Object { "$($_.case_id)@$($_.version)" }) -contains $CaseReference)) {
    throw "Evaluation case is not registered: $CaseReference"
}

$allowedExtensions = @('.png', '.jpg', '.jpeg', '.webp', '.avif', '.heic', '.tif', '.tiff', '.bmp')
$imageFiles = @(
    Get-ChildItem -LiteralPath $resolvedInbox -File |
        Where-Object { $allowedExtensions -contains $_.Extension.ToLowerInvariant() }
)

$shotFiles = @{}
foreach ($file in $imageFiles) {
    if ($file.BaseName -notmatch '^(\d{2})(?:\D|$)') {
        continue
    }
    $shot = $matches[1]
    if ($shotFiles.ContainsKey($shot)) {
        throw "More than one image maps to shot $shot. Rename or remove duplicates before import."
    }
    $shotFiles[$shot] = $file
}

if ($shotFiles.Count -eq 0) {
    throw 'No image filenames beginning with two-digit output IDs were found.'
}
$unexpectedShots = @($shotFiles.Keys | Where-Object { $plannedShots -notcontains $_ } | Sort-Object)
if ($unexpectedShots.Count -gt 0) {
    throw "Generated shot IDs are not included in the planned shots: $($unexpectedShots -join ', ')"
}

$targetPath = Join-Path $runsRoot $RunId
if (Test-Path -LiteralPath $targetPath) {
    throw "Run already exists and will not be overwritten: $targetPath"
}

$promptsPath = Join-Path $resolvedInbox 'prompts.md'
$referencesPath = Join-Path $resolvedInbox 'references'
$caseTitle = if ($info.ContainsKey('案例标题') -and -not [string]::IsNullOrWhiteSpace($info['案例标题'])) { $info['案例标题'] } else { "Reference case for $promptId" }
$shouldImportReferences = (-not $CaseReference) -and (Test-Path -LiteralPath $referencesPath -PathType Container)
$runDescription = "$RunId with $($shotFiles.Count) generated shot(s)"
if (-not $PSCmdlet.ShouldProcess($targetPath, "Import $runDescription")) {
    Write-Output "WhatIf: would import $runDescription from $resolvedInbox"
    Write-Output "Shots: $((@($shotFiles.Keys) | Sort-Object) -join ', ')"
    if ($shouldImportReferences) {
        & (Join-Path $PSScriptRoot 'Import-EvaluationCase.ps1') -ReferencesPath $referencesPath -PromptReference $PromptReference -LinkRunId $RunId -Title $caseTitle -WhatIf
    }
    return
}

$reasoningOutputPath = Join-Path $targetPath 'reasoning-output'
$individualPromptsPath = Join-Path $reasoningOutputPath 'individual-prompts'
$generatedImagesPath = Join-Path $targetPath 'generated-images'
$evaluationPath = Join-Path $targetPath 'evaluation'

New-Item -ItemType Directory -Path $individualPromptsPath -Force | Out-Null
New-Item -ItemType Directory -Path $generatedImagesPath -Force | Out-Null
New-Item -ItemType Directory -Path $evaluationPath -Force | Out-Null

if (Test-Path -LiteralPath $promptsPath -PathType Leaf) {
    Copy-Item -LiteralPath $promptsPath -Destination (Join-Path $reasoningOutputPath 'complete-output.md')
}
if (Test-Path -LiteralPath $infoPath -PathType Leaf) {
    Copy-Item -LiteralPath $infoPath -Destination (Join-Path $targetPath 'source-info.txt')
}

foreach ($shot in @($shotFiles.Keys)) {
    Copy-Item -LiteralPath $shotFiles[$shot].FullName -Destination (Join-Path $generatedImagesPath $shotFiles[$shot].Name)
}

$contactSheetPath = Join-Path $targetPath 'contact-sheet.jpg'
try {
    New-ContactSheet -Files $shotFiles -Destination $contactSheetPath
}
catch {
    Write-Warning "Contact sheet could not be generated: $($_.Exception.Message)"
}

$promptBlocks = @{}
if (Test-Path -LiteralPath $promptsPath -PathType Leaf) {
    $promptContent = Get-Content -LiteralPath $promptsPath -Raw -Encoding utf8
    $promptBlocks = Split-StandalonePrompts -Content $promptContent -Destination $individualPromptsPath -ContractTotal $contractTotal
}

$runTemplatePath = Join-Path $templateRoot 'run.template.json'
$run = Get-Content -LiteralPath $runTemplatePath -Raw -Encoding utf8 | ConvertFrom-Json
$generatedShots = @($shotFiles.Keys | Sort-Object)
$run.run_id = $RunId
$run.status = 'complete'
$run.run_mode = if ($generatedShots.Count -eq $contractTotal -and $plannedShots.Count -eq $contractTotal) { 'full' } else { 'partial' }
$generationDate = if ($info.ContainsKey('生成日期')) { [string]$info['生成日期'] } else { '' }
if (-not [string]::IsNullOrWhiteSpace($generationDate)) {
    if ($generationDate -notmatch '^\d{4}-\d{2}-\d{2}$') {
        throw "Generation date must use YYYY-MM-DD: $generationDate"
    }
    try { [void][DateTime]::ParseExact($generationDate, 'yyyy-MM-dd', [Globalization.CultureInfo]::InvariantCulture) }
    catch { throw "Generation date is not valid: $generationDate" }
}
$run.created_at = if ($generationDate) { $generationDate } else { [DateTime]::Now.ToString('yyyy-MM-dd') }
$run.prompt_reference = if ($PromptReference) { $PromptReference } else { '' }
$run.case_reference = if ($CaseReference) { $CaseReference } else { $null }
$run.reference_evidence_status = if ($CaseReference) { 'linked' } else { 'unlinked' }
$run.reasoning_model.model = if ($ReasoningModel) { $ReasoningModel } else { '' }
$run.image_generation.platform = if ($ImagePlatform) { $ImagePlatform } else { '' }
$run.image_generation.model = if ($ImageModel) { $ImageModel } else { '' }
$parsedPromptShots = @($promptBlocks.Keys | Sort-Object)
$missingPromptShots = @($plannedShots | Where-Object { $parsedPromptShots -notcontains $_ })
$extraPromptShots = @($parsedPromptShots | Where-Object { $plannedShots -notcontains $_ })
$run.prompt_artifacts.completeness = if ($promptBlocks.Count -eq $contractTotal -and $missingPromptShots.Count -eq 0 -and $extraPromptShots.Count -eq 0) { 'full' } elseif ($promptBlocks.Count -gt 0) { 'partial' } elseif (Test-Path -LiteralPath $promptsPath) { 'unparsed' } else { 'missing' }
$run.contact_sheet = if (Test-Path -LiteralPath $contactSheetPath -PathType Leaf) { 'contact-sheet.jpg' } else { $null }
$run.shot_contract.total_shots = $contractTotal
$run.shot_contract.planned_shots = $plannedShots
$run.shot_contract.selected_for_test = $plannedShots
$run.shot_contract.generated_shots = $generatedShots
$run.shot_contract.coverage.generated_count = $generatedShots.Count
$run.shot_contract.coverage.contract_total = $plannedShots.Count
$run.shot_contract.coverage.ratio = [Math]::Round($generatedShots.Count / $plannedShots.Count, 4)

$plannedShotResults = [ordered]@{}
foreach ($shot in $contractShots) {
    $existingShot = $run.shot_results.PSObject.Properties[$shot]
    $plannedShotResults[$shot] = if ($null -ne $existingShot) {
        $existingShot.Value
    }
    else {
        [PSCustomObject][ordered]@{
            status = 'not_generated'
            image = $null
            prompt = $null
            sha256 = $null
            width = $null
            height = $null
            bytes = $null
            notes = ''
        }
    }
}
$run.shot_results = [PSCustomObject]$plannedShotResults

foreach ($shot in $generatedShots) {
    $file = $shotFiles[$shot]
    $copiedImagePath = Join-Path $generatedImagesPath $file.Name
    $imageMetadata = Get-ImageMetadata -Path $copiedImagePath
    $run.shot_results.$shot.status = 'generated'
    $run.shot_results.$shot.image = "generated-images/$($file.Name)"
    $run.shot_results.$shot.sha256 = Get-Sha256File -Path $copiedImagePath
    $run.shot_results.$shot.width = $imageMetadata.Width
    $run.shot_results.$shot.height = $imageMetadata.Height
    $run.shot_results.$shot.bytes = $file.Length
}

foreach ($shot in @($promptBlocks.Keys)) {
    $run.shot_results.$shot.prompt = "reasoning-output/individual-prompts/prompt-$shot.md"
}

$run.evaluation.evidence_status = if ($generatedShots.Count -eq $contractTotal) { 'full-visual-tested' } else { 'partial-visual-tested' }
$run.source_inbox = $resolvedInbox
$runNotes = @()
foreach ($entry in @(
    @{ Label = 'Run名称'; Key = 'Run名称' },
    @{ Label = '批次变体码'; Key = '批次变体码' },
    @{ Label = '是否重试'; Key = '是否重试' },
    @{ Label = '备注'; Key = '备注' }
)) {
    if ($info.ContainsKey($entry.Key) -and -not [string]::IsNullOrWhiteSpace([string]$info[$entry.Key])) {
        $runNotes += "$($entry.Label)：$([string]$info[$entry.Key])"
    }
}
$run.notes = $runNotes -join '；'
Write-JsonFile -Path (Join-Path $targetPath 'run.json') -Value $run -Depth 40

$aiScore = Get-Content -LiteralPath (Join-Path $templateRoot 'ai-score.template.json') -Raw -Encoding utf8 | ConvertFrom-Json
$aiScore.run_id = $RunId
$aiScore.scope = $run.run_mode
$aiScore.coverage.generated_shots = $generatedShots
$aiScore.coverage.generated_count = $generatedShots.Count
$aiScore.coverage.contract_total = $plannedShots.Count
$aiScore.coverage.ratio = [Math]::Round($generatedShots.Count / $plannedShots.Count, 4)
$aiScore.categories.cross_image_consistency.applicable = ($generatedShots.Count -ge 2)
Write-JsonFile -Path (Join-Path $evaluationPath 'ai-score.json') -Value $aiScore -Depth 30

$humanScore = Get-Content -LiteralPath (Join-Path $templateRoot 'human-score.template.json') -Raw -Encoding utf8 | ConvertFrom-Json
$humanScore.run_id = $RunId
$humanScore.categories.cross_image_consistency.applicable = ($generatedShots.Count -ge 2)
Write-JsonFile -Path (Join-Path $evaluationPath 'human-score.json') -Value $humanScore -Depth 30

Copy-Item -LiteralPath (Join-Path $templateRoot 'review.template.md') -Destination (Join-Path $evaluationPath 'review.md')

$registry = Get-Content -LiteralPath $registryPath -Raw -Encoding utf8 | ConvertFrom-Json
$runRecord = [PSCustomObject]@{
    run_id = $RunId
    created_at = $run.created_at
    status = $run.status
    run_mode = $run.run_mode
    prompt_reference = $run.prompt_reference
    case_reference = if ($run.case_reference) { $run.case_reference } else { $null }
    reference_evidence_status = $run.reference_evidence_status
    prompt_artifact_completeness = $run.prompt_artifacts.completeness
    generated_shots = $generatedShots
    coverage = $run.shot_contract.coverage.ratio
    contact_sheet = if ($run.contact_sheet) { "evaluations/runs/$RunId/$($run.contact_sheet)" } else { $null }
    path = "evaluations/runs/$RunId"
}
$registry.evaluation_runs = @($registry.evaluation_runs) + $runRecord
$evidenceRank = @{
    'untested' = 0
    'text-validated' = 1
    'partial-visual-tested' = 2
    'full-visual-tested' = 3
    'benchmark-validated' = 4
}
$registryFamily = @($registry.prompt_families | Where-Object { $_.prompt_id -eq $promptId })[0]
$currentEvidence = [string]$registryFamily.current_evaluation_evidence_status
$newEvidence = [string]$run.evaluation.evidence_status
if ($evidenceRank[$newEvidence] -gt $evidenceRank[$currentEvidence]) {
    $registryFamily.current_evaluation_evidence_status = $newEvidence
}
$registry.updated_at = [DateTime]::Now.ToString('yyyy-MM-dd')
Write-JsonFile -Path $registryPath -Value $registry -Depth 50

if ($shouldImportReferences) {
    & (Join-Path $PSScriptRoot 'Import-EvaluationCase.ps1') -ReferencesPath $referencesPath -PromptReference $PromptReference -LinkRunId $RunId -Title $caseTitle
}

Write-Output "Imported run: $RunId"
Write-Output "Mode: $($run.run_mode); coverage: $($generatedShots.Count)/$($plannedShots.Count)"
Write-Output "Shots: $($generatedShots -join ', ')"
Write-Output 'Source files were copied, not deleted.'
