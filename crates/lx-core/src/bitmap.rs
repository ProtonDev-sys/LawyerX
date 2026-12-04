//! The one CPU image type used across LawyerX.
//!
//! Pixels are stored as tightly packed BGRA8, top row first. BGRA is what Windows
//! capture APIs and the clipboard use natively, so the hot path (capture, crop, copy)
//! never swaps channels. Encoders convert only when a format needs RGBA.

use crate::geom::Rect;

/// Alpha bytes of four BGRA pixels, for or-ing 16 bytes at a time.
const ALPHA16: u128 = 0xFF000000_FF000000_FF000000_FF000000;

/// Sets every pixel's alpha to 255, 16 bytes per step (the compiler turns this into one
/// vector OR per step; the byte-at-a-time loop it replaces was not vectorised).
pub fn set_opaque(bgra: &mut [u8]) {
    let mut chunks = bgra.chunks_exact_mut(16);
    for c in &mut chunks {
        let v = u128::from_le_bytes(c.try_into().unwrap()) | ALPHA16;
        c.copy_from_slice(&v.to_le_bytes());
    }
    for px in chunks.into_remainder().chunks_exact_mut(4) {
        px[3] = 255;
    }
}

/// Copies BGRA pixels and makes them opaque in the same pass, while the row is in cache.
/// Screen captures do not promise a meaningful alpha channel.
pub fn copy_opaque(dst: &mut [u8], src: &[u8]) {
    debug_assert_eq!(dst.len(), src.len());
    let mut d = dst.chunks_exact_mut(16);
    let mut s = src.chunks_exact(16);
    for (dc, sc) in (&mut d).zip(&mut s) {
        let v = u128::from_le_bytes(sc.try_into().unwrap()) | ALPHA16;
        dc.copy_from_slice(&v.to_le_bytes());
    }
    for (dp, sp) in d.into_remainder().chunks_exact_mut(4).zip(s.remainder().chunks_exact(4)) {
        dp.copy_from_slice(sp);
        dp[3] = 255;
    }
}

/// Copies a `w`x`h` BGRA image whose rows start `pitch` bytes apart (mapped GPU memory, say)
/// into `dst`, turned `quarter_turns` quarter turns clockwise and tightly packed; with
/// `opaque`, alpha is set to 255 on the way.
///
/// Each output pixel is gathered from the source in 64-pixel-wide tiles, so a quarter turn
/// reuses each source cache line for 16 output rows instead of fetching it once per pixel,
/// and large images are split across cores by output rows.
pub fn rotate_into(src: &[u8], pitch: usize, w: usize, h: usize, quarter_turns: u32, opaque: bool, dst: &mut [u8]) {
    if w == 0 || h == 0 {
        return;
    }
    assert!(pitch >= w * 4 && src.len() >= (h - 1) * pitch + w * 4, "source smaller than its size says");
    assert_eq!(dst.len(), w * h * 4, "destination size");
    let turns = quarter_turns % 4;
    let (ow, oh) = if turns % 2 == 1 { (h, w) } else { (w, h) };
    // Output pixel (ox, oy) is read from byte base + ox * dx + oy * dy of the source.
    let (p, last_row, last_col) = (pitch as isize, (h - 1) as isize * pitch as isize, (w - 1) as isize * 4);
    let (base, dx, dy) = match turns {
        0 => (0, 4, p),
        1 => (last_row, -p, 4),
        2 => (last_row + last_col, -4, -p),
        _ => (last_col, p, -4),
    };
    let alpha = if opaque { 0xff00_0000u32.to_le() } else { 0 };
    let band = |rows: std::ops::Range<usize>, out: &mut [u8]| {
        const TILE: usize = 64;
        let s = src.as_ptr();
        let o = out.as_mut_ptr() as *mut u32;
        for tx in (0..ow).step_by(TILE) {
            let tend = (tx + TILE).min(ow);
            for oy in rows.clone() {
                let from = base + oy as isize * dy;
                let to = (oy - rows.start) * ow;
                for ox in tx..tend {
                    // In bounds: every (ox, oy) of the output maps to a pixel of the
                    // source, whose size was checked above, and `out` holds these rows.
                    unsafe {
                        let px = (s.offset(from + ox as isize * dx) as *const u32).read_unaligned();
                        o.add(to + ox).write_unaligned(px | alpha);
                    }
                }
            }
        }
    };
    let band = &band;
    // Under ~0.5 MP one core is quicker than starting threads.
    let cores = if w * h < 500_000 { 1 } else { std::thread::available_parallelism().map(|n| n.get()).unwrap_or(4).min(8) };
    let per = oh.div_ceil(cores).max(1);
    std::thread::scope(|scope| {
        let mut rest = dst;
        let mut start = 0;
        while start < oh {
            let end = (start + per).min(oh);
            let (mine, tail) = rest.split_at_mut((end - start) * ow * 4);
            rest = tail;
            if end == oh {
                band(start..end, mine);
            } else {
                scope.spawn(move || band(start..end, mine));
            }
            start = end;
        }
    });
}

