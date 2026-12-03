//! The image beautifier: the capture on a background, with padding, rounded corners and a
//! soft shadow, ready to post (as ShareX's Image beautifier and CleanShot-style tools do).
//!
//! The shadow is the rounded shape blurred with three box-blur passes each way (close to a
//! Gaussian), in linear time whatever the radius. Corners are anti-aliased by coverage.

use crate::bitmap::Bitmap;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Beautify {
    /// Space around the image, in pixels.
    pub padding: u32,
    /// Corner radius, in pixels (0: square).
    pub radius: u32,
    /// Shadow blur radius, in pixels (0: no shadow).
    pub shadow: u32,
    /// Background: from the top-left colour to the bottom-right one (equal for solid).
    pub from: [u8; 3],
    pub to: [u8; 3],
}

impl Default for Beautify {
    fn default() -> Self {
        Self { padding: 64, radius: 12, shadow: 24, from: [0x4F, 0x46, 0xE5], to: [0x06, 0xB6, 0xD4] }
    }
}

/// Named backgrounds offered in settings.
pub const BACKGROUNDS: [(&str, [u8; 3], [u8; 3]); 5] = [
    ("Indigo to cyan", [0x4F, 0x46, 0xE5], [0x06, 0xB6, 0xD4]),
    ("Sunset", [0xF9, 0x73, 0x16], [0xDB, 0x27, 0x77]),
    ("Forest", [0x16, 0xA3, 0x4A], [0x0E, 0x74, 0x90]),
    ("Graphite", [0x37, 0x41, 0x51], [0x11, 0x18, 0x27]),
    ("White", [0xF8, 0xF8, 0xF8], [0xF8, 0xF8, 0xF8]),
];

/// `o` with the padding reduced so a `w` x `h` image stays within `max` pixels a side, or
/// `None` if even no padding would not fit (the image itself is already that large).
pub fn fitted(o: &Beautify, w: u32, h: u32, max: u32) -> Option<Beautify> {
    let room = max.checked_sub(w.max(h))?;
    Some(Beautify { padding: o.padding.min(room / 2), ..*o })
}

/// How much of the pixel at (x, y) lies inside a w x h rectangle with corner radius r.
fn coverage(x: u32, y: u32, w: u32, h: u32, r: u32) -> f32 {
    if r == 0 {
        return 1.0;
    }
    let r = r.min(w / 2).min(h / 2) as f32;
    let (fx, fy) = (x as f32 + 0.5, y as f32 + 0.5);
    let cx = if fx < r { r } else if fx > w as f32 - r { w as f32 - r } else { return 1.0 };
    let cy = if fy < r { r } else if fy > h as f32 - r { h as f32 - r } else { return 1.0 };
    let d = ((fx - cx).powi(2) + (fy - cy).powi(2)).sqrt();
    (r - d + 0.5).clamp(0.0, 1.0)
}

/// One box-blur pass along rows of `buf` (width `w`), radius `r`, into `out`.
fn box_rows(buf: &[f32], out: &mut [f32], w: usize, h: usize, r: usize) {
    let norm = 1.0 / (2 * r + 1) as f32;
    for y in 0..h {
        let row = &buf[y * w..(y + 1) * w];
        let dst = &mut out[y * w..(y + 1) * w];
        let at = |i: isize| -> f32 { if i < 0 || i >= w as isize { 0.0 } else { row[i as usize] } };
        let mut sum: f32 = (-(r as isize)..=r as isize).map(at).sum();
        for (x, d) in dst.iter_mut().enumerate() {
            *d = sum * norm;
            sum += at(x as isize + r as isize + 1) - at(x as isize - r as isize);
        }
    }
}

fn transpose(buf: &[f32], w: usize, h: usize) -> Vec<f32> {
    let mut out = vec![0.0; w * h];
    for y in 0..h {
        for x in 0..w {
            out[x * h + y] = buf[y * w + x];
        }
    }
    out
}

/// Three box blurs each way: close to a Gaussian of about `radius`.
fn blur(mask: Vec<f32>, w: usize, h: usize, radius: u32) -> Vec<f32> {
    let r = (radius as usize / 2).max(1);
    let mut a = mask;
    let mut b = vec![0.0; w * h];
    for _ in 0..3 {
        box_rows(&a, &mut b, w, h, r);
        std::mem::swap(&mut a, &mut b);
    }
    let mut t = transpose(&a, w, h);
    let mut u = vec![0.0; w * h];
    for _ in 0..3 {
        box_rows(&t, &mut u, h, w, r);
        std::mem::swap(&mut t, &mut u);
    }
    transpose(&t, h, w)
}

/// The shadow, computed at reduced resolution (it is smooth, so a quarter of the size in
/// each direction loses nothing visible) and sampled back with bilinear filtering.
struct Shadow {
    data: Vec<f32>,
    w: usize,
    h: usize,
    scale: f32,
}

