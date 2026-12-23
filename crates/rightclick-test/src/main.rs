//! Standalone native test application for RightClick (Phase 1).
//!
//! Tests `rightclick-core` file inspection and directly validates COM activation
//! of `rightclick_shell.dll` via `LoadLibraryW` + `DllGetClassObject` + `DllCanUnloadNow`
//! without loading experimental code into Explorer.

use std::ffi::c_void;
use std::os::windows::ffi::OsStrExt;
use std::path::{Path, PathBuf};
use std::ptr;

use rightclick_core::{
    CLSID_RIGHTCLICK_STR, CLSID_RIGHTCLICK_U128, ResourceLimits, inspect_file,
    is_supported_extension,
};
use windows::Win32::Foundation::{FreeLibrary, HMODULE, S_OK};
use windows::Win32::System::Com::{
    COINIT_APARTMENTTHREADED, CoInitializeEx, CoUninitialize, IClassFactory,
};
use windows::Win32::System::LibraryLoader::{GetProcAddress, LoadLibraryW};
use windows::Win32::UI::Shell::{IContextMenu, IContextMenu2, IContextMenu3, IShellExtInit};
use windows_core::{GUID, HRESULT, Interface, PCSTR, PCWSTR};

const CLSID_RIGHTCLICK: GUID = GUID::from_u128(CLSID_RIGHTCLICK_U128);

type DllGetClassObjectFn =
    unsafe extern "system" fn(*const GUID, *const GUID, *mut *mut c_void) -> HRESULT;
type DllCanUnloadNowFn = unsafe extern "system" fn() -> HRESULT;

fn path_to_wide_null(path: &Path) -> Vec<u16> {
    path.as_os_str()
        .encode_wide()
        .chain(std::iter::once(0))
        .collect()
}

fn find_default_dll() -> Option<PathBuf> {
    let candidates = [
        "target/aarch64-pc-windows-msvc/release/rightclick_shell.dll",
        "target/aarch64-pc-windows-msvc/debug/rightclick_shell.dll",
        "target/release/rightclick_shell.dll",
        "target/debug/rightclick_shell.dll",
        "target/x86_64-pc-windows-msvc/release/rightclick_shell.dll",
    ];
    candidates.iter().map(PathBuf::from).find(|p| p.exists())
}

