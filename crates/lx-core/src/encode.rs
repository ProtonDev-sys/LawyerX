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
    /// Real deflate at level 9, on every core: a few percent smaller, several times slower.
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
    // Both on every core (see fastpng.rs). Measured on real screen content, deflate level 9
    // saves only a few percent over the fixed code, at many times the work; it is offered for
    // archiving, not used by default.
    let mode = match effort {
        PngEffort::Fast => crate::fastpng::Mode::Fixed,
        PngEffort::Small => crate::fastpng::Mode::Deflate(9),
    };
    crate::fastpng::encode_with(bitmap, out, mode).map_err(EncodeError::Io)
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

/// JPEG chroma subsampling (ImageSettings.ImageJPEGSubsampling).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Subsampling {
    S420,
    S422,
    S444,
}

impl Subsampling {
    fn factor(self) -> jpeg_encoder::SamplingFactor {
        match self {
            Subsampling::S420 => jpeg_encoder::SamplingFactor::F_2_2,
            Subsampling::S422 => jpeg_encoder::SamplingFactor::F_2_1,
            Subsampling::S444 => jpeg_encoder::SamplingFactor::F_1_1,
        }
    }

    /// The MCU's width and height in pixels.
    fn mcu(self) -> (usize, usize) {
        match self {
            Subsampling::S420 => (16, 16),
            Subsampling::S422 => (16, 8),
            Subsampling::S444 => (8, 8),
        }
    }
}

/// Encodes to JPEG at `quality` (1-100). Alpha is dropped (JPEG has none).
pub fn jpeg_bytes(bitmap: &Bitmap, quality: u8) -> Result<Vec<u8>, EncodeError> {
    jpeg_with(bitmap, quality, None)
}

/// SkiaImageHelpers.SaveJPEGAutoQuality(limit, 2, 70, 100): from quality 100 down in steps of
/// 2 to 70, the first that fits in `limit` bytes (else the one at 70).
pub fn jpeg_auto_quality(bitmap: &Bitmap, limit: u64, sampling: Option<Subsampling>) -> Result<Vec<u8>, EncodeError> {
    let mut last = Err(EncodeError::Empty);
    for q in (70..=100u8).rev().step_by(2) {
        last = jpeg_with(bitmap, q, sampling);
        if last.as_ref().is_ok_and(|v| v.len() as u64 <= limit) {
            break;
        }
    }
    last
}

/// JPEG with a chroma subsampling (None: 4:2:0 below quality 90, else 4:4:4).
pub fn jpeg_with(bitmap: &Bitmap, quality: u8, sampling: Option<Subsampling>) -> Result<Vec<u8>, EncodeError> {
    if bitmap.width() == 0 || bitmap.height() == 0 {
        return Err(EncodeError::Empty);
    }
    if bitmap.width() > u16::MAX as u32 || bitmap.height() > u16::MAX as u32 {
        return Err(EncodeError::Io(std::io::Error::other("too large for JPEG (65535 px per side)")));
    }
    let quality = quality.clamp(1, 100);
    // Transparent parts become white, not black (TaskHelpers.cs:445).
    let white = bitmap.on_white();
    let bitmap: &Bitmap = &white;
    let (w, h) = (bitmap.width() as usize, bitmap.height() as usize);
    // As the encoder chooses by itself: 4:2:0 below quality 90, else full colour; or as asked.
    // Its blocks of pixels (MCUs) are then 16 or 8 px wide and tall.
    let sampling = sampling.unwrap_or(if quality < 90 { Subsampling::S420 } else { Subsampling::S444 });
    let (mcu_w, mcu) = sampling.mcu();
    let per_row = w.div_ceil(mcu_w);
    let mcu_rows = h.div_ceil(mcu);
    let cores = std::thread::available_parallelism().map(|n| n.get()).unwrap_or(4).min(8);
    // Under ~0.5 MP one core is quicker than starting threads. A restart interval is at
    // most 65535 MCUs, which caps how many rows of them a strip may hold.
    let strips = if w * h < 500_000 { 1 } else { cores.min(mcu_rows) };
    let rows_per = mcu_rows.div_ceil(strips).min(u16::MAX as usize / per_row).max(1);
    let strips = mcu_rows.div_ceil(rows_per);
    if strips == 1 {
        return jpeg_strip(bitmap.bgra(), w, h, quality, sampling, None);
    }
    // Strips of whole MCU rows, encoded on separate cores, each restarting its prediction
    // as a restart marker requires; then one header and the strips joined by RSTn
    // markers. The encoder works one row of MCUs at a time (no filtering across rows), so
    // the result is byte for byte what it writes for the whole image with that restart
    // interval (`parallel_jpeg_matches_one_pass`).
    let interval = (rows_per * per_row) as u16;
    let stride = w * 4;
    let parts: Vec<Result<Vec<u8>, EncodeError>> = std::thread::scope(|s| {
        let handles: Vec<_> = (0..strips)
            .map(|i| {
                let (y0, y1) = (i * rows_per * mcu, ((i + 1) * rows_per * mcu).min(h));
                let px = &bitmap.bgra()[y0 * stride..y1 * stride];
                s.spawn(move || jpeg_strip(px, w, y1 - y0, quality, sampling, Some(interval)))
            })
            .collect();
        handles.into_iter().map(|h| h.join().unwrap_or_else(|_| Err(EncodeError::Io(std::io::Error::other("JPEG strip encoder panicked"))))).collect()
    });
    let parts = parts.into_iter().collect::<Result<Vec<_>, _>>()?;
    join_jpeg_strips(&parts, h as u16).ok_or_else(|| EncodeError::Io(std::io::Error::other("unexpected JPEG strip layout")))
}

