//! A parallel PNG encoder for screenshots.
//!
//! The image is cut into horizontal strips, and each strip is filtered and compressed on
//! its own core. Compression uses fdeflate's method: one Huffman code fixed in advance,
//! tuned for filtered image data, with runs of zero bytes sent as matches at distance one.
//! That code needs no analysis pass, which is what makes it fast; doing it on every core
//! at once is what this module adds.
//!
//! Strips are joined into one valid zlib stream: every strip but the last ends its
//! deflate block with an empty stored block, which lands the stream on a byte boundary
//! so the next strip's bytes follow directly. The Adler-32 checksums of the strips are
//! combined arithmetically. Each strip goes into its own IDAT chunk with its CRC computed
//! on the same core. Decoders see an ordinary PNG.
//!
//! The Huffman tables and bit writer follow fdeflate 0.3.7 by Jonathan Behrens
//! (MIT or Apache-2.0), adapted for strips.

use crate::bitmap::Bitmap;
use std::io::Write;

const HUFFMAN_LENGTHS: [u8; 286] = [
    2, 3, 4, 5, 5, 6, 6, 7, 7, 7, 8, 8, 8, 8, 8, 9, 9, 9, 9, 9, 9, 9, 10, 10,
    10, 10, 10, 10, 10, 10, 10, 11, 11, 11, 11, 11, 11, 11, 11, 11, 11, 11, 11, 12, 12, 12, 12, 12,
    12, 12, 12, 12, 12, 12, 12, 12, 12, 12, 12, 12, 12, 12, 12, 12, 12, 12, 12, 12, 12, 12, 12, 12,
    12, 12, 12, 12, 12, 12, 12, 12, 12, 12, 12, 12, 12, 12, 12, 12, 12, 12, 12, 12, 12, 12, 12, 12,
    12, 12, 12, 12, 12, 12, 12, 12, 12, 12, 12, 12, 12, 12, 12, 12, 12, 12, 12, 12, 12, 12, 12, 12,
    12, 12, 12, 12, 12, 12, 12, 12, 12, 12, 12, 12, 12, 12, 12, 12, 12, 12, 12, 12, 12, 12, 12, 12,
    12, 12, 12, 12, 12, 12, 12, 12, 12, 12, 12, 12, 12, 12, 12, 12, 12, 12, 12, 12, 12, 12, 12, 12,
    12, 12, 12, 12, 12, 12, 12, 12, 12, 12, 12, 12, 12, 12, 12, 12, 12, 12, 12, 12, 12, 12, 12, 12,
    12, 12, 12, 12, 12, 12, 12, 12, 12, 12, 12, 12, 12, 12, 12, 12, 12, 12, 12, 12, 12, 12, 11, 11,
    11, 11, 11, 11, 11, 11, 11, 11, 10, 11, 10, 10, 10, 10, 10, 10, 10, 10, 10, 9, 9, 9, 9, 9,
    8, 9, 8, 8, 8, 8, 8, 7, 7, 7, 6, 6, 6, 5, 4, 3, 12, 12, 12, 9, 9, 11, 10, 11,
    11, 10, 11, 11, 11, 11, 11, 11, 12, 11, 12, 12, 12, 12, 12, 12, 12, 12, 12, 12, 12, 9,
];

/// The deflate block header that describes `HUFFMAN_LENGTHS`: 51 whole bytes and 5 bits.
/// The first byte's lowest bit is BFINAL.
const BLOCK_HEADER: [u8; 52] = [
    237, 192, 3, 160, 36, 89, 150, 198, 241, 255, 119, 238, 141, 200, 204, 167, 114, 75, 99, 174, 109, 219, 182, 109,
    219, 182, 109, 219, 182, 109, 105, 140, 158, 150, 74, 175, 158, 50, 51, 34, 238, 249, 118, 183, 106, 122, 166, 135,
    59, 107, 213, 15,
];

