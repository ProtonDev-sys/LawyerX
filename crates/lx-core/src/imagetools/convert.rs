//! Encoding with the options ShareX's Image converter offers (spec section 4): PNG bit depth,
//! compression level and filter; JPEG quality and chroma subsampling; BMP bit depth; GIF
//! quality. WebP is not encoded (no encoder yet).

use super::draw::flatten;
use crate::bitmap::Bitmap;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Format {
    #[default]
    Png,
    Jpeg,
    Webp,
    Gif,
    Bmp,
}

impl Format {
    pub const ALL: [Format; 5] = [Format::Png, Format::Jpeg, Format::Webp, Format::Gif, Format::Bmp];

    pub fn extension(self) -> &'static str {
        match self {
            Format::Png => "png",
            Format::Jpeg => "jpg",
            Format::Webp => "webp",
            Format::Gif => "gif",
            Format::Bmp => "bmp",
        }
    }

    /// Every format can be written (WebP through libwebp).
    pub fn can_encode(self) -> bool {
        true
    }
}

/// `PNGBitDepth` as the converter lists it (Automatic, Bit32, Bit24).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Depth {
    #[default]
    Automatic,
    Bit32,
    Bit24,
}

/// `SKPngEncoderFilterFlags` as the converter lists them.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum PngFilter {
    #[default]
    Automatic,
    None,
    Sub,
    Up,
    Average,
    Paeth,
}

/// `SKJpegEncoderDownsample`.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Subsampling {
    #[default]
    S420,
    S422,
    S444,
}

/// `GIFQuality`.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum GifQuality {
    Default,
    Bit8,
    Bit4,
    Grayscale,
    #[default]
    Adaptive,
}

impl GifQuality {
    pub const ALL: [GifQuality; 5] = [GifQuality::Default, GifQuality::Bit8, GifQuality::Bit4, GifQuality::Grayscale, GifQuality::Adaptive];
}

/// Everything the converter's encoders take (`CVVM:245-286`).
#[derive(Clone, Debug, PartialEq)]
pub struct Options {
    pub format: Format,
    /// JPEG and lossy WebP quality, 0..100.
    pub quality: u8,
    pub webp_lossless: bool,
    pub webp_effort: u8,
    /// 0 = stored, 1 = fastest .. 9 = smallest.
    pub png_level: u8,
    pub png_filter: PngFilter,
    pub png_depth: Depth,
    pub bmp_depth: Depth,
    pub subsampling: Subsampling,
    pub gif_quality: GifQuality,
    /// R, G, B used under transparent pixels where the output has no alpha.
    pub background: [u8; 3],
}

impl Default for Options {
    /// The converter's defaults (`CVVM:66-105`).
    fn default() -> Self {
        Self { format: Format::Png, quality: 90, webp_lossless: false, webp_effort: 75, png_level: 1, png_filter: PngFilter::Automatic, png_depth: Depth::Automatic, bmp_depth: Depth::Bit24, subsampling: Subsampling::S420, gif_quality: GifQuality::Adaptive, background: [255, 255, 255] }
    }
}

/// Encodes `img` as `opts` asks (`CVS:134-181`).
pub fn encode(img: &Bitmap, opts: &Options) -> Result<Vec<u8>, String> {
    if img.width() == 0 || img.height() == 0 {
        return Err("The source image is empty.".into());
    }
    match opts.format {
        Format::Png => {
            let flat;
            let src = if opts.png_depth == Depth::Bit24 {
                flat = flatten(img, opts.background);
                &flat
            } else {
                img
            };
            png(src, opts.png_depth, opts.png_level, opts.png_filter)
        }
        Format::Jpeg => jpeg(&flatten(img, opts.background), opts.quality, opts.subsampling),
        Format::Bmp => {
            let flat;
            let src = if opts.bmp_depth == Depth::Bit24 {
                flat = flatten(img, opts.background);
                &flat
            } else {
                img
            };
            Ok(bmp(src, opts.bmp_depth))
        }
        Format::Gif => gif(img, opts.gif_quality),
        Format::Webp => crate::encode::webp_bytes(img, opts.webp_lossless, if opts.webp_lossless { opts.webp_effort } else { opts.quality }).map_err(|_| "Failed to encode the image as Webp.".to_string()),
    }
}

