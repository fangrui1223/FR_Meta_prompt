[CmdletBinding()]
param([string]$RepositoryRoot)
$ErrorActionPreference = 'Stop'
if (-not $RepositoryRoot) { $RepositoryRoot = Split-Path -Parent $PSScriptRoot }
$utf8 = New-Object Text.UTF8Encoding($false)
$gitExecutable = (Get-Command git.exe -CommandType Application -ErrorAction Stop | Select-Object -First 1).Source
$root = [IO.Path]::GetFullPath($RepositoryRoot)
$fixture = Join-Path $root ('.fr-meta-prompt/yuancipu/test-sandboxes/history-' + [guid]::NewGuid().ToString('N'))
$null = [IO.Directory]::CreateDirectory($fixture)
$checks = 0
function Assert-True([bool]$Value,[string]$Message) { if (!$Value) { throw $Message }; $script:checks++ }
function Put([string]$Path,[string]$Body) { $null=[IO.Directory]::CreateDirectory((Split-Path -Parent $Path)); [IO.File]::WriteAllText($Path,$Body,$utf8) }
function Json([string]$Path,$Value) { Put $Path ($Value|ConvertTo-Json -Depth 50) }
function Git([string[]]$Arguments) {
    $output=@(& $script:gitExecutable -c core.safecrlf=false -c core.quotepath=false -C $fixture @Arguments 2>&1)
    if($LASTEXITCODE){throw "Fixture Git failed: $output"}; return ($output -join "`n").Trim()
}
function Invoke-History([string]$Plan,[switch]$Failure,[switch]$Release) {
    $savedPreference=$ErrorActionPreference
    $ErrorActionPreference='Continue'
    if ($Release) {
        $output=@(& powershell.exe -NoProfile -ExecutionPolicy Bypass -File (Join-Path $root 'scripts/Save-YuancipuExperimentHistory.ps1') -RepositoryRoot $fixture -PlanPath $Plan -ReleasePreparedLock 2>&1)
    } else {
        $output=@(& powershell.exe -NoProfile -ExecutionPolicy Bypass -File (Join-Path $root 'scripts/Save-YuancipuExperimentHistory.ps1') -RepositoryRoot $fixture -PlanPath $Plan 2>&1)
    }
    $code=$LASTEXITCODE
    $ErrorActionPreference=$savedPreference
    if($Failure){Assert-True ($code -ne 0) 'Expected unsafe transaction to fail';return}
    if($code){throw "History failed (exit $code; release=$Release; caller=$($MyInvocation.ScriptLineNumber)): $($output -join [Environment]::NewLine)"}
    return ($output[-1] | ConvertFrom-Json)
}
Copy-Item -LiteralPath (Join-Path $root '.gitattributes') -Destination $fixture
Put (Join-Path $fixture '.gitignore') '.fr-meta-prompt/'
$registry=@{schema_version=1;repository_id='FR-META-PROMPT';prompt_families=@();evaluation_cases=@();evaluation_runs=@();comparisons=@();experiments=@()}
Json (Join-Path $fixture 'registry.json') $registry
$null=[IO.Directory]::CreateDirectory((Join-Path $fixture 'scripts'))
Copy-Item -LiteralPath (Join-Path $root 'scripts/Test-PromptRepository.ps1') -Destination (Join-Path $fixture 'scripts/Test-PromptRepository.ps1')
$null=Git @('init','--quiet')
$null=Git @('config','user.name','History fixture')
$null=Git @('config','user.email','fixture@example.invalid')
$null=Git @('lfs','install','--local')
$null=Git @('add','--all')
$null=Git @('commit','--quiet','-m','Fixture baseline')
$head=Git @('rev-parse','HEAD')
Put (Join-Path $fixture 'user.txt') 'Keep this staged user work'
$null=Git @('add','--','user.txt')
$oldIndex=[IO.File]::ReadAllBytes((Join-Path $fixture '.git/index'))
$transaction=Join-Path $fixture '.fr-meta-prompt/archive'
$stage=Join-Path $transaction 'stage'
$null=[IO.Directory]::CreateDirectory((Join-Path $stage 'evidence'))
$attrs=[IO.File]::ReadAllText((Join-Path $fixture '.gitattributes'))+"`nevidence/** -text -eol`n"
Put (Join-Path $stage '.gitattributes') $attrs
Copy-Item -LiteralPath (Join-Path $root 'apps/yuancipu-desktop/src-tauri/icons/32x32.png') -Destination (Join-Path $stage 'evidence/image.png')
Put (Join-Path $stage 'evidence/prompt.md') "Frozen CRLF evidence`r`nsecond line`r`n"
$registry.archive_note='This operation only'
Json (Join-Path $stage 'registry.json') $registry
$files=@(Get-ChildItem -LiteralPath $stage -Recurse -Force -File|ForEach-Object {@{path=$_.FullName.Substring($stage.Length+1).Replace('\','/');sha256='sha256:'+(Get-FileHash -LiteralPath $_.FullName -Algorithm SHA256).Hash.ToLowerInvariant()}})
$plan=@{schemaVersion=1;archiveId='EXP-HISTORY-FIXTURE';expectedHead=$head;stageRoot=$stage;files=$files;immutablePaths=@('evidence/prompt.md','evidence/image.png');resourceBound=$false}
$planPath=Join-Path $transaction 'git-plan.json'
Json $planPath $plan
# Simulate local publication plus an unrelated, unstaged registry change.
Copy-Item -LiteralPath (Join-Path $stage 'evidence') -Destination $fixture -Recurse
Copy-Item -LiteralPath (Join-Path $stage '.gitattributes') -Destination $fixture -Force
$registry.unrelated_user_note='Must stay local'
Json (Join-Path $fixture 'registry.json') $registry
$workingRegistryHash=(Get-FileHash -LiteralPath (Join-Path $fixture 'registry.json')).Hash
$saved=Invoke-History $planPath
Assert-True ((Git @('diff','--cached','--name-only')) -eq 'user.txt') 'User staged file changed'
$committed=(Git @('show','HEAD:registry.json'))|ConvertFrom-Json
Assert-True (!$committed.PSObject.Properties['unrelated_user_note']) 'Unrelated registry change leaked into commit'
Assert-True ((Get-FileHash -LiteralPath (Join-Path $fixture 'registry.json')).Hash -eq $workingRegistryHash) 'Working registry was overwritten'
$frozen=Git @('hash-object','--no-filters','--',(Join-Path $stage 'evidence/prompt.md'))
Assert-True ((Git @('rev-parse','HEAD:evidence/prompt.md')) -eq $frozen) 'Git normalized frozen execution bytes'
$null=Git @('lfs','fsck','--objects','HEAD')
$same=Invoke-History $planPath
Assert-True ($same.commit -eq $saved.commit) 'Retry created a duplicate commit'
# Simulate a crash after update-ref but before replacing the main index.
$journalPath=Join-Path $transaction 'git-journal.json'
$journal=Get-Content -LiteralPath $journalPath -Raw|ConvertFrom-Json
$journal.phase='committed'
Json $journalPath $journal
[IO.File]::WriteAllBytes((Join-Path $fixture '.git/index'),$oldIndex)
$recovered=Invoke-History $planPath
Assert-True ($recovered.commit -eq $saved.commit -and $recovered.recovered) 'Commit/index interruption did not recover'
Assert-True ((Git @('diff','--cached','--name-only')) -eq 'user.txt') 'Recovery changed user staged work'
# Reopening on another branch with the same commit must not reuse its journal.
$originalBranch=Git @('symbolic-ref','HEAD')
$null=Git @('branch','fixture-other')
$null=Git @('symbolic-ref','HEAD','refs/heads/fixture-other')
$beforeWrongBranch=(Get-FileHash -LiteralPath (Join-Path $fixture '.git/index')).Hash
Invoke-History $planPath -Failure
Assert-True ((Git @('symbolic-ref','HEAD')) -eq 'refs/heads/fixture-other') 'Recovery switched branches'
Assert-True ((Get-FileHash -LiteralPath (Join-Path $fixture '.git/index')).Hash -eq $beforeWrongBranch) 'Wrong-branch recovery changed index'
$null=Git @('symbolic-ref','HEAD',$originalBranch)
# Simulate process death after writing its own complete index.lock, before
# update-ref. The exact lock is resumed; arbitrary locks remain untouched.
$journal.phase='prepared';$journal.ownerPid=0
Json $journalPath $journal
$null=Git @('update-ref',$originalBranch,[string]$journal.parent,[string]$journal.commit)
[IO.File]::WriteAllBytes((Join-Path $fixture '.git/index'),$oldIndex)
Put (Join-Path $fixture '.git/index.lock') 'Another transaction lock'
$foreignLock=(Get-FileHash -LiteralPath (Join-Path $fixture '.git/index.lock')).Hash
Invoke-History $planPath -Failure
Assert-True ((Get-FileHash -LiteralPath (Join-Path $fixture '.git/index.lock')).Hash -eq $foreignLock) 'Foreign lock was changed'
Assert-True ((Git @('rev-parse','HEAD')) -eq $journal.parent) 'Foreign-lock failure changed HEAD'
[IO.File]::Copy([string]$journal.nextIndex,(Join-Path $fixture '.git/index.lock'),$true)
$preparedRecovery=Invoke-History $planPath
Assert-True ($preparedRecovery.commit -eq $saved.commit -and $preparedRecovery.recovered) 'Prepared lock interruption did not recover'
Assert-True (!(Test-Path -LiteralPath (Join-Path $fixture '.git/index.lock'))) 'Owned lock remained after recovery'
Assert-True ((Git @('diff','--cached','--name-only')) -eq 'user.txt') 'Prepared recovery changed user staged work'
# CAS succeeded, but the process died before recording phase=committed.
$journal=Get-Content -LiteralPath $journalPath -Raw|ConvertFrom-Json
$journal.phase='prepared';$journal.ownerPid=0
Json $journalPath $journal
[IO.File]::WriteAllBytes((Join-Path $fixture '.git/index'),$oldIndex)
[IO.File]::Copy([string]$journal.nextIndex,(Join-Path $fixture '.git/index.lock'),$true)
$postCas=Invoke-History $planPath
Assert-True ($postCas.commit -eq $saved.commit -and $postCas.recovered) 'CAS-before-journal interruption did not recover'
Assert-True ((Git @('diff','--cached','--name-only')) -eq 'user.txt') 'Post-CAS recovery changed staged work'
# Current dependencies change after validation, with either no lock yet or
# the complete prepared lock present. Neither window may advance the branch.
$journal.phase='prepared';$journal.ownerPid=0
Json $journalPath $journal
$null=Git @('update-ref',$originalBranch,[string]$journal.parent,[string]$journal.commit)
[IO.File]::WriteAllBytes((Join-Path $fixture '.git/index'),$oldIndex)
Put (Join-Path $fixture 'evidence/prompt.md') 'Current dependency changed after preparation'
$expectedStaging=Git @('ls-files','--stage')
Invoke-History $planPath -Failure
Assert-True ((Git @('rev-parse','HEAD')) -eq $journal.parent) 'Changed dependency committed before lock creation'
[IO.File]::Copy([string]$journal.nextIndex,(Join-Path $fixture '.git/index.lock'),$true)
Invoke-History $planPath -Failure
Assert-True ((Git @('rev-parse','HEAD')) -eq $journal.parent) 'Changed dependency committed from prepared lock'
Assert-True (!(Test-Path -LiteralPath (Join-Path $fixture '.git/index.lock'))) 'Changed-dependency recovery stranded its own lock'
Assert-True ((Git @('ls-files','--stage')) -eq $expectedStaging) 'Changed-dependency recovery altered staging'
Assert-True ([IO.File]::ReadAllText((Join-Path $fixture 'evidence/prompt.md')) -eq 'Current dependency changed after preparation') 'Changed current dependency was overwritten'
[IO.File]::Copy([string]$journal.nextIndex,(Join-Path $fixture '.git/index.lock'),$true)
$released=Invoke-History $planPath -Release
Assert-True ($released.released -and !$released.commit) 'Explicit fork recovery advanced a prepared transaction'
Assert-True ((Git @('rev-parse','HEAD')) -eq $journal.parent) 'Explicit fork recovery changed HEAD'
Copy-Item -LiteralPath (Join-Path $stage 'evidence/prompt.md') -Destination (Join-Path $fixture 'evidence/prompt.md') -Force
$saved=Invoke-History $planPath
Assert-True ((Git @('diff','--cached','--name-only')) -eq 'user.txt') 'Unlocked transaction cannot be retried'
# Target staging is never consumed, even if it would make a commit convenient.
$blocked=Join-Path $fixture '.fr-meta-prompt/blocked'
$null=[IO.Directory]::CreateDirectory($blocked)
$plan.archiveId='EXP-BLOCKED-FIXTURE';$plan.expectedHead=Git @('rev-parse','HEAD')
Json (Join-Path $blocked 'git-plan.json') $plan
$null=Git @('add','--','registry.json')
$expectedStaging=Git @('ls-files','--stage')
$expectedCachedDiff=Git @('diff','--cached','--binary')
Invoke-History (Join-Path $blocked 'git-plan.json') -Failure
Assert-True ((Git @('rev-parse','HEAD')) -eq $saved.commit) 'Blocked operation changed HEAD'
Assert-True ((Git @('ls-files','--stage')) -eq $expectedStaging) 'Blocked operation changed staged objects or modes'
Assert-True ((Git @('diff','--cached','--binary')) -eq $expectedCachedDiff) 'Blocked operation changed staged intent'
Write-Output "Experiment history fixture: $checks checks passed"
Write-Output 'Recovery windows passed: before lock, prepared lock before CAS, CAS before journal, current dependency change, foreign lock, same-commit wrong branch.'
Write-Output "Fixture retained: $fixture"