impl Shadow {
    fn new(o: &Beautify, w: u32, h: u32, ow: u32, oh: u32) -> Option<Self> {
        if o.shadow == 0 || o.padding == 0 {
            return None;
        }
        let s = if o.shadow >= 8 { 4 } else { 1 };
        let (sw, sh) = ((ow as usize).div_ceil(s), (oh as usize).div_ceil(s));
        let mut mask = vec![0f32; sw * sh];
        let drop = (o.shadow / 3) as usize;
        let (x0, y0) = (o.padding as usize, o.padding as usize + drop);
        // The shape at reduced size: each small cell takes the coverage at its centre.
        for sy in 0..sh {
            for sx in 0..sw {
                let (fx, fy) = (sx * s + s / 2, sy * s + s / 2);
                if fx >= x0 && fy >= y0 && fx < x0 + w as usize && fy < y0 + h as usize {
                    mask[sy * sw + sx] = coverage((fx - x0) as u32, (fy - y0) as u32, w, h, o.radius);
                }
            }
        }
        let data = blur(mask, sw, sh, (o.shadow / s as u32).max(1));
        Some(Self { data, w: sw, h: sh, scale: 1.0 / s as f32 })
    }

    #[inline]
    fn at(&self, x: usize, y: usize) -> f32 {
        let fx = ((x as f32 + 0.5) * self.scale - 0.5).max(0.0);
        let fy = ((y as f32 + 0.5) * self.scale - 0.5).max(0.0);
        let (x0, y0) = ((fx as usize).min(self.w - 1), (fy as usize).min(self.h - 1));
        let (x1, y1) = ((x0 + 1).min(self.w - 1), (y0 + 1).min(self.h - 1));
        let (tx, ty) = (fx - x0 as f32, fy - y0 as f32);
        let a = self.data[y0 * self.w + x0] * (1.0 - tx) + self.data[y0 * self.w + x1] * tx;
        let b = self.data[y1 * self.w + x0] * (1.0 - tx) + self.data[y1 * self.w + x1] * tx;
        a * (1.0 - ty) + b * ty
    }
}

/// Draws output rows `rows` into `dst` (BGRA, starting at the first of those rows).
fn draw_rows(src: &Bitmap, o: &Beautify, shadow: Option<&Shadow>, ow: u32, oh: u32, rows: std::ops::Range<u32>, dst: &mut [u8]) {
    let (w, h, p) = (src.width(), src.height(), o.padding);
    let span = (ow + oh).max(1) as f32;
    let r = o.radius.min(w / 2).min(h / 2);
    for y in rows.clone() {
        let out = &mut dst[(y - rows.start) as usize * ow as usize * 4..(y - rows.start + 1) as usize * ow as usize * 4];
        // Where the image covers the row completely (not a rounded-corner row), the
        // background under it never shows: draw it only in the margins. That was most of
        // the work (the image is most of the output).
        let covered = y >= p + r && y < p + h - r && w > 0;
        let background = |out: &mut [u8], xs: std::ops::Range<u32>| {
            for x in xs {
                let t = (x + y) as f32 / span;
                let k = shadow.map(|s| 1.0 - s.at(x as usize, y as usize) * 0.45).unwrap_or(1.0);
                let px = &mut out[x as usize * 4..x as usize * 4 + 4];
                for c in 0..3 {
                    let v = (o.from[c] as f32 * (1.0 - t) + o.to[c] as f32 * t) * k;
                    px[2 - c] = v.round().clamp(0.0, 255.0) as u8;
                }
                px[3] = 255;
            }
        };
        if covered {
            background(out, 0..p);
            background(out, p + w..ow);
        } else {
            background(out, 0..ow);
        }
        // The image row, if this row crosses it.
        if y < p || y >= p + h {
            continue;
        }
        let iy = y - p;
        let row = src.row(iy);
        let in_corner_rows = iy < r || iy >= h - r;
        let dst_img = &mut out[p as usize * 4..(p + w) as usize * 4];
        if !in_corner_rows {
            // Interior rows: straight copy, made opaque.
            crate::bitmap::copy_opaque(dst_img, row);
            continue;
        }
        for x in 0..w {
            let a = coverage(x, iy, w, h, o.radius);
            let d = &mut dst_img[x as usize * 4..x as usize * 4 + 4];
            let s = &row[x as usize * 4..x as usize * 4 + 4];
            for c in 0..3 {
                d[c] = (d[c] as f32 * (1.0 - a) + s[c] as f32 * a).round() as u8;
            }
        }
    }
}

