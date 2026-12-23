# PikaPikaView

A lightweight, native Windows 11 classic context-menu image preview shell extension written in Rust (`edition = "2024"`, MSVC, ARM64 & x64).

## Features

- Native **dark-mode** classic context menu item (`PikaPikaView`) with a 16×16 ARGB icon.
- Companion non-activating preview popup docked beside the classic context menu automatically (0 hover/click required, decoded off Explorer's UI thread).
- JPEG and PNG support via Windows Imaging Component (WIC), bounded to `256 × 256` logical pixels with aspect-ratio preservation and DPI scaling.
- Displays original dimensions, file size, format, and live decode timing (`ms`).
- Per-user HKCU registration (no administrator privileges required), cleanly reversible.
- Zero external runtime dependencies (no .NET, Electron, WebView, or background daemon).

## Build, Test, and Package

```powershell
# Build ARM64 and x64 release DLLs
powershell -NoProfile -ExecutionPolicy Bypass -File scripts/build.ps1 -Arch all

# Package distributable ZIP archives into dist/
powershell -NoProfile -ExecutionPolicy Bypass -File scripts/package.ps1 -Arch all

# Run tests and lints
cargo fmt --all -- --check
cargo clippy --workspace --all-targets -- -D warnings
cargo test --workspace

# Verify COM DLL activation standalone
target\aarch64-pc-windows-msvc\release\rightclick-test.exe target\aarch64-pc-windows-msvc\release\rightclick_shell.dll
```

## Per-User Registration (No Admin Required)

```powershell
# Register for .jpg, .jpeg, and .png only (classic menu: Shift+F10 / "Show more options")
powershell -NoProfile -ExecutionPolicy Bypass -File scripts/install.ps1 -Arch arm64
powershell -NoProfile -ExecutionPolicy Bypass -File scripts/restart-explorer.ps1

# Completely remove registration
powershell -NoProfile -ExecutionPolicy Bypass -File scripts/uninstall.ps1
```

## Windows 11 Classic Menu Limitations Discovered

During testing on Windows 11 ARM64 (`10.0.26320.0`), we verified why PikaPikaView uses a companion popup alongside the classic context menu (without undocumented hooks):

1. **Inline `MFT_OWNERDRAW`** gives full width/height control, but causes Windows to disable its dark-mode immersive menu renderer and fall back to the legacy **light-mode** theme for the entire popup menu.
2. **Inline `hbmpItem` (`MIIM_BITMAP`)** preserves dark mode, but Explorer forcefully clamps the row height to the small icon slot, causing taller bitmaps to overflow outside the row.
3. **Native item + `MFT_OWNERDRAW` submenu** keeps dark mode intact, but requires hovering to reveal the preview.
4. **Native dark-mode item + non-activating companion popup (current design)** preserves **100% native dark mode** on the classic menu **and** displays the full-size WIC preview immediately beside it with zero user interaction.
