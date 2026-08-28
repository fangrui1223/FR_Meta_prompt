[CmdletBinding(SupportsShouldProcess = $true)]
param(
    [string]$RepositoryRoot = (Split-Path -Parent (Split-Path -Parent $PSScriptRoot))
)

$ErrorActionPreference = 'Stop'
$repositoryFull = (Resolve-Path -LiteralPath $RepositoryRoot).Path
$createdAt = '2026-08-28T10:00:00+08:00'
$promptReference = 'MP-ECOM-TOPS-001@6.0.0'
$actionSetReference = 'ASET-TOPS-001@1.0.0'

function Get-Sha256Bytes {
    param([byte[]]$Bytes)
    $sha = [Security.Cryptography.SHA256]::Create()
    try {
        return 'sha256:' + ([BitConverter]::ToString($sha.ComputeHash($Bytes))).Replace('-', '').ToLowerInvariant()
    }
    finally {
        $sha.Dispose()
    }
}

function Get-Utf8Bytes {
    param([string]$Text)
    return [Text.UTF8Encoding]::new($false).GetBytes($Text)
}

function ConvertTo-CanonicalObject {
    param([object]$Value)
    if ($null -eq $Value) { return $null }
    if ($Value -is [string] -or $Value -is [ValueType]) { return $Value }
    if ($Value -is [Collections.IDictionary]) {
        $result = [ordered]@{}
        foreach ($key in @($Value.Keys | Sort-Object)) {
            $result[[string]$key] = ConvertTo-CanonicalObject -Value $Value[$key]
        }
        return $result
    }
    if ($Value -is [Collections.IEnumerable] -and $Value -isnot [string]) {
        return @($Value | ForEach-Object { ConvertTo-CanonicalObject -Value $_ })
    }
    $objectResult = [ordered]@{}
    foreach ($property in @($Value.PSObject.Properties | Sort-Object Name)) {
        $objectResult[$property.Name] = ConvertTo-CanonicalObject -Value $property.Value
    }
    return $objectResult
}

function Get-CanonicalHash {
    param([object]$Document)
    $canonical = ConvertTo-CanonicalObject -Value $Document
    $json = $canonical | ConvertTo-Json -Depth 50 -Compress
    return Get-Sha256Bytes -Bytes (Get-Utf8Bytes -Text $json)
}

function Write-ImmutableText {
    param([string]$Path, [string]$Text, [string]$Operation)
    $bytes = Get-Utf8Bytes -Text $Text
    if (Test-Path -LiteralPath $Path -PathType Leaf) {
        $existing = [IO.File]::ReadAllBytes($Path)
        if ((Get-Sha256Bytes -Bytes $existing) -ne (Get-Sha256Bytes -Bytes $bytes)) {
            throw "Refusing to overwrite a different formal resource: $Path"
        }
        return
    }
    if ($PSCmdlet.ShouldProcess($Path, $Operation)) {
        [IO.Directory]::CreateDirectory((Split-Path -Parent $Path)) | Out-Null
        [IO.File]::WriteAllBytes($Path, $bytes)
    }
}

function Write-ImmutableJson {
    param([string]$Path, [object]$Document, [string]$Operation)
    $json = $Document | ConvertTo-Json -Depth 50
    $json = ($json -replace '\r\n', ([string][char]10)) + [char]10
    Write-ImmutableText -Path $Path -Text $json -Operation $Operation
}

function Read-ActionCards {
    param([string]$Path)
    $text = Get-Content -LiteralPath $Path -Raw -Encoding UTF8
    $pattern = '(?ms)^### (?<label>[PB][0-9]{2})(?:｜|\s+\|\s+|\s+—\s+)(?<title>[^\r\n]+)\r?\n\r?\n(?<body>.*?)(?=^### |^## |\z)'
    $result = [ordered]@{}
    foreach ($match in [regex]::Matches($text, $pattern)) {
        $label = $match.Groups['label'].Value
        if ($result.Contains($label)) { throw "Duplicate action label in $($Path): $label" }
        $result[$label] = [pscustomobject]@{
            title = $match.Groups['title'].Value.Trim()
            body = $match.Groups['body'].Value.Trim()
        }
    }
    if ($result.Count -ne 41) { throw "Expected 41 action cards in $Path, found $($result.Count)." }
    return $result
}

