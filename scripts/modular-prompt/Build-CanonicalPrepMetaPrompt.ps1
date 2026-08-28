[CmdletBinding(SupportsShouldProcess = $true)]
param(
    [Parameter(Mandatory = $true)]
    [ValidatePattern('^MP-[A-Z0-9]+(?:-[A-Z0-9]+)+-\d{3}$')]
    [string]$PromptId,

    [Parameter(Mandatory = $true)]
    [ValidatePattern('^\d+\.\d+\.\d+(?:-[0-9A-Za-z.-]+)?$')]
    [string]$Version,

    [Parameter(Mandatory = $true)]
    [ValidatePattern('^BUILD-[0-9]{8}-[0-9]{3}$')]
    [string]$BuildId,

    [switch]$WriteReport
)

$ErrorActionPreference = 'Stop'
$repositoryRoot = Split-Path -Parent (Split-Path -Parent $PSScriptRoot)
$versionRoot = Join-Path $repositoryRoot "prompts\$PromptId\versions\$Version"
$sourceRoot = Join-Path $versionRoot 'source'
$utf8NoBom = [Text.UTF8Encoding]::new($false)

function Read-Json([string]$Path) {
    if (-not (Test-Path -LiteralPath $Path -PathType Leaf)) { throw "Required JSON does not exist: $Path" }
    Get-Content -Raw -LiteralPath $Path | ConvertFrom-Json
}

function Get-PropertyValue($Object, [string]$Name) {
    $property = $Object.PSObject.Properties[$Name]
    if ($null -eq $property) { return $null }
    $property.Value
}

function Get-Sha256([byte[]]$Bytes) {
    $sha = [Security.Cryptography.SHA256]::Create()
    try { 'sha256:' + ([BitConverter]::ToString($sha.ComputeHash($Bytes))).Replace('-', '').ToLowerInvariant() }
    finally { $sha.Dispose() }
}

function Get-FileSha256([string]$Path) { Get-Sha256 ([IO.File]::ReadAllBytes($Path)) }

function ConvertTo-CanonicalObject($Value) {
    if ($null -eq $Value) { return $null }
    if ($Value -is [string] -or $Value -is [ValueType]) { return $Value }
    if ($Value -is [Collections.IDictionary]) {
        $result = [ordered]@{}
        foreach ($key in @($Value.Keys | Sort-Object)) { $result[[string]$key] = ConvertTo-CanonicalObject $Value[$key] }
        return $result
    }
    if ($Value -is [Collections.IEnumerable] -and $Value -isnot [string]) {
        return @($Value | ForEach-Object { ConvertTo-CanonicalObject $_ })
    }
    $objectResult = [ordered]@{}
    foreach ($property in @($Value.PSObject.Properties | Sort-Object Name)) {
        $objectResult[$property.Name] = ConvertTo-CanonicalObject $property.Value
    }
    return $objectResult
}

function Get-CanonicalHash($Document) {
    $json = (ConvertTo-CanonicalObject $Document) | ConvertTo-Json -Depth 50 -Compress
    Get-Sha256 $utf8NoBom.GetBytes($json)
}

function Normalize-Lf([string]$Text) { $Text.Replace("`r`n", "`n").Replace("`r", "`n") }

function Resolve-VersionPath([string]$RelativePath) {
    if ([IO.Path]::IsPathRooted($RelativePath) -or $RelativePath -match '(^|[\\/])\.\.([\\/]|$)') {
        throw "Unsafe version-relative path: $RelativePath"
    }
    Join-Path $versionRoot ($RelativePath.Replace('/', [IO.Path]::DirectorySeparatorChar))
}

function Resolve-RepositoryPath([string]$RelativePath) {
    if ([IO.Path]::IsPathRooted($RelativePath) -or $RelativePath -match '(^|[\\/])\.\.([\\/]|$)') {
        throw "Unsafe repository-relative path: $RelativePath"
    }
    Join-Path $repositoryRoot ($RelativePath.Replace('/', [IO.Path]::DirectorySeparatorChar))
}

