//! ShareX's ImageWatermarkService (spec section 6): a text or image watermark with opacity,
//! rotation and one of nine positions. Text is drawn from the glyph outlines of the fonts
//! given (the first that has a character draws it, as ShareX's FallbackFonts).

use super::draw::{draw_at, draw_image, Sampling};
use super::round_even;
use crate::bitmap::Bitmap;
use skrifa::instance::{LocationRef, Size};
use skrifa::outline::{DrawSettings, OutlinePen};
use skrifa::{FontRef, MetadataProvider};

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Kind {
    #[default]
    Text,
    Image,
}

/// `ImageWatermarkPosition`, in its order.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Position {
    TopLeft,
    TopCenter,
    TopRight,
    MiddleLeft,
    Center,
    MiddleRight,
    BottomLeft,
    BottomCenter,
    #[default]
    BottomRight,
}

impl Position {
    pub const ALL: [Position; 9] = [Position::TopLeft, Position::TopCenter, Position::TopRight, Position::MiddleLeft, Position::Center, Position::MiddleRight, Position::BottomLeft, Position::BottomCenter, Position::BottomRight];
}

/// `ImageWatermarkOptions` (`IWS:57-66`).
#[derive(Clone, Debug, PartialEq)]
pub struct Options {
    pub kind: Kind,
    pub text: String,
    pub position: Position,
    pub margin: i64,
    /// 0..100.
    pub opacity: i64,
    pub text_size: f32,
    /// R, G, B.
    pub text_color: [u8; 3],
    /// 1..100 percent of the image.
    pub image_scale: i64,
    pub rotation: f32,
}

impl Default for Options {
    /// The window's defaults (`IWVM:52-95`).
    fn default() -> Self {
        Self { kind: Kind::Text, text: "Watermark".into(), position: Position::BottomRight, margin: 24, opacity: 70, text_size: 48.0, text_color: [255, 255, 255], image_scale: 25, rotation: 0.0 }
    }
}

/// Apply (`IWS:101-114`): `src` with the watermark drawn on it.
pub fn apply(src: &Bitmap, image: Option<&Bitmap>, opts: &Options, fonts: &[&[u8]]) -> Bitmap {
    let mut out = src.clone();
    let mark = match opts.kind {
        Kind::Text => text_mark(opts, fonts),
        Kind::Image => image.and_then(|i| image_mark(i, src.width(), src.height(), opts)),
    };
    let Some(mark) = mark else { return out };
    let mark = rotate(&mark, opts.rotation);
    let (x, y) = location(src.width(), src.height(), mark.width(), mark.height(), opts.position, opts.margin);
    draw_at(&mut out, &mark, x, y);
    out
}

/// CreatePreview (`IWS:74-99`): the source scaled to at most `max` on the long side, with the
/// margin and text size scaled alike.
pub fn preview(src: &Bitmap, image: Option<&Bitmap>, opts: &Options, fonts: &[&[u8]], max: u32) -> Bitmap {
    let (pw, ph) = super::fit_long_side(src.width(), src.height(), max);
    let scale = pw as f64 / src.width().max(1) as f64;
    let small = if (pw, ph) == (src.width(), src.height()) { src.clone() } else { super::draw::scaled(src, pw, ph, Sampling::Mitchell) };
    let o = Options { margin: round_even(opts.margin as f64 * scale).max(0), text_size: (opts.text_size as f64 * scale).max(1.0) as f32, ..opts.clone() };
    apply(&small, image, &o, fonts)
}

/// GetLocation (`IWS:255-276`).
pub fn location(cw: u32, ch: u32, w: u32, h: u32, position: Position, margin: i64) -> (i64, i64) {
    let (cw, ch, w, h) = (cw as i64, ch as i64, w as i64, h as i64);
    let (left, cx, right) = (margin, (cw - w) / 2, cw - w - margin);
    let (top, cy, bottom) = (margin, (ch - h) / 2, ch - h - margin);
    match position {
        Position::TopLeft => (left, top),
        Position::TopCenter => (cx, top),
        Position::TopRight => (right, top),
        Position::MiddleLeft => (left, cy),
        Position::Center => (cx, cy),
        Position::MiddleRight => (right, cy),
        Position::BottomLeft => (left, bottom),
        Position::BottomCenter => (cx, bottom),
        Position::BottomRight => (right, bottom),
    }
}

/// CreateImageWatermark (`IWS:219-234`).
fn image_mark(img: &Bitmap, cw: u32, ch: u32, opts: &Options) -> Option<Bitmap> {
    if img.width() == 0 || img.height() == 0 {
        return None;
    }
    let p = opts.image_scale.clamp(1, 100) as f64 / 100.0;
    let s = (cw as f64 * p / img.width() as f64).min(ch as f64 * p / img.height() as f64);
    let w = round_even(img.width() as f64 * s).max(1) as u32;
    let h = round_even(img.height() as f64 * s).max(1) as u32;
    let alpha = round_even(opts.opacity.clamp(0, 100) as f64 * 2.55) as f32 / 255.0;
    let mut out = Bitmap::new(w, h);
    draw_image(&mut out, img, [0.0, 0.0, img.width() as f64, img.height() as f64], [0.0, 0.0, w as f64, h as f64], Sampling::Mitchell, alpha);
    Some(out)
}

