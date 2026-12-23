//! Windows Imaging Component (WIC) thumbnail decoder.
//!
//! Keeps decoding bounded, preserves aspect ratio, and outputs premultiplied
//! `32bppPBGRA` pixels suitable for direct GDI rendering via `AlphaBlend`,
//! `BitBlt`, or `CreateDIBSection`.

use std::path::Path;
use std::time::Instant;

use rightclick_core::{ImageFormat, MAX_SOURCE_PIXELS, aspect_fit};
use windows::Win32::Foundation::GENERIC_READ;
use windows::Win32::Graphics::Gdi::{
    BI_RGB, BITMAPINFO, BITMAPINFOHEADER, CreateDIBSection, DIB_RGB_COLORS, DeleteObject, HBITMAP,
    HGDIOBJ,
};
use windows::Win32::Graphics::Imaging::{
    CLSID_WICImagingFactory, GUID_ContainerFormatBmp, GUID_ContainerFormatGif,
    GUID_ContainerFormatIco, GUID_ContainerFormatJpeg, GUID_ContainerFormatPng,
    GUID_ContainerFormatTiff, GUID_ContainerFormatWmp, GUID_WICPixelFormat32bppPBGRA,
    IWICBitmapFrameDecode, IWICImagingFactory, WICBitmapDitherTypeNone,
    WICBitmapInterpolationModeFant, WICBitmapInterpolationModeHighQualityCubic,
    WICBitmapPaletteTypeCustom, WICDecodeMetadataCacheOnDemand,
};
use windows::Win32::System::Com::{CLSCTX_INPROC_SERVER, CoCreateInstance};
use windows_core::{GUID, PCWSTR};

use crate::path_to_wide_null;

/// Decoded thumbnail pixels and metadata.
pub struct DecodedThumbnail {
    pub orig_w: u32,
    pub orig_h: u32,
    pub thumb_w: u32,
    pub thumb_h: u32,
    pub format: ImageFormat,
    pub bgra: Vec<u8>,
    pub decode_ms: f64,
}

fn container_to_format(guid: GUID) -> Option<ImageFormat> {
    if guid == GUID_ContainerFormatJpeg {
        Some(ImageFormat::Jpeg)
    } else if guid == GUID_ContainerFormatPng {
        Some(ImageFormat::Png)
    } else if guid == GUID_ContainerFormatBmp {
        Some(ImageFormat::Bmp)
    } else if guid == GUID_ContainerFormatGif {
        Some(ImageFormat::Gif)
    } else if guid == GUID_ContainerFormatTiff {
        Some(ImageFormat::Tiff)
    } else if guid == GUID_ContainerFormatIco {
        Some(ImageFormat::Ico)
    } else if guid == GUID_ContainerFormatWmp {
        Some(ImageFormat::JpegXr)
    } else {
        None
    }
}

struct PrimaryFrame {
    factory: IWICImagingFactory,
    frame: IWICBitmapFrameDecode,
    format: ImageFormat,
    orig_w: u32,
    orig_h: u32,
}

fn open_primary_frame(path: &Path) -> Result<PrimaryFrame, String> {
    let wide_path = path_to_wide_null(path);

    // SAFETY: Standard COM creation of the in-process WIC imaging factory.
    // Caller runs on a COM-initialized thread (Explorer STA).
    let factory: IWICImagingFactory =
        unsafe { CoCreateInstance(&CLSID_WICImagingFactory, None, CLSCTX_INPROC_SERVER) }
            .map_err(|e| format!("WIC factory unavailable: {e}"))?;

    // SAFETY: `wide_path` is a valid NUL-terminated UTF-16 path.
    let decoder = unsafe {
        factory.CreateDecoderFromFilename(
            PCWSTR(wide_path.as_ptr()),
            None,
            GENERIC_READ,
            WICDecodeMetadataCacheOnDemand,
        )
    }
    .map_err(|e| format!("Could not open image: {e}"))?;

    // Reject unsupported container formats even if the file extension was renamed.
    // SAFETY: Valid COM call on initialized decoder.
    let container_guid = unsafe { decoder.GetContainerFormat() }
        .map_err(|e| format!("Could not query image format: {e}"))?;
    let format = container_to_format(container_guid)
        .ok_or_else(|| "Unsupported image container".to_string())?;

    // SAFETY: Reads the primary image frame (index 0).
    let frame = unsafe { decoder.GetFrame(0) }.map_err(|e| format!("Could not read frame: {e}"))?;

    let (mut orig_w, mut orig_h) = (0u32, 0u32);
    // SAFETY: Writes source dimensions into stack variables.
    unsafe { frame.GetSize(&mut orig_w, &mut orig_h) }
        .map_err(|e| format!("Could not read image size: {e}"))?;

    let pixel_count = (orig_w as u64).saturating_mul(orig_h as u64);
    if orig_w == 0 || orig_h == 0 || pixel_count > MAX_SOURCE_PIXELS {
        return Err(format!(
            "Image dimensions out of bounds ({orig_w}×{orig_h})"
        ));
    }

    Ok(PrimaryFrame {
        factory,
        frame,
        format,
        orig_w,
        orig_h,
    })
}

/// Reads an image's primary frame dimensions without scaling or decoding pixel data.
pub fn read_image_dimensions(path: &Path) -> Result<(u32, u32), String> {
    let primary = open_primary_frame(path)?;
    Ok((primary.orig_w, primary.orig_h))
}

