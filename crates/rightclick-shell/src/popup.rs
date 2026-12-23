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
use std::sync::atomic::{AtomicBool, AtomicIsize, AtomicU64, Ordering};
use std::time::Duration;

use rightclick_core::{MAX_PREVIEW_DIM, ResourceLimits, format_file_size};
use windows::Win32::Foundation::{HINSTANCE, HWND, LPARAM, LRESULT, RECT, WPARAM};
use windows::Win32::Graphics::Gdi::{
    AC_SRC_ALPHA, AC_SRC_OVER, AlphaBlend, BLENDFUNCTION, DeleteObject, HBITMAP, HDC, HGDIOBJ,
};
use windows::Win32::System::Com::{COINIT_APARTMENTTHREADED, CoInitializeEx, CoUninitialize};
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::UI::Input::KeyboardAndMouse::{GetAsyncKeyState, VK_LBUTTON};
use windows::Win32::UI::Shell::ShellExecuteW;
use windows::Win32::UI::WindowsAndMessaging::{
    CreateWindowExW, DefWindowProcW, DestroyWindow, DispatchMessageW, GWLP_USERDATA, GetMessageW,
    GetWindowLongPtrW, HTCLIENT, IDC_ARROW, IDC_HAND, KillTimer, LoadCursorW, MA_NOACTIVATE, MSG,
    PostMessageW, PostQuitMessage, RegisterClassW, SW_SHOWNORMAL, SetCursor, SetTimer,
    SetWindowLongPtrW, TranslateMessage, WM_CLOSE, WM_CREATE, WM_DESTROY, WM_LBUTTONDOWN,
    WM_MOUSEACTIVATE, WM_PAINT, WM_SETCURSOR, WM_TIMER, WNDCLASSW, WS_EX_NOACTIVATE,
    WS_EX_TOOLWINDOW, WS_EX_TOPMOST, WS_POPUP,
};
use windows_core::PCWSTR;
use winsafe::{
    COLORREF, DwmAttr, EnumThreadWindows, GetCursorPos, HBITMAP as WsHbitmap, HBRUSH as WsHbrush,
    HDC as WsHdc, HFONT as WsHfont, HKEY as WsHkey, HMONITOR as WsHmonitor, HWND as WsHwnd,
    HwndPlace, POINT as WsPoint, RECT as WsRect, RegistryValue, SIZE as WsSize, co,
};

use crate::{
    INFO_GAP_LOGICAL, INFO_HEIGHT_LOGICAL, MIN_PANEL_WIDTH_LOGICAL, PADDING_LOGICAL,
    current_palette, lock_dll, scale_for_dpi, to_wide_null, unlock_dll, wic,
};

const GAP_TO_MENU_LOGICAL: i32 = 6;
const ERROR_PANEL_WIDTH_LOGICAL: i32 = 240;
const ERROR_PANEL_HEIGHT_LOGICAL: i32 = 76;
const WATCH_TIMER_ID: usize = 1;
const WATCH_INTERVAL_MS: u32 = 60;
const POPUP_CLASS_NAME: &str = "PikaPikaViewPreviewPopupClass";
const CONFIG_SUBKEY: &str = r"Software\PikaPikaView";
const MIN_PREVIEW_DIM_LOGICAL: u32 = 64;
const MAX_CONFIG_PREVIEW_DIM_LOGICAL: u32 = 1024;

/// Monotonic generation counter and HWND slot ensuring at most one preview
/// popup can ever be active at a time in the host process.
static ACTIVE_GENERATION: AtomicU64 = AtomicU64::new(0);
static ACTIVE_HWND: AtomicIsize = AtomicIsize::new(0);

#[inline]
fn is_cancelled(stop: &AtomicBool, generation: u64) -> bool {
    stop.load(Ordering::Acquire) || ACTIVE_GENERATION.load(Ordering::Acquire) != generation
}

