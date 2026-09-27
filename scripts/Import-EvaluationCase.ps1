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
$defaultRequiredRoles = @('identity', 'product', 'styling', 'style')
$rolePrefixes = @{
    identity = '01-identity'
    product = '02-product'
    styling = '03-styling'
    style = '04-style'
}
$allowedExtensions = @('.png', '.jpg', '.jpeg', '.webp', '.avif', '.heic', '.tif', '.tiff', '.bmp')

function Write-JsonFile {
    param(
        [string]$Path,
        [object]$Value,
        [int]$Depth = 50
    )

    $json = $Value | ConvertTo-Json -Depth $Depth
    [IO.File]::WriteAllText($Path, $json + [Environment]::NewLine, [Text.UTF8Encoding]::new($false))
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

    $run = Get-Content -LiteralPath $runJsonPath -Raw -Encoding utf8 | ConvertFrom-Json
    if ($run.case_reference -and $run.case_reference -ne $CaseReference) {
        throw "Run $RunId is already linked to a different case: $($run.case_reference)"
    }
    $run.case_reference = $CaseReference
    $run.reference_evidence_status = 'linked'
    Write-JsonFile -Path $runJsonPath -Value $run -Depth 50

    $runRecord = @($Registry.evaluation_runs | Where-Object { $_.run_id -eq $RunId })
    if ($runRecord.Count -ne 1) {
        throw "Expected exactly one registry entry for $RunId, found $($runRecord.Count)."
    }
    $runRecord[0].case_reference = $CaseReference
    $runRecord[0].reference_evidence_status = 'linked'
}

$registry = Get-Content -LiteralPath $registryPath -Raw -Encoding utf8 | ConvertFrom-Json

if ([string]::IsNullOrWhiteSpace($PromptReference) -and $LinkRunId) {
    $runPath = Join-Path $repositoryRoot "evaluations\runs\$LinkRunId\run.json"
    if (-not (Test-Path -LiteralPath $runPath -PathType Leaf)) {
        throw "Run does not exist: $LinkRunId"
    }
    $PromptReference = (Get-Content -LiteralPath $runPath -Raw -Encoding utf8 | ConvertFrom-Json).prompt_reference
}

