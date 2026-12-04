//! Drawing one bitmap into another as Skia's `DrawImage(image, source, destination)` does for
//! ShareX: a source rectangle scaled into a destination rectangle (both may be fractional),
//! sampled with a cubic or linear filter, partly covered edge pixels blended by coverage, and
//! composited source-over with an opacity. Colours are filtered premultiplied, so transparent
//! pixels never bleed their colour into the result.
//!
//! Unlike Skia's plain cubic sampling, the filter widens when shrinking (each output pixel
//! reads every source pixel under it), so large reductions do not alias.

use crate::bitmap::Bitmap;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Sampling {
    /// `SKCubicResampler.Mitchell` (B = C = 1/3): ShareX's HighQualitySampling.
    Mitchell,
    /// `SKCubicResampler.CatmullRom` (B = 0, C = 1/2).
    CatmullRom,
    /// `SKFilterMode.Linear`.
    Linear,
}

impl Sampling {
    fn radius(self) -> f64 {
        match self {
            Sampling::Linear => 1.0,
            _ => 2.0,
        }
    }

    fn weight(self, x: f64) -> f64 {
        let x = x.abs();
        let cubic = |b: f64, c: f64| {
            if x < 1.0 {
                ((12.0 - 9.0 * b - 6.0 * c) * x * x * x + (-18.0 + 12.0 * b + 6.0 * c) * x * x + (6.0 - 2.0 * b)) / 6.0
            } else if x < 2.0 {
                ((-b - 6.0 * c) * x * x * x + (6.0 * b + 30.0 * c) * x * x + (-12.0 * b - 48.0 * c) * x + (8.0 * b + 24.0 * c)) / 6.0
            } else {
                0.0
            }
        };
        match self {
            Sampling::Mitchell => cubic(1.0 / 3.0, 1.0 / 3.0),
            Sampling::CatmullRom => cubic(0.0, 0.5),
            Sampling::Linear => (1.0 - x).max(0.0),
        }
    }
}

/// The taps of every output column (or row): first source index, how many, and their weights.
struct Taps {
    first: Vec<usize>,
    count: Vec<usize>,
    offset: Vec<usize>,
    weights: Vec<f32>,
    /// How much of each output pixel the destination rectangle covers (0..1).
    coverage: Vec<f32>,
}

/// Taps for output pixels `out0..out1` that sample source span `s0..s0+sl` (of a source `n`
/// wide) placed at destination span `d0..d0+dl`.
fn taps(out0: usize, out1: usize, s0: f64, sl: f64, d0: f64, dl: f64, n: usize, sampling: Sampling) -> Taps {
    let scale = sl / dl;
    let stretch = scale.max(1.0);
    let radius = sampling.radius() * stretch;
    let mut t = Taps { first: Vec::new(), count: Vec::new(), offset: Vec::new(), weights: Vec::new(), coverage: Vec::new() };
    for o in out0..out1 {
        // The centre of this output pixel, in source pixel coordinates (pixel centres at +0.5).
        let pos = s0 + (o as f64 + 0.5 - d0) * scale - 0.5;
        let lo = (pos - radius).ceil() as i64;
        let hi = (pos + radius).floor() as i64;
        let mut ws: Vec<(usize, f64)> = Vec::new();
        for i in lo..=hi {
            let w = sampling.weight((i as f64 - pos) / stretch);
            if w != 0.0 {
                ws.push((i.clamp(0, n as i64 - 1) as usize, w));
            }
        }
        if ws.is_empty() {
            ws.push(((pos.round() as i64).clamp(0, n as i64 - 1) as usize, 1.0));
        }
        let sum: f64 = ws.iter().map(|(_, w)| w).sum();
        let first = ws.iter().map(|(i, _)| *i).min().unwrap();
        let last = ws.iter().map(|(i, _)| *i).max().unwrap();
        let mut row = vec![0f32; last - first + 1];
        for (i, w) in ws {
            row[i - first] += (w / sum) as f32;
        }
        t.first.push(first);
        t.count.push(row.len());
        t.offset.push(t.weights.len());
        t.weights.extend_from_slice(&row);
        let cov = ((o as f64 + 1.0).min(d0 + dl) - (o as f64).max(d0)).clamp(0.0, 1.0);
        t.coverage.push(cov as f32);
    }
    t
}

