//! The drawings (spec §4.4) except the two text effects (see `text.rs`).

use super::geom::{aspect, rotate_flip};
use super::model::{Color, Effect, Gradient};
use super::raster::{self, draw_over, par_rows, round_even};
use super::Ctx;
use crate::bitmap::Bitmap;
use tiny_skia as ts;

/// Helpers.GetPosition (spec §2).
pub fn position(placement: u32, offset: (i32, i32), bg: (i32, i32), obj: (i32, i32)) -> (i32, i32) {
    let mid_x = round_even((bg.0 as f32 / 2.0 - obj.0 as f32 / 2.0) as f64) as i32;
    let mid_y = round_even((bg.1 as f32 / 2.0 - obj.1 as f32 / 2.0) as f64) as i32;
    let right = bg.0 - obj.0;
    let bottom = bg.1 - obj.1;
    let (ox, oy) = offset;
    match placement {
        2 => (mid_x, oy),
        4 => (right - ox, oy),
        16 => (ox, mid_y),
        32 => (mid_x, mid_y),
        64 => (right - ox, mid_y),
        256 => (ox, bottom - oy),
        512 => (mid_x, bottom - oy),
        1024 => (right - ox, bottom - oy),
        _ => (ox, oy),
    }
}

/// Rectangle(0, 0, w, h).Contains(rect).
pub fn inside(w: i32, h: i32, r: (i32, i32, i32, i32)) -> bool {
    r.0 >= 0 && r.1 >= 0 && r.0 as i64 + r.2 as i64 <= w as i64 && r.1 as i64 + r.3 as i64 <= h as i64
}

/// The image's own size at an integer position copies pixels (Skia DrawBitmap); anything else
/// is drawn with Mitchell sampling (the `DrawImage` extension, SkiaImageHelpers.cs:251).
pub fn draw_image_rect(dst: &mut ts::Pixmap, src: &ts::Pixmap, x: f32, y: f32, w: f32, h: f32, base: ts::Transform, opacity: f32) {
    let same = w == src.width() as f32 && h == src.height() as f32 && base.is_identity() && x == x.trunc() && y == y.trunc();
    let q = if same { ts::FilterQuality::Nearest } else { ts::FilterQuality::Bicubic };
    let t = base.pre_translate(x, y).pre_scale(w / src.width() as f32, h / src.height() as f32);
    dst.draw_pixmap(0, 0, src.as_ref(), &ts::PixmapPaint { quality: q, opacity, ..Default::default() }, t, None);
}

/// DrawBackground: a colour or gradient under the image.
pub fn background(b: &Bitmap, c: &Color, gradient: Option<&Gradient>) -> Bitmap {
    let (w, h) = (b.width(), b.height());
    let mut out = match gradient.filter(|g| g.is_valid()) {
        Some(g) => {
            let mut pm = ts::Pixmap::new(w, h).unwrap();
            pm.fill_rect(ts::Rect::from_xywh(0.0, 0.0, w as f32, h as f32).unwrap(), &raster::shader_paint(raster::gradient_shader(g, 0.0, 0.0, w as f32, h as f32)), ts::Transform::identity(), None);
            raster::from_pixmap(&pm)
        }
        None => Bitmap::filled(w, h, c.bgra()),
    };
    draw_over(&mut out, b, 0, 0);
    out
}

