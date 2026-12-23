//! Non-activating companion preview popup window docked beside Explorer's
//! classic context menu using only documented Win32 APIs.
//!
//! - Uses `EnumThreadWindows` to locate the active `#32768` menu window on
//!   Explorer's UI thread and docks cleanly beside it (flipping sides near
//!   monitor edges).
//! - Only opens when a visible `#32768` menu window actually appears on the
//!   caller's UI thread, so Explorer alternatives that call
//!   `QueryContextMenu` on hover never spawn or leak orphaned preview windows.
//! - Keeps at most one preview popup alive at a time; starting a new one
//!   immediately cancels any previous popup.
//! - Decodes WIC thumbnails off Explorer's UI thread so right-clicking never
//!   stalls the context menu.
//! - Uses `WS_EX_NOACTIVATE | WS_EX_TOOLWINDOW | WS_EX_TOPMOST` so focus stays
//!   in the context menu.
//! - Auto-closes immediately when either the menu disappears, a newer popup
//!   supersedes it, or `RightClickMenu` drops.

use std::ffi::c_void;
use std::path::PathBuf;
use std::ptr;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, AtomicI32, AtomicIsize, AtomicU32, AtomicU64, Ordering};
use std::time::Duration;

use rightclick_core::{
    ImageFormat, MAX_PREVIEW_DIM, ResourceLimits, ViewportRect, format_file_size,
    resample_pbgra_viewport,
};
use windows::Win32::Foundation::{COLORREF, HINSTANCE, HWND, LPARAM, LRESULT, POINT, RECT, WPARAM};
use windows::Win32::Graphics::Dwm::{
    DWMWA_WINDOW_CORNER_PREFERENCE, DWMWCP_ROUND, DwmSetWindowAttribute,
};
use windows::Win32::Graphics::Gdi::{
    AC_SRC_ALPHA, AC_SRC_OVER, AlphaBlend, BLENDFUNCTION, BeginPaint, BitBlt, CLIP_DEFAULT_PRECIS,
    CreateCompatibleBitmap, CreateCompatibleDC, CreateFontW, CreateSolidBrush, DEFAULT_CHARSET,
    DEFAULT_QUALITY, DT_CENTER, DT_END_ELLIPSIS, DT_SINGLELINE, DT_VCENTER, DT_WORDBREAK, DeleteDC,
    DeleteObject, DrawTextW, EndPaint, FF_DONTCARE, FW_NORMAL, FW_SEMIBOLD, FillRect,
    GetMonitorInfoW, HBITMAP, HBRUSH, HDC, HFONT, HGDIOBJ, InvalidateRect,
    MONITOR_DEFAULTTONEAREST, MONITORINFO, MonitorFromRect, OUT_DEFAULT_PRECIS, PAINTSTRUCT,
    SRCCOPY, SelectObject, SetBkMode, SetTextColor, TRANSPARENT,
};
use windows::Win32::System::Com::{COINIT_APARTMENTTHREADED, CoInitializeEx, CoUninitialize};
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::System::Registry::{
    HKEY, HKEY_CURRENT_USER, KEY_READ, REG_DWORD, REG_VALUE_TYPE, RegCloseKey, RegOpenKeyExW,
    RegQueryValueExW,
};
use windows::Win32::UI::Input::KeyboardAndMouse::GetDoubleClickTime;
use windows::Win32::UI::Shell::ShellExecuteW;
use windows::Win32::UI::WindowsAndMessaging::{
    CREATESTRUCTW, CS_DBLCLKS, CallNextHookEx, CreateWindowExW, DefWindowProcW, DestroyWindow,
    DispatchMessageW, EnumThreadWindows, GWLP_USERDATA, GetClassNameW, GetClientRect, GetCursorPos,
    GetMessageW, GetSystemMetrics, GetWindowLongPtrW, GetWindowRect, HTCLIENT, HWND_TOPMOST,
    IDC_ARROW, IDC_HAND, IDC_SIZEALL, IsWindow, IsWindowVisible, KillTimer, LoadCursorW,
    MA_NOACTIVATE, MSG, MSLLHOOKSTRUCT, PostMessageW, PostQuitMessage, RegisterClassW,
    SM_CXDOUBLECLK, SM_CYDOUBLECLK, SW_SHOWNORMAL, SWP_NOACTIVATE, SWP_NOSIZE, SWP_SHOWWINDOW,
    SetCursor, SetTimer, SetWindowLongPtrW, SetWindowPos, SetWindowsHookExW, TranslateMessage,
    UnhookWindowsHookEx, WH_MOUSE_LL, WHEEL_DELTA, WM_APP, WM_CLOSE, WM_CREATE, WM_DESTROY,
    WM_ERASEBKGND, WM_LBUTTONDBLCLK, WM_LBUTTONDOWN, WM_LBUTTONUP, WM_MOUSEACTIVATE, WM_MOUSEMOVE,
    WM_MOUSEWHEEL, WM_PAINT, WM_SETCURSOR, WM_TIMER, WNDCLASSW, WS_EX_NOACTIVATE, WS_EX_TOOLWINDOW,
    WS_EX_TOPMOST, WS_POPUP,
};
use windows_core::{BOOL, PCWSTR, w};

use crate::{
    INFO_GAP_LOGICAL, INFO_HEIGHT_LOGICAL, MIN_PANEL_WIDTH_LOGICAL, PADDING_LOGICAL, Palette,
    current_palette, lock_dll, path_to_wide_null, scale_for_dpi, to_wide_null, unlock_dll, wic,
};

const GAP_TO_MENU_LOGICAL: i32 = 6;
const ERROR_PANEL_WIDTH_LOGICAL: i32 = 240;
const ERROR_PANEL_HEIGHT_LOGICAL: i32 = 76;
const WATCH_TIMER_ID: usize = 1;
const WATCH_INTERVAL_MS: u32 = 60;
const POPUP_CLASS_NAME: &str = "PikaPikaViewPreviewPopupClass";
const MIN_PREVIEW_DIM_LOGICAL: u32 = 64;
const MAX_CONFIG_PREVIEW_DIM_LOGICAL: u32 = 1024;
const WM_APP_ZOOM: u32 = WM_APP + 1;
const WM_APP_SCROLL_DOWN: u32 = WM_APP + 2;
const WM_APP_SCROLL_MOVE: u32 = WM_APP + 3;
const WM_APP_SCROLL_UP: u32 = WM_APP + 4;
const WM_APP_OPEN_IMAGE: u32 = WM_APP + 5;
const MIN_ZOOM: f64 = 1.0;
const MAX_ZOOM: f64 = 32.0;
const ZOOM_STEP: f64 = 1.25;
const WORK_AREA_MARGIN_LOGICAL: i32 = 24;
const MAX_POPUP_WIDTH_PX: i32 = 750;
const SCROLLBAR_TRACK_LOGICAL: i32 = 8;
const SCROLLBAR_GAP_LOGICAL: i32 = 3;
const SCROLLBAR_MIN_THUMB_LOGICAL: i32 = 24;
const MAX_DECODE_DIM_PX: u32 = 4096;
const MENU_CLASS_UTF16: [u16; 6] = [
    b'#' as u16,
    b'3' as u16,
    b'2' as u16,
    b'7' as u16,
    b'6' as u16,
    b'8' as u16,
];

/// Monotonic generation counter and HWND slot ensuring at most one preview
/// popup can ever be active at a time in the host process.
static ACTIVE_GENERATION: AtomicU64 = AtomicU64::new(0);
static ACTIVE_HWND: AtomicIsize = AtomicIsize::new(0);

/// Screen-space hit-test rects for the active `WH_MOUSE_LL` hook (zoom wheel, scrollbar capture, thumbnail double-click).
static HOOK_HWND: AtomicIsize = AtomicIsize::new(0);
static HOOK_SCROLL_DRAGGING: AtomicBool = AtomicBool::new(false);
static HOOK_OPEN_ON_CLICK: AtomicBool = AtomicBool::new(false);
static HOOK_CAN_PAN: AtomicBool = AtomicBool::new(false);
static HOOK_THUMB_PRESS: AtomicBool = AtomicBool::new(false);
static HOOK_HAS_LAST_CLICK: AtomicBool = AtomicBool::new(false);
static HOOK_LAST_CLICK_TIME: AtomicU32 = AtomicU32::new(0);
static HOOK_LAST_CLICK_X: AtomicI32 = AtomicI32::new(0);
static HOOK_LAST_CLICK_Y: AtomicI32 = AtomicI32::new(0);
static HOOK_THUMB_LEFT: AtomicI32 = AtomicI32::new(0);
static HOOK_THUMB_TOP: AtomicI32 = AtomicI32::new(0);
static HOOK_THUMB_RIGHT: AtomicI32 = AtomicI32::new(0);
static HOOK_THUMB_BOTTOM: AtomicI32 = AtomicI32::new(0);
static HOOK_VSCROLL_LEFT: AtomicI32 = AtomicI32::new(0);
static HOOK_VSCROLL_TOP: AtomicI32 = AtomicI32::new(0);
static HOOK_VSCROLL_RIGHT: AtomicI32 = AtomicI32::new(0);
static HOOK_VSCROLL_BOTTOM: AtomicI32 = AtomicI32::new(0);
static HOOK_HSCROLL_LEFT: AtomicI32 = AtomicI32::new(0);
static HOOK_HSCROLL_TOP: AtomicI32 = AtomicI32::new(0);
static HOOK_HSCROLL_RIGHT: AtomicI32 = AtomicI32::new(0);
static HOOK_HSCROLL_BOTTOM: AtomicI32 = AtomicI32::new(0);

#[inline]
fn store_hook_rect(
    win_rect: Option<&RECT>,
    rect: Option<RECT>,
    left: &AtomicI32,
    top: &AtomicI32,
    right: &AtomicI32,
    bottom: &AtomicI32,
) {
    if let (Some(wr), Some(r)) = (win_rect, rect) {
        left.store(wr.left + r.left, Ordering::Relaxed);
        top.store(wr.top + r.top, Ordering::Relaxed);
        right.store(wr.left + r.right, Ordering::Relaxed);
        bottom.store(wr.top + r.bottom, Ordering::Relaxed);
    } else {
        left.store(0, Ordering::Relaxed);
        top.store(0, Ordering::Relaxed);
        right.store(0, Ordering::Relaxed);
        bottom.store(0, Ordering::Relaxed);
    }
}

