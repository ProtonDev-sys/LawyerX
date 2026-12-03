//! ShareX's Icon converter (`IconConverterService.cs`, spec section 7), the same file structure
//! byte for byte (pixel values can differ slightly, see spec section 9): each
//! size fitted into a transparent square, 256 as PNG, the others as BMP DIBs with an AND mask;
//! 32 bit colour, or 8 bit on a fixed 6 x 7 x 6 palette.

use super::draw::{draw_image, Sampling};
use crate::bitmap::Bitmap;

pub const SIZES: [u32; 6] = [16, 32, 48, 64, 128, 256];

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum BitDepth {
    Palette8,
    #[default]
    TrueColor32,
}

impl BitDepth {
    fn bits(self) -> u16 {
        match self {
            BitDepth::Palette8 => 8,
            BitDepth::TrueColor32 => 32,
        }
    }
}

/// The icon file for `sizes` (any order, duplicates ignored).
pub fn convert(src: &Bitmap, sizes: &[u32], depth: BitDepth) -> Result<Vec<u8>, String> {
    if src.width() == 0 || src.height() == 0 {
        return Err("The source image is empty.".into());
    }
    let mut sizes: Vec<u32> = sizes.to_vec();
    sizes.sort_unstable();
    sizes.dedup();
    if sizes.is_empty() {
        return Err("At least one icon size must be selected.".into());
    }
    if sizes.iter().any(|s| !SIZES.contains(s)) {
        return Err("One or more icon sizes are not supported.".into());
    }
    let entries: Vec<(u32, Vec<u8>)> = sizes
        .iter()
        .map(|&s| {
            let b = square(src, s);
            let data = if s == 256 { png_entry(&b, depth) } else { dib_entry(&b, depth) };
            (s, data)
        })
        .collect();
    Ok(write_icon(&entries, depth))
}

/// ResizeToSquare (`IKS:76-95`): fitted, centred at float offsets, CatmullRom, antialiased.
pub fn square(src: &Bitmap, size: u32) -> Bitmap {
    let mut out = Bitmap::new(size, size);
    let scale = (size as f32 / src.width() as f32).min(size as f32 / src.height() as f32);
    let (w, h) = (src.width() as f32 * scale, src.height() as f32 * scale);
    let (l, t) = ((size as f32 - w) / 2.0, (size as f32 - h) / 2.0);
    draw_image(&mut out, src, [0.0, 0.0, src.width() as f64, src.height() as f64], [l as f64, t as f64, w as f64, h as f64], Sampling::CatmullRom, 1.0);
    out
}

/// GetPaletteIndex (`IKS:253-264`).
pub fn palette_index(bgra: [u8; 4]) -> u8 {
    if bgra[3] < 128 {
        return 0;
    }
    let r = (bgra[2] as u32 * 5 + 127) / 255;
    let g = (bgra[1] as u32 * 6 + 127) / 255;
    let b = (bgra[0] as u32 * 5 + 127) / 255;
    (1 + r * 42 + g * 6 + b) as u8
}

/// GetPaletteColor (`IKS:266-284`) as R, G, B (index 0 is transparent black).
pub fn palette_colour(i: u8) -> [u8; 3] {
    let i = i as u32;
    if i == 0 {
        return [0, 0, 0];
    }
    if i > 252 {
        let g = ((i - 252) * 255 / 3) as u8;
        return [g, g, g];
    }
    let v = i - 1;
    [(v / 42 * 255 / 5) as u8, (v / 6 % 7 * 255 / 6) as u8, (v % 6 * 255 / 5) as u8]
}

fn png_entry(b: &Bitmap, depth: BitDepth) -> Vec<u8> {
    match depth {
        BitDepth::TrueColor32 => {
            let mut out = Vec::new();
            let mut enc = png::Encoder::new(&mut out, b.width(), b.height());
            enc.set_color(png::ColorType::Rgba);
            enc.set_depth(png::BitDepth::Eight);
            let mut w = enc.write_header().expect("in-memory PNG header");
            w.write_image_data(&b.to_rgba()).expect("in-memory PNG data");
            w.finish().expect("in-memory PNG end");
            out
        }
        BitDepth::Palette8 => indexed_png(b),
    }
}

