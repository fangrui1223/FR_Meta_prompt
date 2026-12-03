[CmdletBinding()]
param(
    [string]$RepositoryRoot = (Split-Path -Parent $PSScriptRoot),
    [switch]$SkipExamples
)

$ErrorActionPreference = 'Stop'
$errors = [System.Collections.Generic.List[string]]::new()
$warnings = [System.Collections.Generic.List[string]]::new()
$checks = 0
$script:hasFusionPackage = $false

function Add-Check {
    $script:checks++
}

function Add-ContractError {
    param([string]$Message)
    $script:errors.Add($Message)
}

function Add-ContractWarning {
    param([string]$Message)
    $script:warnings.Add($Message)
}

function Get-PropertyValue {
    param(
        [object]$Object,
        [string]$Name
    )
    if ($null -eq $Object) {
        return $null
    }
    $property = $Object.PSObject.Properties[$Name]
    if ($null -eq $property) {
        return $null
    }
    return $property.Value
}

function Read-JsonFile {
    param([string]$Path)
    Add-Check
    if (-not (Test-Path -LiteralPath $Path -PathType Leaf)) {
        Add-ContractError "Missing JSON file: $Path"
        return $null
    }
    try {
        return Get-Content -LiteralPath $Path -Raw -Encoding UTF8 | ConvertFrom-Json
    }
    catch {
        Add-ContractError "Invalid JSON: $Path — $($_.Exception.Message)"
        return $null
    }
}