#[inline]
fn pt_in_hook_rect(
    x: i32,
    y: i32,
    left: &AtomicI32,
    top: &AtomicI32,
    right: &AtomicI32,
    bottom: &AtomicI32,
) -> bool {
    let l = left.load(Ordering::Relaxed);
    let r = right.load(Ordering::Relaxed);
    if r <= l {
        return false;
    }
    let t = top.load(Ordering::Relaxed);
    let b = bottom.load(Ordering::Relaxed);
    x >= l && x < r && y >= t && y < b
}

fn update_hook_rects(hwnd: HWND, state: &WindowState) {
    let mut win_rect = RECT::default();
    // SAFETY: Valid HWND and stack `RECT`.
    let wr = unsafe { GetWindowRect(hwnd, &mut win_rect) }
        .ok()
        .map(|()| win_rect);
    store_hook_rect(
        wr.as_ref(),
        state.thumb_rect,
        &HOOK_THUMB_LEFT,
        &HOOK_THUMB_TOP,
        &HOOK_THUMB_RIGHT,
        &HOOK_THUMB_BOTTOM,
    );
    store_hook_rect(
        wr.as_ref(),
        state.vscroll_rect,
        &HOOK_VSCROLL_LEFT,
        &HOOK_VSCROLL_TOP,
        &HOOK_VSCROLL_RIGHT,
        &HOOK_VSCROLL_BOTTOM,
    );
    store_hook_rect(
        wr.as_ref(),
        state.hscroll_rect,
        &HOOK_HSCROLL_LEFT,
        &HOOK_HSCROLL_TOP,
        &HOOK_HSCROLL_RIGHT,
        &HOOK_HSCROLL_BOTTOM,
    );
    HOOK_CAN_PAN.store(
        state.vscroll_rect.is_some() || state.hscroll_rect.is_some(),
        Ordering::Release,
    );
}

unsafe extern "system" fn mouse_ll_hook_proc(code: i32, wparam: WPARAM, lparam: LPARAM) -> LRESULT {
    if code >= 0 {
        let hwnd_raw = HOOK_HWND.load(Ordering::Acquire);
        if hwnd_raw != 0 {
            let msg = wparam.0 as u32;
            // SAFETY: For `WH_MOUSE_LL` with `code >= 0`, `lparam` points to `MSLLHOOKSTRUCT`.
            let info = unsafe { &*(lparam.0 as *const MSLLHOOKSTRUCT) };
            let target = Some(HWND(hwnd_raw as *mut c_void));

            match msg {
                WM_MOUSEWHEEL => {
                    if pt_in_hook_rect(
                        info.pt.x,
                        info.pt.y,
                        &HOOK_THUMB_LEFT,
                        &HOOK_THUMB_TOP,
                        &HOOK_THUMB_RIGHT,
                        &HOOK_THUMB_BOTTOM,
                    ) {
                        let delta = ((info.mouseData >> 16) as i16) as isize;
                        if delta != 0 {
                            // SAFETY: `PostMessageW` is thread-safe and non-blocking inside a hook.
                            unsafe {
                                let _ = PostMessageW(
                                    target,
                                    WM_APP_ZOOM,
                                    WPARAM(delta as usize),
                                    LPARAM(0),
                                );
                            }
                            return LRESULT(1);
                        }
                    }
                }
                WM_LBUTTONDOWN => {
                    let over_sb = pt_in_hook_rect(
                        info.pt.x,
                        info.pt.y,
                        &HOOK_VSCROLL_LEFT,
                        &HOOK_VSCROLL_TOP,
                        &HOOK_VSCROLL_RIGHT,
                        &HOOK_VSCROLL_BOTTOM,
                    ) || pt_in_hook_rect(
                        info.pt.x,
                        info.pt.y,
                        &HOOK_HSCROLL_LEFT,
                        &HOOK_HSCROLL_TOP,
                        &HOOK_HSCROLL_RIGHT,
                        &HOOK_HSCROLL_BOTTOM,
                    );
                    if over_sb {
                        HOOK_HAS_LAST_CLICK.store(false, Ordering::Release);
                        HOOK_SCROLL_DRAGGING.store(true, Ordering::Release);
                        // Consume the click so Explorer's `#32768` menu stays open!
                        // SAFETY: `PostMessageW` is thread-safe and non-blocking inside a hook.
                        unsafe {
                            let _ = PostMessageW(
                                target,
                                WM_APP_SCROLL_DOWN,
                                WPARAM(info.pt.x as isize as usize),
                                LPARAM(info.pt.y as isize),
                            );
                        }
                        return LRESULT(1);
                    }

                    let can_pan = HOOK_CAN_PAN.load(Ordering::Acquire);
                    let open_on_click = HOOK_OPEN_ON_CLICK.load(Ordering::Acquire);
                    let over_thumb = (can_pan || open_on_click)
                        && pt_in_hook_rect(
                            info.pt.x,
                            info.pt.y,
                            &HOOK_THUMB_LEFT,
                            &HOOK_THUMB_TOP,
                            &HOOK_THUMB_RIGHT,
                            &HOOK_THUMB_BOTTOM,
                        );
                    if over_thumb {
                        let is_dblclk =
                            if open_on_click && HOOK_HAS_LAST_CLICK.load(Ordering::Acquire) {
                                let prev_time = HOOK_LAST_CLICK_TIME.load(Ordering::Relaxed);
                                let prev_x = HOOK_LAST_CLICK_X.load(Ordering::Relaxed);
                                let prev_y = HOOK_LAST_CLICK_Y.load(Ordering::Relaxed);
                                let dt = info.time.wrapping_sub(prev_time);
                                // SAFETY: Simple system metric queries with no preconditions.
                                let (dbl_ms, dx_max, dy_max) = unsafe {
                                    (
                                        GetDoubleClickTime(),
                                        GetSystemMetrics(SM_CXDOUBLECLK).max(0) / 2,
                                        GetSystemMetrics(SM_CYDOUBLECLK).max(0) / 2,
                                    )
                                };
                                dt <= dbl_ms
                                    && (info.pt.x - prev_x).abs() <= dx_max
                                    && (info.pt.y - prev_y).abs() <= dy_max
                            } else {
                                false
                            };

                        if is_dblclk {
                            HOOK_HAS_LAST_CLICK.store(false, Ordering::Release);
                            HOOK_THUMB_PRESS.store(true, Ordering::Release);
                            // SAFETY: `PostMessageW` is thread-safe and non-blocking inside a hook.
                            unsafe {
                                let _ =
                                    PostMessageW(target, WM_APP_OPEN_IMAGE, WPARAM(0), LPARAM(0));
                            }
                        } else {
                            if open_on_click {
                                HOOK_LAST_CLICK_TIME.store(info.time, Ordering::Relaxed);
                                HOOK_LAST_CLICK_X.store(info.pt.x, Ordering::Relaxed);
                                HOOK_LAST_CLICK_Y.store(info.pt.y, Ordering::Relaxed);
                                HOOK_HAS_LAST_CLICK.store(true, Ordering::Release);
                            }
                            if can_pan {
                                HOOK_SCROLL_DRAGGING.store(true, Ordering::Release);
                                // SAFETY: `PostMessageW` is thread-safe and non-blocking inside a hook.
                                unsafe {
                                    let _ = PostMessageW(
                                        target,
                                        WM_APP_SCROLL_DOWN,
                                        WPARAM(info.pt.x as isize as usize),
                                        LPARAM(info.pt.y as isize),
                                    );
                                }
                            } else {
                                HOOK_THUMB_PRESS.store(true, Ordering::Release);
                            }
                        }
                        // Consume thumbnail clicks so the `#32768` menu stays open for dragging / double-clicking.
                        return LRESULT(1);
                    }

                    HOOK_HAS_LAST_CLICK.store(false, Ordering::Release);
                }
                WM_MOUSEMOVE => {
                    if HOOK_SCROLL_DRAGGING.load(Ordering::Acquire) {
                        if HOOK_HAS_LAST_CLICK.load(Ordering::Acquire) {
                            let prev_x = HOOK_LAST_CLICK_X.load(Ordering::Relaxed);
                            let prev_y = HOOK_LAST_CLICK_Y.load(Ordering::Relaxed);
                            // SAFETY: Simple system metric queries with no preconditions.
                            let (dx_max, dy_max) = unsafe {
                                (
                                    GetSystemMetrics(SM_CXDOUBLECLK).max(0) / 2,
                                    GetSystemMetrics(SM_CYDOUBLECLK).max(0) / 2,
                                )
                            };
                            if (info.pt.x - prev_x).abs() > dx_max
                                || (info.pt.y - prev_y).abs() > dy_max
                            {
                                HOOK_HAS_LAST_CLICK.store(false, Ordering::Release);
                            }
                        }
                        // SAFETY: `PostMessageW` is thread-safe and non-blocking inside a hook.
                        // Intentionally forward to `CallNextHookEx` so the OS cursor moves freely.
                        unsafe {
                            let _ = PostMessageW(
                                target,
                                WM_APP_SCROLL_MOVE,
                                WPARAM(info.pt.x as isize as usize),
                                LPARAM(info.pt.y as isize),
                            );
                        }
                    }
                }
                WM_LBUTTONUP => {
                    let was_dragging = HOOK_SCROLL_DRAGGING.swap(false, Ordering::AcqRel);
                    let was_thumb_press = HOOK_THUMB_PRESS.swap(false, Ordering::AcqRel);
                    let over_sb = pt_in_hook_rect(
                        info.pt.x,
                        info.pt.y,
                        &HOOK_VSCROLL_LEFT,
                        &HOOK_VSCROLL_TOP,
                        &HOOK_VSCROLL_RIGHT,
                        &HOOK_VSCROLL_BOTTOM,
                    ) || pt_in_hook_rect(
                        info.pt.x,
                        info.pt.y,
                        &HOOK_HSCROLL_LEFT,
                        &HOOK_HSCROLL_TOP,
                        &HOOK_HSCROLL_RIGHT,
                        &HOOK_HSCROLL_BOTTOM,
                    );
                    if was_dragging || over_sb {
                        // SAFETY: `PostMessageW` is thread-safe and non-blocking inside a hook.
                        unsafe {
                            let _ = PostMessageW(target, WM_APP_SCROLL_UP, WPARAM(0), LPARAM(0));
                        }
                        return LRESULT(1);
                    }
                    if was_thumb_press {
                        return LRESULT(1);
                    }
                }
                _ => {}
            }
        }
    }
    // SAFETY: Pass unhandled events along the hook chain.
    unsafe { CallNextHookEx(None, code, wparam, lparam) }
}

