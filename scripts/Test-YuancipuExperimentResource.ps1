[CmdletBinding()]
param(
    [Parameter(Mandatory)][Alias('YuancipuExecutable')][string]$Executable,
    [string]$RepositoryRoot = (Split-Path -Parent $PSScriptRoot)
)

# This integration test copies only two explicitly selected prompt versions and
# the resource closure they need. Every mutation and Git commit is in the fixture.
$ErrorActionPreference = 'Stop'
$utf8 = [Text.UTF8Encoding]::new($false)
$sourceRoot = [IO.Path]::GetFullPath($RepositoryRoot)
$compiler = [IO.Path]::GetFullPath($Executable)
$promptId = 'MP-ECOM-TOPS-001'
$parentVersion = '8.1.16'
$fixture = Join-Path $sourceRoot ('.fr-meta-prompt/test-r-' + [Guid]::NewGuid().ToString('N').Substring(0,12))
$script:checks = 0
function Assert-Resource([bool]$Condition, [string]$Message) {
    $script:checks++
    if (-not $Condition) { throw $Message }
}
function Read-Json([string]$Path) {
    $body = [IO.File]::ReadAllText($Path)
    if ((Get-Command ConvertFrom-Json).Parameters.ContainsKey('DateKind')) { return $body | ConvertFrom-Json -DateKind String }
    return $body | ConvertFrom-Json
}
function Write-Text([string]$Relative, [string]$Body) {
    $path = Join-Path $fixture $Relative
    $null = [IO.Directory]::CreateDirectory([IO.Path]::GetDirectoryName($path))
    [IO.File]::WriteAllText($path,$Body,$utf8)
}
function Write-Json([string]$Relative, $Value) { Write-Text $Relative ($Value | ConvertTo-Json -Depth 100) }
function Set-Property($Object,[string]$Name,$Value) { $Object | Add-Member -NotePropertyName $Name -NotePropertyValue $Value -Force }
function File-Hash([string]$Path) {
    $stream = [IO.File]::OpenRead($Path)
    $sha = [Security.Cryptography.SHA256]::Create()
    try { return ([BitConverter]::ToString($sha.ComputeHash($stream))).Replace('-','').ToLowerInvariant() }
    finally { $sha.Dispose(); $stream.Dispose() }
}
function Copy-Fixture([string]$Relative) {
    if ([IO.Path]::IsPathRooted($Relative) -or $Relative -match '(^|[\\/])\.\.([\\/]|$)') { throw "Unsafe fixture source: $Relative" }
    $target = Join-Path $fixture $Relative
    if (Test-Path -LiteralPath $target) { return }
    $null = [IO.Directory]::CreateDirectory([IO.Path]::GetDirectoryName($target))
    Copy-Item -LiteralPath (Join-Path $sourceRoot $Relative) -Destination $target -Recurse
}
function Git-Fixture([string[]]$Arguments) {
    $result = @(& git -c core.safecrlf=false -c core.quotepath=false -C $fixture @Arguments 2>&1)
    if ($LASTEXITCODE -ne 0) { throw "Fixture Git failed: $($result -join [Environment]::NewLine)" }
    return ($result -join [Environment]::NewLine)
}
function Invoke-Native([string]$Action,$Payload,[string]$Namespace = 'store') {
    $request = '.fr-meta-prompt/resource-test-request.json'
    Write-Json $request @{repositoryPath=$fixture;namespace=$Namespace;action=$Action;payload=$Payload}
    $start = [Diagnostics.ProcessStartInfo]::new()
    $start.FileName = $compiler
    $start.Arguments = '--experiment-command-file "' + (Join-Path $fixture $request) + '"'
    $start.UseShellExecute = $false; $start.CreateNoWindow = $true
    $start.RedirectStandardOutput = $true; $start.RedirectStandardError = $true
    $start.StandardOutputEncoding = [Text.Encoding]::UTF8; $start.StandardErrorEncoding = [Text.Encoding]::UTF8
    $process = [Diagnostics.Process]::Start($start)
    $outputTask = $process.StandardOutput.ReadToEndAsync(); $errorTask = $process.StandardError.ReadToEndAsync()
    $process.WaitForExit()
    $code = $process.ExitCode; $output = $outputTask.GetAwaiter().GetResult(); $errorOutput = $errorTask.GetAwaiter().GetResult()
    $process.Dispose()
    if (!$output.Trim()) { throw "Native $Action returned no JSON: $errorOutput" }
    $document = $output | ConvertFrom-Json
    if ($code -ne 0 -or -not $document.ok) { throw "Native $Namespace/$Action failed: $($document.error)" }
    Assert-Resource ($document.version -eq '0.2.0') 'The integration executable is not version 0.2.0.'
    return $document.result
}
function Snapshot-Tree([string]$Directory) {
    $result = @{}
    foreach ($file in Get-ChildItem -LiteralPath $Directory -Recurse -File) {
        $result[$file.FullName.Substring($Directory.Length)] = File-Hash $file.FullName
    }
    return $result
}