#[derive(Clone, PartialEq, Eq)]
pub struct Bitmap {
    width: u32,
    height: u32,
    data: Vec<u8>,
}

impl std::fmt::Debug for Bitmap {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "Bitmap({}x{})", self.width, self.height)
    }
}

impl Bitmap {
    pub fn new(width: u32, height: u32) -> Self {
        Self { width, height, data: vec![0; width as usize * height as usize * 4] }
    }

    pub fn filled(width: u32, height: u32, bgra: [u8; 4]) -> Self {
        let mut b = Self::new(width, height);
        for px in b.data.chunks_exact_mut(4) {
            px.copy_from_slice(&bgra);
        }
        b
    }

    /// Wraps existing BGRA bytes. Returns `None` if the length does not match.
    pub fn from_bgra(width: u32, height: u32, data: Vec<u8>) -> Option<Self> {
        (data.len() == width as usize * height as usize * 4).then_some(Self { width, height, data })
    }

    pub fn from_rgba(width: u32, height: u32, mut data: Vec<u8>) -> Option<Self> {
        if data.len() != width as usize * height as usize * 4 {
            return None;
        }
        for px in data.chunks_exact_mut(4) {
            px.swap(0, 2);
        }
        Some(Self { width, height, data })
    }

    pub fn width(&self) -> u32 {
        self.width
    }

    pub fn height(&self) -> u32 {
        self.height
    }

    pub fn stride(&self) -> usize {
        self.width as usize * 4
    }

    pub fn bounds(&self) -> Rect {
        Rect::new(0, 0, self.width as i32, self.height as i32)
    }

    pub fn bgra(&self) -> &[u8] {
        &self.data
    }

    pub fn bgra_mut(&mut self) -> &mut [u8] {
        &mut self.data
    }

    pub fn into_bgra(self) -> Vec<u8> {
        self.data
    }

    pub fn row(&self, y: u32) -> &[u8] {
        let s = self.stride();
        &self.data[y as usize * s..(y as usize + 1) * s]
    }

    pub fn row_mut(&mut self, y: u32) -> &mut [u8] {
        let s = self.stride();
        &mut self.data[y as usize * s..(y as usize + 1) * s]
    }

    pub fn pixel(&self, x: u32, y: u32) -> [u8; 4] {
        let i = (y as usize * self.width as usize + x as usize) * 4;
        [self.data[i], self.data[i + 1], self.data[i + 2], self.data[i + 3]]
    }

    pub fn set_pixel(&mut self, x: u32, y: u32, bgra: [u8; 4]) {
        let i = (y as usize * self.width as usize + x as usize) * 4;
        self.data[i..i + 4].copy_from_slice(&bgra);
    }

    /// Returns a copy of the part of this bitmap inside `r`. `r` is clipped to the bitmap.
    pub fn crop(&self, r: Rect) -> Bitmap {
        let Some(r) = r.intersect(&self.bounds()) else {
            return Bitmap::new(0, 0);
        };
        let mut out = Bitmap::new(r.w as u32, r.h as u32);
        let n = r.w as usize * 4;
        for y in 0..r.h as usize {
            let src = (r.y as usize + y) * self.stride() + r.x as usize * 4;
            out.data[y * n..(y + 1) * n].copy_from_slice(&self.data[src..src + n]);
        }
        out
    }