#[inline]
fn is_cancelled(stop: &AtomicBool, generation: u64) -> bool {
    stop.load(Ordering::Acquire) || ACTIVE_GENERATION.load(Ordering::Acquire) != generation
}

struct PopupConfig {
    open_on_click: bool,
    max_dim_logical: u32,
}

fn query_reg_dword(hkey: HKEY, name: PCWSTR) -> Option<u32> {
    let mut value: u32 = 0;
    let mut value_type = REG_VALUE_TYPE::default();
    let mut size: u32 = std::mem::size_of::<u32>() as u32;
    // SAFETY: Valid open registry key and properly sized output buffers.
    let status = unsafe {
        RegQueryValueExW(
            hkey,
            name,
            None,
            Some(&mut value_type),
            Some(&mut value as *mut u32 as *mut u8),
            Some(&mut size),
        )
    };
    if status.is_ok() && value_type == REG_DWORD && size == std::mem::size_of::<u32>() as u32 {
        Some(value)
    } else {
        None
    }
}

/// Reads `OpenOnClick` and `PreviewSize` from a single `HKCU\Software\PikaPikaView` handle.
fn read_popup_config() -> PopupConfig {
    let mut hkey = HKEY::default();
    // SAFETY: Static NUL-terminated subkey literal; closed before returning.
    let opened = unsafe {
        RegOpenKeyExW(
            HKEY_CURRENT_USER,
            w!(r"Software\PikaPikaView"),
            None,
            KEY_READ,
            &mut hkey,
        )
    };
    if opened.is_err() {
        return PopupConfig {
            open_on_click: true,
            max_dim_logical: MAX_PREVIEW_DIM,
        };
    }

    let open_on_click = query_reg_dword(hkey, w!("OpenOnClick")).is_none_or(|v| v != 0);
    let max_dim_logical = match query_reg_dword(hkey, w!("PreviewSize")) {
        Some(v) if v > 0 => v.clamp(MIN_PREVIEW_DIM_LOGICAL, MAX_CONFIG_PREVIEW_DIM_LOGICAL),
        _ => MAX_PREVIEW_DIM,
    };

    // SAFETY: Closes the key opened above.
    unsafe {
        let _ = RegCloseKey(hkey);
    }

    PopupConfig {
        open_on_click,
        max_dim_logical,
    }
}

/// Cached GDI brushes and fonts owned for the lifetime of a popup window.
struct PaintResources {
    palette: Palette,
    bg_brush: HBRUSH,
    border_brush: HBRUSH,
    thumb_brush: HBRUSH,
    font_primary: HFONT,
    font_secondary: HFONT,
}

impl PaintResources {
    fn new(palette: Palette, dpi: u32) -> Self {
        let primary_h = scale_for_dpi(12, dpi);
        let secondary_h = scale_for_dpi(11, dpi);
        // SAFETY: Standard GDI solid brush and font creation; all handles freed in `Drop`.
        unsafe {
            let bg_brush = CreateSolidBrush(COLORREF(palette.bg));
            let border_brush = CreateSolidBrush(COLORREF(palette.border));
            let thumb_brush = CreateSolidBrush(COLORREF(palette.text_secondary));
            let font_primary = CreateFontW(
                -primary_h,
                0,
                0,
                0,
                FW_SEMIBOLD.0 as i32,
                0,
                0,
                0,
                DEFAULT_CHARSET,
                OUT_DEFAULT_PRECIS,
                CLIP_DEFAULT_PRECIS,
                DEFAULT_QUALITY,
                FF_DONTCARE.0 as u32,
                w!("Segoe UI"),
            );
            let font_secondary = CreateFontW(
                -secondary_h,
                0,
                0,
                0,
                FW_NORMAL.0 as i32,
                0,
                0,
                0,
                DEFAULT_CHARSET,
                OUT_DEFAULT_PRECIS,
                CLIP_DEFAULT_PRECIS,
                DEFAULT_QUALITY,
                FF_DONTCARE.0 as u32,
                w!("Segoe UI"),
            );
            Self {
                palette,
                bg_brush,
                border_brush,
                thumb_brush,
                font_primary,
                font_secondary,
            }
        }
    }
}

impl Drop for PaintResources {
    fn drop(&mut self) {
        // SAFETY: Each non-null handle was created in `PaintResources::new`.
        unsafe {
            if !self.bg_brush.0.is_null() {
                let _ = DeleteObject(HGDIOBJ(self.bg_brush.0));
            }
            if !self.border_brush.0.is_null() {
                let _ = DeleteObject(HGDIOBJ(self.border_brush.0));
            }
            if !self.thumb_brush.0.is_null() {
                let _ = DeleteObject(HGDIOBJ(self.thumb_brush.0));
            }
            if !self.font_primary.0.is_null() {
                let _ = DeleteObject(HGDIOBJ(self.font_primary.0));
            }
            if !self.font_secondary.0.is_null() {
                let _ = DeleteObject(HGDIOBJ(self.font_secondary.0));
            }
        }
    }
}

/// Cached viewport-sized DIB holding the high-quality resampled crop for the current zoom/pan.
struct ViewportCache {
    hbitmap: HBITMAP,
    bits: *mut u8,
    w: i32,
    h: i32,
    src_bmp_w: i32,
    src_bmp_h: i32,
    src_x_bits: u64,
    src_y_bits: u64,
    src_w_bits: u64,
    src_h_bits: u64,
}

impl Default for ViewportCache {
    fn default() -> Self {
        Self {
            hbitmap: HBITMAP::default(),
            bits: ptr::null_mut(),
            w: 0,
            h: 0,
            src_bmp_w: 0,
            src_bmp_h: 0,
            src_x_bits: 0,
            src_y_bits: 0,
            src_w_bits: 0,
            src_h_bits: 0,
        }
    }
}

impl ViewportCache {
    fn invalidate(&mut self) {
        self.src_bmp_w = 0;
    }

    fn ensure_resampled(
        &mut self,
        src_bits: *const u8,
        src_w: i32,
        src_h: i32,
        crop: ViewportRect,
        dst_w: i32,
        dst_h: i32,
    ) -> Option<HBITMAP> {
        if src_bits.is_null() || src_w <= 0 || src_h <= 0 || dst_w <= 0 || dst_h <= 0 {
            return None;
        }
        let sx_b = crop.x.to_bits();
        let sy_b = crop.y.to_bits();
        let sw_b = crop.w.to_bits();
        let sh_b = crop.h.to_bits();

        if !self.hbitmap.0.is_null()
            && self.w == dst_w
            && self.h == dst_h
            && self.src_bmp_w == src_w
            && self.src_bmp_h == src_h
            && self.src_x_bits == sx_b
            && self.src_y_bits == sy_b
            && self.src_w_bits == sw_b
            && self.src_h_bits == sh_b
        {
            return Some(self.hbitmap);
        }

        if self.hbitmap.0.is_null() || self.w != dst_w || self.h != dst_h {
            if !self.hbitmap.0.is_null() {
                // SAFETY: Releases the previous viewport cache DIB owned by this popup.
                unsafe {
                    let _ = DeleteObject(HGDIOBJ(self.hbitmap.0));
                }
                self.hbitmap = HBITMAP::default();
                self.bits = ptr::null_mut();
                self.w = 0;
                self.h = 0;
            }
            let (bmp, bits) = wic::create_dib_section(dst_w as u32, dst_h as u32)?;
            self.hbitmap = bmp;
            self.bits = bits;
            self.w = dst_w;
            self.h = dst_h;
        }

        let src_len = (src_w as usize)
            .checked_mul(src_h as usize)?
            .checked_mul(4)?;
        let dst_len = (dst_w as usize)
            .checked_mul(dst_h as usize)?
            .checked_mul(4)?;

        // SAFETY: `src_bits` backs the live `bmp_w × bmp_h` DIBSection and `self.bits`
        // backs the live `dst_w × dst_h` DIBSection. Both remain valid on this UI thread.
        let src_slice = unsafe { std::slice::from_raw_parts(src_bits, src_len) };
        let dst_slice = unsafe { std::slice::from_raw_parts_mut(self.bits, dst_len) };

        if !resample_pbgra_viewport(
            src_slice,
            (src_w as usize, src_h as usize),
            crop,
            dst_slice,
            (dst_w as usize, dst_h as usize),
        ) {
            return None;
        }

        self.src_bmp_w = src_w;
        self.src_bmp_h = src_h;
        self.src_x_bits = sx_b;
        self.src_y_bits = sy_b;
        self.src_w_bits = sw_b;
        self.src_h_bits = sh_b;
        Some(self.hbitmap)
    }
}

impl Drop for ViewportCache {
    fn drop(&mut self) {
        if !self.hbitmap.0.is_null() {
            // SAFETY: `hbitmap` was created by `wic::create_dib_section`.
            unsafe {
                let _ = DeleteObject(HGDIOBJ(self.hbitmap.0));
            }
            self.hbitmap.0 = ptr::null_mut();
            self.bits = ptr::null_mut();
        }
    }
}

enum PopupContent {
    Ready {
        hbitmap: HBITMAP,
        dib_bits: *mut u8,
        viewport_cache: ViewportCache,
        orig_w: u32,
        orig_h: u32,
        bmp_w: i32,
        bmp_h: i32,
        base_thumb_w: i32,
        base_thumb_h: i32,
        thumb_w: i32,
        thumb_h: i32,
        file_size: u64,
        format: ImageFormat,
        decode_ms: f64,
    },
    Failed(String),
}

impl Drop for PopupContent {
    fn drop(&mut self) {
        if let Self::Ready {
            hbitmap, dib_bits, ..
        } = self
            && !hbitmap.0.is_null()
        {
            // SAFETY: `hbitmap` was created by `wic::bgra_to_dib`.
            unsafe {
                let _ = DeleteObject(HGDIOBJ(hbitmap.0));
            }
            hbitmap.0 = ptr::null_mut();
            *dib_bits = ptr::null_mut();
        }
    }
}

#[derive(Clone, Copy)]
enum ScrollDrag {
    Vertical {
        grab_offset: i32,
    },
    Horizontal {
        grab_offset: i32,
    },
    Pan {
        start_x: i32,
        start_y: i32,
        start_scroll_x: i32,
        start_scroll_y: i32,
    },
}