fn verify_com_dll(dll_path: &Path) -> Result<(), String> {
    println!("Testing COM DLL: {}", dll_path.display());
    println!("Expected CLSID:  {CLSID_RIGHTCLICK_STR}");

    // SAFETY: Standard STA initialization balanced by `CoUninitialize` below.
    let hr_init = unsafe { CoInitializeEx(None, COINIT_APARTMENTTHREADED) };
    if hr_init.is_err() {
        return Err(format!("CoInitializeEx failed: {hr_init:?}"));
    }

    let result = (|| -> Result<(), String> {
        let wide = path_to_wide_null(dll_path);
        // SAFETY: `wide` is NUL-terminated; handle is freed before exiting this closure.
        let module: HMODULE = unsafe { LoadLibraryW(PCWSTR(wide.as_ptr())) }
            .map_err(|e| format!("LoadLibraryW failed: {e}"))?;

        let check = (|| -> Result<(), String> {
            // SAFETY: Exporting names are static NUL-terminated ASCII literals.
            let get_class_ptr = unsafe {
                GetProcAddress(module, PCSTR(c"DllGetClassObject".as_ptr() as *const u8))
            }
            .ok_or_else(|| "Missing export: DllGetClassObject".to_string())?;

            let can_unload_ptr =
                unsafe { GetProcAddress(module, PCSTR(c"DllCanUnloadNow".as_ptr() as *const u8)) }
                    .ok_or_else(|| "Missing export: DllCanUnloadNow".to_string())?;

            // SAFETY: Signatures match the COM in-proc server contract in `rightclick_shell`.
            let dll_get_class_object: DllGetClassObjectFn =
                unsafe { std::mem::transmute(get_class_ptr) };
            let dll_can_unload_now: DllCanUnloadNowFn =
                unsafe { std::mem::transmute(can_unload_ptr) };

            let initial_unload = unsafe { dll_can_unload_now() };
            if initial_unload != S_OK {
                return Err(format!(
                    "Expected initial DllCanUnloadNow == S_OK, got {initial_unload:?}"
                ));
            }
            println!("  [OK] Initial DllCanUnloadNow == S_OK");

            let mut factory_ptr: *mut c_void = ptr::null_mut();
            let hr = unsafe {
                dll_get_class_object(&CLSID_RIGHTCLICK, &IClassFactory::IID, &mut factory_ptr)
            };
            if hr.is_err() || factory_ptr.is_null() {
                return Err(format!("DllGetClassObject failed: {hr:?}"));
            }
            // SAFETY: `DllGetClassObject` returned a valid add-ref'd `IClassFactory`.
            let factory = unsafe { IClassFactory::from_raw(factory_ptr) };
            println!("  [OK] DllGetClassObject returned IClassFactory");

            let while_factory_live = unsafe { dll_can_unload_now() };
            if while_factory_live == S_OK {
                return Err("Expected DllCanUnloadNow == S_FALSE while factory is live".to_string());
            }
            println!("  [OK] DllCanUnloadNow == S_FALSE while IClassFactory is live");

            let init: IShellExtInit = unsafe { factory.CreateInstance(None) }
                .map_err(|e| format!("CreateInstance<IShellExtInit> failed: {e}"))?;
            println!("  [OK] CreateInstance -> IShellExtInit");

            let _cm1: IContextMenu = init
                .cast()
                .map_err(|e| format!("QI IContextMenu failed: {e}"))?;
            let _cm2: IContextMenu2 = init
                .cast()
                .map_err(|e| format!("QI IContextMenu2 failed: {e}"))?;
            let _cm3: IContextMenu3 = init
                .cast()
                .map_err(|e| format!("QI IContextMenu3 failed: {e}"))?;
            println!("  [OK] QI -> IContextMenu, IContextMenu2, IContextMenu3");

            drop(_cm3);
            drop(_cm2);
            drop(_cm1);
            drop(init);
            drop(factory);

            let final_unload = unsafe { dll_can_unload_now() };
            if final_unload != S_OK {
                return Err(format!(
                    "Expected final DllCanUnloadNow == S_OK, got {final_unload:?}"
                ));
            }
            println!("  [OK] Final DllCanUnloadNow == S_OK (zero leaked COM refs)");
            Ok(())
        })();

        // SAFETY: Releases the library handle acquired above after all COM objects are dropped.
        unsafe {
            let _ = FreeLibrary(module);
        }
        check
    })();

    // SAFETY: Balanced with `CoInitializeEx` above.
    unsafe { CoUninitialize() };
    result
}

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();

    if let Some(first) = args.first() {
        let path = Path::new(first);
        if path
            .extension()
            .and_then(|e| e.to_str())
            .is_some_and(|e| e.eq_ignore_ascii_case("dll"))
        {
            if let Err(err) = verify_com_dll(path) {
                eprintln!("FAIL: {err}");
                std::process::exit(1);
            }
            return;
        }

        println!("Inspecting file: {}", path.display());
        println!("Supported extension: {}", is_supported_extension(path));
        match inspect_file(path, ResourceLimits::default()) {
            Ok(meta) => println!("{}", meta.format_summary()),
            Err(err) => {
                eprintln!("Error: {err}");
                std::process::exit(1);
            }
        }
        return;
    }

    println!("PikaPikaView test harness");
    if let Some(dll) = find_default_dll() {
        if let Err(err) = verify_com_dll(&dll) {
            eprintln!("FAIL: {err}");
            std::process::exit(1);
        }
    } else {
        println!("No compiled rightclick_shell.dll found yet.");
        println!("Usage: rightclick-test <path-to-dll | path-to-image>");
    }
}
