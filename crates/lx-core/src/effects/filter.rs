//! The filters (spec §4.2), with ShareX's exact arithmetic: convolution sums in doubles and
//! truncates to bytes, the box blur is the integer sliding window run H, V, H, V, the Gaussian
//! blur is two separable passes with byte results in between.

use super::color::{self, mask};
use super::model::{Color, Effect, Gradient};
use super::raster::{self, draw_over, par_rows, threads};
use super::Rng;
use crate::bitmap::Bitmap;
use tiny_skia as ts;

/// ConvolutionMatrix: `h` rows of `w` weights.
#[derive(Clone, Debug)]
pub struct Kernel {
    pub w: usize,
    pub h: usize,
    pub k: Vec<f64>,
    pub offset: u8,
    pub consider_alpha: bool,
}

impl Kernel {
    fn new3(k: [f64; 9], offset: u8) -> Self {
        Kernel { w: 3, h: 3, k: k.to_vec(), offset, consider_alpha: false }
    }

    /// Smooth(weight 1): all 1/9.
    pub fn smooth() -> Self {
        let f = 1.0 + 8.0;
        let mut k = [1.0 / f; 9];
        k[4] = 1.0 / f;
        Kernel::new3(k, 0)
    }

    /// MeanRemoval(weight 9): all −1/1, centre 9/1.
    pub fn mean_removal() -> Self {
        let f = 9.0 - 8.0;
        let mut k = [-1.0 / f; 9];
        k[4] = 9.0 / f;
        Kernel::new3(k, 0)
    }

    /// Sharpen(weight 11): centre 11/3, edge neighbours −2/3.
    pub fn sharpen() -> Self {
        let f = 11.0 - 8.0;
        let mut k = [0.0; 9];
        k[4] = 11.0 / f;
        for i in [1, 3, 5, 7] {
            k[i] = -2.0 / f;
        }
        Kernel::new3(k, 0)
    }

    pub fn emboss() -> Self {
        let mut k = [-1.0; 9];
        k[4] = 4.0;
        for i in [1, 3, 5, 7] {
            k[i] = 0.0;
        }
        Kernel::new3(k, 127)
    }

    pub fn edge_detect() -> Self {
        Kernel::new3([-1.0, -1.0, -1.0, 0.0, 0.0, 0.0, 1.0, 1.0, 1.0], 127)
    }

    /// MatrixConvolution: cm[row, col] = X{col}Y{row} / Factor.
    pub fn matrix_convolution(e: &Effect) -> Self {
        let f = e.num("Factor");
        let mut k = [0.0; 9];
        for y in 0..3 {
            for x in 0..3 {
                k[y * 3 + x] = e.num(&format!("X{x}Y{y}")) / f;
            }
        }
        Kernel::new3(k, e.num("Offset").clamp(0.0, 255.0) as u8)
    }

    /// SkiaConvolutionMatrixManager.GaussianBlur(1, size, sigma): one row.
    pub fn gaussian_row(size: usize, sigma: f64) -> Self {
        let g = |x: f64| {
            let left = 1.0 / ((2.0 * std::f64::consts::PI).sqrt() * sigma);
            let right = (-x * x / (2.0 * sigma.powi(2))).exp();
            left * right
        };
        let mid_x = (size as f64 - 1.0) / 2.0;
        let mid_y = 0.0;
        let mut k = vec![0.0; size];
        let mut sum = 0.0;
        for (x, v) in k.iter_mut().enumerate() {
            *v = g(x as f64 - mid_x) * g(0.0 - mid_y);
            sum += *v;
        }
        for v in &mut k {
            *v /= sum;
        }
        Kernel { w: size, h: 1, k, offset: 0, consider_alpha: true }
    }

    fn transposed(&self) -> Self {
        let mut k = vec![0.0; self.k.len()];
        for y in 0..self.h {
            for x in 0..self.w {
                k[x * self.h + y] = self.k[y * self.w + x];
            }
        }
        Kernel { w: self.h, h: self.w, k, offset: self.offset, consider_alpha: self.consider_alpha }
    }
}

