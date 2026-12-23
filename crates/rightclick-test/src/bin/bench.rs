//! Repeatable live COM benchmark for `rightclick_shell.dll`.
//!
//! Measures the metrics documented in README.md using a real STA COM host,
//! real `CF_HDROP` `IDataObject`, and a real `#32768` classic popup menu:
//! - Idle memory/CPU/threads with DLL loaded
//! - First-open OS warmup (WIC/GDI/DWM)
//! - Preview open & idle CPU over 10 seconds (60 ms watch timer)
//! - Per-image open latency, CPU time, and ΔPrivate across 10 consecutive opens
//!   for 5 synthetic images generated via WIC

use std::ffi::c_void;
use std::os::windows::ffi::OsStrExt;
use std::path::{Path, PathBuf};
use std::ptr;
use std::time::{Duration, Instant};

use rightclick_core::CLSID_RIGHTCLICK_U128;
use windows::Win32::Foundation::{
    CloseHandle, DV_E_FORMATETC, E_NOTIMPL, FILETIME, FreeLibrary, HGLOBAL, HINSTANCE, HMODULE,
    HWND, LPARAM, LRESULT, S_OK, WPARAM,
};
use windows::Win32::Graphics::Imaging::{
    CLSID_WICImagingFactory, GUID_ContainerFormatJpeg, GUID_ContainerFormatPng,
    GUID_WICPixelFormat24bppBGR, IWICImagingFactory, WICBitmapEncoderNoCache,
};
use windows::Win32::System::Com::{
    CLSCTX_INPROC_SERVER, COINIT_APARTMENTTHREADED, CoCreateInstance, CoInitializeEx,
    CoUninitialize, DVASPECT_CONTENT, FORMATETC, IAdviseSink, IClassFactory, IDataObject,
    IDataObject_Impl, IEnumFORMATETC, IEnumSTATDATA, STGMEDIUM, STGMEDIUM_0, TYMED_HGLOBAL,
};
use windows::Win32::System::Diagnostics::ToolHelp::{
    CreateToolhelp32Snapshot, TH32CS_SNAPTHREAD, THREADENTRY32, Thread32First, Thread32Next,
};
use windows::Win32::System::LibraryLoader::{GetModuleHandleW, GetProcAddress, LoadLibraryW};
use windows::Win32::System::Memory::{GMEM_MOVEABLE, GlobalAlloc, GlobalLock, GlobalUnlock};
use windows::Win32::System::Ole::CF_HDROP;
use windows::Win32::System::ProcessStatus::{GetProcessMemoryInfo, PROCESS_MEMORY_COUNTERS_EX};
use windows::Win32::System::Threading::{GetCurrentProcess, GetCurrentProcessId, GetProcessTimes};
use windows::Win32::UI::Shell::{DROPFILES, IContextMenu, IShellExtInit};
use windows::Win32::UI::WindowsAndMessaging::{
    CreatePopupMenu, CreateWindowExW, DefWindowProcW, DestroyMenu, DestroyWindow, DispatchMessageW,
    FindWindowW, IsWindowVisible, KillTimer, MSG, PM_REMOVE, PeekMessageW, PostMessageW,
    RegisterClassW, SetTimer, TPM_NONOTIFY, TPM_RETURNCMD, TrackPopupMenu, TranslateMessage,
    WM_CANCELMODE, WM_TIMER, WNDCLASSW, WS_POPUP,
};
use windows_core::{BOOL, GUID, Interface, PCSTR, PCWSTR, Result, implement, w};

const CLSID_RIGHTCLICK: GUID = GUID::from_u128(CLSID_RIGHTCLICK_U128);
const POPUP_CLASS: PCWSTR = w!("PikaPikaViewPreviewPopupClass");
const OWNER_CLASS: PCWSTR = w!("PikaPikaViewBenchOwnerClass");
const DISMISS_TIMER_ID: usize = 42;
const OPENS_PER_IMAGE: usize = 10;

type DllGetClassObjectFn =
    unsafe extern "system" fn(*const GUID, *const GUID, *mut *mut c_void) -> windows_core::HRESULT;
type DllCanUnloadNowFn = unsafe extern "system" fn() -> windows_core::HRESULT;

fn path_to_wide_null(path: &Path) -> Vec<u16> {
    path.as_os_str()
        .encode_wide()
        .chain(std::iter::once(0))
        .collect()
}

