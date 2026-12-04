//! File metadata reader and stripper, ported 1:1 from ShareX 22.5
//! (`ShareX.Tools/Tools/Metadata`): format detection, the per-format readers, and the
//! in-place / temp-file metadata stripper. Group, tag and value strings match ShareX's
//! output with InvariantCulture formatting.

mod asf;
mod image;
mod iso;
mod matroska;
mod riff;
mod strip;
mod tiff;
mod util;
mod xmp;

#[cfg(test)]
mod tests;

use std::panic::{catch_unwind, AssertUnwindSafe};
use std::path::Path;
use std::time::UNIX_EPOCH;

use util::{extension, file_name, n0, Collector, DateTime, Src};

#[derive(Clone, Debug, PartialEq)]
pub struct MetaValue {
    pub group: String,
    pub tag: String,
    pub value: String,
}

/// `MetadataService_Selected_file_not_found`.
const FILE_NOT_FOUND: &str = "The selected file could not be found.";

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Format {
    Unknown,
    Jpeg,
    Png,
    Gif,
    Bmp,
    Tiff,
    WebP,
    Icon,
    IsoBaseMedia,
    Matroska,
    Avi,
    Asf,
}

impl Format {
    /// MetadataFormatExtensions.CanStripMetadata.
    fn can_strip(self) -> bool {
        matches!(
            self,
            Format::Jpeg
                | Format::Png
                | Format::Gif
                | Format::WebP
                | Format::IsoBaseMedia
                | Format::Matroska
                | Format::Avi
                | Format::Asf
        )
    }
}

pub(crate) const ASF_HEADER_GUID: [u8; 16] =
    [0x30, 0x26, 0xB2, 0x75, 0x8E, 0x66, 0xCF, 0x11, 0xA6, 0xD9, 0x00, 0xAA, 0x00, 0x62, 0xCE, 0x6C];

/// MetadataFormatDetector.Detect.
pub(crate) fn detect(path: &Path) -> Result<Format, String> {
    let mut src = Src::open(path)?;
    let mut header = [0u8; 32];
    let count = src.read(&mut header)?;
    let data = &header[..count];
    let riff_kind = |kind: &[u8]| data.len() >= 12 && &data[..4] == b"RIFF" && &data[8..12] == kind;

    if data.starts_with(&[0xFF, 0xD8]) {
        return Ok(Format::Jpeg);
    }
    if data.starts_with(&[0x89, 0x50, 0x4E, 0x47, 0x0D, 0x0A, 0x1A, 0x0A]) {
        return Ok(Format::Png);
    }
    if data.starts_with(b"GIF87a") || data.starts_with(b"GIF89a") {
        return Ok(Format::Gif);
    }
    if data.starts_with(b"BM") {
        return Ok(Format::Bmp);
    }
    if data.starts_with(&[0x49, 0x49, 0x2A, 0x00]) || data.starts_with(&[0x4D, 0x4D, 0x00, 0x2A]) {
        return Ok(Format::Tiff);
    }
    if riff_kind(b"WEBP") {
        return Ok(Format::WebP);
    }
    if riff_kind(b"AVI ") {
        return Ok(Format::Avi);
    }
    if data.starts_with(&[0x00, 0x00, 0x01, 0x00]) || data.starts_with(&[0x00, 0x00, 0x02, 0x00]) {
        return Ok(Format::Icon);
    }
    if data.starts_with(&[0x1A, 0x45, 0xDF, 0xA3]) {
        return Ok(Format::Matroska);
    }
    if data.starts_with(&ASF_HEADER_GUID) {
        return Ok(Format::Asf);
    }
    if data.len() >= 12 && &data[4..8] == b"ftyp" {
        return Ok(Format::IsoBaseMedia);
    }
    if extension(path).eq_ignore_ascii_case(".mov") && data.len() >= 8 {
        let box_type = &data[4..8];
        if box_type == b"moov" || box_type == b"mdat" || box_type == b"wide" || box_type == b"free" {
            return Ok(Format::IsoBaseMedia);
        }
    }
    Ok(Format::Unknown)
}

/// MetadataReader.Read: every value ShareX lists for the file, in ShareX's order.
///
/// The "File System" Created/Modified times are shown in UTC (`+00:00`); use
/// [`read_with_local_offset`] to show them in local time as ShareX does.
pub fn read(path: &Path) -> Result<Vec<MetaValue>, String> {
    read_with_local_offset(path, &|_| 0)
}

/// [`read`] with the local time zone supplied by the caller: `utc_offset(unix_seconds)`
/// returns the UTC offset in seconds that applies at that instant (DST-aware callers can
/// return a different offset per date). lx-core has no time-zone access of its own.
pub fn read_with_local_offset(path: &Path, utc_offset: &dyn Fn(i64) -> i32) -> Result<Vec<MetaValue>, String> {
    if !path.is_file() {
        return Err(FILE_NOT_FOUND.into());
    }
    match catch_unwind(AssertUnwindSafe(|| read_inner(path, utc_offset))) {
        Ok(result) => result,
        Err(_) => Err("Index was outside the bounds of the array.".into()),
    }
}

