[CmdletBinding(SupportsShouldProcess = $true)]
param(
    [Parameter(Mandatory = $true)]
    [ValidatePattern("^MP-[A-Z0-9]+(?:-[A-Z0-9]+)+-[0-9]{3}$")]
    [string]$PromptId,

    [Parameter(Mandatory = $true)]
    [ValidatePattern("^(0|[1-9][0-9]*)\.(0|[1-9][0-9]*)\.(0|[1-9][0-9]*)$")]
    [string]$Version,

    [string]$RepositoryRoot = (Split-Path -Parent (Split-Path -Parent $PSScriptRoot)),

    [switch]$Force
)

$ErrorActionPreference = "Stop"
$repositoryFull = (Resolve-Path -LiteralPath $RepositoryRoot).Path
$registryPath = Join-Path $repositoryFull "registry.json"
$registry = Get-Content -LiteralPath $registryPath -Raw -Encoding UTF8 | ConvertFrom-Json
$family = @($registry.prompt_families | Where-Object { $_.prompt_id -eq $PromptId })
if ($family.Count -ne 1) {
    throw "Prompt family is not uniquely registered: $PromptId"
}
$versionRecord = @($family[0].versions | Where-Object { $_.version -eq $Version })
if ($versionRecord.Count -ne 1) {
    throw "Prompt version is not uniquely registered: $PromptId@$Version"
}