/// One complete JPEG of `h` rows of BGRA pixels.
fn jpeg_strip(px: &[u8], w: usize, h: usize, quality: u8, sampling: Subsampling, restart_interval: Option<u16>) -> Result<Vec<u8>, EncodeError> {
    let mut out = Vec::with_capacity(px.len() / 10 + 1024);
    let mut enc = jpeg_encoder::Encoder::new(&mut out, quality);
    enc.set_sampling_factor(sampling.factor());
    if let Some(n) = restart_interval {
        enc.set_restart_interval(n);
    }
    enc.encode(px, w as u16, h as u16, jpeg_encoder::ColorType::Bgra).map_err(|e| EncodeError::Io(std::io::Error::other(e.to_string())))?;
    Ok(out)
}

/// Joins strips encoded with one restart interval each: the first strip's headers (its
/// frame height set to `height`), then each strip's entropy-coded data, with RST0..RST7
/// markers in turn between them, then the end marker.
fn join_jpeg_strips(parts: &[Vec<u8>], height: u16) -> Option<Vec<u8>> {
    // Offset of the frame header and of the first byte after the scan header.
    fn layout(j: &[u8]) -> Option<(Option<usize>, usize)> {
        if j.get(..2)? != [0xFF, 0xD8] || j.get(j.len() - 2..)? != [0xFF, 0xD9] {
            return None;
        }
        let (mut at, mut sof) = (2, None);
        loop {
            if *j.get(at)? != 0xFF {
                return None;
            }
            let marker = *j.get(at + 1)?;
            let len = u16::from_be_bytes([*j.get(at + 2)?, *j.get(at + 3)?]) as usize;
            if marker == 0xC0 {
                sof = Some(at);
            }
            if marker == 0xDA {
                return Some((sof, at + 2 + len));
            }
            at += 2 + len;
        }
    }
    let mut out = Vec::with_capacity(parts.iter().map(|p| p.len()).sum());
    for (i, p) in parts.iter().enumerate() {
        let (sof, data) = layout(p)?;
        if i == 0 {
            out.extend_from_slice(&p[..data]);
            // Baseline frame header: FF C0, length, precision, then the height.
            let at = sof? + 5;
            out[at..at + 2].copy_from_slice(&height.to_be_bytes());
        } else {
            out.extend_from_slice(&[0xFF, 0xD0 + ((i - 1) % 8) as u8]);
        }
        out.extend_from_slice(&p[data..p.len() - 2]);
    }
    out.extend_from_slice(&[0xFF, 0xD9]);
    Some(out)
}

/// ShareX's PNG settings: compression level 0-9 (1 is LawyerX's fast fixed code), the filter
/// (None: the best per row; else None, Sub, Up, Average, Paeth as 0-4), and the alpha channel
/// (None: only when needed; Some(true) 32 bit; Some(false) 24 bit).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct PngSettings {
    pub level: u8,
    pub filter: Option<u8>,
    pub alpha: Option<bool>,
}

impl Default for PngSettings {
    fn default() -> Self {
        Self { level: 1, filter: None, alpha: None }
    }
}