function Read-ActionCardYaml([string]$Path) {
    $lines = [IO.File]::ReadAllLines($Path, $utf8NoBom)
    $scalar = @{}
    foreach ($key in @('action_card_id', 'version', 'language', 'legacy_label', 'title')) {
        $line = @($lines | Where-Object { $_ -match "^$key\s*:" } | Select-Object -First 1)
        if ($line.Count -ne 1) { throw "Action card YAML is missing ${key}: $Path" }
        $value = ($line[0] -replace "^$key\s*:\s*", '').Trim()
        if ($value.StartsWith("'") -and $value.EndsWith("'")) { $value = $value.Substring(1, $value.Length - 2).Replace("''", "'") }
        $scalar[$key] = $value
    }
    $descriptionIndex = [Array]::IndexOf($lines, 'description: |-')
    if ($descriptionIndex -lt 0) { throw "Action card YAML is missing description: $Path" }
    $description = [Collections.Generic.List[string]]::new()
    for ($index = $descriptionIndex + 1; $index -lt $lines.Count; $index++) {
        if ($lines[$index].StartsWith('  ')) { $description.Add($lines[$index].Substring(2)); continue }
        break
    }
    if ($description.Count -eq 0) { throw "Action card description is empty: $Path" }
    [pscustomobject]@{
        action_card_id = $scalar.action_card_id
        version = $scalar.version
        language = $scalar.language
        legacy_label = $scalar.legacy_label
        title = $scalar.title
        description = $description -join "`n"
    }
}

function Render-ActionModule([string]$Language, [string[]]$References) {
    if ($References.Count -ne 41) { throw "Expected 41 ordered action cards, found $($References.Count)." }
    $lines = [Collections.Generic.List[string]]::new()
    if ($Language -eq 'zh-CN') { $lines.Add('## 九、33组高保真主动作卡') }
    else { $lines.Add('## 9. Thirty-three high-fidelity main action cards') }
    $lines.Add('')

    for ($index = 0; $index -lt $References.Count; $index++) {
        $parts = $References[$index] -split '@', 2
        if ($parts.Count -ne 2) { throw "Invalid action-card reference: $($References[$index])" }
        $cardPath = Join-Path $repositoryRoot "resources\action-cards\$($parts[0])\$($parts[1])\card.$Language.yaml"
        $card = Read-ActionCardYaml $cardPath
        if ($card.action_card_id -ne $parts[0] -or $card.version -ne $parts[1] -or $card.language -ne $Language) {
            throw "Action-card YAML identity mismatch: $cardPath"
        }
        $expectedLabel = if ($index -lt 33) { 'P' + ($index + 1).ToString('00') } else { 'B' + ($index - 32).ToString('00') }
        if ($card.legacy_label -ne $expectedLabel) { throw "Action-card order mismatch: expected $expectedLabel, found $($card.legacy_label)." }

        if ($index -eq 33) {
            if ($Language -eq 'zh-CN') {
                $lines.Add('## 十、八张背面原生动作卡')
                $lines.Add('')
                $lines.Add('八张B卡绑定原生景别、身体朝向、承重、手势、头部/视线、可见表情和发丝状态。卡片描述中的短发、长发、马尾或盘发只用于理解发丝受力与露背方式，最终必须映射到第三节已经固定的同一基础发型，不得换发型。脸部不可见的卡片不得凭空添加笑容或回望。')
            } else {
                $lines.Add('## 10. Eight native back-action cards')
                $lines.Add('')
                $lines.Add('Each B card binds native framing, body orientation, weight bearing, gesture, head/gaze, visible expression, and hair state. Mentions of short hair, long hair, a ponytail, or an updo in the source are only evidence of strand force and back-revealing behavior. Map that behavior onto the single Base Hairstyle Lock; never change hairstyle. When the face is not visible, do not invent a smile or a camera-facing glance.')
            }
            $lines.Add('')
        }

        $separator = if ($Language -eq 'zh-CN') { '｜' } elseif ($expectedLabel.StartsWith('B')) { ' — ' } else { ' | ' }
        $lines.Add("### $expectedLabel$separator$($card.title)")
        $lines.Add('')
        $lines.Add($card.description)
        if ($index -ne 32) { $lines.Add('') }
    }
    Normalize-Lf (($lines -join "`n") + "`n")
}

