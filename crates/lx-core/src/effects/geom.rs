//! The manipulations (spec §4.3). A zero-sized result stands for ShareX's null (the chain
//! stops), as Crop returns when its rectangle does not fit.

use super::model::Color;
use super::raster::{self, draw_copy, draw_over, fill_rect, round_i};
use crate::bitmap::Bitmap;
use crate::geom::Rect;
use tiny_skia as ts;

const TOP: u32 = 1;
const BOTTOM: u32 = 2;
const LEFT: u32 = 4;
const RIGHT: u32 = 8;

/// SkiaImageHelpers.CropBitmap: None unless the rectangle is non-empty and inside.
pub fn crop_bitmap(b: &Bitmap, x: i32, y: i32, w: i32, h: i32) -> Option<Bitmap> {
    if w <= 0 || h <= 0 || x < 0 || y < 0 || x as i64 + w as i64 > b.width() as i64 || y as i64 + h as i64 > b.height() as i64 {
        return None;
    }
    Some(b.crop(Rect::new(x, y, w, h)))
}

/// SkiaImageHelpers.FindAutoCropRectangle with sameColorCrop (AutoCrop passes true).
pub fn find_auto_crop(b: &Bitmap, sides: u32) -> (i32, i32, i32, i32) {
    let (w, h) = (b.width() as i32, b.height() as i32);
    let mut crop = (0, 0, w, h);
    if sides == 0 {
        return crop;
    }
    let px = |x: i32, y: i32| -> u32 {
        let p = b.pixel(x as u32, y as u32);
        u32::from_le_bytes(p)
    };
    let first = b.pixel(0, 0);
    let mask: u32 = if first[3] == 0 { 0xFF00_0000 } else { 0xFFFF_FFFF };
    let check = u32::from_le_bytes(first) & mask;
    let differs = |x: i32, y: i32| px(x, y) & mask != check;
    if sides & LEFT != 0 {
        match (0..w).find(|&x| (0..h).any(|y| differs(x, y))) {
            Some(x) => {
                crop.0 = x;
                crop.2 -= x;
            }
            // Every pixel the same colour.
            None => return crop,
        }
    }
    if sides & TOP != 0 {
        if let Some(y) = (0..h).find(|&y| (0..w).any(|x| differs(x, y))) {
            crop.1 = y;
            crop.3 -= y;
        }
    }
    if sides & RIGHT != 0 {
        if let Some(x) = (0..w).rev().find(|&x| (0..h).any(|y| differs(x, y))) {
            crop.2 = x - crop.0 + 1;
        }
    }
    if sides & BOTTOM != 0 {
        if let Some(y) = (0..h).rev().find(|&y| (0..w).any(|x| differs(x, y))) {
            crop.3 = y - crop.1 + 1;
        }
    }
    crop
}

/// SkiaImageHelpers.AutoCropImage(sameColorCrop: true).
pub fn auto_crop(b: Bitmap, sides: u32, padding: i32) -> Bitmap {
    let r = find_auto_crop(&b, sides);
    if r == (0, 0, b.width() as i32, b.height() as i32) {
        return b;
    }
    let Some(cropped) = crop_bitmap(&b, r.0, r.1, r.2, r.3) else { return b };
    if padding > 0 {
        let p = b.pixel(0, 0);
        let c = Color::argb(p[3], p[2], p[1], p[0]);
        return add_canvas(&cropped, [padding; 4], &c).unwrap_or(cropped);
    }
    cropped
}

