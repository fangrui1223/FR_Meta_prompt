[CmdletBinding()]
param(
    [Parameter(Mandatory)][string]$Executable,
    [string]$RepositoryRoot = (Split-Path -Parent $PSScriptRoot)
)
$ErrorActionPreference = 'Stop'
$utf8 = [Text.UTF8Encoding]::new($false)
$taskRoot = [IO.Path]::GetFullPath($RepositoryRoot)
$fixture = Join-Path $taskRoot ('.fr-meta-prompt/test-n-' + [Guid]::NewGuid().ToString('N').Substring(0,12))
New-Item -ItemType Directory -Path $fixture | Out-Null
function Write-Text([string]$Relative,[string]$Body) {
    $path = Join-Path $fixture $Relative
    [IO.Directory]::CreateDirectory([IO.Path]::GetDirectoryName($path)) | Out-Null
    [IO.File]::WriteAllText($path,$Body,$utf8)
}
function Write-Json([string]$Relative,$Value) { Write-Text $Relative ($Value | ConvertTo-Json -Depth 100) }
function Assert-True([bool]$Condition,[string]$Message) { if (!$Condition) { throw $Message }; $script:checks++ }
function Git-Fixture([string[]]$Arguments) {
    $value = & git -c core.safecrlf=false -c core.quotepath=false -C $fixture @Arguments 2>&1
    if ($LASTEXITCODE -ne 0) { throw "Fixture Git failed: $value" }
    return ($value -join [Environment]::NewLine)
}
function Invoke-Native([string]$Action,$Payload,[string]$Namespace = 'store',[switch]$ExpectFailure) {
    Write-Json '.fr-meta-prompt/native-request.json' @{repositoryPath=$fixture;namespace=$Namespace;action=$Action;payload=$Payload}
    $start = [Diagnostics.ProcessStartInfo]::new()
    $start.FileName = [IO.Path]::GetFullPath($Executable)
    $start.Arguments = '--experiment-command-file "' + (Join-Path $fixture '.fr-meta-prompt/native-request.json') + '"'
    $start.UseShellExecute = $false; $start.CreateNoWindow = $true
    $start.RedirectStandardOutput = $true; $start.RedirectStandardError = $true
    $start.StandardOutputEncoding = [Text.Encoding]::UTF8; $start.StandardErrorEncoding = [Text.Encoding]::UTF8
    $process = [Diagnostics.Process]::Start($start)
    $outputTask = $process.StandardOutput.ReadToEndAsync(); $errorTask = $process.StandardError.ReadToEndAsync()
    $process.WaitForExit()
    $code = $process.ExitCode; $result = $outputTask.GetAwaiter().GetResult(); $errorOutput = $errorTask.GetAwaiter().GetResult()
    $process.Dispose()
    if (!$result.Trim()) { throw "Native $Action returned no JSON: $errorOutput" }
    $document = $result | ConvertFrom-Json
    if ($ExpectFailure) { Assert-True ($code -ne 0 -and !$document.ok) "Expected $Action to reject unsafe/stale input"; return $document }
    if ($code -ne 0 -or !$document.ok) { throw "Native $Namespace/$Action failed: $($document.error)" }
    Assert-True ($document.version -eq '0.2.0') 'Wrong executable version'
    return $document.result
}
$script:checks = 0
foreach ($directory in @('scripts','schemas','templates','config')) {
    Copy-Item -LiteralPath (Join-Path $taskRoot $directory) -Destination (Join-Path $fixture $directory) -Recurse
}
$standard = Get-Content -Raw -LiteralPath (Join-Path $taskRoot 'config/resource-card-standard.json') | ConvertFrom-Json
$standardTarget = Join-Path $fixture $standard.specification_path
[IO.Directory]::CreateDirectory([IO.Path]::GetDirectoryName($standardTarget)) | Out-Null
Copy-Item -LiteralPath (Join-Path $taskRoot $standard.specification_path) -Destination $standardTarget
Copy-Item -LiteralPath (Join-Path $taskRoot '.gitattributes') -Destination $fixture
Write-Text 'AGENTS.md' '# Isolated native experiment fixture; no user business data.'
Write-Text '.gitignore' '.fr-meta-prompt/'
[IO.Directory]::CreateDirectory((Join-Path $fixture 'evaluations/runs')) | Out-Null
[IO.Directory]::CreateDirectory((Join-Path $fixture 'evaluations/cases')) | Out-Null
$promptId = 'MP-TEST-EXPERIMENT-001'
$versionPath = "prompts/$promptId/versions/1.0.0"
Write-Text "prompts/$promptId/README.md" '# Isolated example family'
Write-Text "prompts/$promptId/CHANGELOG.md" '# Initial fixture, bilingual and unreleased.'
Write-Text "$versionPath/prompt.zh-CN.md" '隔离测试中文提示词。'
Write-Text "$versionPath/prompt.en-US.md" 'Isolated English test prompt.'
$hashes = @{}
foreach ($lang in @('zh-CN','en-US')) { $hashes[$lang] = 'sha256:' + (Get-FileHash -LiteralPath (Join-Path $fixture "$versionPath/prompt.$lang.md") -Algorithm SHA256).Hash.ToLowerInvariant() }
Write-Json "$versionPath/manifest.json" @{
    schema_version=1;content_type='prompt';prompt_id=$promptId;version='1.0.0';status='draft';created_at='2026-09-27';parent_version=$null
    title=@{'zh-CN'='隔离测试';'en-US'='Isolated test'};source_language='zh-CN';synced_languages=@('en-US');target_models=@()
    files=@{'zh-CN'='prompt.zh-CN.md';'en-US'='prompt.en-US.md'};hashes=$hashes
    input_contract=@{reference_count=1};output_contract=@{standalone_prompt_count=1}
    iteration_record=@{reason='Synthetic validation';solved_issues=@();remaining_issues=@()}
}
Write-Json 'registry.json' @{
    schema_version=1;repository_id='FR-META-PROMPT';updated_at='2026-09-27'
    prompt_families=@(@{prompt_id=$promptId;title=@{'zh-CN'='隔离测试';'en-US'='Isolated test'};path="prompts/$promptId";family_status='active';source_language='zh-CN';languages=@('zh-CN','en-US');latest_release=$null;recommended_version=$null;latest_draft='1.0.0';current_evaluation_evidence_status='not_assessed';versions=@(@{version='1.0.0';status='draft';created_at='2026-09-27';path=$versionPath;manifest="$versionPath/manifest.json"})})
    evaluation_cases=@();evaluation_runs=@();comparisons=@()
}
$null = Git-Fixture @('init','--quiet')
$null = Git-Fixture @('config','user.name','Yuancipu Fixture')
$null = Git-Fixture @('config','user.email','fixture@example.invalid')
$null = Git-Fixture @('lfs','install','--local')
$null = Git-Fixture @('add','--all')
$null = Git-Fixture @('commit','--quiet','-m','Fixture baseline')
$source = Join-Path $fixture '.fr-meta-prompt/original-test.png'
[IO.Directory]::CreateDirectory([IO.Path]::GetDirectoryName($source)) | Out-Null
Copy-Item -LiteralPath (Join-Path $taskRoot 'apps/yuancipu-desktop/src-tauri/icons/32x32.png') -Destination $source
$sourceHash = (Get-FileHash -LiteralPath $source).Hash
$value = Invoke-Native 'create' @{promptId=$promptId;baseVersion='1.0.0';title='Native fixture round'}
$id = $value.id
$firstRevision = $value.currentRevisionId
$value = Invoke-Native 'new_reference_group' @{id=$id;expectedRevision=$value.revision;title='First reference'}
$firstGroup = $value.activeReferenceGroupId
$import = Invoke-Native 'import_images' @{id=$id;expectedRevision=$value.revision;kind='reference';groupId=$firstGroup;sources=@(@{path=$source})}
$value = $import.experiment
Assert-True ($import.accepted.Count -eq 1) 'Reference import incomplete'
$roles = Invoke-Native 'save_role' @{promptId=$promptId;label='持久化测试职责'}
$role = @($roles.roles | Where-Object {$_.label -eq '持久化测试职责'})[0].id
$images = @($value.referenceGroups[0].images | ForEach-Object {@{id=$_.id;role=$role}})
$value = Invoke-Native 'update_images' @{id=$id;expectedRevision=$value.revision;kind='reference';groupId=$firstGroup;images=$images}
$value = Invoke-Native 'new_batch' @{id=$id;expectedRevision=$value.revision;title='Initial result';revisionId=$firstRevision;referenceGroupId=$firstGroup}
$firstBatch = $value.batches[-1].id
foreach ($count in @(3,4)) {
    $sources = @(1..$count | ForEach-Object {@{path=$source}})
    $import = Invoke-Native 'import_images' @{id=$id;expectedRevision=$value.revision;kind='result';batchId=$firstBatch;sources=$sources}
    $value = $import.experiment
    Assert-True ($import.accepted.Count -eq $count) 'Result import silently truncated'
}
Assert-True ($value.batches[0].images.Count -eq 7) '3+4 retries must remain together'
for ($i=1; $i -le 5; $i++) {
    $value = Invoke-Native 'save' @{id=$id;expectedRevision=$value.revision;reason="fixture edit $i";draft=@{'zh-CN'="测试修改 $i";'en-US'="Test edit $i"}}
}
$registry = Get-Content -Raw (Join-Path $fixture 'registry.json') | ConvertFrom-Json
Assert-True ($registry.prompt_families[0].versions.Count -eq 1) 'Internal edits created formal versions'
Assert-True ($value.batches[0].revisionId -eq $firstRevision) 'Old images lost original prompt'
$value = Invoke-Native 'new_reference_group' @{id=$id;expectedRevision=$value.revision;title='Replacement reference';cloneFromId=$firstGroup}
$newGroup = $value.activeReferenceGroupId
$value = Invoke-Native 'new_batch' @{id=$id;expectedRevision=$value.revision;title='Current result';revisionId=$value.currentRevisionId;referenceGroupId=$newGroup}
$import = Invoke-Native 'import_images' @{id=$id;expectedRevision=$value.revision;kind='result';batchId=$value.batches[-1].id;sources=@(@{path=$source})}
$value = $import.experiment
$import = Invoke-Native 'import_images' @{id=$id;expectedRevision=$value.revision;kind='result';batchId=$firstBatch;sources=@(@{path=$source})}
$value = $import.experiment
Assert-True ($value.batches[0].images.Count -eq 8 -and $value.batches[0].referenceGroupId -eq $firstGroup) 'Old-batch late import changed provenance'
$value = Invoke-Native 'new_batch' @{id=$id;expectedRevision=$value.revision;title='121 same-shot candidates';revisionId=$value.currentRevisionId;referenceGroupId=$newGroup}
$bulkBatch = $value.batches[-1].id
for ($offset=0; $offset -lt 121; $offset+=16) {
    $amount = [Math]::Min(16,121-$offset)
    $sources = @(1..$amount | ForEach-Object {@{path=$source}})
    $import = Invoke-Native 'import_images' @{id=$id;expectedRevision=$value.revision;kind='result';batchId=$bulkBatch;sources=$sources}
    $value = $import.experiment
    Assert-True ($import.accepted.Count -eq $amount) 'Large round import silently truncated'
}
Assert-True ($value.batches[-1].images.Count -eq 121) 'Large batch did not remain in one user batch'
$null = Invoke-Native 'rate' @{id=$id;expectedRevision=1;rating='S';feedback='stale fixture'} -ExpectFailure
$value = Invoke-Native 'rate' @{id=$id;expectedRevision=$value.revision;rating='S';feedback='Synthetic fixture only'}
$value = Invoke-Native 'set_status' @{id=$id;expectedRevision=$value.revision;status='ended'}
$value = Invoke-Native 'set_status' @{id=$id;expectedRevision=$value.revision;status='active'}
Write-Text 'user-notes.txt' 'Unrelated staged user work'
$null = Git-Fixture @('add','--','user-notes.txt')
$registry | Add-Member -NotePropertyName unrelated_user_note -NotePropertyValue 'Do not commit this note'
Write-Json 'registry.json' $registry
$value = Invoke-Native 'retain' @{id=$id;expectedRevision=$value.revision} 'archive'
Assert-True ($value.archive.status -eq 'complete') "History incomplete: $($value.archive.error)"
Assert-True ((Git-Fixture @('diff','--cached','--name-only')).Trim() -eq 'user-notes.txt') 'Unrelated staged work was changed'
$committedRegistry = (Git-Fixture @('show','HEAD:registry.json')) | ConvertFrom-Json
Assert-True (!$committedRegistry.PSObject.Properties['unrelated_user_note']) 'Unrelated registry edit was committed'
$workingRegistry = Get-Content -Raw (Join-Path $fixture 'registry.json') | ConvertFrom-Json
Assert-True ($workingRegistry.unrelated_user_note -eq 'Do not commit this note') 'Working registry edit was lost'
Assert-True ($workingRegistry.prompt_families[0].versions.Count -eq 2) 'Retaining a round must create one primary version'
$archive = Get-Content -Raw (Join-Path $fixture "evaluations/experiments/$id/index.json") | ConvertFrom-Json
Assert-True ((@($archive.batches | ForEach-Object {$_.images}).Count) -eq 130) 'Retained round lost images'
$largeArchive = @($archive.batches | Where-Object {$_.id -eq $bulkBatch})[0]
Assert-True ($largeArchive.run_ids.Count -eq 3 -and $largeArchive.images.Count -eq 121) 'Large user batch was not safely mapped to internal Runs'
foreach ($runId in $largeArchive.run_ids) {
    $run = Get-Content -Raw -LiteralPath (Join-Path $fixture "evaluations/runs/$runId/run.json") | ConvertFrom-Json
    Assert-True (@($run.shot_contract.generated_shots | Where-Object {$_ -notmatch '^\d{2}$'}).Count -eq 0) 'Large-batch shot identifiers break old Run readers'
    Assert-True ($run.planned_coverage_status -eq 'not_assessed') 'Received image count claimed planned-shot coverage'
}
Assert-True ($archive.stability.status -eq 'not_assessed') 'Mixed samples claimed statistical stability'
Assert-True ((Get-FileHash -LiteralPath $source).Hash -eq $sourceHash) 'Original source image changed'
$null = Git-Fixture @('lfs','fsck','--objects','HEAD')
$null = Invoke-Native 'save' @{id=$id;expectedRevision=$value.revision;reason='reject retained edit';draft=@{'zh-CN'='不能回写';'en-US'='Must not overwrite'}} -ExpectFailure
$overview = Invoke-Native 'overview' @{} 'archive'
Assert-True (@($overview.experiments | Where-Object {$_.id -eq $id -and $_.archive.status -eq 'complete'}).Count -eq 1) 'Saved round missing from overview'
Write-Output "Native experiment checks: $checks passed"
Write-Output "Fixture retained for review: $fixture"
