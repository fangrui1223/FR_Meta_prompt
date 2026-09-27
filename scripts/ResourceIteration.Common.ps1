# Shared bridge to the desktop's resource compiler. This file does not compile resource text.
function Invoke-MetaPromptResourceCompiler {
    param(
        [Parameter(Mandatory = $true)][string]$RepositoryRoot,
        [Parameter(Mandatory = $true)][ValidateSet('preflight', 'create', 'finalize', 'verify')][string]$Operation,
        [Parameter(Mandatory = $true)][string]$PromptId,
        [string]$ParentVersion,
        [string]$TargetVersion,
        [string]$Version,
        [string]$ExpectedFingerprint,
        [string]$YuancipuExecutable
    )
    $compilerPath = if ([string]::IsNullOrWhiteSpace($YuancipuExecutable)) {
        Join-Path $RepositoryRoot 'apps/yuancipu-desktop/src-tauri/target/release/yuancipu-desktop.exe'
    } else {
        [IO.Path]::GetFullPath($YuancipuExecutable)
    }
    if (-not (Test-Path -LiteralPath $compilerPath -PathType Leaf)) {
        throw "The current resource compiler is required. Build the desktop application or pass -YuancipuExecutable with its executable path. No legacy resource copy was performed: $compilerPath"
    }
    if ([IO.Path]::GetExtension($compilerPath) -ine '.exe') {
        throw 'YuancipuExecutable must be the desktop .exe resource compiler.'
    }
    $request = [ordered]@{
        protocol_version = 1
        operation = $Operation
        repository_path = [IO.Path]::GetFullPath($RepositoryRoot)
        prompt_id = $PromptId
    }
    if ($ParentVersion) { $request.parent_version = $ParentVersion }
    if ($TargetVersion) { $request.target_version = $TargetVersion }
    if ($Version) { $request.version = $Version }
    if ($ExpectedFingerprint) { $request.expected_fingerprint = $ExpectedFingerprint }
    if ($WhatIfPreference -and $Operation -in @('create', 'finalize')) {
        throw 'WhatIf cannot invoke a mutating resource compiler operation.'
    }
    # Request/response paths are unique and external to version directories.
    $temporaryRoot = Join-Path ([IO.Path]::GetTempPath()) ('fr-resource-iteration-' + [Guid]::NewGuid().ToString('N'))
    [IO.Directory]::CreateDirectory($temporaryRoot) | Out-Null
    $requestPath = Join-Path $temporaryRoot 'request.json'
    $responsePath = Join-Path $temporaryRoot 'response.json'
    try {
        [IO.File]::WriteAllText($requestPath, ($request | ConvertTo-Json -Depth 12), [Text.UTF8Encoding]::new($false))
        # Windows paths cannot contain quotation marks. Quote paths so spaces and CJK text stay intact.
        $arguments = @('--resource-iteration', ('"{0}"' -f $requestPath), ('"{0}"' -f $responsePath))
        $startParameters = @{
            FilePath = $compilerPath
            ArgumentList = $arguments
            WorkingDirectory = $RepositoryRoot
            WindowStyle = 'Hidden'
            PassThru = $true
        }
        # PowerShell 7 adds ShouldProcess to Start-Process; Windows PowerShell 5.1 does not.
        if ((Get-Command Start-Process).Parameters.ContainsKey('WhatIf')) {
            $startParameters['WhatIf'] = $false
        }
        $process = Start-Process @startParameters
        if (-not $process.WaitForExit(120000)) {
            # Only this newly launched child is owned by this invocation.
            try { $process.Kill(); $process.WaitForExit(5000) | Out-Null } catch { }
            throw 'The resource compiler did not finish within 120 seconds. Only this invocation was stopped; use an updated desktop executable and inspect the next preflight before retrying. No legacy fallback is allowed.'
        }
        $process.Refresh()
        if (-not (Test-Path -LiteralPath $responsePath -PathType Leaf)) {
            throw "The executable did not return a resource-iteration response (exit $($process.ExitCode)). Use the updated desktop executable; no legacy fallback is allowed."
        }
        $response = [IO.File]::ReadAllText($responsePath) | ConvertFrom-Json
        if ($response.protocol_version -ne 1 -or $response.ok -ne $true -or $process.ExitCode -ne 0) {
            $detail = if ($response.error) { [string]$response.error } else { 'Invalid or failed compiler response.' }
            throw "Resource iteration $Operation failed: $detail"
        }
        if ($null -eq $response.result) { throw 'The resource compiler returned no result.' }
        return $response.result
    }
    finally {
        # Delete only the two files this invocation created; no recursive cleanup.
        foreach ($taskFile in @($requestPath, $responsePath)) {
            if ([IO.File]::Exists($taskFile)) { [IO.File]::Delete($taskFile) }
        }
        if ([IO.Directory]::Exists($temporaryRoot)) { [IO.Directory]::Delete($temporaryRoot, $false) }
    }
}

function Assert-MetaPromptResourcePreflight {
    param([Parameter(Mandatory = $true)]$Result)
    if ($Result.requires_resources -ne $true -or $Result.supported -ne $true -or $Result.valid -ne $true -or [string]::IsNullOrWhiteSpace([string]$Result.fingerprint)) {
        throw ('Current resource preflight failed: ' + (@($Result.errors) -join '; '))
    }
}