const fn compute_codes(lengths: &[u8; 286]) -> [u16; 286] {
    let mut codes = [0u16; 286];
    let mut code = 0u32;
    let mut len = 1;
    while len <= 16 {
        let mut i = 0;
        while i < 286 {
            if lengths[i] == len {
                codes[i] = (code as u16).reverse_bits() >> (16 - len);
                code += 1;
            }
            i += 1;
        }
        code <<= 1;
        len += 1;
    }
    assert!(code == 2 << 16, "HUFFMAN_LENGTHS is not a complete code");
    codes
}

const HUFFMAN_CODES: [u16; 286] = compute_codes(&HUFFMAN_LENGTHS);

/// Deflate length symbols: base length and extra bits for symbols 257..=285.
const LEN_BASE: [u16; 29] = [3, 4, 5, 6, 7, 8, 9, 10, 11, 13, 15, 17, 19, 23, 27, 31, 35, 43, 51, 59, 67, 83, 99, 115, 131, 163, 195, 227, 258];
const LEN_EXTRA: [u8; 29] = [0, 0, 0, 0, 0, 0, 0, 0, 1, 1, 1, 1, 2, 2, 2, 2, 3, 3, 3, 3, 4, 4, 4, 4, 5, 5, 5, 5, 0];

/// For a match length 3..=258 (index length - 3): its symbol and extra-bit count.
const fn length_tables() -> ([u16; 256], [u8; 256]) {
    let mut sym = [0u16; 256];
    let mut extra = [0u8; 256];
    let mut l = 3;
    while l <= 258 {
        let mut s = 28;
        while LEN_BASE[s] as usize > l {
            s -= 1;
        }
        sym[l - 3] = 257 + s as u16;
        extra[l - 3] = LEN_EXTRA[s];
        l += 1;
    }
    (sym, extra)
}

const LENGTHS: ([u16; 256], [u8; 256]) = length_tables();

struct Bits {
    out: Vec<u8>,
    buffer: u64,
    nbits: u8,
}

impl Bits {
    #[inline(always)]
    fn put(&mut self, bits: u64, nbits: u8) {
        debug_assert!(nbits <= 64);
        self.buffer |= bits << self.nbits;
        self.nbits += nbits;
        if self.nbits >= 64 {
            self.out.extend_from_slice(&self.buffer.to_le_bytes());
            self.nbits -= 64;
            self.buffer = bits.checked_shr((nbits - self.nbits) as u32).unwrap_or(0);
        }
    }

    /// Pads with zero bits to the next byte boundary and writes out the buffer.
    fn align(&mut self) {
        if !self.nbits.is_multiple_of(8) {
            self.put(0, 8 - self.nbits % 8);
        }
        let n = self.nbits as usize / 8;
        self.out.extend_from_slice(&self.buffer.to_le_bytes()[..n]);
        self.buffer = 0;
        self.nbits = 0;
    }

    #[inline(always)]
    fn literal(&mut self, b: u8) {
        self.put(HUFFMAN_CODES[b as usize] as u64, HUFFMAN_LENGTHS[b as usize]);
    }

    /// A run of `run` zero bytes: one literal zero, then copies at distance one.
    fn run(&mut self, mut run: u32) {
        self.put(HUFFMAN_CODES[0] as u64, HUFFMAN_LENGTHS[0]);
        run -= 1;
        while run >= 258 {
            // Length 258, then the one-bit distance code (distance 1).
            self.put(HUFFMAN_CODES[285] as u64, HUFFMAN_LENGTHS[285] + 1);
            run -= 258;
        }
        if run > 4 {
            let sym = LENGTHS.0[run as usize - 3] as usize;
            self.put(HUFFMAN_CODES[sym] as u64, HUFFMAN_LENGTHS[sym]);
            let extra_bits = LENGTHS.1[run as usize - 3];
            let extra = (run - LEN_BASE[sym - 257] as u32) as u64;
            self.put(extra, extra_bits + 1);
        } else {
            // Short runs are cheaper as literal zeros (code 0, two bits each).
            self.put(0, run as u8 * HUFFMAN_LENGTHS[0]);
        }
    }

