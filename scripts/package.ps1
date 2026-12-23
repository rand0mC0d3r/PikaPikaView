[CmdletBinding()]
param(
    [ValidateSet("arm64", "x64", "all")]
    [string]$Arch = "all",
    [switch]$SkipBuild
)

Set-StrictMode -Version Latest
$ErrorActionPreference = "Stop"

$repoRoot = Split-Path -Parent $PSScriptRoot
$cargoToml = Get-Content (Join-Path $repoRoot "Cargo.toml") -Raw
if ($cargoToml -match '(?m)^version\s*=\s*"([^"]+)"') {
    $version = $matches[1]
} else {
    throw "Could not read workspace version from Cargo.toml"
}

if (-not $SkipBuild) {
    & (Join-Path $PSScriptRoot "build.ps1") -Arch $Arch
}

$distRoot = Join-Path $repoRoot "dist"
New-Item -ItemType Directory -Path $distRoot -Force | Out-Null

$arches = switch ($Arch) {
    "arm64" { @("arm64") }
    "x64"   { @("x64") }
    "all"   { @("arm64", "x64") }
}

$sumsPath = Join-Path $distRoot "SHA256SUMS.txt"
$sums = @()

foreach ($a in $arches) {
    $target = if ($a -eq "arm64") { "aarch64-pc-windows-msvc" } else { "x86_64-pc-windows-msvc" }
    $dllSrc = Join-Path $repoRoot "target\$target\release\rightclick_shell.dll"
    if (-not (Test-Path $dllSrc)) {
        throw "Release DLL not found: $dllSrc"
    }

    $pkgName = "PikaPikaView-$version-win-$a"
    $stageDir = Join-Path $distRoot $pkgName
    $zipPath = Join-Path $distRoot "$pkgName.zip"

    if (Test-Path $stageDir) { Remove-Item $stageDir -Recurse -Force }
    if (Test-Path $zipPath) { Remove-Item $zipPath -Force }
    New-Item -ItemType Directory -Path $stageDir -Force | Out-Null

    Copy-Item $dllSrc -Destination (Join-Path $stageDir "rightclick_shell.dll")
    Copy-Item (Join-Path $PSScriptRoot "install.ps1") -Destination (Join-Path $stageDir "install.ps1")
    Copy-Item (Join-Path $PSScriptRoot "uninstall.ps1") -Destination (Join-Path $stageDir "uninstall.ps1")
    Copy-Item (Join-Path $PSScriptRoot "restart-explorer.ps1") -Destination (Join-Path $stageDir "restart-explorer.ps1")
    Copy-Item (Join-Path $repoRoot "LICENSE") -Destination (Join-Path $stageDir "LICENSE")

    $readmeText = @"
PikaPikaView $version ($a)
==========================

Native Windows 11 classic context-menu image preview extension for JPEG and PNG files.
No admin rights, no background process, no external runtime dependencies.

Install (per-user)
------------------
1. Extract this ZIP to a permanent folder (e.g. C:\Tools\PikaPikaView).
2. Open PowerShell in that folder and run:
   powershell -NoProfile -ExecutionPolicy Bypass -File .\install.ps1
3. Restart Explorer (optional, ensures fresh load):
   powershell -NoProfile -ExecutionPolicy Bypass -File .\restart-explorer.ps1

Usage
-----
Shift+right-click (or right-click -> "Show more options") on any .jpg, .jpeg, or .png file.
A preview popup appears beside the classic dark-mode context menu automatically.
Click "PikaPikaView" to show full image metadata.

Uninstall
---------
powershell -NoProfile -ExecutionPolicy Bypass -File .\uninstall.ps1
"@
    Set-Content -Path (Join-Path $stageDir "README.txt") -Value $readmeText -Encoding UTF8

    Compress-Archive -Path "$stageDir\*" -DestinationPath $zipPath -CompressionLevel Optimal

    $zipInfo = Get-Item $zipPath
    $hash = (Get-FileHash -Path $zipPath -Algorithm SHA256).Hash.ToLower()
    $kb = [math]::Round($zipInfo.Length / 1KB, 1)
    $sums += "$hash  $pkgName.zip"
    Write-Host "Packaged: $zipPath ($kb KiB)" -ForegroundColor Green
    Write-Host "  SHA256: $hash"
}

Set-Content -Path $sumsPath -Value ($sums -join "`r`n") -Encoding ASCII
Write-Host "Checksums written to: $sumsPath" -ForegroundColor Cyan
