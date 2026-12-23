//! PikaPikaView native COM shell extension.
//!
//! Exports `DllGetClassObject` and `DllCanUnloadNow` for per-user classic
//! Windows Explorer context menu integration on JPEG and PNG files.
//!
//! - Keeps the classic context menu in **100% native Windows 11 dark mode** by
//!   inserting a normal `MFT_STRING` item (`"PikaPikaView"`) with a 16×16 ARGB icon.
//! - Spawns a non-activating companion preview popup docked beside the active
//!   `#32768` menu window on right-click (0 user interaction, off Explorer's UI
//!   thread, auto-closed the instant the menu closes).

mod popup;
mod wic;

use std::ffi::c_void;
use std::os::windows::ffi::OsStringExt;
use std::path::{Path, PathBuf};
use std::ptr;
use std::sync::Mutex;
use std::sync::atomic::{AtomicU32, Ordering};

use rightclick_core::{
    COMMAND_HELP_TEXT, COMMAND_VERB, MENU_TEXT, ResourceLimits, inspect_file,
    is_supported_extension,
};
use windows::Win32::Foundation::{
    CLASS_E_CLASSNOTAVAILABLE, CLASS_E_NOAGGREGATION, E_FAIL, E_INVALIDARG, E_NOTIMPL, E_POINTER,
    HINSTANCE, LPARAM, LRESULT, S_FALSE, S_OK, WPARAM,
};
use windows::Win32::Graphics::Gdi::{
    BI_RGB, BITMAPINFO, BITMAPINFOHEADER, CreateDIBSection, DIB_RGB_COLORS, DeleteObject, HBITMAP,
    HGDIOBJ,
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
    CMF_DEFAULTONLY, CMF_VERBSONLY, CMINVOKECOMMANDINFO, DragQueryFileW, GCS_HELPTEXTA,
    GCS_HELPTEXTW, GCS_VERBA, GCS_VERBW, HDROP, IContextMenu, IContextMenu_Impl, IContextMenu2,
    IContextMenu2_Impl, IContextMenu3, IContextMenu3_Impl, IShellExtInit, IShellExtInit_Impl,
};
use windows::Win32::UI::WindowsAndMessaging::{
    HMENU, InsertMenuItemW, MB_ICONINFORMATION, MB_ICONWARNING, MB_OK, MENUITEMINFOW, MFT_STRING,
    MIIM_BITMAP, MIIM_FTYPE, MIIM_ID, MIIM_STRING, MessageBoxW,
};
use windows_core::{BOOL, GUID, HRESULT, Interface, PCWSTR, PSTR, PWSTR, Result, implement};

use popup::PopupHandle;

/// Stable CLSID matching `{A7AA0327-26DA-4EB4-9AEF-E0F214BEDB55}`.
pub const CLSID_RIGHTCLICK: GUID = GUID::from_u128(0xA7AA0327_26DA_4EB4_9AEF_E0F214BEDB55);

const SEVERITY_SUCCESS: u32 = 0;

/// Logical (96-DPI) layout constants shared with `popup.rs`.
pub(crate) const ICON_SIZE_LOGICAL: i32 = 16;
pub(crate) const PADDING_LOGICAL: i32 = 10;
pub(crate) const INFO_GAP_LOGICAL: i32 = 8;
pub(crate) const INFO_HEIGHT_LOGICAL: i32 = 34;
pub(crate) const MIN_PANEL_WIDTH_LOGICAL: i32 = 180;

/// Premultiplied BGRA pixel values for the 16×16 menu icon (`#2563EB` fill, `#60A5FA` border).
const PIXEL_FILL_BGRA: [u8; 4] = [0xEB, 0x63, 0x25, 0xFF];
const PIXEL_BORDER_BGRA: [u8; 4] = [0xFA, 0xA5, 0x60, 0xFF];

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

/// Checks Windows 11 app theme preference (`AppsUseLightTheme`).
fn is_dark_theme() -> bool {
    let subkey = to_wide_null(r"Software\Microsoft\Windows\CurrentVersion\Themes\Personalize");
    let value_name = to_wide_null("AppsUseLightTheme");
    let mut data: u32 = 1;
    let mut data_size = std::mem::size_of::<u32>() as u32;
    // SAFETY: Valid NUL-terminated UTF-16 strings and properly sized output buffer.
    let status = unsafe {
        RegGetValueW(
            HKEY_CURRENT_USER,
            PCWSTR(subkey.as_ptr()),
            PCWSTR(value_name.as_ptr()),
            RRF_RT_REG_DWORD,
            None,
            Some(&mut data as *mut u32 as *mut c_void),
            Some(&mut data_size),
        )
    };
    if status.is_ok() { data == 0 } else { true }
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
    let wide = to_wide_null(&path.to_string_lossy());
    // SAFETY: `wide` is a valid NUL-terminated UTF-16 buffer for the duration of the call.
    let attrs = unsafe { GetFileAttributesW(PCWSTR(wide.as_ptr())) };
    if attrs == INVALID_FILE_ATTRIBUTES {
        return false;
    }

    let skip_mask = FILE_ATTRIBUTE_OFFLINE.0
        | FILE_ATTRIBUTE_RECALL_ON_OPEN.0
        | FILE_ATTRIBUTE_RECALL_ON_DATA_ACCESS.0;
    (attrs & skip_mask) == 0
}