    /// Compresses `data` with the fixed code. Mirrors fdeflate's `write_data`.
    fn data(&mut self, data: &[u8]) {
        let mut run = 0u32;
        let mut chunks = data.chunks_exact(8);
        for chunk in &mut chunks {
            let v = u64::from_le_bytes(chunk.try_into().unwrap());
            if v == 0 {
                run += 8;
                continue;
            } else if run > 0 {
                let run_extra = v.trailing_zeros() / 8;
                self.run(run + run_extra);
                run = 0;
                if run_extra > 0 {
                    run = v.leading_zeros() / 8;
                    for &b in &chunk[run_extra as usize..8 - run as usize] {
                        self.literal(b);
                    }
                    continue;
                }
            }
            let run_start = v.leading_zeros() / 8;
            if run_start > 0 {
                for &b in &chunk[..8 - run_start as usize] {
                    self.literal(b);
                }
                run = run_start;
                continue;
            }
            let l = |i: usize| HUFFMAN_LENGTHS[chunk[i] as usize];
            let c = |i: usize| HUFFMAN_CODES[chunk[i] as usize] as u64;
            let (n0, n1, n2, n3) = (l(0), l(1), l(2), l(3));
            self.put(c(0) | c(1) << n0 | c(2) << (n0 + n1) | c(3) << (n0 + n1 + n2), n0 + n1 + n2 + n3);
            let (n4, n5, n6, n7) = (l(4), l(5), l(6), l(7));
            self.put(c(4) | c(5) << n4 | c(6) << (n4 + n5) | c(7) << (n4 + n5 + n6), n4 + n5 + n6 + n7);
        }
        if run > 0 {
            self.run(run);
        }
        for &b in chunks.remainder() {
            self.literal(b);
        }
    }
}

const ADLER_BASE: u64 = 65521;

/// Adler-32 of A followed by B, from adler(A), adler(B) and the length of B (as zlib's
/// `adler32_combine`).
fn adler_combine(a: u32, b: u32, len_b: u64) -> u32 {
    let rem = len_b % ADLER_BASE;
    let a1 = (a & 0xFFFF) as u64;
    let a2 = (a >> 16) as u64;
    let b1 = (b & 0xFFFF) as u64;
    let b2 = (b >> 16) as u64;
    let s1 = (a1 + b1 + ADLER_BASE - 1) % ADLER_BASE;
    let s2 = (a2 + b2 + rem * a1 + ADLER_BASE - rem) % ADLER_BASE;
    (s1 | (s2 << 16)) as u32
}

/// Converts one BGRA row to RGB (`bpp` 3) or RGBA (`bpp` 4).
fn convert_row(src: &[u8], dst: &mut [u8], bpp: usize) {
    if bpp == 3 {
        for (d, s) in dst.chunks_exact_mut(3).zip(src.chunks_exact(4)) {
            d[0] = s[2];
            d[1] = s[1];
            d[2] = s[0];
        }
    } else {
        for (d, s) in dst.chunks_exact_mut(4).zip(src.chunks_exact(4)) {
            d[0] = s[2];
            d[1] = s[1];
            d[2] = s[0];
            d[3] = s[3];
        }
    }
}

#[inline(always)]
fn sum_abs(v: &[u8]) -> u32 {
    // Summed in 16-bit lanes over short blocks so the loop vectorises without overflow.
    v.chunks(128).map(|c| c.iter().map(|&b| (b as i8).unsigned_abs() as u16).sum::<u16>() as u32).sum()
}

