param(
    [string]$RepositoryRoot = (Split-Path -Parent $PSScriptRoot)
)

$ErrorActionPreference = 'Stop'
$repositoryRootFull = (Resolve-Path -LiteralPath $RepositoryRoot).Path
$checks = 0
$failures = [Collections.Generic.List[string]]::new()

function Assert-Safety {
    param([bool]$Condition, [string]$Message)
    $script:checks++
    if (-not $Condition) { $script:failures.Add($Message) }
}

function Get-RelativePath {
    param([string]$Path)
    $root = $repositoryRootFull.TrimEnd('\') + '\'
    $full = [IO.Path]::GetFullPath($Path)
    if (-not $full.StartsWith($root, [StringComparison]::OrdinalIgnoreCase)) { return $full }
    return $full.Substring($root.Length).Replace('\', '/')
}

function Test-InsideFunction {
    param([Management.Automation.Language.Ast]$Node)
    $parent = $Node.Parent
    while ($null -ne $parent) {
        if ($parent -is [Management.Automation.Language.FunctionDefinitionAst]) { return $true }
        $parent = $parent.Parent
    }
    return $false
}

function Test-PersistentWriteAst {
    param([Management.Automation.Language.Ast]$Node)
    if ($Node -is [Management.Automation.Language.CommandAst]) {
        return $Node.GetCommandName() -in @(
            'New-Item', 'Copy-Item', 'Move-Item', 'Remove-Item', 'Set-Content',
            'Add-Content', 'Out-File', 'Write-JsonFile', 'Write-Utf8Json',
            'Write-Utf8Text', 'Set-RunCaseLink', 'Set-IndexEntry'
        )
    }
    if ($Node -is [Management.Automation.Language.InvokeMemberExpressionAst]) {
        return $Node.Extent.Text -match '::(WriteAllText|WriteAllBytes|Move|Replace|Copy|Delete)\s*\('
    }
    return $false
}

function Test-PreviewGuards {
    $files = @(
        Get-ChildItem -LiteralPath (Join-Path $repositoryRootFull 'scripts') -Recurse -Filter '*.ps1' |
            Where-Object {
                $_.Name -ne 'Test-YuancipuWriteSafety.ps1' -and
                (Select-String -LiteralPath $_.FullName -Pattern 'SupportsShouldProcess' -Quiet)
            }
    )
    $quickIntake = Join-Path $repositoryRootFull '.codex\skills\fr-meta-prompt-manager\scripts\Invoke-QuickIntake.ps1'
    if (Test-Path -LiteralPath $quickIntake -PathType Leaf) { $files += Get-Item -LiteralPath $quickIntake }

    Assert-Safety -Condition ($files.Count -ge 18) -Message "Expected at least 18 SupportsShouldProcess scripts, found $($files.Count)."
    foreach ($file in $files) {
        $tokens = $null
        $parseErrors = $null
        $ast = [Management.Automation.Language.Parser]::ParseFile($file.FullName, [ref]$tokens, [ref]$parseErrors)
        $relative = Get-RelativePath -Path $file.FullName
        Assert-Safety -Condition ($parseErrors.Count -eq 0) -Message "$relative has PowerShell parser errors."
        if ($parseErrors.Count -gt 0) { continue }

        $allGuards = @(
            $ast.FindAll({
                param($node)
                return (
                    ($node -is [Management.Automation.Language.MemberExpressionAst] -and
                        $node.Member.Extent.Text -eq 'ShouldProcess') -or
                    ($node -is [Management.Automation.Language.VariableExpressionAst] -and
                        $node.VariablePath.UserPath -eq 'WhatIfPreference')
                )
            }, $true)
        )
        Assert-Safety -Condition ($allGuards.Count -gt 0) -Message "$relative declares SupportsShouldProcess but has no preview guard."
        $topLevelGuards = @($allGuards | Where-Object { -not (Test-InsideFunction -Node $_) })
        $topLevelWrites = @(
            $ast.FindAll({
                param($node)
                return (Test-PersistentWriteAst -Node $node) -and -not (Test-InsideFunction -Node $node)
            }, $true)
        )
        if ($topLevelGuards.Count -eq 0) {
            Assert-Safety -Condition ($relative -eq 'scripts/modular-prompt/Register-TopsActionResources.ps1') -Message "$relative has only function-scoped preview guards and is not an approved immutable resource writer."
            continue
        }
        $gateLine = ($topLevelGuards | Sort-Object { $_.Extent.StartLineNumber } | Select-Object -First 1).Extent.StartLineNumber
        $writesBeforeGate = @($topLevelWrites | Where-Object { $_.Extent.StartLineNumber -lt $gateLine })
        Assert-Safety -Condition ($writesBeforeGate.Count -eq 0) -Message "$relative may write before its preview guard at line $gateLine."
    }
}

function Assert-TransactionMarkers {
    $contracts = @(
        @{ Path = '.codex/skills/fr-meta-prompt-manager/scripts/Invoke-QuickIntake.ps1'; Markers = @('registrySnapshot', 'stateSnapshot', 'Remove-NewChildDirectories', 'catch {') },
        @{ Path = 'scripts/New-MetaPromptVersion.ps1'; Markers = @('stagingPath', 'expectedRegistrySha256', '[IO.File]::Replace', 'directoryMoved', 'catch {') },
        @{ Path = 'scripts/New-YuancipuFamilyWorkspace.ps1'; Markers = @('tempPath', '[IO.Directory]::Move', 'finally {') },
        @{ Path = 'scripts/Import-YuancipuSkillWorkspace.ps1'; Markers = @('tempPath', '[IO.Directory]::Move', 'finally {') },
        @{ Path = 'scripts/Set-YuancipuRunInitialAssessment.ps1'; Markers = @('backupPath', '[IO.File]::Replace', 'catch {') },
        @{ Path = 'scripts/Save-YuancipuComparison.ps1'; Markers = @('registryBackup', 'directoryMoved', 'registryReplaced', 'catch {') },
        @{ Path = 'scripts/Set-YuancipuManagement.ps1'; Markers = @('backupPath', 'Invoke-ContractValidation', 'catch {') },
        @{ Path = 'scripts/Set-YuancipuLanguageWorkflow.ps1'; Markers = @('manifestBackup', 'managementBackup', 'catch {') },
        @{ Path = 'scripts/Set-YuancipuPromptDraftContent.ps1'; Markers = @('contentBackup', 'manifestBackup', 'catch {') },
        @{ Path = 'scripts/Set-YuancipuRecommendedVersion.ps1'; Markers = @('registryBackup', 'managementBackup', 'ExpectedGitHead', 'catch {') },
        @{ Path = 'scripts/Publish-YuancipuVersion.ps1'; Markers = @('registryBackup', 'manifestBackup', 'ExpectedGitHead', 'catch {') },
        @{ Path = 'scripts/New-YuancipuLocalHistory.ps1'; Markers = @('GIT_INDEX_FILE', 'update-ref', 'Set-IndexEntry', 'catch {') }
    )
    foreach ($contract in $contracts) {
        $path = Join-Path $repositoryRootFull ($contract.Path -replace '/', '\')
        Assert-Safety -Condition (Test-Path -LiteralPath $path -PathType Leaf) -Message "Write transaction script is missing: $($contract.Path)"
        if (-not (Test-Path -LiteralPath $path -PathType Leaf)) { continue }
        $text = Get-Content -LiteralPath $path -Raw -Encoding UTF8
        foreach ($marker in $contract.Markers) {
            Assert-Safety -Condition $text.Contains($marker) -Message "$($contract.Path) is missing transaction marker '$marker'."
        }
    }
}

function Write-Utf8Text {
    param([string]$Path, [string]$Text)
    $parent = Split-Path -Parent $Path
    if (-not [string]::IsNullOrWhiteSpace($parent)) { New-Item -ItemType Directory -Path $parent -Force | Out-Null }
    [IO.File]::WriteAllText($Path, $Text, [Text.UTF8Encoding]::new($false))
}

function Write-Utf8Json {
    param([string]$Path, [object]$Value, [int]$Depth = 50)
    Write-Utf8Text -Path $Path -Text (($Value | ConvertTo-Json -Depth $Depth) + [Environment]::NewLine)
}

function Invoke-WindowsPowerShell {
    param([string[]]$Arguments)
    $output = @(& powershell.exe -NoProfile -NonInteractive -ExecutionPolicy Bypass @Arguments 2>&1)
    return [pscustomobject]@{ ExitCode = $LASTEXITCODE; Output = ($output | Out-String) }
}

function Test-NewVersionTransaction {
    param([string]$TestRoot)
    $root = Join-Path $TestRoot 'new-version'
    $scriptRoot = Join-Path $root 'scripts'
    $versionRoot = Join-Path $root 'prompts\MP-TEST-SAFETY-001\versions\1.0.0'
    New-Item -ItemType Directory -Path $scriptRoot -Force | Out-Null
    New-Item -ItemType Directory -Path $versionRoot -Force | Out-Null
    Copy-Item -LiteralPath (Join-Path $repositoryRootFull 'scripts\New-MetaPromptVersion.ps1') -Destination (Join-Path $scriptRoot 'New-MetaPromptVersion.ps1')
    Write-Utf8Text -Path (Join-Path $versionRoot 'prompt.zh-CN.md') -Text ('测试母版' + [Environment]::NewLine)
    Write-Utf8Text -Path (Join-Path $versionRoot 'prompt.en-US.md') -Text ('Test synchronized prompt' + [Environment]::NewLine)
    $manifest = [ordered]@{
        prompt_id = 'MP-TEST-SAFETY-001'; version = '1.0.0'; status = 'draft'; created_at = '2026-08-28'
        parent_version = $null; initial_evaluation_evidence_status = 'untested'; change_summary = 'Fixture'
        content_hashes = [ordered]@{}
    }
    Write-Utf8Json -Path (Join-Path $versionRoot 'manifest.json') -Value $manifest
    $registry = [ordered]@{
        schema_version = 1; repository_id = 'FR-META-PROMPT'; updated_at = '2026-08-28'
        prompt_families = @([ordered]@{
            prompt_id = 'MP-TEST-SAFETY-001'; latest_draft = '1.0.0'
            versions = @([ordered]@{
                version = '1.0.0'; status = 'draft'; created_at = '2026-08-28'
                path = 'prompts/MP-TEST-SAFETY-001/versions/1.0.0'
                manifest = 'prompts/MP-TEST-SAFETY-001/versions/1.0.0/manifest.json'
            })
        })
    }
    $registryPath = Join-Path $root 'registry.json'
    Write-Utf8Json -Path $registryPath -Value $registry
    $registryBefore = [IO.File]::ReadAllBytes($registryPath)
    $scriptPath = Join-Path $scriptRoot 'New-MetaPromptVersion.ps1'
    $targetPath = Join-Path $root 'prompts\MP-TEST-SAFETY-001\versions\1.0.1'

    $preview = Invoke-WindowsPowerShell -Arguments @('-File', $scriptPath, '-PromptId', 'MP-TEST-SAFETY-001', '-ParentVersion', '1.0.0', '-NewVersion', '1.0.1', '-WhatIf')
    Assert-Safety -Condition ($preview.ExitCode -eq 0) -Message "New-MetaPromptVersion WhatIf failed: $($preview.Output)"
    Assert-Safety -Condition (-not (Test-Path -LiteralPath $targetPath)) -Message 'New-MetaPromptVersion WhatIf created a target directory.'
    Assert-Safety -Condition ([Convert]::ToBase64String([IO.File]::ReadAllBytes($registryPath)) -eq [Convert]::ToBase64String($registryBefore)) -Message 'New-MetaPromptVersion WhatIf changed registry.json.'

    $lock = [IO.File]::Open($registryPath, [IO.FileMode]::Open, [IO.FileAccess]::Read, [IO.FileShare]::Read)
    try {
        $failed = Invoke-WindowsPowerShell -Arguments @('-File', $scriptPath, '-PromptId', 'MP-TEST-SAFETY-001', '-ParentVersion', '1.0.0', '-NewVersion', '1.0.1')
    }
    finally { $lock.Dispose() }
    Assert-Safety -Condition ($failed.ExitCode -ne 0) -Message 'The injected registry replacement failure unexpectedly succeeded.'
    Assert-Safety -Condition (-not (Test-Path -LiteralPath $targetPath)) -Message 'Failed version creation left a half-created target directory.'
    Assert-Safety -Condition ([Convert]::ToBase64String([IO.File]::ReadAllBytes($registryPath)) -eq [Convert]::ToBase64String($registryBefore)) -Message 'Failed version creation changed registry.json.'
    $leftovers = @(Get-ChildItem -LiteralPath $root -Recurse -Force | Where-Object { $_.Name -match '^\.(?:registry|1\.0\.1).*\.(?:tmp|backup)$' })
    Assert-Safety -Condition ($leftovers.Count -eq 0) -Message 'Failed version creation left temporary or backup artifacts.'
}

function Test-QuickIntakeRollback {
    param([string]$TestRoot)
    $root = Join-Path $TestRoot 'quick-intake'
    $quickDirectory = Join-Path $root '.codex\skills\fr-meta-prompt-manager\scripts'
    New-Item -ItemType Directory -Path $quickDirectory -Force | Out-Null
    foreach ($relative in @('scripts', 'config', 'templates\evaluation', 'evaluations\runs', 'evaluations\cases')) {
        New-Item -ItemType Directory -Path (Join-Path $root $relative) -Force | Out-Null
    }
    Copy-Item -LiteralPath (Join-Path $repositoryRootFull '.codex\skills\fr-meta-prompt-manager\scripts\Invoke-QuickIntake.ps1') -Destination (Join-Path $quickDirectory 'Invoke-QuickIntake.ps1')
    Copy-Item -LiteralPath (Join-Path $repositoryRootFull 'scripts\Import-EvaluationRun.ps1') -Destination (Join-Path $root 'scripts\Import-EvaluationRun.ps1')
    Copy-Item -LiteralPath (Join-Path $repositoryRootFull 'scripts\Import-EvaluationCase.ps1') -Destination (Join-Path $root 'scripts\Import-EvaluationCase.ps1')
    Copy-Item -LiteralPath (Join-Path $repositoryRootFull 'config\fr-meta-prompt-workflow.json') -Destination (Join-Path $root 'config\fr-meta-prompt-workflow.json')
    Get-ChildItem -LiteralPath (Join-Path $repositoryRootFull 'templates\evaluation') | ForEach-Object {
        Copy-Item -LiteralPath $_.FullName -Destination (Join-Path $root 'templates\evaluation') -Recurse
    }
    Copy-Item -LiteralPath (Join-Path $repositoryRootFull 'registry.json') -Destination (Join-Path $root 'registry.json')
    $promptDirectory = Join-Path $root 'prompts\MP-ECOM-TROUSERS-001\versions\10.0.0'
    New-Item -ItemType Directory -Path $promptDirectory -Force | Out-Null
    Copy-Item -LiteralPath (Join-Path $repositoryRootFull 'prompts\MP-ECOM-TROUSERS-001\versions\10.0.0\manifest.json') -Destination (Join-Path $promptDirectory 'manifest.json')
    $failureScript = 'Write-Error ''P8 injected validator failure''' + [Environment]::NewLine + 'exit 23' + [Environment]::NewLine
    Write-Utf8Text -Path (Join-Path $root 'scripts\Test-PromptRepository.ps1') -Text $failureScript

    $package = Join-Path $root 'inbox\p8-quick-intake'
    New-Item -ItemType Directory -Path $package -Force | Out-Null
    Copy-Item -LiteralPath (Join-Path $repositoryRootFull 'evaluations\runs\RUN-20260825-001\generated-images\01.png') -Destination (Join-Path $package '01.png')
    $registryPath = Join-Path $root 'registry.json'
    $registryBefore = [IO.File]::ReadAllBytes($registryPath)
    $statePath = Join-Path $root '.fr-meta-prompt\state.json'
    $runId = 'RUN-20991231-999'
    $runPath = Join-Path $root "evaluations\runs\$runId"
    $quickScript = Join-Path $quickDirectory 'Invoke-QuickIntake.ps1'
    $arguments = @(
        '-File', $quickScript, '-InboxPath', $package, '-RunId', $runId,
        '-PromptReference', 'MP-ECOM-TROUSERS-001@10.0.0#zh-CN',
        '-CaseReference', 'CASE-ECOM-TROUSERS-005@1.0.0',
        '-ReasoningModel', 'p8-test', '-ImagePlatform', 'p8-test', '-ImageModel', 'p8-test'
    )
    $preview = Invoke-WindowsPowerShell -Arguments ($arguments + '-WhatIf')
    Assert-Safety -Condition ($preview.ExitCode -eq 0) -Message "Quick intake WhatIf failed: $($preview.Output)"
    Assert-Safety -Condition (-not (Test-Path -LiteralPath $runPath)) -Message 'Quick intake WhatIf created a Run.'
    Assert-Safety -Condition (-not (Test-Path -LiteralPath $statePath)) -Message 'Quick intake WhatIf created local workflow state.'
    Assert-Safety -Condition ([Convert]::ToBase64String([IO.File]::ReadAllBytes($registryPath)) -eq [Convert]::ToBase64String($registryBefore)) -Message 'Quick intake WhatIf changed registry.json.'

    $failed = Invoke-WindowsPowerShell -Arguments $arguments
    Assert-Safety -Condition ($failed.ExitCode -ne 0) -Message 'Injected quick-intake validator failure unexpectedly succeeded.'
    Assert-Safety -Condition (-not (Test-Path -LiteralPath $runPath)) -Message 'Failed quick intake left a half-created Run.'
    Assert-Safety -Condition (-not (Test-Path -LiteralPath $statePath)) -Message 'Failed quick intake left local workflow state.'
    Assert-Safety -Condition ([Convert]::ToBase64String([IO.File]::ReadAllBytes($registryPath)) -eq [Convert]::ToBase64String($registryBefore)) -Message 'Failed quick intake did not restore registry.json.'
    Assert-Safety -Condition (Test-Path -LiteralPath (Join-Path $package '01.png') -PathType Leaf) -Message 'Quick-intake rollback removed the source image.'
}

$testBase = Join-Path $repositoryRootFull '.fr-meta-prompt\yuancipu\temp\p8-write-safety'
$testRoot = Join-Path $testBase ([Guid]::NewGuid().ToString('N'))
try {
    New-Item -ItemType Directory -Path $testRoot -Force | Out-Null
    Test-PreviewGuards
    Assert-TransactionMarkers
    Test-NewVersionTransaction -TestRoot $testRoot
    Test-QuickIntakeRollback -TestRoot $testRoot
}
finally {
    $testRootFull = [IO.Path]::GetFullPath($testRoot)
    $testBaseFull = [IO.Path]::GetFullPath($testBase).TrimEnd('\') + '\'
    if ($testRootFull.StartsWith($testBaseFull, [StringComparison]::OrdinalIgnoreCase) -and
        (Split-Path -Leaf $testRootFull) -match '^[0-9a-f]{32}$' -and
        (Test-Path -LiteralPath $testRootFull -PathType Container)) {
        Remove-Item -LiteralPath $testRootFull -Recurse -Force
    }
}

if ($failures.Count -gt 0) {
    foreach ($failure in $failures) { Write-Error $failure }
    throw "Yuancipu write safety failed: $($failures.Count) failure(s) across $checks checks."
}
Write-Output "YUANCIPU WRITE SAFETY PASSED: $checks checks, 0 failures."