fn threads_for(work: usize) -> usize {
    if work < 200_000 {
        1
    } else {
        std::thread::available_parallelism().map(|n| n.get()).unwrap_or(4).min(8)
    }
}

/// Source-over of a premultiplied colour (0..1 floats, B G R A) onto a straight BGRA pixel.
#[inline]
fn over(d: &mut [u8], s: [f32; 4]) {
    let sa = s[3];
    if sa <= 0.0 {
        return;
    }
    let da = d[3] as f32 / 255.0;
    let keep = da * (1.0 - sa);
    let a = sa + keep;
    for k in 0..3 {
        let c = s[k] + d[k] as f32 / 255.0 * keep;
        d[k] = (c / a * 255.0 + 0.5).clamp(0.0, 255.0) as u8;
    }
    d[3] = (a * 255.0 + 0.5).clamp(0.0, 255.0) as u8;
}

/// Draws `src_rect` (x, y, w, h in source pixels) of `src` into `dst_rect` of `dst`,
/// source-over at `opacity` (0..1). Pixels outside `dst` are skipped.
pub fn draw_image(dst: &mut Bitmap, src: &Bitmap, src_rect: [f64; 4], dst_rect: [f64; 4], sampling: Sampling, opacity: f32) {
    let [sx, sy, sw, sh] = src_rect;
    let [dx, dy, dw, dh] = dst_rect;
    if src.width() == 0 || src.height() == 0 || sw <= 0.0 || sh <= 0.0 || dw <= 0.0 || dh <= 0.0 || opacity <= 0.0 {
        return;
    }
    let (w, h) = (dst.width() as i64, dst.height() as i64);
    let x0 = (dx.floor() as i64).clamp(0, w) as usize;
    let x1 = ((dx + dw).ceil() as i64).clamp(0, w) as usize;
    let y0 = (dy.floor() as i64).clamp(0, h) as usize;
    let y1 = ((dy + dh).ceil() as i64).clamp(0, h) as usize;
    if x0 >= x1 || y0 >= y1 {
        return;
    }
    // Same size at whole pixels: a plain copy, as Skia's DrawBitmap (no filtering).
    let whole = |v: f64| v == v.trunc();
    if sw == dw && sh == dh && whole(sx) && whole(sy) && whole(dx) && whole(dy) {
        blit_over(dst, src, sx as i64, sy as i64, sw as i64, sh as i64, dx as i64, dy as i64, opacity);
        return;
    }
    let tx = taps(x0, x1, sx, sw, dx, dw, src.width() as usize, sampling);
    let ty = taps(y0, y1, sy, sh, dy, dh, src.height() as usize, sampling);
    let ow = x1 - x0;
    // Bands of output rows, so only the source rows one band needs are held filtered at once.
    let band = (BAND_FLOATS / (ow * 4 * (sh / dh).max(1.0).ceil() as usize).max(1)).clamp(16, 256);
    let mut b0 = 0;
    while b0 < y1 - y0 {
        let b1 = (b0 + band).min(y1 - y0);
        draw_band(dst, src, &tx, &ty, (x0, y0), (b0, b1), opacity);
        b0 = b1;
    }
}

/// About 64 MB of filtered rows per band.
const BAND_FLOATS: usize = 16 << 20;