fn find_default_dll() -> Option<PathBuf> {
    let candidates = [
        "target/aarch64-pc-windows-msvc/release/rightclick_shell.dll",
        "target/x86_64-pc-windows-msvc/release/rightclick_shell.dll",
        "target/release/rightclick_shell.dll",
    ];
    candidates.iter().map(PathBuf::from).find(|p| p.exists())
}

#[derive(Clone, Copy, Debug)]
struct ProcessStats {
    private_bytes: usize,
    working_set: usize,
    cpu_100ns: u64,
    threads: usize,
}

fn filetime_to_u64(ft: FILETIME) -> u64 {
    ((ft.dwHighDateTime as u64) << 32) | (ft.dwLowDateTime as u64)
}

fn count_threads() -> usize {
    let pid = unsafe { GetCurrentProcessId() };
    let Ok(snap) = (unsafe { CreateToolhelp32Snapshot(TH32CS_SNAPTHREAD, 0) }) else {
        return 0;
    };
    let mut entry = THREADENTRY32 {
        dwSize: std::mem::size_of::<THREADENTRY32>() as u32,
        ..Default::default()
    };
    let mut count = 0usize;
    if unsafe { Thread32First(snap, &mut entry) }.is_ok() {
        loop {
            if entry.th32OwnerProcessID == pid {
                count += 1;
            }
            if unsafe { Thread32Next(snap, &mut entry) }.is_err() {
                break;
            }
        }
    }
    unsafe {
        let _ = CloseHandle(snap);
    }
    count
}

fn sample_process(with_threads: bool) -> ProcessStats {
    let proc = unsafe { GetCurrentProcess() };
    let mut pmc = PROCESS_MEMORY_COUNTERS_EX {
        cb: std::mem::size_of::<PROCESS_MEMORY_COUNTERS_EX>() as u32,
        ..Default::default()
    };
    let _ = unsafe {
        GetProcessMemoryInfo(
            proc,
            &mut pmc as *mut PROCESS_MEMORY_COUNTERS_EX as *mut _,
            pmc.cb,
        )
    };

    let (mut ct, mut et, mut kt, mut ut) = (
        FILETIME::default(),
        FILETIME::default(),
        FILETIME::default(),
        FILETIME::default(),
    );
    let _ = unsafe { GetProcessTimes(proc, &mut ct, &mut et, &mut kt, &mut ut) };

    ProcessStats {
        private_bytes: pmc.PrivateUsage,
        working_set: pmc.WorkingSetSize,
        cpu_100ns: filetime_to_u64(kt) + filetime_to_u64(ut),
        threads: if with_threads { count_threads() } else { 0 },
    }
}

fn kib_diff(after: usize, before: usize) -> f64 {
    (after as f64 - before as f64) / 1024.0
}

fn ms_cpu_diff(after: u64, before: u64) -> f64 {
    (after.saturating_sub(before) as f64) / 10_000.0
}

/// Minimal `IDataObject` serving a single file via `CF_HDROP`.
#[implement(IDataObject)]
struct SingleFileDataObject {
    wide_double_null: Vec<u16>,
}

impl SingleFileDataObject {
    fn new(path: &Path) -> Self {
        let mut wide = path_to_wide_null(path);
        wide.push(0); // double-NUL terminator required by DROPFILES
        Self {
            wide_double_null: wide,
        }
    }
}

impl IDataObject_Impl for SingleFileDataObject_Impl {
    fn GetData(&self, pformatetcin: *const FORMATETC) -> Result<STGMEDIUM> {
        if pformatetcin.is_null() {
            return Err(DV_E_FORMATETC.into());
        }
        let fmt = unsafe { &*pformatetcin };
        if fmt.cfFormat != CF_HDROP.0
            || fmt.dwAspect != DVASPECT_CONTENT.0
            || (fmt.tymed & TYMED_HGLOBAL.0 as u32) == 0
        {
            return Err(DV_E_FORMATETC.into());
        }

        let header_size = std::mem::size_of::<DROPFILES>();
        let path_bytes = self.wide_double_null.len() * std::mem::size_of::<u16>();
        let total = header_size + path_bytes;

        let hmem: HGLOBAL = unsafe { GlobalAlloc(GMEM_MOVEABLE, total)? };
        let ptr = unsafe { GlobalLock(hmem) } as *mut u8;
        if ptr.is_null() {
            return Err(windows_core::Error::from_thread());
        }
        unsafe {
            let df = DROPFILES {
                pFiles: header_size as u32,
                fWide: BOOL(1),
                ..Default::default()
            };
            ptr::write_unaligned(ptr as *mut DROPFILES, df);
            ptr::copy_nonoverlapping(
                self.wide_double_null.as_ptr() as *const u8,
                ptr.add(header_size),
                path_bytes,
            );
            let _ = GlobalUnlock(hmem);
        }

        Ok(STGMEDIUM {
            tymed: TYMED_HGLOBAL.0 as u32,
            u: STGMEDIUM_0 { hGlobal: hmem },
            pUnkForRelease: std::mem::ManuallyDrop::new(None),
        })
    }