struct WindowState {
    path: PathBuf,
    content: PopupContent,
    paint: PaintResources,
    dpi: u32,
    win_w: i32,
    win_h: i32,
    view_w: i32,
    view_h: i32,
    scroll_x: i32,
    scroll_y: i32,
    vscroll_rect: Option<RECT>,
    hscroll_rect: Option<RECT>,
    vscroll_thumb: Option<RECT>,
    hscroll_thumb: Option<RECT>,
    drag: Option<ScrollDrag>,
    zoom: f64,
    thumb_rect: Option<RECT>,
    open_on_click: bool,
    opened: bool,
    last_menu_rect: RECT,
    stop: Arc<AtomicBool>,
    generation: u64,
    menu_hwnd: HWND,
}

fn client_cursor_pos(hwnd: HWND) -> Option<(i32, i32)> {
    let mut win_rect = RECT::default();
    let mut pt = POINT::default();
    // SAFETY: Standard Win32 screen-coordinate queries into stack structs.
    let ok = unsafe { GetWindowRect(hwnd, &mut win_rect).is_ok() && GetCursorPos(&mut pt).is_ok() };
    if ok {
        Some((pt.x - win_rect.left, pt.y - win_rect.top))
    } else {
        None
    }
}

#[inline]
fn pt_in_rect(x: i32, y: i32, r: RECT) -> bool {
    x >= r.left && x < r.right && y >= r.top && y < r.bottom
}

fn point_in_thumb_screen(hwnd: HWND, thumb_rect: Option<RECT>) -> bool {
    let (Some(r), Some((sx, sy))) = (thumb_rect, client_cursor_pos(hwnd)) else {
        return false;
    };
    pt_in_rect(sx, sy, r)
}

fn thumb_span_and_pos(
    track_start: i32,
    track_len: i32,
    view_len: i32,
    content_len: i32,
    scroll: i32,
    min_thumb: i32,
) -> (i32, i32) {
    if track_len <= 0 || content_len <= view_len || view_len <= 0 {
        return (track_start, track_len.max(0));
    }
    let ratio = view_len as f64 / content_len as f64;
    let thumb_len =
        ((track_len as f64 * ratio).round() as i32).clamp(min_thumb.min(track_len), track_len);
    let max_scroll = (content_len - view_len).max(1);
    let travel = (track_len - thumb_len).max(0);
    let pos = track_start
        + ((scroll.clamp(0, max_scroll) as f64 * travel as f64) / max_scroll as f64).round() as i32;
    (pos, thumb_len)
}

fn update_scrollbar_thumbs(state: &mut WindowState) {
    let PopupContent::Ready {
        thumb_w, thumb_h, ..
    } = &state.content
    else {
        state.vscroll_thumb = None;
        state.hscroll_thumb = None;
        return;
    };
    let min_thumb = scale_for_dpi(SCROLLBAR_MIN_THUMB_LOGICAL, state.dpi);
    state.vscroll_thumb = state.vscroll_rect.map(|tr| {
        let (pos, len) = thumb_span_and_pos(
            tr.top,
            tr.bottom - tr.top,
            state.view_h,
            *thumb_h,
            state.scroll_y,
            min_thumb,
        );
        RECT {
            left: tr.left,
            top: pos,
            right: tr.right,
            bottom: pos + len,
        }
    });
    state.hscroll_thumb = state.hscroll_rect.map(|tr| {
        let (pos, len) = thumb_span_and_pos(
            tr.left,
            tr.right - tr.left,
            state.view_w,
            *thumb_w,
            state.scroll_x,
            min_thumb,
        );
        RECT {
            left: pos,
            top: tr.top,
            right: pos + len,
            bottom: tr.bottom,
        }
    });
}

fn apply_scroll_drag(hwnd: HWND, state: &mut WindowState, cx: i32, cy: i32) {
    let (scaled_w, scaled_h) = match &state.content {
        PopupContent::Ready {
            thumb_w, thumb_h, ..
        } => (*thumb_w, *thumb_h),
        PopupContent::Failed(_) => return,
    };

    let Some(drag) = state.drag else {
        return;
    };

    let mut changed = false;
    match drag {
        ScrollDrag::Vertical { grab_offset } => {
            if let (Some(tr), Some(th)) = (state.vscroll_rect, state.vscroll_thumb) {
                let max_scroll = (scaled_h - state.view_h).max(0);
                let travel = ((tr.bottom - tr.top) - (th.bottom - th.top)).max(1);
                let pos = (cy - grab_offset - tr.top).clamp(0, travel);
                let next_y = ((pos as f64 * max_scroll as f64) / travel as f64).round() as i32;
                if next_y != state.scroll_y {
                    state.scroll_y = next_y;
                    changed = true;
                }
            }
        }
        ScrollDrag::Horizontal { grab_offset } => {
            if let (Some(tr), Some(th)) = (state.hscroll_rect, state.hscroll_thumb) {
                let max_scroll = (scaled_w - state.view_w).max(0);
                let travel = ((tr.right - tr.left) - (th.right - th.left)).max(1);
                let pos = (cx - grab_offset - tr.left).clamp(0, travel);
                let next_x = ((pos as f64 * max_scroll as f64) / travel as f64).round() as i32;
                if next_x != state.scroll_x {
                    state.scroll_x = next_x;
                    changed = true;
                }
            }
        }
        ScrollDrag::Pan {
            start_x,
            start_y,
            start_scroll_x,
            start_scroll_y,
        } => {
            let max_scroll_x = (scaled_w - state.view_w).max(0);
            let max_scroll_y = (scaled_h - state.view_h).max(0);
            let next_x = (start_scroll_x - (cx - start_x)).clamp(0, max_scroll_x);
            let next_y = (start_scroll_y - (cy - start_y)).clamp(0, max_scroll_y);
            if next_x != state.scroll_x {
                state.scroll_x = next_x;
                changed = true;
            }
            if next_y != state.scroll_y {
                state.scroll_y = next_y;
                changed = true;
            }
        }
    }

    if changed {
        update_scrollbar_thumbs(state);
        unsafe {
            let _ = InvalidateRect(Some(hwnd), None, false);
        }
    }
}

fn trigger_open_once(hwnd: HWND, state: &mut WindowState) {
    if state.opened {
        return;
    }
    state.opened = true;
    open_with_default_viewer(&state.path);
    unsafe {
        let _ = PostMessageW(Some(hwnd), WM_CLOSE, WPARAM(0), LPARAM(0));
    }
}

fn open_with_default_viewer(path: &std::path::Path) {
    let file = path_to_wide_null(path);
    // SAFETY: Valid NUL-terminated UTF-16 buffer for the duration of the call.
    // Using a NULL verb lets Windows invoke the user's default association (Photos, etc.).
    // Runs on the popup's worker thread so Explorer's UI thread never blocks.
    unsafe {
        let _ = ShellExecuteW(
            None,
            PCWSTR::null(),
            PCWSTR(file.as_ptr()),
            PCWSTR::null(),
            PCWSTR::null(),
            SW_SHOWNORMAL,
        );
    }
}

/// Non-blocking RAII handle for a companion preview popup thread.
pub struct PopupHandle;

impl PopupHandle {
    /// Closes any currently active preview popup immediately.
    pub fn dismiss_active() {
        ACTIVE_GENERATION.fetch_add(1, Ordering::AcqRel);
        let prev_raw = ACTIVE_HWND.swap(0, Ordering::AcqRel);
        if prev_raw != 0 {
            // SAFETY: Posting `WM_CLOSE` is thread-safe and non-blocking.
            unsafe {
                let _ = PostMessageW(
                    Some(HWND(prev_raw as *mut c_void)),
                    WM_CLOSE,
                    WPARAM(0),
                    LPARAM(0),
                );
            }
        }
    }

    /// Spawns a self-managing popup thread without tying its lifetime to the
    /// COM `IContextMenu` object (which Explorer drops immediately when
    /// `QueryContextMenu` adds 0 menu items). The thread waits for an active
    /// `#32768` menu window on `explorer_thread_id`, docks beside it, and
    /// exits automatically when the menu closes or a newer popup supersedes it.
    pub fn spawn_detached(path: PathBuf, explorer_thread_id: u32, dpi: u32) {
        let generation = ACTIVE_GENERATION.fetch_add(1, Ordering::AcqRel) + 1;
        let prev_raw = ACTIVE_HWND.swap(0, Ordering::AcqRel);
        if prev_raw != 0 {
            // SAFETY: Posting `WM_CLOSE` is thread-safe and non-blocking.
            unsafe {
                let _ = PostMessageW(
                    Some(HWND(prev_raw as *mut c_void)),
                    WM_CLOSE,
                    WPARAM(0),
                    LPARAM(0),
                );
            }
        }

        let stop = Arc::new(AtomicBool::new(false));
        let hwnd_raw = Arc::new(AtomicIsize::new(0));

        let stop_bg = Arc::clone(&stop);
        let hwnd_bg = Arc::clone(&hwnd_raw);

        // Hold a DLL lock reference until the worker thread exits so Explorer
        // cannot unload our DLL while the popup thread is still executing.
        lock_dll();
        let spawned = std::thread::Builder::new()
            .name("pikapikaview-popup".to_string())
            .spawn(move || {
                run_popup_thread(path, explorer_thread_id, dpi, generation, stop_bg, hwnd_bg);
                unlock_dll();
            });

        if spawned.is_err() {
            unlock_dll();
        }
    }
}

unsafe extern "system" fn enum_menu_window_proc(hwnd: HWND, lparam: LPARAM) -> BOOL {
    // SAFETY: Caller guarantees `lparam` points to `Option<HWND>`.
    if unsafe { !IsWindowVisible(hwnd).as_bool() } {
        return BOOL(1);
    }
    let mut class_buf = [0u16; 16];
    let len = unsafe { GetClassNameW(hwnd, &mut class_buf) } as usize;
    if len == MENU_CLASS_UTF16.len() && class_buf[..len] == MENU_CLASS_UTF16 {
        let mut rect = RECT::default();
        if unsafe { GetWindowRect(hwnd, &mut rect) }.is_ok()
            && rect.right > rect.left
            && rect.bottom > rect.top
        {
            unsafe {
                *(lparam.0 as *mut Option<HWND>) = Some(hwnd);
            }
            return BOOL(0); // stop enumerating
        }
    }
    BOOL(1)
}