/// SkiaConvolutionMatrixManager.Apply: edges clamped, sums in doubles in ShareX's order,
/// plus the offset, clamped, truncated; alpha kept unless the kernel considers it.
pub fn convolve(src: &Bitmap, k: &Kernel) -> Bitmap {
    let (w, h) = (src.width() as usize, src.height() as usize);
    let ox = (k.w - 1) / 2;
    let oy = (k.h - 1) / 2;
    let s = src.bgra();
    let stride = w * 4;
    let off = k.offset as f64;
    let mut out = vec![0u8; s.len()];
    par_rows(&mut out, stride, |first, band| {
        let mut rows = vec![0usize; k.h];
        for (dy, line) in band.chunks_exact_mut(stride).enumerate() {
            let y = first + dy;
            for (fy, r) in rows.iter_mut().enumerate() {
                *r = (y as isize + fy as isize - oy as isize).clamp(0, h as isize - 1) as usize * stride;
            }
            for (x, o) in line.chunks_exact_mut(4).enumerate() {
                let (mut r, mut g, mut b, mut a) = (0.0f64, 0.0f64, 0.0f64, 0.0f64);
                for (fy, &row) in rows.iter().enumerate() {
                    let kr = &k.k[fy * k.w..fy * k.w + k.w];
                    for (fx, &kv) in kr.iter().enumerate() {
                        let cx = (x as isize + fx as isize - ox as isize).clamp(0, w as isize - 1) as usize;
                        let p = row + cx * 4;
                        r += kv * s[p + 2] as f64;
                        g += kv * s[p + 1] as f64;
                        b += kv * s[p] as f64;
                        if k.consider_alpha {
                            a += kv * s[p + 3] as f64;
                        }
                    }
                }
                let q = |v: f64| (v + off).clamp(0.0, 255.0) as u8;
                o[0] = q(b);
                o[1] = q(g);
                o[2] = q(r);
                o[3] = if k.consider_alpha { q(a) } else { s[y * stride + x * 4 + 3] };
            }
        }
    });
    Bitmap::from_bgra(w as u32, h as u32, out).unwrap()
}

/// SkiaImageHelpers.GaussianBlur: size 2r+1, σ = r/3, horizontal then vertical.
pub fn gaussian_blur(src: &Bitmap, radius: i32) -> Bitmap {
    let r = radius.max(1) as usize;
    let kh = Kernel::gaussian_row(r * 2 + 1, r as f64 / 3.0);
    let kv = kh.transposed();
    // The horizontal pass is stored (premultiplied) before the vertical one reads it.
    let mut first = convolve(src, &kh);
    raster::premul_round_trip(&mut first);
    convolve(&first, &kv)
}

/// One horizontal box pass from `src` into `dst` (BoxBlurHorizontal): the window sums skip
/// fully transparent black pixels but count them.
fn box_h(src: &[u8], dst: &mut [u8], w: usize, range: usize) {
    let stride = w * 4;
    let half = (range / 2) as isize;
    par_rows(dst, stride, |first, band| {
        for (dy, out) in band.chunks_exact_mut(stride).enumerate() {
            let row = &src[(first + dy) * stride..(first + dy + 1) * stride];
            let (mut hits, mut s) = (0i32, [0i32; 4]);
            for x in -half..w as isize {
                let old = x - half - 1;
                if old >= 0 {
                    let p = &row[old as usize * 4..old as usize * 4 + 4];
                    if p != [0, 0, 0, 0] {
                        for c in 0..4 {
                            s[c] -= p[c] as i32;
                        }
                    }
                    hits -= 1;
                }
                let new = x + half;
                if new < w as isize {
                    let p = &row[new as usize * 4..new as usize * 4 + 4];
                    if p != [0, 0, 0, 0] {
                        for c in 0..4 {
                            s[c] += p[c] as i32;
                        }
                    }
                    hits += 1;
                }
                if x >= 0 {
                    let o = &mut out[x as usize * 4..x as usize * 4 + 4];
                    for c in 0..4 {
                        o[c] = (s[c] / hits) as u8;
                    }
                }
            }
        }
    });
}

