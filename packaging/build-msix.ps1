<#
.SYNOPSIS
  Builds a release uplech.exe and packs it into dist\Uplech_<version>_x64.msix.

.DESCRIPTION
  Signs the package when -Thumbprint names a code-signing certificate in
  Cert:\CurrentUser\My. The certificate's Subject must equal -Publisher.
  Without -Thumbprint the package is left unsigned (Windows will not install it).

  -IdentityName builds the Microsoft Store package dist\Uplech_<version>_x64_Store.msix.
  Take it, -Publisher and -PublisherDisplayName from Partner Center > Product
  identity, and leave -Thumbprint out: the Store signs the package itself.

  -OAuthClient names the Google client JSON to compile in (see docs/GOOGLE.md).
  Without it, and without $env:UPLECH_OAUTH_CLIENT, users have to bring their own;
  a Store package is refused then.

.EXAMPLE
  .\packaging\build-msix.ps1 -Publisher "CN=Uplech Dev" -Thumbprint 0123ABCD...

.EXAMPLE
  .\packaging\build-msix.ps1 -IdentityName "12345lechixy.Uplech" -Publisher "CN=01234567-89AB-..." -PublisherDisplayName "lechixy" -OAuthClient C:\keys\uplech-client.json
#>
param(
    [Parameter(Mandatory)] [string] $Publisher,
    [string] $PublisherDisplayName = "lechixy",
    [string] $Thumbprint,
    [string] $IdentityName,
    [string] $OAuthClient,
    # Short path: the project folder is too deep for MSVC's 260-character limit.
    [string] $TargetDir = $(if ($env:CARGO_TARGET_DIR) { $env:CARGO_TARGET_DIR } else { Join-Path $env:TEMP "uplech-target" }),
    [string] $TimestampUrl = "http://timestamp.digicert.com"
)
$ErrorActionPreference = "Stop"
$store = [bool]$IdentityName
if (-not $store) { $IdentityName = "Uplech" }
# The client goes into the .exe through the build environment, never into a file here.
$clientJson = if ($OAuthClient) { Get-Content $OAuthClient -Raw } else { $env:UPLECH_OAUTH_CLIENT }
if ($clientJson) {
    $installed = try { ($clientJson | ConvertFrom-Json).installed } catch { $null }
    if (-not ($installed.client_id -and $installed.client_secret)) {
        throw "The Google client is not the JSON of a 'Desktop app' client; see docs/GOOGLE.md"
    }
} elseif ($store) {
    throw "A Store package needs -OAuthClient; see docs/GOOGLE.md"
} else {
    Write-Warning "No -OAuthClient: users of this package must bring their own Google client"
}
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
$previousClient = $env:UPLECH_OAUTH_CLIENT
try {
    $env:UPLECH_OAUTH_CLIENT = $clientJson
    cargo build --release
} finally {
    $env:UPLECH_OAUTH_CLIENT = $previousClient
}
if ($LASTEXITCODE) { throw "cargo build failed" }

$layout = Join-Path $root "dist\layout"
Remove-Item $layout -Recurse -Force -ErrorAction SilentlyContinue
New-Item -ItemType Directory -Force "$layout\Images" | Out-Null
Copy-Item (Join-Path $TargetDir "release\uplech.exe") $layout
Copy-Item "packaging\Images\*.png" "$layout\Images"

$manifest = (Get-Content "packaging\AppxManifest.xml" -Raw -Encoding utf8).
    Replace('$IDENTITY_NAME$', [Security.SecurityElement]::Escape($IdentityName)).
    Replace('$PUBLISHER$', [Security.SecurityElement]::Escape($Publisher)).
    Replace('$PUBLISHER_DISPLAY$', [Security.SecurityElement]::Escape($PublisherDisplayName)).
    Replace('$VERSION$', $version)
[IO.File]::WriteAllText("$layout\AppxManifest.xml", $manifest, (New-Object Text.UTF8Encoding $false))

# resources.pri lets Windows pick the qualified icons (scale-*, targetsize-*,
# altform-unplated) and the description's language. Without the unplated ones
# the taskbar draws the icon on an accent-colored square.
Copy-Item "packaging\Strings" $layout -Recurse
$makepri = Join-Path $sdk.DirectoryName "makepri.exe"
$priConfig = Join-Path $root "dist\priconfig.xml"
& $makepri createconfig /cf $priConfig /dq en-US /pv 10.0.0 /o | Out-Null
if ($LASTEXITCODE) { throw "makepri createconfig failed" }
# Keep every language and scale in the one resources.pri: by default makepri
# splits them into resource packs, which only a bundle would load.
$config = [xml](Get-Content $priConfig -Raw)
$packaging = $config.resources.SelectSingleNode("packaging")
if ($packaging) { [void]$config.resources.RemoveChild($packaging) }
$config.Save($priConfig)
& $makepri new /pr $layout /cf $priConfig /mn "$layout\AppxManifest.xml" /of "$layout\resources.pri" /o | Out-Null
if ($LASTEXITCODE) { throw "makepri new failed" }
Remove-Item "$layout\Strings" -Recurse -Force # now inside resources.pri

$msix = Join-Path $root "dist\Uplech_${version}_x64$(if ($store) { "_Store" }).msix"
& $makeappx pack /o /d $layout /p $msix
if ($LASTEXITCODE) { throw "makeappx failed" }

if ($Thumbprint) {
    & $signtool sign /fd SHA256 /sha1 $Thumbprint /s My /tr $TimestampUrl /td SHA256 $msix
    if ($LASTEXITCODE) { throw "signtool failed" }
    Write-Host "Signed: $msix"
    # Fails until the certificate is trusted on this machine (self-signed certificates).
    & $signtool verify /pa /q $msix
    if ($LASTEXITCODE) { Write-Warning "Signature is valid but its certificate is not trusted here yet; see docs/DEVELOPMENT.md" }
    $global:LASTEXITCODE = 0
} else {
    Write-Host "Unsigned$(if ($store) { ', for the Microsoft Store' } else { ' (no -Thumbprint)' }): $msix"
}
