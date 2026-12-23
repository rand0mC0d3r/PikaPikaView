//! PikaPikaView native COM shell extension.
//!
//! Exports `DllGetClassObject` and `DllCanUnloadNow` for per-user classic
//! Windows Explorer context menu integration on supported image formats
//! (JPEG, PNG, BMP, GIF, TIFF, ICO, JPEG XR).
//!
//! - Spawns a non-activating companion preview popup docked beside the active
//!   `#32768` menu window on right-click (0 user interaction, off Explorer's UI
//!   thread, auto-closed the instant the menu closes) without inserting a menu
//!   item, keeping the classic context menu in **100% native Windows 11 dark mode**.

mod popup;
mod wic;

use std::ffi::c_void;
use std::os::windows::ffi::{OsStrExt, OsStringExt};
use std::path::{Path, PathBuf};
use std::ptr;
use std::sync::Mutex;
use std::sync::atomic::{AtomicU32, Ordering};

use rightclick_core::{CLSID_RIGHTCLICK_U128, is_supported_extension};
use windows::Win32::Foundation::{
    CLASS_E_CLASSNOTAVAILABLE, CLASS_E_NOAGGREGATION, E_FAIL, E_INVALIDARG, E_POINTER, HINSTANCE,
    LPARAM, LRESULT, S_FALSE, S_OK, WPARAM,
};
use windows::Win32::Storage::FileSystem::{
    FILE_ATTRIBUTE_OFFLINE, FILE_ATTRIBUTE_RECALL_ON_DATA_ACCESS, FILE_ATTRIBUTE_RECALL_ON_OPEN,
    GetFileAttributesW, INVALID_FILE_ATTRIBUTES,
};
use windows::Win32::System::Com::{
    DVASPECT_CONTENT, FORMATETC, IClassFactory, IClassFactory_Impl, IDataObject, TYMED_HGLOBAL,
};
use windows::Win32::System::Ole::{CF_HDROP, ReleaseStgMedium};
use windows::Win32::System::Registry::{HKEY, HKEY_CURRENT_USER, RRF_RT_REG_DWORD, RegGetValueW};
use windows::Win32::System::SystemServices::DLL_PROCESS_ATTACH;
use windows::Win32::System::Threading::GetCurrentThreadId;
use windows::Win32::UI::HiDpi::GetDpiForSystem;
use windows::Win32::UI::Shell::Common::ITEMIDLIST;
use windows::Win32::UI::Shell::{
    CMF_DEFAULTONLY, CMF_VERBSONLY, CMINVOKECOMMANDINFO, DragQueryFileW, HDROP, IContextMenu,
    IContextMenu_Impl, IContextMenu2, IContextMenu2_Impl, IContextMenu3, IContextMenu3_Impl,
    IShellExtInit, IShellExtInit_Impl,
};
use windows::Win32::UI::WindowsAndMessaging::HMENU;
use windows_core::{BOOL, GUID, HRESULT, Interface, PCWSTR, PSTR, Result, implement};

use popup::PopupHandle;

/// Stable CLSID matching `{A7AA0327-26DA-4EB4-9AEF-E0F214BEDB55}`.
pub const CLSID_RIGHTCLICK: GUID = GUID::from_u128(CLSID_RIGHTCLICK_U128);

const SEVERITY_SUCCESS: u32 = 0;

/// Logical (96-DPI) layout constants shared with `popup.rs`.
pub(crate) const PADDING_LOGICAL: i32 = 10;
pub(crate) const INFO_GAP_LOGICAL: i32 = 8;
pub(crate) const INFO_HEIGHT_LOGICAL: i32 = 34;
pub(crate) const MIN_PANEL_WIDTH_LOGICAL: i32 = 180;

/// Tracks active COM objects, `LockServer` calls, and popup worker threads for `DllCanUnloadNow`.
static DLL_LOCK_COUNT: AtomicU32 = AtomicU32::new(0);