/// SkiaImageHelpers.AddCanvas: None when every margin is 0 or the result would be empty.
pub fn add_canvas(img: &Bitmap, m: [i32; 4], c: &Color) -> Option<Bitmap> {
    let [l, t, r, bm] = m;
    let all = if l == t && t == r && r == bm { l } else { -1 };
    let (nw, nh) = (img.width() as i64 + (l + r) as i64, img.height() as i64 + (t + bm) as i64);
    if all == 0 || nw < 1 || nh < 1 {
        return None;
    }
    let mut out = Bitmap::new(nw as u32, nh as u32);
    draw_over(&mut out, img, l, t);
    if c.a > 0 {
        let col = c.bgra();
        let (w, h) = (nw as i32, nh as i32);
        if l > 0 {
            fill_rect(&mut out, 0, 0, l, h, col, true);
        }
        if t > 0 {
            fill_rect(&mut out, 0, 0, w, t, col, true);
        }
        if r > 0 {
            fill_rect(&mut out, w - r, 0, r, h, col, true);
        }
        if bm > 0 {
            fill_rect(&mut out, 0, h - bm, w, bm, col, true);
        }
    }
    Some(out)
}

/// Canvas.Apply.
pub fn canvas(b: Bitmap, margin: [i32; 4], percent: bool, c: &Color) -> Bitmap {
    let m = if percent {
        let (w, h) = (b.width() as f32, b.height() as f32);
        [round_i((margin[0] as f32 / 100.0 * w) as f64), round_i((margin[1] as f32 / 100.0 * h) as f64), round_i((margin[2] as f32 / 100.0 * w) as f64), round_i((margin[3] as f32 / 100.0 * h) as f64)]
    } else {
        margin
    };
    add_canvas(&b, m, c).unwrap_or(b)
}

/// Crop.Apply: an empty result when the rectangle does not fit (ShareX returns null).
pub fn crop(b: Bitmap, m: [i32; 4]) -> Bitmap {
    if m.iter().all(|&x| x == 0) {
        return b;
    }
    crop_bitmap(&b, m[0], m[1], b.width() as i32 - m[0] - m[2], b.height() as i32 - m[1] - m[3]).unwrap_or_else(|| Bitmap::new(0, 0))
}

pub fn flip(b: Bitmap, h: bool, v: bool) -> Bitmap {
    match (h, v) {
        (false, false) => b,
        (true, false) => b.flip_horizontal(),
        (false, true) => b.flip_vertical(),
        (true, true) => b.rotate_180(),
    }
}

/// SkiaImageHelpers.ApplyAspectRatio.
pub fn aspect(w: i32, h: i32, b: &Bitmap) -> (i32, i32) {
    let (bw, bh) = (b.width() as f32, b.height() as f32);
    if w == 0 {
        (round_i((h as f32 / bh * bw) as f64), h)
    } else if h == 0 {
        (w, round_i((w as f32 / bw * bh) as f64))
    } else {
        (w, h)
    }
}

/// SkiaImageHelpers.ResizeImage(bmp, w, h): unchanged when a side is below 1 or the size
/// is the same; else Mitchell.
pub fn resize_to(b: Bitmap, w: i32, h: i32) -> Bitmap {
    if w < 1 || h < 1 || (b.width() as i32 == w && b.height() as i32 == h) {
        return b;
    }
    raster::resize(&b, w as u32, h as u32)
}

/// Resize.Apply.
pub fn resize(b: Bitmap, w: i32, h: i32, mode: u32) -> Bitmap {
    if w <= 0 && h <= 0 {
        return b;
    }
    let (nw, nh) = aspect(w, h, &b);
    let (bw, bh) = (b.width() as i32, b.height() as i32);
    if (mode == 1 && bw <= nw && bh <= nh) || (mode == 2 && bw >= nw && bh >= nh) {
        return b;
    }
    resize_to(b, nw, nh)
}

/// Scale.Apply.
pub fn scale(b: Bitmap, wp: f32, hp: f32) -> Bitmap {
    if wp <= 0.0 && hp <= 0.0 {
        return b;
    }
    let w = round_i((wp / 100.0 * b.width() as f32) as f64);
    let h = round_i((hp / 100.0 * b.height() as f32) as f64);
    let (nw, nh) = aspect(w, h, &b);
    resize_to(b, nw, nh)
}

