//! Platform-independent core logic for PikaPikaView.

use std::fmt;
use std::fs::{self, File};
use std::io::Read;
use std::path::{Path, PathBuf};

/// Stable COM CLSID string for the PikaPikaView shell extension.
pub const CLSID_RIGHTCLICK_STR: &str = "{A7AA0327-26DA-4EB4-9AEF-E0F214BEDB55}";

/// Stable COM CLSID value (`u128`) matching `CLSID_RIGHTCLICK_STR`.
pub const CLSID_RIGHTCLICK_U128: u128 = 0xA7AA0327_26DA_4EB4_9AEF_E0F214BEDB55;

/// Human-readable registration name for the COM class.
pub const CLSID_RIGHTCLICK_NAME: &str = "PikaPikaView Shell Extension";

/// Context menu item label shown in classic Windows Explorer menus.
pub const MENU_TEXT: &str = "PikaPikaView";

/// Canonical command verb for `IContextMenu::GetCommandString` / `InvokeCommand`.
pub const COMMAND_VERB: &str = "pikapikaview";

/// Help text for the menu item.
pub const COMMAND_HELP_TEXT: &str = "Show PikaPikaView metadata for the selected image";

/// File extensions registered for context-menu previews (lowercase, without leading dot).
pub const SUPPORTED_EXTENSIONS: &[&str] = &[
    "jpg", "jpeg", "png", "bmp", "dib", "gif", "tif", "tiff", "ico", "jxr", "hdp", "wdp",
];

/// Maximum preview bounding box in logical pixels (used starting in Phase 3).
pub const MAX_PREVIEW_DIM: u32 = 256;

/// Upper bound on decoded source pixel count to protect Explorer from decompression bombs.
pub const MAX_SOURCE_PIXELS: u64 = 100_000_000; // 100 MP

/// Supported image formats.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ImageFormat {
    Jpeg,
    Png,
    Bmp,
    Gif,
    Tiff,
    Ico,
    JpegXr,
}

impl ImageFormat {
    /// Returns a display label for the image format.
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Jpeg => "JPEG",
            Self::Png => "PNG",
            Self::Bmp => "BMP",
            Self::Gif => "GIF",
            Self::Tiff => "TIFF",
            Self::Ico => "ICO",
            Self::JpegXr => "JPEG XR",
        }
    }

    /// Returns `true` if the image format may contain an alpha channel.
    pub fn may_have_alpha(self) -> bool {
        !matches!(self, Self::Jpeg | Self::Bmp)
    }
}

impl fmt::Display for ImageFormat {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.as_str())
    }
}

/// Resource bounds to prevent unbounded reads or decodes inside Explorer.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ResourceLimits {
    pub max_file_bytes: u64,
    pub max_preview_dim: u32,
    pub max_source_pixels: u64,
}

impl Default for ResourceLimits {
    fn default() -> Self {
        Self {
            max_file_bytes: 256 * 1024 * 1024, // 256 MiB
            max_preview_dim: MAX_PREVIEW_DIM,
            max_source_pixels: MAX_SOURCE_PIXELS,
        }
    }
}

/// Errors produced by `rightclick-core`.
#[derive(Debug)]
pub enum CoreError {
    Io(std::io::Error),
    NotAFile(PathBuf),
    FileTooLarge { size: u64, limit: u64 },
}

impl fmt::Display for CoreError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Io(err) => write!(f, "I/O error: {err}"),
            Self::NotAFile(path) => write!(f, "Path is not a regular file: {}", path.display()),
            Self::FileTooLarge { size, limit } => {
                write!(f, "File size ({size} bytes) exceeds limit ({limit} bytes)")
            }
        }
    }
}

impl std::error::Error for CoreError {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        match self {
            Self::Io(err) => Some(err),
            _ => None,
        }
    }
}

impl From<std::io::Error> for CoreError {
    fn from(value: std::io::Error) -> Self {
        Self::Io(value)
    }
}

/// Basic metadata gathered for a selected file in Phase 1.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FileMetadata {
    pub path: PathBuf,
    pub file_name: String,
    pub extension: String,
    pub file_size: u64,
    pub detected_format: Option<ImageFormat>,
    pub is_readonly: bool,
    pub dimensions: Option<(u32, u32)>,
}

