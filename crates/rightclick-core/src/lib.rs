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
}