/// Copies a UTF-16 string into a caller-provided buffer with NUL termination.
///
/// # Safety
/// `dest` must be valid for writing `max_chars` UTF-16 code units.
unsafe fn copy_wide_to_buf(text: &str, dest: *mut u16, max_chars: usize) -> Result<()> {
    if dest.is_null() || max_chars == 0 {
        return Err(E_INVALIDARG.into());
    }
    let units: Vec<u16> = text.encode_utf16().take(max_chars - 1).collect();
    // SAFETY: Caller guarantees `dest` holds at least `max_chars` elements and `units.len() < max_chars`.
    unsafe {
        ptr::copy_nonoverlapping(units.as_ptr(), dest, units.len());
        *dest.add(units.len()) = 0;
    }
    Ok(())
}

/// Copies an ASCII string into a caller-provided buffer with NUL termination.
///
/// # Safety
/// `dest` must be valid for writing `max_bytes` bytes.
unsafe fn copy_ansi_to_buf(text: &str, dest: *mut u8, max_bytes: usize) -> Result<()> {
    if dest.is_null() || max_bytes == 0 {
        return Err(E_INVALIDARG.into());
    }
    let bytes: Vec<u8> = text
        .bytes()
        .map(|b| if b.is_ascii() { b } else { b'?' })
        .take(max_bytes - 1)
        .collect();
    // SAFETY: Caller guarantees `dest` holds at least `max_bytes` bytes and `bytes.len() < max_bytes`.
    unsafe {
        ptr::copy_nonoverlapping(bytes.as_ptr(), dest, bytes.len());
        *dest.add(bytes.len()) = 0;
    }
    Ok(())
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

/// Creates a small 32-bit top-down premultiplied ARGB icon for the menu item.
fn create_menu_icon(size: i32) -> Option<HBITMAP> {
    if size <= 0 {
        return None;
    }

    let bmi = BITMAPINFO {
        bmiHeader: BITMAPINFOHEADER {
            biSize: std::mem::size_of::<BITMAPINFOHEADER>() as u32,
            biWidth: size,
            biHeight: -size,
            biPlanes: 1,
            biBitCount: 32,
            biCompression: BI_RGB.0,
            ..Default::default()
        },
        ..Default::default()
    };

    let mut bits_ptr: *mut c_void = ptr::null_mut();
    let hbitmap =
        unsafe { CreateDIBSection(None, &bmi, DIB_RGB_COLORS, &mut bits_ptr, None, 0).ok()? };
    if hbitmap.0.is_null() || bits_ptr.is_null() {
        if !hbitmap.0.is_null() {
            unsafe {
                let _ = DeleteObject(HGDIOBJ(hbitmap.0));
            }
        }
        return None;
    }

    let total_bytes = (size as usize) * (size as usize) * 4;
    let pixels = unsafe { std::slice::from_raw_parts_mut(bits_ptr as *mut u8, total_bytes) };
    let s = size as usize;
    let pad = (s / 8).max(1);
    for y in 0..s {
        for x in 0..s {
            let idx = (y * s + x) * 4;
            let in_rect = x >= pad && y >= pad && x + pad < s && y + pad < s;
            let color = if !in_rect {
                [0x00, 0x00, 0x00, 0x00]
            } else if x == pad || y == pad || x + pad + 1 == s || y + pad + 1 == s {
                PIXEL_BORDER_BGRA
            } else {
                PIXEL_FILL_BGRA
            };
            pixels[idx..idx + 4].copy_from_slice(&color);
        }
    }

    Some(hbitmap)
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
    /// Raw `HBITMAP` pointer for the 16×16 menu icon; freed in `Drop`.
    menu_bitmap: Mutex<Option<isize>>,
    /// Companion preview popup docked beside Explorer's classic context menu.
    popup: Mutex<Option<PopupHandle>>,
}

impl RightClickMenu {
    fn new() -> Self {
        lock_dll();
        Self {
            selected_path: Mutex::new(None),
            menu_bitmap: Mutex::new(None),
            popup: Mutex::new(None),
        }
    }

    fn replace_menu_bitmap(&self, next: Option<HBITMAP>) {
        if let Ok(mut guard) = self.menu_bitmap.lock() {
            if let Some(prev_raw) = guard.take() {
                unsafe {
                    let _ = DeleteObject(HGDIOBJ(prev_raw as *mut c_void));
                }
            }
            *guard = next.map(|bmp| bmp.0 as isize);
        } else if let Some(bmp) = next {
            unsafe {
                let _ = DeleteObject(HGDIOBJ(bmp.0));
            }
        }
    }

    fn close_popup(&self) {
        if let Ok(mut guard) = self.popup.lock() {
            let _ = guard.take();
        }
    }
}

impl Drop for RightClickMenu {
    fn drop(&mut self) {
        self.close_popup();
        self.replace_menu_bitmap(None);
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
            self.close_popup();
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
        hmenu: HMENU,
        indexmenu: u32,
        idcmdfirst: u32,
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

            let dpi = unsafe { GetDpiForSystem() };
            let icon_size = scale_for_dpi(ICON_SIZE_LOGICAL, dpi);
            let icon = create_menu_icon(icon_size);

            let mut label = to_wide_null(MENU_TEXT);
            let mut item = MENUITEMINFOW {
                cbSize: std::mem::size_of::<MENUITEMINFOW>() as u32,
                fMask: MIIM_FTYPE | MIIM_ID | MIIM_STRING,
                fType: MFT_STRING,
                wID: idcmdfirst,
                dwTypeData: PWSTR(label.as_mut_ptr()),
                cch: MENU_TEXT.encode_utf16().count() as u32,
                ..Default::default()
            };
            if let Some(bmp) = icon {
                item.fMask |= MIIM_BITMAP;
                item.hbmpItem = bmp;
            }

            if let Err(err) = unsafe { InsertMenuItemW(hmenu, indexmenu, true, &item) } {
                if let Some(bmp) = icon {
                    unsafe {
                        let _ = DeleteObject(HGDIOBJ(bmp.0));
                    }
                }
                return err.code();
            }

            self.replace_menu_bitmap(icon);

            // Spawn companion preview popup off Explorer's UI thread so it appears
            // alongside the dark-mode classic context menu with zero user interaction.
            // Skip verb-only queries used by hosts inspecting items without opening a menu.
            if (uflags & CMF_VERBSONLY) == 0 {
                let explorer_thread_id = unsafe { GetCurrentThreadId() };
                let handle = PopupHandle::spawn(path, explorer_thread_id, dpi);
                if let Ok(mut guard) = self.popup.lock() {
                    *guard = Some(handle);
                }
            }

            make_hresult(SEVERITY_SUCCESS, 0, 1)
        }));

        result.unwrap_or(E_FAIL)
    }

    fn InvokeCommand(&self, pici: *const CMINVOKECOMMANDINFO) -> Result<()> {
        let result = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
            self.close_popup();
            if pici.is_null() {
                return Err(E_INVALIDARG.into());
            }

            let info = unsafe { &*pici };
            let verb_ptr = info.lpVerb.0;
            let matches_command = if (verb_ptr as usize) <= 0xFFFF {
                (verb_ptr as usize) == 0
            } else {
                let cstr = unsafe { std::ffi::CStr::from_ptr(verb_ptr as *const i8) };
                cstr.to_str()
                    .map(|s| s.eq_ignore_ascii_case(COMMAND_VERB))
                    .unwrap_or(false)
            };

            if !matches_command {
                return Err(E_FAIL.into());
            }

            let Some(path) = self
                .selected_path
                .lock()
                .map_err(|_| windows_core::Error::from(E_FAIL))?
                .clone()
            else {
                return Err(E_FAIL.into());
            };

            let (title, body, flags) = match inspect_file(&path, ResourceLimits::default()) {
                Ok(mut meta) => {
                    if let Ok(thumb) = wic::decode_thumbnail(&path, 16) {
                        meta.dimensions = Some((thumb.orig_w, thumb.orig_h));
                    }
                    (
                        "PikaPikaView — File Info",
                        meta.format_summary(),
                        MB_OK | MB_ICONINFORMATION,
                    )
                }
                Err(err) => (
                    "PikaPikaView — Error",
                    format!("Could not inspect file:\n{}\n\n{err}", path.display()),
                    MB_OK | MB_ICONWARNING,
                ),
            };

            let title_w = to_wide_null(title);
            let body_w = to_wide_null(&body);
            unsafe {
                MessageBoxW(
                    Some(info.hwnd),
                    PCWSTR(body_w.as_ptr()),
                    PCWSTR(title_w.as_ptr()),
                    flags,
                );
            }

            Ok(())
        }));

        result.unwrap_or_else(|_| Err(E_FAIL.into()))
    }

    fn GetCommandString(
        &self,
        idcmd: usize,
        utype: u32,
        _preserved: *const u32,
        pszname: PSTR,
        cchmax: u32,
    ) -> Result<()> {
        let result = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
            if idcmd != 0 {
                return Err(E_INVALIDARG.into());
            }
            let max = cchmax as usize;
            unsafe {
                match utype {
                    GCS_VERBW => copy_wide_to_buf(COMMAND_VERB, pszname.0 as *mut u16, max),
                    GCS_VERBA => copy_ansi_to_buf(COMMAND_VERB, pszname.0, max),
                    GCS_HELPTEXTW => {
                        copy_wide_to_buf(COMMAND_HELP_TEXT, pszname.0 as *mut u16, max)
                    }
                    GCS_HELPTEXTA => copy_ansi_to_buf(COMMAND_HELP_TEXT, pszname.0, max),
                    _ => Err(E_NOTIMPL.into()),
                }
            }
        }));

        result.unwrap_or_else(|_| Err(E_FAIL.into()))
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