pub fn png_with(bitmap: &Bitmap, s: &PngSettings) -> Result<Vec<u8>, EncodeError> {
    if bitmap.width() == 0 || bitmap.height() == 0 {
        return Err(EncodeError::Empty);
    }
    let mode = if s.level == 1 { crate::fastpng::Mode::Fixed } else { crate::fastpng::Mode::Deflate(s.level.min(9)) };
    let mut out = Vec::with_capacity(bitmap.bgra().len() / 8 + 1024);
    crate::fastpng::encode_opts(bitmap, &mut out, mode, &crate::fastpng::Opts { filter: s.filter, alpha: s.alpha })?;
    Ok(out)
}

/// WebP through libwebp (SkiaImageHelpers.SaveWebP): lossless with a compression effort
/// (0-100), or lossy at a quality (0-100).
pub fn webp_bytes(bitmap: &Bitmap, lossless: bool, quality_or_effort: u8) -> Result<Vec<u8>, EncodeError> {
    use libwebp_sys as w;
    let (wd, ht) = (bitmap.width(), bitmap.height());
    if wd == 0 || ht == 0 {
        return Err(EncodeError::Empty);
    }
    if wd > 16383 || ht > 16383 {
        return Err(EncodeError::Io(std::io::Error::other("too large for WebP (16383 px per side)")));
    }
    let fail = |what: &str| EncodeError::Io(std::io::Error::other(format!("WebP: {what}")));
    unsafe {
        let mut config = w::WebPConfig::new().map_err(|_| fail("no encoder configuration"))?;
        config.lossless = i32::from(lossless);
        config.quality = quality_or_effort.min(100) as f32;
        config.method = if lossless { (quality_or_effort.min(100) as i32 * 6 + 50) / 100 } else { 4 };
        if w::WebPValidateConfig(&config) == 0 {
            return Err(fail("invalid configuration"));
        }
        let mut pic = w::WebPPicture::new().map_err(|_| fail("no picture"))?;
        pic.use_argb = i32::from(lossless);
        pic.width = wd as i32;
        pic.height = ht as i32;
        if w::WebPPictureImportBGRA(&mut pic, bitmap.bgra().as_ptr(), (wd * 4) as i32) == 0 {
            w::WebPPictureFree(&mut pic);
            return Err(fail("out of memory"));
        }
        let mut writer = std::mem::zeroed::<w::WebPMemoryWriter>();
        w::WebPMemoryWriterInit(&mut writer);
        pic.writer = Some(w::WebPMemoryWrite);
        pic.custom_ptr = &mut writer as *mut _ as *mut std::ffi::c_void;
        let ok = w::WebPEncode(&config, &mut pic) != 0;
        let out = if ok && !writer.mem.is_null() { std::slice::from_raw_parts(writer.mem, writer.size).to_vec() } else { Vec::new() };
        w::WebPMemoryWriterClear(&mut writer);
        w::WebPPictureFree(&mut pic);
        if ok { Ok(out) } else { Err(fail("encoding failed")) }
    }
}

pub fn png_bytes(bitmap: &Bitmap, effort: PngEffort) -> Result<Vec<u8>, EncodeError> {
    // Screenshots compress to roughly a tenth of their raw size; reserve for that.
    let mut out = Vec::with_capacity(bitmap.bgra().len() / 8 + 1024);
    png(bitmap, effort, &mut out)?;
    Ok(out)
}

