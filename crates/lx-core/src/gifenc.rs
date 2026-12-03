//! Animated GIF encoding from captured frames.
//!
//! Built for screen content: large still areas, sharp text, few colours per change.
//!
//! - Each stored frame holds only the rectangle that changed since the last stored frame.
//!   Pixels inside it that did not change become transparent, so the decoder keeps what it
//!   already shows and LZW compresses the runs of transparent index well.
//! - Palettes are local, one per stored frame, built from that frame's changed rectangle only.
//!   When the rectangle has 255 colours or fewer (typical for UI and text) the palette is exact
//!   and the frame is lossless. Otherwise NeuQuant picks 255 colours, without dithering, since
//!   dither noise blurs text and defeats compression. A single global palette was rejected:
//!   it has to serve every frame at once, so a photo scrolling into view would degrade the
//!   colours of all text in the clip. A local table costs at most 768 bytes per stored frame.
//! - A frame identical to the previous one only lengthens the previous frame's delay.
//! - Delays are kept on a running clock in GIF's 10 ms units, so rounding never accumulates.
//!   Browsers show delays under 20 ms as 100 ms, so frames shorter than 20 ms are merged into
//!   the next one; at 60 fps a GIF therefore plays at an effective 30-50 fps.

use crate::bitmap::Bitmap;
use std::collections::HashMap;
use std::io::Write;

#[derive(Clone, Copy, Debug)]
pub struct GifOptions {
    /// Capture rate of the frames passed to `frame`. 1..=100.
    pub fps: u32,
    /// Downscale (box filter, aspect kept) when the input is wider than this.
    pub max_width: Option<u32>,
    /// Loop forever; false plays once.
    pub repeat: bool,
}

#[derive(Debug)]
pub enum GifError {
    /// Width or height zero, or larger than GIF's 65535 limit after scaling.
    InvalidSize {
        width: u32,
        height: u32,
    },
    InvalidOptions(String),
    /// A frame did not have the size given to `new`.
    FrameSize {
        expected: (u32, u32),
        got: (u32, u32),
    },
    /// `finish` was called before any frame was added.
    NoFrames,
    Encoding(gif::EncodingError),
}

impl std::fmt::Display for GifError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::InvalidSize { width, height } => write!(f, "invalid GIF size {width}x{height}"),
            Self::InvalidOptions(s) => write!(f, "invalid GIF options: {s}"),
            Self::FrameSize { expected, got } => {
                write!(
                    f,
                    "frame is {}x{}, expected {}x{}",
                    got.0, got.1, expected.0, expected.1
                )
            }
            Self::NoFrames => write!(f, "no frames were added"),
            Self::Encoding(e) => write!(f, "GIF encoding: {e}"),
        }
    }
}

impl std::error::Error for GifError {}

impl From<gif::EncodingError> for GifError {
    fn from(e: gif::EncodingError) -> Self {
        Self::Encoding(e)
    }
}

/// Shortest delay browsers honour, in centiseconds.
const MIN_DELAY_CS: u64 = 2;

pub struct GifEncoder<W: Write> {
    enc: gif::Encoder<W>,
    fps: u64,
    in_w: u32,
    in_h: u32,
    out_w: u32,
    out_h: u32,
    /// Source image (0x00RRGGBB) of everything stored so far, i.e. what the decoder was asked
    /// to show. Changes are measured against this, not against the quantised colours, so a
    /// still area never counts as changed just because its palette was lossy.
    canvas: Vec<u32>,
    stored_any: bool,
    /// Newest distinct image, not yet written because its delay is still growing.
    pending: Option<Vec<u32>>,
    /// Frames passed to `frame`.
    frames_in: u64,
    /// Total delay written so far, in centiseconds.
    written_cs: u64,
    /// Frames decided but not yet compressed. They are palettised and LZW-compressed in
    /// parallel, a batch at a time, then written in order.
    batch: Vec<Job>,
    batch_bytes: usize,
    /// Upper bound on worker threads (tests compare one against many).
    max_threads: usize,
    /// Time spent compressing batches, for benchmarks.
    flush_time: std::time::Duration,
}

/// One frame to write: changed pixels to palettise and compress, or a delay-only frame.
enum Job {
    Image { px: Vec<u32>, same: Vec<bool>, x: u16, y: u16, w: u16, h: u16, delay: u16 },
    Hold(u16),
}

/// Pixels held in a batch before it is compressed (bounds memory on large recordings).
const BATCH_BYTES: usize = 48 << 20;