fn find_menu_window(thread_id: u32) -> Option<HWND> {
    let mut found: Option<HWND> = None;
    // SAFETY: `found` outlives the synchronous `EnumThreadWindows` call.
    unsafe {
        let _ = EnumThreadWindows(
            thread_id,
            Some(enum_menu_window_proc),
            LPARAM(&mut found as *mut Option<HWND> as isize),
        );
    }
    found
}

fn monitor_work_area(menu_rect: &RECT) -> RECT {
    // SAFETY: Valid rect reference and stack `MONITORINFO`.
    let monitor = unsafe { MonitorFromRect(menu_rect, MONITOR_DEFAULTTONEAREST) };
    let mut mi = MONITORINFO {
        cbSize: std::mem::size_of::<MONITORINFO>() as u32,
        ..Default::default()
    };
    if unsafe { GetMonitorInfoW(monitor, &mut mi).as_bool() } {
        mi.rcWork
    } else {
        RECT {
            left: 0,
            top: 0,
            right: 1920,
            bottom: 1080,
        }
    }
}

fn compute_popup_rect_from_rect(menu_rect: &RECT, win_w: i32, win_h: i32, dpi: u32) -> (i32, i32) {
    let gap = scale_for_dpi(GAP_TO_MENU_LOGICAL, dpi);
    let work = monitor_work_area(menu_rect);

    let x = if menu_rect.right + gap + win_w <= work.right {
        menu_rect.right + gap
    } else if menu_rect.left - gap - win_w >= work.left {
        menu_rect.left - gap - win_w
    } else {
        (work.right - win_w).max(work.left)
    };

    let max_y = (work.bottom - win_h).max(work.top);
    let y = menu_rect.top.clamp(work.top, max_y);
    (x, y)
}

fn apply_zoom(hwnd: HWND, state: &mut WindowState, wheel_delta: i32) {
    let (orig_w, orig_h, bmp_w, bmp_h, base_thumb_w, base_thumb_h, old_scaled_w, old_scaled_h) =
        match &state.content {
            PopupContent::Ready {
                orig_w,
                orig_h,
                bmp_w,
                bmp_h,
                base_thumb_w,
                base_thumb_h,
                thumb_w,
                thumb_h,
                ..
            } => (
                *orig_w,
                *orig_h,
                *bmp_w,
                *bmp_h,
                *base_thumb_w,
                *base_thumb_h,
                *thumb_w,
                *thumb_h,
            ),
            PopupContent::Failed(_) => return,
        };

    if base_thumb_w <= 0 || base_thumb_h <= 0 {
        return;
    }

    let steps = wheel_delta as f64 / WHEEL_DELTA as f64;
    let mut next_zoom = (state.zoom * ZOOM_STEP.powf(steps)).clamp(MIN_ZOOM, MAX_ZOOM);
    if (next_zoom - MIN_ZOOM).abs() < 0.02 {
        next_zoom = MIN_ZOOM;
    }

    let new_scaled_w = (base_thumb_w as f64 * next_zoom).round().max(1.0) as i32;
    let new_scaled_h = (base_thumb_h as f64 * next_zoom).round().max(1.0) as i32;
    if new_scaled_w == old_scaled_w && new_scaled_h == old_scaled_h {
        state.zoom = next_zoom;
        return;
    }

    // Preserve the viewport's normalized center point when zooming.
    let center_u = if old_scaled_w > 0 {
        (state.scroll_x as f64 + state.view_w as f64 * 0.5) / old_scaled_w as f64
    } else {
        0.5
    };
    let center_v = if old_scaled_h > 0 {
        (state.scroll_y as f64 + state.view_h as f64 * 0.5) / old_scaled_h as f64
    } else {
        0.5
    };

    // Re-decode at higher resolution when zooming past the cached bitmap so details stay crisp.
    let max_native = orig_w.max(orig_h).min(MAX_DECODE_DIM_PX);
    let needs_higher_res = (new_scaled_w > bmp_w || new_scaled_h > bmp_h)
        && ((bmp_w as u32) < max_native && (bmp_h as u32) < max_native);
    let redecoded = if needs_higher_res {
        let target_max = (new_scaled_w.max(new_scaled_h) as u32).min(max_native);
        wic::decode_thumbnail(&state.path, target_max)
            .ok()
            .and_then(|thumb| {
                let (bmp, bits) = wic::bgra_to_dib(thumb.thumb_w, thumb.thumb_h, &thumb.bgra)?;
                Some((
                    bmp,
                    bits,
                    thumb.thumb_w as i32,
                    thumb.thumb_h as i32,
                    thumb.decode_ms,
                ))
            })
    } else {
        None
    };

    if let PopupContent::Ready {
        hbitmap,
        dib_bits,
        viewport_cache,
        bmp_w,
        bmp_h,
        thumb_w,
        thumb_h,
        decode_ms,
        ..
    } = &mut state.content
    {
        if let Some((new_bmp, new_bits, new_bw, new_bh, new_ms)) = redecoded {
            if !hbitmap.0.is_null() {
                // SAFETY: Replaces the old DIB owned by this popup.
                unsafe {
                    let _ = DeleteObject(HGDIOBJ(hbitmap.0));
                }
            }
            *hbitmap = new_bmp;
            *dib_bits = new_bits;
            *bmp_w = new_bw;
            *bmp_h = new_bh;
            *decode_ms = new_ms;
            viewport_cache.invalidate();
        }
        *thumb_w = new_scaled_w;
        *thumb_h = new_scaled_h;
    }

    let pad = scale_for_dpi(PADDING_LOGICAL, state.dpi);
    let gap = scale_for_dpi(INFO_GAP_LOGICAL, state.dpi);
    let info_h = scale_for_dpi(INFO_HEIGHT_LOGICAL, state.dpi);
    let min_w = scale_for_dpi(MIN_PANEL_WIDTH_LOGICAL, state.dpi);
    let margin = scale_for_dpi(WORK_AREA_MARGIN_LOGICAL, state.dpi);
    let sb_track = scale_for_dpi(SCROLLBAR_TRACK_LOGICAL, state.dpi);
    let sb_gap = scale_for_dpi(SCROLLBAR_GAP_LOGICAL, state.dpi);
    let sb_reserve = sb_track + sb_gap;

    let work = monitor_work_area(&state.last_menu_rect);
    let max_popup_h = ((work.bottom - work.top) / 2).max(base_thumb_h + pad * 2 + gap + info_h);
    let max_popup_w = ((work.right - work.left) - margin).min(MAX_POPUP_WIDTH_PX);
    let max_inner_w = (max_popup_w - pad * 2).max(1);
    let max_inner_h = (max_popup_h - pad * 2 - gap - info_h).max(base_thumb_h);

    let mut need_h = new_scaled_w > max_inner_w;
    let mut need_v = new_scaled_h > max_inner_h;
    // Account for scrollbar thickness reducing the opposing viewport dimension.
    for _ in 0..2 {
        let avail_w = max_inner_w - if need_v { sb_reserve } else { 0 };
        let avail_h = max_inner_h - if need_h { sb_reserve } else { 0 };
        need_h = new_scaled_w > avail_w;
        need_v = new_scaled_h > avail_h;
    }

    let avail_w = (max_inner_w - if need_v { sb_reserve } else { 0 }).max(1);
    let avail_h = (max_inner_h - if need_h { sb_reserve } else { 0 }).max(1);
    let view_w = new_scaled_w.min(avail_w);
    let view_h = new_scaled_h.min(avail_h);

    let sb_v = if need_v { sb_reserve } else { 0 };
    let sb_h = if need_h { sb_reserve } else { 0 };
    let win_w = (view_w + sb_v + pad * 2).max(min_w).min(MAX_POPUP_WIDTH_PX);
    let win_h = view_h + sb_h + pad * 2 + gap + info_h;
    let thumb_x = ((win_w - (view_w + sb_v)) / 2).max(pad);
    let thumb_y = pad;

    let max_scroll_x = (new_scaled_w - view_w).max(0);
    let max_scroll_y = (new_scaled_h - view_h).max(0);
    state.scroll_x = (center_u * new_scaled_w as f64 - view_w as f64 * 0.5)
        .round()
        .clamp(0.0, max_scroll_x as f64) as i32;
    state.scroll_y = (center_v * new_scaled_h as f64 - view_h as f64 * 0.5)
        .round()
        .clamp(0.0, max_scroll_y as f64) as i32;

    state.zoom = next_zoom;
    state.win_w = win_w;
    state.win_h = win_h;
    state.view_w = view_w;
    state.view_h = view_h;
    state.thumb_rect = Some(RECT {
        left: thumb_x,
        top: thumb_y,
        right: thumb_x + view_w,
        bottom: thumb_y + view_h,
    });
    state.vscroll_rect = if need_v {
        Some(RECT {
            left: thumb_x + view_w + sb_gap,
            top: thumb_y,
            right: thumb_x + view_w + sb_gap + sb_track,
            bottom: thumb_y + view_h,
        })
    } else {
        None
    };
    state.hscroll_rect = if need_h {
        Some(RECT {
            left: thumb_x,
            top: thumb_y + view_h + sb_gap,
            right: thumb_x + view_w,
            bottom: thumb_y + view_h + sb_gap + sb_track,
        })
    } else {
        None
    };
    update_scrollbar_thumbs(state);

    if let Some(latest_rect) = read_menu_rect(state.menu_hwnd) {
        state.last_menu_rect = latest_rect;
    }
    let (x, y) = compute_popup_rect_from_rect(&state.last_menu_rect, win_w, win_h, state.dpi);
    // SAFETY: Standard resize/reposition and repaint of the popup window on its owning thread.
    unsafe {
        let _ = SetWindowPos(hwnd, Some(HWND_TOPMOST), x, y, win_w, win_h, SWP_NOACTIVATE);
    }
    update_hook_rects(hwnd, state);
    unsafe {
        let _ = InvalidateRect(Some(hwnd), None, false);
    }
}

fn read_menu_rect(menu_hwnd: HWND) -> Option<RECT> {
    let mut rect = RECT::default();
    // SAFETY: Valid HWND returned by `EnumThreadWindows`.
    unsafe { GetWindowRect(menu_hwnd, &mut rect).ok()? };
    if rect.right > rect.left && rect.bottom > rect.top {
        Some(rect)
    } else {
        None
    }
}

