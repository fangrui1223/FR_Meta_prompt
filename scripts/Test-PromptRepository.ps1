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
        return Get-Content -LiteralPath $Path -Raw -Encoding utf8 | ConvertFrom-Json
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
    $actual = Get-Sha256File -Path $Path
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
            $contentType = if ($manifest.PSObject.Properties.Name -contains 'content_type') { [string]$manifest.content_type } else { 'prompt' }
            Add-Check
            if (@('prompt', 'skill') -notcontains $contentType) {
                Add-ValidationError "Unsupported content_type in $manifestPath`: $contentType"
                continue
            }
            if ($contentType -eq 'prompt') {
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
            else {
                Add-Check
                if ([string]$versionRecord.content_type -ne 'skill') {
                    Add-ValidationError "Skill registry record must declare content_type skill: $($family.prompt_id)@$($versionRecord.version)"
                }
                $skillFiles = @(
                    [string]$manifest.package.entrypoint,
                    [string]$manifest.package.review_file,
                    [string]$manifest.package.source_prompt_files.'zh-CN',
                    [string]$manifest.package.source_prompt_files.'en-US'
                )
                foreach ($fileName in $skillFiles) {
                    Add-Check
                    if ([string]::IsNullOrWhiteSpace($fileName) -or [IO.Path]::IsPathRooted($fileName) -or $fileName -match '(^|/)\.\.(/|$)' -or $fileName.Contains('\')) {
                        Add-ValidationError "Invalid Skill package path in $manifestPath`: $fileName"
                        continue
                    }
                    $contentPath = Join-Path $versionPath ($fileName -replace '/', '\')
                    if ($manifest.status -eq 'released') {
                        Test-FileHash -Path $contentPath -Expected ([string]$manifest.content_hashes.$fileName)
                    }
                    elseif (-not (Test-Path -LiteralPath $contentPath -PathType Leaf)) {
                        Add-ValidationError "Missing draft Skill file: $contentPath"
                    }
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
        $requiredReferenceRoles = if ($caseJson.PSObject.Properties.Name -contains 'required_reference_roles') {
            @($caseJson.required_reference_roles)
        }
        else {
            @('identity', 'product', 'styling', 'style')
        }
        Add-Check
        if ($requiredReferenceRoles.Count -eq 0) {
            Add-ValidationError "Case $($case.case_id) has no required reference roles."
        }
        foreach ($role in $requiredReferenceRoles) {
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
    $registeredRunIds = @($registry.evaluation_runs.run_id)
    $runDocuments = @{}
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
        $runDocuments[$run.run_id] = $runJson
        Add-Check
        if ($runJson.run_id -ne $run.run_id) {
            Add-ValidationError "Run identity mismatch in $($run.path)/run.json"
        }
        if ($runJson.execution_reference) {
            $artifact = $runJson.execution_artifact
            Add-Check
            if ($runJson.execution_reference -notmatch '^EXP-[A-Za-z0-9-]+@REV-[A-Za-z0-9-]+$' -or
                $artifact.reference -ne $runJson.execution_reference -or
                $artifact.reference -ne "$($artifact.experiment_id)@$($artifact.revision_id)" -or
                $run.execution_reference -ne $runJson.execution_reference) {
                Add-ValidationError "Invalid execution snapshot identity: $($run.run_id)"
            }
            $expectedArtifactPath = "evaluations/experiments/$($artifact.experiment_id)/revisions/$($artifact.revision_id)"
            Add-Check
            if ($artifact.path -ne $expectedArtifactPath -or $artifact.path -match '(^|/)\.\.(/|$)') {
                Add-ValidationError "Invalid execution snapshot path: $($run.run_id)"
            }
            else {
                foreach ($language in @('zh-CN','en-US')) {
                    $filename = "prompt.$language.md"
                    Add-Check
                    if ($artifact.files.$language -ne $filename -or !$artifact.content_hashes.$filename) {
                        Add-ValidationError "Execution snapshot language/hash missing: $($run.run_id) $language"
                    }
                    else { Test-FileHash -Path (Resolve-RepositoryPath "$expectedArtifactPath/$filename") -Expected $artifact.content_hashes.$filename }
                }
                if ($artifact.resource_snapshot) {
                    Add-Check
                    if ($artifact.resource_snapshot -ne 'resource-snapshot.json') {
                        Add-ValidationError "Invalid resource snapshot filename: $($run.run_id)"
                    }
                    else { $null = Read-JsonFile -Path (Resolve-RepositoryPath "$expectedArtifactPath/resource-snapshot.json") }
                }
            }
            Add-Check
            if ($runJson.primary_prompt_reference -ne $run.primary_prompt_reference -or
                $runJson.primary_prompt_reference -notmatch '^([^@#]+)@([0-9]+\.[0-9]+\.[0-9]+)#(zh-CN|en-US)$') {
                Add-ValidationError "Invalid primary prompt association: $($run.run_id)"
            }
            else {
                $primaryId = $matches[1]; $primaryVersion = $matches[2]; $primaryLanguage = $matches[3]
                $primaryFamily = @($registry.prompt_families | Where-Object {$_.prompt_id -eq $primaryId})
                $primaryEntry = @($primaryFamily.versions | Where-Object {$_.version -eq $primaryVersion})
                Add-Check
                if ($primaryEntry.Count -ne 1) { Add-ValidationError "Unregistered primary prompt: $($run.run_id)" }
                elseif ($runJson.prompt_reference) {
                    Add-Check
                    if ($runJson.prompt_reference -ne $runJson.primary_prompt_reference) { Add-ValidationError "Tested prompt differs from retained primary: $($run.run_id)" }
                    else { Test-FileHash -Path (Resolve-RepositoryPath "$($primaryEntry[0].path)/prompt.$primaryLanguage.md") -Expected $artifact.content_hashes."prompt.$primaryLanguage.md" }
                }
            }
            $archiveEntry = @($registry.experiments | Where-Object {$_.experiment_id -eq $artifact.experiment_id})
            Add-Check
            if ($archiveEntry.Count -ne 1) { Add-ValidationError "Unregistered retained experiment: $($run.run_id)" }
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

    foreach ($experiment in @($registry.experiments)) {
        if ($null -eq $experiment) { continue }
        Add-Check
        if ($experiment.experiment_id -notmatch '^EXP-[A-Za-z0-9-]+$' -or $experiment.path -ne "evaluations/experiments/$($experiment.experiment_id)") {
            Add-ValidationError "Invalid retained experiment identity/path: $($experiment.experiment_id)"
            continue
        }
        $archive = Read-JsonFile -Path (Resolve-RepositoryPath "$($experiment.path)/index.json")
        if ($null -eq $archive) { continue }
        Add-Check
        if ($archive.experiment_id -ne $experiment.experiment_id -or $archive.primary_prompt_reference -ne $experiment.primary_prompt_reference) {
            Add-ValidationError "Retained experiment index mismatch: $($experiment.experiment_id)"
        }
        foreach ($batch in @($archive.batches)) {
            foreach ($runId in @($batch.run_ids)) {
                Add-Check
                if (!$runDocuments.ContainsKey($runId) -or $runDocuments[$runId].execution_reference -ne $batch.execution_reference) {
                    Add-ValidationError "Retained batch Run source mismatch: $($experiment.experiment_id) $runId"
                }
            }
        }
    }

    foreach ($comparison in @($registry.comparisons)) {
        $comparisonPath = Resolve-RepositoryPath $comparison.path
        Add-Check
        if (-not (Test-Path -LiteralPath $comparisonPath -PathType Container)) {
            Add-ValidationError "Missing registered comparison path: $($comparison.path)"
            continue
        }
        $comparisonJson = Read-JsonFile -Path (Join-Path $comparisonPath 'comparison.json')
        if ($null -eq $comparisonJson) { continue }
        Add-Check
        if ([string]$comparisonJson.comparison_id -ne [string]$comparison.comparison_id) {
            Add-ValidationError "Comparison identity mismatch in $($comparison.path)/comparison.json"
        }
        $comparisonRunIds = if ([int]$comparisonJson.schema_version -eq 2) {
            @([string]$comparisonJson.runs.a.run_id, [string]$comparisonJson.runs.b.run_id)
        }
        else {
            @($comparisonJson.run_ids)
        }
        Add-Check
        if ($comparisonRunIds.Count -ne 2 -or $comparisonRunIds[0] -eq $comparisonRunIds[1]) {
            Add-ValidationError "Comparison must identify two distinct Runs: $($comparison.comparison_id)"
            continue
        }
        foreach ($runId in $comparisonRunIds) {
            Add-Check
            if ($registeredRunIds -notcontains $runId) {
                Add-ValidationError "Comparison links an unregistered Run: $($comparison.comparison_id) -> $runId"
            }
        }
        if ([int]$comparisonJson.schema_version -eq 2 -and $runDocuments.ContainsKey($comparisonRunIds[0]) -and $runDocuments.ContainsKey($comparisonRunIds[1])) {
            $runA = $runDocuments[$comparisonRunIds[0]]
            $runB = $runDocuments[$comparisonRunIds[1]]
            $shotsA = @($runA.shot_results.PSObject.Properties | Where-Object { $_.Value.status -eq 'generated' } | ForEach-Object Name)
            $shotsB = @($runB.shot_results.PSObject.Properties | Where-Object { $_.Value.status -eq 'generated' } | ForEach-Object Name)
            $expectedCommon = @($shotsA | Where-Object { $shotsB -contains $_ } | Sort-Object -Unique)
            $storedCommon = @($comparisonJson.common_shots | Sort-Object -Unique)
            Add-Check
            if (($expectedCommon -join ',') -ne ($storedCommon -join ',')) {
                Add-ValidationError "Comparison common_shots are stale: $($comparison.comparison_id)"
            }
            $countA = 0; $countB = 0; $countEqual = 0
            foreach ($judgmentProperty in @($comparisonJson.shot_judgments.PSObject.Properties)) {
                Add-Check
                if ($storedCommon -notcontains $judgmentProperty.Name) {
                    Add-ValidationError "Comparison judgment is not a common shot: $($comparison.comparison_id) shot $($judgmentProperty.Name)"
                }
                Add-Check
                if ([string]::IsNullOrWhiteSpace([string]$judgmentProperty.Value.reason)) {
                    Add-ValidationError "Comparison judgment reason is empty: $($comparison.comparison_id) shot $($judgmentProperty.Name)"
                }
                switch ([string]$judgmentProperty.Value.result) {
                    'a_better' { $countA++ }
                    'b_better' { $countB++ }
                    'equal' { $countEqual++ }
                    default { Add-ValidationError "Invalid Comparison judgment result: $($comparison.comparison_id) shot $($judgmentProperty.Name)" }
                }
            }
            $judgedCount = @($comparisonJson.shot_judgments.PSObject.Properties).Count
            Add-Check
            if ($comparisonJson.status -eq 'completed' -and $judgedCount -ne $storedCommon.Count) {
                Add-ValidationError "Completed Comparison has unreviewed common shots: $($comparison.comparison_id)"
            }
            Add-Check
            if ([int]$comparisonJson.summary.counts.a_better -ne $countA -or [int]$comparisonJson.summary.counts.b_better -ne $countB -or [int]$comparisonJson.summary.counts.equal -ne $countEqual -or [int]$comparisonJson.summary.counts.unreviewed -ne ($storedCommon.Count - $judgedCount)) {
                Add-ValidationError "Comparison summary counts are inconsistent: $($comparison.comparison_id)"
            }
            $expectedPreferred = if ($countA -gt $countB) { $comparisonRunIds[0] } elseif ($countB -gt $countA) { $comparisonRunIds[1] } else { '' }
            Add-Check
            if ([string]$comparisonJson.summary.preferred_run -ne $expectedPreferred) {
                Add-ValidationError "Comparison preferred_run is inconsistent: $($comparison.comparison_id)"
            }
        }
    }
}

$jsonFiles = Get-ChildItem -LiteralPath $RepositoryRoot -Recurse -Filter '*.json' -File |
    Where-Object {
        $_.FullName -notmatch '[\\/]inbox[\\/]' -and
        $_.FullName -notmatch '[\\/]\.fr-meta-prompt[\\/]' -and
        $_.FullName -notmatch '[\\/]node_modules[\\/]' -and
        $_.FullName -notmatch '[\\/]src-tauri[\\/]target[\\/]' -and
        $_.FullName -notmatch '[\\/]dist[\\/]' -and
        $_.FullName -notmatch '[\\/]output[\\/]playwright[\\/]'
    }
foreach ($jsonFile in $jsonFiles) {
    Add-Check
    try {
        # Generic syntax validation must accept legal JSON object keys such as the
        # empty root-package key used by npm package-lock.json.
        $jsonText = Get-Content -LiteralPath $jsonFile.FullName -Raw -Encoding utf8
        $convertFromJson = Get-Command ConvertFrom-Json
        if ($convertFromJson.Parameters.ContainsKey('AsHashtable')) {
            $jsonText | ConvertFrom-Json -AsHashtable | Out-Null
        }
        else {
            Add-Type -AssemblyName System.Web.Extensions
            $legacyJsonText = if ($jsonFile.Name -like 'tsconfig*.json') {
                [regex]::Replace($jsonText, '(?s)/\*.*?\*/', '')
            }
            else {
                $jsonText
            }
            $serializer = New-Object System.Web.Script.Serialization.JavaScriptSerializer
            $serializer.MaxJsonLength = [int]::MaxValue
            $serializer.DeserializeObject($legacyJsonText) | Out-Null
        }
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
    $attributes = Get-Content -LiteralPath $attributesPath -Raw -Encoding utf8
    foreach ($pattern in @('*.png', '*.jpg', '*.jpeg', '*.webp')) {
        Add-Check
        if ($attributes -notmatch [regex]::Escape("$pattern filter=lfs")) {
            Add-ValidationError "Git LFS pattern missing: $pattern"
        }
    }
}

$resourceCompositionValidator = Join-Path $PSScriptRoot 'Test-ResourceComposition.ps1'
if (Test-Path -LiteralPath $resourceCompositionValidator -PathType Leaf) {
    $resourceCompositionResult = & $resourceCompositionValidator -RepositoryRoot $RepositoryRoot -PassThru
    $checks += $resourceCompositionResult.Checks
    foreach ($resourceCompositionError in $resourceCompositionResult.Errors) {
        Add-ValidationError $resourceCompositionError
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