if (-not (Test-Path -LiteralPath $compiler -PathType Leaf)) { throw 'The built native executable does not exist.' }
$null = [IO.Directory]::CreateDirectory($fixture)
try {
    $registry = Read-Json (Join-Path $sourceRoot 'registry.json')
    $family = @($registry.prompt_families | Where-Object {$_.prompt_id -eq $promptId})[0]
    $parent = @($family.versions | Where-Object {$_.version -eq $parentVersion})[0]
    if ($null -eq $parent) { throw "The fixed test parent $promptId@$parentVersion is not registered." }
    $family.versions = @($family.versions | Where-Object {$_.version -in @('8.0.0',$parentVersion)})
    Assert-Resource ($family.versions.Count -eq 2) 'The fixture requires exactly the explicit parent and 8.0.0.'
    $family.latest_draft = $parentVersion
    $family.latest_release = $null
    $family.recommended_version = $null
    $registry.prompt_families = @($family)
    foreach ($field in @('evaluation_runs','evaluation_cases','comparisons','fit_cards','experiments')) { Set-Property $registry $field @() }
    foreach ($relative in @('scripts','schemas','templates','config','.gitattributes',"$($family.path)/README.md","$($family.path)/CHANGELOG.md","$($family.path)/versions/8.0.0",[string]$parent.path)) { Copy-Fixture $relative }
    Write-Text 'AGENTS.md' '# Isolated resource experiment integration fixture.'
    Write-Text '.gitignore' '.fr-meta-prompt/'
    $null = [IO.Directory]::CreateDirectory((Join-Path $fixture 'evaluations/runs'))
    $null = [IO.Directory]::CreateDirectory((Join-Path $fixture 'evaluations/cases'))
    $standard = Read-Json (Join-Path $sourceRoot 'config/resource-card-standard.json')
    Copy-Fixture ([string]$standard.specification_path)
    Copy-Fixture ([string]$standard.schema_path)
    $parentRoot = Join-Path $fixture ([string]$parent.path)
    $manifest = Read-Json (Join-Path $parentRoot 'manifest.json')
    $compositionId = [string]$manifest.fusion.composition_id
    $registry.compositions = @($registry.compositions | Where-Object {$_.id -eq $compositionId})
    foreach ($composition in $registry.compositions) { Copy-Fixture ([string]$composition.path) }
    $cardIds = @($manifest.controlled_action_contract.action_card_ids)
    foreach ($setId in @($manifest.controlled_action_contract.action_set_ids)) {
        Copy-Fixture "resources/action-sets/$setId/current.json"
        $set = Read-Json (Join-Path $fixture "resources/action-sets/$setId/current.json")
        $cardIds += @($set.members)
    }
    $cardIds = @($cardIds | Sort-Object -Unique)
    foreach ($cardId in $cardIds) { Copy-Fixture "resources/action-cards/$cardId/current.json" }
    $fitId = [string]$manifest.fit_card_contract.selected_fit_id
    Copy-Fixture "resources/fit-cards/$fitId/current.json"

    # Resource cards and immutable source snapshots can reference source assets.
    # Resolve only IDs found in this limited fixture, including transitive links.
    $assetIds = [Collections.Generic.HashSet[string]]::new()
    $queue = [Collections.Generic.Queue[string]]::new()
    foreach ($directory in @((Join-Path $fixture 'resources'), (Join-Path $fixture ([string]$family.path)))) {
        foreach ($file in Get-ChildItem -LiteralPath $directory -Recurse -File -Filter '*.json') {
            foreach ($match in [regex]::Matches([IO.File]::ReadAllText($file.FullName),'"(SRC-[A-Z0-9]+(?:-[A-Z0-9]+)*)"')) {
                if ($assetIds.Add($match.Groups[1].Value)) { $queue.Enqueue($match.Groups[1].Value) }
            }
        }
    }
    while ($queue.Count) {
        $assetId = $queue.Dequeue()
        $relative = "resources/source-assets/$assetId"
        Copy-Fixture $relative
        foreach ($file in Get-ChildItem -LiteralPath (Join-Path $fixture $relative) -Recurse -File -Filter '*.json') {
            foreach ($match in [regex]::Matches([IO.File]::ReadAllText($file.FullName),'"(SRC-[A-Z0-9]+(?:-[A-Z0-9]+)*)"')) {
                if ($assetIds.Add($match.Groups[1].Value)) { $queue.Enqueue($match.Groups[1].Value) }
            }
        }
    }
    Write-Json 'registry.json' $registry
    $actionRelative = "resources/action-cards/$($cardIds[0])/current.json"
    $action = Read-Json (Join-Path $fixture $actionRelative)
    $unrelatedId = 'ACT-TEST-UNRELATED-001'
    $unrelatedRelative = "resources/action-cards/$unrelatedId/current.json"
    $unrelated = $action | ConvertTo-Json -Depth 100 | ConvertFrom-Json
    $unrelated.id = $unrelatedId
    Write-Json $unrelatedRelative $unrelated
    $parentBefore = Snapshot-Tree $parentRoot
    $null = Git-Fixture @('init','--quiet')
    $null = Git-Fixture @('config','user.name','Yuancipu Resource Fixture')
    $null = Git-Fixture @('config','user.email','resource-fixture@example.invalid')
    $null = Git-Fixture @('lfs','install','--local')
    $null = Git-Fixture @('add','--all')
    $null = Git-Fixture @('commit','--quiet','-m','Resource experiment fixture baseline')
    $baseline = (Git-Fixture @('rev-parse','HEAD')).Trim()
    $unrelatedBaseline = (Git-Fixture @('rev-parse',"HEAD:$unrelatedRelative")).Trim()

    # The selected card must join this retain operation; another card must stay
    # uncommitted even though it is a valid dirty resource in the same repository.
    $action.revision++
    $action.facts.head_gaze.'zh-CN' += ' 资源型试验验收标记：保持轻松自然的头部关系。'
    $action.facts.head_gaze.'en-US' += ' RESOURCE_EXPERIMENT_SELECTED: retain a relaxed natural head relation.'
    Write-Json $actionRelative $action
    $unrelated.revision++
    $unrelated.update_summary = 'RESOURCE_EXPERIMENT_UNRELATED: must remain local.'
    Write-Json $unrelatedRelative $unrelated
    $selectedHash = File-Hash (Join-Path $fixture $actionRelative)
    $unrelatedHash = File-Hash (Join-Path $fixture $unrelatedRelative)
    Assert-Resource ((Git-Fixture @('diff','--name-only')).Contains($actionRelative)) 'The selected resource must be unstaged before creating the experiment.'

    $experiment = Invoke-Native 'create' @{promptId=$promptId;baseVersion=$parentVersion;title='Resource experiment native fixture'}
    $id = [string]$experiment.id
    $revision = @($experiment.revisions | Where-Object {$_.id -eq $experiment.currentRevisionId})[0]
    Assert-Resource ($revision.resourceBound -eq $true) 'The fixture accidentally created a plain-text experiment.'
    Assert-Resource ([string]$revision.draft.'en-US').Contains('RESOURCE_EXPERIMENT_SELECTED') 'The experiment did not compile the selected current card.'
    $rules = $revision.ruleSources
    $ruleName = '70-camera-and-realism.md'
    Assert-Resource ($null -ne $rules.'zh-CN'.PSObject.Properties[$ruleName]) 'The fixed parent camera rule is missing.'
    $rules.'zh-CN'.$ruleName += "`n资源型试验规则验收：保持真实皮肤细节。`n"
    $rules.'en-US'.$ruleName += "`nRESOURCE_EXPERIMENT_RULE: preserve real skin detail.`n"
    $experiment = Invoke-Native 'save' @{id=$id;expectedRevision=$experiment.revision;ruleSources=$rules;reason='Resource test bilingual rule edit'}
    $revision = @($experiment.revisions | Where-Object {$_.id -eq $experiment.currentRevisionId})[0]
    Assert-Resource ($experiment.revisions.Count -eq 2) 'Saving rules did not append one immutable internal revision.'
    Assert-Resource ([string]$revision.draft.'en-US').Contains('RESOURCE_EXPERIMENT_RULE') 'Saving rule sources did not recompile the English draft.'
    Assert-Resource (@((Read-Json (Join-Path $fixture 'registry.json')).prompt_families[0].versions).Count -eq 2) 'Editing an experiment created a formal prompt version.'
    $experiment = Invoke-Native 'new_batch' @{id=$id;expectedRevision=$experiment.revision;title='Resource result';revisionId=$experiment.currentRevisionId;referenceGroupId=$null;platform='synthetic-fixture'}
    $sourceImage = Join-Path $fixture '.fr-meta-prompt/result-fixture.png'
    Copy-Item -LiteralPath (Join-Path $sourceRoot 'apps/yuancipu-desktop/src-tauri/icons/32x32.png') -Destination $sourceImage
    $sourceHash = File-Hash $sourceImage
    $import = Invoke-Native 'import_images' @{id=$id;expectedRevision=$experiment.revision;kind='result';batchId=$experiment.batches[-1].id;sources=@(@{path=$sourceImage;shot='01'})}
    Assert-Resource ($import.accepted.Count -eq 1 -and $import.rejected.Count -eq 0) 'The fixture result image was not imported.'
    $experiment = $import.experiment
    $experiment = Invoke-Native 'retain' @{id=$id;expectedRevision=$experiment.revision} 'archive'
    Assert-Resource ($experiment.archive.status -eq 'complete') "Resource retain did not complete: $($experiment.archive.error)"
    Assert-Resource ((Git-Fixture @('rev-list','--count',"$baseline..HEAD")).Trim() -eq '1') 'Resource retain did not create exactly one commit.'
    $changed = @( (Git-Fixture @('diff-tree','--no-commit-id','--name-only','-r','HEAD')) -split '\r?\n' )
    Assert-Resource ($changed -contains $actionRelative) 'The required dirty current card was omitted from the retain commit.'
    Assert-Resource ($changed -notcontains $unrelatedRelative) 'An unrelated current card was swept into the retain commit.'
    Assert-Resource ((Git-Fixture @('rev-parse',"HEAD:$unrelatedRelative")).Trim() -eq $unrelatedBaseline) 'Unrelated resource history changed.'
    Assert-Resource ((File-Hash (Join-Path $fixture $unrelatedRelative)) -eq $unrelatedHash) 'The unrelated working resource was overwritten.'
    Assert-Resource ((Git-Fixture @('diff','--name-only')).Contains($unrelatedRelative)) 'The unrelated resource no longer remains dirty.'
    Assert-Resource ((File-Hash (Join-Path $fixture $actionRelative)) -eq $selectedHash) 'The selected current resource was rewritten during retain.'
    Assert-Resource ([string]::IsNullOrWhiteSpace((Git-Fixture @('diff','--',$actionRelative)))) 'Selected current-card bytes are not represented in the commit.'
    $primaryVersion = [string]$experiment.archive.version
    Assert-Resource (-not [string]::IsNullOrWhiteSpace($primaryVersion)) 'The retained version mapping is missing.'
    $freshness = Join-Path $fixture 'scripts/Test-MetaPromptResourceFreshness.ps1'
    & $freshness -RepositoryRoot $fixture -PromptId $promptId -Version $primaryVersion -YuancipuExecutable $compiler | Out-Null
    if ($LASTEXITCODE -ne 0) { throw 'The retained resource version failed freshness validation.' }
    $script:checks++
    $parentAfter = Snapshot-Tree $parentRoot
    Assert-Resource ($parentBefore.Count -eq $parentAfter.Count) 'The old parent acquired or lost files.'
    foreach ($name in $parentBefore.Keys) { Assert-Resource ($parentAfter[$name] -eq $parentBefore[$name]) "The old parent was modified: $name" }
    Assert-Resource ((File-Hash $sourceImage) -eq $sourceHash) 'Import or retain changed the original fixture image.'
    $null = Git-Fixture @('lfs','fsck','--objects','HEAD')
    Write-Output "RESOURCE EXPERIMENT NATIVE PASSED: $checks checks; parent=$promptId@$parentVersion; retained=$primaryVersion."
    Write-Output "Fixture retained for review: $fixture"
}
catch {
    Write-Output "Resource fixture retained for diagnosis: $fixture"
    throw
}
