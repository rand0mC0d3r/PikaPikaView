<p align="center">
  <img src="PikaPikaView%20Gradient%20Logo.png" alt="PikaPikaView Logo" width="160" />
</p>


**PikaPikaView** is a lightweight, native Windows 11 classic context-menu image preview shell extension written in **Rust** (`edition = "2024"`, MSVC, ARM64 & x64).

It adds a native **PikaPikaView** item to the classic Windows Explorer context menu and automatically shows a floating, rounded-corner thumbnail preview beside the menu—with **no admin rights**, **no background service**, **no network access**, and **zero external runtime dependencies** (no .NET, Electron, or WebView).

---

## Table of Contents

- [How It Works (For Users)](#how-it-works-for-users)
- [Supported Image Formats](#supported-image-formats)
- [What Connects Where](#what-connects-where)
- [How It Uses the Windows Registry](#how-it-uses-the-windows-registry)
- [Architecture Overview](#architecture-overview)
- [Safety & Resource Limits](#safety--resource-limits)
- [Performance & Resource Usage](#performance--resource-usage)
- [Installing, Configuring, and Uninstalling](#installing-configuring-and-uninstalling)
- [Building & Testing (Developers)](#building--testing-developers)

---

## How It Works (For Users)

1. **Right-click a single supported image** in Windows Explorer.
2. Open the **classic context menu** via **Show more options** or **`Shift+F10`**.
3. PikaPikaView immediately:
   - Adds a native **`PikaPikaView`** menu entry with a 16×16 icon (keeping **100% native Windows 11 dark mode**).
   - Opens a non-activating **preview popup** docked right beside the menu (automatically flipping sides near screen edges).
4. The popup displays:
   - A DPI-scaled thumbnail preserving aspect ratio (no upscaling for small images).
   - Original resolution (`W × H`), file size (IEC units), detected image format, and decode time in milliseconds (`ms`).
5. **Interactions:**
   - **Double-click the preview image** to open it in your default Windows image viewer (if *Open image in default viewer when double-clicking the preview* is enabled—on by default).
   - **Click the `PikaPikaView` menu item** to show a dialog with the file's metadata summary (name, path, format, size, dimensions, read-only attribute).
   - **Dismiss the menu** (or right-click another image) and the preview closes automatically.
6. **Smart skipping:**
   - Multi-file selections are ignored.
   - Cloud placeholders / offline files (`FILE_ATTRIBUTE_OFFLINE`, `FILE_ATTRIBUTE_RECALL_ON_OPEN`, `FILE_ATTRIBUTE_RECALL_ON_DATA_ACCESS`) are skipped so right-clicking never triggers unwanted cloud downloads.
   - Hosts that only query menu items on hover without actually opening a `#32768` menu window never trigger image decoding or popups.

---

## Supported Image Formats

PikaPikaView supports all formats listed below, verified both by file extension and by actual container format inside Windows Imaging Component (WIC) / magic bytes:

| Format | Extensions |
| --- | --- |
| JPEG | `.jpg`, `.jpeg` |
| PNG | `.png` |
| BMP | `.bmp`, `.dib` |
| GIF | `.gif` |
| TIFF | `.tif`, `.tiff` |
| ICO | `.ico` |
| JPEG XR | `.jxr`, `.hdp`, `.wdp` |

When using the installer, you can choose which of these formats to enable or disable.

---

## What Connects Where

PikaPikaView runs **entirely locally** inside `explorer.exe` using only documented Win32, COM, WIC, and GDI APIs. It makes **no network connections** and sends **no telemetry**.

```mermaid
flowchart LR
    subgraph User["User Action"]
        RC["Right-click image\n(Show more options / Shift+F10)"]
    end

    subgraph Registry["Windows Registry (HKCU only)"]
        EXT["SystemFileAssociations\\&lt;ext&gt;\nContextMenuHandlers\\PikaPikaView"]
        CLSID["Classes\\CLSID\\{A7AA0327-...}\nInprocServer32 -> rightclick_shell.dll"]
        CFG["Software\\PikaPikaView\n(OpenOnClick, PreviewSize)"]
        THEME["Themes\\Personalize\nAppsUseLightTheme (read-only)"]
    end

    subgraph Explorer["explorer.exe (UI Thread / STA)"]
        COM["rightclick_shell.dll\n(IShellExtInit, IContextMenu)"]
        MENU["Classic #32768\nContext Menu"]
    end

    subgraph Worker["Popup Worker Thread (pikapikaview-popup)"]
        WIC["Windows Imaging Component\n(WIC decode & Fant scale)"]
        GDI["GDI + AlphaBlend + DWM\n(rounded WS_POPUP window)"]
        OPEN["ShellExecuteW\n(default image viewer)"]
    end

    RC --> EXT
    EXT --> CLSID
    CLSID -->|"DllGetClassObject"| COM
    COM -->|"MFT_STRING + 16x16 icon"| MENU
    COM -->|"PopupHandle::spawn()"| Worker
    MENU -.->|"EnumThreadWindows / GetWindowRect"| GDI
    CFG -.->|"Read dynamically"| Worker
    THEME -.->|"Read dynamically"| GDI
    WIC -->|"32bppPBGRA -> HBITMAP"| GDI
    GDI -->|"Double-click thumbnail"| OPEN
```

### Summary of Connections

| Component | Connects To | Purpose |
| --- | --- | --- |
| Windows Explorer | `HKCU\...\SystemFileAssociations\<ext>\ShellEx\ContextMenuHandlers\PikaPikaView` | Finds which shell extension handles a given file extension. |
| Windows Explorer | `HKCU\...\CLSID\{A7AA0327-26DA-4EB4-9AEF-E0F214BEDB55}\InprocServer32` | Locates `rightclick_shell.dll` and loads it as an STA (`Apartment`) COM server. |
| `rightclick_shell.dll` (UI thread) | Classic `#32768` menu | Inserts the normal `PikaPikaView` menu item and spawns the worker thread. |
| `pikapikaview-popup` thread | Local image file (read-only) | Validates size and decodes the primary frame via WIC. |
| `pikapikaview-popup` thread | `HKCU\Software\PikaPikaView` | Reads `OpenOnClick` and `PreviewSize` preferences dynamically (no restart needed). |
| `pikapikaview-popup` thread | `HKCU\...\Themes\Personalize\AppsUseLightTheme` | Matches Windows light or dark mode colors for the popup card. |
| `pikapikaview-popup` thread | Default Windows viewer (`ShellExecuteW`) | Opens the image only when the user double-clicks the preview thumbnail. |
| Network / External servers | **None** | Fully offline. |

---

## How It Uses the Windows Registry

All writes are strictly **per-user (`HKEY_CURRENT_USER` / `HKCU`)**. PikaPikaView never modifies `HKLM`, never requires administrator privileges, and removes everything it created when uninstalled.

### Keys Written During Install

| Registry Path (`HKCU\...`) | Value Name | Type | Purpose |
| --- | --- | --- | --- |
| `Software\Classes\CLSID\{A7AA0327-26DA-4EB4-9AEF-E0F214BEDB55}` | *(Default)* | `REG_SZ` | Human-readable name: `PikaPikaView Shell Extension` |
| `Software\Classes\CLSID\{A7AA0327-26DA-4EB4-9AEF-E0F214BEDB55}\InprocServer32` | *(Default)* | `REG_SZ` | Full path to `rightclick_shell.dll` |
| `Software\Classes\CLSID\{A7AA0327-26DA-4EB4-9AEF-E0F214BEDB55}\InprocServer32` | `ThreadingModel` | `REG_SZ` | `Apartment` (single-threaded apartment COM model) |
| `Software\Classes\SystemFileAssociations\<ext>\ShellEx\ContextMenuHandlers\PikaPikaView` | *(Default)* | `REG_SZ` | Points to `{A7AA0327-26DA-4EB4-9AEF-E0F214BEDB55}` for each selected extension |
| `Software\PikaPikaView` | `OpenOnClick` | `REG_DWORD` | `1` = open image on preview double-click (default), `0` = disabled *(set by installer)* |
| `Software\PikaPikaView` | `PreviewSize` | `REG_DWORD` | Max logical preview size in px at 96 DPI: `192`, `256` (default), `384`, or `512` *(clamped to 64–1024)* |
| `Software\Microsoft\Windows\CurrentVersion\Uninstall\{A7AA0327-26DA-4EB4-9AEF-E0F214BEDB55}_is1` | `ModifyPath` | `REG_SZ` | Enables **Modify** in Windows Settings → Installed apps *(installer only)* |

### Keys Read (Never Modified)

| Registry Path (`HKCU\...`) | Value Name | Purpose |
| --- | --- | --- |
| `Software\Microsoft\Windows\CurrentVersion\Themes\Personalize` | `AppsUseLightTheme` | Detects dark (`0`) vs light (`1`) theme for popup colors (defaults to dark if absent). |

### Legacy Cleanup

Installing or uninstalling automatically removes any leftover context-menu handler entries under the project's earlier names (`RustyClicks` and `RightClick`).

---

## Architecture Overview

### Workspace Structure

```text
PikaPikaView/
├── crates/
│   ├── rightclick-core/     # Pure Rust: extensions, magic-byte format detection, aspect_fit, limits, metadata formatting
│   ├── rightclick-shell/    # Native COM cdylib (rightclick_shell.dll): Explorer integration, WIC decoder, popup window
│   │   ├── src/lib.rs       # DllMain, DllGetClassObject, DllCanUnloadNow, ClassFactory, RightClickMenu, theme palette
│   │   ├── src/popup.rs     # Non-activating #32768-docked companion preview popup thread
│   │   └── src/wic.rs       # Bounded WIC decoder -> 32bppPBGRA -> top-down GDI HBITMAP
│   └── rightclick-test/     # Standalone CLI test harness for rightclick-core & COM DLL activation
├── installer/
│   └── pikapikaview.iss     # Inno Setup 6 per-user installer & Modify configurator
└── scripts/
    ├── build.ps1            # Build arm64 / x64 / all release DLLs
    ├── install.ps1          # Per-user HKCU registration
    ├── uninstall.ps1        # Clean HKCU removal
    ├── restart-explorer.ps1 # Optional Explorer restart helper
    └── package.ps1          # Portable ZIP + SHA256SUMS.txt generator
```

> **Note on internal naming:** The project was originally called *RightClick*, so crate names, the DLL filename (`rightclick_shell.dll`), and some internal Rust identifiers still use `rightclick_*` / `RightClick`.

### Why a Companion Popup Instead of Owner-Drawn Menu Items?

On Windows 11, classic context menus impose strict limitations:

1. **Inline `MFT_OWNERDRAW`** gives full layout control, but forces Windows to disable its dark-mode immersive menu renderer and fall back to legacy **light mode** for the entire menu.
2. **Inline `hbmpItem` (`MIIM_BITMAP`)** preserves dark mode, but Explorer clamps row height to the small icon slot, clipping taller bitmaps.
3. **Native item + `MFT_OWNERDRAW` submenu** keeps dark mode, but requires hovering to see the preview.
4. **Native item + non-activating companion popup *(current design)*** keeps **100% native dark mode** on the classic menu **and** shows the full preview immediately beside it with zero hovering.

### Lifecycle & Threading

1. **COM Activation (`lib.rs`):** Explorer calls `DllGetClassObject` → `ClassFactory` → `RightClickMenu` (`IShellExtInit`, `IContextMenu`, `IContextMenu2`, `IContextMenu3`). A global `DLL_LOCK_COUNT` tracks active COM objects, `LockServer` locks, and live worker threads so `DllCanUnloadNow` only returns `S_OK` when nothing is running inside the DLL.
2. **Selection Filtering (`Initialize`):** Extracts a single file path via `CF_HDROP`, checks `is_supported_extension`, and skips offline/cloud placeholder files.
3. **Menu Insertion (`QueryContextMenu`):** Skips `CMF_DEFAULTONLY`, inserts `"PikaPikaView"` with a DPI-scaled 16×16 premultiplied ARGB icon, and (unless `CMF_VERBSONLY` is set) calls `PopupHandle::spawn(path, explorer_thread_id, dpi)`.
4. **Worker Thread (`popup.rs`, named `pikapikaview-popup`):**
   - Holds a DLL lock until exit.
   - Uses a monotonic `ACTIVE_GENERATION` counter and `ACTIVE_HWND` slot so **at most one preview popup exists at a time** (spawning a new one posts `WM_CLOSE` to the previous one).
   - Polls `EnumThreadWindows` up to `150 × 10 ms` waiting for a visible `#32768` menu window with non-empty bounds.
   - Initializes STA COM (`CoInitializeEx`), decodes the image via WIC, creates a `WS_POPUP` window with `WS_EX_TOOLWINDOW | WS_EX_NOACTIVATE | WS_EX_TOPMOST` and Windows 11 rounded corners (`DWMWCP_ROUND`), and renders with GDI + `AlphaBlend`.
   - Runs a `60 ms` `WM_TIMER` to follow menu movement and close when the menu disappears, and uses a temporary `WH_MOUSE_LL` hook (active only while the popup is open) to handle zoom wheel, scrollbar dragging, and double-click detection over the thumbnail without prematurely closing Explorer's `#32768` menu.
   - Shows `IDC_HAND` cursor over the clickable thumbnail when `OpenOnClick` is enabled.
   - Frees its `HBITMAP` before calling `CoUninitialize`.
5. **Command Click (`InvokeCommand`):** Closes the popup and opens a `MessageBoxW` displaying the file's metadata and dimensions.

---

## Safety & Resource Limits

Because `rightclick_shell.dll` runs inside `explorer.exe`, it enforces strict guardrails:

- **Panic isolation:** Release builds use `panic = "abort"`, so every COM entry point and the popup worker thread are wrapped in `std::panic::catch_unwind`.
- **Minimal `DllMain`:** Performs no I/O, locking, or initialization.
- **File size limit:** Refuses files larger than **256 MiB**.
- **Decompression bomb guard:** Rejects images with `0` dimensions or more than **100 megapixels** (`100_000_000` pixels).
- **Container verification:** Validates the actual WIC container GUID regardless of file extension.
- **Preview size bounds:** User-configured `PreviewSize` is clamped to `64–1024` logical pixels (default `256`), then scaled by system DPI.
- **Clean handle management:** GDI `HBITMAP`s, brushes, fonts, DCs, `STGMEDIUM`, and COM apartments are explicitly released.

---

## Performance & Resource Usage

Measured directly against the release `rightclick_shell.dll` (`aarch64-pc-windows-msvc`, `PreviewSize = 256`, 96 DPI) using the repeatable `rightclick-bench` live STA COM host (`TrackPopupMenu` `#32768` menu loop) on **Windows 11 (26320, ARM64)**, **Snapdragon X Elite X1E80100 (12 cores)**.

### Summary

| State | RAM Impact | CPU Impact | Threads |
| --- | --- | --- | --- |
| **Idle (DLL loaded, no menu open)** | **+324 KiB** private / **+1,424 KiB** working set | **0%** | 0 |
| **First preview (one-time OS WIC/GDI/DWM warmup)** | **+412 KiB** private / **+2,396 KiB** working set *(shared OS DLLs)* | One-time init | +1 transient |
| **Preview open & idle (60 ms watch timer)** | **~0.25–0.35 MiB** for the 256×256 `32bppPBGRA` thumbnail & popup | **0.0 ms** over `10 s` *(below 15.6 ms tick)* | +1 (`pikapikaview-popup`) |
| **After menu closes** | Worker thread exits and frees its `HBITMAP`; `DllCanUnloadNow` returns `S_OK` | **0%** | 0 |

### Per-Image Decode & Open Benchmark

Averaged over **10 consecutive opens** per WIC-generated synthetic test image (warm WIC):

| Image | File Size | Avg Time to Visible | Avg CPU Time / Open | Post-Run ΔPrivate (after 10 opens) |
| --- | --- | --- | --- | --- |
| 256 × 256 PNG | 0.01 MiB | 26.9 ms | 18.8 ms | +0 KiB |
| 1920 × 1080 JPG | 0.55 MiB | 28.4 ms | 31.2 ms | −56 KiB |
| 3840 × 2160 JPG | 2.13 MiB | 50.1 ms | 42.2 ms | +0 KiB |
| 3840 × 2160 PNG | 1.06 MiB | 47.4 ms | 31.2 ms | +4 KiB |
| 6000 × 4000 JPG (24 MP) | 6.09 MiB | 55.0 ms | 67.2 ms | +0 KiB |

### Release Binary Size

| Architecture | File | Size on Disk |
| --- | --- | --- |
| ARM64 (`aarch64-pc-windows-msvc`) | `rightclick_shell.dll` | 196.5 KiB (`201,216` bytes) |
| x64 (`x86_64-pc-windows-msvc`) | `rightclick_shell.dll` | 197.5 KiB (`202,240` bytes) *(prior build)* |

> **Re-running the benchmark:**
> ```powershell
> cargo build --release -p rightclick-test --bin rightclick-bench
> target\release\rightclick-bench.exe target\aarch64-pc-windows-msvc\release\rightclick_shell.dll
> ```
>
> **Notes:**
> - Larger `PreviewSize` settings (`384` or `512` px) or higher display DPI proportionally increase the thumbnail DIB size (e.g. a 512 × 512 `32bppPBGRA` bitmap is 1 MiB).
> - Decoding runs entirely on the short-lived `pikapikaview-popup` worker thread, so `explorer.exe`'s UI thread is never blocked.
> - CPU time was measured with Win32 `GetProcessTimes` across 10-second idle and 10-open runs to avoid single-tick (`15.6 ms`) quantization.
> - `rightclick-bench` polls popup visibility via a `1 ms` `WM_TIMER` inside `TrackPopupMenu` (~15.6 ms Windows timer resolution), which adds up to one tick to *Avg Time to Visible*.

---

## Installing, Configuring, and Uninstalling

### Installer (Recommended for Users)

Download and run the installer for your architecture (`arm64` or `x64`):

- Installs per-user to `%LOCALAPPDATA%\Programs\PikaPikaView` (no admin required).
- Lets you choose which image formats to enable, whether double-clicking the preview opens the image, and the preview size (`192`, `256`, `384`, or `512` px).
- Saves a copy of the setup wizard as `PikaPikaView-Configure.exe` so you can change settings anytime via **Start Menu → Configure PikaPikaView** or **Windows Settings → Installed apps → Modify**.
- Cleanly stops and restarts `explorer.exe` during upgrades or uninstallation so `rightclick_shell.dll` is replaced or deleted without a reboot.

### Portable / Script Registration

```powershell
# Register for the current user (no admin required; defaults to -Arch arm64)
powershell -NoProfile -ExecutionPolicy Bypass -File scripts/install.ps1 -Arch arm64

# Restart Explorer so it loads the extension
powershell -NoProfile -ExecutionPolicy Bypass -File scripts/restart-explorer.ps1

# Completely remove all HKCU registration & preferences
powershell -NoProfile -ExecutionPolicy Bypass -File scripts/uninstall.ps1
```

---

## Building & Testing (Developers)

Requirements: Rust `1.85+` (stable MSVC toolchain), target `aarch64-pc-windows-msvc` and/or `x86_64-pc-windows-msvc`.

```powershell
# Format check, lint, and unit tests
cargo fmt --all -- --check
cargo clippy --workspace --all-targets -- -D warnings
cargo test --workspace

# Build release DLLs (arm64 | x64 | all; add -DebugBuild for debug)
powershell -NoProfile -ExecutionPolicy Bypass -File scripts/build.ps1 -Arch all

# Verify COM DLL loading, exports, IClassFactory, and zero leaked refs
target\aarch64-pc-windows-msvc\release\rightclick-test.exe target\aarch64-pc-windows-msvc\release\rightclick_shell.dll

# Inspect an image file using rightclick-core
target\aarch64-pc-windows-msvc\release\rightclick-test.exe path\to\image.jpg

# Package portable ZIP archives + SHA256SUMS.txt into dist/
powershell -NoProfile -ExecutionPolicy Bypass -File scripts/package.ps1 -Arch all
```

### Building the Inno Setup Installer

Requires Inno Setup `6.6+`:

```powershell
ISCC.exe /DAppVersion=0.1.0 /DArch=arm64 installer\pikapikaview.iss
ISCC.exe /DAppVersion=0.1.0 /DArch=x64   installer\pikapikaview.iss
```
