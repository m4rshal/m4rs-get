$ErrorActionPreference = 'Stop'
Set-Location $PSScriptRoot
cargo build --release --locked
if ($LASTEXITCODE -ne 0) { throw 'CLI build failed' }
$version = (Get-Content Cargo.toml | Select-String '^version = "([^"]+)"' | Select-Object -First 1).Matches[0].Groups[1].Value
$env:M4RS_GET_VERSION = $version
$env:M4RS_GET_PAYLOAD = (Resolve-Path './target/release/m4rs-get.exe').Path
New-Item -ItemType Directory -Force dist | Out-Null
$setup = Join-Path $PSScriptRoot "dist/m4rs-get-Setup-$version-windows-x64.exe"
try {
    $setupTests = Join-Path $PSScriptRoot "target/setup-tests.exe"
    rustc --edition=2024 --test installer/main.rs -o $setupTests
    if ($LASTEXITCODE -ne 0) { throw "Setup test build failed" }
    & $setupTests
    if ($LASTEXITCODE -ne 0) { throw "Setup tests failed" }
    rustc --edition=2024 -C opt-level=2 installer/main.rs -o $setup
    if ($LASTEXITCODE -ne 0) { throw 'Setup build failed' }
    & $setup --version
    if ($LASTEXITCODE -ne 0) { throw 'Setup smoke test failed' }
    $hash = (Get-FileHash -Algorithm SHA256 $setup).Hash.ToLowerInvariant()
    [IO.File]::WriteAllText("$setup.sha256", "$hash  $([IO.Path]::GetFileName($setup))" + [Environment]::NewLine, [Text.Encoding]::ASCII)
    Write-Host $setup
    Write-Host "SHA-256: $hash"
} finally {
    Remove-Item Env:M4RS_GET_VERSION -ErrorAction SilentlyContinue
    Remove-Item Env:M4RS_GET_PAYLOAD -ErrorAction SilentlyContinue
}
