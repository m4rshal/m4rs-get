$ErrorActionPreference = 'Stop'
$root = Split-Path -Parent $PSScriptRoot
foreach ($name in @('bootstrap.ps1','build-setup.ps1','scripts/test-powershell.ps1')) {
    $tokens = $null
    $errors = $null
    $null = [System.Management.Automation.Language.Parser]::ParseFile((Join-Path $root $name), [ref]$tokens, [ref]$errors)
    if ($errors.Count -gt 0) { throw "$name : $($errors -join '; ')" }
    Write-Host "Syntax OK: $name"
}
# Exercise argument validation without network or installation.
try {
    & (Join-Path $root 'bootstrap.ps1') -Version 'invalid'
    throw 'Expected invalid version rejection'
} catch {
    if ($_.Exception.Message -ne 'Invalid version') { throw }
}
Write-Host 'Invalid version rejection: OK'