/// PNG's adaptive filter: of the five filters, the one whose output has the smallest sum
/// of absolute values (as signed bytes), the same choice the png crate makes in Fast mode.
/// Each filter is its own tight loop so the compiler vectorises it. Writes the filter type
/// byte and the filtered row to `out`. `scratch` buffers must be `cur.len()` long.
fn filter_row(cur: &[u8], prev: &[u8], bpp: usize, scratch: &mut [Vec<u8>; 5], out: &mut Vec<u8>, forced: Option<u8>) {
    let n = cur.len();
    let [none, sub, up, avg, pae] = scratch;
    none[..n].copy_from_slice(cur);
    sub[..bpp].copy_from_slice(&cur[..bpp]);
    for ((d, &x), &a) in sub[bpp..n].iter_mut().zip(&cur[bpp..]).zip(&cur[..n - bpp]) {
        *d = x.wrapping_sub(a);
    }
    for ((d, &x), &b) in up[..n].iter_mut().zip(cur).zip(prev) {
        *d = x.wrapping_sub(b);
    }
    for i in 0..bpp {
        avg[i] = cur[i].wrapping_sub(prev[i] >> 1);
        pae[i] = cur[i].wrapping_sub(prev[i]);
    }
    for (((d, &x), &a), &b) in avg[bpp..n].iter_mut().zip(&cur[bpp..]).zip(&cur[..n - bpp]).zip(&prev[bpp..]) {
        *d = x.wrapping_sub(((a as u16 + b as u16) >> 1) as u8);
    }
    for ((((d, &x), &a), &b), &c) in pae[bpp..n].iter_mut().zip(&cur[bpp..]).zip(&cur[..n - bpp]).zip(&prev[bpp..]).zip(&prev[..n - bpp]) {
        // Branch-free Paeth predictor.
        let (ai, bi, ci) = (a as i16, b as i16, c as i16);
        let pa = (bi - ci).abs();
        let pb = (ai - ci).abs();
        let pc = (ai + bi - 2 * ci).abs();
        let pred = if pa <= pb && pa <= pc { a } else if pb <= pc { b } else { c };
        *d = x.wrapping_sub(pred);
    }
    let best = match forced {
        Some(f) => (f as usize).min(4),
        None => {
            let sums = [sum_abs(&none[..n]), sum_abs(&sub[..n]), sum_abs(&up[..n]), sum_abs(&avg[..n]), sum_abs(&pae[..n])];
            (0..5).min_by_key(|&f| sums[f]).unwrap()
        }
    };
    out.push(best as u8);
    out.extend_from_slice(&scratch[best][..n]);
}

/// How strips are compressed.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Mode {
    /// fdeflate's fixed code: fastest, larger files.
    Fixed,
    /// Real deflate (miniz) at this level, 1-9: smaller files, more work per strip.
    Deflate(u8),
}

/// Raw deflate of one strip with miniz. Every strip but the last ends with a sync flush
/// (an empty stored block), which byte-aligns the stream for the next strip.
fn deflate_strip(data: &[u8], level: u8, last: bool) -> Vec<u8> {
    use miniz_oxide::deflate::core::{compress, create_comp_flags_from_zip_params, CompressorOxide, TDEFLFlush, TDEFLStatus};
    // Negative window bits: raw deflate, no zlib header of its own.
    let mut c = CompressorOxide::new(create_comp_flags_from_zip_params(level.min(9) as i32, -15, 0));
    let mut out = Vec::with_capacity(data.len() / 4 + 64);
    let mut buf = vec![0u8; 1 << 16];
    let mut input = data;
    let flush = if last { TDEFLFlush::Finish } else { TDEFLFlush::Sync };
    loop {
        let (status, consumed, written) = compress(&mut c, input, &mut buf, flush);
        out.extend_from_slice(&buf[..written]);
        input = &input[consumed..];
        match status {
            TDEFLStatus::Done => break,
            TDEFLStatus::Okay if input.is_empty() && written < buf.len() => break,
            TDEFLStatus::Okay => {}
            other => panic!("deflate failed: {other:?}"),
        }
    }
    out
}

struct Strip {
    /// Complete IDAT chunk: length, type, data, CRC.
    chunk: Vec<u8>,
    adler: u32,
    raw_len: u64,
}

