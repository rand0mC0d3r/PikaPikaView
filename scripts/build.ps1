[CmdletBinding()]
param(
    [ValidateSet("arm64", "x64", "all")]
    [string]$Arch = "all",
    [switch]$DebugBuild
)

Set-StrictMode -Version Latest
$ErrorActionPreference = "Stop"

$repoRoot = Split-Path -Parent $PSScriptRoot
Push-Location $repoRoot
try {
    $targets = switch ($Arch) {
        "arm64" { @("aarch64-pc-windows-msvc") }
        "x64"   { @("x86_64-pc-windows-msvc") }
        "all"   { @("aarch64-pc-windows-msvc", "x86_64-pc-windows-msvc") }
    }

    $profileDir = if ($DebugBuild) { "debug" } else { "release" }

    foreach ($target in $targets) {
        Write-Host "Building workspace for $target ($profileDir)..." -ForegroundColor Cyan
        $args = @("build", "--workspace", "--target", $target)
        if (-not $DebugBuild) {
            $args += "--release"
        }

        & cargo @args
        if ($LASTEXITCODE -ne 0) {
            throw "cargo build failed for target $target (exit code $LASTEXITCODE)"
        }

        $dllPath = Join-Path $repoRoot "target\$target\$profileDir\rightclick_shell.dll"
        if (Test-Path $dllPath) {
            $info = Get-Item $dllPath
            $kb = [math]::Round($info.Length / 1KB, 1)
            Write-Host "  Built: $dllPath ($kb KiB)" -ForegroundColor Green
        } else {
            Write-Warning "Expected DLL not found at $dllPath"
        }
    }
}
finally {
    Pop-Location
}