    fn GetDataHere(&self, _pformatetc: *const FORMATETC, _pmedium: *mut STGMEDIUM) -> Result<()> {
        Err(E_NOTIMPL.into())
    }

    fn QueryGetData(&self, pformatetc: *const FORMATETC) -> windows_core::HRESULT {
        if pformatetc.is_null() {
            return DV_E_FORMATETC;
        }
        let fmt = unsafe { &*pformatetc };
        if fmt.cfFormat == CF_HDROP.0 && (fmt.tymed & TYMED_HGLOBAL.0 as u32) != 0 {
            S_OK
        } else {
            DV_E_FORMATETC
        }
    }

    fn GetCanonicalFormatEtc(
        &self,
        _pformatectin: *const FORMATETC,
        _pformatetcout: *mut FORMATETC,
    ) -> windows_core::HRESULT {
        E_NOTIMPL
    }

    fn SetData(
        &self,
        _pformatetc: *const FORMATETC,
        _pmedium: *const STGMEDIUM,
        _frelease: BOOL,
    ) -> Result<()> {
        Err(E_NOTIMPL.into())
    }

    fn EnumFormatEtc(&self, _dwdirection: u32) -> Result<IEnumFORMATETC> {
        Err(E_NOTIMPL.into())
    }

    fn DAdvise(
        &self,
        _pformatetc: *const FORMATETC,
        _advf: u32,
        _padvsink: windows_core::Ref<IAdviseSink>,
    ) -> Result<u32> {
        Err(E_NOTIMPL.into())
    }

    fn DUnadvise(&self, _dwconnection: u32) -> Result<()> {
        Err(E_NOTIMPL.into())
    }

    fn EnumDAdvise(&self) -> Result<IEnumSTATDATA> {
        Err(E_NOTIMPL.into())
    }
}

struct ImageSpec {
    name: &'static str,
    width: u32,
    height: u32,
    is_jpeg: bool,
    file_name: &'static str,
}

const IMAGE_SPECS: &[ImageSpec] = &[
    ImageSpec {
        name: "256 x 256 PNG",
        width: 256,
        height: 256,
        is_jpeg: false,
        file_name: "bench_256x256.png",
    },
    ImageSpec {
        name: "1920 x 1080 JPG",
        width: 1920,
        height: 1080,
        is_jpeg: true,
        file_name: "bench_1920x1080.jpg",
    },
    ImageSpec {
        name: "3840 x 2160 JPG",
        width: 3840,
        height: 2160,
        is_jpeg: true,
        file_name: "bench_3840x2160.jpg",
    },
    ImageSpec {
        name: "3840 x 2160 PNG",
        width: 3840,
        height: 2160,
        is_jpeg: false,
        file_name: "bench_3840x2160.png",
    },
    ImageSpec {
        name: "6000 x 4000 JPG (24 MP)",
        width: 6000,
        height: 4000,
        is_jpeg: true,
        file_name: "bench_6000x4000.jpg",
    },
];

