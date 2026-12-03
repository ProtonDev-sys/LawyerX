//! Image encoding. PNG is the default because screenshots are mostly flat colour and
//! text, where lossless wins. The encoder settings here are chosen by measurement, see
//! docs/benchmarks.md.

use crate::bitmap::Bitmap;
use std::io::Write;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PngEffort {
    /// fdeflate's fixed-code method, run on every core in strips (fastpng.rs): 3.5x faster
    /// than one core for a 2560x1440 monitor. The default: a screenshot should be on disk
    /// before you look for it.
    Fast,
    /// Smaller files, slower. For archiving.
    Small,
}

#[derive(Debug)]
pub enum EncodeError {
    Empty,
    Io(std::io::Error),
    Png(png::EncodingError),
}

impl std::fmt::Display for EncodeError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            EncodeError::Empty => write!(f, "image has no pixels"),
            EncodeError::Io(e) => write!(f, "{e}"),
            EncodeError::Png(e) => write!(f, "{e}"),
        }
    }
}

impl std::error::Error for EncodeError {}

impl From<std::io::Error> for EncodeError {
    fn from(e: std::io::Error) -> Self {
        EncodeError::Io(e)
    }
}

impl From<png::EncodingError> for EncodeError {
    fn from(e: png::EncodingError) -> Self {
        EncodeError::Png(e)
    }
}

/// Encodes to PNG. Opaque images are written as RGB (no alpha channel), which is both
/// smaller and faster than RGBA.
pub fn png<W: Write>(bitmap: &Bitmap, effort: PngEffort, out: W) -> Result<(), EncodeError> {
    if bitmap.width() == 0 || bitmap.height() == 0 {
        return Err(EncodeError::Empty);
    }
    if effort == PngEffort::Fast {
        // Same compression as the png crate's Fast mode, on every core (see fastpng.rs).
        return crate::fastpng::encode(bitmap, out).map_err(EncodeError::Io);
    }
    let opaque = bitmap.is_opaque();
    let mut enc = png::Encoder::new(out, bitmap.width(), bitmap.height());
    enc.set_color(if opaque { png::ColorType::Rgb } else { png::ColorType::Rgba });
    enc.set_depth(png::BitDepth::Eight);
    enc.set_compression(png::Compression::High);
    let mut writer = enc.write_header()?;
    if opaque {
        writer.write_image_data(&bitmap.to_rgb())?;
    } else {
        writer.write_image_data(&bitmap.to_rgba())?;
    }
    writer.finish()?;
    Ok(())
}

/// The png crate's Fast path on one core (fdeflate). Kept for comparison benchmarks.
pub fn png_single_core<W: Write>(bitmap: &Bitmap, out: W) -> Result<(), EncodeError> {
    let opaque = bitmap.is_opaque();
    let mut enc = png::Encoder::new(out, bitmap.width(), bitmap.height());
    enc.set_color(if opaque { png::ColorType::Rgb } else { png::ColorType::Rgba });
    enc.set_depth(png::BitDepth::Eight);
    enc.set_compression(png::Compression::Fast);
    let mut writer = enc.write_header()?;
    writer.write_image_data(&if opaque { bitmap.to_rgb() } else { bitmap.to_rgba() })?;
    writer.finish()?;
    Ok(())
}

/// Encodes to JPEG at `quality` (1-100). Alpha is dropped (JPEG has none).
pub fn jpeg_bytes(bitmap: &Bitmap, quality: u8) -> Result<Vec<u8>, EncodeError> {
    if bitmap.width() == 0 || bitmap.height() == 0 {
        return Err(EncodeError::Empty);
    }
    if bitmap.width() > u16::MAX as u32 || bitmap.height() > u16::MAX as u32 {
        return Err(EncodeError::Io(std::io::Error::other("too large for JPEG (65535 px per side)")));
    }
    let mut out = Vec::with_capacity(bitmap.bgra().len() / 10 + 1024);
    let enc = jpeg_encoder::Encoder::new(&mut out, quality.clamp(1, 100));
    enc.encode(bitmap.bgra(), bitmap.width() as u16, bitmap.height() as u16, jpeg_encoder::ColorType::Bgra).map_err(|e| EncodeError::Io(std::io::Error::other(e.to_string())))?;
    Ok(out)
}

pub fn png_bytes(bitmap: &Bitmap, effort: PngEffort) -> Result<Vec<u8>, EncodeError> {
    // Screenshots compress to roughly a tenth of their raw size; reserve for that.
    let mut out = Vec::with_capacity(bitmap.bgra().len() / 8 + 1024);
    png(bitmap, effort, &mut out)?;
    Ok(out)
}

/// Decodes a PNG into a bitmap. Used by history, the editor's "open file" and tests.
pub fn decode_png(bytes: &[u8]) -> Result<Bitmap, String> {
    let mut decoder = png::Decoder::new(std::io::Cursor::new(bytes));
    decoder.set_transformations(png::Transformations::normalize_to_color8() | png::Transformations::ALPHA);
    let mut reader = decoder.read_info().map_err(|e| e.to_string())?;
    let size = reader.output_buffer_size().ok_or("image too large")?;
    let mut buf = vec![0; size];
    let info = reader.next_frame(&mut buf).map_err(|e| e.to_string())?;
    buf.truncate(info.buffer_size());
    let rgba = match info.color_type {
        png::ColorType::Rgba => buf,
        png::ColorType::GrayscaleAlpha => buf.chunks_exact(2).flat_map(|p| [p[0], p[0], p[0], p[1]]).collect(),
        other => return Err(format!("unexpected colour type after normalisation: {other:?}")),
    };
    Bitmap::from_rgba(info.width, info.height, rgba).ok_or_else(|| "decoded size mismatch".to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn png_round_trips_opaque() {
        let mut b = Bitmap::new(64, 48);
        for y in 0..48 {
            for x in 0..64 {
                b.set_pixel(x, y, [(x * 3) as u8, (y * 5) as u8, (x ^ y) as u8, 255]);
            }
        }
        for effort in [PngEffort::Fast, PngEffort::Small] {
            let bytes = png_bytes(&b, effort).unwrap();
            assert_eq!(decode_png(&bytes).unwrap(), b);
        }
    }

    #[test]
    fn png_round_trips_alpha() {
        let mut b = Bitmap::new(8, 8);
        for y in 0..8 {
            for x in 0..8 {
                b.set_pixel(x, y, [10, 20, 30, (x * 30) as u8]);
            }
        }
        let bytes = png_bytes(&b, PngEffort::Fast).unwrap();
        assert_eq!(decode_png(&bytes).unwrap(), b);
    }

    #[test]
    fn jpeg_is_a_jpeg_and_smaller_for_photos() {
        let mut b = Bitmap::new(320, 200);
        for y in 0..200 {
            for x in 0..320 {
                b.set_pixel(x, y, [(x * 7 + y) as u8, (y * 3) as u8, ((x * y) / 50) as u8, 255]);
            }
        }
        let j = jpeg_bytes(&b, 85).unwrap();
        assert_eq!(&j[..3], &[0xFF, 0xD8, 0xFF], "JPEG start of image");
        assert!(j.len() < png_bytes(&b, PngEffort::Fast).unwrap().len());
        assert!(jpeg_bytes(&Bitmap::new(0, 0), 85).is_err());
    }

    #[test]
    fn empty_image_is_an_error() {
        assert!(matches!(png_bytes(&Bitmap::new(0, 0), PngEffort::Fast), Err(EncodeError::Empty)));
    }
}
