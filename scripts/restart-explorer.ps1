[CmdletBinding()]
param(
    [switch]$Force
)

Set-StrictMode -Version Latest
$ErrorActionPreference = "Stop"

if (-not $Force) {
    $answer = Read-Host "Restart Windows Explorer now? Open Explorer windows will close. (y/N)"
    if ($answer -notin @("y", "Y", "yes", "YES")) {
        Write-Host "Aborted. Explorer was not restarted."
        exit 0
    }
}

Write-Host "Restarting explorer.exe..." -ForegroundColor Cyan
Stop-Process -Name explorer -Force -ErrorAction SilentlyContinue
Start-Sleep -Milliseconds 500
Start-Process explorer.exe
Write-Host "Explorer restarted." -ForegroundColor Green