enum PopupContent {
    Ready {
        hbitmap: HBITMAP,
        orig_w: u32,
        orig_h: u32,
        thumb_w: i32,
        thumb_h: i32,
        file_size: u64,
        format_label: &'static str,
        decode_ms: f64,
    },
    Failed(String),
}

impl Drop for PopupContent {
    fn drop(&mut self) {
        if let Self::Ready { hbitmap, .. } = self
            && !hbitmap.0.is_null()
        {
            // SAFETY: `hbitmap` was created by `wic::bgra_to_hbitmap`.
            unsafe {
                let _ = DeleteObject(HGDIOBJ(hbitmap.0));
            }
            hbitmap.0 = ptr::null_mut();
        }
    }
}

struct WindowState {
    path: PathBuf,
    content: PopupContent,
    dpi: u32,
    win_w: i32,
    win_h: i32,
    thumb_rect: Option<RECT>,
    open_on_click: bool,
    opened: bool,
    last_menu_rect: RECT,
    stop: Arc<AtomicBool>,
    generation: u64,
    menu_hwnd: HWND,
}

fn read_config_dword(value_name: &str) -> Option<u32> {
    match WsHkey::CURRENT_USER.RegGetValue(
        Some(CONFIG_SUBKEY),
        Some(value_name),
        co::RRF::RT_REG_DWORD,
    ) {
        Ok(RegistryValue::Dword(v)) => Some(v),
        _ => None,
    }
}

/// Reads the user's `OpenOnClick` preference from `HKCU\Software\PikaPikaView`.
/// Defaults to `true` when the key or value is absent.
fn is_open_on_click_enabled() -> bool {
    read_config_dword("OpenOnClick").is_none_or(|v| v != 0)
}

/// Reads the user's `PreviewSize` preference (logical pixels at 96 DPI) from
/// `HKCU\Software\PikaPikaView`, clamped to a safe range.
/// Defaults to `MAX_PREVIEW_DIM` when absent or zero.
fn preview_max_dim_logical() -> u32 {
    match read_config_dword("PreviewSize") {
        Some(v) if v > 0 => v.clamp(MIN_PREVIEW_DIM_LOGICAL, MAX_CONFIG_PREVIEW_DIM_LOGICAL),
        _ => MAX_PREVIEW_DIM,
    }
}

#[inline]
unsafe fn ws_hwnd(hwnd: HWND) -> WsHwnd {
    // SAFETY: Caller supplies a valid Win32 HWND.
    unsafe { WsHwnd::from_ptr(hwnd.0) }
}

#[inline]
fn to_ws_rect(r: &RECT) -> WsRect {
    WsRect {
        left: r.left,
        top: r.top,
        right: r.right,
        bottom: r.bottom,
    }
}

#[inline]
fn from_ws_rect(r: WsRect) -> RECT {
    RECT {
        left: r.left,
        top: r.top,
        right: r.right,
        bottom: r.bottom,
    }
}

fn point_in_thumb_screen(hwnd: HWND, thumb_rect: Option<RECT>) -> bool {
    let Some(r) = thumb_rect else {
        return false;
    };
    // SAFETY: Standard Win32 screen-coordinate queries.
    let (Ok(win_rect), Ok(pt)) = (unsafe { ws_hwnd(hwnd) }.GetWindowRect(), GetCursorPos()) else {
        return false;
    };
    let sx = pt.x - win_rect.left;
    let sy = pt.y - win_rect.top;
    sx >= r.left && sx < r.right && sy >= r.top && sy < r.bottom
}

