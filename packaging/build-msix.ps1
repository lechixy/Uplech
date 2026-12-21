<#
.SYNOPSIS
  Builds a release yt-uploader.exe and packs it into dist\YtUploader_<version>_x64.msix.

.DESCRIPTION
  Signs the package when -Thumbprint names a code-signing certificate in
  Cert:\CurrentUser\My. The certificate's Subject must equal -Publisher.
  Without -Thumbprint the package is left unsigned (Windows will not install it).

.EXAMPLE
  .\packaging\build-msix.ps1 -Publisher "CN=YtUploader Dev" -Thumbprint 0123ABCD...
#>
param(
    [Parameter(Mandatory)] [string] $Publisher,
    [string] $PublisherDisplayName = "YtUploader",
    [string] $Thumbprint,
    # Short path: the project folder is too deep for MSVC's 260-character limit.
    [string] $TargetDir = $(if ($env:CARGO_TARGET_DIR) { $env:CARGO_TARGET_DIR } else { Join-Path $env:TEMP "ytu-target" }),
    [string] $TimestampUrl = "http://timestamp.digicert.com"
)
$ErrorActionPreference = "Stop"
$root = Split-Path $PSScriptRoot -Parent
Set-Location $root

$sdk = Get-ChildItem "${env:ProgramFiles(x86)}\Windows Kits\10\bin\*\x64\makeappx.exe" |
    Sort-Object FullName -Descending | Select-Object -First 1
if (-not $sdk) { throw "Windows SDK (makeappx.exe) bulunamadı" }
$makeappx = $sdk.FullName
$signtool = Join-Path $sdk.DirectoryName "signtool.exe"

# MSIX versions have four parts; Cargo's 0.1.0 becomes 0.1.0.0.
$cargoVersion = (Select-String -Path Cargo.toml -Pattern '^version\s*=\s*"([^"]+)"').Matches[0].Groups[1].Value
$version = "$cargoVersion.0"

# Static CRT: the package then needs no VC++ runtime framework.
$env:CARGO_TARGET_DIR = $TargetDir
$env:RUSTFLAGS = "-C target-feature=+crt-static"
cargo build --release
if ($LASTEXITCODE) { throw "cargo build failed" }

$layout = Join-Path $root "dist\layout"
Remove-Item $layout -Recurse -Force -ErrorAction SilentlyContinue
New-Item -ItemType Directory -Force "$layout\Images" | Out-Null
Copy-Item (Join-Path $TargetDir "release\yt-uploader.exe") $layout
Copy-Item "packaging\Images\*.png" "$layout\Images"

$manifest = (Get-Content "packaging\AppxManifest.xml" -Raw -Encoding utf8).
    Replace('$PUBLISHER$', [Security.SecurityElement]::Escape($Publisher)).
    Replace('$PUBLISHER_DISPLAY$', [Security.SecurityElement]::Escape($PublisherDisplayName)).
    Replace('$VERSION$', $version)
[IO.File]::WriteAllText("$layout\AppxManifest.xml", $manifest, (New-Object Text.UTF8Encoding $false))

# resources.pri lets Windows pick the qualified icons (scale-*, targetsize-*,
# altform-unplated). Without the unplated ones the taskbar draws the icon on
# an accent-colored square.
$makepri = Join-Path $sdk.DirectoryName "makepri.exe"
$priConfig = Join-Path $root "dist\priconfig.xml"
& $makepri createconfig /cf $priConfig /dq en-US /pv 10.0.0 /o | Out-Null
if ($LASTEXITCODE) { throw "makepri createconfig failed" }
& $makepri new /pr $layout /cf $priConfig /mn "$layout\AppxManifest.xml" /of "$layout\resources.pri" /o | Out-Null
if ($LASTEXITCODE) { throw "makepri new failed" }

$msix = Join-Path $root "dist\YtUploader_${version}_x64.msix"
& $makeappx pack /o /d $layout /p $msix
if ($LASTEXITCODE) { throw "makeappx failed" }

if ($Thumbprint) {
    & $signtool sign /fd SHA256 /sha1 $Thumbprint /s My /tr $TimestampUrl /td SHA256 $msix
    if ($LASTEXITCODE) { throw "signtool failed" }
    Write-Host "Signed: $msix"
    # Fails until the certificate is trusted on this machine (self-signed certificates).
    & $signtool verify /pa /q $msix
    if ($LASTEXITCODE) { Write-Warning "Signature is valid but its certificate is not trusted here yet; see README > MSIX paketi" }
    $global:LASTEXITCODE = 0
} else {
    Write-Host "Unsigned (no -Thumbprint): $msix"
}