pub fn beautify(src: &Bitmap, o: &Beautify) -> Bitmap {
    let (w, h) = (src.width(), src.height());
    let (ow, oh) = (w + 2 * o.padding, h + 2 * o.padding);
    let shadow = Shadow::new(o, w, h, ow, oh);
    let mut out = Bitmap::new(ow, oh);
    let cores = std::thread::available_parallelism().map(|n| n.get()).unwrap_or(4).min(8);
    let per = oh.div_ceil(cores as u32).max(1);
    let stride = ow as usize * 4;
    std::thread::scope(|s| {
        let mut rest = out.bgra_mut();
        let mut start = 0;
        while start < oh {
            let end = (start + per).min(oh);
            let (mine, tail) = rest.split_at_mut((end - start) as usize * stride);
            rest = tail;
            let sh = shadow.as_ref();
            s.spawn(move || draw_rows(src, o, sh, ow, oh, start..end, mine));
            start = end;
        }
    });
    out
}
#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_image_sits_centred_on_the_background_with_rounded_corners() {
        let src = Bitmap::filled(200, 100, [10, 20, 30, 255]);
        let o = Beautify { padding: 40, radius: 16, shadow: 20, from: [200, 100, 50], to: [200, 100, 50] };
        let out = beautify(&src, &o);
        assert_eq!((out.width(), out.height()), (280, 180));
        // The middle of the image is the image.
        assert_eq!(out.pixel(140, 90), [10, 20, 30, 255]);
        // A corner pixel of the image is background (rounded off): blue channel 50.
        assert!(out.pixel(40, 40)[0] > 40, "corner rounded away: {:?}", out.pixel(40, 40));
        // Far from the image: the plain background.
        assert_eq!(out.pixel(2, 2), [50, 100, 200, 255]);
        // Under the image's bottom edge the shadow darkens the background.
        let below = out.pixel(140, 145);
        assert!(below[2] < 190, "shadow below: {below:?}");
        assert!(out.bgra().chunks_exact(4).all(|p| p[3] == 255), "opaque");
    }

    #[test]
    fn no_padding_no_radius_is_the_image() {
        let mut src = Bitmap::new(30, 20);
        src.set_pixel(3, 4, [9, 8, 7, 255]);
        src.make_opaque();
        let o = Beautify { padding: 0, radius: 0, shadow: 0, ..Default::default() };
        assert_eq!(beautify(&src, &o), src);
    }

    /// `cargo test -p lx-core --release beautify_speed -- --ignored --nocapture`
    #[test]
    #[ignore]
    fn beautify_speed() {
        let src = Bitmap::filled(2560, 1440, [200, 200, 200, 255]);
        let mut v: Vec<f64> = (0..15)
            .map(|_| {
                let t = std::time::Instant::now();
                std::hint::black_box(beautify(&src, &Beautify::default()));
                t.elapsed().as_secs_f64() * 1000.0
            })
            .collect();
        v.sort_by(|a, b| a.partial_cmp(b).unwrap());
        let out = beautify(&src, &Beautify::default());
        println!("beautify 2560x1440 -> {}x{}: median {:.1} ms (min {:.1})", out.width(), out.height(), v[7], v[0]);
        let o = Beautify::default();
        let t = std::time::Instant::now();
        for _ in 0..10 {
            std::hint::black_box(Shadow::new(&o, 2560, 1440, out.width(), out.height()));
        }
        println!("of which the shadow (one core, before the rows): {:.2} ms", t.elapsed().as_secs_f64() * 100.0);
    }

    /// FNV-1a of the output for a patterned image under several settings: any change to
    /// what beautify draws changes this.
    #[test]
    fn output_fingerprint() {
        let mut src = Bitmap::new(641, 377);
        for y in 0..377 {
            for x in 0..641 {
                src.set_pixel(x, y, [(x * 3) as u8, (y * 5) as u8, (x ^ y) as u8, 255]);
            }
        }
        let mut hash = 0xcbf2_9ce4_8422_2325u64;
        for o in [Beautify::default(), Beautify { padding: 30, radius: 0, shadow: 0, from: [1, 2, 3], to: [250, 200, 100] }, Beautify { padding: 50, radius: 40, shadow: 6, from: [9, 9, 9], to: [9, 9, 9] }] {
            for b in beautify(&src, &o).bgra() {
                hash = (hash ^ *b as u64).wrapping_mul(0x0100_0000_01b3);
            }
        }
        println!("beautify fingerprint {hash:016x}");
        assert_eq!(hash, EXPECTED_FINGERPRINT);
    }
    const EXPECTED_FINGERPRINT: u64 = 0xbd78_5285_f5b4_5fae;

    #[test]
    fn padding_shrinks_to_stay_within_the_limit() {
        let o = Beautify::default();
        assert_eq!(fitted(&o, 1000, 16_300, 16_384).unwrap().padding, 42);
        assert_eq!(fitted(&o, 800, 600, 16_384).unwrap().padding, o.padding);
        assert_eq!(fitted(&o, 100, 16_384, 16_384).unwrap().padding, 0);
        assert!(fitted(&o, 100, 16_385, 16_384).is_none());
    }
}