/// What a converted image looks like (`CVS:90-108` shows the encoded file decoded again): PNG
/// and GIF go through their encoders; JPEG and BMP are shown flattened where they have no alpha
/// (JPEG's compression artefacts are not shown).
pub fn preview(img: &Bitmap, opts: &Options) -> Result<Bitmap, String> {
    match opts.format {
        Format::Png => crate::encode::decode_png(&encode(img, opts)?),
        Format::Gif => decode_gif(&gif(img, opts.gif_quality)?),
        Format::Jpeg => Ok(flatten(img, opts.background)),
        Format::Bmp if opts.bmp_depth == Depth::Bit24 => Ok(flatten(img, opts.background)),
        Format::Bmp | Format::Webp => Ok(img.clone()),
    }
}

/// The first frame of a GIF.
pub fn decode_gif(bytes: &[u8]) -> Result<Bitmap, String> {
    let mut dec = gif::DecodeOptions::new();
    dec.set_color_output(gif::ColorOutput::RGBA);
    let mut d = dec.read_info(bytes).map_err(|e| e.to_string())?;
    let (w, h) = (d.width() as u32, d.height() as u32);
    let f = d.read_next_frame().map_err(|e| e.to_string())?.ok_or("no frame")?;
    let mut out = Bitmap::new(w, h);
    let (fw, fl, ft) = (f.width as u32, f.left as u32, f.top as u32);
    for (i, p) in f.buffer.chunks_exact(4).enumerate() {
        let (x, y) = (fl + i as u32 % fw, ft + i as u32 / fw);
        if x < w && y < h {
            out.set_pixel(x, y, [p[2], p[1], p[0], p[3]]);
        }
    }
    Ok(out)
}

/// PNG (`SIH:424-470`): 24 bit or Automatic-on-an-opaque-image is written RGB (alpha dropped),
/// else RGBA.
pub fn png(img: &Bitmap, depth: Depth, level: u8, filter: PngFilter) -> Result<Vec<u8>, String> {
    let rgb = depth == Depth::Bit24 || depth == Depth::Automatic && img.is_opaque();
    let mut out = Vec::with_capacity(img.bgra().len() / 4 + 1024);
    let mut enc = png::Encoder::new(&mut out, img.width(), img.height());
    enc.set_color(if rgb { png::ColorType::Rgb } else { png::ColorType::Rgba });
    enc.set_depth(png::BitDepth::Eight);
    enc.set_deflate_compression(match level.min(9) {
        0 => png::DeflateCompression::NoCompression,
        n => png::DeflateCompression::Level(n),
    });
    enc.set_filter(match filter {
        PngFilter::Automatic => png::Filter::Adaptive,
        PngFilter::None => png::Filter::NoFilter,
        PngFilter::Sub => png::Filter::Sub,
        PngFilter::Up => png::Filter::Up,
        PngFilter::Average => png::Filter::Avg,
        PngFilter::Paeth => png::Filter::Paeth,
    });
    let mut w = enc.write_header().map_err(|e| e.to_string())?;
    w.write_image_data(&if rgb { img.to_rgb() } else { img.to_rgba() }).map_err(|e| e.to_string())?;
    w.finish().map_err(|e| e.to_string())?;
    Ok(out)
}

/// JPEG at `quality` with the chosen chroma subsampling; alpha is ignored.
pub fn jpeg(img: &Bitmap, quality: u8, subsampling: Subsampling) -> Result<Vec<u8>, String> {
    if img.width() > u16::MAX as u32 || img.height() > u16::MAX as u32 {
        return Err("too large for JPEG (65535 px per side)".into());
    }
    let mut out = Vec::with_capacity(img.bgra().len() / 10 + 1024);
    // Skia clamps 0..100; the encoder needs at least 1.
    let mut enc = jpeg_encoder::Encoder::new(&mut out, quality.clamp(1, 100));
    enc.set_sampling_factor(match subsampling {
        Subsampling::S420 => jpeg_encoder::SamplingFactor::R_4_2_0,
        Subsampling::S422 => jpeg_encoder::SamplingFactor::R_4_2_2,
        Subsampling::S444 => jpeg_encoder::SamplingFactor::R_4_4_4,
    });
    enc.encode(img.bgra(), img.width() as u16, img.height() as u16, jpeg_encoder::ColorType::Bgra).map_err(|e| e.to_string())?;
    Ok(out)
}