/// Output rows `b0..b1` (counted from `y0`) of a draw: the horizontal pass over the source rows
/// they need, then the vertical pass onto the destination.
fn draw_band(dst: &mut Bitmap, src: &Bitmap, tx: &Taps, ty: &Taps, (x0, y0): (usize, usize), (b0, b1): (usize, usize), opacity: f32) {
    let r0 = ty.first[b0..b1].iter().copied().min().unwrap_or(0);
    let r1 = ty.first[b0..b1].iter().zip(&ty.count[b0..b1]).map(|(f, c)| f + c).max().unwrap_or(r0);
    let ow = tx.first.len();
    let rows = r1 - r0;
    if rows == 0 || ow == 0 {
        return;
    }
    // Only the source columns the taps reach are converted.
    let c0 = tx.first.iter().copied().min().unwrap_or(0);
    let c1 = tx.first.iter().zip(&tx.count).map(|(f, c)| f + c).max().unwrap_or(c0);
    let mut tmp = vec![0f32; rows * ow * 4];
    let n = threads_for(rows * ow * 6);
    let chunk = rows.div_ceil(n).max(1);
    let stride = src.stride();
    let data = src.bgra();
    std::thread::scope(|s| {
        for (ci, part) in tmp.chunks_mut(chunk * ow * 4).enumerate() {
            s.spawn(move || {
                let mut pre = vec![0f32; (c1 - c0) * 4];
                const K: f32 = 1.0 / 255.0;
                for (k, line) in part.chunks_exact_mut(ow * 4).enumerate() {
                    let y = r0 + ci * chunk + k;
                    let row = &data[y * stride + c0 * 4..y * stride + c1 * 4];
                    for (p, q) in row.chunks_exact(4).zip(pre.chunks_exact_mut(4)) {
                        let a = p[3] as f32 * K;
                        let m = a * K;
                        q[0] = p[0] as f32 * m;
                        q[1] = p[1] as f32 * m;
                        q[2] = p[2] as f32 * m;
                        q[3] = a;
                    }
                    for (o, px) in line.chunks_exact_mut(4).enumerate() {
                        let (f, c, off) = (tx.first[o] - c0, tx.count[o], tx.offset[o]);
                        let mut acc = [0f32; 4];
                        for (q, &wt) in pre[f * 4..(f + c) * 4].chunks_exact(4).zip(&tx.weights[off..off + c]) {
                            acc[0] += q[0] * wt;
                            acc[1] += q[1] * wt;
                            acc[2] += q[2] * wt;
                            acc[3] += q[3] * wt;
                        }
                        px.copy_from_slice(&acc);
                    }
                }
            });
        }
    });
    let dstride = dst.stride();
    let out_rows = b1 - b0;
    let n = threads_for(out_rows * ow * 6);
    let chunk = out_rows.div_ceil(n).max(1);
    let dst_data = &mut dst.bgra_mut()[(y0 + b0) * dstride..(y0 + b1) * dstride];
    let tmp = &tmp;
    std::thread::scope(|s| {
        for (ci, part) in dst_data.chunks_mut(chunk * dstride).enumerate() {
            s.spawn(move || {
                // Row by row: each tap adds a whole filtered row, in order in memory.
                let mut acc = vec![0f32; ow * 4];
                for (k, line) in part.chunks_exact_mut(dstride).enumerate() {
                    let oy = b0 + ci * chunk + k;
                    let (f, c, off) = (ty.first[oy] - r0, ty.count[oy], ty.offset[oy]);
                    acc.fill(0.0);
                    for (j, &wt) in ty.weights[off..off + c].iter().enumerate() {
                        let src = &tmp[(f + j) * ow * 4..(f + j + 1) * ow * 4];
                        for (a, s) in acc.iter_mut().zip(src) {
                            *a += s * wt;
                        }
                    }
                    let cov_y = ty.coverage[oy] * opacity;
                    for (o, q) in acc.chunks_exact(4).enumerate() {
                        // Cubic lobes can overshoot: keep a valid premultiplied colour.
                        let a = q[3].clamp(0.0, 1.0);
                        let m = cov_y * tx.coverage[o];
                        let s = [q[0].clamp(0.0, a) * m, q[1].clamp(0.0, a) * m, q[2].clamp(0.0, a) * m, a * m];
                        let x = x0 + o;
                        over(&mut line[x * 4..x * 4 + 4], s);
                    }
                }
            });
        }
    });
}

