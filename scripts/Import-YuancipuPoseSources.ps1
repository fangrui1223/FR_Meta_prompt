[CmdletBinding(SupportsShouldProcess = $true)]
param(
    [string]$RepositoryRoot = (Split-Path -Parent $PSScriptRoot),
    [string]$FrontSourceDirectory = "inbox/pose-sources/Prep-stance",
    [string]$BackSourceDirectory = "inbox/pose-sources/back-pose",
    [Parameter(Mandatory = $true)]
    [string]$GeneratedB07Path,
    [Parameter(Mandatory = $true)]
    [string]$GeneratedB08Path
)

$ErrorActionPreference = "Stop"
$repositoryFull = (Resolve-Path -LiteralPath $RepositoryRoot).Path
$createdAt = "2026-08-28T00:00:00+08:00"

function Resolve-RepositoryPath {
    param([string]$Path)
    if ([IO.Path]::IsPathRooted($Path)) { return (Resolve-Path -LiteralPath $Path).Path }
    return (Resolve-Path -LiteralPath (Join-Path $repositoryFull ($Path -replace '/', '\'))).Path
}

function Get-MediaType {
    param([string]$Extension)
    switch ($Extension.ToLowerInvariant()) {
        '.jpg' { return 'image/jpeg' }
        '.jpeg' { return 'image/jpeg' }
        '.png' { return 'image/png' }
        default { throw "Unsupported pose-source extension: $Extension" }
    }
}

function Write-Utf8Json {
    param([string]$Path, [object]$Document)
    $json = $Document | ConvertTo-Json -Depth 20
    [IO.File]::WriteAllText($Path, $json + "`n", [Text.UTF8Encoding]::new($false))
}

function Import-PoseSource {
    param(
        [string]$SourcePath,
        [int]$Sequence,
        [string]$LegacyLabel,
        [bool]$HistoricalOriginal
    )

    $source = Get-Item -LiteralPath $SourcePath
    $sourceId = 'SRC-POSE-{0:D4}' -f $Sequence
    $destinationDirectory = Join-Path $repositoryFull "resources\source-assets\$sourceId"
    $destinationName = "original$($source.Extension.ToLowerInvariant())"
    $destinationPath = Join-Path $destinationDirectory $destinationName
    $relativePath = "resources/source-assets/$sourceId/$destinationName"
    $sourceHash = (Get-FileHash -LiteralPath $source.FullName -Algorithm SHA256).Hash.ToLowerInvariant()

    if (Test-Path -LiteralPath $destinationPath -PathType Leaf) {
        $destinationHash = (Get-FileHash -LiteralPath $destinationPath -Algorithm SHA256).Hash.ToLowerInvariant()
        if ($destinationHash -ne $sourceHash) {
            throw "Refusing to overwrite a different immutable source asset: $destinationPath"
        }
    }
    elseif ($PSCmdlet.ShouldProcess($destinationPath, "Copy immutable pose source")) {
        [IO.Directory]::CreateDirectory($destinationDirectory) | Out-Null
        [IO.File]::Copy($source.FullName, $destinationPath, $false)
    }

    $description = if ($HistoricalOriginal) {
        "User-provided historical pose source for MP-ECOM-TOPS-001@6.0.0 legacy card $LegacyLabel. Filename order and pose semantics were visually verified against the action-card definition on 2026-08-28. Mapping is one source image to one legacy card."
    }
    else {
        "AI-generated supplemental pose reference for MP-ECOM-TOPS-001@6.0.0 legacy card $LegacyLabel, created on 2026-08-28. It is not the missing historical original-source evidence and must not be used to clear the canonical takeover source blocker."
    }

    $manifest = [ordered]@{
        '$schema' = '../../../schemas/yuancipu/modular-resources/source-asset.schema.json'
        schema_version = 1
        resource_type = 'source_asset'
        source_asset_id = $sourceId
        asset_kind = 'pose'
        relative_path = $relativePath
        media_type = Get-MediaType -Extension $source.Extension
        byte_length = [long]$source.Length
        sha256 = "sha256:$sourceHash"
        created_at = $createdAt
        provenance = [ordered]@{
            description = $description
            original_filename = $source.Name
            license_notes = if ($HistoricalOriginal) {
                'Provided by the repository owner for internal project use; external licensing was not independently verified.'
            }
            else {
                'AI-generated supplemental reference for internal project use; not historical source evidence.'
            }
        }
        sensitivity = 'normal'
        lifecycle_status = if ($HistoricalOriginal) { 'verified' } else { 'draft' }
    }

    $manifestPath = Join-Path $destinationDirectory 'manifest.json'
    if ($PSCmdlet.ShouldProcess($manifestPath, "Write source-asset manifest")) {
        Write-Utf8Json -Path $manifestPath -Document $manifest
    }

    [pscustomobject]@{
        legacy_label = $LegacyLabel
        action_card_reference = ('ACT-POSE-{0:D4}@1.0.0' -f $Sequence)
        source_asset_id = $sourceId
        original_filename = $source.Name
        sha256 = "sha256:$sourceHash"
        provenance_class = if ($HistoricalOriginal) { 'historical_original' } else { 'ai_supplemental_reference' }
    }
}

$frontDirectory = Resolve-RepositoryPath -Path $FrontSourceDirectory
$backDirectory = Resolve-RepositoryPath -Path $BackSourceDirectory
$generatedB07 = Resolve-RepositoryPath -Path $GeneratedB07Path
$generatedB08 = Resolve-RepositoryPath -Path $GeneratedB08Path

$frontFiles = @(Get-ChildItem -LiteralPath $frontDirectory -File | Where-Object { $_.Name -match '^P(?<number>[0-9]{3})\.(?:jpg|jpeg|png)$' } | Sort-Object { [int]$_.BaseName.Substring(1) })
$backFiles = @(Get-ChildItem -LiteralPath $backDirectory -File | Where-Object { $_.Name -match '^B(?<number>[0-9]{3})\.(?:jpg|jpeg|png)$' } | Sort-Object { [int]$_.BaseName.Substring(1) })

if ($frontFiles.Count -ne 33) { throw "Expected 33 front sources, found $($frontFiles.Count)." }
if ($backFiles.Count -ne 6) { throw "Expected 6 back sources, found $($backFiles.Count)." }

for ($index = 1; $index -le 33; $index++) {
    $expected = 'P{0:D3}' -f $index
    if ($frontFiles[$index - 1].BaseName -ne $expected) { throw "Missing or out-of-sequence front source: $expected" }
}
for ($index = 1; $index -le 6; $index++) {
    $expected = 'B{0:D3}' -f $index
    if ($backFiles[$index - 1].BaseName -ne $expected) { throw "Missing or out-of-sequence back source: $expected" }
}

$mapping = [System.Collections.Generic.List[object]]::new()
for ($index = 1; $index -le 33; $index++) {
    $mapping.Add((Import-PoseSource -SourcePath $frontFiles[$index - 1].FullName -Sequence $index -LegacyLabel ('P{0:D2}' -f $index) -HistoricalOriginal $true))
}
for ($index = 1; $index -le 6; $index++) {
    $mapping.Add((Import-PoseSource -SourcePath $backFiles[$index - 1].FullName -Sequence (33 + $index) -LegacyLabel ('B{0:D2}' -f $index) -HistoricalOriginal $true))
}
$mapping.Add((Import-PoseSource -SourcePath $generatedB07 -Sequence 40 -LegacyLabel 'B07' -HistoricalOriginal $false))
$mapping.Add((Import-PoseSource -SourcePath $generatedB08 -Sequence 41 -LegacyLabel 'B08' -HistoricalOriginal $false))

$mappingPath = Join-Path $repositoryFull 'resources\source-assets\MP-ECOM-TOPS-001-6.0.0-pose-mapping.json'
$mappingDocument = [ordered]@{
    schema_version = 1
    prompt_reference = 'MP-ECOM-TOPS-001@6.0.0'
    verified_at = $createdAt
    verification_method = 'Manual visual comparison of framing, body orientation, hand placement, gaze, props, and hair state against the action-card definitions.'
    historical_original_count = 39
    ai_supplemental_count = 2
    canonical_source_evidence_complete = $false
    unresolved_historical_sources = @('B07', 'B08')
    mappings = @($mapping)
}
if ($PSCmdlet.ShouldProcess($mappingPath, "Write pose-source mapping audit")) {
    Write-Utf8Json -Path $mappingPath -Document $mappingDocument
}

$mappingDocument