if ($PromptReference -notmatch '^(MP-([A-Z0-9]+)-([A-Z0-9]+(?:-[A-Z0-9]+)*)-(\d{3}))@(\d+\.\d+\.\d+(?:-[0-9A-Za-z.-]+)?)#(zh-CN|en-US)$') {
    throw "A valid prompt reference is required: $PromptReference"
}
$promptId = $matches[1]
$domain = $matches[2]
$subject = $matches[3]
$promptVersion = $matches[5]
$promptFamily = @($registry.prompt_families | Where-Object { $_.prompt_id -eq $promptId })
if ($promptFamily.Count -ne 1) {
    throw "Prompt family is not registered: $promptId"
}
$matchingVersion = @($promptFamily[0].versions | Where-Object { $_.version -eq $promptVersion })
if ($matchingVersion.Count -ne 1) {
    throw "Prompt version is not registered: $promptId@$promptVersion"
}
$promptManifestPath = Join-Path $repositoryRoot ($matchingVersion[0].manifest -replace '/', '\')
if (-not (Test-Path -LiteralPath $promptManifestPath -PathType Leaf)) {
    throw "Prompt manifest does not exist: $promptManifestPath"
}
$promptManifest = Get-Content -LiteralPath $promptManifestPath -Raw -Encoding utf8 | ConvertFrom-Json
$requiredRoles = $defaultRequiredRoles
$referenceCount = $null
$referenceSignatureVersion = 1
$roleManifestPath = Join-Path $resolvedReferences 'roles.json'
$roleManifest = $null
$roleDefinitions = [ordered]@{}
if ($promptManifest.input_contract.PSObject.Properties.Name -contains 'reference_count') {
    $referenceCount = [int]$promptManifest.input_contract.reference_count
    if ($referenceCount -lt 1) {
        Write-Warning "Prompt Manifest reference_count is not a positive intake default; explicit roles or the legacy role layout will determine this Case."
        $referenceCount = $null
    }
    # Explicit, user-confirmed roles are independent of the number of images.
    if ($null -ne $referenceCount -and -not (Test-Path -LiteralPath $roleManifestPath -PathType Leaf)) {
        switch ($referenceCount) {
            2 { $requiredRoles = @('identity', 'product') }
            4 { $requiredRoles = $defaultRequiredRoles }
            default { throw "This input contract requires references/roles.json with explicit roles. Use desktop intake to confirm each reference role." }
        }
    }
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

$roleManifestEntries = @()
if (Test-Path -LiteralPath $roleManifestPath -PathType Leaf) {
    $roleManifest = Get-Content -LiteralPath $roleManifestPath -Raw -Encoding utf8 | ConvertFrom-Json
    if ([int]$roleManifest.schema_version -ne 1) {
        throw 'references/roles.json must use schema_version 1.'
    }
    $roleManifestEntries = @($roleManifest.roles)
    if ($roleManifestEntries.Count -eq 0) {
        throw 'references/roles.json must define at least one role.'
    }
    $seenRoleIds = @{}
    foreach ($entry in $roleManifestEntries) {
        $roleId = [string]$entry.id
        if ($roleId -notmatch '^[a-z][a-z0-9-]{1,63}$') {
            throw "Invalid dynamic reference role ID: $roleId"
        }
        if ($seenRoleIds.ContainsKey($roleId)) {
            throw "Duplicate dynamic reference role ID: $roleId"
        }
        $seenRoleIds[$roleId] = $true
        $displayName = [string]$entry.display_name
        if ([string]::IsNullOrWhiteSpace($displayName) -or $displayName.Length -gt 80) {
            throw "Dynamic reference role '$roleId' must have a display name of 1-80 characters."
        }
        $roleDefinitions[$roleId] = [PSCustomObject]@{
            display_name = $displayName.Trim()
            description = [string]$entry.description
            required = if ($null -eq $entry.required) { $true } else { [bool]$entry.required }
        }
    }
    $requiredRoles = @($roleManifestEntries | ForEach-Object { [string]$_.id })
    $referenceSignatureVersion = 2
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
            Where-Object { $prefix -and $_.BaseName -match ('^' + [regex]::Escape($prefix) + '(?:[-_. ]|$)') } |
            Sort-Object Name
    )

    if ($directoryFiles.Count -gt 0 -and $flatFiles.Count -gt 0) {
        throw "Reference role '$role' is supplied both as a role directory and as flat prefixed files. Keep only one form."
    }

    $manifestRole = if ($roleManifest) { @($roleManifestEntries | Where-Object { [string]$_.id -eq $role })[0] } else { $null }
    $files = if ($manifestRole) {
        $manifestImages = @($manifestRole.images | Sort-Object { [int]$_.sequence })
        if ($manifestImages.Count -eq 0) {
            throw "Dynamic reference role '$role' must contain at least one image."
        }
        $seenSequences = @{}
        $manifestFiles = @()
        foreach ($imageEntry in $manifestImages) {
            $sequence = [int]$imageEntry.sequence
            $fileName = [string]$imageEntry.file_name
            if ($sequence -lt 1 -or $sequence -gt 9999 -or $seenSequences.ContainsKey($sequence)) {
                throw "Dynamic reference role '$role' has an invalid or duplicate sequence: $sequence"
            }
            if ([IO.Path]::GetFileName($fileName) -ne $fileName -or [string]::IsNullOrWhiteSpace($fileName)) {
                throw "Dynamic reference role '$role' contains an unsafe file name."
            }
            $seenSequences[$sequence] = $true
            $candidatePath = Join-Path $rolePath $fileName
            if (-not (Test-Path -LiteralPath $candidatePath -PathType Leaf)) {
                throw "Dynamic reference role '$role' image is missing: $fileName"
            }
            $file = Get-Item -LiteralPath $candidatePath
            if ($allowedExtensions -notcontains $file.Extension.ToLowerInvariant()) {
                throw "Dynamic reference role '$role' image format is unsupported: $fileName"
            }
            $file | Add-Member -NotePropertyName YuancipuSequence -NotePropertyValue $sequence
            $manifestFiles += $file
        }
        if ($directoryFiles.Count -ne $manifestFiles.Count) {
            throw "Dynamic reference role '$role' contains images not listed in roles.json."
        }
        $manifestFiles
    }
    elseif ($directoryFiles.Count -gt 0) { $directoryFiles } else { $flatFiles }
    if ($files.Count -eq 0) {
        throw "No supported images found for reference role '$role'. Use references/$role/ or files beginning with '$prefix'."
    }
    $legacySequence = 0
    foreach ($file in $files) {
        $legacySequence++
        $metadata = Get-ImageMetadata -Path $file.FullName
        $items += [PSCustomObject]@{
            Role = $role
            Sequence = if ($file.PSObject.Properties.Name -contains 'YuancipuSequence') { [int]$file.YuancipuSequence } else { $legacySequence }
            File = $file
            Width = $metadata.Width
            Height = $metadata.Height
            Bytes = $file.Length
            Sha256 = Get-Sha256File -Path $file.FullName
        }
    }
}

if ($null -ne $referenceCount -and $items.Count -ne $referenceCount) {
    if ($null -ne $roleManifest) {
        Write-Warning "Reference count differs from the selected version: configured $referenceCount, received $($items.Count). Explicit roles.json is authoritative for this intake."
    }
    else {
        throw "Reference count does not match the selected version and no explicit roles.json resolves the difference: expected $referenceCount, received $($items.Count)."
    }
}

$signatureLines = if ($referenceSignatureVersion -eq 2) {
    @($items | Sort-Object Role, Sequence | ForEach-Object { 'v2|{0}|{1:0000}|{2}' -f $_.Role, $_.Sequence, $_.Sha256 })
}
else {
    @($items | Sort-Object Role, @{ Expression = { $_.File.Name } } | ForEach-Object { "$($_.Role)|$($_.Sha256)" })
}
$referenceSignature = Get-Sha256Text -Text ($signatureLines -join "`n")

$existingCaseReference = $null
foreach ($caseRecord in @($registry.evaluation_cases)) {
    $caseJsonPath = Join-Path $repositoryRoot (($caseRecord.path + '/case.json') -replace '/', '\')
    if (Test-Path -LiteralPath $caseJsonPath -PathType Leaf) {
        $existingCase = Get-Content -LiteralPath $caseJsonPath -Raw -Encoding utf8 | ConvertFrom-Json
        if ($existingCase.prompt_family -eq $promptId -and $existingCase.reference_signature -eq $referenceSignature) {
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
    Write-JsonFile -Path $registryPath -Value $registry -Depth 60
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
        sequence = $item.Sequence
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
    schema_version = if ($referenceSignatureVersion -eq 2) { 2 } else { 1 }
    case_id = $CaseId
    version = $Version
    status = 'released'
    title = $Title
    created_at = [DateTime]::Now.ToString('yyyy-MM-dd')
    prompt_family = $promptId
    domain = $domain.ToLowerInvariant()
    subject = $subject.ToLowerInvariant()
    reference_signature_version = $referenceSignatureVersion
    reference_signature = $referenceSignature
    required_reference_roles = $requiredRoles
    reference_roles = $roleRecords
    reference_board = 'reference-board.jpg'
    source_references = $resolvedReferences
    notes = 'Imported from a unified inbox package; original source files were copied and not deleted.'
    content_hashes = $contentHashes
}
if ($referenceSignatureVersion -eq 2) {
    $case['reference_role_definitions'] = $roleDefinitions
}
Write-JsonFile -Path (Join-Path $targetPath 'case.json') -Value $case -Depth 50

$caseRecord = [PSCustomObject]@{
    case_id = $CaseId
    version = $Version
    status = 'released'
    title = $Title
    created_at = [DateTime]::Now.ToString('yyyy-MM-dd')
    prompt_family = $promptId
    reference_signature_version = $referenceSignatureVersion
    reference_signature = $referenceSignature
    reference_count = $items.Count
    path = "evaluations/cases/$CaseId/$Version"
    reference_board = "evaluations/cases/$CaseId/$Version/reference-board.jpg"
}
$registry.evaluation_cases = @($registry.evaluation_cases) + $caseRecord
Set-RunCaseLink -Registry $registry -RunId $LinkRunId -CaseReference $caseReference
$registry.updated_at = [DateTime]::Now.ToString('yyyy-MM-dd')
Write-JsonFile -Path $registryPath -Value $registry -Depth 60

Write-Output "Created case: $caseReference"
Write-Output "Reference images: $($items.Count)"
if ($LinkRunId) { Write-Output "Linked run: $LinkRunId" }
Write-Output 'Source reference files were copied, not deleted.'
