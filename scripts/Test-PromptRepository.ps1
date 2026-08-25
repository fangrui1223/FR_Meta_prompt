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
        $releasedVersions = @($family.versions | Where-Object { $_.status -eq 'released' } | ForEach-Object { $_.version })
        if ([string]::IsNullOrWhiteSpace([string]$family.latest_release)) {
            if ($releasedVersions.Count -gt 0) {
                Add-ValidationError "latest_release is empty although released versions exist for $($family.prompt_id)"
            }
        }
        elseif (-not (@($family.versions.version) -contains $family.latest_release)) {
            Add-ValidationError "latest_release is not registered for $($family.prompt_id): $($family.latest_release)"
        }
        elseif (-not ($releasedVersions -contains $family.latest_release)) {
            Add-ValidationError "latest_release does not point to a released version for $($family.prompt_id): $($family.latest_release)"
        }

        Add-Check
        if (-not [string]::IsNullOrWhiteSpace([string]$family.recommended_version) -and
            -not (@($family.versions.version) -contains $family.recommended_version)) {
            Add-ValidationError "recommended_version is not registered for $($family.prompt_id): $($family.recommended_version)"
        }

        Add-Check
        if (-not [string]::IsNullOrWhiteSpace([string]$family.latest_draft) -and
            -not (@($family.versions.version) -contains $family.latest_draft)) {
            Add-ValidationError "latest_draft is not registered for $($family.prompt_id): $($family.latest_draft)"
        }
    }

    foreach ($case in @($registry.evaluation_cases)) {
        $casePath = Resolve-RepositoryPath $case.path
        Add-Check
        if (-not (Test-Path -LiteralPath $casePath -PathType Container)) {
            Add-ValidationError "Missing registered evaluation case path: $($case.path)"
            continue
        }
        $caseJson = Read-JsonFile -Path (Join-Path $casePath 'case.json')
        if ($null -eq $caseJson) {
            continue
        }
        Add-Check
        if ($caseJson.case_id -ne $case.case_id -or $caseJson.version -ne $case.version) {
            Add-ValidationError "Case identity mismatch in $($case.path)/case.json"
        }
        foreach ($role in @('identity', 'product', 'styling', 'style')) {
            $entries = @($caseJson.reference_roles.$role)
            Add-Check
            if ($entries.Count -eq 0) {
                Add-ValidationError "Case $($case.case_id) has no images for role: $role"
                continue
            }
            foreach ($entry in $entries) {
                $referencePath = Join-Path $casePath ($entry.path -replace '/', '\')
                Test-FileHash -Path $referencePath -Expected ("sha256:" + $entry.sha256)
            }
        }
        Add-Check
        if (-not (Test-Path -LiteralPath (Join-Path $casePath $caseJson.reference_board) -PathType Leaf)) {
            Add-ValidationError "Missing reference board for case: $($case.case_id)@$($case.version)"
        }
    }

    $registeredCaseReferences = @($registry.evaluation_cases | ForEach-Object { "$($_.case_id)@$($_.version)" })
    foreach ($run in @($registry.evaluation_runs)) {
        $runPath = Resolve-RepositoryPath $run.path
        Add-Check
        if (-not (Test-Path -LiteralPath $runPath -PathType Container)) {
            Add-ValidationError "Missing registered run path: $($run.path)"
            continue
        }
        $runJson = Read-JsonFile -Path (Join-Path $runPath 'run.json')
        if ($null -eq $runJson) {
            continue
        }
        Add-Check
        if ($runJson.run_id -ne $run.run_id) {
            Add-ValidationError "Run identity mismatch in $($run.path)/run.json"
        }
        if ($runJson.reference_evidence_status -eq 'linked') {
            Add-Check
            if (-not ($registeredCaseReferences -contains $runJson.case_reference)) {
                Add-ValidationError "Run $($run.run_id) links an unregistered case: $($runJson.case_reference)"
            }
            Add-Check
            if ($run.case_reference -ne $runJson.case_reference) {
                Add-ValidationError "Run case link differs between registry and run.json: $($run.run_id)"
            }
        }
        foreach ($shot in @($runJson.shot_contract.generated_shots)) {
            $entry = $runJson.shot_results.$shot
            $imagePath = Join-Path $runPath ($entry.image -replace '/', '\')
            Test-FileHash -Path $imagePath -Expected ("sha256:" + $entry.sha256)
        }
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