function Get-ActionLabels {
    $labels = [System.Collections.Generic.List[string]]::new()
    foreach ($index in 1..33) { $labels.Add(('P{0:D2}' -f $index)) }
    foreach ($index in 1..8) { $labels.Add(('B{0:D2}' -f $index)) }
    return @($labels)
}

function Get-Sequence {
    param([string]$Label)
    $number = [int]$Label.Substring(1)
    if ($Label.StartsWith('P')) { return $number }
    return 33 + $number
}

function Get-Orientation {
    param([string]$Label)
    $front = @('P01','P03','P05','P07','P10','P11','P14','P15','P18','P20','P21','P23','P24','P29','P31','P32','P33')
    $frontThreeQuarter = @('P02','P04','P06','P09','P12','P16','P17','P19','P22','P25','P26','P28','P30')
    $side = @('P08','P13','P27')
    $backThreeQuarter = @('B02','B03','B06')
    if ($front -contains $Label) { return 'front' }
    if ($frontThreeQuarter -contains $Label) { return 'front_three_quarter' }
    if ($side -contains $Label) { return 'side' }
    if ($backThreeQuarter -contains $Label) { return 'back_three_quarter' }
    return 'back'
}

function Get-NativeFraming {
    param([string]$Label, [string]$Family)
    if ($Family -eq 'H') { return 'half_body' }
    if ($Family -eq 'T') { return 'adaptive' }
    if ($Family -eq 'F') { return 'full_body' }
    if ($Label -eq 'B04') { return 'full_body' }
    if (@('B01','B02','B03','B05','B06') -contains $Label) { return 'knee_up' }
    return 'adaptive'
}

function Get-FieldExcerpt {
    param(
        [string]$Body,
        [string]$Language,
        [string]$Pattern,
        [string]$Fallback
    )
    $content = $Body -replace '^[HTFB]\s*[｜|]\s*', ''
    $clauses = if ($Language -eq 'zh-CN') {
        @([regex]::Split($content, '(?<=[。；])') | ForEach-Object { $_.Trim() } | Where-Object { $_ })
    }
    else {
        @([regex]::Split($content, '(?<=[.;])\s+') | ForEach-Object { $_.Trim() } | Where-Object { $_ })
    }
    $selected = @($clauses | Where-Object { $_ -match $Pattern })
    if ($selected.Count -eq 0) { return $Fallback }
    $separator = if ($Language -eq 'zh-CN') { '' } else { ' ' }
    return ($selected -join $separator)
}

function New-CardYaml {
    param(
        [string]$CardId,
        [string]$Version,
        [string]$Language,
        [string]$Label,
        [string]$Title,
        [string]$Body
    )
    $safeTitle = $Title.Replace("'", "''")
    $indentedBody = [regex]::Replace($Body, '\r?\n', ([string][char]10 + '  '))
    return @(
        'schema_version: 1'
        "action_card_id: $CardId"
        "version: $Version"
        "language: $Language"
        "legacy_label: $Label"
        "title: '$safeTitle'"
        'description: |-'
        "  $indentedBody"
        ''
    ) -join [string][char]10
}