fn maybe_open_on_lbutton_click(hwnd: HWND, state: &mut WindowState) -> bool {
    if !state.open_on_click || state.opened {
        return false;
    }
    let lbutton_state = unsafe { GetAsyncKeyState(VK_LBUTTON.0 as i32) };
    let lbutton_pressed = (lbutton_state as u16 & 0x8001) != 0;
    if lbutton_pressed && point_in_thumb_screen(hwnd, state.thumb_rect) {
        state.opened = true;
        open_with_default_viewer(&state.path);
        return true;
    }
    false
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
    let file = to_wide_null(&path.to_string_lossy());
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
pub struct PopupHandle {
    stop: Arc<AtomicBool>,
    hwnd_raw: Arc<AtomicIsize>,
}

impl PopupHandle {
    /// Spawns a short-lived thread that waits for an active `#32768` menu
    /// window on `explorer_thread_id`, decodes the thumbnail, docks beside the
    /// menu, and exits automatically when the menu closes, a newer popup
    /// supersedes it, or this handle is dropped.
    pub fn spawn(path: PathBuf, explorer_thread_id: u32, dpi: u32) -> Self {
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

        Self { stop, hwnd_raw }
    }
}

impl Drop for PopupHandle {
    fn drop(&mut self) {
        self.stop.store(true, Ordering::Release);
        let raw = self.hwnd_raw.swap(0, Ordering::AcqRel);
        if raw != 0 {
            let _ = ACTIVE_HWND.compare_exchange(raw, 0, Ordering::AcqRel, Ordering::Acquire);
            let hwnd = HWND(raw as *mut c_void);
            // SAFETY: Posting `WM_CLOSE` is thread-safe and non-blocking; if the
            // window was already destroyed Windows simply returns an error.
            unsafe {
                let _ = PostMessageW(Some(hwnd), WM_CLOSE, WPARAM(0), LPARAM(0));
            }
        }
    }
}

fn find_menu_window(thread_id: u32) -> Option<HWND> {
    let mut found = None;
    let _ = EnumThreadWindows(thread_id, |hwnd| {
        if !hwnd.IsWindowVisible() {
            return true;
        }
        if let Ok(name) = hwnd.GetClassName()
            && name == "#32768"
            && let Ok(rect) = hwnd.GetWindowRect()
            && rect.right > rect.left
            && rect.bottom > rect.top
        {
            found = Some(HWND(hwnd.ptr()));
            return false; // stop enumerating
        }
        true
    });
    found
}

fn compute_popup_rect_from_rect(menu_rect: &RECT, win_w: i32, win_h: i32, dpi: u32) -> (i32, i32) {
    let gap = scale_for_dpi(GAP_TO_MENU_LOGICAL, dpi);
    let monitor = WsHmonitor::MonitorFromRect(to_ws_rect(menu_rect), co::MONITOR::DEFAULTTONEAREST);
    let work = monitor
        .GetMonitorInfo()
        .map(|mi| mi.rcWork)
        .unwrap_or(WsRect {
            left: 0,
            top: 0,
            right: 1920,
            bottom: 1080,
        });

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

fn read_menu_rect(menu_hwnd: HWND) -> Option<RECT> {
    // SAFETY: Valid HWND returned by `EnumThreadWindows`.
    let rect = unsafe { ws_hwnd(menu_hwnd) }.GetWindowRect().ok()?;
    if rect.right > rect.left && rect.bottom > rect.top {
        Some(from_ws_rect(rect))
    } else {
        None
    }
}

fn draw_label(
    hdc: &WsHdc,
    rect: &mut WsRect,
    text: &str,
    color: u32,
    height_px: i32,
    weight: co::FW,
    flags: co::DT,
) {
    let font = WsHfont::CreateFont(
        WsSize::with(0, -height_px),
        0,
        0,
        weight,
        false,
        false,
        false,
        co::CHARSET::DEFAULT,
        co::OUT_PRECIS::DEFAULT,
        co::CLIP::DEFAULT_PRECIS,
        co::QUALITY::DEFAULT,
        co::PITCH::DEFAULT,
        "Segoe UI",
    );
    let _font_guard = font.as_ref().ok().and_then(|f| hdc.SelectObject(&**f).ok());
    let _ = hdc.SetBkMode(co::BKMODE::TRANSPARENT);
    // SAFETY: `color` is a valid BGR `COLORREF`.
    let _ = hdc.SetTextColor(unsafe { COLORREF::from_raw(color) });
    let _ = hdc.DrawText(text, rect, flags);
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
            let cs = unsafe {
                &*(lparam.0 as *const windows::Win32::UI::WindowsAndMessaging::CREATESTRUCTW)
            };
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
                // Detect left-clicks over the preview image even when Explorer's
                // `#32768` menu loop holds mouse capture and swallows WM_LBUTTONDOWN.
                if maybe_open_on_lbutton_click(hwnd, state) {
                    unsafe {
                        let _ = PostMessageW(Some(hwnd), WM_CLOSE, WPARAM(0), LPARAM(0));
                    }
                    return LRESULT(0);
                }

                let menu_ws = unsafe { ws_hwnd(state.menu_hwnd) };
                let menu_gone = !menu_ws.IsWindow() || !menu_ws.IsWindowVisible();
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
                    let _ = unsafe { ws_hwnd(hwnd) }.SetWindowPos(
                        HwndPlace::Place(co::HWND_PLACE::TOPMOST),
                        WsPoint::with(x, y),
                        WsSize::default(),
                        co::SWP::NOSIZE | co::SWP::NOACTIVATE,
                    );
                }
            }
            LRESULT(0)
        }
        WM_PAINT => {
            let hwnd_ws = unsafe { ws_hwnd(hwnd) };
            let Ok(hdc) = hwnd_ws.BeginPaint() else {
                return LRESULT(0);
            };
            let state_ptr = unsafe { GetWindowLongPtrW(hwnd, GWLP_USERDATA) } as *const WindowState;
            if !state_ptr.is_null() {
                let state = unsafe { &*state_ptr };
                let palette = current_palette();
                let client = hwnd_ws.GetClientRect().unwrap_or_default();

                // Subtle outer border + background (brushes auto-deleted on drop)
                if let Ok(border_brush) =
                    WsHbrush::CreateSolidBrush(unsafe { COLORREF::from_raw(palette.border) })
                {
                    let _ = hdc.FillRect(client, &border_brush);
                }
                let inner = WsRect {
                    left: client.left + 1,
                    top: client.top + 1,
                    right: (client.right - 1).max(client.left),
                    bottom: (client.bottom - 1).max(client.top),
                };
                if let Ok(bg_brush) =
                    WsHbrush::CreateSolidBrush(unsafe { COLORREF::from_raw(palette.bg) })
                {
                    let _ = hdc.FillRect(inner, &bg_brush);
                }

                let pad = scale_for_dpi(PADDING_LOGICAL, state.dpi);
                match &state.content {
                    PopupContent::Ready {
                        hbitmap,
                        orig_w,
                        orig_h,
                        thumb_w,
                        thumb_h,
                        file_size,
                        format_label,
                        decode_ms,
                    } => {
                        let gap = scale_for_dpi(INFO_GAP_LOGICAL, state.dpi);
                        let info_h = scale_for_dpi(INFO_HEIGHT_LOGICAL, state.dpi);
                        let win_w = client.right - client.left;
                        let thumb_x = ((win_w - *thumb_w) / 2).max(pad);
                        let thumb_y = pad;

                        let frame = WsRect {
                            left: thumb_x - 1,
                            top: thumb_y - 1,
                            right: thumb_x + *thumb_w + 1,
                            bottom: thumb_y + *thumb_h + 1,
                        };
                        if let Ok(frame_brush) = WsHbrush::CreateSolidBrush(unsafe {
                            COLORREF::from_raw(palette.border)
                        }) {
                            let _ = hdc.FillRect(frame, &frame_brush);
                        }

                        if let Ok(mem_dc) = hdc.CreateCompatibleDC() {
                            // Borrow the HBITMAP without taking ownership; `PopupContent::drop` frees it.
                            let bmp = unsafe { WsHbitmap::from_ptr(hbitmap.0) };
                            let _bmp_guard = mem_dc.SelectObject(&bmp);
                            // Call `windows` crate's AlphaBlend directly: winsafe 0.0.29 has an
                            // FFI bug that passes `BLENDFUNCTION` by pointer instead of by value.
                            let blend = BLENDFUNCTION {
                                BlendOp: AC_SRC_OVER as u8,
                                BlendFlags: 0,
                                SourceConstantAlpha: 255,
                                AlphaFormat: AC_SRC_ALPHA as u8,
                            };
                            // SAFETY: `hdc` and `mem_dc` are valid DCs for this paint cycle, and
                            // `thumb_w`/`thumb_h` match the selected DIB dimensions.
                            unsafe {
                                let _ = AlphaBlend(
                                    HDC(hdc.ptr()),
                                    thumb_x,
                                    thumb_y,
                                    *thumb_w,
                                    *thumb_h,
                                    HDC(mem_dc.ptr()),
                                    0,
                                    0,
                                    *thumb_w,
                                    *thumb_h,
                                    blend,
                                );
                            }
                        }

                        let line1 =
                            format!("{orig_w} × {orig_h}  •  {}", format_file_size(*file_size));
                        let line2 = format!("{format_label}  •  {decode_ms:.1} ms");
                        let info_top = thumb_y + *thumb_h + gap;
                        let half_h = info_h / 2;
                        let mut r1 = WsRect {
                            left: pad,
                            top: info_top,
                            right: (win_w - pad).max(pad),
                            bottom: info_top + half_h,
                        };
                        let mut r2 = WsRect {
                            left: pad,
                            top: info_top + half_h,
                            right: (win_w - pad).max(pad),
                            bottom: info_top + info_h,
                        };
                        draw_label(
                            &hdc,
                            &mut r1,
                            &line1,
                            palette.text_primary,
                            scale_for_dpi(12, state.dpi),
                            co::FW::SEMIBOLD,
                            co::DT::CENTER
                                | co::DT::VCENTER
                                | co::DT::SINGLELINE
                                | co::DT::END_ELLIPSIS,
                        );
                        draw_label(
                            &hdc,
                            &mut r2,
                            &line2,
                            palette.text_secondary,
                            scale_for_dpi(11, state.dpi),
                            co::FW::NORMAL,
                            co::DT::CENTER
                                | co::DT::VCENTER
                                | co::DT::SINGLELINE
                                | co::DT::END_ELLIPSIS,
                        );
                    }
                    PopupContent::Failed(err) => {
                        let mut r = WsRect {
                            left: pad,
                            top: pad,
                            right: (client.right - pad).max(pad),
                            bottom: (client.bottom - pad).max(pad),
                        };
                        let msg = format!("Preview unavailable\n{err}");
                        draw_label(
                            &hdc,
                            &mut r,
                            &msg,
                            palette.text_secondary,
                            scale_for_dpi(12, state.dpi),
                            co::FW::NORMAL,
                            co::DT::CENTER | co::DT::VCENTER | co::DT::WORDBREAK,
                        );
                    }
                }
            }
            LRESULT(0)
        }
        WM_MOUSEACTIVATE => LRESULT(MA_NOACTIVATE as isize),
        WM_LBUTTONDOWN => {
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
                let over_thumb = if !state_ptr.is_null() {
                    let state = unsafe { &*state_ptr };
                    state.open_on_click && point_in_thumb_screen(hwnd, state.thumb_rect)
                } else {
                    false
                };
                let cursor_id = if over_thumb { IDC_HAND } else { IDC_ARROW };
                // SAFETY: `IDC_HAND` and `IDC_ARROW` are built-in system cursor resources.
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
            // Explorer often releases `RightClickMenu` (posting `WM_CLOSE`) the instant
            // `#32768` dismisses on left-click before the next `WM_TIMER` tick fires.
            // Check once more before destroying the window so image clicks aren't lost.
            let state_ptr = unsafe { GetWindowLongPtrW(hwnd, GWLP_USERDATA) } as *mut WindowState;
            if !state_ptr.is_null() {
                let state = unsafe { &mut *state_ptr };
                let _ = maybe_open_on_lbutton_click(hwnd, state);
            }
            unsafe {
                let _ = KillTimer(Some(hwnd), WATCH_TIMER_ID);
                let _ = DestroyWindow(hwnd);
            }
            LRESULT(0)
        }
        WM_DESTROY => {
            unsafe { PostQuitMessage(0) };
            LRESULT(0)
        }
        _ => unsafe { DefWindowProcW(hwnd, msg, wparam, lparam) },
    }
}