impl<W: Write> GifEncoder<W> {
    pub fn new(out: W, width: u32, height: u32, options: GifOptions) -> Result<Self, GifError> {
        if options.fps == 0 || options.fps > 100 {
            return Err(GifError::InvalidOptions(format!(
                "fps {} (use 1..=100)",
                options.fps
            )));
        }
        if options.max_width == Some(0) {
            return Err(GifError::InvalidOptions("max_width 0".into()));
        }
        let (out_w, out_h) = scaled_size(width, height, options.max_width);
        if width == 0 || height == 0 || out_w > u16::MAX as u32 || out_h > u16::MAX as u32 {
            return Err(GifError::InvalidSize {
                width: out_w,
                height: out_h,
            });
        }
        let mut enc = gif::Encoder::new(out, out_w as u16, out_h as u16, &[])?;
        if options.repeat {
            enc.set_repeat(gif::Repeat::Infinite)?;
        }
        Ok(Self {
            enc,
            fps: options.fps as u64,
            in_w: width,
            in_h: height,
            out_w,
            out_h,
            canvas: vec![0; out_w as usize * out_h as usize],
            stored_any: false,
            pending: None,
            frames_in: 0,
            written_cs: 0,
            batch: Vec::new(),
            batch_bytes: 0,
            max_threads: 16,
            flush_time: std::time::Duration::ZERO,
        })
    }

    /// Output size after `max_width` scaling.
    pub fn size(&self) -> (u32, u32) {
        (self.out_w, self.out_h)
    }

    /// Adds a frame (same size as given to `new`). Frames identical to the previous one extend its delay instead of being stored again.
    pub fn frame(&mut self, bitmap: &Bitmap) -> Result<(), GifError> {
        if (bitmap.width(), bitmap.height()) != (self.in_w, self.in_h) {
            return Err(GifError::FrameSize {
                expected: (self.in_w, self.in_h),
                got: (bitmap.width(), bitmap.height()),
            });
        }
        let img = downscale(bitmap, self.out_w, self.out_h);
        let start = self.frames_in;
        self.frames_in += 1;
        if self.pending.as_ref() == Some(&img) {
            return Ok(());
        }
        if let Some(prev) = self.pending.take() {
            let delay = self.clock_cs(start) - self.written_cs;
            // Too short to be shown faithfully: skip it, the next image takes over its time.
            if delay >= MIN_DELAY_CS {
                self.store(&prev, delay)?;
            }
        }
        self.pending = Some(img);
        Ok(())
    }

    pub fn finish(mut self) -> Result<W, GifError> {
        let Some(last) = self.pending.take() else {
            return Err(GifError::NoFrames);
        };
        let delay = (self.clock_cs(self.frames_in) - self.written_cs).max(MIN_DELAY_CS);
        self.store(&last, delay)?;
        self.flush_batch()?;
        Ok(self.enc.into_inner()?)
    }

    /// Wall-clock position of frame boundary `n`, rounded to centiseconds.
    fn clock_cs(&self, n: u64) -> u64 {
        (n * 200 + self.fps) / (2 * self.fps)
    }

    fn store(&mut self, img: &[u32], delay_cs: u64) -> Result<(), GifError> {
        let w = self.out_w as usize;
        let rect = if self.stored_any {
            changed_rect(&self.canvas, img, w, self.out_h as usize)
        } else {
            Some((0, 0, w, self.out_h as usize))
        };
        let first_delay = delay_cs.min(u16::MAX as u64) as u16;
        match rect {
            Some((x, y, rw, rh)) => {
                let mut px = Vec::with_capacity(rw * rh);
                let mut same = Vec::with_capacity(rw * rh);
                for row in y..y + rh {
                    let a = &img[row * w + x..row * w + x + rw];
                    let b = &self.canvas[row * w + x..row * w + x + rw];
                    px.extend_from_slice(a);
                    same.extend(a.iter().zip(b).map(|(p, q)| self.stored_any && p == q));
                }
                self.batch_bytes += px.len() * 5;
                self.batch.push(Job::Image { px, same, x: x as u16, y: y as u16, w: rw as u16, h: rh as u16, delay: first_delay });                for row in y..y + rh {
                    self.canvas[row * w + x..row * w + x + rw]
                        .copy_from_slice(&img[row * w + x..row * w + x + rw]);
                }
            }
            // Nothing visible changed (the images in between were too short to store), but
            // the time still has to be accounted for.
            None => self.write_hold(first_delay)?,
        }
        // GIF delays stop at 655.35 s; longer stills continue with empty frames.
        let mut rest = delay_cs - first_delay as u64;
        while rest > 0 {
            let d = rest.min(u16::MAX as u64) as u16;
            self.write_hold(d)?;
            rest -= d as u64;
        }
        self.stored_any = true;
        self.written_cs += delay_cs;
        self.maybe_flush()
    }

    /// A 1x1 fully transparent frame: changes nothing, only carries a delay.
    fn write_hold(&mut self, delay: u16) -> Result<(), GifError> {
        self.batch.push(Job::Hold(delay));
        Ok(())
    }

