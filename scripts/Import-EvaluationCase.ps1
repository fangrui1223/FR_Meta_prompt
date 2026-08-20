[CmdletBinding(SupportsShouldProcess = $true, ConfirmImpact = 'Medium')]
param(
    [Parameter(Mandatory = $true)]
    [string]$ReferencesPath,

    [string]$PromptReference,

    [ValidatePattern('^RUN-\d{8}-\d{3}$')]
    [string]$LinkRunId,

    [ValidatePattern('^CASE-[A-Z0-9]+(?:-[A-Z0-9]+)+-\d{3}$')]
    [string]$CaseId,

    [ValidatePattern('^\d+\.\d+\.\d+(?:-[0-9A-Za-z.-]+)?$')]
    [string]$Version = '1.0.0',

    [string]$Title
)

$ErrorActionPreference = 'Stop'
$repositoryRoot = Split-Path -Parent $PSScriptRoot
$registryPath = Join-Path $repositoryRoot 'registry.json'
$casesRoot = Join-Path $repositoryRoot 'evaluations\cases'
$resolvedReferences = (Resolve-Path -LiteralPath $ReferencesPath).Path
$requiredRoles = @('identity', 'product', 'styling', 'style')
$rolePrefixes = @{
    identity = '01-identity'
    product = '02-product'
    styling = '03-styling'
    style = '04-style'
}
$allowedExtensions = @('.png', '.jpg', '.jpeg', '.webp', '.avif', '.heic', '.tif', '.tiff', '.bmp')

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

function Get-Sha256Text {
    param([string]$Text)

    $bytes = [Text.Encoding]::UTF8.GetBytes($Text)
    $sha = [Security.Cryptography.SHA256]::Create()
    try {
        return ([BitConverter]::ToString($sha.ComputeHash($bytes))).Replace('-', '').ToLowerInvariant()
    }
    finally {
        $sha.Dispose()
    }
}