/// BMP as ShareX's SaveBMP (`SIH:295-330`): 24 bit with BITMAPINFOHEADER, or 32 bit with a
/// BITMAPV4HEADER declaring the alpha mask; bottom-up rows padded to 4 bytes. Automatic is 32 bit
/// when any pixel is transparent.
pub fn bmp(img: &Bitmap, depth: Depth) -> Vec<u8> {
    let alpha = depth == Depth::Bit32 || depth == Depth::Automatic && !img.is_opaque();
    let (w, h) = (img.width() as usize, img.height() as usize);
    let bpp = if alpha { 4 } else { 3 };
    let stride = (w * bpp).div_ceil(4) * 4;
    let header = if alpha { 108 } else { 40 };
    let offset = 14 + header;
    let size = stride * h;
    let mut out = Vec::with_capacity(offset + size);
    let u16le = |o: &mut Vec<u8>, v: u16| o.extend_from_slice(&v.to_le_bytes());
    let u32le = |o: &mut Vec<u8>, v: u32| o.extend_from_slice(&v.to_le_bytes());
    u16le(&mut out, 0x4D42);
    u32le(&mut out, (offset + size) as u32);
    u32le(&mut out, 0);
    u32le(&mut out, offset as u32);
    u32le(&mut out, header as u32);
    u32le(&mut out, w as u32);
    u32le(&mut out, h as u32);
    u16le(&mut out, 1);
    u16le(&mut out, (bpp * 8) as u16);
    u32le(&mut out, if alpha { 3 } else { 0 });
    u32le(&mut out, size as u32);
    u32le(&mut out, 3780);
    u32le(&mut out, 3780);
    u32le(&mut out, 0);
    u32le(&mut out, 0);
    if alpha {
        for m in [0x00FF0000u32, 0x0000FF00, 0x000000FF, 0xFF000000, 0x73524742] {
            u32le(&mut out, m);
        }
        out.extend_from_slice(&[0; 48]);
    }
    let mut row = vec![0u8; stride];
    for y in (0..h).rev() {
        for (x, p) in img.row(y as u32).chunks_exact(4).enumerate() {
            row[x * bpp..x * bpp + bpp].copy_from_slice(&p[..bpp]);
        }
        out.extend_from_slice(&row);
    }
    out
}

/// A still GIF quantised as the chosen `GIFQuality` (`SIH:164-188`). LawyerX's quantisers: an
/// exact palette when the image has few enough colours, else NeuQuant; Sierra Lite dithering
/// for Adaptive; a fixed grey ramp for Grayscale; 16 colours for Bit4.
pub fn gif(img: &Bitmap, quality: GifQuality) -> Result<Vec<u8>, String> {
    let (w, h) = (img.width(), img.height());
    if w > u16::MAX as u32 || h > u16::MAX as u32 {
        return Err("too large for GIF (65535 px per side)".into());
    }
    let transparent = img.bgra().chunks_exact(4).any(|p| p[3] < 128);
    let (palette, indices) = match quality {
        GifQuality::Grayscale => {
            let pal: Vec<u8> = (0..256u32).flat_map(|i| [i as u8; 3]).collect();
            // SkiaGrayscaleQuantizer.QuantizePixel: the luminance, rounded.
            let idx = img.bgra().chunks_exact(4).map(|p| (p[2] as f64 * 0.299 + p[1] as f64 * 0.587 + p[0] as f64 * 0.114 + 0.5) as u8).collect();
            (pal, idx)
        }
        q => {
            let colours = if q == GifQuality::Bit4 { 16 } else { 256 } - transparent as usize;
            quantise(img, colours, transparent, q == GifQuality::Adaptive)
        }
    };
    let mut out = Vec::new();
    {
        let mut enc = gif::Encoder::new(&mut out, w as u16, h as u16, &[]).map_err(|e| e.to_string())?;
        let mut frame = gif::Frame { width: w as u16, height: h as u16, buffer: std::borrow::Cow::Owned(indices), palette: Some(palette), ..Default::default() };
        if transparent && quality != GifQuality::Grayscale {
            frame.transparent = Some(0);
        }
        enc.write_frame(&frame).map_err(|e| e.to_string())?;
    }
    Ok(out)
}