    /// Copies `src` into this bitmap with its top-left corner at (`dx`, `dy`), clipping
    /// to this bitmap's bounds. No blending: the source replaces the destination.
    pub fn blit(&mut self, src: &Bitmap, dx: i32, dy: i32) {
        let dst_rect = Rect::new(dx, dy, src.width as i32, src.height as i32);
        let Some(vis) = dst_rect.intersect(&self.bounds()) else {
            return;
        };
        let n = vis.w as usize * 4;
        let dstride = self.stride();
        for y in 0..vis.h {
            let sy = (vis.y - dy + y) as usize;
            let sx = (vis.x - dx) as usize;
            let s = sy * src.stride() + sx * 4;
            let d = (vis.y + y) as usize * dstride + vis.x as usize * 4;
            self.data[d..d + n].copy_from_slice(&src.data[s..s + n]);
        }
    }

    /// Sets every alpha byte to 255. Captured desktops are opaque, but some capture
    /// paths leave alpha undefined, which makes pasted images transparent in some apps.
    pub fn make_opaque(&mut self) {
        set_opaque(&mut self.data);
    }

    /// Rotated a quarter turn clockwise.
    pub fn rotate_cw(&self) -> Bitmap {
        self.rotated(1)
    }

    /// Rotated a quarter turn anticlockwise.
    pub fn rotate_ccw(&self) -> Bitmap {
        self.rotated(3)
    }

    /// Rotated half a turn.
    pub fn rotate_180(&self) -> Bitmap {
        self.rotated(2)
    }

    /// Rotated `quarter_turns` quarter turns clockwise.
    pub fn rotated(&self, quarter_turns: u32) -> Bitmap {
        let (w, h) = (self.width as usize, self.height as usize);
        let (ow, oh) = if quarter_turns % 2 == 1 { (h, w) } else { (w, h) };
        let mut data = vec![0u8; w * h * 4];
        rotate_into(&self.data, w * 4, w, h, quarter_turns, false, &mut data);
        Bitmap { width: ow as u32, height: oh as u32, data }
    }

    /// Mirrored left to right.
    pub fn flip_horizontal(&self) -> Bitmap {
        let mut px = self.as_u32();
        for row in px.chunks_exact_mut(self.width.max(1) as usize) {
            row.reverse();
        }
        Self::from_u32(self.width, self.height, px)
    }

    /// Mirrored top to bottom.
    pub fn flip_vertical(&self) -> Bitmap {
        let stride = self.stride();
        let mut data = Vec::with_capacity(self.data.len());
        for row in self.data.chunks_exact(stride.max(1)).rev() {
            data.extend_from_slice(row);
        }
        Bitmap { width: self.width, height: self.height, data }
    }

    fn as_u32(&self) -> Vec<u32> {
        self.data.chunks_exact(4).map(|p| u32::from_le_bytes([p[0], p[1], p[2], p[3]])).collect()
    }

    fn from_u32(width: u32, height: u32, px: Vec<u32>) -> Bitmap {
        Bitmap { width, height, data: px.into_iter().flat_map(u32::to_le_bytes).collect() }
    }

    /// Channel-swapped copy for encoders that need RGBA.
    pub fn to_rgba(&self) -> Vec<u8> {
        let mut out = self.data.clone();
        for px in out.chunks_exact_mut(4) {
            px.swap(0, 2);
        }
        out
    }

    /// RGB copy without alpha, for encoders that store opaque images.
    pub fn to_rgb(&self) -> Vec<u8> {
        let mut out = Vec::with_capacity(self.width as usize * self.height as usize * 3);
        for px in self.data.chunks_exact(4) {
            out.extend_from_slice(&[px[2], px[1], px[0]]);
        }
        out
    }