unsafe fn draw_label(
    hdc: HDC,
    rect: &mut RECT,
    text: &str,
    color: u32,
    font: HFONT,
    flags: windows::Win32::Graphics::Gdi::DRAW_TEXT_FORMAT,
) {
    let mut wide: Vec<u16> = text.encode_utf16().collect();
    // SAFETY: Caller supplies valid `hdc`, `rect`, and cached `font`.
    unsafe {
        let prev_font = if !font.0.is_null() {
            SelectObject(hdc, HGDIOBJ(font.0))
        } else {
            HGDIOBJ::default()
        };
        let _ = SetBkMode(hdc, TRANSPARENT);
        let _ = SetTextColor(hdc, COLORREF(color));
        let _ = DrawTextW(hdc, &mut wide, rect, flags);
        if !prev_font.0.is_null() {
            let _ = SelectObject(hdc, prev_font);
        }
    }
}

unsafe extern "system" fn popup_wnd_proc(
    hwnd: HWND,
    msg: u32,
    wparam: WPARAM,
    lparam: LPARAM,
) -> LRESULT {
    match msg {
        WM_CREATE => {
            // SAFETY: `lparam` points to `CREATESTRUCTW` containing our `WindowState` pointer.
            let cs = unsafe { &*(lparam.0 as *const CREATESTRUCTW) };
            unsafe {
                SetWindowLongPtrW(hwnd, GWLP_USERDATA, cs.lpCreateParams as isize);
                let _ = SetTimer(Some(hwnd), WATCH_TIMER_ID, WATCH_INTERVAL_MS, None);
            }
            LRESULT(0)
        }
        WM_TIMER if wparam.0 == WATCH_TIMER_ID => {
            let state_ptr = unsafe { GetWindowLongPtrW(hwnd, GWLP_USERDATA) } as *mut WindowState;
            if !state_ptr.is_null() {
                let state = unsafe { &mut *state_ptr };
                let menu_gone = unsafe {
                    !IsWindow(Some(state.menu_hwnd)).as_bool()
                        || !IsWindowVisible(state.menu_hwnd).as_bool()
                };
                if is_cancelled(&state.stop, state.generation) || menu_gone {
                    unsafe {
                        let _ = PostMessageW(Some(hwnd), WM_CLOSE, WPARAM(0), LPARAM(0));
                    }
                } else if let Some(menu_rect) = read_menu_rect(state.menu_hwnd)
                    && menu_rect != state.last_menu_rect
                {
                    state.last_menu_rect = menu_rect;
                    let (x, y) = compute_popup_rect_from_rect(
                        &menu_rect,
                        state.win_w,
                        state.win_h,
                        state.dpi,
                    );
                    unsafe {
                        let _ = SetWindowPos(
                            hwnd,
                            Some(HWND_TOPMOST),
                            x,
                            y,
                            0,
                            0,
                            SWP_NOSIZE | SWP_NOACTIVATE,
                        );
                    }
                    update_hook_rects(hwnd, state);
                }
            }
            LRESULT(0)
        }
        WM_ERASEBKGND => LRESULT(1),
        WM_APP_ZOOM => {
            let delta = wparam.0 as isize as i32;
            let state_ptr = unsafe { GetWindowLongPtrW(hwnd, GWLP_USERDATA) } as *mut WindowState;
            if !state_ptr.is_null() && delta != 0 {
                let state = unsafe { &mut *state_ptr };
                apply_zoom(hwnd, state, delta);
            }
            LRESULT(0)
        }
        WM_APP_SCROLL_DOWN => {
            let state_ptr = unsafe { GetWindowLongPtrW(hwnd, GWLP_USERDATA) } as *mut WindowState;
            if !state_ptr.is_null() {
                let state = unsafe { &mut *state_ptr };
                let sx = wparam.0 as isize as i32;
                let sy = lparam.0 as i32;
                let mut win_rect = RECT::default();
                if unsafe { GetWindowRect(hwnd, &mut win_rect) }.is_ok() {
                    let cx = sx - win_rect.left;
                    let cy = sy - win_rect.top;
                    if let Some(vr) = state.vscroll_rect
                        && pt_in_rect(cx, cy, vr)
                    {
                        let thumb = state.vscroll_thumb.unwrap_or(vr);
                        let grab = if pt_in_rect(cx, cy, thumb) {
                            cy - thumb.top
                        } else {
                            (thumb.bottom - thumb.top) / 2
                        };
                        state.drag = Some(ScrollDrag::Vertical { grab_offset: grab });
                        apply_scroll_drag(hwnd, state, cx, cy);
                    } else if let Some(hr) = state.hscroll_rect
                        && pt_in_rect(cx, cy, hr)
                    {
                        let thumb = state.hscroll_thumb.unwrap_or(hr);
                        let grab = if pt_in_rect(cx, cy, thumb) {
                            cx - thumb.left
                        } else {
                            (thumb.right - thumb.left) / 2
                        };
                        state.drag = Some(ScrollDrag::Horizontal { grab_offset: grab });
                        apply_scroll_drag(hwnd, state, cx, cy);
                    } else if (state.vscroll_rect.is_some() || state.hscroll_rect.is_some())
                        && let Some(tr) = state.thumb_rect
                        && pt_in_rect(cx, cy, tr)
                    {
                        state.drag = Some(ScrollDrag::Pan {
                            start_x: cx,
                            start_y: cy,
                            start_scroll_x: state.scroll_x,
                            start_scroll_y: state.scroll_y,
                        });
                    }
                }
            }
            LRESULT(0)
        }
        WM_APP_SCROLL_MOVE => {
            let state_ptr = unsafe { GetWindowLongPtrW(hwnd, GWLP_USERDATA) } as *mut WindowState;
            if !state_ptr.is_null() {
                let state = unsafe { &mut *state_ptr };
                if state.drag.is_some() {
                    let sx = wparam.0 as isize as i32;
                    let sy = lparam.0 as i32;
                    let mut win_rect = RECT::default();
                    if unsafe { GetWindowRect(hwnd, &mut win_rect) }.is_ok() {
                        apply_scroll_drag(hwnd, state, sx - win_rect.left, sy - win_rect.top);
                    }
                }
            }
            LRESULT(0)
        }
        WM_APP_SCROLL_UP => {
            let state_ptr = unsafe { GetWindowLongPtrW(hwnd, GWLP_USERDATA) } as *mut WindowState;
            if !state_ptr.is_null() {
                let state = unsafe { &mut *state_ptr };
                state.drag = None;
            }
            HOOK_SCROLL_DRAGGING.store(false, Ordering::Release);
            LRESULT(0)
        }
        WM_APP_OPEN_IMAGE => {
            let state_ptr = unsafe { GetWindowLongPtrW(hwnd, GWLP_USERDATA) } as *mut WindowState;
            if !state_ptr.is_null() {
                let state = unsafe { &mut *state_ptr };
                if state.open_on_click {
                    trigger_open_once(hwnd, state);
                }
            }
            LRESULT(0)
        }
        WM_MOUSEWHEEL => {
            let delta = ((wparam.0 >> 16) as i16) as i32;
            let state_ptr = unsafe { GetWindowLongPtrW(hwnd, GWLP_USERDATA) } as *mut WindowState;
            if !state_ptr.is_null() && delta != 0 {
                let state = unsafe { &mut *state_ptr };
                if point_in_thumb_screen(hwnd, state.thumb_rect) {
                    apply_zoom(hwnd, state, delta);
                }
            }
            LRESULT(0)
        }
        WM_PAINT => {
            let mut ps = PAINTSTRUCT::default();
            // SAFETY: Balanced with `EndPaint` at the end of this arm.
            let screen_hdc = unsafe { BeginPaint(hwnd, &mut ps) };
            if screen_hdc.0.is_null() {
                return LRESULT(0);
            }

            let state_ptr = unsafe { GetWindowLongPtrW(hwnd, GWLP_USERDATA) } as *mut WindowState;
            if !state_ptr.is_null() {
                let state = unsafe { &mut *state_ptr };
                let paint = &state.paint;
                let mut client = RECT::default();
                let _ = unsafe { GetClientRect(hwnd, &mut client) };
                let buf_w = (client.right - client.left).max(0);
                let buf_h = (client.bottom - client.top).max(0);

                // Render the entire frame off-screen and present via a single BitBlt
                // to eliminate flicker while zooming or dragging scrollbars.
                let (back_dc, back_bmp, prev_back_bmp) = if buf_w > 0 && buf_h > 0 {
                    // SAFETY: Compatible DC and bitmap sized to the client rect; cleaned up below.
                    unsafe {
                        let dc = CreateCompatibleDC(Some(screen_hdc));
                        if !dc.0.is_null() {
                            let bmp = CreateCompatibleBitmap(screen_hdc, buf_w, buf_h);
                            if !bmp.0.is_null() {
                                let prev = SelectObject(dc, HGDIOBJ(bmp.0));
                                (Some(dc), Some(bmp), prev)
                            } else {
                                let _ = DeleteDC(dc);
                                (None, None, HGDIOBJ::default())
                            }
                        } else {
                            (None, None, HGDIOBJ::default())
                        }
                    }
                } else {
                    (None, None, HGDIOBJ::default())
                };
                let hdc = back_dc.unwrap_or(screen_hdc);

                // Subtle outer border + background using cached brushes.
                unsafe {
                    if !paint.border_brush.0.is_null() {
                        let _ = FillRect(hdc, &client, paint.border_brush);
                    }
                    let inner = RECT {
                        left: client.left + 1,
                        top: client.top + 1,
                        right: (client.right - 1).max(client.left),
                        bottom: (client.bottom - 1).max(client.top),
                    };
                    if !paint.bg_brush.0.is_null() {
                        let _ = FillRect(hdc, &inner, paint.bg_brush);
                    }
                }

                let pad = scale_for_dpi(PADDING_LOGICAL, state.dpi);
                match &mut state.content {
                    PopupContent::Ready {
                        hbitmap,
                        dib_bits,
                        viewport_cache,
                        orig_w,
                        orig_h,
                        bmp_w,
                        bmp_h,
                        thumb_w,
                        thumb_h,
                        file_size,
                        format,
                        decode_ms,
                        ..
                    } => {
                        let gap = scale_for_dpi(INFO_GAP_LOGICAL, state.dpi);
                        let info_h = scale_for_dpi(INFO_HEIGHT_LOGICAL, state.dpi);
                        let win_w = client.right - client.left;
                        let view_w = state.view_w.max(1);
                        let view_h = state.view_h.max(1);
                        let (thumb_x, thumb_y) = match state.thumb_rect {
                            Some(r) => (r.left, r.top),
                            None => (((win_w - view_w) / 2).max(pad), pad),
                        };

                        let frame = RECT {
                            left: thumb_x - 1,
                            top: thumb_y - 1,
                            right: thumb_x + view_w + 1,
                            bottom: thumb_y + view_h + 1,
                        };
                        let scaled_w = (*thumb_w).max(1) as f64;
                        let scaled_h = (*thumb_h).max(1) as f64;
                        let src_x_f = (state.scroll_x as f64 * *bmp_w as f64) / scaled_w;
                        let src_y_f = (state.scroll_y as f64 * *bmp_h as f64) / scaled_h;
                        let src_w_f = (view_w as f64 * *bmp_w as f64) / scaled_w;
                        let src_h_f = (view_h as f64 * *bmp_h as f64) / scaled_h;

                        // Use the zero-cost 1:1 blit when the viewport maps exactly onto integer
                        // source pixels; otherwise resample in floating-point with Catmull-Rom /
                        // Lanczos-3 so every format (including alpha PNGs) stays crisp and smooth.
                        let exact_1to1 = (src_w_f - view_w as f64).abs() < 1e-3
                            && (src_h_f - view_h as f64).abs() < 1e-3
                            && (src_x_f - src_x_f.round()).abs() < 1e-3
                            && (src_y_f - src_y_f.round()).abs() < 1e-3;

                        let (blit_bmp, blit_x, blit_y) = if exact_1to1 {
                            (
                                *hbitmap,
                                (src_x_f.round() as i32).clamp(0, (*bmp_w - 1).max(0)),
                                (src_y_f.round() as i32).clamp(0, (*bmp_h - 1).max(0)),
                            )
                        } else if let Some(resampled) = viewport_cache.ensure_resampled(
                            *dib_bits as *const u8,
                            *bmp_w,
                            *bmp_h,
                            ViewportRect {
                                x: src_x_f,
                                y: src_y_f,
                                w: src_w_f,
                                h: src_h_f,
                            },
                            view_w,
                            view_h,
                        ) {
                            (resampled, 0, 0)
                        } else {
                            (
                                *hbitmap,
                                (src_x_f.round() as i32).clamp(0, (*bmp_w - 1).max(0)),
                                (src_y_f.round() as i32).clamp(0, (*bmp_h - 1).max(0)),
                            )
                        };

                        unsafe {
                            if !paint.border_brush.0.is_null() {
                                let _ = FillRect(hdc, &frame, paint.border_brush);
                            }

                            let mem_dc = CreateCompatibleDC(Some(hdc));
                            if !mem_dc.0.is_null() {
                                let prev_bmp = SelectObject(mem_dc, HGDIOBJ(blit_bmp.0));
                                if format.may_have_alpha() {
                                    let blend = BLENDFUNCTION {
                                        BlendOp: AC_SRC_OVER as u8,
                                        BlendFlags: 0,
                                        SourceConstantAlpha: 255,
                                        AlphaFormat: AC_SRC_ALPHA as u8,
                                    };
                                    let _ = AlphaBlend(
                                        hdc, thumb_x, thumb_y, view_w, view_h, mem_dc, blit_x,
                                        blit_y, view_w, view_h, blend,
                                    );
                                } else {
                                    let _ = BitBlt(
                                        hdc,
                                        thumb_x,
                                        thumb_y,
                                        view_w,
                                        view_h,
                                        Some(mem_dc),
                                        blit_x,
                                        blit_y,
                                        SRCCOPY,
                                    );
                                }
                                let _ = SelectObject(mem_dc, prev_bmp);
                                let _ = DeleteDC(mem_dc);
                            }

                            if let Some(vr) = state.vscroll_rect
                                && !paint.border_brush.0.is_null()
                            {
                                let _ = FillRect(hdc, &vr, paint.border_brush);
                            }
                            if let Some(vt) = state.vscroll_thumb
                                && !paint.thumb_brush.0.is_null()
                            {
                                let _ = FillRect(hdc, &vt, paint.thumb_brush);
                            }
                            if let Some(hr) = state.hscroll_rect
                                && !paint.border_brush.0.is_null()
                            {
                                let _ = FillRect(hdc, &hr, paint.border_brush);
                            }
                            if let Some(ht) = state.hscroll_thumb
                                && !paint.thumb_brush.0.is_null()
                            {
                                let _ = FillRect(hdc, &ht, paint.thumb_brush);
                            }

                            let orig_scale = if *orig_w > 0 {
                                (*thumb_w as f64 / *orig_w as f64) * 100.0
                            } else {
                                100.0
                            };
                            let scale_text = if orig_scale < 10.0 {
                                format!("{orig_scale:.1}%")
                            } else {
                                format!("{orig_scale:.0}%")
                            };

                            let line1 =
                                format!("{orig_w} × {orig_h}  •  {}", format_file_size(*file_size));
                            let line2 = format!(
                                "{}  •  {decode_ms:.1} ms  •  {scale_text}",
                                format.as_str()
                            );
                            let info_top = state
                                .hscroll_rect
                                .map(|r| r.bottom)
                                .unwrap_or(thumb_y + view_h)
                                + gap;
                            let half_h = info_h / 2;
                            let mut r1 = RECT {
                                left: pad,
                                top: info_top,
                                right: (win_w - pad).max(pad),
                                bottom: info_top + half_h,
                            };
                            let mut r2 = RECT {
                                left: pad,
                                top: info_top + half_h,
                                right: (win_w - pad).max(pad),
                                bottom: info_top + info_h,
                            };
                            draw_label(
                                hdc,
                                &mut r1,
                                &line1,
                                paint.palette.text_primary,
                                paint.font_primary,
                                DT_CENTER | DT_VCENTER | DT_SINGLELINE | DT_END_ELLIPSIS,
                            );
                            draw_label(
                                hdc,
                                &mut r2,
                                &line2,
                                paint.palette.text_secondary,
                                paint.font_secondary,
                                DT_CENTER | DT_VCENTER | DT_SINGLELINE | DT_END_ELLIPSIS,
                            );
                        }
                    }
                    PopupContent::Failed(err) => {
                        let mut r = RECT {
                            left: pad,
                            top: pad,
                            right: (client.right - pad).max(pad),
                            bottom: (client.bottom - pad).max(pad),
                        };
                        let msg = format!("Preview unavailable\n{err}");
                        unsafe {
                            draw_label(
                                hdc,
                                &mut r,
                                &msg,
                                paint.palette.text_secondary,
                                paint.font_primary,
                                DT_CENTER | DT_VCENTER | DT_WORDBREAK,
                            );
                        }
                    }
                }

                if let (Some(dc), Some(bmp)) = (back_dc, back_bmp) {
                    // SAFETY: Presents the completed off-screen frame and frees GDI handles.
                    unsafe {
                        let _ = BitBlt(screen_hdc, 0, 0, buf_w, buf_h, Some(dc), 0, 0, SRCCOPY);
                        let _ = SelectObject(dc, prev_back_bmp);
                        let _ = DeleteObject(HGDIOBJ(bmp.0));
                        let _ = DeleteDC(dc);
                    }
                }
            }

            unsafe {
                let _ = EndPaint(hwnd, &ps);
            }
            LRESULT(0)
        }
        WM_MOUSEACTIVATE => LRESULT(MA_NOACTIVATE as isize),
        WM_LBUTTONDBLCLK => {
            let state_ptr = unsafe { GetWindowLongPtrW(hwnd, GWLP_USERDATA) } as *mut WindowState;
            if !state_ptr.is_null() {
                let state = unsafe { &mut *state_ptr };
                if state.open_on_click
                    && let Some(r) = state.thumb_rect
                {
                    let x = (lparam.0 & 0xFFFF) as i16 as i32;
                    let y = ((lparam.0 >> 16) & 0xFFFF) as i16 as i32;
                    if x >= r.left && x < r.right && y >= r.top && y < r.bottom {
                        trigger_open_once(hwnd, state);
                    }
                }
            }
            LRESULT(0)
        }
        WM_SETCURSOR => {
            if (lparam.0 & 0xFFFF) as u32 == HTCLIENT {
                let state_ptr =
                    unsafe { GetWindowLongPtrW(hwnd, GWLP_USERDATA) } as *const WindowState;
                let cursor_id = if !state_ptr.is_null() {
                    let state = unsafe { &*state_ptr };
                    let over_thumb = point_in_thumb_screen(hwnd, state.thumb_rect);
                    let can_pan = state.vscroll_rect.is_some() || state.hscroll_rect.is_some();
                    if over_thumb && can_pan {
                        IDC_SIZEALL
                    } else if over_thumb && state.open_on_click {
                        IDC_HAND
                    } else {
                        IDC_ARROW
                    }
                } else {
                    IDC_ARROW
                };
                // SAFETY: `IDC_SIZEALL`, `IDC_HAND`, and `IDC_ARROW` are built-in system cursor resources.
                if let Ok(cursor) = unsafe { LoadCursorW(None, cursor_id) } {
                    unsafe {
                        SetCursor(Some(cursor));
                    }
                    return LRESULT(1);
                }
            }
            unsafe { DefWindowProcW(hwnd, msg, wparam, lparam) }
        }
        WM_CLOSE => {
            unsafe {
                let _ = KillTimer(Some(hwnd), WATCH_TIMER_ID);
                let _ = DestroyWindow(hwnd);
            }
            LRESULT(0)
        }
        WM_DESTROY => {
            // Clear the stack-state pointer before quitting the message loop.
            unsafe {
                SetWindowLongPtrW(hwnd, GWLP_USERDATA, 0);
                PostQuitMessage(0);
            }
            LRESULT(0)
        }
        _ => unsafe { DefWindowProcW(hwnd, msg, wparam, lparam) },
    }
}