impl FileMetadata {
    /// Formats a concise multi-line summary suitable for display.
    pub fn format_summary(&self) -> String {
        let format_label = match self.detected_format {
            Some(fmt) => fmt.as_str(),
            None => "Unknown / Unrecognized header",
        };
        let dimensions_line = match self.dimensions {
            Some((w, h)) => format!("{w} × {h} px"),
            None => "Not decoded".to_string(),
        };
        let access = if self.is_readonly {
            "Read-only"
        } else {
            "Read/Write"
        };

        format!(
            "File: {}\nPath: {}\nFormat: {}\nSize: {} ({} bytes)\nDimensions: {}\nAttributes: {}",
            self.file_name,
            self.path.display(),
            format_label,
            format_file_size(self.file_size),
            self.file_size,
            dimensions_line,
            access,
        )
    }
}

/// Checks whether a file path has a supported image extension (case-insensitive).
pub fn is_supported_extension(path: &Path) -> bool {
    let Some(ext) = path.extension().and_then(|e| e.to_str()) else {
        return false;
    };
    SUPPORTED_EXTENSIONS
        .iter()
        .any(|s| s.eq_ignore_ascii_case(ext))
}

/// Detects supported image formats from leading magic bytes.
pub fn detect_format_from_bytes(header: &[u8]) -> Option<ImageFormat> {
    if header.len() >= 8 && header[..8] == [0x89, b'P', b'N', b'G', 0x0D, 0x0A, 0x1A, 0x0A] {
        return Some(ImageFormat::Png);
    }
    if header.len() >= 3 && header[..3] == [0xFF, 0xD8, 0xFF] {
        return Some(ImageFormat::Jpeg);
    }
    if header.len() >= 2 && header[..2] == *b"BM" {
        return Some(ImageFormat::Bmp);
    }
    if header.len() >= 6 && (header[..6] == *b"GIF87a" || header[..6] == *b"GIF89a") {
        return Some(ImageFormat::Gif);
    }
    if header.len() >= 4
        && (header[..4] == [b'I', b'I', 42, 0] || header[..4] == [b'M', b'M', 0, 42])
    {
        return Some(ImageFormat::Tiff);
    }
    if header.len() >= 4 && header[..4] == [0x00, 0x00, 0x01, 0x00] {
        return Some(ImageFormat::Ico);
    }
    if header.len() >= 3 && header[..3] == [b'I', b'I', 0xBC] {
        return Some(ImageFormat::JpegXr);
    }
    None
}

/// Computes an aspect-ratio-preserving size that fits within `(max_w, max_h)`
/// without upscaling small images.
pub fn aspect_fit(src_w: u32, src_h: u32, max_w: u32, max_h: u32) -> Option<(u32, u32)> {
    if src_w == 0 || src_h == 0 || max_w == 0 || max_h == 0 {
        return None;
    }
    if src_w <= max_w && src_h <= max_h {
        return Some((src_w, src_h));
    }

    let scale_w = max_w as f64 / src_w as f64;
    let scale_h = max_h as f64 / src_h as f64;
    let scale = scale_w.min(scale_h);

    let fit_w = ((src_w as f64 * scale).round() as u32).clamp(1, max_w);
    let fit_h = ((src_h as f64 * scale).round() as u32).clamp(1, max_h);
    Some((fit_w, fit_h))
}

/// Formats a byte count into a human-readable IEC unit string.
pub fn format_file_size(bytes: u64) -> String {
    const KIB: f64 = 1024.0;
    const MIB: f64 = KIB * 1024.0;
    const GIB: f64 = MIB * 1024.0;

    let b = bytes as f64;
    if bytes < 1024 {
        format!("{bytes} B")
    } else if b < MIB {
        format!("{:.1} KiB", b / KIB)
    } else if b < GIB {
        format!("{:.2} MiB", b / MIB)
    } else {
        format!("{:.2} GiB", b / GIB)
    }
}

/// Catmull-Rom (Keys bicubic, B=0, C=0.5) reconstruction kernel with support `[-2, 2]`.
#[inline]
fn catmull_rom(x: f64) -> f64 {
    let ax = x.abs();
    if ax < 1.0 {
        (1.5 * ax - 2.5) * ax * ax + 1.0
    } else if ax < 2.0 {
        ((-0.5 * ax + 2.5) * ax - 4.0) * ax + 2.0
    } else {
        0.0
    }
}

/// Lanczos-3 kernel with support `[-3, 3]`, used with widened support for anti-aliased downscales.
#[inline]
fn lanczos3(x: f64) -> f64 {
    let ax = x.abs();
    if ax < 1e-8 {
        1.0
    } else if ax < 3.0 {
        let px = std::f64::consts::PI * ax;
        let px3 = px / 3.0;
        (px.sin() / px) * (px3.sin() / px3)
    } else {
        0.0
    }
}