    /// Straight-alpha pixels laid on white, opaque (what ShareX hands to formats without
    /// alpha: JPEG and the clipboard's plain bitmap). Opaque images come back as they are.
    pub fn on_white(&self) -> std::borrow::Cow<'_, Bitmap> {
        if self.is_opaque() {
            return std::borrow::Cow::Borrowed(self);
        }
        let mut b = self.clone();
        for px in b.data.chunks_exact_mut(4) {
            let a = px[3] as u32;
            for c in &mut px[..3] {
                *c = ((*c as u32 * a + 255 * (255 - a) + 127) / 255) as u8;
            }
            px[3] = 255;
        }
        std::borrow::Cow::Owned(b)
    }

    /// Straight alpha to premultiplied (colour times alpha), as textures are drawn.
    pub fn premultiply(&mut self) {
        for px in self.data.chunks_exact_mut(4) {
            let a = px[3] as u32;
            if a < 255 {
                for c in &mut px[..3] {
                    *c = ((*c as u32 * a + 127) / 255) as u8;
                }
            }
        }
    }

    /// Premultiplied alpha back to straight (what files and the clipboard hold).
    pub fn unpremultiply(&mut self) {
        for px in self.data.chunks_exact_mut(4) {
            let a = px[3] as u32;
            if a > 0 && a < 255 {
                for c in &mut px[..3] {
                    *c = ((*c as u32 * 255 + a / 2) / a).min(255) as u8;
                }
            }
        }
    }

    pub fn is_opaque(&self) -> bool {
        self.data.chunks_exact(4).all(|px| px[3] == 255)
    }

    /// Box-filter downscale so the result fits inside `max_w` x `max_h`, keeping the
    /// aspect ratio. Never upscales. Used for thumbnails.
    pub fn thumbnail(&self, max_w: u32, max_h: u32) -> Bitmap {
        if self.width == 0 || self.height == 0 {
            return Bitmap::new(0, 0);
        }
        let scale = (max_w as f64 / self.width as f64).min(max_h as f64 / self.height as f64).min(1.0);
        let tw = ((self.width as f64 * scale).round() as u32).max(1);
        let th = ((self.height as f64 * scale).round() as u32).max(1);
        self.resized(tw, th)
    }

    /// Resized to exactly `tw` x `th` (ShareX's Resize effect: a 0 keeps the aspect ratio from
    /// the other). Box filter, so shrinking averages; growing repeats pixels.
    pub fn resized(&self, tw: u32, th: u32) -> Bitmap {
        if self.width == 0 || self.height == 0 || (tw == 0 && th == 0) {
            return Bitmap::new(0, 0);
        }
        let (tw, th) = match (tw, th) {
            (0, h) => (((self.width as f64 * h as f64 / self.height as f64).round() as u32).max(1), h),
            (w, 0) => (w, ((self.height as f64 * w as f64 / self.width as f64).round() as u32).max(1)),
            wh => wh,
        };
        if tw == self.width && th == self.height {
            return self.clone();
        }
        // Each output pixel is the average of its source box. The boxes' columns are worked
        // out once, rows are summed into one accumulator per output column, and large
        // images are split across cores by output rows (it runs on the interface thread for
        // the card shown after every capture).
        let span = |i: u32, n_in: u32, n_out: u32| {
            let a = (i as u64 * n_in as u64 / n_out as u64) as usize;
            let b = (((i + 1) as u64 * n_in as u64 / n_out as u64) as usize).max(a + 1).min(n_in as usize);
            (a, b)
        };
        let xs: Vec<(usize, usize)> = (0..tw).map(|tx| span(tx, self.width, tw)).collect();
        let stride = self.stride();
        let rows = |first: usize, out: &mut [u8]| {
            let mut acc = vec![[0u32; 4]; tw as usize];
            for (k, line) in out.chunks_exact_mut(tw as usize * 4).enumerate() {
                let (y0, y1) = span((first + k) as u32, self.height, th);
                acc.fill([0; 4]);
                for y in y0..y1 {
                    let row = &self.data[y * stride..(y + 1) * stride];
                    for (a, &(x0, x1)) in acc.iter_mut().zip(&xs) {
                        for p in row[x0 * 4..x1 * 4].chunks_exact(4) {
                            a[0] += p[0] as u32;
                            a[1] += p[1] as u32;
                            a[2] += p[2] as u32;
                            a[3] += p[3] as u32;
                        }
                    }
                }
                for ((o, a), &(x0, x1)) in line.chunks_exact_mut(4).zip(&acc).zip(&xs) {
                    let n = ((y1 - y0) * (x1 - x0)) as u32;
                    o.copy_from_slice(&[(a[0] / n) as u8, (a[1] / n) as u8, (a[2] / n) as u8, (a[3] / n) as u8]);
                }
            }
        };
        let mut data = vec![0u8; tw as usize * th as usize * 4];
        let parts = if (self.width as u64 * self.height as u64) < 1_000_000 { 1 } else { std::thread::available_parallelism().map(|n| n.get()).unwrap_or(4).min(8) };
        let per = (th as usize).div_ceil(parts).max(1);
        std::thread::scope(|s| {
            let rows = &rows;
            let mut rest = data.as_mut_slice();
            let mut first = 0;
            while first < th as usize {
                let n = per.min(th as usize - first);
                let (mine, tail) = rest.split_at_mut(n * tw as usize * 4);
                rest = tail;
                if first + n == th as usize {
                    rows(first, mine);
                } else {
                    s.spawn(move || rows(first, mine));
                }
                first += n;
            }
        });
        Bitmap { width: tw, height: th, data }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn gradient(w: u32, h: u32) -> Bitmap {
        let mut b = Bitmap::new(w, h);
        for y in 0..h {
            for x in 0..w {
                b.set_pixel(x, y, [x as u8, y as u8, (x + y) as u8, 255]);
            }
        }
        b
    }

    #[test]
    fn resized_keeps_aspect_when_one_side_is_zero() {
        let b = gradient(400, 200);
        let r = b.resized(100, 0);
        assert_eq!((r.width(), r.height()), (100, 50));
        assert_eq!((b.resized(0, 20).width(), b.resized(30, 40).height()), (40, 40));
        assert_eq!(b.thumbnail(100, 100).width(), 100, "thumbnail fits as before");
    }

    #[test]
    fn crop_takes_exact_pixels() {
        let b = gradient(16, 16);
        let c = b.crop(Rect::new(4, 5, 3, 2));
        assert_eq!((c.width(), c.height()), (3, 2));
        assert_eq!(c.pixel(0, 0), b.pixel(4, 5));
        assert_eq!(c.pixel(2, 1), b.pixel(6, 6));
    }

    #[test]
    fn crop_clips_to_bounds() {
        let b = gradient(16, 16);
        let c = b.crop(Rect::new(10, 10, 100, 100));
        assert_eq!((c.width(), c.height()), (6, 6));
        let empty = b.crop(Rect::new(50, 50, 4, 4));
        assert_eq!((empty.width(), empty.height()), (0, 0));
    }

    #[test]
    fn blit_clips_negative_offsets() {
        let mut dst = Bitmap::filled(8, 8, [0, 0, 0, 255]);
        let src = Bitmap::filled(4, 4, [9, 9, 9, 255]);
        dst.blit(&src, -2, -2);
        assert_eq!(dst.pixel(0, 0), [9, 9, 9, 255]);
        assert_eq!(dst.pixel(1, 1), [9, 9, 9, 255]);
        assert_eq!(dst.pixel(2, 2), [0, 0, 0, 255]);
    }

    #[test]
    fn rgba_round_trip() {
        let b = gradient(5, 3);
        let back = Bitmap::from_rgba(5, 3, b.to_rgba()).unwrap();
        assert_eq!(b, back);
    }

    #[test]
    fn thumbnail_keeps_aspect_and_never_upscales() {
        let b = gradient(200, 100);
        let t = b.thumbnail(50, 50);
        assert_eq!((t.width(), t.height()), (50, 25));
        let same = b.thumbnail(400, 400);
        assert_eq!((same.width(), same.height()), (200, 100));
    }

    /// The per-pixel box filter `thumbnail` replaced, to check the faster one against.
    fn thumbnail_reference(b: &Bitmap, max_w: u32, max_h: u32) -> Bitmap {
        let scale = (max_w as f64 / b.width as f64).min(max_h as f64 / b.height as f64).min(1.0);
        let tw = ((b.width as f64 * scale).round() as u32).max(1);
        let th = ((b.height as f64 * scale).round() as u32).max(1);
        let mut out = Bitmap::new(tw, th);
        for ty in 0..th {
            let y0 = (ty as u64 * b.height as u64 / th as u64) as u32;
            let y1 = (((ty + 1) as u64 * b.height as u64 / th as u64) as u32).max(y0 + 1).min(b.height);
            for tx in 0..tw {
                let x0 = (tx as u64 * b.width as u64 / tw as u64) as u32;
                let x1 = (((tx + 1) as u64 * b.width as u64 / tw as u64) as u32).max(x0 + 1).min(b.width);
                let mut acc = [0u32; 4];
                for y in y0..y1 {
                    for x in x0..x1 {
                        let p = b.pixel(x, y);
                        for c in 0..4 {
                            acc[c] += p[c] as u32;
                        }
                    }
                }
                let n = (y1 - y0) * (x1 - x0);
                out.set_pixel(tx, ty, [(acc[0] / n) as u8, (acc[1] / n) as u8, (acc[2] / n) as u8, (acc[3] / n) as u8]);
            }
        }
        out
    }

    #[test]
    fn thumbnail_matches_the_per_pixel_box_filter() {
        // Large (split across threads), odd ratios, very tall, and tiny targets.
        for (w, h, mw, mh) in [(2560u32, 1440u32, 800u32, 600u32), (1283, 777, 333, 222), (900, 16_384, 300, 300), (37, 23, 5, 5), (640, 480, 1, 1)] {
            let mut b = Bitmap::new(w, h);
            let mut seed = w * 31 + h;
            for p in b.data.chunks_exact_mut(4) {
                seed = seed.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
                p.copy_from_slice(&seed.to_le_bytes());
            }
            assert!(b.thumbnail(mw, mh) == thumbnail_reference(&b, mw, mh), "{w}x{h} into {mw}x{mh}");
        }
    }

    /// `cargo test -p lx-core --release thumbnail_speed -- --ignored --nocapture`
    #[test]
    #[ignore]
    fn thumbnail_speed() {
        let b = gradient(2560, 1440);
        let time = |f: &dyn Fn() -> Bitmap| {
            let mut v: Vec<f64> = (0..15)
                .map(|_| {
                    let t = std::time::Instant::now();
                    std::hint::black_box(f());
                    t.elapsed().as_secs_f64() * 1000.0
                })
                .collect();
            v.sort_by(|a, b| a.partial_cmp(b).unwrap());
            v[7]
        };
        let old = time(&|| thumbnail_reference(&b, 800, 600));
        let new = time(&|| b.thumbnail(800, 600));
        println!("thumbnail 2560x1440 to 800x450: per pixel {old:.2} ms, now {new:.2} ms");
    }
}

