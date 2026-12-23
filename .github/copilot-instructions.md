# PikaPikaView — Copilot & Agent Handover Instructions

## What this repo is

**PikaPikaView** is a native Windows 11 classic context-menu image preview shell extension written in **Rust** (`edition = "2024"`, MSRV `1.85`, MSVC toolchain, ARM64 & x64). It has zero external runtime dependencies (no .NET, Electron, WebView, Node.js, or background daemon).

> **Naming history (important context):** The project started as `RightClick` and was renamed to `PikaPikaView` (commit `715e53b`).
> - Repo folder, crate names, DLL filename (`rightclick_shell.dll`), and some Rust symbol/const names (`CLSID_RIGHTCLICK`, `RightClickMenu`) still use `rightclick_*` / `RightClick` — **do not assume they are stale or rename them casually**, because scripts, CI, the installer, and `.def` exports depend on `rightclick_shell.dll`.
> - [TASK.md](../TASK.md) is the **original Phase 1–3 spec** (it still says "RightClick" and lists inline owner-draw / non-goals from before the companion popup design and Inno Setup installer were added). Treat the actual code and this file as the source of truth.

## Quick facts & identifiers

| Item | Value |
| --- | --- |
| COM CLSID | `{A7AA0327-26DA-4EB4-9AEF-E0F214BEDB55}` |
| Registry handler name | `PikaPikaView` (legacy `RightClick` cleaned up on install/uninstall) |
| Registered extensions | `.jpg`, `.jpeg`, `.png` (HKCU `SystemFileAssociations\<ext>\ShellEx\ContextMenuHandlers\PikaPikaView`) |
| Threading model | `Apartment` (STA) |
| DLL binary | `rightclick_shell.dll` (`cdylib`, exports `DllGetClassObject`, `DllCanUnloadNow` via `.def`) |
| Command verb | `pikapikaview` |
| Menu label | `PikaPikaView` (classic menu only: `Shift+F10` or "Show more options") |
| Preview bounds | `256 × 256` logical pixels (DPI-scaled), max file size `256 MiB`, max source pixels `100 MP` |
| Targets | `aarch64-pc-windows-msvc` (default in `.vscode/settings.json`), `x86_64-pc-windows-msvc` |
| Release profile | `opt-level = "s"`, `lto = "thin"`, `codegen-units = 1`, `panic = "abort"`, `strip = "symbols"` |

## Workspace layout

```text
PikaPikaView/
├── Cargo.toml                  # Workspace (resolver = "3", edition 2024, windows 0.101)
├── Cargo.lock                  # Committed for reproducible builds
├── rust-toolchain.toml         # stable + clippy + rustfmt + arm64/x64 MSVC targets
├── .vscode/
│   ├── settings.json           # rust-analyzer clippy check, formatOnSave, arm64 target
│   ├── tasks.json              # Build/test/clippy/install/uninstall tasks
│   └── launch.json             # LLDB debug config for rightclick-test
├── .github/
│   ├── copilot-instructions.md # This file
│   └── workflows/ci.yml        # fmt, clippy, test + ARM64/x64 Inno Setup installers
├── crates/
│   ├── rightclick-core/        # Pure Rust metadata, magic-byte format detection, aspect_fit, limits
│   ├── rightclick-shell/       # COM cdylib DLL: Explorer integration, WIC decoder, companion popup
│   │   ├── build.rs            # Passes /DEF:rightclick_shell.def on MSVC
│   │   ├── rightclick_shell.def# Exports DllGetClassObject, DllCanUnloadNow (PRIVATE)
│   │   └── src/
│   │       ├── lib.rs          # DllMain, DllGetClassObject, DllCanUnloadNow, ClassFactory, RightClickMenu
│   │       ├── popup.rs        # Non-activating #32768-docked companion preview popup thread
│   │       └── wic.rs          # WIC JPEG/PNG decoder -> 32bppPBGRA -> GDI HBITMAP
│   └── rightclick-test/        # Standalone CLI harness: tests rightclick-core & COM activation
├── scripts/
│   ├── build.ps1               # Build arm64 | x64 | all (release by default, -DebugBuild optional)
│   ├── install.ps1             # Idempotent per-user HKCU registration (no admin)
│   ├── uninstall.ps1           # Removes HKCU handler keys (current + legacy) and CLSID
│   ├── restart-explorer.ps1    # Prompts before killing/restarting explorer.exe (-Force skips prompt)
│   └── package.ps1             # Stages & zips portable dist/PikaPikaView-<ver>-win-<arch>.zip + SHA256SUMS.txt
└── installer/
    └── pikapikaview.iss        # Inno Setup 6 per-user installer ({localappdata}\Programs\PikaPikaView)
```

