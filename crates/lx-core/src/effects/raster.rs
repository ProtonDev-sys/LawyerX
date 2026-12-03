//! Pixel plumbing shared by the effects: row bands across cores, straight BGRA `Bitmap`s to and
//! from tiny-skia's premultiplied RGBA, integer-offset source-over (Skia's DrawBitmap at the same
//! size), Mitchell resizing, and ShareX's gradient paint.

use super::model::{Color, Gradient};
use crate::bitmap::Bitmap;
use tiny_skia as ts;

pub fn threads() -> usize {
    std::thread::available_parallelism().map(|n| n.get()).unwrap_or(4).clamp(1, 16)
}

/// Runs `f(first_row, band)` over bands of whole rows (`row_bytes` each) on several threads.
/// Small jobs run on the calling thread. A last partial row (when `row_bytes` is a block of
/// rows) goes with the last band.
pub fn par_rows<F: Fn(usize, &mut [u8]) + Sync>(data: &mut [u8], row_bytes: usize, f: F) {
    if row_bytes == 0 || data.is_empty() {
        return;
    }
    let rows = data.len().div_ceil(row_bytes);
    let parts = if data.len() < 1 << 18 { 1 } else { threads().min(rows) };
    let per = rows.div_ceil(parts.max(1)).max(1);
    std::thread::scope(|s| {
        let f = &f;
        let mut rest = data;
        let mut first = 0;
        while first < rows {
            let n = per.min(rows - first);
            let (mine, tail) = rest.split_at_mut((n * row_bytes).min(rest.len()));
            rest = tail;
            if first + n == rows {
                f(first, mine);
            } else {
                s.spawn(move || f(first, mine));
            }
            first += n;
        }
    });
}

/// Straight BGRA to premultiplied RGBA (Skia's 8-bit premul: round(c·a/255)).
pub fn to_pixmap(b: &Bitmap) -> ts::Pixmap {
    let (w, h) = (b.width().max(1), b.height().max(1));
    let mut data = vec![0u8; w as usize * h as usize * 4];
    if b.width() > 0 && b.height() > 0 {
        let src = b.bgra();
        par_rows(&mut data, w as usize * 4, |first, band| {
            let s = &src[first * w as usize * 4..first * w as usize * 4 + band.len()];
            for (d, p) in band.chunks_exact_mut(4).zip(s.chunks_exact(4)) {
                let a = p[3] as u32;
                if a == 255 {
                    d.copy_from_slice(&[p[2], p[1], p[0], 255]);
                } else {
                    let m = |c: u8| ((c as u32 * a + 127) / 255) as u8;
                    d.copy_from_slice(&[m(p[2]), m(p[1]), m(p[0]), p[3]]);
                }
            }
        });
    }
    ts::Pixmap::from_vec(data, ts::IntSize::from_wh(w, h).unwrap()).unwrap()
}

/// Premultiplied RGBA back to straight BGRA.
pub fn from_pixmap(pm: &ts::Pixmap) -> Bitmap {
    let (w, h) = (pm.width(), pm.height());
    let mut data = vec![0u8; w as usize * h as usize * 4];
    let src = pm.data();
    par_rows(&mut data, w as usize * 4, |first, band| {
        let s = &src[first * w as usize * 4..first * w as usize * 4 + band.len()];
        for (d, p) in band.chunks_exact_mut(4).zip(s.chunks_exact(4)) {
            let a = p[3] as u32;
            if a == 255 {
                d.copy_from_slice(&[p[2], p[1], p[0], 255]);
            } else if a == 0 {
                d.copy_from_slice(&[0, 0, 0, 0]);
            } else {
                let u = |c: u8| ((c as u32 * 255 + a / 2) / a).min(255) as u8;
                d.copy_from_slice(&[u(p[2]), u(p[1]), u(p[0]), p[3]]);
            }
        }
    });
    Bitmap::from_bgra(w, h, data).unwrap()
}

/// One straight pixel over another (Skia SrcOver on premultiplied colour, rounded).
#[inline]
pub fn over_px(d: &mut [u8], s: &[u8]) {
    let sa = s[3] as u32;
    if sa == 255 {
        d.copy_from_slice(&s[..4]);
        return;
    }
    if sa == 0 {
        return;
    }
    let da = d[3] as u32;
    let t = da * (255 - sa);
    let denom = sa * 255 + t;
    for c in 0..3 {
        d[c] = ((s[c] as u32 * sa * 255 + d[c] as u32 * t + denom / 2) / denom) as u8;
    }
    d[3] = ((denom + 127) / 255) as u8;
}

/// Draws `src` with its top left at (x, y), source-over, unscaled.
pub fn draw_over(dst: &mut Bitmap, src: &Bitmap, x: i32, y: i32) {
    blit(dst, src, x, y, false);
}

/// Copies `src` at (x, y) (Skia's Src blend).
pub fn draw_copy(dst: &mut Bitmap, src: &Bitmap, x: i32, y: i32) {
    blit(dst, src, x, y, true);
}

