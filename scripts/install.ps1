[CmdletBinding()]
param(
    [ValidateSet("arm64", "x64")]
    [string]$Arch = "arm64",
    [string]$DllPath,
    [switch]$DebugBuild
)

Set-StrictMode -Version Latest
$ErrorActionPreference = "Stop"

$Clsid = "{A7AA0327-26DA-4EB4-9AEF-E0F214BEDB55}"
$ClsidName = "PikaPikaView Shell Extension"
$HandlerName = "PikaPikaView"
$LegacyHandlerNames = @("RustyClicks", "RightClick")
$Extensions = @(".jpg", ".jpeg", ".png", ".bmp", ".dib", ".gif", ".tif", ".tiff", ".ico", ".jxr", ".hdp", ".wdp")

$repoRoot = Split-Path -Parent $PSScriptRoot

if (-not $DllPath) {
    $localDll = Join-Path $PSScriptRoot "rightclick_shell.dll"
    if (Test-Path $localDll) {
        $DllPath = $localDll
    } else {
        $target = if ($Arch -eq "arm64") { "aarch64-pc-windows-msvc" } else { "x86_64-pc-windows-msvc" }
        $profileDir = if ($DebugBuild) { "debug" } else { "release" }
        $DllPath = Join-Path $repoRoot "target\$target\$profileDir\rightclick_shell.dll"
    }
}

$DllPath = [System.IO.Path]::GetFullPath($DllPath)
if (-not (Test-Path $DllPath)) {
    throw "DLL not found: $DllPath. Run scripts/build.ps1 -Arch $Arch first."
}

Write-Host "Registering PikaPikaView for current user (no admin required)..." -ForegroundColor Cyan
Write-Host "  CLSID: $Clsid"
Write-Host "  DLL:   $DllPath"

# 1. Register COM CLSID under HKCU (per-user)
$clsidKey = "Registry::HKEY_CURRENT_USER\Software\Classes\CLSID\$Clsid"
$inprocKey = "$clsidKey\InprocServer32"

New-Item -Path $inprocKey -Force | Out-Null
Set-ItemProperty -Path $clsidKey -Name "(Default)" -Value $ClsidName
Set-ItemProperty -Path $inprocKey -Name "(Default)" -Value $DllPath
Set-ItemProperty -Path $inprocKey -Name "ThreadingModel" -Value "Apartment"

# 2. Register classic context menu handler for supported image formats
foreach ($ext in $Extensions) {
    foreach ($legacyName in $LegacyHandlerNames) {
        $legacyKey = "Registry::HKEY_CURRENT_USER\Software\Classes\SystemFileAssociations\$ext\ShellEx\ContextMenuHandlers\$legacyName"
        if (Test-Path $legacyKey) {
            Remove-Item -Path $legacyKey -Recurse -Force
        }
    }
    $handlerKey = "Registry::HKEY_CURRENT_USER\Software\Classes\SystemFileAssociations\$ext\ShellEx\ContextMenuHandlers\$HandlerName"
    New-Item -Path $handlerKey -Force | Out-Null
    Set-ItemProperty -Path $handlerKey -Name "(Default)" -Value $Clsid
    Write-Host "  Registered handler for $ext" -ForegroundColor Green
}

Write-Host ""
Write-Host "Registration complete." -ForegroundColor Green
Write-Host "Note: PikaPikaView appears in the classic context menu ('Show more options' or Shift+F10)."
Write-Host "If Explorer was already running, you may need to run restart-explorer.ps1 (or restart Explorer)."
