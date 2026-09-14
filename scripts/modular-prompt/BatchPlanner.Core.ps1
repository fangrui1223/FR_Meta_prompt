# Shared, offline compiler for canonical modular planner packages. PowerShell 5.1+.
Set-StrictMode -Version Latest
$ErrorActionPreference = 'Stop'
$script:BPUtf8 = New-Object System.Text.UTF8Encoding($false)

function Get-BPHash([byte[]]$Bytes) {
    $sha = [Security.Cryptography.SHA256]::Create()
    try { 'sha256:' + ([BitConverter]::ToString($sha.ComputeHash($Bytes))).Replace('-', '').ToLowerInvariant() }
    finally { $sha.Dispose() }
}
function Get-BPFingerprint($InputHashes) {
    $lines=@($InputHashes.Keys | Sort-Object | ForEach-Object { "$_=$($InputHashes[$_])" })
    Get-BPHash $script:BPUtf8.GetBytes(($lines -join "`n"))
}
function Get-BPFileHash([string]$Path) { Get-BPHash ([IO.File]::ReadAllBytes($Path)) }
function Read-BPJson([string]$Path) { [IO.File]::ReadAllText($Path, $script:BPUtf8).TrimStart([char]0xFEFF) | ConvertFrom-Json }
function Write-BPText([string]$Path, [string]$Text) {
    [IO.Directory]::CreateDirectory((Split-Path -Parent $Path)) | Out-Null
    [IO.File]::WriteAllText($Path, ($Text.Replace("`r`n", "`n").TrimEnd() + "`n"), $script:BPUtf8)
}
function Write-BPJson([string]$Path, $Value) { Write-BPText $Path ($Value | ConvertTo-Json -Depth 70) }
function Assert-BP([bool]$Condition, [string]$Message) { if (-not $Condition) { throw $Message } }
function Get-BPProperty($Object, [string]$Name, $Default = $null) {
    $property = $Object.PSObject.Properties[$Name]
    if ($null -eq $property) { return $Default }
    $property.Value
}
function Resolve-BPPath([string]$Root, [string]$Relative, [switch]$MustExist) {
    Assert-BP (-not [IO.Path]::IsPathRooted($Relative) -and $Relative -notmatch '(^|[\\/])\.\.([\\/]|$)|:') 'Unsafe relative path.'
    $rootFull = [IO.Path]::GetFullPath($Root).TrimEnd([char[]]@('\','/'))
    $full = [IO.Path]::GetFullPath((Join-Path $rootFull $Relative))
    Assert-BP ($full.StartsWith($rootFull + [IO.Path]::DirectorySeparatorChar, [StringComparison]::OrdinalIgnoreCase)) 'Path escaped root.'
    $part = $full
    while ($part.Length -gt $rootFull.Length) {
        if (Test-Path -LiteralPath $part) {
            $item = Get-Item -LiteralPath $part -Force
            Assert-BP (($item.Attributes -band [IO.FileAttributes]::ReparsePoint) -eq 0) 'Reparse points are not allowed in compiler paths.'
        }
        $part = Split-Path -Parent $part
    }
    if ($MustExist) { Assert-BP (Test-Path -LiteralPath $full -PathType Leaf) "Missing file: $Relative" }
    $full
}
function Get-BPQueue([string[]]$Members, [int]$Start) {
    for ($i = 0; $i -lt $Members.Count; $i++) { $Members[($Start + $i) % $Members.Count] }
}
function Get-BPQueues($Package, [string]$VariationCode) {
    Assert-BP ($VariationCode -cmatch '^V(0[1-9]|1[0-9]|2[0-8])$') 'Variation code must be V01 through V28.'
    $n = [int]$VariationCode.Substring(1)
    $result = [ordered]@{}
    foreach ($key in @('joint_ht','back_b','front_f')) {
        $pool = $Package.Rotation.pools.$key
        $members = @($pool.members)
        $start = (($n - 1) * [int]$pool.step) % $members.Count
        $next = [ordered]@{}
        if ($null -ne $pool.second_offset) {
            for ($i = 0; $i -lt $members.Count; $i++) {
                $next[$members[$i]] = @(Get-BPQueue $members (($i + [int]$pool.second_offset) % $members.Count))
            }
        }
        $result[$key] = [pscustomobject]@{ initial = @(Get-BPQueue $members $start); successors = $next }
    }
    [pscustomobject]$result
}
function Get-BPFit($Package, [string]$FitReference) {
    Assert-BP ($FitReference -cmatch '^FIT-[A-Z0-9-]+@[0-9]+\.[0-9]+\.[0-9]+$') 'Invalid fit-card reference.'
    $entries = @($Package.Fits.cards | Where-Object { $_.fit_reference -ceq $FitReference })
    Assert-BP ($entries.Count -eq 1) "Fit card is not locked in this version: $FitReference"
    $entry = $entries[0]
    Assert-BP ((Get-BPProperty $Package.Lock.files $entry.path) -ceq $entry.sha256) 'Fit catalog does not match the resource lock.'
    $fitPath = Resolve-BPPath $Package.Root $entry.path -MustExist
    Assert-BP ((Get-BPFileHash $fitPath) -ceq $entry.sha256) 'Fit-card hash mismatch.'
    $fit = Read-BPJson $fitPath
    Assert-BP ($fit.resource_type -eq 'fit_card' -and "$($fit.fit_id)@$($fit.version)" -ceq $FitReference) 'Fit-card identity mismatch.'
    Assert-BP ($fit.status -eq 'ready') 'Fit card is incomplete or awaiting a reference image.'
    Assert-BP ($fit.source_language -eq 'zh-CN' -and @($fit.synced_languages) -contains 'en-US') 'Fit card requires synchronized Chinese and English.'
    Assert-BP (@($fit.applicable_categories).Count -gt 0) 'Fit card has no compatible category.'
    foreach ($key in @('hem_landmark','shoulder_placement','sleeve_volume','sleeve_endpoint','body_ease')) {
        foreach ($lang in @('zh-CN','en-US')) { Assert-BP (-not [string]::IsNullOrWhiteSpace([string]$fit.features.$key.$lang)) "Missing fit field: $key/$lang" }
    }
    Assert-BP ($fit.kind -in @('neutral_baseline','reference_derived')) 'Unknown fit-card kind.'
    if ($fit.kind -eq 'reference_derived') {
        Assert-BP (@($fit.source_assets).Count -gt 0 -and $fit.evidence_status -eq 'reference_reviewed') 'Reference-based fit needs reviewed source evidence.'
        foreach ($asset in $fit.source_assets) {
            $assetPath = Resolve-BPPath $Package.Root $asset.path -MustExist
            Assert-BP ((Get-BPFileHash $assetPath) -ceq $asset.sha256) 'Fit reference image hash mismatch.'
            Assert-BP ((Get-BPProperty $Package.Lock.files $asset.path) -ceq $asset.sha256) 'Fit reference image is not in the resource lock.'
        }
    } else {
        Assert-BP ($fit.evidence_status -eq 'policy_baseline_no_visual_reference') 'Neutral fit cannot claim reference evidence.'
    }
    $fit
}
function Get-BPCardText($Package, [string]$Label, [string]$Language) {
    $condition = $Package.Conditions[$Label]
    $parts = [string]$condition.card_reference -split '@', 2
    $relative = "resources/action-cards/$($parts[0])/$($parts[1])/card.$Language.yaml"
    $body = [IO.File]::ReadAllText((Resolve-BPPath $Package.Root $relative -MustExist), $script:BPUtf8).Replace("`r`n", "`n")
    $match = [regex]::Match($body, '(?m)^title: (?<title>.+)$')
    Assert-BP $match.Success "Missing action title: $Label"
    $title = $match.Groups['title'].Value.Trim().Trim([char]39).Replace("''", "'")
    $match = [regex]::Match($body, '(?ms)^description: \|-\n(?<description>(?:  [^\n]*(?:\n|$))+)')
    Assert-BP $match.Success "Missing action description: $Label"
    $description = [regex]::Replace($match.Groups['description'].Value, '(?m)^  ', '').Trim()
    [pscustomobject]@{ Title=$title; Description=$description }
}
function Get-BPPackage([string]$RepositoryRoot, [string]$PromptId, [string]$Version, [switch]$SkipGeneratedCheck) {
    Assert-BP ($PromptId -cmatch '^MP-[A-Z0-9]+(?:-[A-Z0-9]+)+-\d{3}$') 'Invalid Prompt ID.'
    Assert-BP ($Version -cmatch '^\d+\.\d+\.\d+$') 'Invalid version.'
    $root = [IO.Path]::GetFullPath($RepositoryRoot)
    $registry = Read-BPJson (Resolve-BPPath $root 'registry.json' -MustExist)
    $families = @($registry.prompt_families | Where-Object { $_.prompt_id -ceq $PromptId })
    Assert-BP ($families.Count -eq 1) 'Prompt family is not registered.'
    $versions = @($families[0].versions | Where-Object { $_.version -ceq $Version })
    Assert-BP ($versions.Count -eq 1) 'Prompt version is not registered.'
    $manifestPath = Resolve-BPPath $root $versions[0].manifest -MustExist
    $versionRoot = Split-Path -Parent $manifestPath
    $manifest = Read-BPJson $manifestPath
    $assembly = Read-BPJson (Resolve-BPPath $versionRoot 'source/assembly.json' -MustExist)
    Assert-BP ($assembly.schema_version -eq 3 -and $assembly.modular_state -eq 'canonical') 'Requires canonical planner package v3.'
    Assert-BP ($assembly.canonical_authorization.state -eq 'approved') 'Package lacks canonical authorization.'
    foreach ($doc in @($manifest,$assembly)) { Assert-BP ($doc.prompt_id -ceq $PromptId -and $doc.version -ceq $Version) 'Package identity mismatch.' }
    $data = @{}
    foreach ($name in @('shot-blueprint','variation-rotation','action-conditions','fit-catalog')) {
        $data[$name] = Read-BPJson (Resolve-BPPath $versionRoot "source/data/$name.json" -MustExist)
        Assert-BP ($data[$name].prompt_id -ceq $PromptId -and $data[$name].version -ceq $Version) 'Data identity mismatch.'
    }
    $lock = Read-BPJson (Resolve-BPPath $versionRoot 'source/resource-lock.json' -MustExist)
    Assert-BP ($lock.prompt_id -ceq $PromptId -and $lock.version -ceq $Version -and $lock.schema_version -eq 3) 'Resource-lock identity mismatch.'
    $inputHashes = [ordered]@{}
    foreach ($file in $lock.files.PSObject.Properties) {
        $filePath = Resolve-BPPath $root $file.Name -MustExist
        $actual = Get-BPFileHash $filePath
        Assert-BP ($actual -ceq $file.Value) "Locked resource changed: $($file.Name)"
        $inputHashes[$file.Name] = $actual
    }
    $conditions = @{}
    foreach ($card in $data['action-conditions'].cards) {
        Assert-BP (-not $conditions.ContainsKey($card.label)) 'Duplicate action condition.'
        Assert-BP (@($lock.action_card_references) -contains $card.card_reference) 'Action reference not locked.'
        $parts = [string]$card.card_reference -split '@',2
        foreach ($name in @('manifest.json','card.zh-CN.yaml','card.en-US.yaml')) {
            Assert-BP ($null -ne $lock.files.PSObject.Properties["resources/action-cards/$($parts[0])/$($parts[1])/$name"]) 'Missing required action resource hash.'
        }
        $conditions[$card.label] = $card
    }
    Assert-BP ($conditions.Count -eq @($lock.action_card_references).Count) 'Action-condition coverage mismatch.'
    $slots = @($data['shot-blueprint'].slots)
    Assert-BP (($slots.shot_id -join ',') -eq '01,02,03,04,05,06,07,08,09') 'Shot table must define ordered 01 through 09 exactly once.'
    $rotation = $data['variation-rotation']
    Assert-BP (($rotation.codes -join ',') -eq ((1..28 | ForEach-Object { 'V'+$_.ToString('00') }) -join ',')) 'Variation codes must cover V01 through V28.'
    $used = @{}
    foreach ($key in @('joint_ht','back_b','front_f')) {
        $pool = $rotation.pools.$key
        Assert-BP ((@($slots | Where-Object {$_.action_pool -eq $key} | ForEach-Object {$_.shot_id}) -join ',') -ceq (@($pool.shots) -join ',')) 'Shot table and rotation pool assignments disagree.'
        Assert-BP (@($pool.members).Count -ge @($pool.shots).Count -and [int]$pool.step -gt 0) 'Insufficient pool or invalid step.'
        foreach ($label in $pool.members) {
            Assert-BP ($conditions.ContainsKey($label) -and -not $used.ContainsKey($label)) 'Unknown or repeated pool member.'
            $used[$label]=$true
            $condition=$conditions[$label]
            Assert-BP (($key -eq 'joint_ht' -and $condition.native_framing -in @('half_body','knee_up','seven_eighths')) -or ($key -eq 'back_b' -and $label -match '^B') -or ($key -eq 'front_f' -and $condition.native_framing -eq 'full_body' -and $condition.orientation -notin @('side','back'))) 'Pool member violates framing/orientation contract.'
        }
    }
    $pose = $data['action-conditions'].pose_policy
    Assert-BP ($pose.head_yaw_reference -eq 'thorax' -and $pose.back_head_yaw_max_degrees -eq 45 -and $pose.shoulder_thorax_follow_allowed) 'Back-pose policy differs from confirmed 45-degree thorax-relative rule.'
    $review = Read-BPJson (Resolve-BPPath $versionRoot 'source/bilingual-review.json' -MustExist)
    Assert-BP ($review.prompt_id -ceq $PromptId -and $review.version -ceq $Version) 'Bilingual-review identity mismatch.'
    $rules=@{}
    $names = @($assembly.ordered_modules.'zh-CN' | ForEach-Object { [IO.Path]::GetFileName($_) })
    Assert-BP (($names -join ',') -eq ((@($assembly.ordered_modules.'en-US' | ForEach-Object { [IO.Path]::GetFileName($_) })) -join ',')) 'Language module order mismatch.'
    foreach ($lang in @('zh-CN','en-US')) {
        $rules[$lang]=@{}
        foreach ($relative in $assembly.ordered_modules.$lang) {
            $name=[IO.Path]::GetFileName($relative)
            if ($assembly.module_sources.$name.kind -ne 'rule') { continue }
            $filePath=Resolve-BPPath $versionRoot $relative -MustExist
            $actual=Get-BPFileHash $filePath
            Assert-BP ($actual -ceq $review.modules.$name.$lang) "Bilingual source review is stale: $name/$lang"
            $rules[$lang][$name]=[IO.File]::ReadAllText($filePath,$script:BPUtf8).Replace("`r`n","`n").Trim()
            $repoRelative=$filePath.Substring($root.Length+1).Replace('\','/')
            $inputHashes[$repoRelative]=$actual
        }
    }
    foreach ($relative in @('source/assembly.json','source/bilingual-review.json','source/resource-lock.json','source/data/shot-blueprint.json','source/data/variation-rotation.json','source/data/action-conditions.json','source/data/fit-catalog.json')) {
        $p=Resolve-BPPath $versionRoot $relative -MustExist
        $inputHashes[$p.Substring($root.Length+1).Replace('\','/')]=Get-BPFileHash $p
    }
    foreach($compiler in @('BatchPlanner.Core.ps1','Build-BatchPlanner.ps1','Export-BatchMetaPrompt.ps1','Get-BatchFitCatalog.ps1')) {
        $inputHashes["scripts/modular-prompt/$compiler"]=Get-BPFileHash (Join-Path $PSScriptRoot $compiler)
    }
    $package=[pscustomobject]@{Root=$root;VersionRoot=$versionRoot;ManifestPath=$manifestPath;Manifest=$manifest;Assembly=$assembly;Shots=$data['shot-blueprint'];Rotation=$rotation;Fits=$data['fit-catalog'];Pose=$pose;Conditions=$conditions;Rules=$rules;Names=$names;Lock=$lock;InputHashes=$inputHashes}
    foreach ($fit in $package.Fits.cards) { $null=Get-BPFit $package $fit.fit_reference }
    if (-not $SkipGeneratedCheck) {
        foreach ($lang in @('zh-CN','en-US')) {
            $p=Resolve-BPPath $versionRoot "prompt.$lang.md" -MustExist
            $expected=Get-BPProperty $manifest.content_hashes "prompt.$lang.md"
            Assert-BP ((Get-BPFileHash $p) -ceq $expected) 'Complete prompt was edited directly or was not built.'
            $render=Get-BPRender $package $assembly.reference_artifact_fit $assembly.default_variation_code $lang
            Assert-BP ((Get-BPHash $script:BPUtf8.GetBytes($render.Text)) -ceq $expected) 'Generated prompt is stale relative to source/compiler; rebuild the draft.'
        }
    }
    $package
}
function Get-BPShotModule($Package, $Queues, [string]$Language) {
    $zh=$Language -eq 'zh-CN'; $lines=New-Object 'System.Collections.Generic.List[string]'
    $lines.Add($(if($zh){'## 唯一九机位母表与已计算候选'}else{'## Single shot table and precomputed candidates'}))
    foreach ($s in $Package.Shots.slots) {
        $camera=$s.camera
        if($null -ne $camera.PSObject.Properties['focal_length_mm']) { $lens=(@($camera.focal_length_mm) -join '-')+' mm' }
        else { $lens='detail '+(@($camera.detail_focal_length_mm) -join '-')+' mm; full body '+(@($camera.full_body_focal_length_mm) -join '-')+' mm' }
        $lines.Add("$($s.shot_id) | $($s.title.$Language) | $($s.framing_text.$Language) | $($s.orientations -join '/') | $($s.action_pool) | $lens | $($camera.height.$Language)")
    }
    $lines.Add($(if($zh){'开合覆盖：在商品真实支持时，01-05与08-09共同覆盖完全闭合、局部打开、敞开，各至少一次；不支持的状态不强造。每段只确定一种，闭合明确是否拉至领顶及可见内层边缘。'}else{'Closure coverage: when truly supported, 01-05 and 08-09 jointly include closed, partly open, and open at least once each. Never invent an unsupported state. Resolve one per shot, including collar-top closure and any exposed inner edge.'}))
    $limits=$Package.Rotation.batch_limits
    $lines.Add("Limits: hair_touch <= $($limits.hair_touch_max); locomotion <= $($limits.locomotion_max); two_hand_waist_or_hip <= $($limits.two_hand_waist_or_hip_max).")
    $lines.Add("Back pose: head_yaw_relative_to_thorax <= $($Package.Pose.back_head_yaw_max_degrees) degrees; small coordinated shoulder/thorax follow allowed; maximum is not a target.")
    $lines.Add('01-05 H/T: '+($Queues.joint_ht.initial -join ','))
    $lines.Add('06 B: '+($Queues.back_b.initial -join ','))
    foreach($key in $Queues.back_b.successors.Keys) { $lines.Add("07 after selected ${key}: "+($Queues.back_b.successors[$key] -join ',')) }
    $lines.Add('08 F: '+($Queues.front_f.initial -join ','))
    foreach($key in $Queues.front_f.successors.Keys) { $lines.Add("09 after selected ${key}: "+($Queues.front_f.successors[$key] -join ',')) }
    $lines -join "`n`n"
}
function Get-BPActionModule($Package,[string]$Language) {
    $lines=New-Object 'System.Collections.Generic.List[string]'
    $lines.Add($(if($Language -eq 'zh-CN'){'## 本批可达动作卡与条件'}else{'## Reachable action cards and conditions'}))
    foreach($pool in @('joint_ht','back_b','front_f')) { foreach($label in $Package.Rotation.pools.$pool.members) {
        $c=$Package.Conditions[$label];$text=Get-BPCardText $Package $label $Language
        $conditions=[ordered]@{native_framing=$c.native_framing;orientation=$c.orientation;required_bottom_pocket=$c.required_bottom_pocket;pocket_contact_only=$c.pocket_contact_only;hair_touch=$c.hair_touch;locomotion=$c.locomotion;two_hand_waist_or_hip=$c.two_hand_waist_or_hip;support=$c.support;prop=$c.prop}
        $lines.Add("### $label | $($text.Title)")
        $lines.Add(($conditions | ConvertTo-Json -Compress))
        $lines.Add($text.Description)
    } }
    $lines -join "`n`n"
}
function Get-BPRender($Package,[string]$FitReference,[string]$VariationCode,[string]$Language) {
    Assert-BP ($Language -cin @('zh-CN','en-US')) 'Language must be zh-CN or en-US.'
    $fit=Get-BPFit $Package $FitReference; $queues=Get-BPQueues $Package $VariationCode
    $modules=[ordered]@{}
    foreach($name in $Package.Names) {
        if($name -eq '40-shot-and-rotation.md') { $modules[$name]=Get-BPShotModule $Package $queues $Language }
        elseif($name -eq '60-action-cards.md') { $modules[$name]=Get-BPActionModule $Package $Language }
        else { $modules[$name]=$Package.Rules[$Language][$name] }
        if($name -eq '38-fit-resolution.md') {
            $fitLines=@("FIT_REFERENCE: $FitReference", $fit.title.$Language, $fit.notes.$Language, ('Categories: '+($fit.applicable_categories -join ', ')), $fit.structural_constraints.$Language)
            foreach($key in @('hem_landmark','shoulder_placement','sleeve_volume','sleeve_endpoint','body_ease')) { $fitLines += "${key}: $($fit.features.$key.$Language)" }
            $modules[$name] += "`n`n"+($fitLines -join "`n")
        }
    }
    $header="# $($Package.Manifest.prompt_id)@$($Package.Manifest.version)#$Language`n`nLifecycle: $($Package.Manifest.status)`nBATCH_VARIATION_CODE: $VariationCode`nFIT_REFERENCE: $FitReference"
    $blocks=New-Object 'System.Collections.Generic.List[string]';$blocks.Add($header)
    foreach($body in $modules.Values){$blocks.Add([string]$body)}
    $blocks.Add($(if($Language -eq 'zh-CN'){'## 唯一正常输出格式'}else{'## Only normal output format'}))
    foreach($shot in $Package.Shots.slots) {
        $prefix=if($Language -eq 'zh-CN'){'提示词'}else{'Prompt '}
        $body=if($Language -eq 'zh-CN'){'<一段完整、已解析的中文生图提示词>'}else{'<One complete English image prompt containing resolved facts>'}
        $blocks.Add("[$prefix$($shot.shot_id) | $($shot.title.$Language)]`n$body")
    }
    $text=($blocks -join "`n`n").TrimEnd()+"`n"
    Assert-BP ($text -notmatch '(?i)\b3\s*[:：]\s*4\b|\b\d{3,5}\s*[x×]\s*\d{3,5}\b|\b(?:4k|8k)\b') 'Unexpected hard-coded canvas setting in compiled prompt.'
    [pscustomobject]@{Text=$text;Modules=$modules;Queues=$queues;Fit=$fit}
}
function Find-BPPlan($Package,[string]$VariationCode,[string[]]$EligibleLabels) {
    $q=Get-BPQueues $Package $VariationCode
    if($null -eq $EligibleLabels -or $EligibleLabels.Count -eq 0){return}
    $eligible=@{};foreach($label in $EligibleLabels){$eligible[$label]=$true}
    foreach($key in @('joint_ht','back_b','front_f')) {
        if(@($Package.Rotation.pools.$key.members | Where-Object {$eligible.ContainsKey($_)}).Count -lt @($Package.Rotation.pools.$key.shots).Count){return}
    }
    $state=@{selected=New-Object 'System.Collections.Generic.List[string]';result=$null}
    $search={ param([int]$index)
        if($index -eq 9){$state.result=@($state.selected.ToArray());return $true}
        $queue=if($index -lt 5){@($q.joint_ht.initial)}elseif($index -eq 5){@($q.back_b.initial)}elseif($index -eq 6){@($q.back_b.successors[$state.selected[5]])}elseif($index -eq 7){@($q.front_f.initial)}else{@($q.front_f.successors[$state.selected[7]])}
        $minimum=0
        if($index -gt 0 -and $index -lt 5){$minimum=[array]::IndexOf($queue,$state.selected[$index-1])+1}
        for($i=$minimum;$i -lt $queue.Count;$i++) {
            $label=$queue[$i];if(-not $eligible.ContainsKey($label) -or $state.selected.Contains($label)){continue}
            $current=@($state.selected.ToArray())+@($label);$valid=$true
            foreach($pair in @(@('hair_touch','hair_touch_max'),@('locomotion','locomotion_max'),@('two_hand_waist_or_hip','two_hand_waist_or_hip_max'))) {
                $count=@($current | Where-Object {$Package.Conditions[$_].($pair[0])}).Count
                if($count -gt [int]$Package.Rotation.batch_limits.($pair[1])){$valid=$false;break}
            }
            if($index -eq 6 -and $Package.Conditions[$label].native_framing -eq 'full_body' -and $Package.Conditions[$state.selected[5]].native_framing -eq 'full_body'){$valid=$false}
            if(-not $valid){continue}
            $state.selected.Add($label)
            if(& $search ($index+1)){return $true}
            $state.selected.RemoveAt($state.selected.Count-1)
        }
        return $false
    }
    $found=& $search 0
    if($found){$state.result}
}
