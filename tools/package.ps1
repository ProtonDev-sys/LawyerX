<#
Builds a portable LawyerX package: dist\LawyerX-<version>-windows-x64.zip containing
lawyerx.exe, lx.exe, README.md and LICENSE.

Unzip anywhere and run lawyerx.exe, or run `lawyerx.exe --install` to install it for the current
user (Start menu, Windows' installed apps). To keep settings and history next to the program
(a USB stick, for example), create an empty folder named `data` beside lawyerx.exe.
#>
$ErrorActionPreference = 'Stop'
$root = Split-Path $PSScriptRoot -Parent
Push-Location $root
try {
    cargo build --release -p lawyerx 2>&1 | Select-String -Pattern 'Finished|error'
    $version = (Get-Item target\release\lawyerx.exe).VersionInfo.ProductVersion
    $stage = Join-Path ([IO.Path]::GetTempPath()) "lawyerx-package-$PID"
    New-Item -ItemType Directory -Force "$stage\LawyerX" | Out-Null
    Copy-Item target\release\lawyerx.exe, target\release\lx.exe, README.md, LICENSE "$stage\LawyerX"
    New-Item -ItemType Directory -Force dist | Out-Null
    $zip = Join-Path $root "dist\LawyerX-$version-windows-x64.zip"
    if (Test-Path $zip) { Remove-Item $zip }
    Compress-Archive -Path "$stage\LawyerX" -DestinationPath $zip
    Remove-Item -Recurse -Force $stage
    $hash = (Get-FileHash $zip -Algorithm SHA256).Hash.ToLower()
    "{0}  ({1:N1} MB)" -f $zip, ((Get-Item $zip).Length / 1MB)
    "SHA-256 $hash"
} finally { Pop-Location }