/// EncodeIndexedPng (`IKS:200-251`): IHDR 8-bit indexed, the fixed palette, tRNS with only
/// index 0 transparent, unfiltered rows.
fn indexed_png(b: &Bitmap) -> Vec<u8> {
    let mut out = vec![137, 80, 78, 71, 13, 10, 26, 10];
    let mut ihdr = Vec::new();
    ihdr.extend_from_slice(&b.width().to_be_bytes());
    ihdr.extend_from_slice(&b.height().to_be_bytes());
    ihdr.extend_from_slice(&[8, 3, 0, 0, 0]);
    chunk(&mut out, b"IHDR", &ihdr);
    let pal: Vec<u8> = (0..=255u8).flat_map(palette_colour).collect();
    chunk(&mut out, b"PLTE", &pal);
    let mut trns = vec![255u8; 256];
    trns[0] = 0;
    chunk(&mut out, b"tRNS", &trns);
    let mut raw = Vec::with_capacity((b.width() as usize + 1) * b.height() as usize);
    for y in 0..b.height() {
        raw.push(0);
        raw.extend(b.row(y).chunks_exact(4).map(|p| palette_index([p[0], p[1], p[2], p[3]])));
    }
    chunk(&mut out, b"IDAT", &miniz_oxide::deflate::compress_to_vec_zlib(&raw, 9));
    chunk(&mut out, b"IEND", &[]);
    out
}

fn chunk(out: &mut Vec<u8>, kind: &[u8; 4], data: &[u8]) {
    out.extend_from_slice(&(data.len() as u32).to_be_bytes());
    out.extend_from_slice(kind);
    out.extend_from_slice(data);
    let mut h = crc32fast::Hasher::new();
    h.update(kind);
    h.update(data);
    out.extend_from_slice(&h.finalize().to_be_bytes());
}

/// EncodeBitmap (`IKS:109-198`).
fn dib_entry(b: &Bitmap, depth: BitDepth) -> Vec<u8> {
    let (w, h) = (b.width() as usize, b.height() as usize);
    let pal8 = depth == BitDepth::Palette8;
    let xor_stride = if pal8 { w.div_ceil(4) * 4 } else { w * 4 };
    let mask_stride = w.div_ceil(8).div_ceil(4) * 4;
    let image_size = xor_stride * h + mask_stride * h;
    let mut out = Vec::with_capacity(40 + if pal8 { 1024 } else { 0 } + image_size);
    for v in [40u32, w as u32, (h * 2) as u32] {
        out.extend_from_slice(&v.to_le_bytes());
    }
    out.extend_from_slice(&1u16.to_le_bytes());
    out.extend_from_slice(&depth.bits().to_le_bytes());
    for v in [0u32, image_size as u32, 0, 0, if pal8 { 256 } else { 0 }, 0] {
        out.extend_from_slice(&v.to_le_bytes());
    }
    if pal8 {
        for i in 0..=255u8 {
            let [r, g, bl] = palette_colour(i);
            out.extend_from_slice(&[bl, g, r, 0]);
        }
    }
    let mut row = vec![0u8; xor_stride];
    for y in (0..h).rev() {
        row.fill(0);
        for (x, p) in b.row(y as u32).chunks_exact(4).enumerate() {
            if pal8 {
                row[x] = palette_index([p[0], p[1], p[2], p[3]]);
            } else {
                row[x * 4..x * 4 + 4].copy_from_slice(p);
            }
        }
        out.extend_from_slice(&row);
    }
    let mut mask = vec![0u8; mask_stride];
    for y in (0..h).rev() {
        mask.fill(0);
        for (x, p) in b.row(y as u32).chunks_exact(4).enumerate() {
            if p[3] < 128 {
                mask[x / 8] |= 0x80 >> (x % 8);
            }
        }
        out.extend_from_slice(&mask);
    }
    out
}