/// DrawBackgroundImage.
pub fn background_image(b: Bitmap, path: &str, center: bool, tile: bool, cx: &Ctx) -> Bitmap {
    if path.trim().is_empty() {
        return b;
    }
    let Some(bg) = cx.env.load_image(path) else { return b };
    if bg.width() == 0 || bg.height() == 0 {
        return b;
    }
    let (w, h) = (b.width() as i32, b.height() as i32);
    let (bw, bh) = (bg.width() as i32, bg.height() as i32);
    let bgp = raster::to_pixmap(&bg);
    let mut out = ts::Pixmap::new(w as u32, h as u32).unwrap();
    if tile {
        let (tx, ty) = if center { ((w - bw) / 2 % bw, (h - bh) / 2 % bh) } else { (0, 0) };
        let paint = ts::Paint { shader: ts::Pattern::new(bgp.as_ref(), ts::SpreadMode::Repeat, ts::FilterQuality::Nearest, 1.0, ts::Transform::from_translate(tx as f32, ty as f32)), anti_alias: true, ..Default::default() };
        out.fill_rect(ts::Rect::from_xywh(0.0, 0.0, w as f32, h as f32).unwrap(), &paint, ts::Transform::identity(), None);
    } else {
        let ratio = bw as f32 / bh as f32;
        let mut cw = w;
        let mut ch = (cw as f32 / ratio) as i32;
        if ch < h {
            ch = h;
            cw = (ch as f32 * ratio) as i32;
        }
        let (x, y) = if center { ((w - cw) / 2, (h - ch) / 2) } else { (0, 0) };
        draw_image_rect(&mut out, &bgp, x as f32, y as f32, cw as f32, ch as f32, ts::Transform::identity(), 1.0);
    }
    let mut out = raster::from_pixmap(&out);
    draw_over(&mut out, &b, 0, 0);
    out
}

/// The dash pattern of ImageDashStyle for a stroke width (SkiaDrawing.DashEffect).
pub fn dash(style: u32, width: f32) -> Option<ts::StrokeDash> {
    let w = width;
    let a = match style {
        1 => vec![3.0 * w, w],
        2 => vec![w, w],
        3 => vec![3.0 * w, w, w, w],
        4 => vec![3.0 * w, w, w, w, w, w],
        _ => return None,
    };
    ts::StrokeDash::new(a, 0.0)
}

/// DrawRectangleProper: a stroke inset by half its width.
pub fn stroke_rect_proper(pm: &mut ts::Pixmap, paint: &ts::Paint, width: f32, dash_style: u32, x: f32, y: f32, w: f32, h: f32) {
    let inset = width / 2.0;
    let Some(r) = ts::Rect::from_xywh(x + inset, y + inset, (w - width).max(0.0), (h - width).max(0.0)) else { return };
    let path = ts::PathBuilder::from_rect(r);
    let stroke = ts::Stroke { width, line_join: ts::LineJoin::Round, dash: dash(dash_style, width), ..Default::default() };
    pm.stroke_path(&path, paint, &stroke, ts::Transform::identity(), None);
}

/// DrawBorder.
pub fn border(b: Bitmap, e: &Effect, _cx: &Ctx) -> Bitmap {
    let size = e.int("Size").max(1);
    let outside = e.enumv("Type") == 0;
    let dash_style = e.enumv("DashStyle");
    let g = e.gradient("Gradient");
    let use_gradient = e.flag("UseGradient") && g.is_valid();
    let (w, h) = (b.width() as i32, b.height() as i32);
    let (rw, rh) = if outside { (w + size * 2, h + size * 2) } else { (w, h) };
    let paint = if use_gradient { raster::shader_paint(raster::gradient_shader(&g, 0.0, 0.0, rw as f32, rh as f32)) } else { raster::solid(&e.color("Color")) };
    if outside {
        let mut pm = ts::Pixmap::new(rw as u32, rh as u32).unwrap();
        stroke_rect_proper(&mut pm, &paint, size as f32, dash_style, 0.0, 0.0, rw as f32, rh as f32);
        let mut out = raster::from_pixmap(&pm);
        draw_over(&mut out, &b, size, size);
        out
    } else {
        let mut pm = raster::to_pixmap(&b);
        stroke_rect_proper(&mut pm, &paint, size as f32, dash_style, 0.0, 0.0, w as f32, h as f32);
        raster::from_pixmap(&pm)
    }
}

/// DrawCheckerboard: a 2s x 2s checker pattern under the image.
pub fn checkerboard(b: &Bitmap, size: i32, c1: &Color, c2: &Color) -> Bitmap {
    let s = size.max(1) as usize;
    let (a, z) = (c1.bgra(), c2.bgra());
    let mut out = Bitmap::new(b.width(), b.height());
    let stride = out.stride();
    par_rows(out.bgra_mut(), stride, |first, band| {
        for (dy, row) in band.chunks_exact_mut(stride).enumerate() {
            let top = (first + dy) % (2 * s) < s;
            for (x, p) in row.chunks_exact_mut(4).enumerate() {
                let left = x % (2 * s) < s;
                p.copy_from_slice(if left == top { &a } else { &z });
            }
        }
    });
    draw_over(&mut out, b, 0, 0);
    out
}