/// A 32-bit top-down BMP (BITMAPINFOHEADER, BI_RGB), as Windows writes for "Save as BMP".
pub fn bmp_bytes(bitmap: &Bitmap) -> Vec<u8> {
    let (w, h) = (bitmap.width(), bitmap.height());
    let data = bitmap.bgra();
    let size = 14 + 40 + data.len();
    let mut out = Vec::with_capacity(size);
    out.extend_from_slice(b"BM");
    out.extend_from_slice(&(size as u32).to_le_bytes());
    out.extend_from_slice(&[0; 4]);
    out.extend_from_slice(&54u32.to_le_bytes());
    out.extend_from_slice(&40u32.to_le_bytes());
    out.extend_from_slice(&(w as i32).to_le_bytes());
    out.extend_from_slice(&(-(h as i32)).to_le_bytes());
    out.extend_from_slice(&1u16.to_le_bytes());
    out.extend_from_slice(&32u16.to_le_bytes());
    out.extend_from_slice(&0u32.to_le_bytes());
    out.extend_from_slice(&(data.len() as u32).to_le_bytes());
    out.extend_from_slice(&[0; 16]);
    out.extend_from_slice(data);
    out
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
    fn webp_and_png_options_write_files_their_readers_take() {
        let mut b = Bitmap::new(33, 17);
        for y in 0..17 {
            for x in 0..33 {
                b.set_pixel(x, y, [(x * 7) as u8, (y * 15) as u8, 100, if x < 3 { 0 } else { 255 }]);
            }
        }
        for lossless in [true, false] {
            let wp = webp_bytes(&b, lossless, 80).unwrap();
            assert_eq!((&wp[..4], &wp[8..12]), (&b"RIFF"[..], &b"WEBP"[..]));
        }
        let png = png_with(&b, &PngSettings { level: 9, filter: Some(4), alpha: Some(false) }).unwrap();
        let dec = png::Decoder::new(std::io::Cursor::new(png)).read_info().unwrap();
        assert_eq!(dec.info().color_type, png::ColorType::Rgb, "24 bit: no alpha");
    }

    #[test]
    fn bmp_has_its_header_and_pixels_top_down() {
        let b = Bitmap::filled(3, 2, [1, 2, 3, 255]);
        let v = bmp_bytes(&b);
        assert_eq!(&v[..2], b"BM");
        assert_eq!(v.len(), 54 + 3 * 2 * 4);
        assert_eq!(u32::from_le_bytes(v[2..6].try_into().unwrap()) as usize, v.len());
        assert_eq!(i32::from_le_bytes(v[22..26].try_into().unwrap()), -2, "top-down");
        assert_eq!(&v[54..58], &[1, 2, 3, 255]);
    }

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

    /// A 2560x1440 screen-like image: flat panels, text-like strokes and a photo area.
    pub(crate) fn screen_like() -> Bitmap {
        let (w, h) = (2560u32, 1440u32);
        let mut b = Bitmap::filled(w, h, [245, 245, 245, 255]);
        let mut seed = 7u32;
        for y in 0..h {
            for x in 0..w {
                let px = if x < 300 {
                    [40, 40, 48, 255]
                } else if x > 1600 && y > 300 && y < 1100 {
                    seed = seed.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
                    [(x / 5 + (seed >> 28)) as u8, (y / 4) as u8, ((x + y) / 9) as u8, 255]
                } else if (y / 6) % 4 == 0 && (x * 7 + y) % 11 < 5 {
                    [20, 20, 20, 255]
                } else {
                    continue;
                };
                b.set_pixel(x, y, px);
            }
        }
        b
    }

    #[test]
    fn parallel_jpeg_matches_one_pass() {
        // Odd sizes (partial MCUs at the right and bottom), both MCU sizes, and a width
        // whose MCU count makes the restart-interval cap matter.
        for (w, h, q) in [(2560u32, 1440u32, 85u8), (1283, 777, 85), (1283, 777, 95), (9000, 300, 80)] {
            let mut b = Bitmap::new(w, h);
            let mut seed = w ^ h;
            for y in 0..h {
                for x in 0..w {
                    seed = seed.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
                    b.set_pixel(x, y, [(x / 3 + (seed >> 29)) as u8, (y / 2) as u8, ((x ^ y) / 4) as u8, 255]);
                }
            }
            let joined = jpeg_bytes(&b, q).unwrap();
            // What the encoder writes in one pass with the same restart interval.
            let mcu = if q < 90 { 16 } else { 8 };
            let (per_row, rows) = ((w as usize).div_ceil(mcu), (h as usize).div_ceil(mcu));
            let cores = std::thread::available_parallelism().map(|n| n.get()).unwrap_or(4).min(8);
            let rows_per = rows.div_ceil(cores.min(rows)).min(u16::MAX as usize / per_row).max(1);
            let sampling = if q < 90 { Subsampling::S420 } else { Subsampling::S444 };
            let one = jpeg_strip(b.bgra(), w as usize, h as usize, q, sampling, Some((rows_per * per_row) as u16)).unwrap();
            assert!(joined == one, "{w}x{h} q{q}: {} vs {} bytes", joined.len(), one.len());
        }
    }

    /// `cargo test -p lx-core --release jpeg_speed -- --ignored --nocapture`
    #[test]
    #[ignore]
    fn jpeg_speed() {
        let b = screen_like();
        let mut v: Vec<f64> = (0..10)
            .map(|_| {
                let t = std::time::Instant::now();
                std::hint::black_box(jpeg_bytes(&b, 85).unwrap());
                t.elapsed().as_secs_f64() * 1000.0
            })
            .collect();
        v.sort_by(|a, b| a.partial_cmp(b).unwrap());
        println!("JPEG 2560x1440 q85: median {:.2} ms, {} KB", v[5], jpeg_bytes(&b, 85).unwrap().len() / 1024);
    }
}