/// SkiaImageHelpers.ResizeImage(w, h, allowEnlarge: false, center: true, backColor).
pub fn fit_centered(b: &Bitmap, w: i32, h: i32, back: &Color) -> Bitmap {
    let mut s = (w as f64 / b.width() as f64).min(h as f64 / b.height() as f64);
    s = s.min(1.0);
    let rw = ((b.width() as f64 * s) as i32).max(1);
    let rh = ((b.height() as f64 * s) as i32).max(1);
    let (x, y) = ((w - rw) / 2, (h - rh) / 2);
    let mut out = Bitmap::filled(w.max(1) as u32, h.max(1) as u32, back.bgra());
    if rw == b.width() as i32 && rh == b.height() as i32 {
        draw_over(&mut out, b, x, y);
    } else {
        draw_over(&mut out, &raster::resize(b, rw as u32, rh as u32), x, y);
    }
    out
}

/// ForceProportions.Apply.
pub fn force_proportions(b: Bitmap, pw: i32, ph: i32, crop: bool, fill: &Color) -> Bitmap {
    let (bw, bh) = (b.width() as i32, b.height() as i32);
    let cur = bw as f32 / bh as f32;
    let target = pw.max(1) as f32 / ph.max(1) as f32;
    let wider = target > cur;
    let (mut tw, mut th, mut ml, mut mt) = (bw, bh, 0, 0);
    if crop {
        if wider {
            th = round_i((bw as f32 / target) as f64);
            mt = (bh - th) / 2;
        } else {
            tw = round_i((bh as f32 * target) as f64);
            ml = (bw - tw) / 2;
        }
        crop_bitmap(&b, ml, mt, tw, th).unwrap_or_else(|| Bitmap::new(0, 0))
    } else {
        if wider {
            tw = round_i((bh as f32 * target) as f64);
        } else {
            th = round_i((bw as f32 / target) as f64);
        }
        fit_centered(&b, tw, th, fill)
    }
}

/// SkiaImageHelpers.RotateImage: about the centre, Mitchell, hard edges.
pub fn rotate(b: Bitmap, angle: f32, upsize: bool, clip: bool) -> Bitmap {
    if angle == 0.0 {
        return b;
    }
    let (ow, oh) = (b.width() as i32, b.height() as i32);
    let (mut nw, mut nh) = (ow, oh);
    let mut s = 1.0f32;
    if upsize || !clip {
        let r = angle as f64 * std::f64::consts::PI / 180.0;
        let (c, sn) = (r.cos().abs(), r.sin().abs());
        nw = round_i(ow as f64 * c + oh as f64 * sn);
        nh = round_i(ow as f64 * sn + oh as f64 * c);
    }
    if !upsize && !clip {
        s = (ow as f32 / nw as f32).min(oh as f32 / nh as f32);
        nw = ow;
        nh = oh;
    }
    let t = ts::Transform::from_translate(nw as f32 / 2.0, nh as f32 / 2.0).pre_scale(s, s).pre_rotate(angle).pre_translate(-(ow as f32) / 2.0, -(oh as f32) / 2.0);
    let src = raster::to_pixmap(&b);
    let out = raster::banded(nw.max(1) as u32, nh.max(1) as u32, |pm, band| pm.draw_pixmap(0, 0, src.as_ref(), &ts::PixmapPaint { quality: ts::FilterQuality::Bicubic, ..Default::default() }, band.pre_concat(t), None));
    raster::from_pixmap(&out)
}