#[inline]
fn make_hresult(severity: u32, facility: u32, code: u32) -> HRESULT {
    HRESULT(((severity << 31) | (facility << 16) | (code & 0xFFFF)) as i32)
}

#[inline]
pub(crate) fn lock_dll() {
    DLL_LOCK_COUNT.fetch_add(1, Ordering::Relaxed);
}

#[inline]
pub(crate) fn unlock_dll() {
    DLL_LOCK_COUNT.fetch_sub(1, Ordering::Release);
}

#[inline]
pub(crate) fn scale_for_dpi(logical: i32, dpi: u32) -> i32 {
    let safe_dpi = if dpi == 0 { 96 } else { dpi };
    ((logical as i64 * safe_dpi as i64) + 48) as i32 / 96
}

pub(crate) fn to_wide_null(text: &str) -> Vec<u16> {
    text.encode_utf16().chain(std::iter::once(0)).collect()
}

pub(crate) fn path_to_wide_null(path: &Path) -> Vec<u16> {
    path.as_os_str()
        .encode_wide()
        .chain(std::iter::once(0))
        .collect()
}

/// Checks Windows 11 app theme preference (`AppsUseLightTheme`).
fn is_dark_theme() -> bool {
    let mut value: u32 = 0;
    let mut size: u32 = std::mem::size_of::<u32>() as u32;
    // SAFETY: `value` and `size` match `RRF_RT_REG_DWORD`; wide literals are NUL-terminated.
    let status = unsafe {
        RegGetValueW(
            HKEY_CURRENT_USER,
            windows_core::w!(r"Software\Microsoft\Windows\CurrentVersion\Themes\Personalize"),
            windows_core::w!("AppsUseLightTheme"),
            RRF_RT_REG_DWORD,
            None,
            Some(&mut value as *mut u32 as *mut c_void),
            Some(&mut size),
        )
    };
    if status.is_ok() { value == 0 } else { true }
}

/// Theme-aware palette (BGR `COLORREF`).
pub(crate) struct Palette {
    pub bg: u32,
    pub border: u32,
    pub text_primary: u32,
    pub text_secondary: u32,
}

pub(crate) fn current_palette() -> Palette {
    if is_dark_theme() {
        Palette {
            bg: 0x00_2B_2B_2B,
            border: 0x00_45_45_45,
            text_primary: 0x00_F3_F3_F3,
            text_secondary: 0x00_A8_A8_A8,
        }
    } else {
        Palette {
            bg: 0x00_F9_F9_F9,
            border: 0x00_D6_D6_D6,
            text_primary: 0x00_1F_1F_1F,
            text_secondary: 0x00_61_61_61,
        }
    }
}

/// Checks whether a file path is a local, non-placeholder regular file.
fn is_local_accessible_file(path: &Path) -> bool {
    let wide = path_to_wide_null(path);
    // SAFETY: `wide` is a valid NUL-terminated UTF-16 path.
    let attrs = unsafe { GetFileAttributesW(PCWSTR(wide.as_ptr())) };
    if attrs == INVALID_FILE_ATTRIBUTES {
        return false;
    }

    let skip_mask = FILE_ATTRIBUTE_OFFLINE.0
        | FILE_ATTRIBUTE_RECALL_ON_OPEN.0
        | FILE_ATTRIBUTE_RECALL_ON_DATA_ACCESS.0;
    (attrs & skip_mask) == 0
}