fn generate_synthetic_image(
    factory: &IWICImagingFactory,
    path: &Path,
    spec: &ImageSpec,
) -> Result<u64> {
    let container = if spec.is_jpeg {
        GUID_ContainerFormatJpeg
    } else {
        GUID_ContainerFormatPng
    };
    let stride = spec.width * 3;
    let mut pixels = vec![0u8; (stride as usize) * (spec.height as usize)];

    // Smooth gradient + gentle waves so PNG/JPEG sizes resemble real photos.
    for y in 0..spec.height {
        let row_off = (y * stride) as usize;
        let gy = ((y * 255) / spec.height.max(1)) as u8;
        let wave_y = ((y / 8) ^ (y * 3)) as u8;
        for x in 0..spec.width {
            let gx = ((x * 255) / spec.width.max(1)) as u8;
            let wave = (((x / 8) ^ (x * 3)) as u8).wrapping_add(wave_y) & 0x0F;
            let idx = row_off + (x * 3) as usize;
            pixels[idx] = gx.wrapping_add(wave);
            pixels[idx + 1] = gy.wrapping_add(wave);
            pixels[idx + 2] = gx.wrapping_add(gy).wrapping_shr(1).wrapping_add(wave);
        }
    }

    let wide = path_to_wide_null(path);
    unsafe {
        let stream = factory.CreateStream()?;
        stream.InitializeFromFilename(PCWSTR(wide.as_ptr()), 0x4000_0000)?; // GENERIC_WRITE
        let encoder = factory.CreateEncoder(&container, ptr::null())?;
        encoder.Initialize(&stream, WICBitmapEncoderNoCache)?;

        let mut frame = None;
        let mut props = None;
        encoder.CreateNewFrame(&mut frame, &mut props)?;
        let frame = frame.expect("WIC encoder returned null frame");
        frame.Initialize(props.as_ref())?;
        frame.SetSize(spec.width, spec.height)?;
        let mut fmt = GUID_WICPixelFormat24bppBGR;
        frame.SetPixelFormat(&mut fmt)?;
        frame.WritePixels(spec.height, stride, &pixels)?;
        frame.Commit()?;
        encoder.Commit()?;
    }

    Ok(std::fs::metadata(path).map(|m| m.len()).unwrap_or(0))
}

/// Shared state for the popup-owner window proc used during `TrackPopupMenu`.
struct TimerCtx {
    wait_visible_ms: u64,
    start: Instant,
    visible_at: Option<Instant>,
    hold_after_visible: Duration,
    dismiss_sent: bool,
}

unsafe extern "system" fn owner_wnd_proc(
    hwnd: HWND,
    msg: u32,
    wparam: WPARAM,
    lparam: LPARAM,
) -> LRESULT {
    if msg == WM_TIMER && wparam.0 == DISMISS_TIMER_ID {
        let ctx_ptr = unsafe {
            windows::Win32::UI::WindowsAndMessaging::GetWindowLongPtrW(
                hwnd,
                windows::Win32::UI::WindowsAndMessaging::GWLP_USERDATA,
            )
        } as *mut TimerCtx;
        if !ctx_ptr.is_null() {
            let ctx = unsafe { &mut *ctx_ptr };
            let now = Instant::now();
            if ctx.visible_at.is_none()
                && let Ok(popup) = unsafe { FindWindowW(POPUP_CLASS, PCWSTR::null()) }
                && !popup.0.is_null()
                && unsafe { IsWindowVisible(popup).as_bool() }
            {
                ctx.visible_at = Some(now);
            }

            let done = match ctx.visible_at {
                Some(v) => now.duration_since(v) >= ctx.hold_after_visible,
                None => now.duration_since(ctx.start).as_millis() as u64 >= ctx.wait_visible_ms,
            };
            if done && !ctx.dismiss_sent {
                ctx.dismiss_sent = true;
                unsafe {
                    let _ = KillTimer(Some(hwnd), DISMISS_TIMER_ID);
                    let _ = PostMessageW(Some(hwnd), WM_CANCELMODE, WPARAM(0), LPARAM(0));
                }
            }
        }
        return LRESULT(0);
    }
    unsafe { DefWindowProcW(hwnd, msg, wparam, lparam) }
}

fn pump_messages() {
    let mut msg = MSG::default();
    unsafe {
        while PeekMessageW(&mut msg, None, 0, 0, PM_REMOVE).as_bool() {
            let _ = TranslateMessage(&msg);
            DispatchMessageW(&msg);
        }
    }
}

fn wait_for_unload(can_unload: DllCanUnloadNowFn) {
    let deadline = Instant::now() + Duration::from_secs(3);
    while Instant::now() < deadline {
        if unsafe { can_unload() } == S_OK {
            return;
        }
        std::thread::sleep(Duration::from_millis(5));
    }
}