struct SendPtr(*mut u8);
unsafe impl Send for SendPtr {}
unsafe impl Sync for SendPtr {}

/// One vertical box pass (BoxBlurVertical), columns in blocks so rows are read in order.
fn box_v(src: &[u8], dst: &mut [u8], w: usize, h: usize, range: usize) {
    const B: usize = 16;
    let stride = w * 4;
    let half = (range / 2) as isize;
    let blocks = w.div_ceil(B);
    let n = if src.len() < 1 << 18 { 1 } else { threads().min(blocks) };
    let per = blocks.div_ceil(n);
    let ptr = SendPtr(dst.as_mut_ptr());
    let len = dst.len();
    std::thread::scope(|sc| {
        for t in 0..n {
            let ptr = &ptr;
            let job = move || {
                for blk in t * per..((t + 1) * per).min(blocks) {
                    let c0 = blk * B;
                    let c1 = (c0 + B).min(w);
                    let mut s = [[0i32; 4]; B];
                    let mut hits = 0i32;
                    for y in -half..h as isize {
                        let old = y - half - 1;
                        if old >= 0 {
                            let row = &src[old as usize * stride..];
                            for (i, x) in (c0..c1).enumerate() {
                                let p = &row[x * 4..x * 4 + 4];
                                if p != [0, 0, 0, 0] {
                                    for c in 0..4 {
                                        s[i][c] -= p[c] as i32;
                                    }
                                }
                            }
                            hits -= 1;
                        }
                        let new = y + half;
                        if new < h as isize {
                            let row = &src[new as usize * stride..];
                            for (i, x) in (c0..c1).enumerate() {
                                let p = &row[x * 4..x * 4 + 4];
                                if p != [0, 0, 0, 0] {
                                    for c in 0..4 {
                                        s[i][c] += p[c] as i32;
                                    }
                                }
                            }
                            hits += 1;
                        }
                        if y >= 0 {
                            for (i, x) in (c0..c1).enumerate() {
                                let at = y as usize * stride + x * 4;
                                debug_assert!(at + 4 <= len);
                                // SAFETY: each thread writes only its own columns; `at` is in bounds.
                                unsafe {
                                    for (c, v) in s[i].iter().enumerate() {
                                        *ptr.0.add(at + c) = (v / hits) as u8;
                                    }
                                }
                            }
                        }
                    }
                }
            };
            if t + 1 == n {
                job();
            } else {
                sc.spawn(job);
            }
        }
    });
}

/// SkiaImageHelpers.BoxBlur: in place, passes H, V, H, V; an even range goes up by one; a
/// range of 1 or less does nothing.
pub fn box_blur(b: &mut Bitmap, range: i32) {
    if range <= 1 {
        return;
    }
    let range = if range % 2 == 0 { range + 1 } else { range } as usize;
    let (w, h) = (b.width() as usize, b.height() as usize);
    let data = b.bgra_mut();
    let mut tmp = vec![0u8; data.len()];
    box_h(data, &mut tmp, w, range);
    box_v(&tmp, data, w, h, range);
    box_h(data, &mut tmp, w, range);
    box_v(&tmp, data, w, h, range);
}

/// A colour matrix drawn onto a fresh bitmap (`ImageColorMatrix.Apply(bmp)`).
fn matrix_copy(b: &Bitmap, m: &color::Matrix) -> Bitmap {
    let mut out = b.clone();
    color::apply_matrix(&mut out, m);
    out
}

/// SkiaImageHelpers.AddCanvas(img, margin) with transparent margins: the image moved in by
/// `m` on every side.
fn grown(b: &Bitmap, m: i32) -> Bitmap {
    let mut out = Bitmap::new((b.width() as i32 + 2 * m) as u32, (b.height() as i32 + 2 * m) as u32);
    draw_over(&mut out, b, m, m);
    out
}