/// Extracts the single selected file path from an `IDataObject` using `CF_HDROP`.
fn extract_single_path(data_object: &IDataObject) -> Option<PathBuf> {
    let format = FORMATETC {
        cfFormat: CF_HDROP.0,
        ptd: ptr::null_mut(),
        dwAspect: DVASPECT_CONTENT.0,
        lindex: -1,
        tymed: TYMED_HGLOBAL.0 as u32,
    };

    // SAFETY: `format` is properly initialized; if `GetData` succeeds we release `medium` below.
    let mut medium = unsafe { data_object.GetData(&format).ok()? };
    if medium.tymed != TYMED_HGLOBAL.0 as u32 {
        unsafe { ReleaseStgMedium(&mut medium) };
        return None;
    }

    let hdrop = unsafe { HDROP(medium.u.hGlobal.0) };
    let count = unsafe { DragQueryFileW(hdrop, u32::MAX, None) };
    let path = if count == 1 {
        let len = unsafe { DragQueryFileW(hdrop, 0, None) } as usize;
        if len > 0 {
            let mut buf = vec![0u16; len + 1];
            let copied = unsafe { DragQueryFileW(hdrop, 0, Some(&mut buf)) } as usize;
            if copied > 0 {
                let os = std::ffi::OsString::from_wide(&buf[..copied]);
                Some(PathBuf::from(os))
            } else {
                None
            }
        } else {
            None
        }
    } else {
        None
    };

    unsafe { ReleaseStgMedium(&mut medium) };
    path
}

#[implement(IClassFactory)]
struct ClassFactory;

impl ClassFactory {
    fn new() -> Self {
        lock_dll();
        Self
    }
}

impl Drop for ClassFactory {
    fn drop(&mut self) {
        unlock_dll();
    }
}

impl IClassFactory_Impl for ClassFactory_Impl {
    fn CreateInstance(
        &self,
        punkouter: windows_core::Ref<windows_core::IUnknown>,
        riid: *const GUID,
        ppvobject: *mut *mut c_void,
    ) -> Result<()> {
        let result = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
            if ppvobject.is_null() || riid.is_null() {
                return Err(E_POINTER.into());
            }
            unsafe { *ppvobject = ptr::null_mut() };

            if punkouter.is_some() {
                return Err(CLASS_E_NOAGGREGATION.into());
            }

            let menu: IContextMenu = RightClickMenu::new().into();
            unsafe { menu.query(riid, ppvobject).ok() }
        }));

        result.unwrap_or_else(|_| Err(E_FAIL.into()))
    }

    fn LockServer(&self, flock: BOOL) -> Result<()> {
        if flock.as_bool() {
            lock_dll();
        } else {
            unlock_dll();
        }
        Ok(())
    }
}

#[implement(IShellExtInit, IContextMenu, IContextMenu2, IContextMenu3)]
struct RightClickMenu {
    selected_path: Mutex<Option<PathBuf>>,
}

impl RightClickMenu {
    fn new() -> Self {
        lock_dll();
        Self {
            selected_path: Mutex::new(None),
        }
    }
}

impl Drop for RightClickMenu {
    fn drop(&mut self) {
        // Do not dismiss the popup here: when `QueryContextMenu` adds 0 menu
        // items, Explorer releases `RightClickMenu` immediately before the
        // `#32768` menu window even appears. The detached popup thread manages
        // its own lifetime and closes the instant the menu disappears.
        unlock_dll();
    }
}

impl IShellExtInit_Impl for RightClickMenu_Impl {
    fn Initialize(
        &self,
        _pidlfolder: *const ITEMIDLIST,
        pdtobj: windows_core::Ref<IDataObject>,
        _hkeyprogid: HKEY,
    ) -> Result<()> {
        let result = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
            PopupHandle::dismiss_active();
            let mut guard = self
                .selected_path
                .lock()
                .map_err(|_| windows_core::Error::from(E_FAIL))?;
            *guard = None;

            let Some(data_object) = pdtobj.as_ref() else {
                return Err(E_INVALIDARG.into());
            };

            let Some(path) = extract_single_path(data_object) else {
                return Ok(());
            };

            if !is_supported_extension(&path) || !is_local_accessible_file(&path) {
                return Ok(());
            }

            *guard = Some(path);
            Ok(())
        }));

        result.unwrap_or_else(|_| Err(E_FAIL.into()))
    }
}

