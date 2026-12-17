# Download and verify an explicitly selected or latest stable GitHub release.
param([switch]$Prerelease,[string]$Version,[switch]$Silent,[switch]$DownloadOnly,[string]$OutputDirectory)
$ErrorActionPreference = 'Stop'
if (-not [Environment]::Is64BitOperatingSystem -or $env:PROCESSOR_ARCHITECTURE -ne 'AMD64') { throw 'Windows x64 required' }
[Net.ServicePointManager]::SecurityProtocol = [Net.SecurityProtocolType]::Tls12
$api = 'https://api.github.com/repos/m4rshal/m4rs-get/releases'
$headers = @{ 'User-Agent' = 'm4rs-get-bootstrap' }
if ($Version) {
    if ($Version -notmatch '^\d+\.\d+\.\d+(-(alpha|beta|rc)\.\d+)?$') { throw 'Invalid version' }
    $release = Invoke-RestMethod -Uri "$api/tags/v$Version" -Headers $headers
} elseif ($Prerelease) {
    $candidates = @(Invoke-RestMethod -Uri "${api}?per_page=100" -Headers $headers | Where-Object { -not $_.draft -and $_.tag_name -match '^v\d+\.\d+\.\d+(-(alpha|beta|rc)\.\d+)?
} else {
    $release = Invoke-RestMethod -Uri "$api/latest" -Headers $headers
}
if (-not $release -or $release.draft -or $release.tag_name -notmatch '^v(\d+\.\d+\.\d+(-(alpha|beta|rc)\.\d+)?)$') { throw 'Invalid release' }
$version = $Matches[1]
$name = "m4rs-get-Setup-$version-windows-x64.exe"
$asset = @($release.assets | Where-Object { $_.name -ceq $name })
$url = "https://github.com/m4rshal/m4rs-get/releases/download/v$version/$name"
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
        $destination = Join-Path $OutputDirectory $name
        if (Test-Path -LiteralPath $destination) { throw 'Output already exists' }
        Copy-Item -LiteralPath $path -Destination $destination -ErrorAction Stop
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
 })
    $release = $candidates | Sort-Object -Descending -Property @{Expression={ [version](($_.tag_name.Substring(1) -split '-')[0]) }}, @{Expression={ if($_.tag_name -match '-alpha\.'){0}elseif($_.tag_name -match '-beta\.'){1}elseif($_.tag_name -match '-rc\.'){2}else{3} }}, @{Expression={ if($_.tag_name -match '-(?:alpha|beta|rc)\.(\d+)
} else {
    $release = Invoke-RestMethod -Uri "$api/latest" -Headers $headers
}
if (-not $release -or $release.draft -or $release.tag_name -notmatch '^v(\d+\.\d+\.\d+(-(alpha|beta|rc)\.\d+)?)$') { throw 'Invalid release' }
$version = $Matches[1]
$name = "m4rs-get-Setup-$version-windows-x64.exe"
$asset = @($release.assets | Where-Object { $_.name -ceq $name })
$url = "https://github.com/m4rshal/m4rs-get/releases/download/v$version/$name"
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
        $destination = Join-Path $OutputDirectory $name
        if (Test-Path -LiteralPath $destination) { throw 'Output already exists' }
        Copy-Item -LiteralPath $path -Destination $destination -ErrorAction Stop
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
){[long]$Matches[1]}else{0} }} | Select-Object -First 1
} else {
    $release = Invoke-RestMethod -Uri "$api/latest" -Headers $headers
}
if (-not $release -or $release.draft -or $release.tag_name -notmatch '^v(\d+\.\d+\.\d+(-(alpha|beta|rc)\.\d+)?)$') { throw 'Invalid release' }
$version = $Matches[1]
$name = "m4rs-get-Setup-$version-windows-x64.exe"
$asset = @($release.assets | Where-Object { $_.name -ceq $name })
$url = "https://github.com/m4rshal/m4rs-get/releases/download/v$version/$name"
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
        $destination = Join-Path $OutputDirectory $name
        if (Test-Path -LiteralPath $destination) { throw 'Output already exists' }
        Copy-Item -LiteralPath $path -Destination $destination -ErrorAction Stop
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