/// A palette of at most `colours` (plus index 0 transparent when `transparent`) and each pixel's
/// index.
fn quantise(img: &Bitmap, colours: usize, transparent: bool, dither: bool) -> (Vec<u8>, Vec<u8>) {
    let base = transparent as usize;
    let px = img.bgra();
    // Exact when the image has few enough colours.
    let mut exact: std::collections::HashMap<[u8; 3], u8> = std::collections::HashMap::new();
    let mut pal: Vec<u8> = if transparent { vec![0, 0, 0] } else { Vec::new() };
    let mut fits = true;
    for p in px.chunks_exact(4) {
        if transparent && p[3] < 128 {
            continue;
        }
        let c = [p[2], p[1], p[0]];
        if !exact.contains_key(&c) {
            if exact.len() == colours {
                fits = false;
                break;
            }
            exact.insert(c, (base + exact.len()) as u8);
            pal.extend_from_slice(&c);
        }
    }
    if fits {
        let idx = px.chunks_exact(4).map(|p| if transparent && p[3] < 128 { 0 } else { exact[&[p[2], p[1], p[0]]] }).collect();
        return (pal, idx);
    }
    let rgba: Vec<u8> = px.chunks_exact(4).flat_map(|p| [p[2], p[1], p[0], 255]).collect();
    let nq = color_quant::NeuQuant::new(10, colours, &rgba);
    let mut pal: Vec<u8> = if transparent { vec![0, 0, 0] } else { Vec::new() };
    pal.extend(nq.color_map_rgb());
    let (w, h) = (img.width() as usize, img.height() as usize);
    let mut idx = vec![0u8; w * h];
    if !dither {
        for (i, p) in rgba.chunks_exact(4).enumerate() {
            idx[i] = if transparent && px[i * 4 + 3] < 128 { 0 } else { (base + nq.index_of(p)) as u8 };
        }
        return (pal, idx);
    }
    // Sierra Lite: 2/4 right, 1/4 below left, 1/4 below.
    let mut err = vec![[0i32; 3]; (w + 2) * 2];
    for y in 0..h {
        let (cur, next) = ((y % 2) * (w + 2), ((y + 1) % 2) * (w + 2));
        for e in &mut err[next..next + w + 2] {
            *e = [0; 3];
        }
        for x in 0..w {
            let i = y * w + x;
            if transparent && px[i * 4 + 3] < 128 {
                idx[i] = 0;
                continue;
            }
            let e = err[cur + x + 1];
            let c = [(rgba[i * 4] as i32 + e[0] / 4).clamp(0, 255), (rgba[i * 4 + 1] as i32 + e[1] / 4).clamp(0, 255), (rgba[i * 4 + 2] as i32 + e[2] / 4).clamp(0, 255)];
            let k = nq.index_of(&[c[0] as u8, c[1] as u8, c[2] as u8, 255]);
            idx[i] = (base + k) as u8;
            let q = nq.lookup(k).unwrap_or([0, 0, 0, 255]);
            let d = [c[0] - q[0] as i32, c[1] - q[1] as i32, c[2] - q[2] as i32];
            for ch in 0..3 {
                err[cur + x + 2][ch] += d[ch] * 2;
                err[next + x][ch] += d[ch];
                err[next + x + 1][ch] += d[ch];
            }
        }
    }
    (pal, idx)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn gradient(w: u32, h: u32, alpha: bool) -> Bitmap {
        let mut b = Bitmap::new(w, h);
        for y in 0..h {
            for x in 0..w {
                b.set_pixel(x, y, [(x * 255 / w) as u8, (y * 255 / h) as u8, ((x + y) % 256) as u8, if alpha && x < 3 { 0 } else { 255 }]);
            }
        }
        b
    }

    #[test]
    fn png_depth_decides_the_channels() {
        let opaque = gradient(20, 10, false);
        let clear = gradient(20, 10, true);
        let color = |bytes: &[u8]| bytes[25];
        assert_eq!(color(&png(&opaque, Depth::Automatic, 1, PngFilter::Automatic).unwrap()), 2, "RGB");
        assert_eq!(color(&png(&clear, Depth::Automatic, 1, PngFilter::Automatic).unwrap()), 6, "RGBA");
        assert_eq!(color(&png(&opaque, Depth::Bit32, 0, PngFilter::None).unwrap()), 6);
        for level in 0..=9 {
            for f in [PngFilter::Automatic, PngFilter::None, PngFilter::Sub, PngFilter::Up, PngFilter::Average, PngFilter::Paeth] {
                let bytes = png(&clear, Depth::Bit32, level, f).unwrap();
                assert_eq!(crate::encode::decode_png(&bytes).unwrap(), clear, "level {level} {f:?}");
            }
        }
    }

    #[test]
    fn bit24_png_is_flattened_on_the_background() {
        let clear = gradient(8, 2, true);
        let opts = Options { png_depth: Depth::Bit24, background: [255, 0, 0], ..Default::default() };
        let back = crate::encode::decode_png(&encode(&clear, &opts).unwrap()).unwrap();
        assert_eq!(back.pixel(0, 0), [0, 0, 255, 255]);
    }

    #[test]
    fn bmp_headers_match_sharex() {
        let img = gradient(3, 2, false);
        let b24 = bmp(&img, Depth::Bit24);
        assert_eq!(&b24[..2], b"BM");
        assert_eq!(u32::from_le_bytes(b24[10..14].try_into().unwrap()), 54);
        assert_eq!(u16::from_le_bytes(b24[28..30].try_into().unwrap()), 24);
        // Rows of 3 * 3 bytes padded to 12, bottom-up: the first stored row is the last one.
        assert_eq!(b24.len(), 54 + 12 * 2);
        assert_eq!(&b24[54..57], &img.pixel(0, 1)[..3]);
        let b32 = bmp(&gradient(3, 2, true), Depth::Automatic);
        assert_eq!(u32::from_le_bytes(b32[14..18].try_into().unwrap()), 108);
        assert_eq!(u16::from_le_bytes(b32[28..30].try_into().unwrap()), 32);
        assert_eq!(u32::from_le_bytes(b32[30..34].try_into().unwrap()), 3, "BI_BITFIELDS");
        assert_eq!(b32.len(), 122 + 12 * 2);
    }

    #[test]
    fn previews_show_the_converted_image() {
        let clear = gradient(16, 8, true);
        let png24 = Options { png_depth: Depth::Bit24, ..Default::default() };
        assert_eq!(preview(&clear, &png24).unwrap().pixel(0, 0)[3], 255);
        assert_eq!(preview(&clear, &Options::default()).unwrap(), clear, "PNG keeps everything");
        let g = preview(&Bitmap::filled(4, 4, [10, 20, 30, 255]), &Options { format: Format::Gif, ..Default::default() }).unwrap();
        assert_eq!(g.pixel(3, 3), [10, 20, 30, 255]);
        let grey = preview(&Bitmap::filled(2, 2, [0, 0, 255, 255]), &Options { format: Format::Gif, gif_quality: GifQuality::Grayscale, ..Default::default() }).unwrap();
        assert_eq!(grey.pixel(0, 0), [76, 76, 76, 255], "red: 0.299 x 255");
    }

    #[test]
    fn jpeg_takes_each_subsampling() {
        let img = gradient(40, 30, false);
        for s in [Subsampling::S420, Subsampling::S422, Subsampling::S444] {
            let j = jpeg(&img, 80, s).unwrap();
            assert_eq!(&j[..2], &[0xFF, 0xD8]);
        }
    }

    #[test]
    fn gif_keeps_few_colours_exactly_and_marks_transparency() {
        let mut img = Bitmap::filled(4, 4, [0, 0, 255, 255]);
        img.set_pixel(1, 1, [0, 0, 0, 0]);
        for q in GifQuality::ALL {
            let bytes = gif(&img, q).unwrap();
            assert_eq!(&bytes[..6], b"GIF89a", "{q:?}");
        }
        let mut dec = gif::DecodeOptions::new();
        dec.set_color_output(gif::ColorOutput::RGBA);
        let bytes = gif(&img, GifQuality::Adaptive).unwrap();
        let mut d = dec.read_info(&bytes[..]).unwrap();
        let f = d.read_next_frame().unwrap().unwrap();
        assert_eq!(&f.buffer[0..4], &[255, 0, 0, 255]);
        assert_eq!(f.buffer[(4 + 1) * 4 + 3], 0, "transparent pixel");
        // Many colours go through the quantiser.
        assert!(gif(&gradient(64, 64, false), GifQuality::Adaptive).is_ok());
        assert!(gif(&gradient(64, 64, true), GifQuality::Bit4).is_ok());
    }
}