struct Pen<'a> {
    b: &'a mut tiny_skia::PathBuilder,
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

/// Fonts parsed from file bytes (a collection's first face).
fn parse<'a>(fonts: &[&'a [u8]]) -> Vec<FontRef<'a>> {
    fonts.iter().filter_map(|d| FontRef::new(d).or_else(|_| FontRef::from_index(d, 0)).ok()).collect()
}

/// Which font draws `c`: the first that has it, else the first.
fn pick(fonts: &[FontRef], c: char) -> usize {
    fonts.iter().position(|f| f.charmap().map(c).is_some_and(|g| g.to_u32() != 0)).unwrap_or(0)
}

/// The width of `text` set in the fallback chain at `size`.
pub fn measure(text: &str, fonts: &[&[u8]], size: f32) -> f32 {
    let fonts = parse(fonts);
    if fonts.is_empty() {
        return 0.0;
    }
    text.chars().map(|c| advance(&fonts[pick(&fonts, c)], c, size)).sum()
}

fn advance(f: &FontRef, c: char, size: f32) -> f32 {
    let g = f.charmap().map(c).unwrap_or_default();
    f.glyph_metrics(Size::new(size), LocationRef::default()).advance_width(g).unwrap_or(0.0)
}

/// CreateTextWatermark (`IWS:138-162`).
fn text_mark(opts: &Options, fonts: &[&[u8]]) -> Option<Bitmap> {
    if opts.text.trim().is_empty() {
        return None;
    }
    let fonts = parse(fonts);
    if fonts.is_empty() {
        return None;
    }
    let size = opts.text_size.max(1.0);
    let text = opts.text.replace('\r', "");
    let lines: Vec<&str> = text.split('\n').collect();
    // Skia's metrics: ascent negative, descent positive, over the fonts actually used.
    let mut used: Vec<usize> = vec![0];
    for c in text.chars().filter(|c| *c != '\n') {
        let i = pick(&fonts, c);
        if !used.contains(&i) {
            used.push(i);
        }
    }
    let metrics: Vec<_> = used.iter().map(|&i| fonts[i].metrics(Size::new(size), LocationRef::default())).collect();
    let ascent = metrics.iter().map(|m| -m.ascent).fold(f32::INFINITY, f32::min);
    let line_h = metrics.iter().map(|m| -m.descent + m.leading).fold(f32::NEG_INFINITY, f32::max) - ascent;
    let width = lines.iter().map(|l| l.chars().map(|c| advance(&fonts[pick(&fonts, c)], c, size)).sum::<f32>()).fold(0.0, f32::max);
    let w = ((width.ceil() as i64 + 4).max(1)) as u32;
    let h = (((line_h * lines.len() as f32).ceil() as i64 + 4).max(1)) as u32;
    let mut pm = tiny_skia::Pixmap::new(w, h)?;
    let alpha = round_even(opts.opacity.clamp(0, 100) as f64 / 100.0 * 255.0) as u8;
    let mut paint = tiny_skia::Paint::default();
    paint.set_color_rgba8(opts.text_color[0], opts.text_color[1], opts.text_color[2], alpha);
    paint.anti_alias = true;
    let mut pb = tiny_skia::PathBuilder::new();
    for (i, line) in lines.iter().enumerate() {
        let mut x = 2.0;
        let baseline = 2.0 - ascent + i as f32 * line_h;
        for c in line.chars() {
            let f = &fonts[pick(&fonts, c)];
            let g = f.charmap().map(c).unwrap_or_default();
            if let Some(outline) = f.outline_glyphs().get(g) {
                let _ = outline.draw(DrawSettings::unhinted(Size::new(size), LocationRef::default()), &mut Pen { b: &mut pb, x, y: baseline });
            }
            x += advance(f, c, size);
        }
    }
    if let Some(path) = pb.finish() {
        pm.fill_path(&path, &paint, tiny_skia::FillRule::Winding, tiny_skia::Transform::identity(), None);
    }
    Some(from_pixmap(&pm))
}

/// Rotate (`IWS:236-253`): about the centre, onto the rotated bounding box.
pub fn rotate(src: &Bitmap, angle: f32) -> Bitmap {
    let angle = angle % 360.0;
    if angle.abs() < 0.01 {
        return src.clone();
    }
    let r = (angle as f64).to_radians();
    let (sin, cos) = (r.sin().abs(), r.cos().abs());
    let (sw, sh) = (src.width() as f64, src.height() as f64);
    let w = ((sw * cos + sh * sin).ceil() as u32).max(1);
    let h = ((sw * sin + sh * cos).ceil() as u32).max(1);
    let (Some(s), Some(mut out)) = (to_pixmap(src), tiny_skia::Pixmap::new(w, h)) else { return src.clone() };
    let t = tiny_skia::Transform::from_translate(w as f32 / 2.0, h as f32 / 2.0).pre_rotate(angle).pre_translate(-(sw as f32) / 2.0, -(sh as f32) / 2.0);
    let paint = tiny_skia::PixmapPaint { quality: tiny_skia::FilterQuality::Bicubic, ..Default::default() };
    out.draw_pixmap(0, 0, s.as_ref(), &paint, t, None);
    from_pixmap(&out)
}

