[CmdletBinding()]
param(
    [Parameter(Mandatory)]
    [string]$CasePath,

    [ValidateSet('Text', 'Json')]
    [string]$OutputFormat = 'Text'
)

$ErrorActionPreference = 'Stop'
$resolvedCasePath = (Resolve-Path -LiteralPath $CasePath).Path
$case = Get-Content -LiteralPath $resolvedCasePath -Raw -Encoding UTF8 | ConvertFrom-Json

if ($null -eq $case.reference_roles) {
    throw "Case has no reference_roles: $resolvedCasePath"
}

$signatureVersion = if ($case.PSObject.Properties.Name -contains 'reference_signature_version') {
    [int]$case.reference_signature_version
}
else {
    1
}

$lines = [System.Collections.Generic.List[string]]::new()
switch ($signatureVersion) {
    1 {
        foreach ($roleProperty in @($case.reference_roles.PSObject.Properties | Sort-Object Name)) {
            $roleId = [string]$roleProperty.Name
            foreach ($entry in @($roleProperty.Value | Sort-Object file_name)) {
                $sha256 = ([string]$entry.sha256).ToLowerInvariant()
                if ($sha256 -notmatch '^[0-9a-f]{64}$') {
                    throw "Invalid sha256 for role '$roleId': $sha256"
                }
                $lines.Add("$roleId|$sha256")
            }
        }
    }
    2 {
        foreach ($roleProperty in @($case.reference_roles.PSObject.Properties | Sort-Object Name)) {
            $roleId = [string]$roleProperty.Name
            if ($roleId -notmatch '^[a-z][a-z0-9-]{1,63}$') {
                throw "Invalid v2 role ID: $roleId"
            }
            $seenSequences = [System.Collections.Generic.HashSet[int]]::new()
            foreach ($entry in @($roleProperty.Value | Sort-Object { [int]$_.sequence })) {
                $sequence = [int]$entry.sequence
                if ($sequence -lt 1 -or $sequence -gt 9999 -or -not $seenSequences.Add($sequence)) {
                    throw "Invalid or duplicate sequence for role '$roleId': $sequence"
                }
                $sha256 = ([string]$entry.sha256).ToLowerInvariant()
                if ($sha256 -notmatch '^[0-9a-f]{64}$') {
                    throw "Invalid sha256 for role '$roleId' sequence $sequence`: $sha256"
                }
                $lines.Add(('v2|{0}|{1:0000}|{2}' -f $roleId, $sequence, $sha256))
            }
        }
    }
    default {
        throw "Unsupported reference_signature_version: $signatureVersion"
    }
}

if ($lines.Count -eq 0) {
    throw "Case has no reference images: $resolvedCasePath"
}

$canonical = [string]::Join("`n", $lines)
$utf8 = [Text.UTF8Encoding]::new($false)
$sha = [Security.Cryptography.SHA256]::Create()
try {
    $signature = [Convert]::ToHexString($sha.ComputeHash($utf8.GetBytes($canonical))).ToLowerInvariant()
}
finally {
    $sha.Dispose()
}

$matchesStored = if ($case.PSObject.Properties.Name -contains 'reference_signature') {
    $signature -eq ([string]$case.reference_signature).ToLowerInvariant()
}
else {
    $null
}

$result = [ordered]@{
    case_path = $resolvedCasePath
    signature_version = $signatureVersion
    signature = $signature
    matches_stored_signature = $matchesStored
    canonical_lines = @($lines)
}

if ($OutputFormat -eq 'Json') {
    $result | ConvertTo-Json -Depth 10
}
else {
    Write-Output $signature
}