/// DrawImage (the image watermark).
pub fn image(b: Bitmap, e: &Effect, cx: &Ctx) -> Bitmap {
    let opacity = e.int("Opacity");
    let mode = e.enumv("SizeMode");
    let (sw, sh) = e.pair("Size");
    if opacity < 1 || (mode != 0 && sw <= 0 && sh <= 0) {
        return b;
    }
    let path = e.text("ImageLocation");
    if path.trim().is_empty() {
        return b;
    }
    let Some(mut wm) = cx.env.load_image(path) else { return b };
    if wm.width() == 0 || wm.height() == 0 {
        return b;
    }
    let rf = e.enumv("RotateFlip");
    if rf != 0 {
        wm = rotate_flip(wm, rf);
    }
    let (bw, bh) = (b.width() as i32, b.height() as i32);
    let size = match mode {
        1 => aspect(if sw == -1 { bw } else { sw }, if sh == -1 { bh } else { sh }, &wm),
        2 => aspect(round_even((sw as f32 / 100.0 * wm.width() as f32) as f64) as i32, round_even((sh as f32 / 100.0 * wm.height() as f32) as f64) as i32, &wm),
        3 => aspect(round_even((sw as f32 / 100.0 * bw as f32) as f64) as i32, round_even((sh as f32 / 100.0 * bh as f32) as f64) as i32, &wm),
        _ => (wm.width() as i32, wm.height() as i32),
    };
    let pos = position(e.enumv("Placement"), e.pair("Offset"), (bw, bh), size);
    let rect = (pos.0, pos.1, size.0, size.1);
    if e.flag("AutoHide") && !inside(bw, bh, rect) {
        return b;
    }
    if size.0 <= 0 || size.1 <= 0 {
        return b;
    }
    let copy = e.enumv("CompositingMode") == 1;
    let blend = if copy { ts::BlendMode::Source } else { ts::BlendMode::SourceOver };
    let wmp = raster::to_pixmap(&wm);
    let mut pm = raster::to_pixmap(&b);
    let r = ts::Rect::from_xywh(rect.0 as f32, rect.1 as f32, rect.2 as f32, rect.3 as f32).unwrap();
    if e.flag("Tile") {
        let paint = ts::Paint { shader: ts::Pattern::new(wmp.as_ref(), ts::SpreadMode::Repeat, ts::FilterQuality::Nearest, 1.0, ts::Transform::from_translate(rect.0 as f32, rect.1 as f32)), anti_alias: true, blend_mode: blend, ..Default::default() };
        pm.fill_rect(r, &paint, ts::Transform::identity(), None);
    } else {
        let alpha = if opacity < 100 { round_even(opacity as f64 * 2.55) as f32 / 255.0 } else { 1.0 };
        let q = match e.enumv("InterpolationMode") {
            4 => ts::FilterQuality::Nearest,
            2 | 3 => ts::FilterQuality::Bilinear,
            _ => ts::FilterQuality::Bicubic,
        };
        let t = ts::Transform::from_translate(rect.0 as f32, rect.1 as f32).pre_scale(rect.2 as f32 / wm.width() as f32, rect.3 as f32 / wm.height() as f32);
        // At its own size Skia's cubic still blends neighbours; tiny-skia would copy.
        let same = rect.2 == wm.width() as i32 && rect.3 == wm.height() as i32;
        let wmp = if same && q == ts::FilterQuality::Bicubic { raster::mitchell_identity(&wmp) } else { wmp };
        pm.draw_pixmap(0, 0, wmp.as_ref(), &ts::PixmapPaint { opacity: alpha, blend_mode: blend, quality: q }, t, None);
    }
    raster::from_pixmap(&pm)
}