#[cfg(test)]
mod transform_tests {
    use super::*;

    fn sample() -> Bitmap {
        // 3 wide, 2 tall, every pixel distinct.
        let mut b = Bitmap::new(3, 2);
        for y in 0..2 {
            for x in 0..3 {
                b.set_pixel(x, y, [(y * 3 + x) as u8, 0, 0, 255]);
            }
        }
        b
    }

    fn ids(b: &Bitmap) -> Vec<Vec<u8>> {
        (0..b.height()).map(|y| (0..b.width()).map(|x| b.pixel(x, y)[0]).collect()).collect()
    }

    #[test]
    fn rotations_and_flips_move_pixels_where_expected() {
        let b = sample(); // [[0,1,2],[3,4,5]]
        assert_eq!(ids(&b.rotate_cw()), vec![vec![3, 0], vec![4, 1], vec![5, 2]]);
        assert_eq!(ids(&b.rotate_ccw()), vec![vec![2, 5], vec![1, 4], vec![0, 3]]);
        assert_eq!(ids(&b.rotate_180()), vec![vec![5, 4, 3], vec![2, 1, 0]]);
        assert_eq!(ids(&b.flip_horizontal()), vec![vec![2, 1, 0], vec![5, 4, 3]]);
        assert_eq!(ids(&b.flip_vertical()), vec![vec![3, 4, 5], vec![0, 1, 2]]);
        assert_eq!(b.rotate_cw().rotate_ccw(), b);
        assert_eq!(b.rotate_cw().rotate_cw(), b.rotate_180());
    }