/// Source-over of whole pixels: `src`'s (sx, sy, w, h) at (dx, dy) of `dst`.
#[allow(clippy::too_many_arguments)]
fn blit_over(dst: &mut Bitmap, src: &Bitmap, sx: i64, sy: i64, w: i64, h: i64, dx: i64, dy: i64, opacity: f32) {
    let (dw, dh) = (dst.width() as i64, dst.height() as i64);
    let (sw, sh) = (src.width() as i64, src.height() as i64);
    for y in 0..h {
        let (ty, fy) = (dy + y, sy + y);
        if ty < 0 || ty >= dh || fy < 0 || fy >= sh {
            continue;
        }
        let srow = src.row(fy as u32);
        let drow = dst.row_mut(ty as u32);
        for x in 0..w {
            let (tx, fx) = (dx + x, sx + x);
            if tx < 0 || tx >= dw || fx < 0 || fx >= sw {
                continue;
            }
            let p = &srow[fx as usize * 4..fx as usize * 4 + 4];
            let d = &mut drow[tx as usize * 4..tx as usize * 4 + 4];
            if p[3] == 255 && opacity >= 1.0 {
                d.copy_from_slice(p);
                continue;
            }
            let a = p[3] as f32 / 255.0 * opacity;
            over(d, [p[0] as f32 / 255.0 * a, p[1] as f32 / 255.0 * a, p[2] as f32 / 255.0 * a, a]);
        }
    }
}

/// The whole of `src` drawn source-over at whole pixel (`x`, `y`).
pub fn draw_at(dst: &mut Bitmap, src: &Bitmap, x: i64, y: i64) {
    blit_over(dst, src, 0, 0, src.width() as i64, src.height() as i64, x, y, 1.0);
}

/// `src` scaled to exactly `w` x `h` on a transparent bitmap.
pub fn scaled(src: &Bitmap, w: u32, h: u32, sampling: Sampling) -> Bitmap {
    let mut out = Bitmap::new(w, h);
    draw_image(&mut out, src, [0.0, 0.0, src.width() as f64, src.height() as f64], [0.0, 0.0, w as f64, h as f64], sampling, 1.0);
    out
}