struct AxisTaps {
    /// Flattened `(start_index, tap_count)` entry for each output coordinate.
    ranges: Vec<(usize, usize)>,
    /// Flattened normalized weights matching `ranges`.
    weights: Vec<f32>,
    min_src: usize,
    max_src: usize,
}

fn build_axis_taps(src_len: usize, src_origin: f64, src_crop: f64, dst_len: usize) -> AxisTaps {
    let scale = dst_len as f64 / src_crop.max(1e-9);
    let downscale = scale < 0.999;
    let kernel_scale = if downscale { scale } else { 1.0 };
    let support = if downscale {
        (3.0 / scale).min(src_len as f64)
    } else {
        2.0
    };

    let approx_taps = (support * 2.0).ceil() as usize + 2;
    let mut ranges = Vec::with_capacity(dst_len);
    let mut weights = Vec::with_capacity(dst_len.saturating_mul(approx_taps));
    let mut min_src = src_len.saturating_sub(1);
    let mut max_src = 0usize;

    let max_idx = (src_len - 1) as isize;
    for i in 0..dst_len {
        let center = src_origin + ((i as f64 + 0.5) / dst_len as f64) * src_crop - 0.5;
        let left = (center - support).ceil() as isize;
        let right = (center + support).floor() as isize;
        let start = left.clamp(0, max_idx) as usize;
        let end = right.clamp(0, max_idx) as usize;

        let weight_start = weights.len();
        let mut sum = 0.0f64;

        // Accumulate clamped border taps directly onto boundary pixels so weights stay exact.
        let mut tap_weights = vec![0.0f64; (end - start) + 1];

        for k in left..=right {
            let d = (k as f64 - center) * kernel_scale;
            let w = if downscale {
                lanczos3(d)
            } else {
                catmull_rom(d)
            };
            if w != 0.0 {
                let idx = k.clamp(0, max_idx) as usize;
                tap_weights[idx - start] += w;
                sum += w;
            }
        }

        if sum.abs() < 1e-12 {
            let nearest = center.round().clamp(0.0, max_idx as f64) as usize;
            let w_offset = weights.len();
            weights.push(1.0);
            ranges.push((nearest, 1));
            min_src = min_src.min(nearest);
            max_src = max_src.max(nearest);
            let _ = w_offset;
        } else {
            let inv_sum = 1.0 / sum;
            for w in tap_weights {
                weights.push((w * inv_sum) as f32);
            }
            let count = weights.len() - weight_start;
            ranges.push((start, count));
            min_src = min_src.min(start);
            max_src = max_src.max(start + count - 1);
        }
    }

    AxisTaps {
        ranges,
        weights,
        min_src,
        max_src,
    }
}

/// Floating-point source sub-rectangle in pixel coordinates for viewport resampling.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ViewportRect {
    pub x: f64,
    pub y: f64,
    pub w: f64,
    pub h: f64,
}