function New-ActionCard {
    param(
        [string]$Label,
        [string]$Version,
        [object]$Chinese,
        [object]$English,
        [string]$LifecycleStatus,
        [string]$SourceStatus,
        [string[]]$AllowedActionSets,
        [string]$ChangeZh,
        [string]$ChangeEn
    )
    $sequence = Get-Sequence -Label $Label
    $cardId = 'ACT-POSE-{0:D4}' -f $sequence
    $sourceId = 'SRC-POSE-{0:D4}' -f $sequence
    $family = [regex]::Match($Chinese.body, '^[HTFB]').Value
    if ([string]::IsNullOrWhiteSpace($family)) { throw "Cannot determine action family for $Label" }
    $orientation = Get-Orientation -Label $Label
    $framing = Get-NativeFraming -Label $Label -Family $family
    $directory = Join-Path $repositoryFull "resources\action-cards\$cardId\$Version"
    $zhYaml = New-CardYaml -CardId $cardId -Version $Version -Language 'zh-CN' -Label $Label -Title $Chinese.title -Body $Chinese.body
    $enYaml = New-CardYaml -CardId $cardId -Version $Version -Language 'en-US' -Label $Label -Title $English.title -Body $English.body
    $zhHash = Get-Sha256Bytes -Bytes (Get-Utf8Bytes -Text $zhYaml)
    $enHash = Get-Sha256Bytes -Bytes (Get-Utf8Bytes -Text $enYaml)
    $hands = [ordered]@{
        'zh-CN' = Get-FieldExcerpt -Body $Chinese.body -Language 'zh-CN' -Pattern '手|臂|肘|腕|袋|包|花束|帽' -Fallback '手臂与手部保持完整动作描述规定的关系，不添加额外手势。'
        'en-US' = Get-FieldExcerpt -Body $English.body -Language 'en-US' -Pattern '(?i)\b(hand|arm|elbow|wrist|pocket|bag|bouquet|hat)\b' -Fallback 'Keep the arms and hands in the relationship defined by the complete action description, with no extra gesture.'
    }
    $head = [ordered]@{
        'zh-CN' = Get-FieldExcerpt -Body $Chinese.body -Language 'zh-CN' -Pattern '头部|头颈|后脑|发顶' -Fallback '头部保持完整动作描述规定的角度。'
        'en-US' = Get-FieldExcerpt -Body $English.body -Language 'en-US' -Pattern '(?i)\b(head|neck|crown)\b' -Fallback 'Keep the head at the angle defined by the complete action description.'
    }
    $gaze = [ordered]@{
        'zh-CN' = Get-FieldExcerpt -Body $Chinese.body -Language 'zh-CN' -Pattern '视线|看向|直视|望向|远处|镜头|回望' -Fallback '视线遵循完整动作描述，不额外看向镜头。'
        'en-US' = Get-FieldExcerpt -Body $English.body -Language 'en-US' -Pattern '(?i)\b(gaze|look|lens|camera|distance|off-frame)\b|off set' -Fallback 'Keep the gaze defined by the complete action description and do not add camera contact.'
    }
    $expression = [ordered]@{
        'zh-CN' = Get-FieldExcerpt -Body $Chinese.body -Language 'zh-CN' -Pattern '表情|神情|嘴唇|双眼|眼神|笑' -Fallback '不添加完整动作描述未规定的可见表情。'
        'en-US' = Get-FieldExcerpt -Body $English.body -Language 'en-US' -Pattern '(?i)\b(expression|lips|eyes|smile|confident|calm|cool|focused)\b' -Fallback 'Do not add a visible expression that the complete action description does not define.'
    }
    $hair = [ordered]@{
        'zh-CN' = Get-FieldExcerpt -Body $Chinese.body -Language 'zh-CN' -Pattern '发丝|长发|头发|发型|发量|发梢|风' -Fallback '基础发型保持不变，仅按完整动作描述调整发丝受力。'
        'en-US' = Get-FieldExcerpt -Body $English.body -Language 'en-US' -Pattern '(?i)\b(hair|strand|wave|wind|breeze)\b' -Fallback 'Preserve the base hairstyle and change only strand behavior defined by the complete action description.'
    }
    $compatibilityTags = @('women-tops','e-commerce',$family.ToLowerInvariant(),$framing.Replace('_','-'),$orientation.Replace('_','-')) | Sort-Object -Unique
    $exclusionTags = if ($orientation -in @('back','back_three_quarter')) {
        @('face-revealing-look-back','front-view','product-back-obstruction')
    }
    else {
        @('back-view','product-obstruction')
    }
    $manifest = [ordered]@{
        '$schema' = '../../../../schemas/yuancipu/modular-resources/action-card.schema.json'
        schema_version = 1
        resource_type = 'action_card'
        action_card_id = $cardId
        version = $Version
        legacy_labels = @($Label)
        action_family = $family
        lifecycle_status = $LifecycleStatus
        source_status = $SourceStatus
        source_asset_references = @($sourceId)
        source_language = 'zh-CN'
        synced_languages = @('en-US')
        native_framing = $framing
        orientation = $orientation
        body = [ordered]@{ 'zh-CN' = $Chinese.body; 'en-US' = $English.body }
        hands = $hands
        head = $head
        gaze = $gaze
        expression = $expression
        hair_state = $hair
        core_locks = [ordered]@{
            'zh-CN' = @(
                "保持 $Label 的原生景别和身体朝向。",
                '手位、承重、头部/视线与发丝状态必须作为同一完整动作保留，不得拆分拼贴或镜像。'
            )
            'en-US' = @(
                "Preserve $Label's native framing and body orientation.",
                'Keep hand placement, weight bearing, head/gaze, and hair state as one complete action; do not splice or mirror it.'
            )
        }
        adaptable_fields = [ordered]@{
            'zh-CN' = @(
                '场景只可在动作卡正文明确允许的工作室、墙面或户外范围内适配。',
                '如正文涉及道具，仅在兼容且不遮挡商品时使用；否则保留相同身体与手臂几何。'
            )
            'en-US' = @(
                'Adapt the setting only within the studio, wall, or outdoor range explicitly allowed by the action description.',
                'When the description includes a prop, use it only when compatible and non-obstructive; otherwise preserve the same body and arm geometry.'
            )
        }
        compatibility_tags = @($compatibilityTags)
        exclusion_tags = @($exclusionTags)
        allowed_action_sets = @($AllowedActionSets)
        content_hashes = [ordered]@{
            'card.zh-CN.yaml' = $zhHash
            'card.en-US.yaml' = $enHash
        }
        created_at = $createdAt
        updated_at = $createdAt
        change_summary = [ordered]@{ 'zh-CN' = $ChangeZh; 'en-US' = $ChangeEn }
    }
    Write-ImmutableText -Path (Join-Path $directory 'card.zh-CN.yaml') -Text $zhYaml -Operation "Write $cardId@$Version Chinese card"
    Write-ImmutableText -Path (Join-Path $directory 'card.en-US.yaml') -Text $enYaml -Operation "Write $cardId@$Version English card"
    Write-ImmutableJson -Path (Join-Path $directory 'manifest.json') -Document $manifest -Operation "Write $cardId@$Version manifest"
    return [pscustomobject]@{
        reference = "$cardId@$Version"
        label = $Label
        lifecycle_status = $LifecycleStatus
        source_status = $SourceStatus
        source_asset_id = $sourceId
    }
}