## How it is wired (architecture & lifecycle)

### Why a companion popup instead of owner-drawn menu items

On Windows 11, inserting an `MFT_OWNERDRAW` item forces Windows to abandon its dark-mode immersive menu renderer and fall back to legacy light mode for the entire menu. Using `hbmpItem` alone clamps row height to the small icon slot. Therefore PikaPikaView:

1. Inserts a normal `MFT_STRING` item (`"PikaPikaView"`) with a 16×16 premultiplied ARGB icon (`create_menu_icon` in `lib.rs`) to keep **100% native Windows 11 dark mode**.
2. Spawns a **non-activating companion popup window** (`popup.rs`) docked beside the classic `#32768` menu window on a worker thread, decoded off Explorer's UI thread.

### End-to-end flow on right-click

1. **COM activation (`lib.rs`):** Explorer calls `DllGetClassObject` → `ClassFactory::CreateInstance` → `RightClickMenu` (implements `IShellExtInit`, `IContextMenu`, `IContextMenu2`, `IContextMenu3`).
   - `DLL_LOCK_COUNT` tracks active COM objects, `LockServer` calls, and live popup worker threads so `DllCanUnloadNow` only returns `S_OK` once nothing is executing in the DLL.
   - `DllMain` is intentionally minimal and lock-free.
2. **Selection check (`IShellExtInit::Initialize`):**
   - Extracts a single file path via `CF_HDROP` (`extract_single_path`). Multi-select is ignored.
   - Requires `rightclick_core::is_supported_extension(&path)` (`jpg`, `jpeg`, `png`).
   - Requires `is_local_accessible_file(&path)` — skips `FILE_ATTRIBUTE_OFFLINE`, `FILE_ATTRIBUTE_RECALL_ON_OPEN`, and `FILE_ATTRIBUTE_RECALL_ON_DATA_ACCESS` (cloud placeholders / remote files).
3. **Menu insertion (`IContextMenu::QueryContextMenu`):**
   - Skips `CMF_DEFAULTONLY`.
   - Inserts `"PikaPikaView"` with a DPI-scaled 16×16 DIB icon (`menu_bitmap`, freed in `Drop`).
   - If `(uflags & CMF_VERBSONLY) == 0`, calls `PopupHandle::spawn(path, explorer_thread_id, dpi)`.
4. **Companion popup thread (`popup.rs`, thread name `pikapikaview-popup`):**
   - Holds `lock_dll()` until the thread exits.
   - Uses a monotonic `ACTIVE_GENERATION` counter and `ACTIVE_HWND` atomic slot so **at most one popup exists at a time**; spawning a new one posts `WM_CLOSE` to any previous popup.
   - Polls `EnumThreadWindows(explorer_thread_id, ...)` up to 150 × 10 ms waiting for a visible `#32768` window with non-empty bounds. Hosts that call `QueryContextMenu` on hover without opening a menu exit with zero window and zero decode.
   - Calls `CoInitializeEx(..., COINIT_APARTMENTTHREADED)`, validates file size against `ResourceLimits::default().max_file_bytes` (256 MiB), and calls `wic::decode_thumbnail`.
   - Creates a `WS_POPUP` window with `WS_EX_TOOLWINDOW | WS_EX_NOACTIVATE | WS_EX_TOPMOST` and `DWMWCP_ROUND` corners (Windows 11 rounded corners), docks beside the menu (flipping sides near monitor work-area edges), and paints with GDI + `AlphaBlend`.
   - Reads Windows theme via `HKCU\Software\Microsoft\Windows\CurrentVersion\Themes\Personalize\AppsUseLightTheme` (`current_palette()` in `lib.rs`).
   - A `60 ms` `WM_TIMER` tracks menu movement/dismissal and checks `GetAsyncKeyState(VK_LBUTTON)` over the thumbnail rect so left-clicking the preview opens the image with the default viewer via `ShellExecuteW` even when Explorer's `#32768` menu loop holds mouse capture. `WM_CLOSE` does one final click check before destroying the window.
   - `WM_SETCURSOR` shows `IDC_HAND` over the thumbnail and `IDC_ARROW` elsewhere.
   - Automatically closes when the menu disappears, a newer popup supersedes it, or `RightClickMenu` drops.
