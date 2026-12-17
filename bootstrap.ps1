# Download and verify an explicitly selected or latest stable GitHub release.
param([switch]$Prerelease,[string]$Version,[switch]$Silent,[switch]$DownloadOnly,[string]$OutputDirectory)
$ErrorActionPreference = 'Stop'
if (-not [Environment]::Is64BitOperatingSystem -or $env:PROCESSOR_ARCHITECTURE -ne 'AMD64') { throw 'Windows x64 required' }
[Net.ServicePointManager]::SecurityProtocol = [Net.SecurityProtocolType]::Tls12
$api = 'https://api.github.com/repos/m4rshal/m4rs-get/releases'
$headers = @{ 'User-Agent' = 'm4rs-get-bootstrap' }
$pattern = '^v(\d+\.\d+\.\d+)(?:-(alpha|beta|rc)\.(\d+))?$'
if ($Version) {
    if (("v" + $Version) -notmatch $pattern) { throw 'Invalid version' }
    $release = Invoke-RestMethod -Uri "$api/tags/v$Version" -Headers $headers
} elseif ($Prerelease) {
    $candidates = foreach ($item in (Invoke-RestMethod -Uri ($api + '?per_page=100') -Headers $headers)) {
        if ($item.draft -or $item.tag_name -notmatch $pattern) { continue }
        $core = [version]$Matches[1]
        $rank = switch ($Matches[2]) { 'alpha' {0} 'beta' {1} 'rc' {2} default {3} }
        $number = if ($Matches.ContainsKey(3)) { [long]$Matches[3] } else { 0 }
        [pscustomobject]@{ Release=$item; Core=$core; Rank=$rank; Number=$number }
    }
    $candidate = $candidates | Sort-Object -Property Core,Rank,Number -Descending | Select-Object -First 1
    if (-not $candidate) { throw 'No matching release' }
    $release = $candidate.Release
} else {
    $release = Invoke-RestMethod -Uri "$api/latest" -Headers $headers
}
if (-not $release -or $release.draft -or $release.tag_name -notmatch $pattern) { throw 'Invalid release' }
$selectedVersion = $release.tag_name.Substring(1)
if ($Version -and $selectedVersion -cne $Version) { throw 'Release version mismatch' }
$name = "m4rs-get-Setup-$selectedVersion-windows-x64.exe"
$asset = @($release.assets | Where-Object { $_.name -ceq $name })
$url = "https://github.com/m4rshal/m4rs-get/releases/download/v$selectedVersion/$name"
if ($asset.Count -ne 1 -or $asset[0].browser_download_url -cne $url -or $asset[0].digest -notmatch '^sha256:([0-9a-fA-F]{64})$') { throw 'Missing or invalid Setup digest' }
$expected = $Matches[1]
$dir = Join-Path ([IO.Path]::GetTempPath()) ("m4rs-get-" + [Guid]::NewGuid().ToString('N'))
New-Item -ItemType Directory $dir | Out-Null
try {
    $path = Join-Path $dir $name
    Invoke-WebRequest -UseBasicParsing -Uri $url -OutFile $path
    if ((Get-FileHash -Algorithm SHA256 $path).Hash -ine $expected) { throw 'SHA-256 mismatch' }
    if ($DownloadOnly) {
        if (-not $OutputDirectory) { $OutputDirectory = (Get-Location).Path }
        if (-not (Test-Path -LiteralPath $OutputDirectory -PathType Container)) { throw 'Output directory missing' }
        $destination = Join-Path $OutputDirectory $name
        [IO.File]::Copy($path, $destination, $false)
        if ((Get-FileHash -Algorithm SHA256 $destination).Hash -ine $expected) { throw 'Copied Setup hash mismatch' }
        Write-Host "Verified Setup: $destination"
        return
    }
    $setupArgs = @('install')
    if ($Silent) { $setupArgs += '--silent' }
    & $path @setupArgs
    if ($LASTEXITCODE -ne 0) { throw "Setup failed: $LASTEXITCODE" }
} finally {
    Remove-Item -LiteralPath $dir -Recurse -Force
}