/// SkiaImageHelpers.CreateGradientMask.
fn gradient_mask(b: &Bitmap, g: &Gradient, opacity: f32) -> Bitmap {
    let (w, h) = (b.width(), b.height());
    if opacity <= 0.0 {
        return Bitmap::new(w, h);
    }
    let mut pm = ts::Pixmap::new(w, h).unwrap();
    if g.is_valid() {
        pm.fill_rect(ts::Rect::from_xywh(0.0, 0.0, w as f32, h as f32).unwrap(), &raster::shader_paint(raster::gradient_shader(g, 0.0, 0.0, w as f32, h as f32)), ts::Transform::identity(), None);
    }
    let mut m = raster::from_pixmap(&pm);
    let src = b.bgra();
    let stride = b.stride();
    par_rows(m.bgra_mut(), stride, |first, band| {
        let s = &src[first * stride..first * stride + band.len()];
        for (p, q) in band.chunks_exact_mut(4).zip(s.chunks_exact(4)) {
            p[3] = (q[3] as f32 * (p[3] as f32 / 255.0) * opacity).min(255.0) as u8;
        }
    });
    m
}

/// SkiaImageHelpers.AddGlow.
pub fn glow(b: &Bitmap, size: i32, strength: f32, c: &Color, offset: (i32, i32), gradient: Option<&Gradient>) -> Bitmap {
    if size < 0 || strength < 0.1 {
        return b.clone();
    }
    let blur = if size > 0 {
        let mut g = grown(b, size);
        box_blur(&mut g, size);
        g
    } else {
        b.clone()
    };
    let m = match gradient.filter(|g| g.is_valid()) {
        Some(g) => gradient_mask(&blur, g, strength),
        None => matrix_copy(&blur, &mask(strength, c)),
    };
    let (ox, oy) = offset;
    let mut out = Bitmap::new(m.width() + ox.unsigned_abs(), m.height() + oy.unsigned_abs());
    draw_over(&mut out, &m, ox.max(0), oy.max(0));
    draw_over(&mut out, b, size.max(-ox + size), size.max(-oy + size));
    out
}

/// SkiaImageHelpers.AddShadow (`darkness` is the effect's Darkness + 1).
pub fn shadow(b: &Bitmap, opacity: f32, size: i32, darkness: f32, c: &Color, offset: (i32, i32), auto_resize: bool) -> Bitmap {
    let size = size.max(0);
    let mut sh = Bitmap::new(b.width() + 2 * size as u32, b.height() + 2 * size as u32);
    draw_over(&mut sh, &matrix_copy(b, &mask(opacity, c)), size, size);
    if size > 0 {
        box_blur(&mut sh, size);
    }
    if darkness > 1.0 {
        color::apply_matrix(&mut sh, &color::alpha(darkness, 0.0));
    }
    let (ox, oy) = offset;
    if auto_resize {
        let mut out = Bitmap::new(sh.width() + ox.unsigned_abs(), sh.height() + oy.unsigned_abs());
        draw_over(&mut out, &sh, ox.max(0), oy.max(0));
        draw_over(&mut out, b, size.max(-ox + size), size.max(-oy + size));
        out
    } else {
        let mut out = Bitmap::new(b.width(), b.height());
        draw_over(&mut out, &sh, -size + ox, -size + oy);
        draw_over(&mut out, b, 0, 0);
        out
    }
}