fn open_once(
    owner: HWND,
    factory: &IClassFactory,
    can_unload: DllCanUnloadNowFn,
    image_path: &Path,
    hold_after_visible: Duration,
) -> Duration {
    let init: IShellExtInit = unsafe { factory.CreateInstance(None) }.expect("CreateInstance");
    let data_obj: IDataObject = SingleFileDataObject::new(image_path).into();
    unsafe {
        init.Initialize(None, &data_obj, None).expect("Initialize");
    }
    let cm: IContextMenu = init.cast().expect("QI IContextMenu");
    let hmenu = unsafe { CreatePopupMenu() }.expect("CreatePopupMenu");

    let mut ctx = TimerCtx {
        wait_visible_ms: 5000,
        start: Instant::now(),
        visible_at: None,
        hold_after_visible,
        dismiss_sent: false,
    };

    unsafe {
        windows::Win32::UI::WindowsAndMessaging::SetWindowLongPtrW(
            owner,
            windows::Win32::UI::WindowsAndMessaging::GWLP_USERDATA,
            &mut ctx as *mut TimerCtx as isize,
        );
        let _ = cm.QueryContextMenu(hmenu, 0, 1, 0x7FFF, 0);
        let _ = SetTimer(Some(owner), DISMISS_TIMER_ID, 1, None);
        let _ = TrackPopupMenu(
            hmenu,
            TPM_RETURNCMD | TPM_NONOTIFY,
            100,
            100,
            None,
            owner,
            None,
        );
        let _ = KillTimer(Some(owner), DISMISS_TIMER_ID);
        windows::Win32::UI::WindowsAndMessaging::SetWindowLongPtrW(
            owner,
            windows::Win32::UI::WindowsAndMessaging::GWLP_USERDATA,
            0,
        );
        let _ = DestroyMenu(hmenu);
    }

    drop(cm);
    drop(data_obj);
    drop(init);
    pump_messages();
    wait_for_unload(can_unload);

    ctx.visible_at
        .map(|v| v.duration_since(ctx.start))
        .unwrap_or_else(|| Duration::from_millis(ctx.wait_visible_ms))
}