fn blit(dst: &mut Bitmap, src: &Bitmap, x: i32, y: i32, copy: bool) {
    let (dw, dh) = (dst.width() as i64, dst.height() as i64);
    let (sw, sh) = (src.width() as i64, src.height() as i64);
    let x0 = (x as i64).max(0);
    let y0 = (y as i64).max(0);
    let x1 = (x as i64 + sw).min(dw);
    let y1 = (y as i64 + sh).min(dh);
    if x0 >= x1 || y0 >= y1 {
        return;
    }
    let n = (x1 - x0) as usize * 4;
    let ds = dst.stride();
    let ss = src.stride();
    let sdata = src.bgra();
    let first_row = y0 as usize;
    let rows = (y1 - y0) as usize;
    let data = &mut dst.bgra_mut()[first_row * ds..(first_row + rows) * ds];
    par_rows(data, ds, |first, band| {
        for (k, row) in band.chunks_exact_mut(ds).enumerate() {
            let yy = first_row + first + k;
            let sy = (yy as i64 - y as i64) as usize;
            let sx = (x0 - x as i64) as usize;
            let s = &sdata[sy * ss + sx * 4..sy * ss + sx * 4 + n];
            let d = &mut row[x0 as usize * 4..x0 as usize * 4 + n];
            if copy {
                d.copy_from_slice(s);
            } else {
                for (dp, sp) in d.chunks_exact_mut(4).zip(s.chunks_exact(4)) {
                    over_px(dp, sp);
                }
            }
        }
    });
}

/// Fills a rectangle (clipped) with a colour, source-over or copied.
pub fn fill_rect(dst: &mut Bitmap, x: i32, y: i32, w: i32, h: i32, c: [u8; 4], copy: bool) {
    let (dw, dh) = (dst.width() as i64, dst.height() as i64);
    let x0 = (x as i64).max(0);
    let y0 = (y as i64).max(0);
    let x1 = (x as i64 + w as i64).min(dw);
    let y1 = (y as i64 + h as i64).min(dh);
    if x0 >= x1 || y0 >= y1 {
        return;
    }
    let ds = dst.stride();
    for yy in y0..y1 {
        let row = &mut dst.bgra_mut()[yy as usize * ds..(yy as usize + 1) * ds];
        for p in row[x0 as usize * 4..x1 as usize * 4].chunks_exact_mut(4) {
            if copy {
                p.copy_from_slice(&c);
            } else {
                over_px(p, &c);
            }
        }
    }
}

pub fn ts_color(c: &Color) -> ts::Color {
    ts::Color::from_rgba8(c.r, c.g, c.b, c.a)
}

pub fn solid(c: &Color) -> ts::Paint<'static> {
    let mut p = ts::Paint::default();
    p.set_color(ts_color(c));
    p.anti_alias = true;
    p
}

/// SkiaDrawing.Gradient over `rect` (spec §2): stops sorted, linear, clamped.
pub fn gradient_shader(g: &Gradient, x: f32, y: f32, w: f32, h: f32) -> ts::Shader<'static> {
    let mut stops: Vec<(Color, f32)> = g.stops.clone();
    stops.sort_by(|a, b| a.1.total_cmp(&b.1));
    match stops.len() {
        0 => return ts::Shader::SolidColor(ts::Color::TRANSPARENT),
        1 => return ts::Shader::SolidColor(ts_color(&stops[0].0)),
        _ => {}
    }
    let (l, t, r, b) = (x, y, x + w, y + h);
    let (start, end) = match g.mode {
        0 => ((l, t), (r, t)),
        1 => ((l, t), (l, b)),
        3 => ((r, t), (l, b)),
        _ => ((l, t), (r, b)),
    };
    let ts_stops = stops.iter().map(|(c, p)| ts::GradientStop::new((p / 100.0).clamp(0.0, 1.0), ts_color(c))).collect();
    ts::LinearGradient::new(ts::Point::from_xy(start.0, start.1), ts::Point::from_xy(end.0, end.1), ts_stops, ts::SpreadMode::Pad, ts::Transform::identity())
        .unwrap_or(ts::Shader::SolidColor(ts_color(&stops[stops.len() - 1].0)))
}

pub fn shader_paint(shader: ts::Shader<'_>) -> ts::Paint<'_> {
    ts::Paint { shader, anti_alias: true, ..Default::default() }
}

/// SkiaImageHelpers.ResizeImage: exactly `w` x `h`, Mitchell cubic (`HighQualitySampling`).
pub fn resize(b: &Bitmap, w: u32, h: u32) -> Bitmap {
    draw_scaled(b, w, h, ts::FilterQuality::Bicubic)
}

pub fn draw_scaled(b: &Bitmap, w: u32, h: u32, q: ts::FilterQuality) -> Bitmap {
    if w == 0 || h == 0 || b.width() == 0 || b.height() == 0 {
        return Bitmap::new(w, h);
    }
    let src = to_pixmap(b);
    let mut out = ts::Pixmap::new(w, h).unwrap();
    let t = ts::Transform::from_scale(w as f32 / b.width() as f32, h as f32 / b.height() as f32);
    out.draw_pixmap(0, 0, src.as_ref(), &ts::PixmapPaint { quality: q, ..Default::default() }, t, None);
    from_pixmap(&out)
}

/// .NET's Math.Round (to even).
pub fn round_even(v: f64) -> f64 {
    let r = v.round();
    if (v - v.trunc()).abs() == 0.5 {
        2.0 * (v / 2.0).round()
    } else {
        r
    }
}

pub fn round_i(v: f64) -> i32 {
    round_even(v) as i32
}