/// Squared distance from every pixel to the nearest fully opaque pixel (exact Euclidean
/// distance transform, Felzenszwalb and Huttenlocher); `INF` when there is none.
fn distance2(b: &Bitmap) -> Vec<f64> {
    const INF: f64 = 1e20;
    let (w, h) = (b.width() as usize, b.height() as usize);
    if w == 0 || h == 0 {
        return Vec::new();
    }
    let src = b.bgra();
    // Columns: distance to the nearest opaque pixel above or below, by sweeps over rows.
    let mut g = vec![INF; w * h];
    for y in 0..h {
        for x in 0..w {
            if src[(y * w + x) * 4 + 3] == 255 {
                g[y * w + x] = 0.0;
            } else if y > 0 && g[(y - 1) * w + x] < INF {
                g[y * w + x] = g[(y - 1) * w + x] + 1.0;
            }
        }
    }
    for y in (0..h.saturating_sub(1)).rev() {
        for x in 0..w {
            let below = g[(y + 1) * w + x];
            if below + 1.0 < g[y * w + x] {
                g[y * w + x] = below + 1.0;
            }
        }
    }
    for v in &mut g {
        if *v < INF {
            *v *= *v;
        }
    }
    // Rows: the lower envelope of parabolas.
    let mut out = vec![INF; w * h];
    let gr = &g;
    let rows: Vec<&mut [f64]> = out.chunks_mut(w).collect();
    let n = threads();
    let per = h.div_ceil(n).max(1);
    let mut rows = rows;
    std::thread::scope(|s| {
        let mut chunks: Vec<Vec<&mut [f64]>> = Vec::new();
        while !rows.is_empty() {
            let take = per.min(rows.len());
            chunks.push(rows.drain(..take).collect());
        }
        let mut first = 0;
        for chunk in chunks {
            let start = first;
            first += chunk.len();
            s.spawn(move || {
                let mut v = vec![0usize; w];
                let mut z = vec![0f64; w + 1];
                for (k, row) in chunk.into_iter().enumerate() {
                    let f = &gr[(start + k) * w..(start + k + 1) * w];
                    let mut j = 0usize;
                    let mut any = false;
                    for q in 0..w {
                        if f[q] >= INF {
                            continue;
                        }
                        if !any {
                            any = true;
                            v[0] = q;
                            z[0] = f64::NEG_INFINITY;
                            z[1] = f64::INFINITY;
                            j = 0;
                            continue;
                        }
                        loop {
                            let p = v[j];
                            let s = ((f[q] + (q * q) as f64) - (f[p] + (p * p) as f64)) / (2.0 * q as f64 - 2.0 * p as f64);
                            if s <= z[j] && j > 0 {
                                j -= 1;
                                continue;
                            }
                            if s <= z[j] {
                                // j == 0: replace the first parabola.
                                v[0] = q;
                                z[0] = f64::NEG_INFINITY;
                                z[1] = f64::INFINITY;
                                break;
                            }
                            j += 1;
                            v[j] = q;
                            z[j] = s;
                            z[j + 1] = f64::INFINITY;
                            break;
                        }
                    }
                    if !any {
                        continue;
                    }
                    let mut j = 0;
                    for (q, o) in row.iter_mut().enumerate() {
                        while z[j + 1] < q as f64 {
                            j += 1;
                        }
                        let p = v[j];
                        let d = q as f64 - p as f64;
                        *o = d * d + f[p];
                    }
                }
            });
        }
    });
    out
}

/// SkiaImageHelpers.MakeOutline: the ring `min < d < max` around opaque pixels, edges
/// antialiased by the fractional distance.
pub fn make_outline(b: &Bitmap, min_r: i32, max_r: i32, c: &Color) -> Bitmap {
    let d2 = distance2(b);
    let (w, h) = (b.width(), b.height());
    let mut out = Bitmap::new(w, h);
    let cap = (max_r as f64) * (max_r as f64) + 1.0;
    let (minf, maxf) = (min_r as f32, max_r as f32);
    let stride = out.stride();
    par_rows(out.bgra_mut(), stride, |first, band| {
        for (i, p) in band.chunks_exact_mut(4).enumerate() {
            let idx = first * w as usize + i;
            let dist = d2[idx].min(cap).sqrt() as f32;
            if dist > minf && dist < maxf {
                let mut a = 255u8;
                if dist - minf < 1.0 {
                    a = (255.0 * (dist - minf)) as u8;
                } else if maxf - dist < 1.0 {
                    a = (255.0 * (maxf - dist)) as u8;
                }
                p.copy_from_slice(&[c.b, c.g, c.r, a]);
            }
        }
    });
    out
}

