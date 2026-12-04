//! Text and Text watermark (spec §4.4) with Skia's text model (SkiaDrawing.MeasureText,
//! DrawText, TextPath): glyph advances without kerning, lines `descent − ascent + leading`
//! apart, underline and strikeout as rectangles. Glyphs are drawn from their outlines (skrifa)
//! in the font file the host matches for the family and style.

use super::draw::{inside, position};
use super::geom::round_rect;
use super::model::{Effect, Font, STRIKEOUT, UNDERLINE};
use super::raster;
use super::Ctx;
use crate::bitmap::Bitmap;
use skrifa::instance::{LocationRef, Size};
use skrifa::outline::{DrawSettings, OutlinePen};
use skrifa::{FontRef, MetadataProvider};
use std::sync::Arc;
use tiny_skia as ts;

/// A font ready to measure and outline.
pub struct Face {
    data: Arc<Vec<u8>>,
    index: u32,
    px: f32,
    style: u8,
}

/// Skia's font metrics (y down: ascent negative).
#[derive(Clone, Copy, Debug)]
pub struct Metrics {
    pub ascent: f32,
    pub descent: f32,
    pub leading: f32,
    pub underline: (f32, f32),
    pub strikeout: (f32, f32),
}

impl Metrics {
    pub fn spacing(&self) -> f32 {
        self.descent - self.ascent + self.leading
    }
}

struct Pen<'a> {
    b: &'a mut ts::PathBuilder,
    x: f32,
    y: f32,
}

impl OutlinePen for Pen<'_> {
    fn move_to(&mut self, x: f32, y: f32) {
        self.b.move_to(self.x + x, self.y - y);
    }
    fn line_to(&mut self, x: f32, y: f32) {
        self.b.line_to(self.x + x, self.y - y);
    }
    fn quad_to(&mut self, cx: f32, cy: f32, x: f32, y: f32) {
        self.b.quad_to(self.x + cx, self.y - cy, self.x + x, self.y - y);
    }
    fn curve_to(&mut self, c0x: f32, c0y: f32, c1x: f32, c1y: f32, x: f32, y: f32) {
        self.b.cubic_to(self.x + c0x, self.y - c0y, self.x + c1x, self.y - c1y, self.x + x, self.y - y);
    }
    fn close(&mut self) {
        self.b.close();
    }
}

impl Face {
    /// ImageFont.CreateFont: the family and style at the font's pixel size.
    pub fn open(font: &Font, cx: &Ctx) -> Option<Face> {
        let (data, index) = cx.env.font(&font.name, font.style & super::model::BOLD != 0, font.style & super::model::ITALIC != 0)?;
        FontRef::from_index(&data, index).ok()?;
        Some(Face { data, index, px: font.pixel_size(), style: font.style })
    }

    fn font(&self) -> FontRef<'_> {
        FontRef::from_index(&self.data, self.index).expect("checked in open")
    }

    pub fn metrics(&self) -> Metrics {
        let m = self.font().metrics(Size::new(self.px), LocationRef::default());
        let underline = m.underline.map(|d| (-d.offset, d.thickness)).unwrap_or((self.px / 10.0, self.px / 16.0));
        let strikeout = m.strikeout.map(|d| (-d.offset, d.thickness)).unwrap_or((-self.px / 3.0, self.px / 16.0));
        Metrics { ascent: -m.ascent, descent: -m.descent, leading: m.leading, underline, strikeout }
    }

    /// SKFont.MeasureText: the sum of the glyph advances.
    pub fn measure(&self, line: &str) -> f32 {
        let f = self.font();
        let cmap = f.charmap();
        let gm = f.glyph_metrics(Size::new(self.px), LocationRef::default());
        line.chars().map(|c| gm.advance_width(cmap.map(c).unwrap_or_default()).unwrap_or(0.0)).sum()
    }

    /// The outlines of one line with its baseline at (x, baseline), plus its decorations.
    pub fn line_path(&self, pb: &mut ts::PathBuilder, line: &str, x: f32, baseline: f32, m: &Metrics) {
        let f = self.font();
        let cmap = f.charmap();
        let gm = f.glyph_metrics(Size::new(self.px), LocationRef::default());
        let outlines = f.outline_glyphs();
        let mut pen_x = x;
        for c in line.chars() {
            let g = cmap.map(c).unwrap_or_default();
            if let Some(o) = outlines.get(g) {
                let _ = o.draw(DrawSettings::unhinted(Size::new(self.px), LocationRef::default()), &mut Pen { b: pb, x: pen_x, y: baseline });
            }
            pen_x += gm.advance_width(g).unwrap_or(0.0);
        }
        let width = pen_x - x;
        if width > 0.0 {
            if self.style & UNDERLINE != 0 {
                if let Some(r) = ts::Rect::from_xywh(x, baseline + m.underline.0, width, m.underline.1) {
                    pb.push_rect(r);
                }
            }
            if self.style & STRIKEOUT != 0 {
                if let Some(r) = ts::Rect::from_xywh(x, baseline + m.strikeout.0, width, m.strikeout.1) {
                    pb.push_rect(r);
                }
            }
        }
    }
}