fn load_content(path: &PathBuf, dpi: u32, max_dim_logical: u32) -> PopupContent {
    let limits = ResourceLimits::default();
    let file_size = match std::fs::metadata(path) {
        Ok(meta) if meta.is_file() => {
            let len = meta.len();
            if len > limits.max_file_bytes {
                return PopupContent::Failed("File exceeds size limit".to_string());
            }
            len
        }
        _ => return PopupContent::Failed("Cannot read file metadata".to_string()),
    };

    let pad = scale_for_dpi(PADDING_LOGICAL, dpi);
    let max_inner_w = (MAX_POPUP_WIDTH_PX - pad * 2).max(1);
    let max_px = (scale_for_dpi(max_dim_logical as i32, dpi).max(1)).min(max_inner_w) as u32;
    match wic::decode_thumbnail(path, max_px) {
        Ok(thumb) => match wic::bgra_to_dib(thumb.thumb_w, thumb.thumb_h, &thumb.bgra) {
            Some((hbitmap, dib_bits)) => PopupContent::Ready {
                hbitmap,
                dib_bits,
                viewport_cache: ViewportCache::default(),
                orig_w: thumb.orig_w,
                orig_h: thumb.orig_h,
                bmp_w: thumb.thumb_w as i32,
                bmp_h: thumb.thumb_h as i32,
                base_thumb_w: thumb.thumb_w as i32,
                base_thumb_h: thumb.thumb_h as i32,
                thumb_w: thumb.thumb_w as i32,
                thumb_h: thumb.thumb_h as i32,
                file_size,
                format: thumb.format,
                decode_ms: thumb.decode_ms,
            },
            None => PopupContent::Failed("Could not create bitmap".to_string()),
        },
        Err(err) => PopupContent::Failed(err),
    }
}