/// SkiaImageHelpers.Outline.
pub fn outline(b: Bitmap, size: i32, c: &Color, padding: i32, only: bool) -> Bitmap {
    let o = make_outline(&b, padding, padding + size + 1, c);
    if only {
        o
    } else {
        let mut b = b;
        draw_over(&mut b, &o, 0, 0);
        b
    }
}

/// SkiaImageHelpers.Pixelate: alpha-weighted block averages, then the optional grid.
pub fn pixelate(mut b: Bitmap, size: i32, border: i32, bc: &Color) -> Bitmap {
    if size <= 1 {
        return b;
    }
    let size = size as usize;
    let w = b.width() as usize;
    let stride = w * 4;
    par_rows(b.bgra_mut(), stride * size, |first_block, band| {
        let rows = band.len() / stride;
        let _ = first_block; // bands start on whole blocks
        for by in (0..rows).step_by(size) {
            let y_limit = (by + size).min(rows);
            for bx in (0..w).step_by(size) {
                let x_limit = (bx + size).min(w);
                let count = ((x_limit - bx) * (y_limit - by)) as f32;
                let (mut r, mut g, mut bl, mut a, mut wsum) = (0f32, 0f32, 0f32, 0f32, 0f32);
                for y in by..y_limit {
                    for x in bx..x_limit {
                        let p = &band[y * stride + x * 4..y * stride + x * 4 + 4];
                        let pw = p[3] as f32 / 255.0;
                        r += p[2] as f32 * pw;
                        g += p[1] as f32 * pw;
                        bl += p[0] as f32 * pw;
                        a += p[3] as f32 * pw;
                        wsum += pw;
                    }
                }
                // (byte)(x / 0f) is (byte)NaN = 0 in .NET.
                let q = |v: f32| if wsum > 0.0 { (v / wsum) as u8 } else { 0 };
                let avg = [q(bl), q(g), q(r), (a / count) as u8];
                for y in by..y_limit {
                    for x in bx..x_limit {
                        band[y * stride + x * 4..y * stride + x * 4 + 4].copy_from_slice(&avg);
                    }
                }
            }
        }
    });
    if border > 0 && bc.a > 0 {
        // A size x size tile with a stroked square (DrawRectangleProper), repeated from (0, 0).
        // Only the part that can show is made (a tile larger than the image).
        let tile_n = size.min(w.max(b.height() as usize) + border as usize + 1);
        let mut tile = ts::Pixmap::new(tile_n as u32, tile_n as u32).unwrap();
        let bw = border as f32;
        let inset = bw / 2.0;
        if let Some(r) = ts::Rect::from_xywh(inset, inset, (size as f32 - bw).max(0.0), (size as f32 - bw).max(0.0)) {
            let path = ts::PathBuilder::from_rect(r);
            let stroke = ts::Stroke { width: bw, line_join: ts::LineJoin::Round, ..Default::default() };
            tile.stroke_path(&path, &raster::solid(bc), &stroke, ts::Transform::identity(), None);
        }
        let t = raster::from_pixmap(&tile);
        let tb = t.bgra();
        par_rows(b.bgra_mut(), stride, |first, band| {
            for (dy, row) in band.chunks_exact_mut(stride).enumerate() {
                let ty = (first + dy) % size;
                if ty >= tile_n {
                    continue;
                }
                for (x, p) in row.chunks_exact_mut(4).enumerate() {
                    let tx = x % size;
                    if tx < tile_n {
                        raster::over_px(p, &tb[(ty * tile_n + tx) * 4..(ty * tile_n + tx) * 4 + 4]);
                    }
                }
            }
        });
    }
    b
}