/// Resamples a floating-point sub-rectangle of a top-down premultiplied `32bppPBGRA`
/// image into `dst` (`dst_w × dst_h`) using separable high-quality filtering:
/// - **Catmull-Rom (Keys bicubic)** when upscaling or at 1:1 (sharp, accurate, minimal ringing).
/// - **Widened Lanczos-3** when downscaling (proper anti-aliasing without moiré).
///
/// Both `src` and `dst` must contain at least `w * h * 4` bytes.
/// Preserves the premultiplied alpha invariant (`B, G, R <= A <= 255`).
pub fn resample_pbgra_viewport(
    src: &[u8],
    src_size: (usize, usize),
    crop: ViewportRect,
    dst: &mut [u8],
    dst_size: (usize, usize),
) -> bool {
    let (src_w, src_h) = src_size;
    let (dst_w, dst_h) = dst_size;
    if src_w == 0 || src_h == 0 || dst_w == 0 || dst_h == 0 {
        return false;
    }
    let Some(src_bytes) = src_w.checked_mul(src_h).and_then(|n| n.checked_mul(4)) else {
        return false;
    };
    let Some(dst_bytes) = dst_w.checked_mul(dst_h).and_then(|n| n.checked_mul(4)) else {
        return false;
    };
    if src.len() < src_bytes || dst.len() < dst_bytes {
        return false;
    }
    if crop.w <= 0.0 || crop.h <= 0.0 {
        return false;
    }

    let x_taps = build_axis_taps(src_w, crop.x, crop.w, dst_w);
    let y_taps = build_axis_taps(src_h, crop.y, crop.h, dst_h);

    let row_start = y_taps.min_src;
    let row_count = y_taps.max_src - row_start + 1;
    let Some(horiz_len) = row_count.checked_mul(dst_w) else {
        return false;
    };

    // Pass 1: horizontal filter in full f32 precision over only the visible source rows.
    let mut horiz = vec![[0.0f32; 4]; horiz_len];
    let src_stride = src_w * 4;

    for r in 0..row_count {
        let sy = row_start + r;
        let src_row = &src[sy * src_stride..(sy + 1) * src_stride];
        let out_row = &mut horiz[r * dst_w..(r + 1) * dst_w];

        let mut w_off = 0usize;
        for (dx, &(start, count)) in x_taps.ranges.iter().enumerate() {
            let mut b = 0.0f32;
            let mut g = 0.0f32;
            let mut red = 0.0f32;
            let mut a = 0.0f32;
            let ws = &x_taps.weights[w_off..w_off + count];
            w_off += count;

            let mut p = start * 4;
            for &w in ws {
                b += src_row[p] as f32 * w;
                g += src_row[p + 1] as f32 * w;
                red += src_row[p + 2] as f32 * w;
                a += src_row[p + 3] as f32 * w;
                p += 4;
            }
            out_row[dx] = [b, g, red, a];
        }
    }

    // Pass 2: vertical filter in f32 precision with premultiplied alpha clamping.
    let mut w_off = 0usize;
    let dst_stride = dst_w * 4;
    for (dy, &(start, count)) in y_taps.ranges.iter().enumerate() {
        let dst_row = &mut dst[dy * dst_stride..(dy + 1) * dst_stride];
        let ws = &y_taps.weights[w_off..w_off + count];
        w_off += count;
        let base_r = start - row_start;

        for dx in 0..dst_w {
            let mut b = 0.0f32;
            let mut g = 0.0f32;
            let mut red = 0.0f32;
            let mut a = 0.0f32;
            for (k, &w) in ws.iter().enumerate() {
                let px = horiz[(base_r + k) * dst_w + dx];
                b += px[0] * w;
                g += px[1] * w;
                red += px[2] * w;
                a += px[3] * w;
            }
            let a_clamped = a.clamp(0.0, 255.0);
            let o = dx * 4;
            dst_row[o] = b.clamp(0.0, a_clamped).round() as u8;
            dst_row[o + 1] = g.clamp(0.0, a_clamped).round() as u8;
            dst_row[o + 2] = red.clamp(0.0, a_clamped).round() as u8;
            dst_row[o + 3] = a_clamped.round() as u8;
        }
    }

    true
}

