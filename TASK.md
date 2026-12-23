
# RightClick

## Objective

Build a modern, lightweight, native Windows 11 file-preview extension inspired by PicaView.

RightClick must display image previews directly inside the classic Windows Explorer context menu without opening a separate application.

## Development environment

- Windows 11 ARM64, Snapdragon X Elite.
- VS Code.
- Latest stable Rust, edition 2024.
- Native MSVC toolchain.
- ARM64 and x64 compilation targets.
- PowerShell for development scripts.
- No WSL, Electron, WebView, Node.js or .NET runtime dependencies.

Inspect the installed development tools before starting. Identify missing prerequisites and provide exact installation instructions.

Tell me how much download costs are implied to get it running

## Architecture

Create a Cargo workspace with the following structure:

```text
rightclick/
├── Cargo.toml
├── Cargo.lock
├── rust-toolchain.toml
├── README.md
├── LICENSE
├── .gitignore
├── .vscode/
│   ├── settings.json
│   ├── tasks.json
│   └── launch.json
├── crates/
│   ├── rightclick-core/
│   │   ├── Cargo.toml
│   │   └── src/
│   ├── rightclick-shell/
│   │   ├── Cargo.toml
│   │   └── src/
│   └── rightclick-test/
│       ├── Cargo.toml
│       └── src/
├── scripts/
│   ├── build.ps1
│   ├── install.ps1
│   ├── uninstall.ps1
│   └── restart-explorer.ps1
└── .github/
    └── workflows/
        └── ci.yml
```

### rightclick-core

Responsible for:

- Image format detection.
- Image metadata.
- Aspect-ratio calculations.
- Thumbnail generation.
- Resource limits.
- Error handling.
- Platform-independent logic where practical.

### rightclick-shell

Native Windows COM DLL using the Microsoft `windows` Rust crate.

Configure the library as a `cdylib`.

Implement:

- `IClassFactory`
- `IShellExtInit`
- `IContextMenu`
- `IContextMenu2`
- `IContextMenu3`
- `DllGetClassObject`
- `DllCanUnloadNow`

Implement correct COM reference counting and object lifetime management.

Use a unique, stable CLSID for RightClick.

### rightclick-test

Standalone native test application.

Test image decoding, thumbnail generation, rendering and COM activation without loading experimental code into Explorer unnecessarily.

## Phase 1: Shell integration

1. Build a minimal native COM DLL.
2. Implement COM activation.
3. Create per-user registry registration scripts.
4. Register the extension for JPEG and PNG files only.
5. Display a context menu entry named "RightClick".
6. Read the selected file path.
7. Display basic file metadata when the command is invoked.
8. Verify clean registration and removal.

Use the classic context menu available through "Show more options" or Shift+F10.

Do not modify Windows globally to force the classic context menu.

## Phase 2: Owner-drawn menu

Replace the basic menu entry with an owner-drawn menu item.

Use:

- `InsertMenuItemW`
- `MFT_OWNERDRAW`
- `WM_MEASUREITEM`
- `WM_DRAWITEM`
- `IContextMenu3::HandleMenuMsg2`

Initially render a static coloured rectangle with the text "RightClick".

Verify that Explorer correctly measures and renders the custom menu item.

Use GDI for the initial rendering experiment. Avoid introducing a complex rendering engine before the shell integration works.

## Phase 3: Image preview

Replace the static rectangle with an actual image thumbnail.

Initial requirements:

- JPEG and PNG support.
- Windows Imaging Component (WIC).
- Maximum preview size of 256 × 256 logical pixels.
- Preserve image aspect ratio.
- Support Windows DPI scaling.
- Display image dimensions and file size.
- Respect system colours where available.
- Handle invalid or unsupported files gracefully.
- Do not display a separate preview window.

Investigate the Windows shell thumbnail cache before implementing a custom cache.

## Safety and stability

The shell extension executes inside Explorer. Stability has priority over features.

- Never panic across COM or FFI boundaries.
- Minimize unsafe Rust.
- Document every unsafe block.
- Release all COM and GDI resources.
- Do not perform network requests.
- Do not initialize expensive components inside DllMain.
- Do not perform unbounded image decoding.
- Avoid blocking Explorer's UI thread.
- Handle corrupt files and inaccessible paths.
- Skip remote files and cloud placeholders during the initial implementation.
- Support single-file selection only for the initial version.
- Never register the extension automatically during compilation.
- Provide reversible registration scripts.
- Ask before restarting Explorer.

## Development scripts

Provide PowerShell scripts for:

- Building ARM64 and x64 release binaries.
- Installing the extension for the current user.
- Removing the extension.
- Restarting Explorer when explicitly requested.

Use architecture-specific build directories.

Make registration scripts idempotent.

Do not delete or overwrite unrelated registry entries.

## VS Code integration

Configure tasks for:

- Cargo check.
- Cargo build.
- Cargo test.
- Cargo clippy.
- Build ARM64.
- Build x64.
- Install extension.
- Uninstall extension.

Configure debugging for the standalone test application.

## Continuous integration

Create a GitHub Actions workflow for:

- Formatting validation.
- Clippy validation.
- Unit tests.
- ARM64 compilation.
- x64 compilation.
- Release DLL artifacts.

Commit Cargo.lock for reproducible builds.

## Acceptance criteria

- The workspace builds successfully on native Windows ARM64.
- The x64 target compiles successfully.
- The shell extension registers without administrator privileges where supported.
- RightClick appears for JPEG and PNG files.
- The classic context menu displays an actual image preview.
- Invalid images do not crash Explorer.
- Registration can be completely reversed.
- No permanent background process is required.
- No global Explorer modifications are required.

## Performance targets

Measure rather than assume:

- Warm thumbnail rendering: under 50 ms.
- Small release DLL.
- Minimal incremental memory usage.
- No noticeable Explorer context-menu delay.

Report actual measurements.

## Non-goals

Do not implement yet:

- Windows 11 modern context menu integration.
- Floating preview windows.
- Video playback.
- Image editing.
- Settings application.
- Custom installer.
- Automatic updates.
- Telemetry.
- Additional image formats.

## Execution instructions

Implement one phase at a time.

Build and test each phase before proceeding. Use the actual installed Windows SDK and Rust crate APIs. Do not invent API signatures.

Document any Windows limitations discovered during testing.

Stop and report blockers rather than introducing undocumented Explorer hooks or DLL injection.

Keep the implementation small, native, maintainable and dependency-conscious.