$versionDirectory = Join-Path $repositoryFull ($versionRecord[0].path -replace "/", "\")
$promptsRoot = [IO.Path]::GetFullPath((Join-Path $repositoryFull "prompts")).TrimEnd("\")
$versionFull = [IO.Path]::GetFullPath($versionDirectory)
if (-not $versionFull.StartsWith($promptsRoot + [IO.Path]::DirectorySeparatorChar, [StringComparison]::OrdinalIgnoreCase)) {
    throw "Resolved version directory escaped prompts root: $versionFull"
}

$manifestPath = Join-Path $versionFull "manifest.json"
$manifest = Get-Content -LiteralPath $manifestPath -Raw -Encoding UTF8 | ConvertFrom-Json
if ([string]$manifest.prompt_id -ne $PromptId -or [string]$manifest.version -ne $Version) {
    throw "Manifest identity differs from requested Prompt version."
}

$moduleDefinitions = @(
    [pscustomobject]@{ Name = "10-task-and-input.md"; StartLine = 1; EndLine = 19 },
    [pscustomobject]@{ Name = "20-priority.md"; StartLine = 20; EndLine = 34 },
    [pscustomobject]@{ Name = "30-locks.md"; StartLine = 35; EndLine = 62 },
    [pscustomobject]@{ Name = "40-rotation-and-shot-duties.md"; StartLine = 63; EndLine = 90 },
    [pscustomobject]@{ Name = "50-action-selection-and-compatibility.md"; StartLine = 91; EndLine = 119 },
    [pscustomobject]@{ Name = "60-action-cards.md"; StartLine = 120; EndLine = 288 },
    [pscustomobject]@{ Name = "70-shot-camera-and-realism.md"; StartLine = 289; EndLine = 328 },
    [pscustomobject]@{ Name = "80-output-and-preflight.md"; StartLine = 329; EndLine = 389 }
)

function Get-FileSha256 {
    param([string]$Path)
    return "sha256:$((Get-FileHash -LiteralPath $Path -Algorithm SHA256).Hash.ToLowerInvariant())"
}

function Get-BytesSha256 {
    param([byte[]]$Bytes)
    $sha = [Security.Cryptography.SHA256]::Create()
    try {
        return "sha256:$(([BitConverter]::ToString($sha.ComputeHash($Bytes))).Replace('-', '').ToLowerInvariant())"
    }
    finally {
        $sha.Dispose()
    }
}

function Split-BytesByLineRange {
    param(
        [byte[]]$Bytes,
        [object[]]$Definitions,
        [string]$Context
    )
    $lineStarts = [System.Collections.Generic.List[int]]::new()
    $lineStarts.Add(0)
    for ($index = 0; $index -lt $Bytes.Length; $index++) {
        if ($Bytes[$index] -eq 10) { $lineStarts.Add($index + 1) }
    }
    if ($lineStarts.Count -ne 390 -or $lineStarts[$lineStarts.Count - 1] -ne $Bytes.Length) {
        throw "$Context must contain exactly 389 newline-terminated lines; found $($lineStarts.Count - 1)."
    }

    $parts = [System.Collections.Generic.List[object]]::new()
    foreach ($definition in $Definitions) {
        $startOffset = $lineStarts[$definition.StartLine - 1]
        $endOffset = $lineStarts[$definition.EndLine]
        $length = $endOffset - $startOffset
        if ($length -le 0) { throw "Invalid line range for $($definition.Name) in $Context." }
        $partBytes = [byte[]]::new($length)
        [Array]::Copy($Bytes, $startOffset, $partBytes, 0, $length)
        $parts.Add([pscustomobject]@{ Definition = $definition; Bytes = $partBytes })
    }

    $reconstructed = [IO.MemoryStream]::new()
    try {
        foreach ($part in $parts) { $reconstructed.Write($part.Bytes, 0, $part.Bytes.Length) }
        $rebuiltBytes = $reconstructed.ToArray()
    }
    finally {
        $reconstructed.Dispose()
    }
    if ($rebuiltBytes.Length -ne $Bytes.Length) { throw "Reconstructed byte length differs for $Context." }
    for ($index = 0; $index -lt $Bytes.Length; $index++) {
        if ($rebuiltBytes[$index] -ne $Bytes[$index]) { throw "Reconstructed bytes differ at offset $index for $Context." }
    }
    return $parts
}

$sourceRoot = Join-Path $versionFull "source"
if ((Test-Path -LiteralPath $sourceRoot) -and -not $Force) {
    throw "Shadow source directory already exists; use -Force only after reviewing its contents: $sourceRoot"
}

$languageResults = [System.Collections.Generic.List[object]]::new()
foreach ($language in @("zh-CN", "en-US")) {
    $promptPath = Join-Path $versionFull "prompt.$language.md"
    if (-not (Test-Path -LiteralPath $promptPath -PathType Leaf)) { throw "Missing Prompt file: $promptPath" }
    $actualHash = Get-FileSha256 -Path $promptPath
    $manifestHash = [string]$manifest.content_hashes."prompt.$language.md"
    if ($actualHash -ne $manifestHash) { throw "Prompt hash differs from manifest for $language." }

    $promptBytes = [IO.File]::ReadAllBytes($promptPath)
    $parts = Split-BytesByLineRange -Bytes $promptBytes -Definitions $moduleDefinitions -Context $promptPath
    $languageDirectory = Join-Path $sourceRoot "modules\$language"
    if ($PSCmdlet.ShouldProcess($languageDirectory, "Create byte-preserving shadow modules")) {
        [IO.Directory]::CreateDirectory($languageDirectory) | Out-Null
        foreach ($part in $parts) {
            $modulePath = Join-Path $languageDirectory $part.Definition.Name
            [IO.File]::WriteAllBytes($modulePath, $part.Bytes)
        }
    }

    $languageResults.Add([pscustomobject]@{
        language = $language
        source_path = $promptPath.Substring($repositoryFull.Length + 1).Replace("\", "/")
        source_bytes = $promptBytes.Length
        source_sha256 = $actualHash
        module_count = $parts.Count
        modules = @($parts | ForEach-Object {
            [pscustomobject]@{
                path = "source/modules/$language/$($_.Definition.Name)"
                start_line = $_.Definition.StartLine
                end_line = $_.Definition.EndLine
                byte_length = $_.Bytes.Length
                sha256 = Get-BytesSha256 -Bytes $_.Bytes
            }
        })
    })
}

$result = [pscustomobject]@{
    prompt_reference = "$PromptId@$Version#source"
    modular_state = "shadow"
    source_directory = $sourceRoot.Substring($repositoryFull.Length + 1).Replace("\", "/")
    languages = $languageResults
    byte_reconstruction = "exact"
}
$result | ConvertTo-Json -Depth 8