fn main() {
    let dll_path = std::env::args()
        .nth(1)
        .map(PathBuf::from)
        .or_else(find_default_dll)
        .expect("No rightclick_shell.dll found; pass path as first argument");

    let dll_size = std::fs::metadata(&dll_path).expect("stat dll").len();
    println!(
        "Benchmark DLL: {} ({} bytes / {:.1} KiB)",
        dll_path.display(),
        dll_size,
        dll_size as f64 / 1024.0
    );

    unsafe {
        CoInitializeEx(None, COINIT_APARTMENTTHREADED)
            .ok()
            .expect("CoInitializeEx");
    }

    let wic: IWICImagingFactory =
        unsafe { CoCreateInstance(&CLSID_WICImagingFactory, None, CLSCTX_INPROC_SERVER) }
            .expect("WIC factory");

    let tmp_dir = std::env::temp_dir().join("pikapikaview_bench");
    let _ = std::fs::remove_dir_all(&tmp_dir);
    std::fs::create_dir_all(&tmp_dir).expect("create temp bench dir");

    println!("\nGenerating synthetic images in {}...", tmp_dir.display());
    let mut images: Vec<(&ImageSpec, PathBuf, u64)> = Vec::new();
    for spec in IMAGE_SPECS {
        let p = tmp_dir.join(spec.file_name);
        let sz = generate_synthetic_image(&wic, &p, spec).expect("generate image");
        println!(
            "  {} -> {:.2} MiB",
            spec.name,
            sz as f64 / (1024.0 * 1024.0)
        );
        images.push((spec, p, sz));
    }

    // Create a hidden owner window for TrackPopupMenu.
    let hinst = HINSTANCE(
        unsafe { GetModuleHandleW(None) }
            .expect("GetModuleHandleW")
            .0,
    );
    let wc = WNDCLASSW {
        lpfnWndProc: Some(owner_wnd_proc),
        hInstance: hinst,
        lpszClassName: OWNER_CLASS,
        ..Default::default()
    };
    unsafe {
        let _ = RegisterClassW(&wc);
    }
    let owner = unsafe {
        CreateWindowExW(
            Default::default(),
            OWNER_CLASS,
            PCWSTR::null(),
            WS_POPUP,
            0,
            0,
            1,
            1,
            None,
            None,
            Some(hinst),
            None,
        )
    }
    .expect("CreateWindowExW owner");

    let base_before_dll = sample_process(true);
    let dll_wide = path_to_wide_null(&dll_path);
    let module: HMODULE = unsafe { LoadLibraryW(PCWSTR(dll_wide.as_ptr())) }.expect("LoadLibraryW");
    let get_class_ptr =
        unsafe { GetProcAddress(module, PCSTR(c"DllGetClassObject".as_ptr() as *const u8)) }
            .expect("DllGetClassObject");
    let can_unload_ptr =
        unsafe { GetProcAddress(module, PCSTR(c"DllCanUnloadNow".as_ptr() as *const u8)) }
            .expect("DllCanUnloadNow");
    let dll_get_class_object: DllGetClassObjectFn = unsafe { std::mem::transmute(get_class_ptr) };
    let dll_can_unload_now: DllCanUnloadNowFn = unsafe { std::mem::transmute(can_unload_ptr) };

    let idle_after_load = sample_process(true);
    println!(
        "\nIdle (DLL loaded, no menu open): dPrivate = {:+.1} KiB, dWS = {:+.1} KiB, threads = {}",
        kib_diff(idle_after_load.private_bytes, base_before_dll.private_bytes),
        kib_diff(idle_after_load.working_set, base_before_dll.working_set),
        idle_after_load.threads,
    );

    let mut factory_ptr: *mut c_void = ptr::null_mut();
    let hr =
        unsafe { dll_get_class_object(&CLSID_RIGHTCLICK, &IClassFactory::IID, &mut factory_ptr) };
    assert!(
        hr.is_ok() && !factory_ptr.is_null(),
        "DllGetClassObject failed: {hr:?}"
    );
    let factory = unsafe { IClassFactory::from_raw(factory_ptr) };

    // First preview warmup.
    let warm_before = sample_process(false);
    let _ = open_once(
        owner,
        &factory,
        dll_can_unload_now,
        &images[0].1,
        Duration::from_millis(80),
    );
    let warm_after = sample_process(false);
    println!(
        "First preview warmup: dPrivate = {:+.1} KiB, dWS = {:+.1} KiB, CPU = {:.1} ms",
        kib_diff(warm_after.private_bytes, warm_before.private_bytes),
        kib_diff(warm_after.working_set, warm_before.working_set),
        ms_cpu_diff(warm_after.cpu_100ns, warm_before.cpu_100ns),
    );

    // 10-second idle watch-timer test with popup open.
    let idle_open_before = sample_process(false);
    let _ = open_once(
        owner,
        &factory,
        dll_can_unload_now,
        &images[0].1,
        Duration::from_secs(10),
    );
    let idle_open_after = sample_process(false);
    println!(
        "Preview open & idle (10 s watch timer): CPU = {:.1} ms ({:.2}% of 1 core)",
        ms_cpu_diff(idle_open_after.cpu_100ns, idle_open_before.cpu_100ns),
        ms_cpu_diff(idle_open_after.cpu_100ns, idle_open_before.cpu_100ns) / 100.0,
    );

    // Per-image 10-open benchmark.
    println!("\nPer-image benchmark (avg over {OPENS_PER_IMAGE} consecutive opens, warm WIC):");
    println!(
        "{:<24} {:>10} {:>16} {:>16} {:>14}",
        "Image", "File Size", "Avg Visible (ms)", "Avg CPU (ms)", "dPrivate (KiB)"
    );
    for (spec, path, size) in &images {
        let run_start = sample_process(false);
        let mut total_visible_ms = 0.0f64;
        for _ in 0..OPENS_PER_IMAGE {
            let vis = open_once(
                owner,
                &factory,
                dll_can_unload_now,
                path,
                Duration::from_millis(5),
            );
            total_visible_ms += vis.as_secs_f64() * 1000.0;
        }
        let run_end = sample_process(false);
        let avg_vis = total_visible_ms / OPENS_PER_IMAGE as f64;
        let avg_cpu = ms_cpu_diff(run_end.cpu_100ns, run_start.cpu_100ns) / OPENS_PER_IMAGE as f64;
        let d_priv = kib_diff(run_end.private_bytes, run_start.private_bytes);
        println!(
            "{:<24} {:>7.2} MiB {:>16.1} {:>16.1} {:>+14.0}",
            spec.name,
            *size as f64 / (1024.0 * 1024.0),
            avg_vis,
            avg_cpu,
            d_priv,
        );
    }

    drop(factory);
    wait_for_unload(dll_can_unload_now);
    println!(
        "\nFinal DllCanUnloadNow == S_OK: {}",
        unsafe { dll_can_unload_now() } == S_OK
    );

    unsafe {
        let _ = FreeLibrary(module);
        let _ = DestroyWindow(owner);
        drop(wic);
        CoUninitialize();
    }
    let _ = std::fs::remove_dir_all(&tmp_dir);
}