    /// The obvious pixel-by-pixel quarter turns, to check the tiled one against.
    fn reference(src: &[u8], pitch: usize, w: usize, h: usize, turns: u32) -> Vec<u8> {
        let mut out = Vec::with_capacity(w * h * 4);
        let (ow, oh) = if turns % 2 == 1 { (h, w) } else { (w, h) };
        for oy in 0..oh {
            for ox in 0..ow {
                let (sx, sy) = match turns % 4 {
                    0 => (ox, oy),
                    1 => (oy, h - 1 - ox),
                    2 => (w - 1 - ox, h - 1 - oy),
                    _ => (w - 1 - oy, ox),
                };
                out.extend_from_slice(&src[sy * pitch + sx * 4..][..4]);
            }
        }
        out
    }

    #[test]
    fn tiled_rotation_matches_the_reference_on_a_large_padded_image() {
        // Odd sizes cross tile edges; over 0.5 MP so the work is split across threads; rows
        // padded like mapped GPU memory.
        let (w, h, pitch) = (1031usize, 517usize, 1031 * 4 + 52);
        let mut src = vec![0u8; pitch * h];
        let mut seed = 0x9e37_79b9u32;
        for b in src.iter_mut() {
            seed ^= seed << 13;
            seed ^= seed >> 17;
            seed ^= seed << 5;
            *b = seed as u8;
        }
        for turns in 0..4 {
            let mut dst = vec![0u8; w * h * 4];
            rotate_into(&src, pitch, w, h, turns, false, &mut dst);
            assert!(dst == reference(&src, pitch, w, h, turns), "{turns} quarter turns");
            rotate_into(&src, pitch, w, h, turns, true, &mut dst);
            assert!(dst.chunks_exact(4).all(|p| p[3] == 255));
        }
        // Image sizes too small for threads, and a single row.
        let b = sample();
        assert_eq!(b.rotated(4), b);
        assert_eq!(ids(&Bitmap::from_bgra(3, 1, vec![1, 0, 0, 0, 2, 0, 0, 0, 3, 0, 0, 0]).unwrap().rotate_cw()), vec![vec![1], vec![2], vec![3]]);
    }