/// A rounded rectangle path (Skia's addRoundRect; radii scaled down to fit).
pub fn round_rect(x: f32, y: f32, w: f32, h: f32, r: f32) -> Option<ts::Path> {
    if w <= 0.0 || h <= 0.0 {
        return None;
    }
    let r = r.max(0.0).min(w / 2.0).min(h / 2.0);
    if r <= 0.0 {
        return Some(ts::PathBuilder::from_rect(ts::Rect::from_xywh(x, y, w, h)?));
    }
    // Quarter circles as cubics.
    let k = r * 0.552_284_8;
    let (l, t, rr, b) = (x, y, x + w, y + h);
    let mut p = ts::PathBuilder::new();
    p.move_to(l + r, t);
    p.line_to(rr - r, t);
    p.cubic_to(rr - r + k, t, rr, t + r - k, rr, t + r);
    p.line_to(rr, b - r);
    p.cubic_to(rr, b - r + k, rr - r + k, b, rr - r, b);
    p.line_to(l + r, b);
    p.cubic_to(l + r - k, b, l, b - r + k, l, b - r);
    p.line_to(l, t + r);
    p.cubic_to(l, t + r - k, l + r - k, t, l + r, t);
    p.close();
    p.finish()
}

/// The image as a repeating, unfiltered texture (SkiaDrawing.Texture).
pub fn texture_paint(pm: &ts::Pixmap) -> ts::Paint<'_> {
    ts::Paint { shader: ts::Pattern::new(pm.as_ref(), ts::SpreadMode::Repeat, ts::FilterQuality::Nearest, 1.0, ts::Transform::identity()), anti_alias: true, ..Default::default() }
}

/// SkiaImageHelpers.RoundedCorners.
pub fn rounded_corners(b: &Bitmap, radius: i32) -> Bitmap {
    let (w, h) = (b.width(), b.height());
    let src = raster::to_pixmap(b);
    let path = round_rect(0.0, 0.0, w as f32, h as f32, radius as f32);
    let out = raster::banded(w, h, |pm, band| {
        if let Some(path) = &path {
            pm.fill_path(path, &texture_paint(&src), ts::FillRule::Winding, band, None);
        }
    });
    raster::from_pixmap(&out)
}

/// Skew.Apply: nothing to do without a skew.
pub fn skew(b: Bitmap, x: i32, y: i32) -> Bitmap {
    if x == 0 && y == 0 {
        return b;
    }
    add_skew(b, x, y)
}

/// SkiaImageHelpers.AddSkew: the image's corners moved by the skew, unfiltered.
pub fn add_skew(b: Bitmap, x: i32, y: i32) -> Bitmap {
    let (w, h) = (b.width() as f32, b.height() as f32);
    let (sx, sy) = (-(x.min(0)) as f32, -(y.min(0)) as f32);
    let (ex, ey) = (x.max(0) as f32, y.max(0) as f32);
    let p0 = (sx, sy);
    let p1 = (sx + w - 1.0, ey);
    let p2 = (ex, sy + h - 1.0);
    let t = ts::Transform::from_row((p1.0 - p0.0) / w, (p1.1 - p0.1) / w, (p2.0 - p0.0) / h, (p2.1 - p0.1) / h, p0.0, p0.1);
    let src = raster::to_pixmap(&b);
    let out = raster::banded(b.width() + x.unsigned_abs(), b.height() + y.unsigned_abs(), |pm, band| pm.draw_pixmap(0, 0, src.as_ref(), &ts::PixmapPaint::default(), band.pre_concat(t), None));
    raster::from_pixmap(&out)
}

/// RotateFlipInPlace (ImageRotateFlipType 0..7: rotation in the low bits, 4 = flip X).
pub fn rotate_flip(b: Bitmap, kind: u32) -> Bitmap {
    let r = b.rotated(kind & 3);
    if kind & 4 != 0 {
        // canvas.Scale(-1, 1) before the rotation mirrors the rotated result horizontally.
        r.flip_horizontal()
    } else {
        r
    }
}

/// Draws `src` over `dst` at (x, y), copying when `copy`.
pub fn place(dst: &mut Bitmap, src: &Bitmap, x: i32, y: i32, copy: bool) {
    if copy {
        draw_copy(dst, src, x, y);
    } else {
        draw_over(dst, src, x, y);
    }
}