fn encode_strip(bitmap: &Bitmap, rows: std::ops::Range<u32>, bpp: usize, last: bool, mode: Mode, filter: Option<u8>) -> Strip {
    let w = bitmap.width() as usize;
    let line = w * bpp;
    let mut prev = vec![0u8; line];
    let mut cur = vec![0u8; line];
    if rows.start > 0 {
        convert_row(bitmap.row(rows.start - 1), &mut prev, bpp);
    }
    let mut scratch: [Vec<u8>; 5] = std::array::from_fn(|_| vec![0u8; line]);
    let mut filtered = Vec::with_capacity(line + 1);
    let mut adler = simd_adler32::Adler32::new();
    let mut raw_len = 0u64;
    // Room for the chunk header; screenshots compress to well under half.
    let mut bits = Bits { out: Vec::with_capacity(8 + (line + 1) * rows.len() / 3), buffer: 0, nbits: 0 };
    bits.out.extend_from_slice(&[0, 0, 0, 0]);
    bits.out.extend_from_slice(b"IDAT");
    let mut header = BLOCK_HEADER;
    if !last {
        header[0] &= !1;
    }
    bits.out.extend_from_slice(&header[..51]);
    bits.put(header[51] as u64, 5);
    if let Mode::Deflate(level) = mode {
        // Filter the whole strip, then compress it in one go.
        let mut all = Vec::with_capacity((line + 1) * rows.len());
        for y in rows {
            convert_row(bitmap.row(y), &mut cur, bpp);
            filter_row(&cur, &prev, bpp, &mut scratch, &mut all, filter);
            std::mem::swap(&mut prev, &mut cur);
        }
        adler.write(&all);
        let mut chunk = Vec::with_capacity(all.len() / 4 + 16);
        chunk.extend_from_slice(&[0, 0, 0, 0]);
        chunk.extend_from_slice(b"IDAT");
        chunk.extend_from_slice(&deflate_strip(&all, level, last));
        let len = (chunk.len() - 8) as u32;
        chunk[..4].copy_from_slice(&len.to_be_bytes());
        let crc = crc32fast::hash(&chunk[4..]);
        chunk.extend_from_slice(&crc.to_be_bytes());
        return Strip { chunk, adler: adler.finish(), raw_len: all.len() as u64 };
    }
    for y in rows {
        convert_row(bitmap.row(y), &mut cur, bpp);
        filtered.clear();
        filter_row(&cur, &prev, bpp, &mut scratch, &mut filtered, filter);
        adler.write(&filtered);
        raw_len += filtered.len() as u64;
        bits.data(&filtered);
        std::mem::swap(&mut prev, &mut cur);
    }
    // End of block.
    bits.put(HUFFMAN_CODES[256] as u64, HUFFMAN_LENGTHS[256]);
    if !last {
        // An empty stored block (BFINAL 0, type 00): byte-aligns the stream for the next strip.
        bits.put(0, 3);
        bits.align();
        bits.out.extend_from_slice(&[0x00, 0x00, 0xFF, 0xFF]);
    } else {
        bits.align();
    }
    let mut chunk = bits.out;
    let len = (chunk.len() - 8) as u32;
    chunk[..4].copy_from_slice(&len.to_be_bytes());
    let crc = crc32fast::hash(&chunk[4..]);
    chunk.extend_from_slice(&crc.to_be_bytes());
    Strip { chunk, adler: adler.finish(), raw_len }
}

fn write_chunk<W: Write>(out: &mut W, kind: &[u8; 4], data: &[u8]) -> std::io::Result<()> {
    out.write_all(&(data.len() as u32).to_be_bytes())?;
    let mut crc = crc32fast::Hasher::new();
    crc.update(kind);
    crc.update(data);
    out.write_all(kind)?;
    out.write_all(data)?;
    out.write_all(&crc.finalize().to_be_bytes())
}

fn opaque_rows(bitmap: &Bitmap, rows: std::ops::Range<u32>) -> bool {
    const ALPHA16: u128 = 0xFF000000_FF000000_FF000000_FF000000;
    rows.into_iter().all(|y| {
        let row = bitmap.row(y);
        let mut c = row.chunks_exact(16);
        c.by_ref().all(|q| u128::from_le_bytes(q.try_into().unwrap()) & ALPHA16 == ALPHA16) && c.remainder().chunks_exact(4).all(|p| p[3] == 255)
    })
}