    /// `cargo test -p lx-core --release rotation_speed -- --ignored --nocapture`
    #[test]
    #[ignore]
    fn rotation_speed() {
        let (w, h) = (2560usize, 1440usize);
        let src: Vec<u8> = (0..w * h * 4).map(|i| (i * 31) as u8).collect();
        let time = |f: &dyn Fn()| {
            let mut v: Vec<f64> = (0..15)
                .map(|_| {
                    let t = std::time::Instant::now();
                    f();
                    t.elapsed().as_secs_f64() * 1000.0
                })
                .collect();
            v.sort_by(|a, b| a.partial_cmp(b).unwrap());
            v[v.len() / 2]
        };
        let naive = time(&|| {
            std::hint::black_box(reference(&src, w * 4, w, h, 1));
        });
        let tiled = time(&|| {
            let mut dst = vec![0u8; w * h * 4];
            rotate_into(&src, w * 4, w, h, 1, true, &mut dst);
            std::hint::black_box(dst);
        });
        println!("quarter turn of {w}x{h}: pixel by pixel {naive:.2} ms, tiled and threaded {tiled:.2} ms");
    }
}

/// Joins images one after another (top to bottom, or left to right), centred across the
/// other direction, with `gap` pixels between them, on `background` (ShareX's Image combiner).
pub fn combine(images: &[Bitmap], vertical: bool, gap: u32, background: [u8; 4]) -> Bitmap {
    if images.is_empty() {
        return Bitmap::new(0, 0);
    }
    let gaps = gap * (images.len() as u32 - 1);
    let (w, h) = if vertical {
        (images.iter().map(|b| b.width()).max().unwrap_or(0), images.iter().map(|b| b.height()).sum::<u32>() + gaps)
    } else {
        (images.iter().map(|b| b.width()).sum::<u32>() + gaps, images.iter().map(|b| b.height()).max().unwrap_or(0))
    };
    let mut out = Bitmap::filled(w, h, background);
    let mut at = 0i32;
    for b in images {
        if vertical {
            out.blit(b, ((w - b.width()) / 2) as i32, at);
            at += (b.height() + gap) as i32;
        } else {
            out.blit(b, at, ((h - b.height()) / 2) as i32);
            at += (b.width() + gap) as i32;
        }
    }
    out
}

#[cfg(test)]
mod combine_tests {
    use super::*;

    #[test]
    fn images_are_stacked_and_centred_with_gaps() {
        let a = Bitmap::filled(40, 10, [1, 1, 1, 255]);
        let b = Bitmap::filled(20, 30, [2, 2, 2, 255]);
        let bg = [9, 9, 9, 255];
        let v = combine(&[a.clone(), b.clone()], true, 4, bg);
        assert_eq!((v.width(), v.height()), (40, 44));
        assert_eq!(v.pixel(0, 0), [1, 1, 1, 255]);
        assert_eq!(v.pixel(0, 12), bg, "gap");
        assert_eq!(v.pixel(10, 14), [2, 2, 2, 255], "second image, centred (x 10-29)");
        assert_eq!(v.pixel(5, 20), bg, "beside the narrower image");
        let hz = combine(&[a, b], false, 0, bg);
        assert_eq!((hz.width(), hz.height()), (60, 30));
        assert_eq!(hz.pixel(0, 10), [1, 1, 1, 255], "first image centred vertically (y 10-19)");
        assert_eq!(hz.pixel(45, 0), [2, 2, 2, 255]);
        assert_eq!(combine(&[], true, 4, bg).width(), 0);
    }
}
