[CmdletBinding()]
param(
    [string]$RepositoryRoot = (Split-Path -Parent $PSScriptRoot)
)

$ErrorActionPreference = 'Stop'
$errors = [System.Collections.Generic.List[string]]::new()
$warnings = [System.Collections.Generic.List[string]]::new()
$checks = 0

function Add-Check {
    $script:checks++
}

function Add-ValidationError {
    param([string]$Message)
    $script:errors.Add($Message)
}

function Add-ValidationWarning {
    param([string]$Message)
    $script:warnings.Add($Message)
}

function Resolve-RepositoryPath {
    param([string]$RelativePath)
    return Join-Path $RepositoryRoot ($RelativePath -replace '/', '\')
}

function Read-JsonFile {
    param([string]$Path)
    Add-Check
    if (-not (Test-Path -LiteralPath $Path -PathType Leaf)) {
        Add-ValidationError "Missing JSON file: $Path"
        return $null
    }
    try {
        return Get-Content -LiteralPath $Path -Raw | ConvertFrom-Json
    }
    catch {
        Add-ValidationError "Invalid JSON: $Path — $($_.Exception.Message)"
        return $null
    }
}

function Test-FileHash {
    param(
        [string]$Path,
        [string]$Expected
    )
    Add-Check
    if (-not (Test-Path -LiteralPath $Path -PathType Leaf)) {
        Add-ValidationError "Missing content file: $Path"
        return
    }
    if ([string]::IsNullOrWhiteSpace($Expected)) {
        Add-ValidationWarning "No content hash recorded for: $Path"
        return
    }
    if ($Expected -notmatch '^sha256:([0-9a-fA-F]{64})$') {
        Add-ValidationError "Invalid hash format for: $Path"
        return
    }
    $actual = (Get-FileHash -Algorithm SHA256 -LiteralPath $Path).Hash.ToLowerInvariant()
    if ($actual -ne $matches[1].ToLowerInvariant()) {
        Add-ValidationError "Content hash mismatch: $Path"
    }
}

$registryPath = Join-Path $RepositoryRoot 'registry.json'
$registry = Read-JsonFile -Path $registryPath

if ($null -ne $registry) {
    foreach ($family in @($registry.prompt_families)) {
        Add-Check
        if ($family.prompt_id -notmatch '^MP-[A-Z0-9]+(?:-[A-Z0-9]+)+-\d{3}$') {
            Add-ValidationError "Invalid prompt ID: $($family.prompt_id)"
        }

        $familyPath = Resolve-RepositoryPath -RelativePath $family.path
        Add-Check
        if (-not (Test-Path -LiteralPath $familyPath -PathType Container)) {
            Add-ValidationError "Missing prompt family path: $($family.path)"
            continue
        }

        foreach ($versionRecord in @($family.versions)) {
            $manifestPath = Resolve-RepositoryPath -RelativePath $versionRecord.manifest
            $manifest = Read-JsonFile -Path $manifestPath
            if ($null -eq $manifest) {
                continue
            }

            Add-Check
            if ($manifest.prompt_id -ne $family.prompt_id) {
                Add-ValidationError "Prompt ID mismatch in $manifestPath"
            }
            Add-Check
            if ($manifest.version -ne $versionRecord.version) {
                Add-ValidationError "Version mismatch in $manifestPath"
            }
            Add-Check
            if ($manifest.status -ne $versionRecord.status) {
                Add-ValidationError "Lifecycle status mismatch in $manifestPath"
            }

            $versionPath = Split-Path -Parent $manifestPath
            foreach ($language in @('zh-CN', 'en-US')) {
                Add-Check
                $fileName = $manifest.files.$language
                if ([string]::IsNullOrWhiteSpace($fileName)) {
                    Add-ValidationError "Missing $language file mapping in $manifestPath"
                    continue
                }
                $contentPath = Join-Path $versionPath $fileName
                $expectedHash = $manifest.content_hashes.$fileName
                if ($manifest.status -eq 'released') {
                    Test-FileHash -Path $contentPath -Expected $expectedHash
                }
                elseif (-not (Test-Path -LiteralPath $contentPath -PathType Leaf)) {
                    Add-ValidationError "Missing draft content file: $contentPath"
                }
            }
        }

        Add-Check
        if (-not (@($family.versions.version) -contains $family.latest_release)) {
            Add-ValidationError "latest_release is not registered for $($family.prompt_id): $($family.latest_release)"
        }
        Add-Check
        if (-not (@($family.versions.version) -contains $family.recommended_version)) {
            Add-ValidationError "recommended_version is not registered for $($family.prompt_id): $($family.recommended_version)"
        }
    }

    foreach ($case in @($registry.evaluation_cases)) {
        Add-Check
        if (-not (Test-Path -LiteralPath (Resolve-RepositoryPath $case.path))) {
            Add-ValidationError "Missing registered evaluation case path: $($case.path)"
        }
    }

    foreach ($run in @($registry.evaluation_runs)) {
        $runPath = Resolve-RepositoryPath $run.path
        Add-Check
        if (-not (Test-Path -LiteralPath $runPath -PathType Container)) {
            Add-ValidationError "Missing registered run path: $($run.path)"
            continue
        }
        [void](Read-JsonFile -Path (Join-Path $runPath 'run.json'))
    }

    foreach ($comparison in @($registry.comparisons)) {
        Add-Check
        if (-not (Test-Path -LiteralPath (Resolve-RepositoryPath $comparison.path))) {
            Add-ValidationError "Missing registered comparison path: $($comparison.path)"
        }
    }
}

$jsonFiles = Get-ChildItem -LiteralPath $RepositoryRoot -Recurse -Filter '*.json' -File |
    Where-Object { $_.FullName -notmatch '[\\/]inbox[\\/]' }
foreach ($jsonFile in $jsonFiles) {
    Add-Check
    try {
        Get-Content -LiteralPath $jsonFile.FullName -Raw | ConvertFrom-Json | Out-Null
    }
    catch {
        Add-ValidationError "Invalid JSON: $($jsonFile.FullName) — $($_.Exception.Message)"
    }
}

$attributesPath = Join-Path $RepositoryRoot '.gitattributes'
Add-Check
if (-not (Test-Path -LiteralPath $attributesPath -PathType Leaf)) {
    Add-ValidationError 'Missing .gitattributes.'
}
else {
    $attributes = Get-Content -LiteralPath $attributesPath -Raw
    foreach ($pattern in @('*.png', '*.jpg', '*.jpeg', '*.webp')) {
        Add-Check
        if ($attributes -notmatch [regex]::Escape("$pattern filter=lfs")) {
            Add-ValidationError "Git LFS pattern missing: $pattern"
        }
    }
}

Write-Output "Checks: $checks"
Write-Output "Warnings: $($warnings.Count)"
foreach ($warning in $warnings) {
    Write-Warning $warning
}
Write-Output "Errors: $($errors.Count)"
foreach ($validationError in $errors) {
    Write-Error $validationError -ErrorAction Continue
}

if ($errors.Count -gt 0) {
    exit 1
}

Write-Output 'Repository validation passed.'
exit 0