$zhPath = Join-Path $repositoryFull 'prompts\MP-ECOM-TOPS-001\versions\6.0.0\source\modules\zh-CN\60-action-cards.md'
$enPath = Join-Path $repositoryFull 'prompts\MP-ECOM-TOPS-001\versions\6.0.0\source\modules\en-US\60-action-cards.md'
$zhCards = Read-ActionCards -Path $zhPath
$enCards = Read-ActionCards -Path $enPath
$labels = Get-ActionLabels
if (($zhCards.Keys -join ',') -ne ($labels -join ',') -or ($enCards.Keys -join ',') -ne ($labels -join ',')) {
    throw 'Chinese and English action-card labels do not match the required P01-P33, B01-B08 order.'
}

$registered = [System.Collections.Generic.List[object]]::new()
foreach ($label in $labels) {
    $parameters = @{
        Label = $label
        Version = '1.0.0'
        Chinese = $zhCards[$label]
        English = $enCards[$label]
        LifecycleStatus = 'verified'
        SourceStatus = 'complete'
        AllowedActionSets = @($actionSetReference)
        ChangeZh = "从 $promptReference 影子模块无语义迁移 $label，保留原始中英文动作描述。"
        ChangeEn = "Migrate $label from the $promptReference shadow module without semantic change, preserving the original bilingual action description."
    }
    $registered.Add((New-ActionCard @parameters))
}