function Render-RotationModule([string]$Language, $ShotBlueprint, $Rotation) {
    $templatePath = Join-Path $sourceRoot "templates\$Language\40-rotation-and-shot-duties.template.md"
    $text = Normalize-Lf ([IO.File]::ReadAllText($templatePath, $utf8NoBom))
    $joint = $Rotation.pools.joint_ht
    $back = $Rotation.pools.back_b
    $front = $Rotation.pools.front_f
    $range = { param($items, $separator) [string]$items[0] + $separator + [string]$items[$items.Count - 1] }
    $multiply = { param([string]$formula) $formula.Replace('*', '×') }
    $tokens = [ordered]@{
        CODE_RANGE_ZH = (& $range $Rotation.codes '—')
        CODE_RANGE_EN = (& $range $Rotation.codes '–')
        JOINT_SHOTS_ZH = (& $range $joint.shots '—')
        JOINT_SHOTS_EN = (& $range $joint.shots '–')
        BACK_SHOTS_ZH = (& $range $back.shots '—')
        BACK_SHOTS_EN = (& $range $back.shots '–')
        FRONT_SHOTS_ZH = (& $range $front.shots '—')
        FRONT_SHOTS_EN = (& $range $front.shots '–')
        JOINT_COUNT = @($joint.members).Count
        JOINT_MEMBERS = (@($joint.members) -join ',')
        JOINT_FORMULA_ZH = (& $multiply $joint.start_formula)
        JOINT_FORMULA_EN = (& $multiply $joint.start_formula)
        BACK_MEMBER_RANGE_ZH = (& $range $back.members '—')
        BACK_MEMBER_RANGE_EN = (& $range $back.members '–')
        BACK_FORMULA_ZH = (& $multiply $back.start_formula)
        BACK_FORMULA_EN = (& $multiply $back.start_formula)
        BACK_OFFSET = $back.second_offset
        FRONT_COUNT_ZH = '七'
        FRONT_COUNT_EN = 'seven'
        FRONT_MEMBERS = (@($front.members) -join ',')
        FRONT_FORMULA_ZH = (& $multiply $front.start_formula)
        FRONT_FORMULA_EN = (& $multiply $front.start_formula)
        FRONT_OFFSET = $front.second_offset
        HAIR_TOUCH_MAX = $Rotation.batch_limits.hair_touch_max
        LOCOMOTION_MAX = $Rotation.batch_limits.locomotion_max
        TWO_HAND_WAIST_MAX = $Rotation.batch_limits.two_hand_waist_or_hip_max
        HAIR_TOUCH_MAX_EN = @('zero','one','two','three','four','five')[[int]$Rotation.batch_limits.hair_touch_max]
        LOCOMOTION_MAX_EN = @('zero','one','two','three','four','five')[[int]$Rotation.batch_limits.locomotion_max]
        TWO_HAND_WAIST_MAX_EN = @('zero','one','two','three','four','five')[[int]$Rotation.batch_limits.two_hand_waist_or_hip_max]
    }
    foreach ($entry in $tokens.GetEnumerator()) { $text = $text.Replace('{{' + $entry.Key + '}}', [string]$entry.Value) }
    if ($text -match '\{\{[^}]+\}\}') { throw "Unresolved rotation template token for ${Language}: $($Matches[0])" }
    $slotIds = @($ShotBlueprint.slots | ForEach-Object { $_.shot_id })
    if (($slotIds -join ',') -ne '01,02,03,04,05,06,07,08,09') { throw 'shot-blueprint.json must contain ordered slots 01 through 09.' }
    $text = Normalize-Lf $text
    $text.TrimEnd([char[]]@([char]10)) + "`n`n"
}