    /// Compresses the batch on every core and writes it in order, once it is big enough.
    fn maybe_flush(&mut self) -> Result<(), GifError> {
        let cores = std::thread::available_parallelism().map(|n| n.get()).unwrap_or(4);
        // Several jobs per worker, so the slowest frame of a batch leaves few cores idle.
        if self.batch_bytes >= BATCH_BYTES || self.batch.len() >= cores * 4 {
            self.flush_batch()?;
        }
        Ok(())
    }

    fn flush_batch(&mut self) -> Result<(), GifError> {
        let started = std::time::Instant::now();
        let r = self.flush_batch_inner();
        self.flush_time += started.elapsed();
        r
    }

    fn flush_batch_inner(&mut self) -> Result<(), GifError> {
        let jobs = std::mem::take(&mut self.batch);
        self.batch_bytes = 0;
        if jobs.is_empty() {
            return Ok(());
        }
        let cores = std::thread::available_parallelism().map(|n| n.get()).unwrap_or(4).min(self.max_threads);
        let next = std::sync::atomic::AtomicUsize::new(0);
        let encode = |job: &Job| -> gif::Frame<'static> {
            let mut frame = match job {
                Job::Image { px, same, x, y, w, h, delay } => {
                    let (palette, buffer, transparent) = index_pixels(px, same);
                    gif::Frame { delay: *delay, dispose: gif::DisposalMethod::Keep, transparent, left: *x, top: *y, width: *w, height: *h, palette: Some(palette), buffer: buffer.into(), ..Default::default() }
                }
                Job::Hold(delay) => gif::Frame { delay: *delay, dispose: gif::DisposalMethod::Keep, transparent: Some(0), width: 1, height: 1, palette: Some(vec![0, 0, 0, 0, 0, 0]), buffer: vec![0u8].into(), ..Default::default() },
            };
            frame.make_lzw_pre_encoded();
            frame
        };
        let workers = cores.min(jobs.len());
        let mut frames: Vec<(usize, gif::Frame<'static>)> = if workers <= 1 {
            jobs.iter().enumerate().map(|(i, j)| (i, encode(j))).collect()
        } else {
            std::thread::scope(|s| {
                let handles: Vec<_> = (0..workers)
                    .map(|_| {
                        s.spawn(|| {
                            let mut done = Vec::new();
                            loop {
                                let i = next.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
                                let Some(job) = jobs.get(i) else { break };
                                done.push((i, encode(job)));
                            }
                            done
                        })
                    })
                    .collect();
                handles.into_iter().flat_map(|h| h.join().expect("GIF frame encoder panicked")).collect()
            })
        };
        frames.sort_by_key(|(i, _)| *i);
        for (_, f) in &frames {
            self.enc.write_lzw_pre_encoded_frame(f)?;
        }
        Ok(())
    }}

fn scaled_size(w: u32, h: u32, max_w: Option<u32>) -> (u32, u32) {
    match max_w {
        Some(m) if w > m && m > 0 => {
            let nh = ((h as u64 * m as u64 + w as u64 / 2) / w as u64).max(1) as u32;
            (m, nh)
        }
        _ => (w, h),
    }
}

/// BGRA bitmap to 0x00RRGGBB, averaging each output pixel's whole source footprint (box
/// filter). Alpha is ignored: captured frames do not define it.
fn downscale(b: &Bitmap, ow: u32, oh: u32) -> Vec<u32> {
    let (iw, ih) = (b.width() as usize, b.height() as usize);
    let src = b.bgra();
    if (ow as usize, oh as usize) == (iw, ih) {
        // A BGRA pixel read little-endian is 0xAARRGGBB: dropping alpha is the packing.
        return src.chunks_exact(4).map(|p| u32::from_le_bytes([p[0], p[1], p[2], p[3]]) & 0x00FF_FFFF).collect();
    }
    let (ow, oh) = (ow as usize, oh as usize);
    let span = |i: usize, n_in: usize, n_out: usize| {
        let a = i * n_in / n_out;
        let b = ((i + 1) * n_in / n_out).max(a + 1).min(n_in);
        (a, b)
    };
    let xs: Vec<(usize, usize)> = (0..ow).map(|x| span(x, iw, ow)).collect();
    let mut out = vec![0u32; ow * oh];
    // Output rows are independent; this ran in order for every frame (3.1 ms for 1280x720
    // to 960x540, `gif_frame_steps`), so large frames are split across cores.
    let rows = |first: usize, out: &mut [u32]| {
        let mut acc = vec![[0u32; 3]; ow];
        for (k, line) in out.chunks_exact_mut(ow).enumerate() {
            let (y0, y1) = span(first + k, ih, oh);
            acc.iter_mut().for_each(|a| *a = [0; 3]);
            for sy in y0..y1 {
                let row = &src[sy * iw * 4..(sy + 1) * iw * 4];
                for (a, &(x0, x1)) in acc.iter_mut().zip(&xs) {
                    for p in row[x0 * 4..x1 * 4].chunks_exact(4) {
                        a[0] += p[0] as u32;
                        a[1] += p[1] as u32;
                        a[2] += p[2] as u32;
                    }
                }
            }
            for ((o, a), &(x0, x1)) in line.iter_mut().zip(&acc).zip(&xs) {
                let n = ((x1 - x0) * (y1 - y0)) as u32;
                let avg = |v: u32| (v + n / 2) / n;
                *o = avg(a[2]) << 16 | avg(a[1]) << 8 | avg(a[0]);
            }
        }
    };
    let parts = if iw * ih < 500_000 { 1 } else { std::thread::available_parallelism().map(|n| n.get()).unwrap_or(4).min(4) };
    let per = oh.div_ceil(parts).max(1);
    std::thread::scope(|s| {
        let rows = &rows;
        let mut rest = out.as_mut_slice();
        let mut first = 0;
        while first < oh {
            let n = per.min(oh - first);
            let (mine, tail) = rest.split_at_mut(n * ow);
            rest = tail;
            if first + n == oh {
                rows(first, mine);
            } else {
                s.spawn(move || rows(first, mine));
            }
            first += n;
        }
    });
    out
}