fn lines(text: &str) -> Vec<String> {
    text.replace('\r', "").split('\n').map(str::to_string).collect()
}

/// SkiaDrawing.MeasureText.
pub fn measure(face: &Face, text: &str) -> (i32, i32) {
    let m = face.metrics();
    let ls = lines(text);
    let w = ls.iter().map(|l| face.measure(l)).fold(0.0f32, f32::max);
    (w.ceil() as i32, (ls.len() as f32 * m.spacing()).ceil() as i32)
}

/// The text's outline path with its first line's top at (x, y) (SkiaDrawing.DrawText's
/// layout; SkiaDrawing.TextPath when (0, 0)).
pub fn text_path(face: &Face, text: &str, x: f32, y: f32) -> Option<ts::Path> {
    let m = face.metrics();
    let mut pb = ts::PathBuilder::new();
    let mut baseline = y - m.ascent;
    for l in lines(text) {
        face.line_path(&mut pb, &l, x, baseline, &m);
        baseline += m.spacing();
    }
    pb.finish()
}

fn fill(pm: &mut ts::Pixmap, path: &ts::Path, paint: &ts::Paint) {
    pm.fill_path(path, paint, ts::FillRule::Winding, ts::Transform::identity(), None);
}

/// DrawText (the text watermark).
pub fn draw_text(b: Bitmap, e: &Effect, cx: &Ctx) -> Bitmap {
    let font = e.font("TextFont");
    let raw = e.text("Text");
    if raw.is_empty() || font.size < 1.0 {
        return b;
    }
    let Some(face) = Face::open(&font, cx) else { return b };
    let (bw, bh) = (b.width() as i32, b.height() as i32);
    let text = cx.env.expand_text(raw, b.width(), b.height());
    let (tw, th) = measure(&face, &text);
    let pad = e.margins("Padding");
    let size = (pad[0] + pad[2] + tw, pad[1] + pad[3] + th);
    let pos = position(e.enumv("Placement"), e.pair("Offset"), (bw, bh), size);
    if e.flag("AutoHide") && !inside(bw, bh, (pos.0, pos.1, size.0, size.1)) {
        return b;
    }
    let mut pm = raster::to_pixmap(&b);
    // AddRoundedRectangleProper(rect, radius): inset by half a pen width (1).
    let shape = round_rect(pos.0 as f32 + 0.5, pos.1 as f32 + 0.5, size.0 as f32 - 1.0, size.1 as f32 - 1.0, e.int("CornerRadius").max(0) as f32);
    if let Some(shape) = &shape {
        if e.flag("DrawBackground") {
            let g = e.gradient("Gradient");
            let paint = if e.flag("UseGradient") && g.is_valid() {
                raster::shader_paint(raster::gradient_shader(&g, pos.0 as f32, pos.1 as f32, size.0 as f32, size.1 as f32))
            } else {
                raster::solid(&e.color("BackgroundColor"))
            };
            fill(&mut pm, shape, &paint);
        }
        if e.flag("DrawBorder") {
            let stroke = ts::Stroke { width: e.int("BorderSize").max(1) as f32, line_join: ts::LineJoin::Round, ..Default::default() };
            pm.stroke_path(shape, &raster::solid(&e.color("BorderColor")), &stroke, ts::Transform::identity(), None);
        }
    }
    // Single bit per pixel modes draw aliased glyphs (SKFontEdging.Alias).
    let aa = !matches!(e.enumv("TextRenderingMode"), 1 | 2);
    let (tx, ty) = ((pos.0 + pad[0]) as f32, (pos.1 + pad[1]) as f32);
    if e.flag("DrawTextShadow") {
        let (sx, sy) = e.pair("TextShadowOffset");
        if let Some(p) = text_path(&face, &text, tx + sx as f32, ty + sy as f32) {
            let mut paint = raster::solid(&e.color("TextShadowColor"));
            paint.anti_alias = aa;
            fill(&mut pm, &p, &paint);
        }
    }
    if let Some(p) = text_path(&face, &text, tx, ty) {
        let mut paint = raster::solid(&e.color("TextColor"));
        paint.anti_alias = aa;
        fill(&mut pm, &p, &paint);
    }
    raster::from_pixmap(&pm)
}