function Get-Sha256Text {
    param([string]$Text)
    $utf8 = [Text.UTF8Encoding]::new($false)
    $sha = [Security.Cryptography.SHA256]::Create()
    try {
        return ([BitConverter]::ToString($sha.ComputeHash($utf8.GetBytes($Text)))).Replace('-', '').ToLowerInvariant()
    }
    finally {
        $sha.Dispose()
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

function Test-SemanticVersion {
    param(
        [string]$Value,
        [string]$Context
    )
    Add-Check
    if ($Value -notmatch '^(0|[1-9][0-9]*)\.(0|[1-9][0-9]*)\.(0|[1-9][0-9]*)(?:-[0-9A-Za-z-]+(?:\.[0-9A-Za-z-]+)*)?$') {
        Add-ContractError "Invalid semantic version in $Context`: $Value"
        return $false
    }
    return $true
}

function Test-DateTimeValue {
    param(
        [string]$Value,
        [string]$Context,
        [switch]$DateOnly
    )
    Add-Check
    if ([string]::IsNullOrWhiteSpace($Value)) {
        Add-ContractError "Missing date in $Context"
        return
    }
    if ($DateOnly -and $Value -notmatch '^\d{4}-\d{2}-\d{2}$') {
        Add-ContractError "Expected YYYY-MM-DD date in $Context`: $Value"
        return
    }
    $parsed = [DateTimeOffset]::MinValue
    if (-not [DateTimeOffset]::TryParse($Value, [ref]$parsed)) {
        Add-ContractError "Invalid date/time in $Context`: $Value"
    }
}

function Test-RelativePath {
    param(
        [string]$Value,
        [string]$Context
    )
    Add-Check
    if ([string]::IsNullOrWhiteSpace($Value)) {
        Add-ContractError "Missing relative path in $Context"
        return $false
    }
    if ([IO.Path]::IsPathRooted($Value) -or $Value.Contains('\') -or $Value.StartsWith('/')) {
        Add-ContractError "Path must be repository-style relative path in $Context`: $Value"
        return $false
    }
    $segments = @($Value.Split('/') | Where-Object { $_ -ne '' })
    if ($segments.Count -eq 0 -or $segments -contains '..' -or $segments -contains '.') {
        Add-ContractError "Unsafe relative path in $Context`: $Value"
        return $false
    }
    return $true
}

function Resolve-ContainedPath {
    param(
        [string]$BaseDirectory,
        [string]$RelativePath,
        [string]$Context
    )
    if (-not (Test-RelativePath -Value $RelativePath -Context $Context)) {
        return $null
    }
    $baseFull = [IO.Path]::GetFullPath($BaseDirectory).TrimEnd('\')
    $candidate = [IO.Path]::GetFullPath((Join-Path $baseFull ($RelativePath -replace '/', '\')))
    $prefix = $baseFull + [IO.Path]::DirectorySeparatorChar
    if (-not $candidate.StartsWith($prefix, [StringComparison]::OrdinalIgnoreCase)) {
        Add-ContractError "Resolved path escaped base directory in $Context`: $RelativePath"
        return $null
    }
    return $candidate
}

function Test-PromptReference {
    param(
        [string]$Value,
        [string]$ExpectedLanguage,
        [string]$Context,
        [switch]$RequireRegistryMatch
    )
    Add-Check
    if ($Value -notmatch '^(MP-[A-Z0-9]+(?:-[A-Z0-9]+)+-[0-9]{3})@(\d+\.\d+\.\d+(?:-[0-9A-Za-z.-]+)?)#(zh-CN|en-US)$') {
        Add-ContractError "Invalid Prompt reference in $Context`: $Value"
        return $null
    }
    $result = [pscustomobject]@{
        PromptId = $matches[1]
        Version = $matches[2]
        Language = $matches[3]
    }
    if ($result.Language -ne $ExpectedLanguage) {
        Add-ContractError "Expected #$ExpectedLanguage reference in $Context`: $Value"
    }
    if ($RequireRegistryMatch) {
        $family = @($script:registry.prompt_families | Where-Object { $_.prompt_id -eq $result.PromptId })
        if ($family.Count -ne 1 -or -not (@($family[0].versions.version) -contains $result.Version)) {
            Add-ContractError "Prompt reference is not registered in $Context`: $Value"
        }
    }
    return $result
}

function Test-FrontMatter {
    param(
        [string]$SkillPath,
        [string]$Context
    )
    Add-Check
    if (-not (Test-Path -LiteralPath $SkillPath -PathType Leaf)) {
        Add-ContractError "Missing SKILL.md in $Context`: $SkillPath"
        return
    }
    $lines = @(Get-Content -LiteralPath $SkillPath -Encoding UTF8)
    if ($lines.Count -lt 4 -or $lines[0].Trim() -ne '---') {
        Add-ContractError "SKILL.md must begin with YAML front matter in $Context"
        return
    }
    $end = -1
    for ($i = 1; $i -lt $lines.Count; $i++) {
        if ($lines[$i].Trim() -eq '---') {
            $end = $i
            break
        }
    }
    if ($end -lt 2) {
        Add-ContractError "SKILL.md front matter is not closed in $Context"
        return
    }
    $frontMatter = @($lines[1..($end - 1)])
    $name = @($frontMatter | Where-Object { $_ -match '^name\s*:\s*\S+' })
    $description = @($frontMatter | Where-Object { $_ -match '^description\s*:\s*\S+' })
    Add-Check
    if ($name.Count -ne 1) {
        Add-ContractError "SKILL.md must contain exactly one non-empty name field in $Context"
    }
    Add-Check
    if ($description.Count -ne 1) {
        Add-ContractError "SKILL.md must contain exactly one non-empty description field in $Context"
    }
}

function Test-ManagementDocument {
    param(
        [object]$Document,
        [string]$Path,
        [switch]$RequireRegistryMatch
    )
    if ($null -eq $Document) {
        return
    }

    Add-Check
    if ((Get-PropertyValue -Object $Document -Name 'schema_version') -ne 1) {
        Add-ContractError "management.json schema_version must be 1: $Path"
    }
    $promptId = [string](Get-PropertyValue -Object $Document -Name 'prompt_id')
    Add-Check
    if ($promptId -notmatch '^MP-[A-Z0-9]+(?:-[A-Z0-9]+)+-[0-9]{3}$') {
        Add-ContractError "Invalid management prompt_id in $Path`: $promptId"
    }
    Test-DateTimeValue -Value ([string](Get-PropertyValue -Object $Document -Name 'updated_at')) -Context "$Path updated_at"

    $familyAnnotations = Get-PropertyValue -Object $Document -Name 'family'
    $versions = Get-PropertyValue -Object $Document -Name 'versions'
    Add-Check
    if ($null -eq $familyAnnotations -or $null -eq $versions) {
        Add-ContractError "management.json requires family and versions objects: $Path"
        return
    }

    $registeredFamily = $null
    if ($RequireRegistryMatch) {
        $familyMatches = @($script:registry.prompt_families | Where-Object { $_.prompt_id -eq $promptId })
        Add-Check
        if ($familyMatches.Count -ne 1) {
            Add-ContractError "management.json prompt family is not uniquely registered: $promptId"
        }
        else {
            $registeredFamily = $familyMatches[0]
            $expectedFolder = Split-Path -Leaf (Split-Path -Parent $Path)
            Add-Check
            if ($expectedFolder -ne $promptId) {
                Add-ContractError "management.json folder does not match prompt_id: $Path"
            }
        }
    }

    $recommended = Get-PropertyValue -Object $familyAnnotations -Name 'recommended_version'
    if (-not [string]::IsNullOrWhiteSpace([string]$recommended)) {
        Test-SemanticVersion -Value ([string]$recommended) -Context "$Path recommended_version" | Out-Null
        Add-Check
        if ($null -eq $versions.PSObject.Properties[[string]$recommended]) {
            Add-ContractError "Recommended version has no management annotation in $Path`: $recommended"
        }
    }
    if ($null -ne $registeredFamily) {
        Add-Check
        if ([string]$registeredFamily.recommended_version -ne [string]$recommended) {
            Add-ContractError "management recommended_version differs from registry for $promptId"
        }
    }

    $cover = Get-PropertyValue -Object $familyAnnotations -Name 'cover'
    Add-Check
    if ($null -eq $cover -or @('auto', 'manual') -notcontains [string]$cover.mode) {
        Add-ContractError "Invalid cover configuration in $Path"
    }
    elseif ($cover.mode -eq 'manual') {
        Test-RelativePath -Value ([string]$cover.image_path) -Context "$Path manual cover" | Out-Null
    }

    $roleIds = [System.Collections.Generic.HashSet[string]]::new([StringComparer]::OrdinalIgnoreCase)
    foreach ($role in @($familyAnnotations.reference_role_templates)) {
        $roleId = [string]$role.id
        Add-Check
        if ($roleId -notmatch '^[a-z][a-z0-9-]{1,63}$') {
            Add-ContractError "Invalid reference role template ID in $Path`: $roleId"
        }
        Add-Check
        if (-not $roleIds.Add($roleId)) {
            Add-ContractError "Duplicate reference role template ID in $Path`: $roleId"
        }
    }

    $allowedGrades = @('', 'C', 'B', 'A', 'S', 'SS', 'SSS')
    foreach ($versionProperty in @($versions.PSObject.Properties)) {
        $version = $versionProperty.Name
        $annotation = $versionProperty.Value
        Test-SemanticVersion -Value $version -Context "$Path versions" | Out-Null
        Add-Check
        if (@('prompt', 'skill') -notcontains [string]$annotation.content_type) {
            Add-ContractError "Invalid content_type for $promptId@$version in $Path"
        }
        Add-Check
        if ($allowedGrades -notcontains [string]$annotation.satisfaction_grade) {
            Add-ContractError "Invalid satisfaction grade for $promptId@$version in $Path"
        }
        Add-Check
        if (@('visible', 'hidden', 'archived') -notcontains [string]$annotation.visibility) {
            Add-ContractError "Invalid visibility for $promptId@$version in $Path"
        }
        $expectedMaster = if ($annotation.content_type -eq 'skill') { 'en-US' } else { 'zh-CN' }
        Add-Check
        if ([string]$annotation.language_workflow.master_language -ne $expectedMaster) {
            Add-ContractError "Wrong master language for $promptId@$version in $Path; expected $expectedMaster"
        }
        Test-DateTimeValue -Value ([string]$annotation.updated_at) -Context "$Path $version updated_at"
        Add-Check
        if ($null -eq $annotation.iteration_summary) {
            Add-ContractError "Missing iteration_summary for $promptId@$version in $Path"
        }
        $representativeRun = [string]$annotation.representative_run
        $usageGuide = Get-PropertyValue -Object $annotation -Name 'usage_guide'
        if ($null -ne $usageGuide) {
            Add-Check
            $order = Get-PropertyValue -Object $usageGuide -Name 'reference_order'
            $instructions = Get-PropertyValue -Object $usageGuide -Name 'instructions'
            if ($order -isnot [string] -or [string]::IsNullOrWhiteSpace($order) -or $order.Length -gt 4000 -or $instructions -isnot [string] -or $instructions.Length -gt 10000) {
                Add-ContractError "Invalid usage_guide for $promptId@$version in $Path"
            }
        }
        if (-not [string]::IsNullOrWhiteSpace($representativeRun)) {
            Add-Check
            if ($representativeRun -notmatch '^RUN-[0-9]{8}-[0-9]{3}$') {
                Add-ContractError "Invalid representative Run for $promptId@$version in $Path`: $representativeRun"
            }
            elseif ($RequireRegistryMatch -and -not (@($script:registry.evaluation_runs.run_id) -contains $representativeRun)) {
                Add-ContractError "Representative Run is not registered for $promptId@$version`: $representativeRun"
            }
        }
        if ($null -ne $registeredFamily) {
            $record = @($registeredFamily.versions | Where-Object { $_.version -eq $version })
            Add-Check
            if ($record.Count -ne 1) {
                Add-ContractError "Management annotation points to unregistered version: $promptId@$version"
                continue
            }
            $manifestPath = Join-Path $script:repositoryRootFull ($record[0].manifest -replace '/', '\')
            $manifest = Read-JsonFile -Path $manifestPath
            if ($null -ne $manifest) {
                $manifestType = [string](Get-PropertyValue -Object $manifest -Name 'content_type')
                if ([string]::IsNullOrWhiteSpace($manifestType)) {
                    $manifestType = 'prompt'
                }
                Add-Check
                if ($manifestType -ne [string]$annotation.content_type) {
                    Add-ContractError "Management content_type differs from manifest: $promptId@$version"
                }
                if ($record[0].status -eq 'released') {
                    Add-Check
                    if ([string]::IsNullOrWhiteSpace([string]$annotation.iteration_summary.reason) -or @($annotation.iteration_summary.solved_issues).Count -eq 0) {
                        Add-ContractError "Released version requires iteration reason and solved issues: $promptId@$version"
                    }
                }
            }
        }
    }
}

function Test-SkillManifest {
    param(
        [object]$Manifest,
        [string]$Path,
        [string]$VersionDirectory,
        [object]$RegistryRecord,
        [switch]$RequireRegistryMatch,
        [switch]$CheckFiles
    )
    if ($null -eq $Manifest) {
        return
    }
    Add-Check
    if ((Get-PropertyValue -Object $Manifest -Name 'schema_version') -ne 1 -or [string]$Manifest.content_type -ne 'skill') {
        Add-ContractError "Skill manifest requires schema_version 1 and content_type skill: $Path"
    }
    $promptId = [string]$Manifest.prompt_id
    $version = [string]$Manifest.version
    Add-Check
    if ($promptId -notmatch '^MP-[A-Z0-9]+(?:-[A-Z0-9]+)+-[0-9]{3}$') {
        Add-ContractError "Invalid Skill prompt_id in $Path`: $promptId"
    }
    Test-SemanticVersion -Value $version -Context $Path | Out-Null
    Test-DateTimeValue -Value ([string]$Manifest.created_at) -Context "$Path created_at" -DateOnly
    Add-Check
    if (@('draft', 'release-candidate', 'released', 'deprecated') -notcontains [string]$Manifest.status) {
        Add-ContractError "Invalid Skill lifecycle status in $Path`: $($Manifest.status)"
    }

    if ($RequireRegistryMatch) {
        Add-Check
        if ($null -eq $RegistryRecord) {
            Add-ContractError "Skill manifest has no registry version record: $promptId@$version"
        }
        else {
            if ([string]$RegistryRecord.version -ne $version -or [string]$RegistryRecord.status -ne [string]$Manifest.status) {
                Add-ContractError "Skill registry record differs from manifest: $promptId@$version"
            }
            Add-Check
            if ([string]$RegistryRecord.content_type -ne 'skill') {
                Add-ContractError "Skill registry version must explicitly declare content_type skill: $promptId@$version"
            }
        }
        $family = @($script:registry.prompt_families | Where-Object { $_.prompt_id -eq $promptId })
        Add-Check
        if ($family.Count -ne 1) {
            Add-ContractError "Skill family is not registered: $promptId"
        }
        elseif (-not [string]::IsNullOrWhiteSpace([string]$Manifest.parent_version) -and -not (@($family[0].versions.version) -contains [string]$Manifest.parent_version)) {
            Add-ContractError "Skill parent_version is not registered: $promptId@$($Manifest.parent_version)"
        }
    }

    Add-Check
    if ([string]$Manifest.authority.master_language -ne 'en-US' -or [string]$Manifest.authority.entrypoint -ne 'SKILL.md' -or [string]$Manifest.authority.review_language -ne 'zh-CN') {
        Add-ContractError "Skill authority must use English SKILL.md master and Chinese review: $Path"
    }
    Add-Check
    if ([string]$Manifest.package.entrypoint -ne 'SKILL.md') {
        Add-ContractError "Skill package entrypoint must be SKILL.md: $Path"
    }

    foreach ($policyName in @('manager_may_install', 'manager_may_invoke', 'manager_may_execute_scripts')) {
        $property = $Manifest.execution_policy.PSObject.Properties[$policyName]
        Add-Check
        if ($null -eq $property -or $property.Value -ne $false) {
            Add-ContractError "Skill execution policy must set $policyName to false: $Path"
        }
    }

    $zhReference = Test-PromptReference -Value ([string]$Manifest.source_prompt_references.'zh-CN') -ExpectedLanguage 'zh-CN' -Context "$Path source_prompt_references.zh-CN" -RequireRegistryMatch:$RequireRegistryMatch
    $enReference = Test-PromptReference -Value ([string]$Manifest.source_prompt_references.'en-US') -ExpectedLanguage 'en-US' -Context "$Path source_prompt_references.en-US" -RequireRegistryMatch:$RequireRegistryMatch
    if ($null -ne $zhReference -and $null -ne $enReference) {
        Add-Check
        if ($zhReference.PromptId -ne $enReference.PromptId -or $zhReference.Version -ne $enReference.Version -or $zhReference.PromptId -ne $promptId) {
            Add-ContractError "Skill source Prompt references must identify the same parent family and version: $Path"
        }
    }

    $packagePaths = [ordered]@{
        entrypoint = [string]$Manifest.package.entrypoint
        review_file = [string]$Manifest.package.review_file
        source_prompt_zh_CN = [string]$Manifest.package.source_prompt_files.'zh-CN'
        source_prompt_en_US = [string]$Manifest.package.source_prompt_files.'en-US'
    }
    if (-not [string]::IsNullOrWhiteSpace([string]$Manifest.package.agent_manifest)) {
        $packagePaths.agent_manifest = [string]$Manifest.package.agent_manifest
    }
    foreach ($entry in $packagePaths.GetEnumerator()) {
        $resolved = Resolve-ContainedPath -BaseDirectory $VersionDirectory -RelativePath $entry.Value -Context "$Path package.$($entry.Key)"
        if ($CheckFiles -and $null -ne $resolved) {
            Add-Check
            if (-not (Test-Path -LiteralPath $resolved -PathType Leaf)) {
                Add-ContractError "Missing Skill package file for $($entry.Key): $resolved"
            }
        }
    }
    if ($CheckFiles) {
        Test-FrontMatter -SkillPath (Join-Path $VersionDirectory 'SKILL.md') -Context $Path
    }

    Add-Check
    if (@('pending', 'passed', 'failed') -notcontains [string]$Manifest.static_validation.state) {
        Add-ContractError "Invalid static validation state in $Path"
    }
    if ($Manifest.status -eq 'released') {
        Add-Check
        if ($Manifest.static_validation.state -ne 'passed' -or $Manifest.release_readiness.semantic_review -ne 'passed' -or $Manifest.release_readiness.source_traceability -ne $true -or $Manifest.release_readiness.iteration_summary_complete -ne $true) {
            Add-ContractError "Released Skill does not satisfy release readiness: $Path"
        }
        Add-Check
        if (@($Manifest.content_hashes.PSObject.Properties).Count -lt 4) {
            Add-ContractError "Released Skill requires at least four content hashes: $Path"
        }
    }

    foreach ($hashProperty in @($Manifest.content_hashes.PSObject.Properties)) {
        $hashPath = Resolve-ContainedPath -BaseDirectory $VersionDirectory -RelativePath $hashProperty.Name -Context "$Path content_hashes"
        Add-Check
        if ([string]$hashProperty.Value -notmatch '^sha256:[0-9a-f]{64}$') {
            Add-ContractError "Invalid Skill content hash format for $($hashProperty.Name): $Path"
            continue
        }
        if ($CheckFiles -and $Manifest.status -eq 'released' -and $null -ne $hashPath) {
            Add-Check
            if (-not (Test-Path -LiteralPath $hashPath -PathType Leaf)) {
                Add-ContractError "Missing released Skill content file: $hashPath"
                continue
            }
            $actual = Get-Sha256File -Path $hashPath
            if ("sha256:$actual" -ne [string]$hashProperty.Value) {
                Add-ContractError "Skill content hash mismatch: $hashPath"
            }
        }
    }
}

function Test-EvaluationCaseDocument {
    param(
        [object]$Document,
        [string]$Path,
        [object]$RegistryRecord,
        [switch]$RequireRegistryMatch,
        [switch]$CheckFiles
    )
    if ($null -eq $Document) {
        return
    }

    $schemaVersion = [int](Get-PropertyValue -Object $Document -Name 'schema_version')
    $signatureVersionProperty = Get-PropertyValue -Object $Document -Name 'reference_signature_version'
    $signatureVersion = if ($null -eq $signatureVersionProperty) { 1 } else { [int]$signatureVersionProperty }
    Add-Check
    if (@(1, 2) -notcontains $schemaVersion) {
        Add-ContractError "Unsupported Case schema_version in $Path`: $schemaVersion"
    }
    Add-Check
    if (@(1, 2) -notcontains $signatureVersion) {
        Add-ContractError "Unsupported reference_signature_version in $Path`: $signatureVersion"
        return
    }
    Add-Check
    if ($schemaVersion -eq 2 -and $signatureVersion -ne 2) {
        Add-ContractError "Case schema_version 2 requires reference_signature_version 2: $Path"
    }

    $caseId = [string](Get-PropertyValue -Object $Document -Name 'case_id')
    Add-Check
    if ($caseId -notmatch '^CASE-[A-Z0-9]+(?:-[A-Z0-9]+)+-[0-9]{3}$') {
        Add-ContractError "Invalid Case ID in $Path`: $caseId"
    }
    Test-SemanticVersion -Value ([string]$Document.version) -Context $Path | Out-Null
    Test-DateTimeValue -Value ([string]$Document.created_at) -Context "$Path created_at" -DateOnly
    Add-Check
    if ([string]$Document.prompt_family -notmatch '^MP-[A-Z0-9]+(?:-[A-Z0-9]+)+-[0-9]{3}$') {
        Add-ContractError "Invalid Case prompt_family in $Path`: $($Document.prompt_family)"
    }
    Add-Check
    if ($null -eq $Document.reference_roles -or @($Document.reference_roles.PSObject.Properties).Count -eq 0) {
        Add-ContractError "Case has no reference_roles: $Path"
        return
    }

    $requiredRoles = if ($Document.PSObject.Properties.Name -contains 'required_reference_roles') {
        @($Document.required_reference_roles)
    }
    else {
        @('identity', 'product', 'styling', 'style')
    }
    Add-Check
    if ($requiredRoles.Count -eq 0) {
        Add-ContractError "Case has no required reference roles: $Path"
    }

    $definitions = Get-PropertyValue -Object $Document -Name 'reference_role_definitions'
    if ($signatureVersion -eq 2) {
        Add-Check
        if ($null -eq $definitions) {
            Add-ContractError "Case v2 requires reference_role_definitions: $Path"
        }
    }

    $canonicalLines = [System.Collections.Generic.List[string]]::new()
    foreach ($roleProperty in @($Document.reference_roles.PSObject.Properties | Sort-Object Name)) {
        $roleId = [string]$roleProperty.Name
        Add-Check
        if ($roleId -notmatch '^[a-z][a-z0-9-]{1,63}$') {
            Add-ContractError "Invalid reference role ID in $Path`: $roleId"
        }
        if ($signatureVersion -eq 2) {
            Add-Check
            if ($null -eq $definitions -or $null -eq $definitions.PSObject.Properties[$roleId]) {
                Add-ContractError "Case v2 role has no definition in $Path`: $roleId"
            }
        }
        $entries = @($roleProperty.Value)
        Add-Check
        if ($entries.Count -eq 0) {
            Add-ContractError "Reference role has no images in $Path`: $roleId"
            continue
        }
        if ($signatureVersion -eq 1) {
            foreach ($entry in @($entries | Sort-Object file_name)) {
                $sha256 = ([string]$entry.sha256).ToLowerInvariant()
                Add-Check
                if ($sha256 -notmatch '^[0-9a-f]{64}$') {
                    Add-ContractError "Invalid reference sha256 in $Path for role $roleId"
                    continue
                }
                $canonicalLines.Add("$roleId|$sha256")
            }
        }
        else {
            $seenSequences = [System.Collections.Generic.HashSet[int]]::new()
            foreach ($entry in @($entries | Sort-Object { [int]$_.sequence })) {
                $sequence = [int]$entry.sequence
                Add-Check
                if ($sequence -lt 1 -or $sequence -gt 9999 -or -not $seenSequences.Add($sequence)) {
                    Add-ContractError "Invalid or duplicate sequence in $Path for role $roleId`: $sequence"
                    continue
                }
                $sha256 = ([string]$entry.sha256).ToLowerInvariant()
                Add-Check
                if ($sha256 -notmatch '^[0-9a-f]{64}$') {
                    Add-ContractError "Invalid reference sha256 in $Path for role $roleId sequence $sequence"
                    continue
                }
                $canonicalLines.Add(('v2|{0}|{1:0000}|{2}' -f $roleId, $sequence, $sha256))
            }
        }
        foreach ($entry in $entries) {
            $relativePath = [string]$entry.path
            $resolved = Resolve-ContainedPath -BaseDirectory (Split-Path -Parent $Path) -RelativePath $relativePath -Context "$Path reference image"
            if ($CheckFiles -and $null -ne $resolved) {
                Add-Check
                if (-not (Test-Path -LiteralPath $resolved -PathType Leaf)) {
                    Add-ContractError "Missing Case reference image: $resolved"
                }
            }
        }
    }

    foreach ($requiredRole in $requiredRoles) {
        Add-Check
        if ($null -eq $Document.reference_roles.PSObject.Properties[[string]$requiredRole] -or @($Document.reference_roles.$requiredRole).Count -eq 0) {
            Add-ContractError "Case is missing required reference role in $Path`: $requiredRole"
        }
        if ($signatureVersion -eq 2) {
            Add-Check
            if ($null -eq $definitions -or $null -eq $definitions.PSObject.Properties[[string]$requiredRole] -or $definitions.$requiredRole.required -ne $true) {
                Add-ContractError "Case v2 required role definition must set required=true in $Path`: $requiredRole"
            }
        }
    }

    Add-Check
    if ($canonicalLines.Count -eq 0) {
        Add-ContractError "Case signature has no canonical lines: $Path"
    }
    else {
        $computedSignature = Get-Sha256Text -Text ([string]::Join("`n", $canonicalLines))
        Add-Check
        if ($computedSignature -ne ([string]$Document.reference_signature).ToLowerInvariant()) {
            Add-ContractError "Case reference signature mismatch in $Path; computed $computedSignature"
        }
    }

    if ($RequireRegistryMatch) {
        Add-Check
        if ($null -eq $RegistryRecord) {
            Add-ContractError "Case has no registry record: $caseId@$($Document.version)"
        }
        else {
            Add-Check
            if ([string]$RegistryRecord.reference_signature -ne [string]$Document.reference_signature) {
                Add-ContractError "Case registry signature differs from document: $caseId@$($Document.version)"
            }
            Add-Check
            if ([string]$RegistryRecord.prompt_family -ne [string]$Document.prompt_family) {
                Add-ContractError "Case registry family differs from document: $caseId@$($Document.version)"
            }
        }
    }
}

function Test-ComparisonDocument {
    param(
        [object]$Document,
        [string]$Path,
        [object]$RegistryRecord,
        [switch]$RequireRegistryMatch
    )
    if ($null -eq $Document) { return }
    Add-Check
    if ([int]$Document.schema_version -ne 2) {
        Add-ContractError "Yuancipu Comparison requires schema_version 2: $Path"
        return
    }
    Add-Check
    if ([string]$Document.comparison_id -notmatch '^CMP-[0-9]{8}-[0-9]{3}$') {
        Add-ContractError "Invalid Comparison ID in $Path`: $($Document.comparison_id)"
    }
    Test-DateTimeValue -Value ([string]$Document.created_at) -Context "$Path created_at"
    Test-DateTimeValue -Value ([string]$Document.updated_at) -Context "$Path updated_at"
    Add-Check
    if (@('draft', 'completed') -notcontains [string]$Document.status) {
        Add-ContractError "Invalid Comparison status in $Path`: $($Document.status)"
    }
    $runA = [string]$Document.runs.a.run_id
    $runB = [string]$Document.runs.b.run_id
    Add-Check
    if ($runA -notmatch '^RUN-[0-9]{8}-[0-9]{3}$' -or $runB -notmatch '^RUN-[0-9]{8}-[0-9]{3}$' -or $runA -eq $runB) {
        Add-ContractError "Comparison requires two distinct valid Run IDs: $Path"
    }
    $commonShots = @($Document.common_shots)
    Add-Check
    if (@($commonShots | Sort-Object -Unique).Count -ne $commonShots.Count) {
        Add-ContractError "Comparison common_shots contains duplicates: $Path"
    }
    foreach ($shot in $commonShots) {
        Add-Check
        if ([string]$shot -notmatch '^[0-9]{2}$') { Add-ContractError "Invalid common shot in $Path`: $shot" }
    }

    $countA = 0; $countB = 0; $countEqual = 0
    foreach ($property in @($Document.shot_judgments.PSObject.Properties)) {
        Add-Check
        if ($commonShots -notcontains $property.Name) { Add-ContractError "Comparison judgment is not a common shot in $Path`: $($property.Name)" }
        Add-Check
        if ([string]::IsNullOrWhiteSpace([string]$property.Value.reason)) { Add-ContractError "Comparison judgment reason is empty in $Path`: $($property.Name)" }
        switch ([string]$property.Value.result) {
            'a_better' { $countA++ }
            'b_better' { $countB++ }
            'equal' { $countEqual++ }
            default { Add-ContractError "Invalid Comparison judgment result in $Path`: $($property.Name)" }
        }
    }
    $judgedCount = @($Document.shot_judgments.PSObject.Properties).Count
    Add-Check
    if ($Document.status -eq 'completed' -and $judgedCount -ne $commonShots.Count) {
        Add-ContractError "Completed Comparison has unreviewed common shots: $Path"
    }
    Add-Check
    if ([int]$Document.summary.counts.a_better -ne $countA -or [int]$Document.summary.counts.b_better -ne $countB -or [int]$Document.summary.counts.equal -ne $countEqual -or [int]$Document.summary.counts.unreviewed -ne ($commonShots.Count - $judgedCount)) {
        Add-ContractError "Comparison summary counts are inconsistent: $Path"
    }
    $expectedPreferred = if ($countA -gt $countB) { $runA } elseif ($countB -gt $countA) { $runB } else { '' }
    Add-Check
    if ([string]$Document.summary.preferred_run -ne $expectedPreferred) {
        Add-ContractError "Comparison preferred_run is inconsistent: $Path"
    }
    $risks = @($Document.control_assessment.risks)
    Add-Check
    if ($risks.Count -eq 0 -and ([string]$Document.control_assessment.state -ne 'controlled' -or $Document.control_assessment.acknowledged -ne $false)) {
        Add-ContractError "Controlled Comparison has inconsistent risk state: $Path"
    }
    Add-Check
    if ($risks.Count -gt 0 -and ([string]$Document.control_assessment.state -ne 'risk_acknowledged' -or $Document.control_assessment.acknowledged -ne $true -or [string]::IsNullOrWhiteSpace([string]$Document.control_assessment.acknowledged_at))) {
        Add-ContractError "Risky Comparison is missing acknowledgment: $Path"
    }
    if ($RequireRegistryMatch) {
        Add-Check
        if ($null -eq $RegistryRecord) {
            Add-ContractError "Comparison has no registry record: $($Document.comparison_id)"
        }
        else {
            Add-Check
            if ([string]$RegistryRecord.comparison_id -ne [string]$Document.comparison_id -or [string]$RegistryRecord.status -ne [string]$Document.status) {
                Add-ContractError "Comparison registry identity or status differs: $($Document.comparison_id)"
            }
            Add-Check
            if ((@($RegistryRecord.run_ids) -join ',') -ne (@($runA, $runB) -join ',')) {
                Add-ContractError "Comparison registry Run order differs: $($Document.comparison_id)"
            }
        }
        foreach ($runId in @($runA, $runB)) {
            Add-Check
            if (-not (@($script:registry.evaluation_runs.run_id) -contains $runId)) {
                Add-ContractError "Comparison references an unregistered Run: $($Document.comparison_id) -> $runId"
            }
        }
    }
}

function Test-NoSecretProperties {
    param(
        [object]$Object,
        [string]$Context
    )
    if ($null -eq $Object) {
        return
    }
    if ($Object -is [string] -or $Object -is [ValueType]) {
        return
    }
    if ($Object -is [System.Collections.IEnumerable] -and $Object -isnot [pscustomobject]) {
        foreach ($item in @($Object)) {
            Test-NoSecretProperties -Object $item -Context $Context
        }
        return
    }
    foreach ($property in @($Object.PSObject.Properties)) {
        Add-Check
        if ($property.Name -match '(?i)(api.?key|access.?token|refresh.?token|password|secret|credential)') {
            Add-ContractError "Local UI state may not contain secret-like property '$($property.Name)' in $Context"
        }
        Test-NoSecretProperties -Object $property.Value -Context $Context
    }
}

function Test-LocalUiState {
    param(
        [object]$Document,
        [string]$Path,
        [switch]$RequireRegistryMatch
    )
    if ($null -eq $Document) {
        return
    }
    Add-Check
    if ((Get-PropertyValue -Object $Document -Name 'schema_version') -ne 1) {
        Add-ContractError "Local UI state schema_version must be 1: $Path"
    }
    Add-Check
    if ([string]::IsNullOrWhiteSpace([string]$Document.repository_id)) {
        Add-ContractError "Local UI state requires repository_id: $Path"
    }
    Test-DateTimeValue -Value ([string]$Document.updated_at) -Context "$Path updated_at"
    Add-Check
    if (@('experiments', 'families', 'tree', 'detail', 'resources', 'compare', 'intake', 'drafts', 'diagnostics') -notcontains [string]$Document.navigation.last_view) {
        Add-ContractError "Invalid last_view in local UI state: $Path"
    }
    Add-Check
    if (@('system', 'light', 'dark') -notcontains [string]$Document.preferences.theme) {
        Add-ContractError "Invalid theme in local UI state: $Path"
    }
    Add-Check
    if (@('zh-CN', 'en-US') -notcontains [string]$Document.preferences.prompt_language) {
        Add-ContractError "Invalid prompt_language in local UI state: $Path"
    }
    Add-Check
    if (@('prompt-zh-CN', 'prompt-en-US', 'skill-master', 'exact-reference') -notcontains [string]$Document.preferences.copy_action) {
        Add-ContractError "Invalid copy_action in local UI state: $Path"
    }
    if ($RequireRegistryMatch -and -not [string]::IsNullOrWhiteSpace([string]$Document.navigation.last_family)) {
        $family = @($script:registry.prompt_families | Where-Object { $_.prompt_id -eq [string]$Document.navigation.last_family })
        Add-Check
        if ($family.Count -ne 1) {
            Add-ContractWarning "Local UI state points to unavailable family and will fall back safely: $($Document.navigation.last_family)"
        }
        elseif (-not [string]::IsNullOrWhiteSpace([string]$Document.navigation.last_version) -and -not (@($family[0].versions.version) -contains [string]$Document.navigation.last_version)) {
            Add-ContractWarning "Local UI state points to unavailable version and will fall back safely: $($Document.navigation.last_version)"
        }
    }
    foreach ($layoutProperty in @($Document.tree_layouts.PSObject.Properties)) {
        $layout = $layoutProperty.Value
        Add-Check
        if ([double]$layout.scale -lt 0.1 -or [double]$layout.scale -gt 4) {
            Add-ContractError "Tree scale is outside 0.1-4 for $($layoutProperty.Name) in $Path"
        }
        foreach ($nodeProperty in @($layout.node_positions.PSObject.Properties)) {
            Test-SemanticVersion -Value $nodeProperty.Name -Context "$Path node_positions" | Out-Null
            Add-Check
            if ($null -eq $nodeProperty.Value.x -or $null -eq $nodeProperty.Value.y) {
                Add-ContractError "Node position requires x and y for $($layoutProperty.Name)@$($nodeProperty.Name)"
            }
        }
        if ($null -ne (Get-PropertyValue -Object $layout -Name 'node_appearances')) {
            foreach ($appearanceProperty in @($layout.node_appearances.PSObject.Properties)) {
                Test-SemanticVersion -Value $appearanceProperty.Name -Context "$Path node_appearances" | Out-Null
                Add-Check
                if ([string]$appearanceProperty.Value.color -notmatch '^#[0-9A-Fa-f]{6}$') {
                    Add-ContractError "Invalid node appearance color for $($layoutProperty.Name)@$($appearanceProperty.Name)"
                }
                Add-Check
                if (@('rounded', 'pill', 'square', 'leaf') -notcontains [string]$appearanceProperty.Value.shape) {
                    Add-ContractError "Invalid node appearance shape for $($layoutProperty.Name)@$($appearanceProperty.Name)"
                }
            }
        }
    }
    foreach ($sessionProperty in @($Document.draft_sessions.PSObject.Properties)) {
        $session = $sessionProperty.Value
        Add-Check
        if (@('prompt', 'skill') -notcontains [string]$session.content_type) {
            Add-ContractError "Invalid draft session content_type in $Path`: $($sessionProperty.Name)"
        }
        Test-DateTimeValue -Value ([string]$session.last_saved_at) -Context "$Path draft session $($sessionProperty.Name)"
        Test-RelativePath -Value ([string]$session.recovery_directory) -Context "$Path draft session recovery_directory" | Out-Null
    }
    Test-NoSecretProperties -Object $Document -Context $Path
}

function Test-RunInitialAssessment {
    param(
        [object]$Assessment,
        [string]$Path,
        [switch]$Required
    )
    if ($null -eq $Assessment) {
        if ($Required) {
            Add-ContractError "Missing initial_assessment in $Path"
        }
        return
    }
    Add-Check
    if ([int](Get-PropertyValue -Object $Assessment -Name 'schema_version') -ne 1) {
        Add-ContractError "initial_assessment requires schema_version 1 in $Path"
    }
    Add-Check
    if (@('not_started', 'draft') -notcontains [string](Get-PropertyValue -Object $Assessment -Name 'status')) {
        Add-ContractError "Invalid initial_assessment status in $Path"
    }
    $notes = [string](Get-PropertyValue -Object $Assessment -Name 'notes')
    Add-Check
    if ($notes.Length -gt 10000) {
        Add-ContractError "initial_assessment notes exceed 10000 characters in $Path"
    }
    foreach ($field in @('created_at', 'updated_at')) {
        $value = Get-PropertyValue -Object $Assessment -Name $field
        if (-not [string]::IsNullOrWhiteSpace([string]$value)) {
            Test-DateTimeValue -Value ([string]$value) -Context "$Path initial_assessment.$field"
        }
    }
}

function Test-ModularHash {
    param(
        [string]$Value,
        [string]$Context
    )
    Add-Check
    if ($Value -notmatch '^sha256:[0-9a-f]{64}$') {
        Add-ContractError "Invalid modular SHA-256 in $($Context): $Value"
        return $false
    }
    return $true
}

function Test-ModularLifecycle {
    param(
        [string]$Value,
        [string]$Context
    )
    Add-Check
    if (@('draft', 'verified', 'archived') -notcontains $Value) {
        Add-ContractError "Invalid modular lifecycle in $($Context): $Value"
    }
}

function Test-ModularSourceStatus {
    param(
        [string]$Value,
        [string]$Context
    )
    Add-Check
    if (@('complete', 'source_pending', 'invalid') -notcontains $Value) {
        Add-ContractError "Invalid modular source status in $($Context): $Value"
    }
}

function Test-ModularBilingualText {
    param(
        [object]$Value,
        [string]$Context,
        [switch]$AllowEmptyLists
    )
    Add-Check
    if ($null -eq $Value) {
        Add-ContractError "Missing bilingual value in $Context"
        return
    }
    foreach ($language in @('zh-CN', 'en-US')) {
        $languageValue = Get-PropertyValue -Object $Value -Name $language
        Add-Check
        if ($null -eq $languageValue) {
            Add-ContractError "Missing $language value in $Context"
        }
        elseif ($languageValue -is [System.Collections.IEnumerable] -and $languageValue -isnot [string]) {
            if (-not $AllowEmptyLists -and @($languageValue).Count -eq 0) {
                Add-ContractError "Empty $language list in $Context"
            }
            foreach ($item in @($languageValue)) {
                Add-Check
                if ([string]::IsNullOrWhiteSpace([string]$item)) {
                    Add-ContractError "Blank $language list item in $Context"
                }
            }
        }
        elseif ([string]::IsNullOrWhiteSpace([string]$languageValue)) {
            Add-ContractError "Blank $language value in $Context"
        }
    }
}

function Test-ModularDocumentBase {
    param(
        [object]$Document,
        [string]$Path,
        [string]$ExpectedType,
        [int[]]$AllowedSchemaVersions = @(1)
    )
    if ($null -eq $Document) { return $false }
    $schemaVersion = [int](Get-PropertyValue -Object $Document -Name 'schema_version')
    Add-Check
    if ($AllowedSchemaVersions -notcontains $schemaVersion) {
        Add-ContractError "Modular resource requires schema_version $($AllowedSchemaVersions -join ' or '): $Path"
    }
    Add-Check
    if ([string](Get-PropertyValue -Object $Document -Name 'resource_type') -ne $ExpectedType) {
        Add-ContractError "Expected modular resource_type $ExpectedType in $Path"
    }
    Test-NoSecretProperties -Object $Document -Context $Path
    return $true
}

function Test-SourceAssetDocument {
    param(
        [object]$Document,
        [string]$Path,
        [switch]$CheckFiles
    )
    if (-not (Test-ModularDocumentBase -Document $Document -Path $Path -ExpectedType 'source_asset')) { return }
    Add-Check
    if ([string]$Document.source_asset_id -notmatch '^SRC-[A-Z0-9]+-[0-9]{4}$') {
        Add-ContractError "Invalid source asset ID in $($Path): $($Document.source_asset_id)"
    }
    Add-Check
    if (@('pose', 'fit', 'model_identity', 'appearance', 'other') -notcontains [string]$Document.asset_kind) {
        Add-ContractError "Invalid source asset kind in $($Path): $($Document.asset_kind)"
    }
    Test-ModularLifecycle -Value ([string]$Document.lifecycle_status) -Context $Path
    $resolved = Resolve-ContainedPath -BaseDirectory $script:repositoryRootFull -RelativePath ([string]$Document.relative_path) -Context "$Path relative_path"
    Test-ModularHash -Value ([string]$Document.sha256) -Context "$Path sha256" | Out-Null
    Test-DateTimeValue -Value ([string]$Document.created_at) -Context "$Path created_at"
    Add-Check
    if ([long]$Document.byte_length -lt 1) { Add-ContractError "Source asset byte_length must be positive: $Path" }
    Add-Check
    if (@('model_identity', 'appearance') -contains [string]$Document.asset_kind -and [string]$Document.sensitivity -ne 'sensitive') {
        Add-ContractError "Model and appearance assets must be sensitive: $Path"
    }
    if ($CheckFiles -and $null -ne $resolved) {
        Add-Check
        if (-not (Test-Path -LiteralPath $resolved -PathType Leaf)) {
            Add-ContractError "Missing source asset file: $resolved"
        }
        else {
            $item = Get-Item -LiteralPath $resolved
            Add-Check
            if ($item.Length -ne [long]$Document.byte_length) { Add-ContractError "Source asset byte length mismatch: $resolved" }
            $actualHash = Get-Sha256File -Path $resolved
            Add-Check
            if ("sha256:$actualHash" -ne [string]$Document.sha256) { Add-ContractError "Source asset hash mismatch: $resolved" }
        }
    }
}

function Test-ActionCardDocument {
    param([object]$Document, [string]$Path)
    if (-not (Test-ModularDocumentBase -Document $Document -Path $Path -ExpectedType 'action_card')) { return }
    Add-Check
    if ([string]$Document.action_card_id -notmatch '^ACT-[A-Z0-9]+-[0-9]{4}$') { Add-ContractError "Invalid action card ID: $Path" }
    Test-SemanticVersion -Value ([string]$Document.version) -Context $Path | Out-Null
    Add-Check
    if (@($Document.legacy_labels).Count -eq 0 -or @($Document.legacy_labels | Sort-Object -Unique).Count -ne @($Document.legacy_labels).Count) {
        Add-ContractError "Action card requires unique legacy labels: $Path"
    }
    Add-Check
    if (@("H", "T", "F", "B", "other") -notcontains [string]$Document.action_family) { Add-ContractError "Invalid action family: $Path" }
    Test-ModularLifecycle -Value ([string]$Document.lifecycle_status) -Context $Path
    Test-ModularSourceStatus -Value ([string]$Document.source_status) -Context $Path
    Add-Check
    if ([string]$Document.source_language -ne 'zh-CN' -or @($Document.synced_languages) -notcontains 'en-US') {
        Add-ContractError "Action card must use zh-CN master and en-US sync: $Path"
    }
    Add-Check
    if ($Document.source_status -eq 'complete' -and @($Document.source_asset_references).Count -eq 0) {
        Add-ContractError "Complete action card requires source assets: $Path"
    }
    Add-Check
    if ($Document.lifecycle_status -eq 'verified' -and $Document.source_status -ne 'complete') {
        Add-ContractError "Verified action card must have complete source evidence: $Path"
    }
    foreach ($sourceReference in @($Document.source_asset_references)) {
        Add-Check
        if ([string]$sourceReference -notmatch '^SRC-[A-Z0-9]+-[0-9]{4}$') { Add-ContractError "Invalid action-card source reference in $($Path): $sourceReference" }
    }
    foreach ($field in @('body', 'hands', 'head', 'gaze', 'expression', 'hair_state', 'change_summary')) {
        Test-ModularBilingualText -Value (Get-PropertyValue -Object $Document -Name $field) -Context "$Path $field"
    }
    foreach ($field in @('core_locks', 'adaptable_fields')) {
        Test-ModularBilingualText -Value (Get-PropertyValue -Object $Document -Name $field) -Context "$Path $field" -AllowEmptyLists
    }
    foreach ($setReference in @($Document.allowed_action_sets)) {
        Add-Check
        if ([string]$setReference -notmatch '^ASET-[A-Z0-9]+-[0-9]{3}@\d+\.\d+\.\d+(?:-[0-9A-Za-z.-]+)?$') { Add-ContractError "Invalid action-set reference in $($Path): $setReference" }
    }
    foreach ($hashProperty in @($Document.content_hashes.PSObject.Properties)) {
        Test-RelativePath -Value $hashProperty.Name -Context "$Path content_hashes" | Out-Null
        Test-ModularHash -Value ([string]$hashProperty.Value) -Context "$Path content_hashes.$($hashProperty.Name)" | Out-Null
    }
    Test-DateTimeValue -Value ([string]$Document.created_at) -Context "$Path created_at"
    Test-DateTimeValue -Value ([string]$Document.updated_at) -Context "$Path updated_at"
}

function Test-ActionSetDocument {
    param([object]$Document, [string]$Path)
    if (-not (Test-ModularDocumentBase -Document $Document -Path $Path -ExpectedType 'action_set')) { return }
    Add-Check
    if ([string]$Document.action_set_id -notmatch '^ASET-[A-Z0-9]+-[0-9]{3}$') { Add-ContractError "Invalid action set ID: $Path" }
    Test-SemanticVersion -Value ([string]$Document.version) -Context $Path | Out-Null
    Test-ModularLifecycle -Value ([string]$Document.lifecycle_status) -Context $Path
    Test-ModularBilingualText -Value $Document.display_name -Context "$Path display_name"
    Test-ModularBilingualText -Value $Document.purpose -Context "$Path purpose"
    Test-ModularBilingualText -Value $Document.change_summary -Context "$Path change_summary"
    Add-Check
    if (@($Document.member_action_cards).Count -eq 0) { Add-ContractError "Action set has no members: $Path" }
    Add-Check
    if ([string]$Document.member_order_semantics -ne "ordered") { Add-ContractError "Action set member order must be semantic: $Path" }
    if ($null -ne $Document.rotation_policy) {
        Add-Check
        if ([int]$Document.rotation_policy.variation_count -lt 1 -or [int]$Document.rotation_policy.selection_count -lt 1 -or [int]$Document.rotation_policy.start_step -lt 1) {
            Add-ContractError "Action set rotation values must be positive: $Path"
        }
        Add-Check
        if (@($Document.rotation_policy.slot_start_offsets).Count -ne [int]$Document.rotation_policy.selection_count) {
            Add-ContractError "Action set slot offsets must match selection_count: $Path"
        }
    }
    $selfReference = "$($Document.action_set_id)@$($Document.version)"
    foreach ($reference in @($Document.member_action_cards)) {
        Add-Check
        if ([string]$reference -notmatch '^ACT-[A-Z0-9]+-[0-9]{4}@\d+\.\d+\.\d+(?:-[0-9A-Za-z.-]+)?$') { Add-ContractError "Invalid action-card reference in $($Path): $reference" }
    }
    foreach ($reference in @($Document.inherited_sets)) {
        Add-Check
        if ([string]$reference -notmatch '^ASET-[A-Z0-9]+-[0-9]{3}@\d+\.\d+\.\d+(?:-[0-9A-Za-z.-]+)?$') { Add-ContractError "Invalid inherited action-set reference in $($Path): $reference" }
        Add-Check
        if ([string]$reference -eq $selfReference) { Add-ContractError "Action set may not inherit itself: $Path" }
    }
    Test-ModularHash -Value ([string]$Document.content_hash) -Context "$Path content_hash" | Out-Null
    Test-DateTimeValue -Value ([string]$Document.created_at) -Context "$Path created_at"
}

function Test-ModelProfileDocument {
    param([object]$Document, [string]$Path)
    if (-not (Test-ModularDocumentBase -Document $Document -Path $Path -ExpectedType 'model_profile')) { return }
    Add-Check
    if ([string]$Document.model_id -notmatch '^MODEL-[0-9]{4}$') { Add-ContractError "Invalid model ID: $Path" }
    Test-ModularLifecycle -Value ([string]$Document.lifecycle_status) -Context $Path
    Test-ModularSourceStatus -Value ([string]$Document.source_status) -Context $Path
    Add-Check
    if ([string]$Document.sensitivity -ne 'sensitive') { Add-ContractError "Model profile must be sensitive: $Path" }
    Add-Check
    if ($Document.source_status -eq 'complete' -and @($Document.identity_source_assets).Count -eq 0) { Add-ContractError "Complete model profile requires identity assets: $Path" }
    Test-ModularBilingualText -Value $Document.identity_notes -Context "$Path identity_notes"
    Test-ModularHash -Value ([string]$Document.content_hash) -Context "$Path content_hash" | Out-Null
    Test-DateTimeValue -Value ([string]$Document.created_at) -Context "$Path created_at"
}

function Test-AppearanceProfileDocument {
    param([object]$Document, [string]$Path)
    if (-not (Test-ModularDocumentBase -Document $Document -Path $Path -ExpectedType 'appearance_profile')) { return }
    Add-Check
    if ([string]$Document.appearance_id -notmatch '^LOOK-[0-9]{4}$') { Add-ContractError "Invalid appearance ID: $Path" }
    Test-SemanticVersion -Value ([string]$Document.version) -Context $Path | Out-Null
    Add-Check
    if ([string]$Document.model_reference -notmatch '^MODEL-[0-9]{4}$') { Add-ContractError "Invalid appearance model reference: $Path" }
    Test-ModularLifecycle -Value ([string]$Document.lifecycle_status) -Context $Path
    Test-ModularSourceStatus -Value ([string]$Document.source_status) -Context $Path
    Add-Check
    if ($Document.source_status -eq 'complete' -and @($Document.appearance_source_assets).Count -eq 0) { Add-ContractError "Complete appearance requires source assets: $Path" }
    Add-Check
    if ($Document.lifecycle_status -eq 'verified' -and $Document.source_status -ne 'complete') { Add-ContractError "Verified appearance must have complete source evidence: $Path" }
    Test-ModularBilingualText -Value $Document.change_summary -Context "$Path change_summary"
    Test-ModularHash -Value ([string]$Document.content_hash) -Context "$Path content_hash" | Out-Null
    Test-DateTimeValue -Value ([string]$Document.created_at) -Context "$Path created_at"
}


# Batch schema 3 and fusion schema 4 retain their own evidence contracts.
function Test-CompiledIdentity {
    param([object]$Document,[string]$Path,[string]$ExpectedType)
    $null = Test-ModularDocumentBase -Document $Document -Path $Path -ExpectedType $ExpectedType -AllowedSchemaVersions @(3,4)
    Add-Check
    if ([string]$Document.prompt_id -notmatch '^MP-[A-Z0-9]+(?:-[A-Z0-9]+)+-[0-9]{3}$') { Add-ContractError "Invalid compiled Prompt ID: $Path" }
    Test-SemanticVersion -Value ([string]$Document.version) -Context $Path | Out-Null
    $versionRoot = Split-Path -Parent (Split-Path -Parent $Path)
    $manifest = Read-JsonFile (Join-Path $versionRoot 'manifest.json')
    Add-Check
    if ($null -eq $manifest -or $manifest.prompt_id -cne $Document.prompt_id -or $manifest.version -cne $Document.version) { Add-ContractError "Compiled identity differs from Manifest: $Path" }
    $architecture = if ([int]$Document.schema_version -eq 3) { 'batch_compiled_modular_v3' } else { 'fusion_current_v1' }
    Add-Check
    if ($manifest.source_architecture_contract.architecture -cne $architecture) { Add-ContractError "Compiled schema/Manifest architecture mismatch: $Path" }
}
function Test-CompiledFile {
    param([string]$Base,[string]$Relative,[string]$Hash,[string]$Context,[Nullable[long]]$ByteLength=$null)
    $file = Resolve-ContainedPath -BaseDirectory $Base -RelativePath $Relative -Context $Context
    $validHash = Test-ModularHash -Value $Hash -Context $Context
    if ($null -eq $file) { return }
    Add-Check
    if (-not (Test-Path -LiteralPath $file -PathType Leaf)) { Add-ContractError "Missing compiled dependency/artifact: $file"; return }
    if ($validHash) { Add-Check; if (('sha256:' + (Get-Sha256File $file)) -cne $Hash) { Add-ContractError "Compiled file hash mismatch: $file" } }
    if ($null -ne $ByteLength) { Add-Check; if ((Get-Item -LiteralPath $file).Length -ne $ByteLength) { Add-ContractError "Compiled byte length mismatch: $file" } }
}
function Test-CompiledAssembly {
    param([object]$Document,[string]$Path)
    Test-CompiledIdentity $Document $Path 'prompt_source_package'
    $schema = [int]$Document.schema_version
    $architecture = if ($schema -eq 3) { 'batch_compiled_modular_v3' } else { 'fusion_current_v1' }
    Add-Check
    if ($Document.architecture -cne $architecture) { Add-ContractError "Compiled assembly architecture mismatch: $Path" }
    Add-Check
    if ($Document.modular_state -ne 'canonical' -or $Document.canonical_authorization.state -ne 'approved') { Add-ContractError "Compiled canonical package lacks explicit approval: $Path" }
    Add-Check
    if ($Document.source_language -ne 'zh-CN' -or @($Document.synced_languages) -notcontains 'en-US') { Add-ContractError "Compiled package requires bilingual language contract: $Path" }
    Test-SemanticVersion -Value ([string]$Document.parent_version) -Context "$Path parent_version" | Out-Null
    $versionRoot = Split-Path -Parent (Split-Path -Parent $Path)
    $map = Read-JsonFile (Join-Path $versionRoot 'source/module-map.json')
    Add-Check
    if ($map.prompt_id -cne $Document.prompt_id -or $map.version -cne $Document.version -or $map.schema_version -ne $schema) { Add-ContractError "Compiled module-map identity/schema mismatch: $Path" }
    $languageNames = @{}
    foreach ($language in @('zh-CN','en-US')) {
        $modules = @((Get-PropertyValue $Document.ordered_modules $language))
        Add-Check
        if ($modules.Count -eq 0 -or @($modules | Sort-Object -Unique).Count -ne $modules.Count) { Add-ContractError "Compiled module list empty or duplicated: $Path $language" }
        $languageNames[$language] = @($modules | ForEach-Object { [IO.Path]::GetFileName([string]$_) })
        foreach ($relative in $modules) {
            $name = [IO.Path]::GetFileName([string]$relative)
            $entry = @($map.modules | Where-Object { $_.name -ceq $name })
            Add-Check
            if ($entry.Count -ne 1) { Add-ContractError "Compiled module map missing/ambiguous: $Path $name"; continue }
            $record = Get-PropertyValue $entry[0] $language
            Test-CompiledFile $versionRoot ([string]$relative) ([string]$record.sha256) "$Path $language/$name" ([long]$record.byte_length)
            $source = Get-PropertyValue $Document.module_sources $name
            Add-Check
            if (@('rule','generated','rule_template','current_resource_generated') -notcontains [string]$source.kind -or $source.editable -isnot [bool]) { Add-ContractError "Invalid compiled module source policy: $Path $name" }
            if ($schema -eq 4) { Add-Check; if ($source.editable -ne $false -or @('generated','rule_template','current_resource_generated') -notcontains [string]$source.kind) { Add-ContractError "Fusion module cannot use old direct-edit flow: $Path $name" } }
            if ($schema -eq 4 -and $source.kind -eq 'rule_template') {
                $editableSource = ([string]$source.editable_source).Replace('{language}', $language)
                Add-Check
                if ($editableSource -cne "source/rules/$language/$name") { Add-ContractError "Invalid editable rule source: $Path $name" }
                $rulePath = Resolve-ContainedPath $versionRoot $editableSource "$Path editable rule source"
                Add-Check
                if ($null -eq $rulePath -or -not (Test-Path -LiteralPath $rulePath -PathType Leaf)) { Add-ContractError "Missing editable rule source: $Path $name" }
            }
        }
    }
    Add-Check
    if (($languageNames['zh-CN'] -join ',') -cne ($languageNames['en-US'] -join ',')) { Add-ContractError "Compiled bilingual module order differs: $Path" }
    if ($schema -eq 3) {
        foreach ($relative in @($Document.data_files)) {
            $dataPath = Resolve-ContainedPath -BaseDirectory $versionRoot -RelativePath "source/data/$relative" -Context "$Path data_files"
            if ($null -ne $dataPath) { $null = Read-JsonFile $dataPath }
        }
        Test-RelativePath -Value ([string]$Document.builder) -Context "$Path builder" | Out-Null
        # The original read-only compiler validates resource hashes, condition coverage,
        # nine shots, all V codes, reviewed sources and exact bilingual rebuilding.
        # Isolate its StrictMode from the legacy optional-property contracts in this script.
        try {
            & {
                param($Root,$PromptId,$Version)
                . (Join-Path $Root 'scripts/modular-prompt/BatchPlanner.Core.ps1')
                $package = Get-BPPackage $Root $PromptId $Version
                $report = Read-BPJson (Join-Path $package.VersionRoot 'source/generated-artifacts.json')
                foreach ($entry in $package.InputHashes.GetEnumerator()) {
                    $expected = Get-BPProperty $report.input_hashes ([string]$entry.Key)
                    Assert-BP ($expected -ceq $entry.Value) "Build input ledger changed: $($entry.Key)"
                }
                Assert-BP ($report.build_id -ceq ('BUILD-' + (Get-BPFingerprint $package.InputHashes).Substring(7,16))) 'Batch build ID does not match its inputs.'
            } $script:repositoryRootFull ([string]$Document.prompt_id) ([string]$Document.version)
            Add-Check
        } catch { Add-ContractError "Batch planner source/rebuild validation failed for $($Path): $($_.Exception.Message)" }
    } elseif ($schema -eq 4) {
        $script:hasFusionPackage = $true
        foreach ($language in @('zh-CN','en-US')) {
            $header = [string](Get-PropertyValue $Document.header $language)
            Add-Check
            if (-not $header.StartsWith("# $($Document.prompt_id)@$($Document.version)#$language")) { Add-ContractError "Fusion header lacks stable reference: $Path $language" }
            $builder = [Text.StringBuilder]::new($header)
            foreach ($relative in @((Get-PropertyValue $Document.ordered_modules $language))) {
                $file = Resolve-ContainedPath $versionRoot ([string]$relative) "$Path reconstruction"
                if ($null -ne $file -and (Test-Path -LiteralPath $file -PathType Leaf)) { $null = $builder.Append([IO.File]::ReadAllText($file)); $null = $builder.Append([char]10) }
            }
            $bodyPath = Join-Path $versionRoot "prompt.$language.md"
            Add-Check
            if (-not (Test-Path -LiteralPath $bodyPath -PathType Leaf) -or [IO.File]::ReadAllText($bodyPath) -cne $builder.ToString()) { Add-ContractError "Fusion modules do not reconstruct complete prompt: $Path $language" }
        }
    }
}
function Test-CompiledResourceLock {
    param([object]$Document,[string]$Path)
    $schema = [int]$Document.schema_version
    $type = if ($schema -eq 4) { 'current_resource_dependency_lock' } else { 'resource_lock' }
    Test-CompiledIdentity $Document $Path $type
    if ($schema -eq 3) {
        Add-Check
        if (@($Document.files.PSObject.Properties).Count -eq 0) { Add-ContractError "Batch resource lock contains no file hashes: $Path" }
        foreach ($file in @($Document.files.PSObject.Properties)) { Test-CompiledFile $script:repositoryRootFull $file.Name ([string]$file.Value) "$Path locked file" }
        foreach ($reference in @($Document.action_card_references) + @($Document.action_set_references) + @($Document.fit_card_references)) {
            Add-Check
            if ([string]$reference -notmatch '^(?:ACT|ASET|FIT)-[A-Z0-9-]+@\d+\.\d+\.\d+$') { Add-ContractError "Invalid batch locked version reference: $reference" }
        }
    } elseif ($schema -eq 4) {
        Add-Check
        if ($Document.architecture -ne 'fusion_current_v1') { Add-ContractError "Fusion resource lock architecture mismatch: $Path" }
        Test-ModularHash ([string]$Document.fingerprint) "$Path fingerprint" | Out-Null
        $ids = [Collections.Generic.HashSet[string]]::new([StringComparer]::Ordinal)
        foreach ($dependency in @($Document.dependencies)) {
            Add-Check
            if (-not $ids.Add([string]$dependency.id) -or [string]$dependency.id -notmatch '^(?:ACT|ASET|FIT)-[A-Z0-9-]+$') { Add-ContractError "Invalid/duplicate current dependency: $Path $($dependency.id)" }
            Add-Check
            if (($dependency.schema_version -ne 2 -and -not ($dependency.schema_version -eq 3 -and $dependency.resource_type -eq 'action_card' -and [string]$dependency.id -match '^ACT-')) -or $dependency.revision -isnot [ValueType] -or $dependency.revision -lt 0) { Add-ContractError "Invalid current dependency revision/schema: $Path" }
            Test-ModularHash ([string]$dependency.content_hash) "$Path dependency $($dependency.id)" | Out-Null
        }
        foreach ($id in @($Document.expanded_ids)) { Add-Check; if (-not $ids.Contains([string]$id)) { Add-ContractError "Expanded action missing from fusion lock: $id" } }
        # Current resource updates intentionally do not invalidate a historical fusion.
    }
}
function Test-CompiledArtifacts {
    param([object]$Document,[string]$Path)
    Test-CompiledIdentity $Document $Path 'generated_artifacts'
    $schema = [int]$Document.schema_version
    $pattern = if ($schema -eq 3) { '^BUILD-[0-9a-f]{16}$' } else { '^BUILD-[0-9]{16,30}-[0-9]+(?:-[0-9]+)?$' }
    Add-Check
    if ([string]$Document.build_id -notmatch $pattern) { Add-ContractError "Invalid compiled build ID: $Path" }
    Test-SemanticVersion ([string]$Document.builder_version) "$Path builder_version" | Out-Null
    Test-DateTimeValue ([string]$Document.generated_at) "$Path generated_at"
    Add-Check
    if (@('passed','blocked','failed') -notcontains $Document.validation_state) { Add-ContractError "Invalid compiled build status: $Path" }
    Add-Check
    if ($Document.validation_state -eq 'passed' -and ($Document.direct_edit_detected -ne $false -or @($Document.blockers).Count -gt 0)) { Add-ContractError "Passed compiled build contains blockers/direct edits: $Path" }
    $versionRoot = Split-Path -Parent (Split-Path -Parent $Path)
    $manifest = Read-JsonFile (Join-Path $versionRoot 'manifest.json')
    foreach ($language in @('zh-CN','en-US')) {
        $artifact = Get-PropertyValue $Document.artifacts $language
        Test-CompiledFile $versionRoot ([string]$artifact.path) ([string]$artifact.sha256) "$Path $language artifact" ([long]$artifact.byte_length)
        Add-Check
        if ((Get-PropertyValue $manifest.content_hashes ([string]$artifact.path)) -cne $artifact.sha256) { Add-ContractError "Build/Manifest artifact hash disagreement: $Path $language" }
        if ($schema -eq 3 -and $Document.baseline_comparison.state -eq 'exact') {
            Add-Check
            if ((Get-PropertyValue $Document.baseline_comparison.expected_hashes $language) -cne $artifact.sha256 -or (Get-PropertyValue $Document.baseline_comparison.actual_hashes $language) -cne $artifact.sha256) { Add-ContractError "Batch exact-baseline hash mismatch: $Path $language" }
        }
    }
    if ($schema -eq 4) {
        Add-Check
        if ($Document.architecture -ne 'fusion_current_v1') { Add-ContractError "Fusion build architecture mismatch: $Path" }
        Test-ModularHash ([string]$Document.fingerprint) "$Path fingerprint" | Out-Null
        Test-ModularHash ([string]$Document.compiler_hash) "$Path compiler_hash" | Out-Null
    }
}

function Test-PromptSourcePackageDocument {
    param([object]$Document, [string]$Path)
    if ([int](Get-PropertyValue $Document 'schema_version') -ge 3) { Test-CompiledAssembly $Document $Path; return }
    if (-not (Test-ModularDocumentBase -Document $Document -Path $Path -ExpectedType 'prompt_source_package' -AllowedSchemaVersions @(1, 2))) { return }
    Add-Check
    if ([string]$Document.prompt_id -notmatch '^MP-[A-Z0-9]+(?:-[A-Z0-9]+)+-[0-9]{3}$') { Add-ContractError "Invalid modular Prompt ID: $Path" }
    Test-SemanticVersion -Value ([string]$Document.version) -Context $Path | Out-Null
    Add-Check
    if (@('legacy', 'shadow', 'canonical', 'blocked') -notcontains [string]$Document.modular_state) { Add-ContractError "Invalid modular state: $Path" }
    Add-Check
    if ([string]$Document.source_language -ne 'zh-CN' -or @($Document.synced_languages) -notcontains 'en-US') { Add-ContractError "Prompt source package must use zh-CN master and en-US sync: $Path" }
    foreach ($language in @('zh-CN', 'en-US')) {
        $modules = @((Get-PropertyValue -Object $Document.ordered_modules -Name $language))
        Add-Check
        if ($modules.Count -eq 0) { Add-ContractError "Prompt source package has no $language modules: $Path" }
        Add-Check
        if (@($modules | Sort-Object -Unique).Count -ne $modules.Count) { Add-ContractError "Prompt source package repeats a $language module: $Path" }
        foreach ($modulePath in $modules) { Test-RelativePath -Value ([string]$modulePath) -Context "$Path ordered_modules.$language" | Out-Null }
        Test-ModularHash -Value ([string](Get-PropertyValue -Object $Document.baseline_hashes -Name $language)) -Context "$Path baseline_hashes.$language" | Out-Null
    }
    foreach ($dataPath in @($Document.structured_data_files)) { Test-RelativePath -Value ([string]$dataPath) -Context "$Path structured_data_files" | Out-Null }
    Test-RelativePath -Value ([string]$Document.resource_lock_file) -Context "$Path resource_lock_file" | Out-Null
    Test-RelativePath -Value ([string]$Document.generated_artifacts_file) -Context "$Path generated_artifacts_file" | Out-Null
    Test-SemanticVersion -Value ([string]$Document.builder_contract_version) -Context "$Path builder_contract_version" | Out-Null
    Add-Check
    if ($Document.modular_state -eq 'canonical' -and [string]$Document.canonical_authorization.state -ne 'approved') {
        Add-ContractError "Canonical Prompt source package lacks explicit approval: $Path"
    }
    Test-DateTimeValue -Value ([string]$Document.created_at) -Context "$Path created_at"
    Test-DateTimeValue -Value ([string]$Document.updated_at) -Context "$Path updated_at"
}

function Test-ResourceLockDocument {
    param([object]$Document, [string]$Path)
    if ([int](Get-PropertyValue $Document 'schema_version') -ge 3) { Test-CompiledResourceLock $Document $Path; return }
    if (-not (Test-ModularDocumentBase -Document $Document -Path $Path -ExpectedType 'resource_lock')) { return }
    Add-Check
    if ([string]$Document.prompt_id -notmatch '^MP-[A-Z0-9]+(?:-[A-Z0-9]+)+-[0-9]{3}$') { Add-ContractError "Invalid resource-lock Prompt ID: $Path" }
    Test-SemanticVersion -Value ([string]$Document.version) -Context $Path | Out-Null
    foreach ($reference in @($Document.action_set_references)) {
        Add-Check
        if ([string]$reference -notmatch '^ASET-[A-Z0-9]+-[0-9]{3}@\d+\.\d+\.\d+(?:-[0-9A-Za-z.-]+)?$') { Add-ContractError "Invalid locked action-set reference in $($Path): $reference" }
    }
    foreach ($reference in @($Document.action_card_references)) {
        Add-Check
        if ([string]$reference -notmatch '^ACT-[A-Z0-9]+-[0-9]{4}@\d+\.\d+\.\d+(?:-[0-9A-Za-z.-]+)?$') { Add-ContractError "Invalid locked action-card reference in $($Path): $reference" }
    }
    $sourceIds = [System.Collections.Generic.HashSet[string]]::new([StringComparer]::Ordinal)
    foreach ($source in @($Document.source_assets)) {
        Add-Check
        if ([string]$source.source_asset_id -notmatch '^SRC-[A-Z0-9]+-[0-9]{4}$') { Add-ContractError "Invalid locked source asset ID in $Path" }
        Add-Check
        if (-not $sourceIds.Add([string]$source.source_asset_id)) { Add-ContractError "Duplicate locked source asset in $($Path): $($source.source_asset_id)" }
        Test-ModularHash -Value ([string]$source.sha256) -Context "$Path source_assets.$($source.source_asset_id)" | Out-Null
    }
    Add-Check
    if (-not [string]::IsNullOrWhiteSpace([string]$Document.appearance_reference) -and [string]::IsNullOrWhiteSpace([string]$Document.model_reference)) {
        Add-ContractError "Appearance lock requires a model lock: $Path"
    }
    Test-DateTimeValue -Value ([string]$Document.locked_at) -Context "$Path locked_at"
    Add-Check
    if ([string]$Document.integrity.algorithm -ne 'sha256' -or [string]$Document.integrity.scope -ne 'canonical-json-excluding-integrity') {
        Add-ContractError "Resource lock has an unverifiable integrity scope: $Path"
    }
    Test-ModularHash -Value ([string]$Document.integrity.value) -Context "$Path integrity.value" | Out-Null
}

function Test-GeneratedArtifactsDocument {
    param([object]$Document, [string]$Path)
    if ([int](Get-PropertyValue $Document 'schema_version') -ge 3) { Test-CompiledArtifacts $Document $Path; return }
    if (-not (Test-ModularDocumentBase -Document $Document -Path $Path -ExpectedType 'generated_artifacts')) { return }
    Add-Check
    if ([string]$Document.build_id -notmatch '^BUILD-[0-9]{8}-[0-9]{3}$') { Add-ContractError "Invalid build ID: $Path" }
    Add-Check
    if ([string]$Document.prompt_id -notmatch '^MP-[A-Z0-9]+(?:-[A-Z0-9]+)+-[0-9]{3}$') { Add-ContractError "Invalid generated-artifacts Prompt ID: $Path" }
    Test-SemanticVersion -Value ([string]$Document.version) -Context $Path | Out-Null
    Test-SemanticVersion -Value ([string]$Document.builder_version) -Context "$Path builder_version" | Out-Null
    foreach ($hashProperty in @($Document.input_hashes.PSObject.Properties)) {
        Test-RelativePath -Value $hashProperty.Name -Context "$Path input_hashes" | Out-Null
        Test-ModularHash -Value ([string]$hashProperty.Value) -Context "$Path input_hashes.$($hashProperty.Name)" | Out-Null
    }
    foreach ($language in @('zh-CN', 'en-US')) {
        $artifact = Get-PropertyValue -Object $Document.artifacts -Name $language
        Test-RelativePath -Value ([string]$artifact.path) -Context "$Path artifacts.$language" | Out-Null
        Test-ModularHash -Value ([string]$artifact.sha256) -Context "$Path artifacts.$language" | Out-Null
        Add-Check
        if ([long]$artifact.byte_length -lt 0) { Add-ContractError "Negative artifact byte length in $Path" }
    }
    Test-DateTimeValue -Value ([string]$Document.generated_at) -Context "$Path generated_at"
    Add-Check
    if (@('passed', 'failed', 'blocked') -notcontains [string]$Document.validation_state) { Add-ContractError "Invalid build validation state: $Path" }
    Add-Check
    if ($Document.validation_state -eq 'passed' -and ($Document.direct_edit_detected -ne $false -or @($Document.blockers).Count -gt 0)) {
        Add-ContractError "Passed build cannot contain direct edits or blockers: $Path"
    }
    if ([string]$Document.baseline_comparison.state -eq 'exact') {
        foreach ($language in @('zh-CN', 'en-US')) {
            $expected = [string](Get-PropertyValue -Object $Document.baseline_comparison.expected_hashes -Name $language)
            $actual = [string](Get-PropertyValue -Object $Document.baseline_comparison.actual_hashes -Name $language)
            Add-Check
            if ($expected -ne $actual -or $actual -ne [string](Get-PropertyValue -Object $Document.artifacts -Name $language).sha256) {
                Add-ContractError "Exact baseline hashes disagree for $language in $Path"
            }
        }
    }
}

$script:repositoryRootFull = (Resolve-Path -LiteralPath $RepositoryRoot).Path
$registryPath = Join-Path $script:repositoryRootFull 'registry.json'
$script:registry = Read-JsonFile -Path $registryPath
if ($null -eq $script:registry) {
    throw 'Cannot validate Yuancipu contracts without registry.json.'
}

$schemaRoot = Join-Path $script:repositoryRootFull 'schemas\yuancipu'
$managementSchema = Read-JsonFile -Path (Join-Path $schemaRoot 'management-annotations.schema.json')
$skillSchema = Read-JsonFile -Path (Join-Path $schemaRoot 'skill-version-manifest.schema.json')
$localUiSchema = Read-JsonFile -Path (Join-Path $schemaRoot 'local-ui-state.schema.json')
$evaluationCaseV2Schema = Read-JsonFile -Path (Join-Path $schemaRoot 'evaluation-case-v2.schema.json')
$comparisonV2Schema = Read-JsonFile -Path (Join-Path $schemaRoot 'evaluation-comparison-v2.schema.json')
$modularSchemaRoot = Join-Path $schemaRoot 'modular-resources'
$modularSchemas = @()
foreach ($schemaName in @(
    'common.schema.json',
    'source-asset.schema.json',
    'action-card.schema.json',
    'action-set.schema.json',
    'model-profile.schema.json',
    'appearance-profile.schema.json',
    'prompt-source-package.schema.json',
    'prompt-source-package-v2.schema.json',
    'resource-lock.schema.json',
    'generated-artifacts.schema.json',
    'impact-report.schema.json',
    'module-metadata.schema.json',
    'pending-change-set.schema.json',
    'shot-blueprint.schema.json',
    'variation-rotation.schema.json'
)) {
    $modularSchemas += Read-JsonFile -Path (Join-Path $modularSchemaRoot $schemaName)
}
foreach ($schema in @($managementSchema, $skillSchema, $localUiSchema, $evaluationCaseV2Schema, $comparisonV2Schema) + $modularSchemas) {
    if ($null -eq $schema) {
        continue
    }
    Add-Check
    if ([string](Get-PropertyValue -Object $schema -Name '$schema') -ne 'https://json-schema.org/draft/2020-12/schema') {
        Add-ContractError 'Yuancipu schemas must use JSON Schema Draft 2020-12.'
    }
}

if (-not $SkipExamples) {
    $managementExamplePath = Join-Path $schemaRoot 'examples\management-annotations.example.json'
    $managementExample = Read-JsonFile -Path $managementExamplePath
    Test-ManagementDocument -Document $managementExample -Path $managementExamplePath

    $skillExamplePath = Join-Path $schemaRoot 'examples\skill-version-manifest.example.json'
    $skillExample = Read-JsonFile -Path $skillExamplePath
    Test-SkillManifest -Manifest $skillExample -Path $skillExamplePath -VersionDirectory (Split-Path -Parent $skillExamplePath)

    $localUiExamplePath = Join-Path $schemaRoot 'examples\local-ui-state.example.json'
    $localUiExample = Read-JsonFile -Path $localUiExamplePath
    Test-LocalUiState -Document $localUiExample -Path $localUiExamplePath

    $caseV2ExamplePath = Join-Path $schemaRoot 'examples\evaluation-case-v2.example.json'
    $caseV2Example = Read-JsonFile -Path $caseV2ExamplePath
    Test-EvaluationCaseDocument -Document $caseV2Example -Path $caseV2ExamplePath

    $comparisonV2ExamplePath = Join-Path $schemaRoot 'examples\evaluation-comparison-v2.example.json'
    $comparisonV2Example = Read-JsonFile -Path $comparisonV2ExamplePath
    Test-ComparisonDocument -Document $comparisonV2Example -Path $comparisonV2ExamplePath

    $modularExampleRoot = Join-Path $schemaRoot 'examples\modular-resources'
    $sourceAssetExamples = @()
    foreach ($sourceAssetExamplePath in @(Get-ChildItem -LiteralPath $modularExampleRoot -Filter 'source-asset.*.example.json' -File | Select-Object -ExpandProperty FullName)) {
        $sourceAssetExample = Read-JsonFile -Path $sourceAssetExamplePath
        Test-SourceAssetDocument -Document $sourceAssetExample -Path $sourceAssetExamplePath
        $sourceAssetExamples += $sourceAssetExample
    }
    Add-Check
    if ($sourceAssetExamples.Count -lt 3) {
        Add-ContractError 'Modular examples require pose, model identity, and appearance source assets.'
    }

    $actionCardExamplePath = Join-Path $modularExampleRoot 'action-card.example.json'
    $actionCardExample = Read-JsonFile -Path $actionCardExamplePath
    Test-ActionCardDocument -Document $actionCardExample -Path $actionCardExamplePath

    $actionSetExamplePath = Join-Path $modularExampleRoot 'action-set.example.json'
    $actionSetExample = Read-JsonFile -Path $actionSetExamplePath
    Test-ActionSetDocument -Document $actionSetExample -Path $actionSetExamplePath

    $modelExamplePath = Join-Path $modularExampleRoot 'model-profile.example.json'
    $modelExample = Read-JsonFile -Path $modelExamplePath
    Test-ModelProfileDocument -Document $modelExample -Path $modelExamplePath

    $appearanceExamplePath = Join-Path $modularExampleRoot 'appearance-profile.example.json'
    $appearanceExample = Read-JsonFile -Path $appearanceExamplePath
    Test-AppearanceProfileDocument -Document $appearanceExample -Path $appearanceExamplePath

    $sourcePackageExamplePath = Join-Path $modularExampleRoot 'prompt-source-package.example.json'
    $sourcePackageExample = Read-JsonFile -Path $sourcePackageExamplePath
    Test-PromptSourcePackageDocument -Document $sourcePackageExample -Path $sourcePackageExamplePath

    $resourceLockExamplePath = Join-Path $modularExampleRoot 'resource-lock.example.json'
    $resourceLockExample = Read-JsonFile -Path $resourceLockExamplePath
    Test-ResourceLockDocument -Document $resourceLockExample -Path $resourceLockExamplePath

    $generatedArtifactsExamplePath = Join-Path $modularExampleRoot 'generated-artifacts.example.json'
    $generatedArtifactsExample = Read-JsonFile -Path $generatedArtifactsExamplePath
    Test-GeneratedArtifactsDocument -Document $generatedArtifactsExample -Path $generatedArtifactsExamplePath

    $sourceById = @{}
    foreach ($sourceAsset in $sourceAssetExamples) {
        $sourceById[[string]$sourceAsset.source_asset_id] = $sourceAsset
    }
    foreach ($sourceReference in @($actionCardExample.source_asset_references)) {
        Add-Check
        if (-not $sourceById.ContainsKey([string]$sourceReference)) {
            Add-ContractError "Action-card example references an unavailable source asset: $sourceReference"
        }
    }
    $actionCardReference = "$($actionCardExample.action_card_id)@$($actionCardExample.version)"
    $actionSetReference = "$($actionSetExample.action_set_id)@$($actionSetExample.version)"
    Add-Check
    if (@($actionSetExample.member_action_cards) -notcontains $actionCardReference) {
        Add-ContractError 'Action-set example does not include the example action card.'
    }
    Add-Check
    if (@($actionCardExample.allowed_action_sets) -notcontains $actionSetReference) {
        Add-ContractError 'Action-card example does not allow the example action set.'
    }
    foreach ($sourceReference in @($modelExample.identity_source_assets)) {
        Add-Check
        if (-not $sourceById.ContainsKey([string]$sourceReference) -or [string]$sourceById[[string]$sourceReference].asset_kind -ne 'model_identity') {
            Add-ContractError "Model example requires a model_identity source asset: $sourceReference"
        }
    }
    foreach ($sourceReference in @($appearanceExample.appearance_source_assets)) {
        Add-Check
        if (-not $sourceById.ContainsKey([string]$sourceReference) -or [string]$sourceById[[string]$sourceReference].asset_kind -ne 'appearance') {
            Add-ContractError "Appearance example requires an appearance source asset: $sourceReference"
        }
    }
    Add-Check
    if ([string]$appearanceExample.model_reference -ne [string]$modelExample.model_id) {
        Add-ContractError 'Appearance example does not belong to the example model.'
    }
    Add-Check
    if ([string]$resourceLockExample.prompt_id -ne [string]$sourcePackageExample.prompt_id -or [string]$resourceLockExample.version -ne [string]$sourcePackageExample.version) {
        Add-ContractError 'Resource-lock and Prompt source-package examples identify different Prompt versions.'
    }
    Add-Check
    if (@($resourceLockExample.action_set_references) -notcontains $actionSetReference -or @($resourceLockExample.action_card_references) -notcontains $actionCardReference) {
        Add-ContractError 'Resource-lock example does not pin the example action set and action card.'
    }
    foreach ($lockedSource in @($resourceLockExample.source_assets)) {
        Add-Check
        if (-not $sourceById.ContainsKey([string]$lockedSource.source_asset_id)) {
            Add-ContractError "Resource-lock example references an unavailable source asset: $($lockedSource.source_asset_id)"
        }
        elseif ([string]$sourceById[[string]$lockedSource.source_asset_id].sha256 -ne [string]$lockedSource.sha256) {
            Add-ContractError "Resource-lock example has a source hash mismatch: $($lockedSource.source_asset_id)"
        }
    }
    Add-Check
    if ([string]$generatedArtifactsExample.prompt_id -ne [string]$sourcePackageExample.prompt_id -or [string]$generatedArtifactsExample.version -ne [string]$sourcePackageExample.version) {
        Add-ContractError 'Generated-artifacts and Prompt source-package examples identify different Prompt versions.'
    }
}

$humanScoreTemplatePath = Join-Path $script:repositoryRootFull 'templates\evaluation\human-score.template.json'
$humanScoreTemplate = Read-JsonFile -Path $humanScoreTemplatePath
if ($null -ne $humanScoreTemplate) {
    Add-Check
    if ([string]$humanScoreTemplate.run_id -notmatch '^RUN-') {
        Add-ContractError "Invalid human score template run_id: $humanScoreTemplatePath"
    }
    Test-RunInitialAssessment -Assessment (Get-PropertyValue -Object $humanScoreTemplate -Name 'initial_assessment') -Path $humanScoreTemplatePath -Required
}
Add-Check
if (-not (Test-Path -LiteralPath (Join-Path $script:repositoryRootFull 'scripts\Set-YuancipuRunInitialAssessment.ps1') -PathType Leaf)) {
    Add-ContractError 'Run initial assessment save script is missing.'
}

$gitIgnorePath = Join-Path $script:repositoryRootFull '.gitignore'
Add-Check
if (-not (Test-Path -LiteralPath $gitIgnorePath -PathType Leaf) -or (Get-Content -LiteralPath $gitIgnorePath -Raw -Encoding UTF8) -notmatch '(?m)^\.fr-meta-prompt/$') {
    Add-ContractError '.gitignore must ignore the complete .fr-meta-prompt/ local state root.'
}

$localUiStatePath = Join-Path $script:repositoryRootFull '.fr-meta-prompt\yuancipu\ui-state.json'
if (Test-Path -LiteralPath $localUiStatePath -PathType Leaf) {
    $localUiState = Read-JsonFile -Path $localUiStatePath
    Test-LocalUiState -Document $localUiState -Path $localUiStatePath -RequireRegistryMatch
}

$promptsRoot = Join-Path $script:repositoryRootFull 'prompts'
foreach ($managementPath in @(Get-ChildItem -LiteralPath $promptsRoot -Recurse -Filter 'management.json' -File -ErrorAction SilentlyContinue | Select-Object -ExpandProperty FullName)) {
    $management = Read-JsonFile -Path $managementPath
    Test-ManagementDocument -Document $management -Path $managementPath -RequireRegistryMatch
}

foreach ($family in @($script:registry.prompt_families)) {
    foreach ($versionRecord in @($family.versions)) {
        $manifestPath = Join-Path $script:repositoryRootFull ($versionRecord.manifest -replace '/', '\')
        $manifest = Read-JsonFile -Path $manifestPath
        if ($null -eq $manifest) {
            continue
        }
        $contentType = [string](Get-PropertyValue -Object $manifest -Name 'content_type')
        if ([string]::IsNullOrWhiteSpace($contentType)) {
            $contentType = 'prompt'
        }
        Add-Check
        if (@('prompt', 'skill') -notcontains $contentType) {
            Add-ContractError "Unsupported content_type in manifest: $manifestPath"
        }
        if ($contentType -eq 'skill') {
            Test-SkillManifest -Manifest $manifest -Path $manifestPath -VersionDirectory (Split-Path -Parent $manifestPath) -RegistryRecord $versionRecord -RequireRegistryMatch -CheckFiles
        }
    }
}

foreach ($caseRecord in @($script:registry.evaluation_cases)) {
    $casePath = Join-Path $script:repositoryRootFull (($caseRecord.path + '/case.json') -replace '/', '\')
    $caseDocument = Read-JsonFile -Path $casePath
    Test-EvaluationCaseDocument -Document $caseDocument -Path $casePath -RegistryRecord $caseRecord -RequireRegistryMatch -CheckFiles
}

foreach ($comparisonRecord in @($script:registry.comparisons)) {
    $comparisonPath = Join-Path $script:repositoryRootFull (($comparisonRecord.path + '/comparison.json') -replace '/', '\')
    $comparisonDocument = Read-JsonFile -Path $comparisonPath
    Test-ComparisonDocument -Document $comparisonDocument -Path $comparisonPath -RegistryRecord $comparisonRecord -RequireRegistryMatch
}

foreach ($runRecord in @($script:registry.evaluation_runs)) {
    $humanScorePath = Join-Path $script:repositoryRootFull (($runRecord.path + '/evaluation/human-score.json') -replace '/', '\')
    if (-not (Test-Path -LiteralPath $humanScorePath -PathType Leaf)) {
        continue
    }
    $humanScore = Read-JsonFile -Path $humanScorePath
    if ($null -ne $humanScore) {
        Test-RunInitialAssessment -Assessment (Get-PropertyValue -Object $humanScore -Name 'initial_assessment') -Path $humanScorePath
    }
}

# Modular resources are opt-in. Existing repositories without these directories
# remain valid; once an object exists, its manifest is validated.
$resourcesRoot = Join-Path $script:repositoryRootFull 'resources'
if (Test-Path -LiteralPath $resourcesRoot -PathType Container) {
    foreach ($manifestPath in @(Get-ChildItem -LiteralPath (Join-Path $resourcesRoot 'source-assets') -Recurse -Filter 'manifest.json' -File -ErrorAction SilentlyContinue | Select-Object -ExpandProperty FullName)) {
        $document = Read-JsonFile -Path $manifestPath
        Test-SourceAssetDocument -Document $document -Path $manifestPath -CheckFiles
    }
    foreach ($manifestPath in @(Get-ChildItem -LiteralPath (Join-Path $resourcesRoot 'action-cards') -Recurse -Filter 'manifest.json' -File -ErrorAction SilentlyContinue | Select-Object -ExpandProperty FullName)) {
        $document = Read-JsonFile -Path $manifestPath
        Test-ActionCardDocument -Document $document -Path $manifestPath
    }
    foreach ($manifestPath in @(Get-ChildItem -LiteralPath (Join-Path $resourcesRoot 'action-sets') -Recurse -Filter 'manifest.json' -File -ErrorAction SilentlyContinue | Select-Object -ExpandProperty FullName)) {
        $document = Read-JsonFile -Path $manifestPath
        Test-ActionSetDocument -Document $document -Path $manifestPath
    }
    foreach ($manifestPath in @(Get-ChildItem -LiteralPath (Join-Path $resourcesRoot 'models') -Recurse -Filter 'manifest.json' -File -ErrorAction SilentlyContinue | Select-Object -ExpandProperty FullName)) {
        $document = Read-JsonFile -Path $manifestPath
        Test-ModelProfileDocument -Document $document -Path $manifestPath
    }
    foreach ($manifestPath in @(Get-ChildItem -LiteralPath (Join-Path $resourcesRoot 'appearances') -Recurse -Filter 'manifest.json' -File -ErrorAction SilentlyContinue | Select-Object -ExpandProperty FullName)) {
        $document = Read-JsonFile -Path $manifestPath
        Test-AppearanceProfileDocument -Document $document -Path $manifestPath
    }
}

foreach ($assemblyPath in @(Get-ChildItem -LiteralPath $promptsRoot -Recurse -Filter 'assembly.json' -File -ErrorAction SilentlyContinue | Where-Object { $_.Directory.Name -eq 'source' } | Select-Object -ExpandProperty FullName)) {
    $document = Read-JsonFile -Path $assemblyPath
    Test-PromptSourcePackageDocument -Document $document -Path $assemblyPath
}
foreach ($resourceLockPath in @(Get-ChildItem -LiteralPath $promptsRoot -Recurse -Filter 'resource-lock.json' -File -ErrorAction SilentlyContinue | Where-Object { $_.Directory.Name -eq 'source' } | Select-Object -ExpandProperty FullName)) {
    $document = Read-JsonFile -Path $resourceLockPath
    Test-ResourceLockDocument -Document $document -Path $resourceLockPath
}
foreach ($generatedArtifactsPath in @(Get-ChildItem -LiteralPath $promptsRoot -Recurse -Filter 'generated-artifacts.json' -File -ErrorAction SilentlyContinue | Where-Object { $_.Directory.Name -eq 'source' } | Select-Object -ExpandProperty FullName)) {
    $document = Read-JsonFile -Path $generatedArtifactsPath
    Test-GeneratedArtifactsDocument -Document $document -Path $generatedArtifactsPath
}

# Validate current cards and fusion interface/product rules once per repository.
$compositionValidator = Join-Path $script:repositoryRootFull 'scripts/Test-ResourceComposition.ps1'
if (Test-Path -LiteralPath $compositionValidator -PathType Leaf) {
    try {
        $compositionReport = & $compositionValidator -RepositoryRoot $script:repositoryRootFull -PassThru
        $script:checks += [int]$compositionReport.Checks
        foreach ($issue in @($compositionReport.Errors)) { Add-ContractError ([string]$issue) }
    } catch { Add-ContractError "Current-resource/fusion validation failed: $($_.Exception.Message)" }
} elseif ($script:hasFusionPackage) { Add-ContractError 'Fusion packages require scripts/Test-ResourceComposition.ps1.' }

Write-Output "Yuancipu contract checks: $checks"
Write-Output "Warnings: $($warnings.Count)"
foreach ($warning in $warnings) {
    Write-Warning $warning
}
Write-Output "Errors: $($errors.Count)"
foreach ($contractError in $errors) {
    Write-Error $contractError -ErrorAction Continue
}

if ($errors.Count -gt 0) {
    exit 1
}

Write-Output 'Yuancipu contract validation passed.'
exit 0