fn run_popup_thread(
    path: PathBuf,
    explorer_thread_id: u32,
    dpi: u32,
    generation: u64,
    stop: Arc<AtomicBool>,
    hwnd_out: Arc<AtomicIsize>,
) {
    let _ = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
        // Wait for a real `#32768` classic menu window with non-empty bounds before decoding.
        // Explorer's very first classic menu after a reload can take >150 ms while it
        // lazy-loads other shell extensions; hosts that only call `QueryContextMenu` on
        // hover never open a `#32768` window, so we still exit with zero window and zero decode.
        let mut menu_hwnd = None;
        for _ in 0..150 {
            if is_cancelled(&stop, generation) {
                return;
            }
            if let Some(found) = find_menu_window(explorer_thread_id) {
                menu_hwnd = Some(found);
                break;
            }
            std::thread::sleep(Duration::from_millis(10));
        }

        let Some(menu_hwnd) = menu_hwnd else {
            return;
        };

        // SAFETY: STA COM initialization balanced by `CoUninitialize` below.
        let hr = unsafe { CoInitializeEx(None, COINIT_APARTMENTTHREADED) };
        if hr.is_err() {
            return;
        }

        let config = read_popup_config();
        let content = load_content(&path, dpi, config.max_dim_logical);
        let menu_still_open =
            unsafe { IsWindow(Some(menu_hwnd)).as_bool() && IsWindowVisible(menu_hwnd).as_bool() };
        if is_cancelled(&stop, generation) || !menu_still_open {
            drop(content);
            unsafe { CoUninitialize() };
            return;
        }

        let pad = scale_for_dpi(PADDING_LOGICAL, dpi);
        let (win_w, win_h) = match &content {
            PopupContent::Ready {
                thumb_w, thumb_h, ..
            } => {
                let gap = scale_for_dpi(INFO_GAP_LOGICAL, dpi);
                let info_h = scale_for_dpi(INFO_HEIGHT_LOGICAL, dpi);
                let min_w = scale_for_dpi(MIN_PANEL_WIDTH_LOGICAL, dpi);
                let w = (thumb_w + pad * 2).max(min_w).min(MAX_POPUP_WIDTH_PX);
                let h = thumb_h + pad * 2 + gap + info_h;
                (w, h)
            }
            PopupContent::Failed(_) => (
                scale_for_dpi(ERROR_PANEL_WIDTH_LOGICAL, dpi).min(MAX_POPUP_WIDTH_PX),
                scale_for_dpi(ERROR_PANEL_HEIGHT_LOGICAL, dpi),
            ),
        };

        let Some(menu_rect) = read_menu_rect(menu_hwnd) else {
            drop(content);
            unsafe { CoUninitialize() };
            return;
        };
        let (x, y) = compute_popup_rect_from_rect(&menu_rect, win_w, win_h, dpi);

        let class_name = to_wide_null(POPUP_CLASS_NAME);
        let hmodule = unsafe { GetModuleHandleW(None) }.unwrap_or_default();
        let hinstance = HINSTANCE(hmodule.0);

        let wc = WNDCLASSW {
            style: CS_DBLCLKS,
            lpfnWndProc: Some(popup_wnd_proc),
            hInstance: hinstance,
            // SAFETY: `IDC_ARROW` is a built-in system cursor resource.
            hCursor: unsafe { LoadCursorW(None, IDC_ARROW) }.unwrap_or_default(),
            lpszClassName: PCWSTR(class_name.as_ptr()),
            ..Default::default()
        };
        // Ignore "class already exists" on subsequent right-clicks.
        unsafe {
            let _ = RegisterClassW(&wc);
        }

        let (thumb_rect, view_w, view_h) = match &content {
            PopupContent::Ready {
                thumb_w, thumb_h, ..
            } => {
                let thumb_x = ((win_w - *thumb_w) / 2).max(pad);
                let thumb_y = pad;
                (
                    Some(RECT {
                        left: thumb_x,
                        top: thumb_y,
                        right: thumb_x + *thumb_w,
                        bottom: thumb_y + *thumb_h,
                    }),
                    *thumb_w,
                    *thumb_h,
                )
            }
            PopupContent::Failed(_) => (None, 0, 0),
        };

        let mut state = WindowState {
            path,
            content,
            paint: PaintResources::new(current_palette(), dpi),
            dpi,
            win_w,
            win_h,
            view_w,
            view_h,
            scroll_x: 0,
            scroll_y: 0,
            vscroll_rect: None,
            hscroll_rect: None,
            vscroll_thumb: None,
            hscroll_thumb: None,
            drag: None,
            zoom: MIN_ZOOM,
            thumb_rect,
            open_on_click: config.open_on_click,
            opened: false,
            last_menu_rect: menu_rect,
            stop: Arc::clone(&stop),
            generation,
            menu_hwnd,
        };

        let hwnd = unsafe {
            CreateWindowExW(
                WS_EX_TOOLWINDOW | WS_EX_NOACTIVATE | WS_EX_TOPMOST,
                PCWSTR(class_name.as_ptr()),
                PCWSTR::null(),
                WS_POPUP,
                x,
                y,
                win_w,
                win_h,
                None,
                None,
                Some(hinstance),
                Some(&mut state as *mut WindowState as *const c_void),
            )
        };

        if let Ok(hwnd) = hwnd
            && !hwnd.0.is_null()
        {
            let raw = hwnd.0 as isize;
            hwnd_out.store(raw, Ordering::Release);

            // Apply Windows 11 rounded corners when supported.
            let corner_pref = DWMWCP_ROUND;
            unsafe {
                let _ = DwmSetWindowAttribute(
                    hwnd,
                    DWMWA_WINDOW_CORNER_PREFERENCE,
                    &corner_pref as *const _ as *const c_void,
                    std::mem::size_of_val(&corner_pref) as u32,
                );
            }

            let menu_still_open = unsafe {
                IsWindow(Some(menu_hwnd)).as_bool() && IsWindowVisible(menu_hwnd).as_bool()
            };
            if !is_cancelled(&stop, generation) && menu_still_open {
                ACTIVE_HWND.store(raw, Ordering::Release);
                // Re-read menu rect immediately before showing so cold-start layout
                // adjustments and z-order are both up to date on the very first click.
                let (show_x, show_y) = if let Some(latest_rect) = read_menu_rect(menu_hwnd) {
                    state.last_menu_rect = latest_rect;
                    compute_popup_rect_from_rect(&latest_rect, win_w, win_h, dpi)
                } else {
                    (x, y)
                };
                unsafe {
                    let _ = SetWindowPos(
                        hwnd,
                        Some(HWND_TOPMOST),
                        show_x,
                        show_y,
                        0,
                        0,
                        SWP_NOSIZE | SWP_NOACTIVATE | SWP_SHOWWINDOW,
                    );
                }

                // Install a short-lived low-level mouse hook for the popup's lifetime
                // so scrolling over the thumbnail zooms, dragging scrollbars works, and
                // double-clicking the thumbnail opens the image even while Explorer's
                // `#32768` menu loop holds focus/capture.
                HOOK_OPEN_ON_CLICK.store(state.open_on_click, Ordering::Release);
                HOOK_CAN_PAN.store(false, Ordering::Release);
                HOOK_THUMB_PRESS.store(false, Ordering::Release);
                HOOK_HAS_LAST_CLICK.store(false, Ordering::Release);
                HOOK_HWND.store(raw, Ordering::Release);
                update_hook_rects(hwnd, &state);
                // SAFETY: `mouse_ll_hook_proc` is a valid hook procedure running on this
                // thread's message loop; always unhooked immediately after the loop exits.
                let mouse_hook =
                    unsafe { SetWindowsHookExW(WH_MOUSE_LL, Some(mouse_ll_hook_proc), None, 0) }
                        .ok();

                let mut msg = MSG::default();
                while unsafe { GetMessageW(&mut msg, None, 0, 0) }.0 > 0 {
                    unsafe {
                        let _ = TranslateMessage(&msg);
                        DispatchMessageW(&msg);
                    }
                }

                let _ = HOOK_HWND.compare_exchange(raw, 0, Ordering::AcqRel, Ordering::Acquire);
                HOOK_SCROLL_DRAGGING.store(false, Ordering::Release);
                HOOK_THUMB_PRESS.store(false, Ordering::Release);
                HOOK_HAS_LAST_CLICK.store(false, Ordering::Release);
                HOOK_OPEN_ON_CLICK.store(false, Ordering::Release);
                HOOK_CAN_PAN.store(false, Ordering::Release);
                if let Some(hook) = mouse_hook {
                    // SAFETY: Releases the hook installed above on the same thread.
                    unsafe {
                        let _ = UnhookWindowsHookEx(hook);
                    }
                }
            } else {
                unsafe {
                    let _ = DestroyWindow(hwnd);
                }
            }

            let _ = ACTIVE_HWND.compare_exchange(raw, 0, Ordering::AcqRel, Ordering::Acquire);
            hwnd_out.store(0, Ordering::Release);
        }

        // `state` drops here, freeing the HBITMAP and GDI paint resources cleanly on the owning thread.
        drop(state);
        unsafe { CoUninitialize() };
    }));
}