/// A rectangle grown by `n` on every side (Rectangle.Offset(int)).
fn grow(r: (f32, f32, f32, f32), n: f32) -> (f32, f32, f32, f32) {
    (r.0 - n, r.1 - n, r.2 + 2.0 * n, r.3 + 2.0 * n)
}

/// DrawTextEx (Text).
pub fn draw_text_ex(b: Bitmap, e: &Effect, cx: &Ctx) -> Bitmap {
    let font = e.font("Font");
    let raw = e.text("Text");
    if raw.is_empty() || font.size < 1.0 {
        return b;
    }
    let Some(face) = Face::open(&font, cx) else { return b };
    let (bw, bh) = (b.width() as i32, b.height() as i32);
    let text = cx.env.expand_text(raw, b.width(), b.height());
    let Some(mut path) = text_path(&face, &text, 0.0, 0.0) else { return b };
    let angle = e.int("Angle");
    if angle != 0 {
        match path.transform(ts::Transform::from_rotate(angle as f32)) {
            Some(p) => path = p,
            None => return b,
        }
    }
    let bounds = path.bounds();
    if bounds.width() <= 0.0 || bounds.height() <= 0.0 {
        return b;
    }
    let size = (bounds.width().ceil() as i32 + 1, bounds.height().ceil() as i32 + 1);
    let pos = position(e.enumv("Placement"), e.pair("Offset"), (bw, bh), size);
    if e.flag("AutoHide") && !inside(bw, bh, (pos.0, pos.1, size.0, size.1)) {
        return b;
    }
    let Some(path) = path.transform(ts::Transform::from_translate(pos.0 as f32 - bounds.left(), pos.1 as f32 - bounds.top())) else { return b };
    let rect = (pos.0 as f32, pos.1 as f32, size.0 as f32, size.1 as f32);
    let mut pm = raster::to_pixmap(&b);
    let outline = e.flag("Outline");
    let osize = e.int("OutlineSize");
    let grad_paint = |name: &str, r: (f32, f32, f32, f32)| raster::shader_paint(raster::gradient_shader(&e.gradient(name), r.0, r.1, r.2, r.3));
    let round = |w: f32| ts::Stroke { width: w, line_join: ts::LineJoin::Round, ..Default::default() };
    if e.flag("Shadow") {
        let use_g = e.flag("ShadowUseGradient");
        let visible = if use_g { e.gradient("ShadowGradient").is_visible() } else { e.color("ShadowColor").a > 0 };
        if visible {
            let (sx, sy) = e.pair("ShadowOffset");
            if let Some(sp) = path.clone().transform(ts::Transform::from_translate(sx as f32, sy as f32)) {
                let paint = if use_g {
                    let r = grow(rect, if outline { (osize + 1) as f32 } else { 1.0 });
                    grad_paint("ShadowGradient", (r.0 + sx as f32, r.1 + sy as f32, r.2, r.3))
                } else {
                    raster::solid(&e.color("ShadowColor"))
                };
                if outline && osize > 0 {
                    pm.stroke_path(&sp, &paint, &round(osize as f32), ts::Transform::identity(), None);
                } else {
                    fill(&mut pm, &sp, &paint);
                }
            }
        }
    }
    if outline && osize > 0 {
        let use_g = e.flag("OutlineUseGradient");
        let visible = if use_g { e.gradient("OutlineGradient").is_visible() } else { e.color("OutlineColor").a > 0 };
        if visible {
            let paint = if use_g { grad_paint("OutlineGradient", grow(rect, (osize + 1) as f32)) } else { raster::solid(&e.color("OutlineColor")) };
            pm.stroke_path(&path, &paint, &round(osize as f32), ts::Transform::identity(), None);
        }
    }
    let use_g = e.flag("UseGradient");
    let visible = if use_g { e.gradient("Gradient").is_visible() } else { e.color("Color").a > 0 };
    if visible {
        let paint = if use_g { grad_paint("Gradient", grow(rect, 1.0)) } else { raster::solid(&e.color("Color")) };
        fill(&mut pm, &path, &paint);
    }
    raster::from_pixmap(&pm)
}
