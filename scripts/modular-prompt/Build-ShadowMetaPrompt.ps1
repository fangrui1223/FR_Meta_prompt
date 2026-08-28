[CmdletBinding(SupportsShouldProcess = $true)]
param(
    [Parameter(Mandatory = $true)]
    [ValidatePattern("^MP-[A-Z0-9]+(?:-[A-Z0-9]+)+-[0-9]{3}$")]
    [string]$PromptId,

    [Parameter(Mandatory = $true)]
    [ValidatePattern("^(0|[1-9][0-9]*)\.(0|[1-9][0-9]*)\.(0|[1-9][0-9]*)$")]
    [string]$Version,

    [Parameter(Mandatory = $true)]
    [ValidatePattern("^BUILD-[0-9]{8}-[0-9]{3}$")]
    [string]$BuildId,

    [string]$RepositoryRoot = (Split-Path -Parent (Split-Path -Parent $PSScriptRoot)),

    [switch]$WriteReport
)

$ErrorActionPreference = "Stop"
$repositoryFull = (Resolve-Path -LiteralPath $RepositoryRoot).Path

function Get-PropertyValue {
    param([object]$Object, [string]$Name)
    if ($null -eq $Object) { return $null }
    $property = $Object.PSObject.Properties[$Name]
    if ($null -eq $property) { return $null }
    return $property.Value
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

function Get-FileSha256 {
    param([string]$Path)
    return "sha256:$((Get-FileHash -LiteralPath $Path -Algorithm SHA256).Hash.ToLowerInvariant())"
}

function Resolve-ContainedPath {
    param([string]$BaseDirectory, [string]$RelativePath, [string]$Context)
    if ([string]::IsNullOrWhiteSpace($RelativePath) -or [IO.Path]::IsPathRooted($RelativePath) -or $RelativePath.Contains("\") -or $RelativePath.Split("/") -contains "..") {
        throw "Unsafe repository path in $($Context): $RelativePath"
    }
    $baseFull = [IO.Path]::GetFullPath($BaseDirectory).TrimEnd("\")
    $candidate = [IO.Path]::GetFullPath((Join-Path $baseFull ($RelativePath -replace "/", "\")))
    if (-not $candidate.StartsWith($baseFull + [IO.Path]::DirectorySeparatorChar, [StringComparison]::OrdinalIgnoreCase)) {
        throw "Resolved path escaped $Context."
    }
    return $candidate
}

$registryPath = Join-Path $repositoryFull "registry.json"
$registry = Get-Content -LiteralPath $registryPath -Raw -Encoding UTF8 | ConvertFrom-Json
$family = @($registry.prompt_families | Where-Object { $_.prompt_id -eq $PromptId })
if ($family.Count -ne 1) { throw "Prompt family is not uniquely registered: $PromptId" }
$versionRecord = @($family[0].versions | Where-Object { $_.version -eq $Version })
if ($versionRecord.Count -ne 1) { throw "Prompt version is not uniquely registered: $PromptId@$Version" }

$versionDirectory = Join-Path $repositoryFull ($versionRecord[0].path -replace "/", "\")
$manifestPath = Join-Path $versionDirectory "manifest.json"
$manifest = Get-Content -LiteralPath $manifestPath -Raw -Encoding UTF8 | ConvertFrom-Json
if ([string]$manifest.prompt_id -ne $PromptId -or [string]$manifest.version -ne $Version) { throw "Manifest identity mismatch." }
if ($WriteReport -and [string]$manifest.status -eq "released") { throw "Cannot write a build report into a released Prompt version." }

$sourceDirectory = Join-Path $versionDirectory "source"
$assemblyPath = Join-Path $sourceDirectory "assembly.json"
$moduleMapPath = Join-Path $sourceDirectory "module-map.json"
$assembly = Get-Content -LiteralPath $assemblyPath -Raw -Encoding UTF8 | ConvertFrom-Json
$moduleMap = Get-Content -LiteralPath $moduleMapPath -Raw -Encoding UTF8 | ConvertFrom-Json
if ([string]$assembly.prompt_id -ne $PromptId -or [string]$assembly.version -ne $Version -or [string]$assembly.modular_state -ne "shadow") {
    throw "Assembly must identify the requested Prompt in shadow state."
}

$blockers = [System.Collections.Generic.List[string]]::new()
$warnings = [System.Collections.Generic.List[string]]::new()
foreach ($knownBlocker in @($moduleMap.known_blockers)) {
    $blockers.Add("$($knownBlocker.id): $($knownBlocker.message)")
}
$warnings.Add("EOL-BASELINE-01: mixed LF/CRLF byte layout is preserved intentionally.")

$inputHashes = [ordered]@{}
$inputHashes["source/assembly.json"] = Get-FileSha256 -Path $assemblyPath
$inputHashes["source/module-map.json"] = Get-FileSha256 -Path $moduleMapPath
$resourceLockPath = Join-Path $sourceDirectory "resource-lock.json"
if (Test-Path -LiteralPath $resourceLockPath -PathType Leaf) {
    $inputHashes["source/resource-lock.json"] = Get-FileSha256 -Path $resourceLockPath
}
else {
    $blockers.Add("RESOURCE-LOCK-01: source/resource-lock.json does not exist.")
}

$built = [ordered]@{}
$allExact = $true
$directEditDetected = $false
$cardIdsByLanguage = @{}
foreach ($language in @("zh-CN", "en-US")) {
    $modulePaths = @((Get-PropertyValue -Object $assembly.ordered_modules -Name $language))
    if ($modulePaths.Count -ne 8 -or @($modulePaths | Sort-Object -Unique).Count -ne $modulePaths.Count) {
        throw "Expected eight unique ordered modules for $language."
    }
    $stream = [IO.MemoryStream]::new()
    try {
        foreach ($moduleRelativePath in $modulePaths) {
            $modulePath = Resolve-ContainedPath -BaseDirectory $versionDirectory -RelativePath ([string]$moduleRelativePath) -Context "$language module"
            if (-not (Test-Path -LiteralPath $modulePath -PathType Leaf)) { throw "Missing module: $modulePath" }
            $moduleBytes = [IO.File]::ReadAllBytes($modulePath)
            $moduleHash = Get-BytesSha256 -Bytes $moduleBytes
            $inputHashes[[string]$moduleRelativePath] = $moduleHash
            $mapEntry = @($moduleMap.modules | Where-Object { $_.name -eq [IO.Path]::GetFileName($modulePath) })
            if ($mapEntry.Count -ne 1) { throw "Module map entry is not unique: $moduleRelativePath" }
            $languageMap = Get-PropertyValue -Object $mapEntry[0] -Name $language
            if ([long]$languageMap.byte_length -ne $moduleBytes.Length -or [string]$languageMap.sha256 -ne $moduleHash) {
                throw "Module bytes differ from module-map.json: $moduleRelativePath"
            }
            $stream.Write($moduleBytes, 0, $moduleBytes.Length)
        }
        $builtBytes = $stream.ToArray()
    }
    finally {
        $stream.Dispose()
    }

    $builtHash = Get-BytesSha256 -Bytes $builtBytes
    $expectedHash = [string](Get-PropertyValue -Object $assembly.baseline_hashes -Name $language)
    $promptPath = Join-Path $versionDirectory "prompt.$language.md"
    $promptBytes = [IO.File]::ReadAllBytes($promptPath)
    $promptHash = Get-BytesSha256 -Bytes $promptBytes
    $manifestHash = [string](Get-PropertyValue -Object $manifest.content_hashes -Name "prompt.$language.md")
    $byteEqual = $builtBytes.Length -eq $promptBytes.Length
    if ($byteEqual) {
        for ($index = 0; $index -lt $builtBytes.Length; $index++) {
            if ($builtBytes[$index] -ne $promptBytes[$index]) { $byteEqual = $false; break }
        }
    }
    if (-not $byteEqual -or $builtHash -ne $expectedHash) { $allExact = $false }
    if ($promptHash -ne $manifestHash -or $promptHash -ne $expectedHash) { $directEditDetected = $true }

    $text = [Text.Encoding]::UTF8.GetString($builtBytes)
    $pIds = @([regex]::Matches($text, "(?m)^### P([0-9]{2})") | ForEach-Object { "P$($_.Groups[1].Value)" })
    $bIds = @([regex]::Matches($text, "(?m)^### B([0-9]{2})") | ForEach-Object { "B$($_.Groups[1].Value)" })
    $cardIdsByLanguage[$language] = @($pIds + $bIds)
    if ($pIds.Count -ne 33 -or $bIds.Count -ne 8 -or @($cardIdsByLanguage[$language] | Sort-Object -Unique).Count -ne 41) {
        $blockers.Add("ACTION-CARDS-$($language): expected 33 P cards and 8 B cards.")
    }

    $artifactRelativePath = ".fr-meta-prompt/yuancipu/builds/$PromptId/$Version/$BuildId/prompt.$language.md"
    $built[$language] = [pscustomobject]@{
        bytes = $builtBytes
        relative_path = $artifactRelativePath
        byte_length = $builtBytes.Length
        sha256 = $builtHash
        baseline_sha256 = $expectedHash
        byte_equal = $byteEqual
    }
}

if (($cardIdsByLanguage["zh-CN"] -join ",") -ne ($cardIdsByLanguage["en-US"] -join ",")) {
    $blockers.Add("BILINGUAL-CARDS-01: Chinese and English action-card ID order differs.")
}
if (-not $allExact) { $blockers.Add("BASELINE-01: rebuilt output is not byte-equal to the frozen bilingual baseline.") }
if ($directEditDetected) { $blockers.Add("DIRECT-EDIT-01: a complete Prompt differs from its manifest or assembly baseline.") }

$buildParent = Join-Path $repositoryFull ".fr-meta-prompt\yuancipu\builds\$PromptId\$Version"
$buildDirectory = Join-Path $buildParent $BuildId
if (Test-Path -LiteralPath $buildDirectory) { throw "Build ID already exists: $buildDirectory" }
if ($PSCmdlet.ShouldProcess($buildDirectory, "Write ignored shadow build outputs")) {
    [IO.Directory]::CreateDirectory($buildParent) | Out-Null
    $temporaryDirectory = Join-Path $buildParent (".$BuildId.tmp." + [Guid]::NewGuid().ToString("N"))
    [IO.Directory]::CreateDirectory($temporaryDirectory) | Out-Null
    foreach ($language in @("zh-CN", "en-US")) {
        [IO.File]::WriteAllBytes((Join-Path $temporaryDirectory "prompt.$language.md"), $built[$language].bytes)
    }
    Move-Item -LiteralPath $temporaryDirectory -Destination $buildDirectory
}

$baselineState = if ($allExact) { "exact" } else { "mismatch" }
$validationState = if (-not $allExact -or $directEditDetected) { "failed" } elseif ($blockers.Count -gt 0) { "blocked" } else { "passed" }
$report = [ordered]@{
    "`$schema" = "../../../../../schemas/yuancipu/modular-resources/generated-artifacts.schema.json"
    schema_version = 1
    resource_type = "generated_artifacts"
    build_id = $BuildId
    prompt_id = $PromptId
    version = $Version
    builder_version = "1.0.0"
    input_hashes = $inputHashes
    artifacts = [ordered]@{
        "zh-CN" = [ordered]@{ path = $built["zh-CN"].relative_path; byte_length = $built["zh-CN"].byte_length; sha256 = $built["zh-CN"].sha256 }
        "en-US" = [ordered]@{ path = $built["en-US"].relative_path; byte_length = $built["en-US"].byte_length; sha256 = $built["en-US"].sha256 }
    }
    generated_at = (Get-Date).ToString("o")
    validation_state = $validationState
    direct_edit_detected = $directEditDetected
    baseline_comparison = [ordered]@{
        mode = "byte_equal"
        state = $baselineState
        expected_hashes = [ordered]@{ "zh-CN" = $built["zh-CN"].baseline_sha256; "en-US" = $built["en-US"].baseline_sha256 }
        actual_hashes = [ordered]@{ "zh-CN" = $built["zh-CN"].sha256; "en-US" = $built["en-US"].sha256 }
    }
    blockers = @($blockers)
    warnings = @($warnings)
}

$reportJson = ($report | ConvertTo-Json -Depth 12).Replace("`r`n", "`n") + "`n"
if ($WriteReport) {
    $reportPath = Join-Path $sourceDirectory "generated-artifacts.json"
    if ($PSCmdlet.ShouldProcess($reportPath, "Write shadow build report")) {
        $temporaryReport = "$reportPath.tmp.$([Guid]::NewGuid().ToString('N'))"
        $backupReport = "$reportPath.bak.$([Guid]::NewGuid().ToString('N'))"
        try {
            [IO.File]::WriteAllText($temporaryReport, $reportJson, [Text.UTF8Encoding]::new($false))
            if (Test-Path -LiteralPath $reportPath -PathType Leaf) {
                [IO.File]::Replace($temporaryReport, $reportPath, $backupReport, $true)
            }
            else {
                Move-Item -LiteralPath $temporaryReport -Destination $reportPath
            }
        }
        finally {
            if (Test-Path -LiteralPath $temporaryReport -PathType Leaf) {
                Remove-Item -LiteralPath $temporaryReport -Force
            }
            if (Test-Path -LiteralPath $backupReport -PathType Leaf) {
                Remove-Item -LiteralPath $backupReport -Force
            }
        }
    }
}

Write-Output $reportJson