/// SkiaImageHelpers.AddReflection then DrawReflection.
pub fn reflection(b: &Bitmap, percentage: i32, max_a: i32, min_a: i32, offset: i32, skew: bool, skew_size: i32) -> Bitmap {
    let (w, hh) = (b.width() as usize, b.height() as usize);
    let rh = (((hh as i32 * percentage.clamp(1, 100)) as f32 / 100.0) as i32).max(1) as usize;
    let mut r = Bitmap::new(w as u32, rh as u32);
    let stride = w * 4;
    {
        let src = b.bgra();
        let d = r.bgra_mut();
        for y in 0..rh.min(hh) {
            let sy = hh - 1 - y;
            d[y * stride..(y + 1) * stride].copy_from_slice(&src[sy * stride..(sy + 1) * stride]);
        }
        let denom = (rh as i32 - 1).max(1) as f32;
        for y in 0..rh {
            let alpha = (max_a as f32 - ((max_a - min_a) * y as i32) as f32 / denom) as i32;
            let cap = alpha.clamp(0, 255) as u8;
            for p in d[y * stride..(y + 1) * stride].chunks_exact_mut(4) {
                p[3] = p[3].min(cap);
            }
        }
    }
    if skew {
        // Even a skew of 0 goes through AddSkew (its (w-1)/w map drops the last column).
        r = super::geom::add_skew(r, skew_size, 0);
    }
    let total = hh as i64 + r.height() as i64 + offset as i64;
    if total < 1 {
        return b.clone();
    }
    let mut out = Bitmap::new(r.width(), total as u32);
    draw_over(&mut out, b, 0, 0);
    draw_over(&mut out, &r, 0, hh as i32 + offset);
    out
}

/// RGBSplit.Apply.
pub fn rgb_split(b: &Bitmap, red: (i32, i32), green: (i32, i32), blue: (i32, i32)) -> Bitmap {
    let (w, h) = (b.width() as i32, b.height() as i32);
    let src = b.bgra();
    let stride = b.stride();
    let mut out = vec![0u8; src.len()];
    par_rows(&mut out, stride, |first, band| {
        for (dy, row) in band.chunks_exact_mut(stride).enumerate() {
            let y = (first + dy) as i32;
            let px = |o: (i32, i32), x: i32| {
                let sx = (x - o.0).clamp(0, w - 1) as usize;
                let sy = (y - o.1).clamp(0, h - 1) as usize;
                &src[sy * stride + sx * 4..sy * stride + sx * 4 + 4]
            };
            for (x, o) in row.chunks_exact_mut(4).enumerate() {
                let x = x as i32;
                let (cr, cg, cb) = (px(red, x), px(green, x), px(blue, x));
                o[0] = (cb[0] as i32 * cb[3] as i32 / 255) as u8;
                o[1] = (cg[1] as i32 * cg[3] as i32 / 255) as u8;
                o[2] = (cr[2] as i32 * cr[3] as i32 / 255) as u8;
                o[3] = ((cr[3] as i32 + cg[3] as i32 + cb[3] as i32) / 3) as u8;
            }
        }
    });
    Bitmap::from_bgra(w as u32, h as u32, out).unwrap()
}

/// SkiaImageHelpers.Slice: bands of random height shifted left or right at random.
pub fn slice(b: &Bitmap, min_h: i32, max_h: i32, min_shift: i32, max_shift: i32, rng: &Rng) -> Bitmap {
    let (w, h) = (b.width() as i32, b.height() as i32);
    let mut out = Bitmap::new(w as u32, h as u32);
    let stride = b.stride();
    let mut y = 0;
    while y < h {
        let band_h = rng.next(min_h.max(1), max_h.max(1));
        let x = if rng.next(0, 1) == 0 { rng.next(-max_shift, -min_shift) } else { rng.next(min_shift, max_shift) };
        let y1 = (y + band_h).min(h);
        let n = (y1 - y) as usize;
        let rows = &b.bgra()[y as usize * stride..y as usize * stride + n * stride];
        let band = Bitmap::from_bgra(w as u32, n as u32, rows.to_vec()).unwrap();
        draw_over(&mut out, &band, x, y);
        y += band_h;
    }
    out
}