$b07RevisionZh = [pscustomobject]@{
    title = '正背指尖轻拢发丝至肩前'
    body = 'B｜原生完整头部至上衣后下摆以下的半身/膝上商品细节景别。身体近正背，重心稳定，肩颈自然舒展。主要发量已自然越过同侧肩线并垂向胸前；一侧前臂以柔和弧线抬至耳后或颈侧，手腕保持顺直放松，仅以食指、中指的指腹轻拨最后几缕发丝向前，拇指只作轻微辅助，掌心半开，其余手指自然分离微曲。画面表现“整理即将完成的轻触瞬间”，手不承担发束重量；不得整把抓握、捏夹、攥拳或拉扯头发，肘部不得高抬外张。另一只手臂沿身体低位自然下落。头部只随手势轻偏数度，不形成露脸式回望，视线离开镜头。发丝不得横跨商品后背，后领、肩线、后育克、背部廓形、袖口和后下摆完整清晰。'
}
$b07RevisionEn = [pscustomobject]@{
    title = 'Straight Back, Fingertips Lightly Sweeping Hair Forward'
    body = 'B | Native half-body or knee-up product-detail framing from the full head to below the garment''s back hem. Keep the body nearly straight to camera from the back, with stable weight and a naturally open neck and shoulder line. Most of the base hair has already passed over the same-side shoulder and falls toward the front of the torso. Raise one forearm in a soft, relaxed curve toward the area behind the ear or at the side of the neck, keeping the wrist long and neutral. Use only the pads of the index and middle fingers to lightly sweep the final few loose strands forward; the thumb gives minimal support, the palm remains half-open, and the other fingers stay softly separated and curved. Capture the finishing touch just before the grooming gesture ends: the hand must not carry the weight of the hair. Do not clutch a full bundle, pinch, close the fist, pull the hair, or flare the elbow high and outward. Let the other arm fall naturally at a low position beside the body. Turn the head only a few degrees with the gesture, never into a face-revealing over-the-shoulder look, and keep the gaze away from camera. No hair may cross the product back; the back neckline, shoulder line, back yoke, silhouette, sleeves, and back hem must remain fully legible.'
}
$b07Parameters = @{
    Label = 'B07'
    Version = '1.1.0'
    Chinese = $b07RevisionZh
    English = $b07RevisionEn
    LifecycleStatus = 'verified'
    SourceStatus = 'complete'
    AllowedActionSets = @()
    ChangeZh = '把整束抓握式移发优化为整理完成后的指尖轻触瞬间；手掌半开、手指分离、手腕顺直且不承担发束重量。'
    ChangeEn = 'Replace bundle-gripping hair movement with a finishing fingertip touch using a half-open palm, separated fingers, a neutral wrist, and no hair-bearing tension.'
}
$registered.Add((New-ActionCard @b07Parameters))

$memberReferences = @($registered | Where-Object { $_.reference -match '@1\.0\.0$' } | Select-Object -ExpandProperty reference)
if ($memberReferences.Count -ne 41) { throw "Expected 41 action-set members, found $($memberReferences.Count)." }