5. **WIC decoder (`wic.rs`):**
   - Uses `CLSID_WICImagingFactory` (`CreateDecoderFromFilename`).
   - Verifies actual container GUID (`GUID_ContainerFormatJpeg` / `GUID_ContainerFormatPng`) even if the extension was renamed.
   - Rejects `0` dimensions or `> 100_000_000` source pixels (decompression bomb guard).
   - Scales with `WICBitmapInterpolationModeFant` using `rightclick_core::aspect_fit`, converts to `GUID_WICPixelFormat32bppPBGRA`, and copies into a top-down 32-bit DIB `HBITMAP`.
   - Measures and returns `decode_ms`.
6. **Menu command click (`IContextMenu::InvokeCommand`):**
   - Closes the popup and opens a `MessageBoxW` showing file metadata (`inspect_file` + WIC dimensions).
   - `GetCommandString` serves `COMMAND_VERB` and `COMMAND_HELP_TEXT` for ANSI/Unicode.
   - `IContextMenu2::HandleMenuMsg` and `IContextMenu3::HandleMenuMsg2` are no-op stubs returning `Ok(())` / `LRESULT(0)`.

## Building, testing, and verifying

All commands run from the repo root in PowerShell:

```powershell
# Lint, format, unit tests (same checks as CI job check-and-test)
cargo fmt --all -- --check
cargo clippy --workspace --all-targets -- -D warnings
cargo test --workspace

# Build release DLLs via script (arm64 | x64 | all; add -DebugBuild for debug)
powershell -NoProfile -ExecutionPolicy Bypass -File scripts/build.ps1 -Arch arm64
powershell -NoProfile -ExecutionPolicy Bypass -File scripts/build.ps1 -Arch all

# Standalone test harness (verifies LoadLibraryW, exports, IClassFactory, QI, zero leaked refs)
target\aarch64-pc-windows-msvc\release\rightclick-test.exe target\aarch64-pc-windows-msvc\release\rightclick_shell.dll
# Or inspect an image file with rightclick-core:
target\aarch64-pc-windows-msvc\release\rightclick-test.exe path\to\image.jpg
```

Note: `rightclick-test` with no arguments auto-probes candidate `target/.../rightclick_shell.dll` paths (preferring ARM64 release).

## Installing, uninstalling, and Explorer reload

Registration is **per-user (HKCU) only** — no admin rights needed and no global Windows modifications. **Never** auto-register during compilation itself (e.g., via `build.rs`), **but agents must always build, install, and restart Explorer after making code changes** so the updated DLL is live right away:

```powershell
# Stop Explorer to unlock the DLL, build + install for the current arch (arm64 | x64), and restart
Stop-Process -Name explorer -Force -ErrorAction SilentlyContinue
Start-Sleep -Milliseconds 500
try {
    powershell -NoProfile -ExecutionPolicy Bypass -File scripts/build.ps1 -Arch arm64
    if ($LASTEXITCODE -ne 0) { throw "Build failed" }
    powershell -NoProfile -ExecutionPolicy Bypass -File scripts/install.ps1 -Arch arm64
    if ($LASTEXITCODE -ne 0) { throw "Install failed" }
}
finally {
    Start-Process explorer.exe
}

# Or run each step individually:
powershell -NoProfile -ExecutionPolicy Bypass -File scripts/install.ps1 -Arch arm64
powershell -NoProfile -ExecutionPolicy Bypass -File scripts/restart-explorer.ps1 -Force

# Remove PikaPikaView handler keys and CLSID
powershell -NoProfile -ExecutionPolicy Bypass -File scripts/uninstall.ps1
```