function New-ReferenceBoard {
    param(
        [array]$Items,
        [string]$Destination
    )

    Add-Type -AssemblyName System.Drawing
    $columns = 2
    $rows = [Math]::Ceiling($Items.Count / $columns)
    $padding = 20
    $labelHeight = 36
    $imageWidth = 420
    $imageHeight = 420
    $cellWidth = $imageWidth + $padding
    $cellHeight = $imageHeight + $labelHeight + $padding
    $sheetWidth = ($columns * $cellWidth) + $padding
    $sheetHeight = ([int]$rows * $cellHeight) + $padding

    $bitmap = [Drawing.Bitmap]::new($sheetWidth, $sheetHeight)
    $graphics = [Drawing.Graphics]::FromImage($bitmap)
    $font = [Drawing.Font]::new('Arial', 14, [Drawing.FontStyle]::Bold)
    $brush = [Drawing.SolidBrush]::new([Drawing.Color]::FromArgb(30, 30, 30))
    try {
        $graphics.Clear([Drawing.Color]::FromArgb(245, 245, 245))
        $graphics.InterpolationMode = [Drawing.Drawing2D.InterpolationMode]::HighQualityBicubic
        $graphics.SmoothingMode = [Drawing.Drawing2D.SmoothingMode]::HighQuality
        $graphics.PixelOffsetMode = [Drawing.Drawing2D.PixelOffsetMode]::HighQuality

        for ($index = 0; $index -lt $Items.Count; $index++) {
            $item = $Items[$index]
            $row = [Math]::Floor($index / $columns)
            $column = $index % $columns
            $x = $padding + ($column * $cellWidth)
            $y = $padding + ([int]$row * $cellHeight)
            $graphics.DrawString("$($item.Role.ToUpperInvariant()) — $($item.File.Name)", $font, $brush, $x, $y)

            $image = [Drawing.Image]::FromFile($item.File.FullName)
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

function Set-RunCaseLink {
    param(
        [object]$Registry,
        [string]$RunId,
        [string]$CaseReference
    )

    if ([string]::IsNullOrWhiteSpace($RunId)) {
        return
    }

    $runPath = Join-Path $repositoryRoot "evaluations\runs\$RunId"
    $runJsonPath = Join-Path $runPath 'run.json'
    if (-not (Test-Path -LiteralPath $runJsonPath -PathType Leaf)) {
        throw "Run does not exist: $RunId"
    }

    $run = Get-Content -LiteralPath $runJsonPath -Raw | ConvertFrom-Json
    if ($run.case_reference -and $run.case_reference -ne $CaseReference) {
        throw "Run $RunId is already linked to a different case: $($run.case_reference)"
    }
    $run.case_reference = $CaseReference
    $run.reference_evidence_status = 'linked'
    $run | ConvertTo-Json -Depth 50 | Set-Content -LiteralPath $runJsonPath -Encoding utf8

    $runRecord = @($Registry.evaluation_runs | Where-Object { $_.run_id -eq $RunId })
    if ($runRecord.Count -ne 1) {
        throw "Expected exactly one registry entry for $RunId, found $($runRecord.Count)."
    }
    $runRecord[0].case_reference = $CaseReference
    $runRecord[0].reference_evidence_status = 'linked'
}

$registry = Get-Content -LiteralPath $registryPath -Raw | ConvertFrom-Json

if ([string]::IsNullOrWhiteSpace($PromptReference) -and $LinkRunId) {
    $runPath = Join-Path $repositoryRoot "evaluations\runs\$LinkRunId\run.json"
    if (-not (Test-Path -LiteralPath $runPath -PathType Leaf)) {
        throw "Run does not exist: $LinkRunId"
    }
    $PromptReference = (Get-Content -LiteralPath $runPath -Raw | ConvertFrom-Json).prompt_reference
}

if ($PromptReference -notmatch '^(MP-([A-Z0-9]+)-([A-Z0-9]+(?:-[A-Z0-9]+)*)-(\d{3}))@(\d+\.\d+\.\d+(?:-[0-9A-Za-z.-]+)?)#(zh-CN|en-US)$') {
    throw "A valid prompt reference is required: $PromptReference"
}
$promptId = $matches[1]
$domain = $matches[2]
$subject = $matches[3]
$promptFamily = @($registry.prompt_families | Where-Object { $_.prompt_id -eq $promptId })
if ($promptFamily.Count -ne 1) {
    throw "Prompt family is not registered: $promptId"
}

$items = @()
foreach ($role in $requiredRoles) {
    $rolePath = Join-Path $resolvedReferences $role
    $directoryFiles = @()
    if (Test-Path -LiteralPath $rolePath -PathType Container) {
        $directoryFiles = @(
            Get-ChildItem -LiteralPath $rolePath -File |
                Where-Object { $allowedExtensions -contains $_.Extension.ToLowerInvariant() } |
                Sort-Object Name
        )
    }

    $prefix = $rolePrefixes[$role]
    $flatFiles = @(
        Get-ChildItem -LiteralPath $resolvedReferences -File |
            Where-Object { $allowedExtensions -contains $_.Extension.ToLowerInvariant() } |
            Where-Object { $_.BaseName -match ('^' + [regex]::Escape($prefix) + '(?:[-_. ]|$)') } |
            Sort-Object Name
    )

    if ($directoryFiles.Count -gt 0 -and $flatFiles.Count -gt 0) {
        throw "Reference role '$role' is supplied both as a role directory and as flat prefixed files. Keep only one form."
    }

    $files = if ($directoryFiles.Count -gt 0) { $directoryFiles } else { $flatFiles }
    if ($files.Count -eq 0) {
        throw "No supported images found for reference role '$role'. Use references/$role/ or files beginning with '$prefix'."
    }
    foreach ($file in $files) {
        $metadata = Get-ImageMetadata -Path $file.FullName
        $items += [PSCustomObject]@{
            Role = $role
            File = $file
            Width = $metadata.Width
            Height = $metadata.Height
            Bytes = $file.Length
            Sha256 = (Get-FileHash -Algorithm SHA256 -LiteralPath $file.FullName).Hash.ToLowerInvariant()
        }
    }
}

$signatureLines = @($items | Sort-Object Role, @{ Expression = { $_.File.Name } } | ForEach-Object { "$($_.Role)|$($_.Sha256)" })
$referenceSignature = Get-Sha256Text -Text ($signatureLines -join "`n")

$existingCaseReference = $null
foreach ($caseRecord in @($registry.evaluation_cases)) {
    $caseJsonPath = Join-Path $repositoryRoot (($caseRecord.path + '/case.json') -replace '/', '\')
    if (Test-Path -LiteralPath $caseJsonPath -PathType Leaf) {
        $existingCase = Get-Content -LiteralPath $caseJsonPath -Raw | ConvertFrom-Json
        if ($existingCase.reference_signature -eq $referenceSignature) {
            $existingCaseReference = "$($existingCase.case_id)@$($existingCase.version)"
            break
        }
    }
}

if ($existingCaseReference) {
    if (-not $PSCmdlet.ShouldProcess($LinkRunId, "Link existing case $existingCaseReference")) {
        Write-Output "WhatIf: would reuse $existingCaseReference and link it to $LinkRunId"
        return
    }
    Set-RunCaseLink -Registry $registry -RunId $LinkRunId -CaseReference $existingCaseReference
    $registry.updated_at = [DateTime]::Now.ToString('yyyy-MM-dd')
    $registry | ConvertTo-Json -Depth 60 | Set-Content -LiteralPath $registryPath -Encoding utf8
    Write-Output "Reused case: $existingCaseReference"
    if ($LinkRunId) { Write-Output "Linked run: $LinkRunId" }
    return
}

if ([string]::IsNullOrWhiteSpace($CaseId)) {
    $prefix = "CASE-$domain-$subject-"
    $numbers = @(
        $registry.evaluation_cases |
            ForEach-Object {
                if ($_.case_id -match ('^' + [regex]::Escape($prefix) + '(\d{3})$')) {
                    [int]$matches[1]
                }
            }
    )
    $next = if ($numbers.Count -eq 0) { 1 } else { ($numbers | Measure-Object -Maximum).Maximum + 1 }
    $CaseId = ('{0}{1:000}' -f $prefix, $next)
}

$caseReference = "$CaseId@$Version"
$targetPath = Join-Path $casesRoot "$CaseId\$Version"
if (Test-Path -LiteralPath $targetPath) {
    throw "Case target already exists and will not be overwritten: $targetPath"
}

if ([string]::IsNullOrWhiteSpace($Title)) {
    $Title = "Reference case for $promptId"
}

if (-not $PSCmdlet.ShouldProcess($targetPath, "Create $caseReference and link $LinkRunId")) {
    Write-Output "WhatIf: would create $caseReference with $($items.Count) reference image(s)"
    Write-Output "Roles: $($requiredRoles -join ', ')"
    if ($LinkRunId) { Write-Output "WhatIf: would link run $LinkRunId" }
    return
}

$referenceRoot = Join-Path $targetPath 'references'
foreach ($role in $requiredRoles) {
    New-Item -ItemType Directory -Path (Join-Path $referenceRoot $role) -Force | Out-Null
}

$roleRecords = [ordered]@{}
$contentHashes = [ordered]@{}
foreach ($role in $requiredRoles) {
    $roleRecords[$role] = @()
}

foreach ($item in $items) {
    $roleTarget = Join-Path $referenceRoot $item.Role
    $targetFile = Join-Path $roleTarget $item.File.Name
    Copy-Item -LiteralPath $item.File.FullName -Destination $targetFile
    $relativePath = "references/$($item.Role)/$($item.File.Name)"
    $roleRecords[$item.Role] += [PSCustomObject]@{
        path = $relativePath
        file_name = $item.File.Name
        width = $item.Width
        height = $item.Height
        bytes = $item.Bytes
        sha256 = $item.Sha256
    }
    $contentHashes[$relativePath] = "sha256:$($item.Sha256)"
}

$referenceBoardPath = Join-Path $targetPath 'reference-board.jpg'
New-ReferenceBoard -Items $items -Destination $referenceBoardPath

$case = [ordered]@{
    schema_version = 1
    case_id = $CaseId
    version = $Version
    status = 'released'
    title = $Title
    created_at = [DateTime]::Now.ToString('yyyy-MM-dd')
    prompt_family = $promptId
    domain = $domain.ToLowerInvariant()
    subject = $subject.ToLowerInvariant()
    reference_signature = $referenceSignature
    reference_roles = $roleRecords
    reference_board = 'reference-board.jpg'
    source_references = $resolvedReferences
    notes = 'Imported from a unified inbox package; original source files were copied and not deleted.'
    content_hashes = $contentHashes
}
$case | ConvertTo-Json -Depth 50 | Set-Content -LiteralPath (Join-Path $targetPath 'case.json') -Encoding utf8

$caseRecord = [PSCustomObject]@{
    case_id = $CaseId
    version = $Version
    status = 'released'
    title = $Title
    created_at = [DateTime]::Now.ToString('yyyy-MM-dd')
    prompt_family = $promptId
    reference_signature = $referenceSignature
    reference_count = $items.Count
    path = "evaluations/cases/$CaseId/$Version"
    reference_board = "evaluations/cases/$CaseId/$Version/reference-board.jpg"
}
$registry.evaluation_cases = @($registry.evaluation_cases) + $caseRecord
Set-RunCaseLink -Registry $registry -RunId $LinkRunId -CaseReference $caseReference
$registry.updated_at = [DateTime]::Now.ToString('yyyy-MM-dd')
$registry | ConvertTo-Json -Depth 60 | Set-Content -LiteralPath $registryPath -Encoding utf8

Write-Output "Created case: $caseReference"
Write-Output "Reference images: $($items.Count)"
if ($LinkRunId) { Write-Output "Linked run: $LinkRunId" }
Write-Output 'Source reference files were copied, not deleted.'