/// How many strips (and cores) to use for an image this size.
fn strip_count(height: u32, line_bytes: usize) -> usize {
    let cores = std::thread::available_parallelism().map(|n| n.get()).unwrap_or(4).min(16);
    // At least ~256 KB of pixels per strip, so thread start-up stays a small cost.
    let by_size = (height as usize * line_bytes / (256 * 1024)).max(1);
    cores.min(by_size).min(height as usize).max(1)
}

/// Encodes `bitmap` as PNG into `out`: RGB when every pixel is opaque, else RGBA.
pub fn encode<W: Write>(bitmap: &Bitmap, out: W) -> std::io::Result<()> {
    encode_with(bitmap, out, Mode::Fixed)
}

/// As `encode`, choosing how strips are compressed.
pub fn encode_with<W: Write>(bitmap: &Bitmap, out: W, mode: Mode) -> std::io::Result<()> {
    encode_opts(bitmap, out, mode, &Opts::default())
}

/// ShareX's PNG options: one filter for every row (None: the best per row), and the alpha
/// channel always kept (Some(true), 32 bit), always dropped (Some(false), 24 bit) or kept only
/// when some pixel is not opaque (None).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Opts {
    pub filter: Option<u8>,
    pub alpha: Option<bool>,
}

pub fn encode_opts<W: Write>(bitmap: &Bitmap, mut out: W, mode: Mode, o: &Opts) -> std::io::Result<()> {
    let (w, h) = (bitmap.width(), bitmap.height());
    let n = strip_count(h, w as usize * 4);
    let bounds: Vec<std::ops::Range<u32>> = (0..n).map(|i| (h as u64 * i as u64 / n as u64) as u32..(h as u64 * (i + 1) as u64 / n as u64) as u32).collect();
    let filter = o.filter;
    let opaque = if let Some(alpha) = o.alpha {
        !alpha
    } else if n == 1 {
        opaque_rows(bitmap, 0..h)
    } else {
        std::thread::scope(|s| {
            let handles: Vec<_> = bounds.iter().skip(1).map(|r| s.spawn(move || opaque_rows(bitmap, r.clone()))).collect();
            let first = opaque_rows(bitmap, bounds[0].clone());
            handles.into_iter().fold(first, |acc, hd| hd.join().unwrap_or(false) && acc)
        })
    };
    let bpp = if opaque { 3 } else { 4 };
    let strips: Vec<Strip> = if n == 1 {
        vec![encode_strip(bitmap, 0..h, bpp, true, mode, filter)]
    } else {
        std::thread::scope(|s| {
            let handles: Vec<_> = bounds.iter().enumerate().skip(1).map(|(i, r)| s.spawn(move || encode_strip(bitmap, r.clone(), bpp, i == n - 1, mode, filter))).collect();
            let mut v = vec![encode_strip(bitmap, bounds[0].clone(), bpp, n == 1, mode, filter)];
            v.extend(handles.into_iter().map(|hd| hd.join().expect("PNG strip encoder panicked")));
            v
        })
    };

    out.write_all(&[0x89, b'P', b'N', b'G', 0x0D, 0x0A, 0x1A, 0x0A])?;
    let mut ihdr = [0u8; 13];
    ihdr[..4].copy_from_slice(&w.to_be_bytes());
    ihdr[4..8].copy_from_slice(&h.to_be_bytes());
    ihdr[8] = 8;
    ihdr[9] = if opaque { 2 } else { 6 };
    write_chunk(&mut out, b"IHDR", &ihdr)?;
    // The zlib header is a chunk of its own, then one chunk per strip, then the checksum.
    write_chunk(&mut out, b"IDAT", &[0x78, 0x01])?;
    let mut adler = 1u32;
    for s in &strips {
        out.write_all(&s.chunk)?;
        adler = adler_combine(adler, s.adler, s.raw_len);
    }
    write_chunk(&mut out, b"IDAT", &adler.to_be_bytes())?;
    write_chunk(&mut out, b"IEND", &[])?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample(w: u32, h: u32, alpha: bool) -> Bitmap {
        let mut b = Bitmap::new(w, h);
        let mut seed = 0x1234_5678u32;
        for y in 0..h {
            for x in 0..w {
                seed = seed.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
                // Mostly flat areas and text-like noise, as in a screenshot.
                let flat = (x / 37 + y / 23) % 3 == 0;
                let px = if flat { [240, 240, 240] } else { [(x * 7) as u8, (y * 3) as u8, (seed >> 24) as u8] };
                b.set_pixel(x, y, [px[0], px[1], px[2], if alpha { (seed >> 16) as u8 } else { 255 }]);
            }
        }
        b
    }

    fn roundtrip(b: &Bitmap) -> Vec<u8> {
        for level in [1, 6] {
            let mut out = Vec::new();
            encode_with(b, &mut out, Mode::Deflate(level)).unwrap();
            assert_eq!(&crate::encode::decode_png(&out).unwrap(), b, "deflate level {level}");
            let raw = miniz_oxide::inflate::decompress_to_vec_zlib(&idat(&out)).expect("valid zlib");
            assert_eq!(raw.len() as u64, b.height() as u64 * (b.width() as u64 * if b.is_opaque() { 3 } else { 4 } + 1));
        }
        let mut out = Vec::new();
        encode(b, &mut out).unwrap();
        assert_eq!(&crate::encode::decode_png(&out).unwrap(), b);
        out
    }

    /// The zlib stream: every IDAT chunk's data, in order.
    fn idat(png: &[u8]) -> Vec<u8> {
        let mut i = 8;
        let mut z = Vec::new();
        while i < png.len() {
            let len = u32::from_be_bytes(png[i..i + 4].try_into().unwrap()) as usize;
            if &png[i + 4..i + 8] == b"IDAT" {
                z.extend_from_slice(&png[i + 8..i + 8 + len]);
            }
            i += 12 + len;
        }
        z
    }

    #[test]
    fn adler_combine_matches_direct() {
        let data: Vec<u8> = (0..100_000u32).map(|i| (i * 31 % 251) as u8).collect();
        let whole = simd_adler32::adler32(&data.as_slice());
        let (a, b) = data.split_at(37_000);
        assert_eq!(adler_combine(simd_adler32::adler32(&a), simd_adler32::adler32(&b), b.len() as u64), whole);
    }

    #[test]
    fn decodes_exactly_at_many_sizes_and_strip_counts() {
        for (w, h) in [(1, 1), (3, 2), (17, 5), (640, 3), (300, 700), (1280, 720)] {
            roundtrip(&sample(w, h, false));
        }
        roundtrip(&sample(511, 333, true));
        roundtrip(&Bitmap::new(256, 256)); // all zero: transparent, long runs
    }

    #[test]
    fn the_zlib_stream_and_its_checksum_are_valid() {
        // Reassemble the IDAT data and inflate it with a decoder that checks Adler-32.
        let b = sample(1500, 900, false);
        let png = roundtrip(&b);
        let mut i = 8;
        let mut z = Vec::new();
        while i < png.len() {
            let len = u32::from_be_bytes(png[i..i + 4].try_into().unwrap()) as usize;
            if &png[i + 4..i + 8] == b"IDAT" {
                z.extend_from_slice(&png[i + 8..i + 8 + len]);
            }
            let crc = crc32fast::hash(&png[i + 4..i + 8 + len]);
            assert_eq!(crc.to_be_bytes(), png[i + 8 + len..i + 12 + len], "chunk CRC");
            i += 12 + len;
        }
        let raw = miniz_oxide::inflate::decompress_to_vec_zlib(&z).expect("valid zlib with a correct checksum");
        assert_eq!(raw.len(), 900 * (1500 * 3 + 1));
    }
}