/// Bounding box (x, y, w, h) of the pixels that differ, or None.
fn changed_rect(a: &[u32], b: &[u32], w: usize, h: usize) -> Option<(usize, usize, usize, usize)> {
    let row_differs = |y: usize| a[y * w..(y + 1) * w] != b[y * w..(y + 1) * w];
    let top = (0..h).find(|&y| row_differs(y))?;
    let bottom = (top..h).rev().find(|&y| row_differs(y)).unwrap_or(top);
    let (mut left, mut right) = (w, 0);
    for y in top..=bottom {
        let (ra, rb) = (&a[y * w..(y + 1) * w], &b[y * w..(y + 1) * w]);
        if let Some(l) = (0..left).find(|&x| ra[x] != rb[x]) {
            left = l;
        }
        if let Some(r) = (right..w).rev().find(|&x| ra[x] != rb[x]) {
            right = r;
        }
    }
    Some((left, top, right - left + 1, bottom - top + 1))
}

/// Hashes 24-bit colour keys with one multiply (Fibonacci hashing). The default hasher is
/// built to resist hostile keys, which costs several times more and buys nothing here.
#[derive(Default, Clone, Copy)]
struct ColorHasher(u64);

impl std::hash::Hasher for ColorHasher {
    fn finish(&self) -> u64 {
        // The multiply moves entropy upward; fold it back down, since the table indexes by
        // the low bits.
        self.0 ^ (self.0 >> 32)
    }
    fn write(&mut self, bytes: &[u8]) {
        for &b in bytes {
            self.0 = (self.0 ^ b as u64).wrapping_mul(0x9E37_79B9_7F4A_7C15);
        }
    }
    fn write_u32(&mut self, v: u32) {
        self.0 = (v as u64).wrapping_mul(0x9E37_79B9_7F4A_7C15);
    }
}

type ColorMap = HashMap<u32, u8, std::hash::BuildHasherDefault<ColorHasher>>;