/// DrawParticles.
pub fn particles(b: Bitmap, e: &Effect, cx: &Ctx) -> Bitmap {
    let folder = e.text("ImageFolder");
    let files = if folder.trim().is_empty() { Vec::new() } else { cx.env.image_files(folder) };
    let background = e.flag("Background");
    let (w, h) = (b.width(), b.height());
    let mut pm = if background { ts::Pixmap::new(w, h).unwrap() } else { raster::to_pixmap(&b) };
    if !files.is_empty() {
        let mut cache: Vec<(usize, Option<ts::Pixmap>)> = Vec::new();
        let mut rects: Vec<(i32, i32, i32, i32)> = Vec::new();
        let n = e.int("ImageCount").clamp(1, 1000);
        for _ in 0..n {
            let fi = cx.rng.next(0, files.len() as i32 - 1) as usize;
            let k = match cache.iter().position(|c| c.0 == fi) {
                Some(k) => k,
                None => {
                    cache.push((fi, cx.env.load_image(&files[fi]).filter(|i| i.width() > 0 && i.height() > 0).map(|i| raster::to_pixmap(&i))));
                    cache.len() - 1
                }
            };
            let Some(img) = cache[k].1.as_ref() else { continue };
            draw_particle(&mut pm, img, e, cx, &mut rects);
        }
    }
    let mut out = raster::from_pixmap(&pm);
    if background {
        draw_over(&mut out, &b, 0, 0);
    }
    out
}

fn draw_particle(pm: &mut ts::Pixmap, img: &ts::Pixmap, e: &Effect, cx: &Ctx, rects: &mut Vec<(i32, i32, i32, i32)>) {
    let (iw, ih) = (img.width() as i32, img.height() as i32);
    let (mut w, mut h);
    if e.flag("RandomSize") {
        let (a, z) = (e.int("RandomSizeMin"), e.int("RandomSizeMax"));
        let size = cx.rng.next(a.min(z), a.max(z));
        w = size;
        h = size;
        if iw > ih {
            h = round_even(size as f64 * (ih as f64 / iw as f64)) as i32;
        } else if iw < ih {
            w = round_even(size as f64 * (iw as f64 / ih as f64)) as i32;
        }
    } else {
        w = iw;
        h = ih;
    }
    if w < 1 || h < 1 {
        return;
    }
    let edge = e.flag("EdgeOverlap");
    let (cw, ch) = (pm.width() as i32, pm.height() as i32);
    let (min_x, min_y) = if edge { (-w + 1, -h + 1) } else { (0, 0) };
    let max_x = cw - if edge { 0 } else { w } - 1;
    let max_y = ch - if edge { 0 } else { h } - 1;
    let no_overlap = e.flag("NoOverlap");
    let pad = e.int("NoOverlapOffset");
    let mut attempts = 0;
    let rect = loop {
        attempts += 1;
        if attempts > 1000 {
            return;
        }
        let x = cx.rng.next(min_x.min(max_x), min_x.max(max_x));
        let y = cx.rng.next(min_y.min(max_y), min_y.max(max_y));
        let r = (x, y, w, h);
        let o = (x - pad, y - pad, w + pad * 2, h + pad * 2);
        let hits = rects.iter().any(|q| q.0 < o.0 + o.2 && o.0 < q.0 + q.2 && q.1 < o.1 + o.3 && o.1 < q.1 + q.3);
        if !(no_overlap && hits) {
            break r;
        }
    };
    rects.push(rect);
    let mut t = ts::Transform::identity();
    if e.flag("RandomAngle") {
        let mx = rect.0 as f32 + rect.2 as f32 / 2.0;
        let my = rect.1 as f32 + rect.3 as f32 / 2.0;
        let (a, z) = (e.int("RandomAngleMin"), e.int("RandomAngleMax"));
        let rot = cx.rng.next(a.min(z), a.max(z));
        t = ts::Transform::from_translate(mx, my).pre_rotate(rot as f32).pre_translate(-mx, -my);
    }
    let mut opacity = 1.0;
    if e.flag("RandomOpacity") {
        let (a, z) = (e.int("RandomOpacityMin"), e.int("RandomOpacityMax"));
        opacity = cx.rng.next(a.min(z), a.max(z)).clamp(0, 100) as f32 / 100.0;
    }
    draw_image_rect(pm, img, rect.0 as f32, rect.1 as f32, rect.2 as f32, rect.3 as f32, t, opacity);
}