/// `src` over an opaque colour (`FillBackground` / JPEG flattening). `rgb` is R, G, B.
pub fn flatten(src: &Bitmap, rgb: [u8; 3]) -> Bitmap {
    let mut out = Bitmap::filled(src.width(), src.height(), [rgb[2], rgb[1], rgb[0], 255]);
    for (d, s) in out.bgra_mut().chunks_exact_mut(4).zip(src.bgra().chunks_exact(4)) {
        let a = s[3] as u32;
        for k in 0..3 {
            d[k] = ((s[k] as u32 * a + d[k] as u32 * (255 - a) + 127) / 255) as u8;
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn same_size_draws_copy_and_composite() {
        let mut dst = Bitmap::filled(4, 4, [0, 0, 255, 255]);
        let src = Bitmap::filled(2, 2, [255, 0, 0, 128]);
        draw_image(&mut dst, &src, [0.0, 0.0, 2.0, 2.0], [1.0, 1.0, 2.0, 2.0], Sampling::Mitchell, 1.0);
        assert_eq!(dst.pixel(0, 0), [0, 0, 255, 255]);
        let p = dst.pixel(1, 1);
        assert!((p[0] as i32 - 128).abs() <= 1 && (p[2] as i32 - 127).abs() <= 1 && p[3] == 255, "{p:?}");
    }

    #[test]
    fn flat_colours_stay_flat_when_scaled_either_way() {
        let src = Bitmap::filled(37, 21, [10, 200, 30, 255]);
        for (w, h) in [(5, 3), (100, 80), (37, 7)] {
            for s in [Sampling::Mitchell, Sampling::CatmullRom, Sampling::Linear] {
                let out = scaled(&src, w, h, s);
                assert!(out.bgra().chunks_exact(4).all(|p| p == [10, 200, 30, 255]), "{s:?} {w}x{h}");
            }
        }
    }

    #[test]
    fn transparent_pixels_do_not_bleed_colour() {
        // Half opaque red, half fully transparent green: scaled down, no green may appear.
        let mut src = Bitmap::new(8, 2);
        for y in 0..2 {
            for x in 0..8 {
                src.set_pixel(x, y, if x < 4 { [0, 0, 255, 255] } else { [0, 255, 0, 0] });
            }
        }
        let out = scaled(&src, 2, 1, Sampling::Mitchell);
        let p = out.pixel(1, 0);
        assert!(p[1] < 3, "green leaked: {p:?}");
    }

    #[test]
    fn fractional_destinations_cover_edge_pixels_partly() {
        let mut dst = Bitmap::new(4, 1);
        let src = Bitmap::filled(1, 1, [0, 0, 0, 255]);
        draw_image(&mut dst, &src, [0.0, 0.0, 1.0, 1.0], [0.5, 0.0, 2.0, 1.0], Sampling::Linear, 1.0);
        assert_eq!(dst.pixel(0, 0)[3], 128);
        assert_eq!(dst.pixel(1, 0)[3], 255);
        assert_eq!(dst.pixel(2, 0)[3], 128);
        assert_eq!(dst.pixel(3, 0)[3], 0);
    }

    #[test]
    fn a_large_reduction_averages_like_a_box() {
        // A fine checkerboard of black and white shrinks to mid grey, not to a pattern.
        let mut src = Bitmap::new(400, 400);
        for y in 0..400 {
            for x in 0..400 {
                let v = if (x + y) % 2 == 0 { 255 } else { 0 };
                src.set_pixel(x, y, [v, v, v, 255]);
            }
        }
        let out = scaled(&src, 7, 7, Sampling::Mitchell);
        for p in out.bgra().chunks_exact(4) {
            assert!((p[0] as i32 - 128).abs() < 12, "{p:?}");
        }
    }

    #[test]
    fn tall_draws_work_band_by_band() {
        // Taller than one band, with a row pattern that would show seams.
        let mut src = Bitmap::new(3, 700);
        for y in 0..700 {
            for x in 0..3 {
                src.set_pixel(x, y, [(y % 256) as u8, 0, 0, 255]);
            }
        }
        let out = scaled(&src, 3, 700, Sampling::Mitchell);
        assert_eq!(out, src, "same size is a copy");
        // Twice as tall with linear sampling: every row (across band edges too) is the mix of
        // the two source rows around it.
        let up = scaled(&src, 5, 1400, Sampling::Linear);
        for y in 0..1400u32 {
            let pos = ((y as f64 + 0.5) / 2.0 - 0.5).clamp(0.0, 699.0);
            let (lo, hi) = (pos.floor() as u32, pos.ceil() as u32);
            if lo / 256 != hi / 256 {
                continue;
            }
            let want = (lo % 256) as f64 + (pos - lo as f64);
            let got = up.pixel(2, y)[0] as f64;
            assert!((got - want).abs() <= 1.0, "row {y}: {got} vs {want}");
        }
        assert_eq!(scaled(&Bitmap::filled(1, 1, [1, 2, 3, 255]), 1, 1, Sampling::Mitchell).pixel(0, 0), [1, 2, 3, 255]);
        assert_eq!(scaled(&Bitmap::filled(1, 1, [1, 2, 3, 255]), 300, 2, Sampling::CatmullRom).pixel(299, 1), [1, 2, 3, 255]);
    }

    #[test]
    fn flatten_blends_on_the_colour() {
        let src = Bitmap::from_bgra(2, 1, vec![0, 0, 0, 0, 255, 255, 255, 255]).unwrap();
        let out = flatten(&src, [255, 0, 0]);
        assert_eq!(out.pixel(0, 0), [0, 0, 255, 255]);
        assert_eq!(out.pixel(1, 0), [255, 255, 255, 255]);
    }
}

#[cfg(test)]
mod bench {
    use super::*;

    /// `cargo test -p lx-core --release draw_speed -- --ignored --nocapture`
    #[test]
    #[ignore]
    fn draw_speed() {
        let mut src = Bitmap::new(4000, 3000);
        for (i, p) in src.bgra_mut().chunks_exact_mut(4).enumerate() {
            p.copy_from_slice(&[(i % 251) as u8, (i % 241) as u8, (i % 239) as u8, 255]);
        }
        for (w, h) in [(1920u32, 1080u32), (1600, 1200), (150, 150), (8000, 6000)] {
            let t = std::time::Instant::now();
            let out = scaled(&src, w, h, Sampling::Mitchell);
            std::hint::black_box(&out);
            println!("4000x3000 -> {w}x{h}: {:.1} ms", t.elapsed().as_secs_f64() * 1000.0);
        }
    }
}