$setWithoutHash = [ordered]@{
    '$schema' = '../../../../schemas/yuancipu/modular-resources/action-set.schema.json'
    schema_version = 1
    resource_type = 'action_set'
    action_set_id = 'ASET-TOPS-001'
    version = '1.0.0'
    display_name = [ordered]@{ 'zh-CN' = '女装上衣动作集'; 'en-US' = "Women's Tops Action Set" }
    purpose = [ordered]@{
        'zh-CN' = '集中管理 MP-ECOM-TOPS-001@6.0.0 继承的 41 张女装上衣动作卡；本版本是完整目录，不预设用户尚未创建的细分动作集。'
        'en-US' = 'Manage the 41 women''s-top action cards inherited from MP-ECOM-TOPS-001@6.0.0 as one complete catalog without pre-creating user-defined subset action sets.'
    }
    lifecycle_status = 'verified'
    member_action_cards = @($memberReferences)
    member_order_semantics = 'ordered'
    rotation_policy = $null
    selection_policy = [ordered]@{
        hard_filters = [ordered]@{
            'zh-CN' = @(
                '动作必须兼容当前机位的原生景别与正面/背面职责。',
                '动作、道具和发丝不得遮挡上衣需要展示的商品结构。'
            )
            'en-US' = @(
                'Require compatibility with the current shot''s native framing and front/back duty.',
                'Do not allow the action, prop, or hair to obscure required top construction.'
            )
        }
        soft_preferences = [ordered]@{
            'zh-CN' = @('相邻机位优先采用不同的姿态轮廓与手势。','在满足商品展示后优先选择自然、松弛且不僵硬的动作。')
            'en-US' = @('Prefer different pose silhouettes and hand gestures in adjacent shots.','After product visibility is satisfied, prefer natural relaxed actions without stiffness.')
        }
        fallback = [ordered]@{
            'zh-CN' = '没有兼容动作时停止选择并清楚报告冲突，不自动放宽硬约束。'
            'en-US' = 'When no compatible action exists, stop and report the conflict without silently relaxing hard constraints.'
        }
    }
    supported_product_types = @('women-tops')
    inherited_sets = @()
    created_at = $createdAt
    change_summary = [ordered]@{
        'zh-CN' = '建立唯一的女装上衣动作集，纳入 41 张历史 1.0.0 动作卡；其他细分动作集留给用户在软件完成后创建。'
        'en-US' = 'Create the single women''s tops action set with all forty-one historical 1.0.0 cards, leaving future subset sets for the user to create in the completed app.'
    }
}
$setManifest = [ordered]@{}
foreach ($key in $setWithoutHash.Keys) {
    if ($key -eq 'created_at') {
        $setManifest['content_hash'] = Get-CanonicalHash -Document $setWithoutHash
    }
    $setManifest[$key] = $setWithoutHash[$key]
}
$setPath = Join-Path $repositoryFull 'resources\action-sets\ASET-TOPS-001\1.0.0\manifest.json'
Write-ImmutableJson -Path $setPath -Document $setManifest -Operation 'Write ASET-TOPS-001@1.0.0 manifest'

$lockedSources = [System.Collections.Generic.List[object]]::new()
foreach ($sequence in 1..41) {
    $sourceId = 'SRC-POSE-{0:D4}' -f $sequence
    $sourceManifestPath = Join-Path $repositoryFull "resources\source-assets\$sourceId\manifest.json"
    if (-not (Test-Path -LiteralPath $sourceManifestPath -PathType Leaf)) { throw "Missing source manifest: $sourceId" }
    $sourceManifest = Get-Content -LiteralPath $sourceManifestPath -Raw -Encoding UTF8 | ConvertFrom-Json
    $lockedSources.Add([ordered]@{ source_asset_id = $sourceId; sha256 = [string]$sourceManifest.sha256 })
}

$lockWithoutIntegrity = [ordered]@{
    '$schema' = '../../../../../schemas/yuancipu/modular-resources/resource-lock.schema.json'
    schema_version = 1
    resource_type = 'resource_lock'
    prompt_id = 'MP-ECOM-TOPS-001'
    version = '6.0.0'
    action_set_references = @($actionSetReference)
    action_card_references = @($memberReferences)
    source_assets = @($lockedSources)
    model_reference = $null
    appearance_reference = $null
    locked_at = $createdAt
}
$resourceLock = [ordered]@{}
foreach ($key in $lockWithoutIntegrity.Keys) { $resourceLock[$key] = $lockWithoutIntegrity[$key] }
$resourceLock.integrity = [ordered]@{
    algorithm = 'sha256'
    scope = 'canonical-json-excluding-integrity'
    value = Get-CanonicalHash -Document $lockWithoutIntegrity
}
$resourceLockPath = Join-Path $repositoryFull 'prompts\MP-ECOM-TOPS-001\versions\6.0.0\source\resource-lock.json'
Write-ImmutableJson -Path $resourceLockPath -Document $resourceLock -Operation 'Write MP-ECOM-TOPS-001@6.0.0 resource lock'

[pscustomobject]@{
    prompt_reference = $promptReference
    action_card_identities = 41
    action_card_versions = $registered.Count
    verified_cards = @($registered | Where-Object lifecycle_status -eq 'verified').Count
    draft_cards = @($registered | Where-Object lifecycle_status -eq 'draft').Count
    action_sets = 1
    action_set_reference = $actionSetReference
    action_set_status = 'verified'
    resource_lock = 'prompts/MP-ECOM-TOPS-001/versions/6.0.0/source/resource-lock.json'
    canonical_takeover_authorized = $false
}