function Add-InputHash([Collections.Specialized.OrderedDictionary]$Hashes, [string]$RelativePath) {
    $path = Resolve-RepositoryPath $RelativePath
    $Hashes[$RelativePath.Replace('\', '/')] = Get-FileSha256 $path
}

if (-not (Test-Path -LiteralPath $versionRoot -PathType Container)) { throw "Version does not exist: $versionRoot" }
$assemblyPath = Join-Path $sourceRoot 'assembly.json'
$assembly = Read-Json $assemblyPath
if ($assembly.schema_version -ne 2 -or $assembly.prompt_id -ne $PromptId -or $assembly.version -ne $Version) { throw 'assembly.json is not a matching v2 package.' }
if ($assembly.modular_state -eq 'canonical' -and $assembly.canonical_authorization.state -ne 'approved') { throw 'Canonical package lacks explicit authorization.' }

$shotPath = Join-Path $sourceRoot 'data\shot-blueprint.json'
$rotationPath = Join-Path $sourceRoot 'data\variation-rotation.json'
$lockPath = Join-Path $sourceRoot 'resource-lock.json'
$shotBlueprint = Read-Json $shotPath
$rotation = Read-Json $rotationPath
$resourceLock = Read-Json $lockPath
foreach ($document in @($shotBlueprint, $rotation, $resourceLock)) {
    if ($document.prompt_id -ne $PromptId -or $document.version -ne $Version) { throw 'Structured package identity mismatch.' }
}

$expectedCodes = 1..28 | ForEach-Object { 'V' + $_.ToString('00') }
if ((@($rotation.codes) -join ',') -ne ($expectedCodes -join ',')) { throw 'variation-rotation.json must contain ordered V01 through V28.' }
if (@($rotation.pools.joint_ht.members).Count -ne 24 -or @($rotation.pools.back_b.members).Count -ne 8 -or @($rotation.pools.front_f.members).Count -ne 7) { throw 'Action pool cardinality mismatch.' }
if (@($resourceLock.action_set_references).Count -ne 1 -or @($resourceLock.action_card_references).Count -ne 41 -or @($resourceLock.source_assets).Count -ne 41) { throw 'resource-lock.json must lock one set, 41 cards, and 41 source assets.' }
$lockWithoutIntegrity = [ordered]@{}
foreach ($property in $resourceLock.PSObject.Properties) {
    if ($property.Name -ne 'integrity') { $lockWithoutIntegrity[$property.Name] = $property.Value }
}
$actualLockIntegrity = Get-CanonicalHash $lockWithoutIntegrity
if ($resourceLock.integrity.algorithm -ne 'sha256' -or
    $resourceLock.integrity.scope -ne 'canonical-json-excluding-integrity' -or
    $resourceLock.integrity.value -ne $actualLockIntegrity) {
    throw "resource-lock.json integrity mismatch: expected $($resourceLock.integrity.value), actual $actualLockIntegrity"
}

$setParts = [string]$resourceLock.action_set_references[0] -split '@', 2
$setPath = Join-Path $repositoryRoot "resources\action-sets\$($setParts[0])\$($setParts[1])\manifest.json"
$actionSet = Read-Json $setPath
$lockedCards = @($resourceLock.action_card_references | ForEach-Object { [string]$_ })
$setCards = @($actionSet.member_action_cards | ForEach-Object { [string]$_ })
if (($lockedCards -join ',') -ne ($setCards -join ',')) { throw 'Action set members differ from the resource lock.' }

$rendered = @{}
$rendered['zh-CN'] = @{
    '40-rotation-and-shot-duties.md' = Render-RotationModule 'zh-CN' $shotBlueprint $rotation
    '60-action-cards.md' = Render-ActionModule 'zh-CN' $lockedCards
}
$rendered['en-US'] = @{
    '40-rotation-and-shot-duties.md' = Render-RotationModule 'en-US' $shotBlueprint $rotation
    '60-action-cards.md' = Render-ActionModule 'en-US' $lockedCards
}
foreach ($language in @('zh-CN', 'en-US')) {
    foreach ($name in @('40-rotation-and-shot-duties.md', '60-action-cards.md')) {
        $existingPath = Join-Path $sourceRoot "modules\$language\$name"
        $existing = Normalize-Lf ([IO.File]::ReadAllText($existingPath, $utf8NoBom))
        $candidate = [string]$rendered[$language][$name]
        if ($existing -ne $candidate) {
            $limit = [Math]::Min($existing.Length, $candidate.Length)
            $offset = 0
            while ($offset -lt $limit -and $existing[$offset] -eq $candidate[$offset]) { $offset++ }
            Write-Verbose "Generated module differs from shadow baseline: $language/$name at character $offset; existing length $($existing.Length), rendered length $($candidate.Length)."
            if ($offset -lt $limit) {
                $start = [Math]::Max(0, $offset - 40)
                $length = [Math]::Min(120, $limit - $start)
                Write-Verbose ("Existing context: " + $existing.Substring($start, $length).Replace("`n", '⏎'))
                Write-Verbose ("Rendered context: " + $candidate.Substring($start, $length).Replace("`n", '⏎'))
            }
        }
    }
}

$builtModules = @{}
$builtPrompts = @{}
$moduleMapEntries = [Collections.Generic.List[object]]::new()
$metadataEntries = [Collections.Generic.List[object]]::new()
$moduleNames = @($assembly.ordered_modules.'zh-CN' | ForEach-Object { [IO.Path]::GetFileName([string]$_) })
$lineStart = 1
foreach ($name in $moduleNames) {
    $languageValues = @{}
    foreach ($language in @('zh-CN', 'en-US')) {
        $relative = @($assembly.ordered_modules.$language | Where-Object { [IO.Path]::GetFileName([string]$_) -eq $name })[0]
        if (-not $relative) { throw "Missing $language module: $name" }
        $text = if ($rendered[$language].ContainsKey($name)) { [string]$rendered[$language][$name] } else { Normalize-Lf ([IO.File]::ReadAllText((Resolve-VersionPath $relative), $utf8NoBom)) }
        $bytes = $utf8NoBom.GetBytes($text)
        $languageValues[$language] = [pscustomobject]@{ text = $text; bytes = $bytes; sha256 = Get-Sha256 $bytes; byte_length = $bytes.Length }
        $builtModules["$language/$name"] = $languageValues[$language]
    }
    $lineCount = ($languageValues['zh-CN'].text -split "`n").Count - 1
    $moduleMapEntries.Add([ordered]@{
        name = $name; start_line = $lineStart; end_line = $lineStart + $lineCount - 1
        'zh-CN' = [ordered]@{ byte_length = $languageValues['zh-CN'].byte_length; sha256 = $languageValues['zh-CN'].sha256 }
        'en-US' = [ordered]@{ byte_length = $languageValues['en-US'].byte_length; sha256 = $languageValues['en-US'].sha256 }
    })
    $source = Get-PropertyValue $assembly.module_sources $name
    $moduleId = 'M' + $name.Substring(0, 2)
    $metadataEntries.Add([ordered]@{
        module_id = $moduleId; name = $name; source_kind = $source.kind; editable = [bool]$source.editable
        zh_sha256 = $languageValues['zh-CN'].sha256; en_sha256 = $languageValues['en-US'].sha256
        en_synced_from_zh_sha256 = $languageValues['zh-CN'].sha256; sync_state = 'synced'
    })
    $lineStart += $lineCount
}

foreach ($language in @('zh-CN', 'en-US')) {
    $stream = [IO.MemoryStream]::new()
    try {
        foreach ($relative in $assembly.ordered_modules.$language) {
            $name = [IO.Path]::GetFileName([string]$relative)
            $bytes = $builtModules["$language/$name"].bytes
            $stream.Write($bytes, 0, $bytes.Length)
        }
        $builtPrompts[$language] = $stream.ToArray()
    } finally { $stream.Dispose() }
}

$blockers = [Collections.Generic.List[string]]::new()
$actualHashes = [ordered]@{}
$directEditDetected = $false
foreach ($language in @('zh-CN', 'en-US')) {
    $actualHashes[$language] = Get-Sha256 $builtPrompts[$language]
    $expected = [string](Get-PropertyValue $assembly.baseline_hashes $language)
    if ($actualHashes[$language] -ne $expected) { $blockers.Add("BASELINE-01: $language rendered output differs from the frozen baseline.") }
    $promptPath = Join-Path $versionRoot "prompt.$language.md"
    if ((Get-FileSha256 $promptPath) -ne $expected) { $directEditDetected = $true }
}
if ($directEditDetected) { $blockers.Add('DIRECT-EDIT-01: a complete Prompt differs from the frozen baseline.') }

$inputHashes = [ordered]@{}
foreach ($relative in @(
    "prompts/$PromptId/versions/$Version/source/assembly.json",
    "prompts/$PromptId/versions/$Version/source/data/shot-blueprint.json",
    "prompts/$PromptId/versions/$Version/source/data/variation-rotation.json",
    "prompts/$PromptId/versions/$Version/source/templates/zh-CN/40-rotation-and-shot-duties.template.md",
    "prompts/$PromptId/versions/$Version/source/templates/en-US/40-rotation-and-shot-duties.template.md",
    "prompts/$PromptId/versions/$Version/source/resource-lock.json",
    "resources/action-sets/$($setParts[0])/$($setParts[1])/manifest.json"
)) { Add-InputHash $inputHashes $relative }
foreach ($reference in $lockedCards) {
    $parts = $reference -split '@', 2
    foreach ($language in @('zh-CN', 'en-US')) { Add-InputHash $inputHashes "resources/action-cards/$($parts[0])/$($parts[1])/card.$language.yaml" }
}

$moduleMap = [ordered]@{
    schema_version = 2; prompt_id = $PromptId; version = $Version; line_count_per_language = $lineStart - 1
    newline_profile = [ordered]@{ 'zh-CN' = [ordered]@{ lf_only = $lineStart - 1; crlf = 0; crlf_after_lines = @() }; 'en-US' = [ordered]@{ lf_only = $lineStart - 1; crlf = 0; crlf_after_lines = @() } }
    known_blockers = @($blockers); modules = @($moduleMapEntries)
}
$moduleMetadata = [ordered]@{ '$schema' = '../../../../../schemas/yuancipu/modular-resources/module-metadata.schema.json'; schema_version = 1; resource_type = 'module_metadata'; prompt_id = $PromptId; version = $Version; modules = @($metadataEntries) }
$impactReport = [ordered]@{
    '$schema' = '../../../../../schemas/yuancipu/modular-resources/impact-report.schema.json'; schema_version = 1; resource_type = 'modular_impact_report'
    prompt_id = $PromptId; version = $Version; parent_version = [string]$assembly.parent_version
    changed_modules = @('M40','M60'); changed_data = @('source/data/shot-blueprint.json','source/data/variation-rotation.json','source/module-metadata.json')
    changed_resources = @(); bilingual_sync = 'synced'; compatibility = 'none'
    recommended_tests = @('Verify all V01-V28 deterministic pool starts.','Verify Shots 01-09 preserve their front/back and framing duties.','Verify B07 renders from ACT-POSE-0040@1.1.0 without an editable duplicate.')
    blockers = @($blockers); warnings = @('SHADOW-01: canonical authorization remains not_requested.')
}
$buildReport = [ordered]@{
    '$schema' = '../../../../../schemas/yuancipu/modular-resources/generated-artifacts.schema.json'; schema_version = 1; resource_type = 'generated_artifacts'
    build_id = $BuildId; prompt_id = $PromptId; version = $Version; builder_version = '2.0.0'; input_hashes = $inputHashes
    artifacts = [ordered]@{
        'zh-CN' = [ordered]@{ path = ".fr-meta-prompt/yuancipu/builds/$PromptId/$Version/$BuildId/prompt.zh-CN.md"; byte_length = $builtPrompts['zh-CN'].Length; sha256 = $actualHashes['zh-CN'] }
        'en-US' = [ordered]@{ path = ".fr-meta-prompt/yuancipu/builds/$PromptId/$Version/$BuildId/prompt.en-US.md"; byte_length = $builtPrompts['en-US'].Length; sha256 = $actualHashes['en-US'] }
    }
    generated_at = [DateTimeOffset]::Now.ToString('o'); validation_state = if ($blockers.Count) { 'blocked' } else { 'passed' }; direct_edit_detected = $directEditDetected
    baseline_comparison = [ordered]@{ mode = 'byte_equal'; state = if ($blockers.Count) { 'mismatch' } else { 'exact' }; expected_hashes = $assembly.baseline_hashes; actual_hashes = $actualHashes }
    blockers = @($blockers); warnings = @('SHADOW-01: rendered sources remain shadow and cannot become canonical without explicit user authorization.')
}

if ($WriteReport -and $blockers.Count -eq 0) {
    $targets = @(
        (Join-Path $sourceRoot 'modules\zh-CN\40-rotation-and-shot-duties.md'), (Join-Path $sourceRoot 'modules\en-US\40-rotation-and-shot-duties.md'),
        (Join-Path $sourceRoot 'modules\zh-CN\60-action-cards.md'), (Join-Path $sourceRoot 'modules\en-US\60-action-cards.md'),
        (Join-Path $sourceRoot 'module-map.json'), (Join-Path $sourceRoot 'module-metadata.json'), (Join-Path $sourceRoot 'impact-report.json'), (Join-Path $sourceRoot 'generated-artifacts.json')
    )
    if ($PSCmdlet.ShouldProcess(($targets -join ', '), 'Write canonical-prep generated modules and reports')) {
        [IO.File]::WriteAllText($targets[0], $rendered['zh-CN']['40-rotation-and-shot-duties.md'], $utf8NoBom)
        [IO.File]::WriteAllText($targets[1], $rendered['en-US']['40-rotation-and-shot-duties.md'], $utf8NoBom)
        [IO.File]::WriteAllText($targets[2], $rendered['zh-CN']['60-action-cards.md'], $utf8NoBom)
        [IO.File]::WriteAllText($targets[3], $rendered['en-US']['60-action-cards.md'], $utf8NoBom)
        [IO.File]::WriteAllText($targets[4], (($moduleMap | ConvertTo-Json -Depth 20) + "`n"), $utf8NoBom)
        [IO.File]::WriteAllText($targets[5], (($moduleMetadata | ConvertTo-Json -Depth 20) + "`n"), $utf8NoBom)
        [IO.File]::WriteAllText($targets[6], (($impactReport | ConvertTo-Json -Depth 20) + "`n"), $utf8NoBom)
        [IO.File]::WriteAllText($targets[7], (($buildReport | ConvertTo-Json -Depth 20) + "`n"), $utf8NoBom)
    }
}

$buildReport | ConvertTo-Json -Depth 20
if ($blockers.Count) { exit 1 }