impl IContextMenu_Impl for RightClickMenu_Impl {
    fn QueryContextMenu(
        &self,
        _hmenu: HMENU,
        _indexmenu: u32,
        _idcmdfirst: u32,
        _idcmdlast: u32,
        uflags: u32,
    ) -> HRESULT {
        let result = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
            if (uflags & CMF_DEFAULTONLY) != 0 {
                return make_hresult(SEVERITY_SUCCESS, 0, 0);
            }

            let Some(path) = self.selected_path.lock().ok().and_then(|g| g.clone()) else {
                return make_hresult(SEVERITY_SUCCESS, 0, 0);
            };

            // Spawn companion preview popup off Explorer's UI thread so it appears
            // alongside the dark-mode classic context menu with zero user interaction.
            // No menu item is inserted. Skip verb-only queries used by hosts inspecting
            // items without opening a menu.
            if (uflags & CMF_VERBSONLY) == 0 {
                let dpi = unsafe { GetDpiForSystem() };
                let explorer_thread_id = unsafe { GetCurrentThreadId() };
                PopupHandle::spawn_detached(path, explorer_thread_id, dpi);
            }

            make_hresult(SEVERITY_SUCCESS, 0, 0)
        }));

        result.unwrap_or(E_FAIL)
    }

    fn InvokeCommand(&self, _pici: *const CMINVOKECOMMANDINFO) -> Result<()> {
        PopupHandle::dismiss_active();
        Err(E_FAIL.into())
    }

    fn GetCommandString(
        &self,
        _idcmd: usize,
        _utype: u32,
        _preserved: *const u32,
        _pszname: PSTR,
        _cchmax: u32,
    ) -> Result<()> {
        Err(E_INVALIDARG.into())
    }
}

impl IContextMenu2_Impl for RightClickMenu_Impl {
    fn HandleMenuMsg(&self, umsg: u32, wparam: WPARAM, lparam: LPARAM) -> Result<()> {
        self.HandleMenuMsg2(umsg, wparam, lparam, ptr::null_mut())
    }
}

impl IContextMenu3_Impl for RightClickMenu_Impl {
    fn HandleMenuMsg2(
        &self,
        _umsg: u32,
        _wparam: WPARAM,
        _lparam: LPARAM,
        plresult: *mut LRESULT,
    ) -> Result<()> {
        if !plresult.is_null() {
            unsafe { *plresult = LRESULT(0) };
        }
        Ok(())
    }
}

/// DLL entry point. Intentionally performs no expensive initialization.
#[unsafe(no_mangle)]
pub extern "system" fn DllMain(_hinst: HINSTANCE, reason: u32, _reserved: *mut c_void) -> BOOL {
    if reason == DLL_PROCESS_ATTACH {
        // Keep DllMain minimal and lock-free.
    }
    BOOL(1)
}

/// Returns the COM class factory for `CLSID_RIGHTCLICK`.
///
/// # Safety
/// `rclsid`, `riid`, and `ppv` must be valid pointers or null (null pointers are rejected).
#[unsafe(no_mangle)]
pub unsafe extern "system" fn DllGetClassObject(
    rclsid: *const GUID,
    riid: *const GUID,
    ppv: *mut *mut c_void,
) -> HRESULT {
    let result = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
        if ppv.is_null() || rclsid.is_null() || riid.is_null() {
            return E_POINTER;
        }
        unsafe {
            *ppv = ptr::null_mut();
            if *rclsid != CLSID_RIGHTCLICK {
                return CLASS_E_CLASSNOTAVAILABLE;
            }
            let factory: IClassFactory = ClassFactory::new().into();
            factory.query(riid, ppv)
        }
    }));

    result.unwrap_or(E_FAIL)
}

/// Signals COM whether this DLL can be safely unloaded from memory.
#[unsafe(no_mangle)]
pub extern "system" fn DllCanUnloadNow() -> HRESULT {
    if DLL_LOCK_COUNT.load(Ordering::Acquire) == 0 {
        S_OK
    } else {
        S_FALSE
    }
}