/// Inspects a file's basic filesystem metadata and leading header bytes.
pub fn inspect_file(path: &Path, limits: ResourceLimits) -> Result<FileMetadata, CoreError> {
    let meta = fs::metadata(path)?;
    if !meta.is_file() {
        return Err(CoreError::NotAFile(path.to_path_buf()));
    }

    let file_size = meta.len();
    if file_size > limits.max_file_bytes {
        return Err(CoreError::FileTooLarge {
            size: file_size,
            limit: limits.max_file_bytes,
        });
    }

    let mut header = [0u8; 16];
    let bytes_read = File::open(path)?.read(&mut header)?;
    let detected_format = detect_format_from_bytes(&header[..bytes_read]);

    let file_name = path
        .file_name()
        .map(|n| n.to_string_lossy().into_owned())
        .unwrap_or_else(|| path.display().to_string());
    let extension = path
        .extension()
        .map(|e| e.to_string_lossy().to_ascii_lowercase())
        .unwrap_or_default();

    Ok(FileMetadata {
        path: path.to_path_buf(),
        file_name,
        extension,
        file_size,
        detected_format,
        is_readonly: meta.permissions().readonly(),
        dimensions: None,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn extension_check_is_case_insensitive() {
        assert!(is_supported_extension(Path::new("photo.jpg")));
        assert!(is_supported_extension(Path::new("PHOTO.JPEG")));
        assert!(is_supported_extension(Path::new("icon.PnG")));
        assert!(is_supported_extension(Path::new("bitmap.bmp")));
        assert!(is_supported_extension(Path::new("bitmap.DIB")));
        assert!(is_supported_extension(Path::new("anim.gif")));
        assert!(is_supported_extension(Path::new("scan.tif")));
        assert!(is_supported_extension(Path::new("scan.TIFF")));
        assert!(is_supported_extension(Path::new("app.ico")));
        assert!(is_supported_extension(Path::new("hdr.jxr")));
        assert!(is_supported_extension(Path::new("hdr.hdp")));
        assert!(is_supported_extension(Path::new("hdr.wdp")));
        assert!(!is_supported_extension(Path::new("doc.pdf")));
        assert!(!is_supported_extension(Path::new("noext")));
    }

    #[test]
    fn magic_byte_detection() {
        assert_eq!(
            detect_format_from_bytes(&[0xFF, 0xD8, 0xFF, 0xE0]),
            Some(ImageFormat::Jpeg)
        );
        assert_eq!(
            detect_format_from_bytes(&[0x89, b'P', b'N', b'G', 0x0D, 0x0A, 0x1A, 0x0A, 0x00]),
            Some(ImageFormat::Png)
        );
        assert_eq!(
            detect_format_from_bytes(&[b'B', b'M', 0x00, 0x00]),
            Some(ImageFormat::Bmp)
        );
        assert_eq!(detect_format_from_bytes(b"GIF89a"), Some(ImageFormat::Gif));
        assert_eq!(detect_format_from_bytes(b"GIF87a"), Some(ImageFormat::Gif));
        assert_eq!(
            detect_format_from_bytes(&[b'I', b'I', 42, 0]),
            Some(ImageFormat::Tiff)
        );
        assert_eq!(
            detect_format_from_bytes(&[b'M', b'M', 0, 42]),
            Some(ImageFormat::Tiff)
        );
        assert_eq!(
            detect_format_from_bytes(&[0x00, 0x00, 0x01, 0x00]),
            Some(ImageFormat::Ico)
        );
        assert_eq!(
            detect_format_from_bytes(&[b'I', b'I', 0xBC, 0x01]),
            Some(ImageFormat::JpegXr)
        );
        assert_eq!(detect_format_from_bytes(b"WEBP"), None);
        assert_eq!(detect_format_from_bytes(&[]), None);
    }

    #[test]
    fn aspect_fit_preserves_ratio_without_upscaling() {
        assert_eq!(aspect_fit(100, 50, 256, 256), Some((100, 50)));
        assert_eq!(aspect_fit(2000, 1000, 256, 256), Some((256, 128)));
        assert_eq!(aspect_fit(1000, 2000, 256, 256), Some((128, 256)));
        assert_eq!(aspect_fit(0, 100, 256, 256), None);
    }

    #[test]
    fn file_size_formatting() {
        assert_eq!(format_file_size(0), "0 B");
        assert_eq!(format_file_size(512), "512 B");
        assert_eq!(format_file_size(2048), "2.0 KiB");
        assert_eq!(format_file_size(1_572_864), "1.50 MiB");
    }

    #[test]
    fn inspect_file_reads_header_and_metadata() {
        let mut path = std::env::temp_dir();
        path.push("rightclick_core_test_sample.png");
        let bytes = [0x89u8, b'P', b'N', b'G', 0x0D, 0x0A, 0x1A, 0x0A, 1, 2, 3, 4];
        fs::write(&path, bytes).expect("write temp png");

        let meta = inspect_file(&path, ResourceLimits::default()).expect("inspect temp png");
        let _ = fs::remove_file(&path);

        assert_eq!(meta.detected_format, Some(ImageFormat::Png));
        assert_eq!(meta.file_size, bytes.len() as u64);
        assert_eq!(meta.extension, "png");
    }

    #[test]
    fn resample_preserves_solid_color() {
        let (sw, sh) = (16, 16);
        let src: Vec<u8> = (0..sw * sh).flat_map(|_| [40u8, 120, 200, 255]).collect();
        let (dw, dh) = (64, 48);
        let mut dst = vec![0u8; dw * dh * 4];
        assert!(resample_pbgra_viewport(
            &src,
            (sw, sh),
            ViewportRect {
                x: 0.0,
                y: 0.0,
                w: sw as f64,
                h: sh as f64,
            },
            &mut dst,
            (dw, dh),
        ));
        for px in dst.chunks_exact(4) {
            assert_eq!(px, [40, 120, 200, 255]);
        }
    }

    #[test]
    fn resample_identity_matches_source() {
        let (sw, sh) = (8, 8);
        let mut src = Vec::with_capacity(sw * sh * 4);
        for y in 0..sh {
            for x in 0..sw {
                src.extend_from_slice(&[(x * 32) as u8, (y * 32) as u8, ((x + y) * 16) as u8, 255]);
            }
        }
        let mut dst = vec![0u8; sw * sh * 4];
        assert!(resample_pbgra_viewport(
            &src,
            (sw, sh),
            ViewportRect {
                x: 0.0,
                y: 0.0,
                w: sw as f64,
                h: sh as f64,
            },
            &mut dst,
            (sw, sh),
        ));
        assert_eq!(dst, src);
    }

    #[test]
    fn resample_upscale_is_smooth_not_blocky() {
        // Horizontal black-to-white step edge at x=4.
        let (sw, sh) = (8, 4);
        let mut src = Vec::with_capacity(sw * sh * 4);
        for _y in 0..sh {
            for x in 0..sw {
                let v = if x < 4 { 0u8 } else { 255u8 };
                src.extend_from_slice(&[v, v, v, 255]);
            }
        }
        let (dw, dh) = (64, 16);
        let mut dst = vec![0u8; dw * dh * 4];
        assert!(resample_pbgra_viewport(
            &src,
            (sw, sh),
            ViewportRect {
                x: 0.0,
                y: 0.0,
                w: sw as f64,
                h: sh as f64,
            },
            &mut dst,
            (dw, dh),
        ));
        let mid_row = &dst[(dh / 2) * dw * 4..(dh / 2 + 1) * dw * 4];
        let intermediate = mid_row
            .chunks_exact(4)
            .filter(|px| px[0] > 10 && px[0] < 245)
            .count();
        assert!(
            intermediate >= 4,
            "expected smooth interpolated transition pixels, got {intermediate}"
        );
    }

    #[test]
    fn resample_enforces_premultiplied_alpha_invariant() {
        // High-contrast transparent edge triggers bicubic overshoot lobes.
        let (sw, sh) = (8, 8);
        let mut src = Vec::with_capacity(sw * sh * 4);
        for y in 0..sh {
            for x in 0..sw {
                if (x + y) % 2 == 0 {
                    src.extend_from_slice(&[200, 180, 160, 200]);
                } else {
                    src.extend_from_slice(&[0, 0, 0, 0]);
                }
            }
        }
        let (dw, dh) = (32, 32);
        let mut dst = vec![0u8; dw * dh * 4];
        assert!(resample_pbgra_viewport(
            &src,
            (sw, sh),
            ViewportRect {
                x: 0.0,
                y: 0.0,
                w: sw as f64,
                h: sh as f64,
            },
            &mut dst,
            (dw, dh),
        ));
        for px in dst.chunks_exact(4) {
            assert!(px[0] <= px[3] && px[1] <= px[3] && px[2] <= px[3]);
        }
    }

    #[test]
    fn resample_downscale_averages_checkerboard() {
        let (sw, sh) = (32, 32);
        let mut src = Vec::with_capacity(sw * sh * 4);
        for y in 0..sh {
            for x in 0..sw {
                let v = if (x + y) % 2 == 0 { 0u8 } else { 255u8 };
                src.extend_from_slice(&[v, v, v, 255]);
            }
        }
        let (dw, dh) = (8, 8);
        let mut dst = vec![0u8; dw * dh * 4];
        assert!(resample_pbgra_viewport(
            &src,
            (sw, sh),
            ViewportRect {
                x: 0.0,
                y: 0.0,
                w: sw as f64,
                h: sh as f64,
            },
            &mut dst,
            (dw, dh),
        ));
        // Center pixels should average close to mid-gray (~128), not alias to 0 or 255.
        let center_idx = (4 * dw + 4) * 4;
        let center_v = dst[center_idx];
        assert!(
            (100..=156).contains(&center_v),
            "expected anti-aliased gray near 128, got {center_v}"
        );
    }

    #[test]
    fn resample_rejects_invalid_inputs() {
        let src = vec![0u8; 4 * 4 * 4];
        let mut dst = vec![0u8; 4 * 4 * 4];
        let full = ViewportRect {
            x: 0.0,
            y: 0.0,
            w: 4.0,
            h: 4.0,
        };
        assert!(!resample_pbgra_viewport(
            &src,
            (0, 4),
            full,
            &mut dst,
            (4, 4)
        ));
        assert!(!resample_pbgra_viewport(
            &src,
            (4, 4),
            ViewportRect {
                x: 0.0,
                y: 0.0,
                w: 0.0,
                h: 4.0,
            },
            &mut dst,
            (4, 4),
        ));
        assert!(!resample_pbgra_viewport(
            &src[..8],
            (4, 4),
            full,
            &mut dst,
            (4, 4),
        ));
    }
}