fn load_content(path: &PathBuf, dpi: u32) -> PopupContent {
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

    let max_px = scale_for_dpi(preview_max_dim_logical() as i32, dpi).max(1) as u32;
    match wic::decode_thumbnail(path, max_px) {
        Ok(thumb) => match wic::bgra_to_hbitmap(thumb.thumb_w, thumb.thumb_h, &thumb.bgra) {
            Some(hbitmap) => PopupContent::Ready {
                hbitmap,
                orig_w: thumb.orig_w,
                orig_h: thumb.orig_h,
                thumb_w: thumb.thumb_w as i32,
                thumb_h: thumb.thumb_h as i32,
                file_size,
                format_label: thumb.format.as_str(),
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

        let content = load_content(&path, dpi);
        let menu_ws = unsafe { ws_hwnd(menu_hwnd) };
        let menu_still_open = menu_ws.IsWindow() && menu_ws.IsWindowVisible();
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
                let w = (thumb_w + pad * 2).max(min_w);
                let h = thumb_h + pad * 2 + gap + info_h;
                (w, h)
            }
            PopupContent::Failed(_) => (
                scale_for_dpi(ERROR_PANEL_WIDTH_LOGICAL, dpi),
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

        let thumb_rect = match &content {
            PopupContent::Ready {
                thumb_w, thumb_h, ..
            } => {
                let thumb_x = ((win_w - *thumb_w) / 2).max(pad);
                let thumb_y = pad;
                Some(RECT {
                    left: thumb_x,
                    top: thumb_y,
                    right: thumb_x + *thumb_w,
                    bottom: thumb_y + *thumb_h,
                })
            }
            PopupContent::Failed(_) => None,
        };

        let mut state = WindowState {
            path,
            content,
            dpi,
            win_w,
            win_h,
            thumb_rect,
            open_on_click: is_open_on_click_enabled(),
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
            let hwnd_ws = unsafe { ws_hwnd(hwnd) };

            // Apply Windows 11 rounded corners when supported.
            let _ =
                hwnd_ws.DwmSetWindowAttribute(DwmAttr::WindowCornerPreference(co::DWMWCP::ROUND));

            let menu_still_open = menu_ws.IsWindow() && menu_ws.IsWindowVisible();
            if !is_cancelled(&stop, generation) && menu_still_open {
                ACTIVE_HWND.store(raw, Ordering::Release);
                // Clear any stale left-button transition bit before watching for clicks.
                let _ = unsafe { GetAsyncKeyState(VK_LBUTTON.0 as i32) };
                // Re-read menu rect immediately before showing so cold-start layout
                // adjustments and z-order are both up to date on the very first click.
                let (show_x, show_y) = if let Some(latest_rect) = read_menu_rect(menu_hwnd) {
                    state.last_menu_rect = latest_rect;
                    compute_popup_rect_from_rect(&latest_rect, win_w, win_h, dpi)
                } else {
                    (x, y)
                };
                let _ = hwnd_ws.SetWindowPos(
                    HwndPlace::Place(co::HWND_PLACE::TOPMOST),
                    WsPoint::with(show_x, show_y),
                    WsSize::default(),
                    co::SWP::NOSIZE | co::SWP::NOACTIVATE | co::SWP::SHOWWINDOW,
                );

                let mut msg = MSG::default();
                while unsafe { GetMessageW(&mut msg, None, 0, 0) }.0 > 0 {
                    unsafe {
                        let _ = TranslateMessage(&msg);
                        DispatchMessageW(&msg);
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

        // `state` drops here, freeing the HBITMAP cleanly on the owning thread.
        drop(state);
        unsafe { CoUninitialize() };
    }));
}
