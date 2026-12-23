[CmdletBinding()]
param()

Set-StrictMode -Version Latest
$ErrorActionPreference = "Stop"

$Clsid = "{A7AA0327-26DA-4EB4-9AEF-E0F214BEDB55}"
$HandlerNames = @("PikaPikaView", "RustyClicks", "RightClick")
$Extensions = @(".jpg", ".jpeg", ".png", ".bmp", ".dib", ".gif", ".tif", ".tiff", ".ico", ".jxr", ".hdp", ".wdp")

Write-Host "Unregistering PikaPikaView for current user..." -ForegroundColor Cyan

foreach ($ext in $Extensions) {
    foreach ($name in $HandlerNames) {
        $handlerKey = "Registry::HKEY_CURRENT_USER\Software\Classes\SystemFileAssociations\$ext\ShellEx\ContextMenuHandlers\$name"
        if (Test-Path $handlerKey) {
            Remove-Item -Path $handlerKey -Recurse -Force
            Write-Host "  Removed handler '$name' for $ext" -ForegroundColor Green
        }
    }
}

$clsidKey = "Registry::HKEY_CURRENT_USER\Software\Classes\CLSID\$Clsid"
if (Test-Path $clsidKey) {
    Remove-Item -Path $clsidKey -Recurse -Force
    Write-Host "  Removed CLSID $Clsid" -ForegroundColor Green
} else {
    Write-Host "  CLSID $Clsid not present (skipping)"
}

$configKey = "Registry::HKEY_CURRENT_USER\Software\PikaPikaView"
if (Test-Path $configKey) {
    Remove-Item -Path $configKey -Recurse -Force
    Write-Host "  Removed preferences key HKCU\Software\PikaPikaView" -ForegroundColor Green
}

Write-Host ""
Write-Host "Unregistration complete." -ForegroundColor Green
Write-Host "If Explorer still has rightclick_shell.dll loaded, restart Explorer before deleting the folder."