fn to_pixmap(b: &Bitmap) -> Option<tiny_skia::Pixmap> {
    let mut data = Vec::with_capacity(b.bgra().len());
    for p in b.bgra().chunks_exact(4) {
        let a = p[3] as u32;
        let m = |c: u8| ((c as u32 * a + 127) / 255) as u8;
        data.extend_from_slice(&[m(p[2]), m(p[1]), m(p[0]), p[3]]);
    }
    tiny_skia::Pixmap::from_vec(data, tiny_skia::IntSize::from_wh(b.width(), b.height())?)
}

fn from_pixmap(pm: &tiny_skia::Pixmap) -> Bitmap {
    let mut data = Vec::with_capacity(pm.data().len());
    for p in pm.data().chunks_exact(4) {
        let a = p[3] as u32;
        let u = |c: u8| (c as u32 * 255 + a / 2).checked_div(a).map_or(0, |v| v.min(255) as u8);
        data.extend_from_slice(&[u(p[2]), u(p[1]), u(p[0]), p[3]]);
    }
    Bitmap::from_bgra(pm.width(), pm.height(), data).unwrap_or_else(|| Bitmap::new(0, 0))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn system_font() -> Option<Vec<u8>> {
        std::fs::read(r"C:\Windows\Fonts\segoeui.ttf").ok()
    }

    #[test]
    fn positions_follow_sharex() {
        assert_eq!(location(100, 50, 20, 10, Position::TopLeft, 5), (5, 5));
        assert_eq!(location(100, 50, 20, 10, Position::Center, 5), (40, 20));
        assert_eq!(location(100, 50, 20, 10, Position::BottomRight, 5), (75, 35));
        assert_eq!(location(100, 50, 20, 10, Position::MiddleRight, 0), (80, 20));
        // Larger than the canvas: C# truncates towards zero.
        assert_eq!(location(10, 10, 13, 13, Position::Center, 0), (-1, -1));
    }

    #[test]
    fn rotation_grows_to_the_bounding_box() {
        let src = Bitmap::filled(40, 10, [0, 0, 255, 255]);
        assert_eq!(rotate(&src, 0.0), src);
        assert_eq!(rotate(&src, 360.0), src);
        // cos 90 is 6e-17 in doubles, so the width rounds up to 11, as in ShareX.
        let r = rotate(&src, 90.0);
        assert_eq!((r.width(), r.height()), (11, 40));
        assert_eq!(r.pixel(5, 20), [0, 0, 255, 255]);
        let r = rotate(&src, 45.0);
        assert_eq!((r.width(), r.height()), (36, 36));
        assert_eq!(r.pixel(0, 0)[3], 0);
    }

    #[test]
    fn image_watermarks_scale_and_fade() {
        let src = Bitmap::filled(200, 100, [0, 0, 0, 255]);
        let mark = Bitmap::filled(50, 50, [255, 255, 255, 255]);
        let o = Options { kind: Kind::Image, opacity: 100, image_scale: 50, margin: 0, position: Position::TopLeft, ..Default::default() };
        let out = apply(&src, Some(&mark), &o, &[]);
        // 50% of 100 high: 50 x 50 at the top left.
        assert_eq!(out.pixel(10, 10), [255, 255, 255, 255]);
        assert_eq!(out.pixel(60, 10), [0, 0, 0, 255]);
        let half = apply(&src, Some(&mark), &Options { opacity: 50, ..o }, &[]);
        assert!((half.pixel(10, 10)[0] as i32 - 128).abs() <= 2);
        // No image: unchanged.
        assert_eq!(apply(&src, None, &Options { kind: Kind::Image, ..Default::default() }, &[]), src);
    }

    #[test]
    fn text_watermarks_draw_in_the_corner() {
        let Some(font) = system_font() else { return };
        let src = Bitmap::filled(400, 200, [0, 0, 0, 255]);
        let o = Options { opacity: 100, ..Default::default() };
        let out = apply(&src, None, &o, &[&font]);
        // Something white-ish near the bottom right, nothing at the top left.
        let lit = |x0: u32, y0: u32, x1: u32, y1: u32| (y0..y1).flat_map(|y| (x0..x1).map(move |x| (x, y))).filter(|&(x, y)| out.pixel(x, y)[0] > 128).count();
        assert!(lit(150, 100, 380, 180) > 200);
        assert_eq!(lit(0, 0, 100, 60), 0);
        assert!(measure("Watermark", &[&font], 48.0) > 150.0);
        // Two lines are taller than one.
        let one = text_mark(&o, &[&font]).unwrap();
        let two = text_mark(&Options { text: "a\r\nb".into(), ..o.clone() }, &[&font]).unwrap();
        assert!(two.height() > one.height() + 40);
        assert!(text_mark(&Options { text: "  ".into(), ..o }, &[&font]).is_none());
    }
}