/// WriteIcon (`IKS:306-335`).
fn write_icon(entries: &[(u32, Vec<u8>)], depth: BitDepth) -> Vec<u8> {
    let mut out = Vec::new();
    for v in [0u16, 1, entries.len() as u16] {
        out.extend_from_slice(&v.to_le_bytes());
    }
    let mut offset = 6 + entries.len() * 16;
    for (size, data) in entries {
        let side = if *size == 256 { 0 } else { *size as u8 };
        out.extend_from_slice(&[side, side, 0, 0]);
        out.extend_from_slice(&1u16.to_le_bytes());
        out.extend_from_slice(&depth.bits().to_le_bytes());
        out.extend_from_slice(&(data.len() as u32).to_le_bytes());
        out.extend_from_slice(&(offset as u32).to_le_bytes());
        offset += data.len();
    }
    for (_, data) in entries {
        out.extend_from_slice(data);
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_palette_matches_sharex() {
        assert_eq!(palette_index([0, 0, 0, 0]), 0);
        assert_eq!(palette_index([0, 0, 0, 255]), 1);
        assert_eq!(palette_index([255, 255, 255, 255]), 252);
        assert_eq!(palette_colour(252), [255, 255, 255]);
        assert_eq!(palette_colour(253), [85, 85, 85]);
        assert_eq!(palette_colour(255), [255, 255, 255]);
        // Red 255 -> r 5 -> 1 + 210.
        assert_eq!(palette_index([0, 0, 255, 255]), 211);
        assert_eq!(palette_colour(211), [255, 0, 0]);
    }

    #[test]
    fn icon_layout_is_byte_exact() {
        let src = Bitmap::filled(10, 5, [0, 0, 255, 255]);
        let ico = convert(&src, &[32, 16], BitDepth::TrueColor32).unwrap();
        assert_eq!(&ico[..6], &[0, 0, 1, 0, 2, 0]);
        // First entry is 16 (sorted): 16, 16, 0 colours, 0, planes 1, 32 bpp.
        assert_eq!(&ico[6..14], &[16, 16, 0, 0, 1, 0, 32, 0]);
        let size16 = 40 + 16 * 16 * 4 + 4 * 16;
        assert_eq!(u32::from_le_bytes(ico[14..18].try_into().unwrap()) as usize, size16);
        assert_eq!(u32::from_le_bytes(ico[18..22].try_into().unwrap()), 6 + 2 * 16);
        assert_eq!(u32::from_le_bytes(ico[34..38].try_into().unwrap()) as usize, 38 + size16);
        let dib = &ico[38..38 + size16];
        assert_eq!(u32::from_le_bytes(dib[0..4].try_into().unwrap()), 40);
        assert_eq!(i32::from_le_bytes(dib[8..12].try_into().unwrap()), 32, "height doubled for the mask");
        assert_eq!(u32::from_le_bytes(dib[20..24].try_into().unwrap()) as usize, 16 * 16 * 4 + 4 * 16);
        // A 10x5 image in 16: 16 x 8 at y 4. Bottom row (stored first) is transparent and masked.
        assert_eq!(&dib[40..44], &[0, 0, 0, 0]);
        let mask = &dib[40 + 16 * 16 * 4..];
        assert_eq!(&mask[..4], &[0xFF, 0xFF, 0, 0]);
        // A middle row is opaque red and unmasked.
        let mid = 40 + 8 * 16 * 4;
        assert_eq!(&dib[mid..mid + 4], &[0, 0, 255, 255]);
        assert_eq!(&mask[8 * 4..8 * 4 + 2], &[0, 0]);
    }

    #[test]
    fn eight_bit_icons_carry_the_palette_and_256_is_png() {
        let src = Bitmap::filled(8, 8, [255, 255, 255, 255]);
        let ico = convert(&src, &[256, 16], BitDepth::Palette8).unwrap();
        assert_eq!(&ico[6..14], &[16, 16, 0, 0, 1, 0, 8, 0]);
        assert_eq!(&ico[22..30], &[0, 0, 0, 0, 1, 0, 8, 0], "256 is written as 0");
        let off16 = u32::from_le_bytes(ico[18..22].try_into().unwrap()) as usize;
        let dib = &ico[off16..];
        assert_eq!(u32::from_le_bytes(dib[32..36].try_into().unwrap()), 256);
        assert_eq!(&dib[40..44], &[0, 0, 0, 0], "palette 0 transparent black");
        assert_eq!(dib[40 + 1024 + 16 * 4], 252, "white pixels use index 252");
        let off256 = u32::from_le_bytes(ico[34..38].try_into().unwrap()) as usize;
        assert_eq!(&ico[off256..off256 + 8], &[137, 80, 78, 71, 13, 10, 26, 10]);
        assert_eq!(ico[off256 + 8 + 8 + 9], 3, "indexed colour");
        assert!(convert(&src, &[], BitDepth::Palette8).is_err());
        assert!(convert(&src, &[20], BitDepth::Palette8).is_err());
    }
}