/// Decodes a supported image file into a premultiplied `32bppPBGRA` thumbnail bounded
/// by `max_dim × max_dim` physical pixels while preserving aspect ratio.
pub fn decode_thumbnail(path: &Path, max_dim: u32) -> Result<DecodedThumbnail, String> {
    let start = Instant::now();
    if max_dim == 0 {
        return Err("Invalid target thumbnail dimension".to_string());
    }

    let primary = open_primary_frame(path)?;
    let (thumb_w, thumb_h) = aspect_fit(primary.orig_w, primary.orig_h, max_dim, max_dim)
        .ok_or_else(|| "Could not compute thumbnail size".to_string())?;

    // Use Fant area-averaging for aggressive downscales (fast, zero aliasing) and
    // HighQualityCubic for moderate downscales / zoom re-decodes (sharp, accurate).
    let interp = if thumb_w.saturating_mul(2) >= primary.orig_w
        || thumb_h.saturating_mul(2) >= primary.orig_h
    {
        WICBitmapInterpolationModeHighQualityCubic
    } else {
        WICBitmapInterpolationModeFant
    };

    // SAFETY: Creates a WIC scaler and initializes it for the bounded target dimensions.
    let scaler = unsafe { primary.factory.CreateBitmapScaler() }
        .map_err(|e| format!("Could not create scaler: {e}"))?;
    unsafe { scaler.Initialize(&primary.frame, thumb_w, thumb_h, interp) }
        .map_err(|e| format!("Could not scale image: {e}"))?;

    // SAFETY: Converts scaled pixels into premultiplied 32bpp BGRA for GDI rendering.
    let converter = unsafe { primary.factory.CreateFormatConverter() }
        .map_err(|e| format!("Could not create format converter: {e}"))?;
    unsafe {
        converter.Initialize(
            &scaler,
            &GUID_WICPixelFormat32bppPBGRA,
            WICBitmapDitherTypeNone,
            None,
            0.0,
            WICBitmapPaletteTypeCustom,
        )
    }
    .map_err(|e| format!("Could not convert pixel format: {e}"))?;

    let stride = thumb_w.checked_mul(4).ok_or("Stride overflow")?;
    let buffer_len = (stride as usize)
        .checked_mul(thumb_h as usize)
        .ok_or("Buffer size overflow")?;
    let mut bgra = vec![0u8; buffer_len];

    // SAFETY: `bgra` has exact capacity `stride * thumb_h`.
    unsafe { converter.CopyPixels(std::ptr::null(), stride, &mut bgra) }
        .map_err(|e| format!("Could not copy pixels: {e}"))?;

    let decode_ms = start.elapsed().as_secs_f64() * 1000.0;
    Ok(DecodedThumbnail {
        orig_w: primary.orig_w,
        orig_h: primary.orig_h,
        thumb_w,
        thumb_h,
        format: primary.format,
        bgra,
        decode_ms,
    })
}

/// Allocates an uninitialized top-down `32bppPBGRA` GDI DIB section and returns
/// its handle alongside a direct pointer to the backing pixel memory.
pub fn create_dib_section(width: u32, height: u32) -> Option<(HBITMAP, *mut u8)> {
    let _ = width.checked_mul(height)?.checked_mul(4)?;
    if width == 0 || height == 0 {
        return None;
    }

    let bmi = BITMAPINFO {
        bmiHeader: BITMAPINFOHEADER {
            biSize: std::mem::size_of::<BITMAPINFOHEADER>() as u32,
            biWidth: width as i32,
            biHeight: -(height as i32), // top-down DIB
            biPlanes: 1,
            biBitCount: 32,
            biCompression: BI_RGB.0,
            ..Default::default()
        },
        ..Default::default()
    };

    let mut bits_ptr: *mut std::ffi::c_void = std::ptr::null_mut();
    // SAFETY: `bmi` is initialized and `bits_ptr` receives the allocated DIB buffer.
    let hbitmap =
        unsafe { CreateDIBSection(None, &bmi, DIB_RGB_COLORS, &mut bits_ptr, None, 0).ok()? };
    if hbitmap.0.is_null() || bits_ptr.is_null() {
        if !hbitmap.0.is_null() {
            // SAFETY: Releases the incomplete handle before returning.
            unsafe {
                let _ = DeleteObject(HGDIOBJ(hbitmap.0));
            }
        }
        return None;
    }

    Some((hbitmap, bits_ptr as *mut u8))
}

/// Converts premultiplied `32bppPBGRA` pixel data into a top-down GDI DIB section
/// and returns both the `HBITMAP` handle and its writable backing pixel pointer.
pub fn bgra_to_dib(width: u32, height: u32, bgra: &[u8]) -> Option<(HBITMAP, *mut u8)> {
    let expected = (width as usize)
        .checked_mul(height as usize)?
        .checked_mul(4)?;
    if bgra.len() < expected {
        return None;
    }

    let (hbitmap, bits_ptr) = create_dib_section(width, height)?;
    // SAFETY: `CreateDIBSection` allocated `expected` writable bytes and `bgra.len() >= expected`.
    unsafe {
        std::ptr::copy_nonoverlapping(bgra.as_ptr(), bits_ptr, expected);
    }

    Some((hbitmap, bits_ptr))
}

/// Converts premultiplied `32bppPBGRA` pixel data into a top-down GDI `HBITMAP`.
pub fn bgra_to_hbitmap(width: u32, height: u32, bgra: &[u8]) -> Option<HBITMAP> {
    bgra_to_dib(width, height, bgra).map(|(hbitmap, _)| hbitmap)
}