fn read_inner(path: &Path, utc_offset: &dyn Fn(i64) -> i32) -> Result<Vec<MetaValue>, String> {
    let format = detect(path)?;
    let info = std::fs::metadata(path).map_err(util::io_err)?;
    let ext = extension(path);
    let mut metadata = Collector::new();

    metadata.add("File", "File Name", file_name(path));
    metadata.add("File", "File Size", format_file_size(info.len()));
    metadata.add("File", "File Type", format_name(format, &ext));
    metadata.add("File", "File Type Extension", upper_invariant(ext.trim_start_matches('.')));
    metadata.add("File", "MIME Type", mime_type(format, &ext));
    let local = |time: std::io::Result<std::time::SystemTime>| -> Option<DateTime> {
        let time = time.ok()?;
        let (seconds, nanos) = match time.duration_since(UNIX_EPOCH) {
            Ok(after) => (after.as_secs() as i64, after.subsec_nanos()),
            Err(before) => {
                let before = before.duration();
                let mut seconds = -(before.as_secs() as i64);
                let mut nanos = before.subsec_nanos();
                if nanos > 0 {
                    seconds -= 1;
                    nanos = 1_000_000_000 - nanos;
                }
                (seconds, nanos)
            }
        };
        DateTime::local_from_unix(seconds, nanos, utc_offset(seconds))
    };
    metadata.add_date("File System", "Created", local(info.created()));
    metadata.add_date("File System", "Modified", local(info.modified()));

    match format {
        Format::Jpeg | Format::Png | Format::Gif | Format::Bmp | Format::Tiff | Format::WebP | Format::Icon => {
            image::read(path, format, &mut metadata)?
        }
        Format::IsoBaseMedia => iso::read(path, &mut metadata)?,
        Format::Matroska => matroska::read(path, &mut metadata)?,
        Format::Avi => riff::read_avi(path, &mut metadata)?,
        Format::Asf => asf::read(path, &mut metadata)?,
        Format::Unknown => {}
    }

    if let Some(error) = metadata.fail.take() {
        return Err(error);
    }
    Ok(metadata.into_items())
}

/// MetadataService.CanStripMetadata.
pub fn can_strip(path: &Path) -> bool {
    if !path.is_file() {
        return false;
    }
    match detect(path) {
        Ok(Format::IsoBaseMedia) => strip::is_iso_video_path(path),
        Ok(format) => format.can_strip(),
        Err(_) => false,
    }
}

/// MetadataStripper.Strip: removes the non-essential metadata in place, as ShareX does.
/// JPEG, PNG and GIF are rewritten through a temporary file next to the original that
/// then replaces it (only when something was removed); the other formats are patched in
/// place without changing the file length.
pub fn strip(path: &Path) -> Result<(), String> {
    if !path.is_file() {
        return Err(FILE_NOT_FOUND.into());
    }
    match catch_unwind(AssertUnwindSafe(|| strip::strip(path))) {
        Ok(result) => result,
        Err(_) => Err("Index was outside the bounds of the array.".into()),
    }
}

fn format_name(format: Format, ext: &str) -> &'static str {
    match format {
        Format::Jpeg => "JPEG",
        Format::Png => "PNG",
        Format::Gif => "GIF",
        Format::Bmp => "BMP",
        Format::Tiff => "TIFF",
        Format::WebP => "WebP",
        Format::Icon => "Windows icon",
        Format::IsoBaseMedia => match ext.to_lowercase().as_str() {
            ".mov" => "QuickTime",
            ".3gp" | ".3g2" => "3GPP",
            ".heic" | ".heif" => "HEIF",
            ".avif" => "AVIF",
            _ => "ISO Base Media",
        },
        Format::Matroska => "Matroska / WebM",
        Format::Avi => "AVI",
        Format::Asf => "ASF / Windows Media",
        Format::Unknown => "Unknown",
    }
}

fn mime_type(format: Format, ext: &str) -> &'static str {
    match format {
        Format::Jpeg => "image/jpeg",
        Format::Png => "image/png",
        Format::Gif => "image/gif",
        Format::Bmp => "image/bmp",
        Format::Tiff => "image/tiff",
        Format::WebP => "image/webp",
        Format::Icon => "image/x-icon",
        Format::Matroska => "video/x-matroska",
        Format::Avi => "video/x-msvideo",
        Format::Asf => "video/x-ms-asf",
        Format::IsoBaseMedia => match ext.to_lowercase().as_str() {
            ".mov" => "video/quicktime",
            ".3gp" => "video/3gpp",
            ".3g2" => "video/3gpp2",
            ".heic" | ".heif" => "image/heif",
            ".avif" => "image/avif",
            _ => "video/mp4",
        },
        Format::Unknown => "application/octet-stream",
    }
}

/// `ToUpperInvariant`: one-to-one simple case mapping (no `ß` to `SS` expansion).
fn upper_invariant(text: &str) -> String {
    text.chars()
        .map(|c| {
            let mut upper = c.to_uppercase();
            match (upper.next(), upper.next()) {
                (Some(single), None) => single,
                _ => c,
            }
        })
        .collect()
}

/// MetadataReader.FormatFileSize.
fn format_file_size(bytes: u64) -> String {
    const UNITS: [&str; 5] = ["B", "KiB", "MiB", "GiB", "TiB"];
    let mut size = bytes as f64;
    let mut unit = 0;
    while size >= 1024.0 && unit < UNITS.len() - 1 {
        size /= 1024.0;
        unit += 1;
    }
    if unit == 0 {
        format!("{bytes} B")
    } else {
        format!("{} {} ({} bytes)", util::fixed(size, 1, 0, 2), UNITS[unit], n0(bytes as i128))
    }
}
