//! Wave edge and Torn edge (spec §4.5): a polygon (or closed curve) around the image, filled
//! with the image as a texture onto a transparent bitmap.

use super::geom::texture_paint;
use super::raster;
use super::Rng;
use crate::bitmap::Bitmap;
use tiny_skia as ts;

const TOP: u32 = 1;
const BOTTOM: u32 = 2;
const LEFT: u32 = 4;
const RIGHT: u32 = 8;

fn fill(b: &Bitmap, path: Option<ts::Path>) -> Bitmap {
    let src = raster::to_pixmap(b);
    let mut out = ts::Pixmap::new(b.width(), b.height()).unwrap();
    if let Some(p) = path {
        out.fill_path(&p, &texture_paint(&src), ts::FillRule::Winding, ts::Transform::identity(), None);
    }
    raster::from_pixmap(&out)
}

/// SkiaDrawing.FillPolygon's path.
pub fn polygon(points: &[(i32, i32)]) -> Option<ts::Path> {
    let mut p = ts::PathBuilder::new();
    let (first, rest) = points.split_first()?;
    p.move_to(first.0 as f32, first.1 as f32);
    for q in rest {
        p.line_to(q.0 as f32, q.1 as f32);
    }
    p.close();
    p.finish()
}

/// SkiaDrawing.FillClosedCurve's path (cubic segments, tension 1/6).
pub fn closed_curve(points: &[(i32, i32)]) -> Option<ts::Path> {
    if points.len() < 3 {
        return polygon(points);
    }
    let n = points.len();
    let pt = |i: usize| (points[i % n].0 as f32, points[i % n].1 as f32);
    let mut p = ts::PathBuilder::new();
    p.move_to(pt(0).0, pt(0).1);
    for i in 0..n {
        let prev = pt(i + n - 1);
        let cur = pt(i);
        let next = pt(i + 1);
        let after = pt(i + 2);
        p.cubic_to(cur.0 + (next.0 - prev.0) / 6.0, cur.1 + (next.1 - prev.1) / 6.0, next.0 - (after.0 - cur.0) / 6.0, next.1 - (after.1 - cur.1) / 6.0, next.0, next.1);
    }
    p.close();
    p.finish()
}

/// SkiaImageHelpers.WavyEdges.
pub fn wavy_edges(b: Bitmap, depth: i32, range: i32, sides: u32) -> Bitmap {
    if depth < 1 || range < 1 || sides == 0 {
        return b;
    }
    let (w, h) = (b.width() as i32, b.height() as i32);
    let hcount = (2.max((w / range + 1) / 2 * 2) - 1).max(1);
    let vcount = (2.max((h / range + 1) / 2 * 2) - 1).max(1);
    let hrange = (w / hcount).max(1);
    let vrange = (h / vcount).max(1);
    let step = (range / depth).clamp(1, 10) as usize;
    let wave = |t: i32, max: i32| ((1.0 - (t as f64 * std::f64::consts::PI / max as f64).cos()) * depth as f64 / 2.0) as i32;
    let has = |s: u32| sides & s != 0;
    let mut pts: Vec<(i32, i32)> = Vec::new();
    if has(TOP) {
        let sx = if has(LEFT) { depth } else { 0 };
        let ex = if has(RIGHT) { w - depth } else { w };
        let mut x = sx;
        while x < ex {
            pts.push((x, wave(x, hrange)));
            x += step as i32;
        }
        pts.push((ex, wave(ex, hrange)));
    } else {
        pts.push((0, 0));
    }
    if has(RIGHT) {
        let sy = if has(TOP) { depth } else { 0 };
        let ey = if has(BOTTOM) { h - depth } else { h };
        let mut y = sy;
        while y < ey {
            pts.push((w - depth + wave(y, vrange), y));
            y += step as i32;
        }
        pts.push((w - depth + wave(ey, vrange), ey));
    } else {
        let last = pts[pts.len() - 1].1;
        pts.push((w, last));
    }
    if has(BOTTOM) {
        let sx = if has(RIGHT) { w - depth } else { w };
        let ex = if has(LEFT) { depth } else { 0 };
        let mut x = sx;
        while x >= ex {
            pts.push((x, h - depth + wave(x, hrange)));
            x -= step as i32;
        }
        pts.push((ex, h - depth + wave(ex, hrange)));
    } else {
        let last = pts[pts.len() - 1].0;
        pts.push((last, h));
    }
    if has(LEFT) {
        let sy = if has(BOTTOM) { h - depth } else { h };
        let ey = if has(TOP) { depth } else { 0 };
        let mut y = sy;
        while y >= ey {
            pts.push((wave(y, vrange), y));
            y -= step as i32;
        }
        pts.push((wave(ey, vrange), ey));
    } else {
        let last = pts[pts.len() - 1].1;
        pts.push((0, last));
    }
    if !has(TOP) {
        let last = pts[pts.len() - 1].0;
        pts[0] = (last, 0);
    }
    fill(&b, polygon(&pts))
}

/// SkiaImageHelpers.TornEdges (random: true, as the effect uses it).
pub fn torn_edges(b: Bitmap, depth: i32, range: i32, sides: u32, curved: bool, rng: &Rng) -> Bitmap {
    if depth < 1 || range < 1 || sides == 0 {
        return b;
    }
    let (w, h) = (b.width() as i32, b.height() as i32);
    let hc = w / range;
    let vc = h / range;
    if hc < 2 && vc < 2 {
        return b;
    }
    let has = |s: u32| sides & s != 0;
    let mut pts: Vec<(i32, i32)> = Vec::new();
    if has(TOP) && hc > 1 {
        let sx = if has(LEFT) && vc > 1 { depth } else { 0 };
        let ex = if has(RIGHT) && vc > 1 { w - depth } else { w };
        let mut x = sx;
        while x < ex {
            pts.push((x, rng.next(0, depth)));
            x += range;
        }
    } else {
        pts.push((0, 0));
        pts.push((w, 0));
    }
    if has(RIGHT) && vc > 1 {
        let sy = if has(TOP) && hc > 1 { depth } else { 0 };
        let ey = if has(BOTTOM) && hc > 1 { h - depth } else { h };
        let mut y = sy;
        while y < ey {
            pts.push((w - depth + rng.next(0, depth), y));
            y += range;
        }
    } else {
        pts.push((w, 0));
        pts.push((w, h));
    }
    if has(BOTTOM) && hc > 1 {
        let sx = if has(RIGHT) && vc > 1 { w - depth } else { w };
        let ex = if has(LEFT) && vc > 1 { depth } else { 0 };
        let mut x = sx;
        while x >= ex {
            pts.push((x, h - depth + rng.next(0, depth)));
            x = (x / range - 1) * range;
        }
    } else {
        pts.push((w, h));
        pts.push((0, h));
    }
    if has(LEFT) && vc > 1 {
        let sy = if has(BOTTOM) && hc > 1 { h - depth } else { h };
        let ey = if has(TOP) && hc > 1 { depth } else { 0 };
        let mut y = sy;
        while y >= ey {
            pts.push((rng.next(0, depth), y));
            y = (y / range - 1) * range;
        }
    } else {
        pts.push((0, h));
        pts.push((0, 0));
    }
    // Distinct(), the first of each kept.
    let mut uniq: Vec<(i32, i32)> = Vec::with_capacity(pts.len());
    let mut seen = std::collections::HashSet::new();
    for p in pts {
        if seen.insert(p) {
            uniq.push(p);
        }
    }
    let path = if curved { closed_curve(&uniq) } else { polygon(&uniq) };
    fill(&b, path)
}
