[CmdletBinding()]
param(
    [string]$RepositoryRoot = '',
    [switch]$PassThru
)
$ErrorActionPreference = 'Stop'
if ([string]::IsNullOrWhiteSpace($RepositoryRoot)) {
    $taskScriptDirectory = Split-Path -Parent $MyInvocation.MyCommand.Path
    $RepositoryRoot = Split-Path -Parent $taskScriptDirectory
}
$taskRoot = [IO.Path]::GetFullPath($RepositoryRoot)
$taskIssues = [Collections.Generic.List[string]]::new()
$taskChecks = 0
function Test-RCCondition([bool]$Condition, [string]$Message) {
    $script:taskChecks++
    if (-not $Condition) { $script:taskIssues.Add($Message) }
}
function Resolve-RCFile([string]$Relative) {
    if ([string]::IsNullOrWhiteSpace($Relative) -or [IO.Path]::IsPathRooted($Relative) -or $Relative -match '(^|[\\/])\.\.([\\/]|$)') { throw "Unsafe repository path: $Relative" }
    $taskPath = [IO.Path]::GetFullPath((Join-Path $taskRoot $Relative))
    if (-not $taskPath.StartsWith($taskRoot.TrimEnd('\','/') + [IO.Path]::DirectorySeparatorChar, [StringComparison]::OrdinalIgnoreCase)) { throw "Path outside repository: $Relative" }
    return $taskPath
}
function Read-RCJson([string]$Path) { return Get-Content -LiteralPath $Path -Raw -Encoding UTF8 | ConvertFrom-Json }
function Test-RCHash([string]$Path, [string]$Expected) {
    Test-RCCondition (Test-Path -LiteralPath $Path -PathType Leaf) "Missing built file: $Path"
    if (Test-Path -LiteralPath $Path -PathType Leaf) {
        $taskSha = [Security.Cryptography.SHA256]::Create()
        try { $actual = 'sha256:' + ([BitConverter]::ToString($taskSha.ComputeHash([IO.File]::ReadAllBytes($Path)))).Replace('-', '').ToLowerInvariant() }
        finally { $taskSha.Dispose() }
        Test-RCCondition ($Expected -eq $actual) "Built content hash mismatch: $Path"
    }
}

try {
    $registry = Read-RCJson (Join-Path $taskRoot 'registry.json')
    $standardConfigPath = Join-Path $taskRoot 'config/resource-card-standard.json'
    Test-RCCondition (Test-Path -LiteralPath $standardConfigPath -PathType Leaf) 'Independent resource standard is missing.'
    if (Test-Path -LiteralPath $standardConfigPath -PathType Leaf) {
        $standard = Read-RCJson $standardConfigPath
        Test-RCCondition ($standard.standard_id -eq 'FR-RESOURCE-CARD' -and $standard.revision -ge 1 -and ($standard.resource_format -in @(2, 3))) 'Independent resource standard identity/revision/format is invalid.'
        Test-RCCondition ($standard.change_policy -eq 'explicit_user_confirmation') 'Independent resource standard must require explicit confirmation for generic rule changes.'
        Test-RCHash (Resolve-RCFile ([string]$standard.specification_path)) ([string]$standard.specification_hash)
        Test-RCHash (Resolve-RCFile ([string]$standard.schema_path)) ([string]$standard.schema_hash)
        if (Get-Command Test-Json -ErrorAction SilentlyContinue) {
            $standardSchema = Join-Path $taskRoot 'schemas/yuancipu/resource-card-standard.schema.json'
            $standardValid = Test-Json -Json (Get-Content -LiteralPath $standardConfigPath -Raw -Encoding UTF8) -SchemaFile $standardSchema -ErrorAction SilentlyContinue
            Test-RCCondition $standardValid 'Independent resource standard schema failed.'
        }
    }
    $currentFiles = @(Get-ChildItem -LiteralPath (Join-Path $taskRoot 'resources') -Filter current.json -Recurse -File -ErrorAction SilentlyContinue)
    $schema = Join-Path $taskRoot 'schemas/yuancipu/modular-resources/current-resource.schema.json'
    foreach ($file in $currentFiles) {
        try {
            $card = Read-RCJson $file.FullName
            Test-RCCondition (($card.schema_version -in @(2, 3))) "Wrong current resource format: $($file.FullName)"
            Test-RCCondition ($card.id -eq $file.Directory.Name) "Current resource identity/path mismatch: $($file.FullName)"
            Test-RCCondition ($card.revision -ge 1) "Current resource lacks a committed revision: $($card.id)"
            if (Get-Command Test-Json -ErrorAction SilentlyContinue) {
                $valid = Test-Json -Json (Get-Content -LiteralPath $file.FullName -Raw -Encoding UTF8) -SchemaFile $schema -ErrorAction SilentlyContinue
                Test-RCCondition $valid "Current resource schema failed: $($card.id)"
            }
            foreach ($source in @($card.source_asset_references)) {
                Test-RCCondition (Test-Path -LiteralPath (Resolve-RCFile "resources/source-assets/$source/manifest.json")) "Missing source asset for $($card.id): $source"
            }
            if ($card.resource_type -eq 'action_card') {
                Test-RCCondition (-not ($card.PSObject.Properties.Name -contains 'body' -or $card.PSObject.Properties.Name -contains 'description' -or $card.PSObject.Properties.Name -contains 'legacy_input')) "Old independent prose retained in current card: $($card.id)"
            }
        } catch { $taskIssues.Add("Current resource $($file.FullName): $($_.Exception.Message)") }
    }

    foreach ($record in @($registry.compositions)) {
        if ($null -eq $record) { continue }
        $path = Resolve-RCFile ([string]$record.path)
        Test-RCCondition (Test-Path -LiteralPath $path -PathType Leaf) "Missing registered composition: $($record.path)"
        if (Test-Path -LiteralPath $path -PathType Leaf) {
            $recipe = Read-RCJson $path
            $expectedId = if ($record.id) { $record.id } else { $record.composition_id }
            Test-RCCondition ($recipe.id -eq $expectedId) "Composition ID mismatch: $($record.path)"
            Test-RCCondition (@($recipe.action_card_ids | Where-Object { $_ -match '@' }).Count -eq 0 -and @($recipe.action_set_ids | Where-Object { $_ -match '@' }).Count -eq 0) "New composition must use stable resource IDs: $($recipe.id)"
        }
    }

    foreach ($family in @($registry.prompt_families)) {
        foreach ($entry in @($family.versions)) {
            $manifestPath = Resolve-RCFile ([string]$entry.manifest)
            $manifest = Read-RCJson $manifestPath
            if ($manifest.source_architecture_contract.architecture -ne 'fusion_current_v1') { continue }
            $versionRoot = Split-Path -Parent $manifestPath
            Test-RCCondition ($manifest.output_contract.standalone_prompt_count -eq 9) "Fusion lost nine-shot output: $($manifest.prompt_id)@$($manifest.version)"
            $uniformFraming = $manifest.camera_contract.uniform_half_body_framing
            if ($null -eq $uniformFraming) {
                # Preserve the native-crop rule for every existing composition without an explicit override.
                Test-RCCondition ($manifest.controlled_action_contract.H_limited_completion_to_knee_up_allowed -eq $false) "Fusion still permits half-body limb completion: $($manifest.version)"
            } else {
                # A shot-scoped camera override may extend the crop; it never authorizes new action evidence.
                $framingRef = "$($manifest.prompt_id)@$($manifest.version)"
                Test-RCCondition ((@($uniformFraming.shots) -join ',') -eq '01,02,03,04,05') "Uniform framing must be limited to shots 01-05: $framingRef"
                Test-RCCondition ($manifest.controlled_action_contract.H_limited_completion_to_knee_up_allowed -eq $true -and $manifest.controlled_action_contract.unknown_limb_actions_may_be_invented -eq $false -and $manifest.controlled_action_contract.source_card_crop_controls_shots_01_05 -eq $false) "Uniform framing has inconsistent pose/crop authority: $framingRef"
                Test-RCCondition ($uniformFraming.final_category -eq 'knee_up' -and $uniformFraming.lower_boundary -eq 'just_above_knees' -and $uniformFraming.knees_lower_legs_and_feet_visible -eq $false) "Uniform framing lost its above-knee boundary: $framingRef"
                Test-RCCondition ($uniformFraming.headroom_denominator -eq 'total_final_image_height' -and $uniformFraming.one_shared_headroom_target_per_batch -eq $true -and (@($manifest.camera_contract.crown_headroom_percent_by_shot_group.'01-05') -join ',') -eq '10,15') "Uniform framing lost its shared 10-15% image-height headroom: $framingRef"
                Test-RCCondition ($uniformFraming.consistent_apparent_subject_scale -eq $true -and $uniformFraming.common_side_and_raised_gesture_clearance -eq $true) "Uniform framing lost consistent scale or gesture clearance: $framingRef"
                Test-RCCondition ($uniformFraming.detail_and_full_body_exempt -eq $true -and (@($manifest.camera_contract.crown_headroom_percent_by_shot_group.'06-07') -join ',') -eq '5,8' -and (@($manifest.camera_contract.crown_headroom_percent_by_shot_group.'08-09') -join ',') -eq '5,8') "Uniform framing changed protected detail/full-body headroom: $framingRef"
                Test-RCCondition ($uniformFraming.low_angle_upward_view_allowed -eq $true -and $uniformFraming.low_angle_preserves_framing_and_scale -eq $true -and $manifest.camera_contract.existing_focal_length_and_camera_height_ranges_preserved -eq $true) "Low-angle uniform framing changed protected camera ranges or crop: $framingRef"
            }
            foreach ($flag in @('aspect_ratio_instruction','pixel_dimensions_instruction','resolution_instruction','fixed_canvas_orientation_instruction')) {
                Test-RCCondition ($manifest.output_contract.$flag -eq $false) "Fusion changed protected output setting $flag`: $($manifest.version)"
            }
            foreach ($field in @('reason','solved_issues','remaining_issues')) {
                Test-RCCondition ($manifest.iteration_record.PSObject.Properties.Name -contains $field) "Fusion iteration record missing $field`: $($manifest.version)"
            }
            foreach ($language in @('zh-CN','en-US')) {
                $name = [string]$manifest.files.$language
                Test-RCHash (Join-Path $versionRoot $name) ([string]$manifest.content_hashes.$name)
            }
            $assembly = Read-RCJson (Join-Path $versionRoot 'source/assembly.json')
            $map = Read-RCJson (Join-Path $versionRoot 'source/module-map.json')
            $lock = Read-RCJson (Join-Path $versionRoot 'source/resource-lock.json')
            Test-RCCondition ($lock.prompt_id -eq $manifest.prompt_id -and $lock.version -eq $manifest.version) "Fusion dependency lock identity mismatch: $($manifest.version)"
            foreach ($language in @('zh-CN','en-US')) {
                foreach ($relative in @($assembly.ordered_modules.$language)) {
                    $name = [IO.Path]::GetFileName([string]$relative)
                    $mapped = @($map.modules | Where-Object name -eq $name)
                    Test-RCCondition ($mapped.Count -eq 1) "Fusion module map missing/duplicate: $name"
                    if ($mapped.Count -eq 1) { Test-RCHash (Join-Path $versionRoot $relative) ([string]$mapped[0].$language.sha256) }
                }
            }
            # Frozen products remain valid after resource updates. Do not compare historical
            # locks to current resource bytes or demand an unavailable old resource snapshot.
        }
    }
} catch { $taskIssues.Add($_.Exception.Message) }

$result = [pscustomobject]@{ Checks = $taskChecks; Errors = @($taskIssues) }
if ($PassThru) { return $result }
Write-Output "Resource/composition checks: $taskChecks"
foreach ($issue in $taskIssues) { Write-Error $issue -ErrorAction Continue }
if ($taskIssues.Count -gt 0) { exit 1 }
Write-Output 'Resource/composition validation passed.'