If `install.ps1` finds a `rightclick_shell.dll` next to itself (as inside a portable ZIP), it prefers that over `target\...`.

To test interactively: right-click a `.jpg`, `.jpeg`, or `.png` file → **Show more options** (or `Shift+F10`).

## Packaging & CI installers

### Portable ZIP (`scripts/package.ps1`)

```powershell
powershell -NoProfile -ExecutionPolicy Bypass -File scripts/package.ps1 -Arch all
# Add -SkipBuild to package already-built release DLLs
```

Outputs `dist\PikaPikaView-<version>-win-<arch>.zip`, staged directories, and `dist\SHA256SUMS.txt`. Each ZIP contains `rightclick_shell.dll`, `install.ps1`, `uninstall.ps1`, `restart-explorer.ps1`, `LICENSE`, and a generated `README.txt`.

### Inno Setup installer (`installer/pikapikaview.iss`)

```powershell
ISCC.exe /DAppVersion=0.1.0 /DArch=arm64 installer\pikapikaview.iss
ISCC.exe /DAppVersion=0.1.0 /DArch=x64   installer\pikapikaview.iss
```

- Installs per-user (`PrivilegesRequired=lowest`) to `{localappdata}\Programs\PikaPikaView`.
- Uses `ignoreversion restartreplace` on `rightclick_shell.dll`.
- Registers HKCU CLSID + `.jpg`/`.jpeg`/`.png` handlers and cleans up legacy `RightClick` keys.
- Adds a Start Menu uninstall shortcut; the uninstaller stops `explorer.exe`, removes files, and restarts `explorer.exe`.
- Outputs `dist\PikaPikaView-<version>-setup-<arch>.exe`.

### GitHub Actions (`.github/workflows/ci.yml`)

Triggered on push to `main`/`master`, `v*` tags, PRs, and `workflow_dispatch`:
1. `check-and-test`: `cargo fmt --all -- --check`, `cargo clippy --workspace --all-targets -- -D warnings`, `cargo test --workspace`.
2. `installer` matrix (`arm64`, `x64`): reads `version` from `Cargo.toml`, builds release binaries, installs Inno Setup 6 via Chocolatey if missing, compiles `installer/pikapikaview.iss`, prints SHA256, and uploads the `.exe` artifact.

## Safety rules for modifying this repo

The DLL runs **inside `explorer.exe`**. Stability always beats features:

- **Never panic across COM/FFI boundaries.** Keep `std::panic::catch_unwind` around COM methods and the popup thread (`release` uses `panic = "abort"`, so an uncaught panic kills Explorer).
- **Document every `unsafe` block** with a brief `// SAFETY:` comment and keep unsafe scope minimal.
- **Release all COM and GDI handles** (`HBITMAP`, brushes, DCs, fonts, `STGMEDIUM`, `CoUninitialize`). Free `HBITMAP`s on the owning thread (`PopupContent::drop` runs before `CoUninitialize`).
- **Keep `DllMain` minimal and lock-free.** No WIC init, I/O, or thread spawning there.
- **Maintain `DLL_LOCK_COUNT` symmetry.** Every COM object, `LockServer(true)`, and spawned worker thread must pair `lock_dll()` with `unlock_dll()`.
- **Do not block Explorer's UI thread.** Image decoding and `ShellExecuteW` stay on the popup worker thread.
- **No network requests, undocumented Explorer hooks, or DLL injection.**
- **Bound all untrusted image input** (file size limit, WIC container GUID check, 100 MP cap).
- **After any code change, always build, install (`scripts/install.ps1`), and restart Explorer** (stopping `explorer.exe` first if the DLL is locked, and starting it back in a `finally` block). Verify DLL changes with `rightclick-test` when applicable.
- **Keep `Cargo.lock` committed** and update registry scripts + `installer/pikapikaview.iss` together whenever CLSID, handler names, extensions, or DLL filename change.