/// Builds a palette for `px` and maps it. Pixels with `same[i]` become the transparent index.
/// Returns (RGB palette, indices, transparent index).
fn index_pixels(px: &[u32], same: &[bool]) -> (Vec<u8>, Vec<u8>, Option<u8>) {
    let any_same = same.iter().any(|&s| s);
    // Exact palette when the changed pixels have at most 255 colours (one slot is kept for
    // transparency).
    let mut exact = ColorMap::default();
    let mut fits = true;
    // Screen content comes in long runs of one colour: a pixel equal to the one before it
    // needs no lookup (here and when mapping below).
    let mut prev = None;
    for (&p, &s) in px.iter().zip(same) {
        if s || prev == Some(p) || exact.contains_key(&p) {
            continue;
        }
        prev = Some(p);
        if exact.len() == 255 {
            fits = false;
            break;
        }
        exact.insert(p, exact.len() as u8);
    }
    let mut palette;
    let mut map: Box<dyn FnMut(u32) -> u8>;
    if fits {
        palette = vec![0u8; exact.len().max(1) * 3];
        for (&c, &i) in &exact {
            let i = i as usize * 3;
            palette[i..i + 3].copy_from_slice(&[(c >> 16) as u8, (c >> 8) as u8, c as u8]);
        }
        map = Box::new(move |p| exact[&p]);
    } else {
        let rgba: Vec<u8> = px
            .iter()
            .zip(same)
            .filter(|(_, &s)| !s)
            .flat_map(|(&c, _)| [(c >> 16) as u8, (c >> 8) as u8, c as u8, 255])
            .collect();
        // Sample factor 20: learning takes time in proportion to the pixels it samples, and
        // was most of a frame's cost. Measured (`gif_frame_steps`, 1280x720): factor 10
        // learned in 38-50 ms, 20 in 17-24 ms, for 0.3 dB less colour accuracy (35.56 to
        // 35.21 dB on screen content, 32.33 to 32.05 dB on a photo), which does not show.
        let nq = color_quant::NeuQuant::new(20, 255, &rgba);
        palette = nq.color_map_rgb();
        // Screen content repeats colours; caching the nearest-colour search is a large win.
        let mut cache = ColorMap::default();
        map = Box::new(move |p| {
            *cache.entry(p).or_insert_with(|| {
                nq.index_of(&[(p >> 16) as u8, (p >> 8) as u8, p as u8, 255]) as u8
            })
        });
    }
    let transparent = any_same.then(|| {
        let t = (palette.len() / 3) as u8;
        palette.extend_from_slice(&[0, 0, 0]);
        t
    });
    let mut last = None;
    let indices = px
        .iter()
        .zip(same)
        .map(|(&p, &s)| {
            if s {
                return transparent.unwrap_or(0);
            }
            match last {
                Some((q, i)) if q == p => i,
                _ => {
                    let i = map(p);
                    last = Some((p, i));
                    i
                }
            }
        })
        .collect();
    (palette, indices, transparent)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::Instant;

    struct Decoded {
        width: u16,
        height: u16,
        /// (left, top, width, height, delay) per stored frame.
        frames: Vec<(u16, u16, u16, u16, u16)>,
        /// Composited RGBA after the last frame.
        last: Vec<u8>,
    }

    fn decode(bytes: &[u8]) -> Decoded {
        let mut opts = gif::DecodeOptions::new();
        opts.set_color_output(gif::ColorOutput::RGBA);
        let mut d = opts.read_info(bytes).unwrap();
        let (w, h) = (d.width(), d.height());
        let mut canvas = vec![0u8; w as usize * h as usize * 4];
        let mut frames = Vec::new();
        while let Some(f) = d.read_next_frame().unwrap() {
            frames.push((f.left, f.top, f.width, f.height, f.delay));
            for y in 0..f.height as usize {
                for x in 0..f.width as usize {
                    let s = (y * f.width as usize + x) * 4;
                    if f.buffer[s + 3] == 0 {
                        continue;
                    }
                    let d = ((f.top as usize + y) * w as usize + f.left as usize + x) * 4;
                    canvas[d..d + 4].copy_from_slice(&f.buffer[s..s + 4]);
                }
            }
        }
        Decoded {
            width: w,
            height: h,
            frames,
            last: canvas,
        }
    }

    fn opts(fps: u32) -> GifOptions {
        GifOptions {
            fps,
            max_width: None,
            repeat: true,
        }
    }

    fn encode(frames: &[Bitmap], o: GifOptions) -> Vec<u8> {
        let (w, h) = (frames[0].width(), frames[0].height());
        let mut e = GifEncoder::new(Vec::new(), w, h, o).unwrap();
        for f in frames {
            e.frame(f).unwrap();
        }
        e.finish().unwrap()
    }

    /// A busy, screen-like background: text-ish strokes in a few colours on white.
    fn screen(w: u32, h: u32) -> Bitmap {
        let mut b = Bitmap::filled(w, h, [255, 255, 255, 255]);
        for y in 0..h {
            for x in 0..w {
                let line = (y / 18) % 3;
                let glyph = (x / 7 + y / 18 * 5) % 11;
                if y % 18 > 3 && y % 18 < 14 && glyph < 8 && (x * 7 + y * 3) % 5 < 2 {
                    let c =
                        [[40, 40, 40, 255], [200, 90, 20, 255], [30, 120, 220, 255]][line as usize];
                    b.set_pixel(x, y, c);
                }
            }
        }
        b
    }

    fn with_square(bg: &Bitmap, x: u32, y: u32) -> Bitmap {
        let mut b = bg.clone();
        for yy in y..y + 20 {
            for xx in x..x + 20 {
                b.set_pixel(xx, yy, [0, 0, 255, 255]);
            }
        }
        b
    }

    #[test]
    fn decodes_with_right_count_size_and_delays() {
        let bg = screen(120, 80);
        let frames: Vec<Bitmap> = (0..10).map(|i| with_square(&bg, i * 5, 10)).collect();
        let d = decode(&encode(&frames, opts(10)));
        assert_eq!((d.width, d.height), (120, 80));
        assert_eq!(d.frames.len(), 10);
        assert!(d.frames.iter().all(|f| f.4 == 10), "{:?}", d.frames);
        // The final composite equals the final input.
        let want = frames[9].to_rgba();
        assert_eq!(d.last, want);
    }

    #[test]
    fn identical_frames_extend_the_delay() {
        let bg = screen(64, 48);
        let a = with_square(&bg, 0, 0);
        let b = with_square(&bg, 30, 20);
        let frames = vec![a.clone(), a.clone(), a.clone(), a, b.clone(), b.clone(), b];
        let d = decode(&encode(&frames, opts(10)));
        let delays: Vec<u16> = d.frames.iter().map(|f| f.4).collect();
        assert_eq!(delays, vec![40, 30]);
    }

    #[test]
    fn delays_carry_rounding_and_respect_browser_minimum() {
        // 30 fps = 3.33 cs per frame: delays alternate 3/4 and total exactly 100 cs.
        let bg = screen(40, 40);
        let frames: Vec<Bitmap> = (0..30).map(|i| with_square(&bg, i % 20, 5)).collect();
        let d = decode(&encode(&frames, opts(30)));
        let total: u32 = d.frames.iter().map(|f| f.4 as u32).sum();
        assert_eq!(total, 100);
        assert!(
            d.frames.iter().all(|f| f.4 == 3 || f.4 == 4),
            "{:?}",
            d.frames
        );
        // 60 fps: no delay below 2 cs, total still 1 s.
        let frames: Vec<Bitmap> = (0..60).map(|i| with_square(&bg, i % 20, 5)).collect();
        let d = decode(&encode(&frames, opts(60)));
        let total: u32 = d.frames.iter().map(|f| f.4 as u32).sum();
        assert_eq!(total, 100);
        assert!(d.frames.iter().all(|f| f.4 >= 2), "{:?}", d.frames);
        assert!(d.frames.len() >= 30, "{}", d.frames.len());
    }

    #[test]
    fn moving_rectangle_stores_only_changes() {
        let bg = screen(640, 360);
        let frames: Vec<Bitmap> = (0..30)
            .map(|i| with_square(&bg, 20 + i * 15, 100 + i * 5))
            .collect();
        let delta = encode(&frames, opts(30));
        // Baseline: every frame stored whole.
        let mut full = gif::Encoder::new(Vec::new(), 640, 360, &[]).unwrap();
        for f in &frames {
            let px = downscale(f, 640, 360);
            let (palette, buffer, _) = index_pixels(&px, &vec![false; px.len()]);
            let frame = gif::Frame {
                delay: 3,
                width: 640,
                height: 360,
                palette: Some(palette),
                buffer: buffer.into(),
                ..Default::default()
            };
            full.write_frame(&frame).unwrap();
        }
        let full = full.into_inner().unwrap();
        println!(
            "moving square 640x360x30: {} bytes with change rectangles, {} bytes as full frames",
            delta.len(),
            full.len()
        );
        assert!(delta.len() * 10 < full.len());
        let d = decode(&delta);
        assert_eq!(d.last, frames[29].to_rgba());
        // All but the first frame are small rectangles.
        assert!(
            d.frames[1..].iter().all(|f| f.2 <= 40 && f.3 <= 30),
            "{:?}",
            &d.frames[..3]
        );
    }

    #[test]
    fn colours_survive() {
        // Flat colour: exact palette, so exact.
        let flat = Bitmap::filled(50, 30, [30, 144, 255, 255]);
        let d = decode(&encode(&[flat], opts(10)));
        assert!(d.last.chunks_exact(4).all(|p| p == [255, 144, 30, 255]));
        // A smooth gradient with far more than 256 colours goes through NeuQuant.
        let mut g = Bitmap::new(256, 64);
        for y in 0..64u32 {
            for x in 0..256u32 {
                g.set_pixel(x, y, [(y * 4) as u8, (255 - x) as u8, x as u8, 255]);
            }
        }
        // Half the frame is one flat colour; it must stay close even on the lossy path.
        for y in 32..64u32 {
            for x in 0..256u32 {
                g.set_pixel(x, y, [30, 144, 255, 255]);
            }
        }
        let d = decode(&encode(&[g.clone()], opts(10)));
        let want = g.to_rgba();
        let errs: Vec<i32> = d
            .last
            .iter()
            .zip(&want)
            .map(|(a, b)| (*a as i32 - *b as i32).abs())
            .collect();
        let worst = *errs.iter().max().unwrap();
        let mean = errs.iter().sum::<i32>() as f64 / errs.len() as f64;
        let flat_worst = d.last[32 * 256 * 4..]
            .chunks_exact(4)
            .map(|p| {
                (p[0] as i32 - 255)
                    .abs()
                    .max((p[1] as i32 - 144).abs())
                    .max((p[2] as i32 - 30).abs())
            })
            .max()
            .unwrap();
        println!("gradient after quantisation: mean channel error {mean:.2}, worst {worst}, flat area worst {flat_worst}");
        assert!(mean <= 6.0 && worst <= 64, "{mean} {worst}");
        assert!(flat_worst <= 4, "{flat_worst}");
    }

    #[test]
    fn max_width_downscales_with_box_filter() {
        let mut b = Bitmap::new(200, 100);
        for y in 0..100 {
            for x in 0..200 {
                let v = if (x + y) % 2 == 0 { 255 } else { 0 };
                b.set_pixel(x, y, [v, v, v, 255]);
            }
        }
        let o = GifOptions {
            fps: 10,
            max_width: Some(100),
            repeat: false,
        };
        let d = decode(&encode(&[b], o));
        assert_eq!((d.width, d.height), (100, 50));
        assert!(
            d.last
                .chunks_exact(4)
                .all(|p| p[0] == 128 && p[1] == 128 && p[2] == 128),
            "{:?}",
            &d.last[..8]
        );
    }

    #[test]
    fn errors_are_specific() {
        assert!(matches!(
            GifEncoder::new(Vec::new(), 0, 10, opts(10)),
            Err(GifError::InvalidSize { .. })
        ));
        assert!(matches!(
            GifEncoder::new(Vec::new(), 10, 10, opts(0)),
            Err(GifError::InvalidOptions(_))
        ));
        let mut e = GifEncoder::new(Vec::new(), 10, 10, opts(10)).unwrap();
        assert!(matches!(
            e.frame(&Bitmap::new(5, 5)),
            Err(GifError::FrameSize { .. })
        ));
        assert!(matches!(e.finish(), Err(GifError::NoFrames)));
    }

    #[test]
    fn encode_speed_1280x720() {
        let bg = screen(1280, 720);
        let mut photo = bg.clone();
        // One frame with a photo-like area (> 255 colours) to time the NeuQuant path too.
        for y in 200..500u32 {
            for x in 300..900u32 {
                photo.set_pixel(x, y, [(x * 3 + y) as u8, (y * 5) as u8, (x ^ y) as u8, 255]);
            }
        }
        let frames: Vec<Bitmap> = (0..20)
            .map(|i| with_square(&bg, 40 + i * 50, 300))
            .collect();
        // A scroll: every row changes, still few colours (exact palette, whole frame).
        let mut scrolled = Bitmap::new(1280, 720);
        scrolled.blit(&bg, 0, -18);
        // `frame` stores the previous distinct image, so each call below is timed as the cost
        // of storing the frame passed one call earlier.
        let mut sequence: Vec<&Bitmap> = frames.iter().collect();
        sequence.push(&scrolled);
        sequence.push(&photo);
        sequence.push(&frames[0]);
        let mut e = GifEncoder::new(Vec::new(), 1280, 720, opts(30)).unwrap();
        let mut times = Vec::new();
        for f in &sequence {
            let t = Instant::now();
            e.frame(f).unwrap();
            times.push(t.elapsed().as_secs_f64() * 1000.0);
        }
        let out = e.finish().unwrap();
        let n = times.len();
        let small = &times[2..frames.len() + 1];
        println!(
            "1280x720 GIF store times: full first frame {:.1} ms, small change {:.2} ms avg, \
             full-frame scroll {:.1} ms, photo area (NeuQuant 600x300) {:.1} ms; {} frames -> {} bytes",
            times[1],
            small.iter().sum::<f64>() / small.len() as f64,
            times[n - 2],
            times[n - 1],
            n,
            out.len()
        );
    }

    /// Where one frame's compression time goes, step by step, for a 1280x720 frame of screen
    /// content with a photo-like area (more than 255 colours, so NeuQuant runs).
    /// `cargo test -p lx-core --release gif_frame_steps -- --ignored --nocapture`
    #[test]
    #[ignore]
    fn gif_frame_steps() {
        let bg = screen(1280, 720);
        let mut f = Bitmap::new(1280, 720);
        f.blit(&bg, 0, -21);
        for y in 200..420u32 {
            for x in 100..500u32 {
                f.set_pixel(x, y, [(x * 3 + y) as u8, (y * 5) as u8, (x ^ y) as u8, 255]);
            }
        }
        let ms = |t: Instant| t.elapsed().as_secs_f64() * 1000.0;
        for _ in 0..3 {
            let t = Instant::now();
            std::hint::black_box(downscale(&f, 960, 540));
            let small = ms(t);
            let t = Instant::now();
            std::hint::black_box(downscale(&f, 1280, 720));
            println!("downscale 1280x720 to 960x540 {small:.2} ms; same-size repack {:.2} ms", ms(t));
        }
        let px = downscale(&f, 1280, 720);
        let same = vec![false; px.len()];
        for _ in 0..3 {
            let t = Instant::now();
            let rgba: Vec<u8> = px.iter().flat_map(|&c| [(c >> 16) as u8, (c >> 8) as u8, c as u8, 255]).collect();
            let a = ms(t);
            let t = Instant::now();
            let nq = color_quant::NeuQuant::new(10, 255, &rgba);
            let b = ms(t);
            let t = Instant::now();
            let mut cache = ColorMap::default();
            let idx: Vec<u8> = px.iter().map(|&p| *cache.entry(p).or_insert_with(|| nq.index_of(&[(p >> 16) as u8, (p >> 8) as u8, p as u8, 255]) as u8)).collect();
            let c = ms(t);
            let t = Instant::now();
            let (palette, buffer, transparent) = index_pixels(&px, &same);
            let whole = ms(t);
            let t = Instant::now();
            let mut frame = gif::Frame { width: 1280, height: 720, palette: Some(palette), buffer: buffer.into(), transparent, ..Default::default() };
            frame.make_lzw_pre_encoded();
            let d = ms(t);
            println!("RGBA copy {a:.1} ms, NeuQuant learn {b:.1} ms, map {c:.1} ms ({} colours); index_pixels in all {whole:.1} ms; LZW {d:.1} ms", cache.len());
            std::hint::black_box(idx);
        }
        // Speed against colour error for NeuQuant's sample factor, on this frame and on a
        // smooth photo-like frame.
        let mut photo = Bitmap::new(1280, 720);
        for y in 0..720u32 {
            for x in 0..1280u32 {
                let r = (128.0 + 100.0 * ((x as f32) / 97.0).sin() * ((y as f32) / 53.0).cos()) as u8;
                let g = (128.0 + 90.0 * ((x as f32 + y as f32) / 141.0).sin()) as u8;
                let b = ((x * 255 / 1280 + y * 255 / 720) / 2) as u8;
                photo.set_pixel(x, y, [b, g, r, 255]);
            }
        }
        for (name, img) in [("screen + photo area", &f), ("smooth photo", &photo)] {
            let px = downscale(img, 1280, 720);
            let rgba: Vec<u8> = px.iter().flat_map(|&c| [(c >> 16) as u8, (c >> 8) as u8, c as u8, 255]).collect();
            for factor in [10, 15, 20, 30] {
                let t = Instant::now();
                let nq = color_quant::NeuQuant::new(factor, 255, &rgba);
                let learn = ms(t);
                let pal = nq.color_map_rgb();
                let mut cache = ColorMap::default();
                let mut err = 0f64;
                for &p in &px {
                    let i = *cache.entry(p).or_insert_with(|| nq.index_of(&[(p >> 16) as u8, (p >> 8) as u8, p as u8, 255]) as u8) as usize * 3;
                    for (k, sh) in [16, 8, 0].iter().enumerate() {
                        let d = ((p >> sh) & 255) as f64 - pal[i + k] as f64;
                        err += d * d;
                    }
                }
                let mse = err / (px.len() * 3) as f64;
                println!("{name}: sample factor {factor}: learn {learn:.1} ms, PSNR {:.2} dB", 10.0 * (255.0f64 * 255.0 / mse).log10());
            }
        }
    }

    /// A whole clip, one core against all: 60 frames of 1280x720 where most frames change
    /// everywhere (a scroll, a photo moving), the case that made GIF conversion slow.
    #[test]
    fn clip_speed_one_core_vs_all() {
        let bg = screen(1280, 720);
        let frames: Vec<Bitmap> = (0..60u32)
            .map(|i| {
                let mut f = Bitmap::new(1280, 720);
                f.blit(&bg, 0, -(i as i32 * 7));
                for y in 200..420u32 {
                    for x in (100 + i * 9)..(500 + i * 9) {
                        f.set_pixel(x, y, [(x * 3 + y + i) as u8, (y * 5) as u8, (x ^ y) as u8, 255]);
                    }
                }
                f
            })
            .collect();
        let run = |threads: usize| {
            let t = Instant::now();
            let mut e = GifEncoder::new(Vec::new(), 1280, 720, opts(15)).unwrap();
            e.max_threads = threads;
            for f in &frames {
                e.frame(f).unwrap();
            }
            let before_finish = e.flush_time;
            let mut flush = before_finish;
            let out = {
                let started = Instant::now();
                let o = e.finish().unwrap();
                flush += started.elapsed();
                o
            };
            println!("  threads {threads}: total {:.0} ms, of which compressing batches about {:.0} ms", t.elapsed().as_secs_f64() * 1000.0, flush.as_secs_f64() * 1000.0);
            (t.elapsed().as_secs_f64() * 1000.0, out)
        };
        let (one, a) = run(1);
        let (all, b) = run(16);
        assert_eq!(a, b, "parallel output must be byte-identical");
        println!("60-frame 1280x720 clip: one core {one:.0} ms, all cores {all:.0} ms ({:.1}x), {} KB", one / all, a.len() / 1024);
    }
}