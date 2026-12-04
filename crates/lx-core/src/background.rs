//! ShareX's image editor Background panel (BackgroundSettingsPanel, MainViewModel.CanvasSettings):
//! the image as a card on a background, with a margin, an optional output ratio, a padding
//! ring in the image's corner colour (optionally replacing a uniform border, "smart
//! padding"), rounded corners and a drop shadow.

use crate::bitmap::Bitmap;
use crate::geom::Rect;

#[derive(Clone, Debug, PartialEq)]
pub enum Fill {
    /// Linear, top-left to bottom-right (RGBA).
    Gradient([u8; 4], [u8; 4]),
    Color([u8; 4]),
    Transparent,
    /// Covers the whole output (UniformToFill), premultiplied.
    Image(std::sync::Arc<Bitmap>),
}

#[derive(Clone, Debug, PartialEq)]
pub struct Background {
    pub margin: u32,
    pub padding: u32,
    pub smart_padding: bool,
    pub radius: u32,
    pub shadow: u32,
    /// Width : height of the output, or None (Auto).
    pub ratio: Option<(u32, u32)>,
    pub fill: Fill,
}

/// The 3 x 3 Ratio buttons, in order.
pub const RATIOS: [(&str, Option<(u32, u32)>); 9] = [
    ("Auto", None),
    ("1:1", Some((1, 1))),
    ("4:3", Some((4, 3))),
    ("3:2", Some((3, 2))),
    ("16:9", Some((16, 9))),
    ("5:3", Some((5, 3))),
    ("9:16", Some((9, 16))),
    ("3:4", Some((3, 4))),
    ("2:3", Some((2, 3))),
];

/// The 60 gradient presets (MainViewModel.CanvasSettings 389-448): name, start, end.
pub const GRADIENTS: [(&str, u32, u32); 60] = [
    ("Sunset Glow", 0xFF7E5F, 0xFEB47B), ("Ocean Breeze", 0x2193B0, 0x6DD5ED), ("Skyline", 0x00C6FF, 0x0072FF),
    ("Peach Bloom", 0xED4264, 0xFFEDBC), ("Mint Fresh", 0x11998E, 0x38EF7D), ("Royal Blue", 0x396AFC, 0x2948FF),
    ("Warm Flame", 0xFF9A9E, 0xFAD0C4), ("Coral Candy", 0xFF9966, 0xFF5E62), ("Mango", 0xFFE259, 0xFFA751),
    ("Violet Dream", 0x4776E6, 0x8E54E9), ("Ruby Fire", 0xDD2476, 0xFF512F), ("Aqua Marine", 0x1A2980, 0x26D0CE),
    ("Instagram", 0x833AB4, 0xFD1D1D), ("Aurora Green", 0x00F260, 0x0575E6), ("Citrus Pop", 0xF7971E, 0xFFD200),
    ("Arctic Sky", 0x74EBD5, 0x9FACE6), ("Cherry Rush", 0xEB3349, 0xF45C43), ("Lavender Sky", 0xE0C3FC, 0x8EC5FC),
    ("Midnight City", 0x232526, 0x414345), ("Deep Space", 0x000428, 0x004E92), ("Lagoon", 0x43C6AC, 0x191654),
    ("Rose Gold", 0xEECDA3, 0xEF629F), ("Emerald Water", 0x348F50, 0x56B4D3), ("Lemon Lime", 0x56AB2F, 0xA8E063),
    ("Pink Haze", 0xEC008C, 0xFC6767), ("Slate", 0xBDC3C7, 0x2C3E50), ("Carbon Steel", 0x485563, 0x29323C),
    ("Purple Bliss", 0x8E2DE2, 0x4A00E0), ("Ember", 0xCB2D3E, 0xEF473A), ("Soft Lilac", 0xC471F5, 0xFA71CD),
    ("Blue Hour", 0x355C7D, 0x6C5B7B), ("Golden Hour", 0xF3904F, 0xFFD194), ("Watermelon", 0xFF5F6D, 0xFFC371),
    ("Sea Foam", 0x4CB8C4, 0x3CD3AD), ("Twilight Plum", 0x41295A, 0x2F0743), ("Candy Grape", 0xB24592, 0xF15F79),
    ("Fresh Mint", 0x76B852, 0x8DC26F), ("Polar Night", 0x283048, 0x859398), ("Tropical Sun", 0xF6D365, 0xFDA085),
    ("Blue Raspberry", 0x00B4DB, 0x0083B0), ("Rosewater", 0xE55D87, 0x5FC3E4), ("Copper Glow", 0xB79891, 0x94716B),
    ("Aurora Violet", 0x654EA3, 0xEAAFC8), ("Apple Mint", 0x5A3F37, 0x2C7744), ("Sunrise Peach", 0xF857A6, 0xFF5858),
    ("Iceberg", 0xC9FFBF, 0xFFAFBD), ("Nightfall", 0x141E30, 0x243B55), ("Electric Cyan", 0x0575E6, 0x00F260),
    ("Velvet Rose", 0xDA4453, 0x89216B), ("Desert Sand", 0xBA8B02, 0x181818), ("Cosmic Fusion", 0xFF00CC, 0x333399),
    ("Deep Ocean", 0x360033, 0x0B8793), ("Northern Lights", 0x43E97B, 0x38F9D7), ("Neon Glow", 0x4FACFE, 0x00F2FE),
    ("Burning Orange", 0xFF416C, 0xFF4B2B), ("Mystic Purple", 0x9D50BB, 0x6E48AA), ("Golden Sunset", 0xF12711, 0xF5AF19),
    ("Midnight Dark", 0x2C3E50, 0x3498DB), ("Cool Sky", 0x2980B9, 0x6DD5FA), ("Purple Love", 0xCC2B5E, 0x753A88),
];

pub fn rgb(c: u32) -> [u8; 4] {
    [(c >> 16) as u8, (c >> 8) as u8, c as u8, 255]
}

/// Where everything goes, in output pixels.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Layout {
    pub out_w: u32,
    pub out_h: u32,
    /// The part of the image shown (smart padding cuts a uniform border away).
    pub shown: Rect,
    /// Where the shown part lands.
    pub image_at: (i32, i32),
    /// The image plus the padding ring.
    pub card: Rect,
}

/// The bounding box of the pixels that differ from the top-left one by more than 30 in any
/// channel, or None when there is no uniform border to cut (MainViewModel.CanvasSettings 268-284).
pub fn smart_insets(img: &Bitmap) -> Option<Rect> {
    let (w, h) = (img.width(), img.height());
    if w == 0 || h == 0 {
        return None;
    }
    let c = img.pixel(0, 0);
    let differs = |p: [u8; 4]| (0..4).any(|k| (p[k] as i32 - c[k] as i32).abs() > 30);
    let (mut x0, mut y0, mut x1, mut y1) = (w, h, 0, 0);
    let mut any = false;
    for y in 0..h {
        let row = img.row(y);
        for x in 0..w {
            let i = x as usize * 4;
            if differs([row[i], row[i + 1], row[i + 2], row[i + 3]]) {
                any = true;
                x0 = x0.min(x);
                x1 = x1.max(x);
                y0 = y0.min(y);
                y1 = y1.max(y);
            }
        }
    }
    if !any {
        return None;
    }
    let r = Rect::new(x0 as i32, y0 as i32, (x1 - x0 + 1) as i32, (y1 - y0 + 1) as i32);
    ((r.w as u32) < w || (r.h as u32) < h).then_some(r)
}

/// The layout for an image of `w` x `h`; `insets` is the smart padding cut (when on).
pub fn layout(w: u32, h: u32, insets: Option<Rect>, o: &Background) -> Layout {
    let shown = insets.unwrap_or(Rect::new(0, 0, w as i32, h as i32));
    let (cw, ch) = (shown.w as u32 + 2 * o.padding, shown.h as u32 + 2 * o.padding);
    let (mut ow, mut oh) = (cw + 2 * o.margin, ch + 2 * o.margin);
    // The ratio adds space on two sides.
    let (mut ex, mut ey) = (0u32, 0u32);
    if let Some((rw, rh)) = o.ratio {
        let want = rw as f64 / rh as f64;
        if (ow as f64 / oh as f64) < want {
            ex = (((oh as f64 * want) - ow as f64) / 2.0).round().max(0.0) as u32;
        } else {
            ey = (((ow as f64 / want) - oh as f64) / 2.0).round().max(0.0) as u32;
        }
        ow += 2 * ex;
        oh += 2 * ey;
    }
    let card = Rect::new((o.margin + ex) as i32, (o.margin + ey) as i32, cw as i32, ch as i32);
    Layout { out_w: ow, out_h: oh, shown, image_at: (card.x + o.padding as i32, card.y + o.padding as i32), card }
}

/// How much of pixel (x, y) is inside the rounded rectangle `r` with radius `rad`.
pub fn coverage(x: f32, y: f32, r: Rect, rad: f32) -> f32 {
    let (l, t, rr, b) = (r.x as f32, r.y as f32, r.right() as f32, r.bottom() as f32);
    let inside = |v: f32, lo: f32, hi: f32| (v - lo + 0.5).clamp(0.0, 1.0).min((hi - v + 0.5).clamp(0.0, 1.0));
    let (fx, fy) = (x + 0.5, y + 0.5);
    let rad = rad.min((rr - l) / 2.0).min((b - t) / 2.0).max(0.0);
    if rad > 0.0 {
        let cx = fx.clamp(l + rad, rr - rad);
        let cy = fy.clamp(t + rad, b - rad);
        if cx != fx && cy != fy {
            let d = ((fx - cx).powi(2) + (fy - cy).powi(2)).sqrt();
            return (rad - d + 0.5).clamp(0.0, 1.0);
        }
    }
    // At pixel centres: the first and last rows and columns are fully inside.
    inside(fx, l, rr).min(inside(fy, t, b))
}

fn blur_mask(mask: &mut [f32], w: usize, h: usize, sigma: f32) {
    if sigma < 0.5 {
        return;
    }
    let r = (((4.0 * sigma * sigma + 1.0).sqrt() - 1.0) / 2.0).round().max(1.0) as usize;
    let mut tmp = vec![0.0f32; mask.len()];
    for _ in 0..3 {
        for y in 0..h {
            let row = &mask[y * w..(y + 1) * w];
            let mut acc: f32 = (0..=r).map(|k| row[k.min(w - 1)]).sum::<f32>() + row[0] * r as f32;
            for x in 0..w {
                tmp[y * w + x] = acc / (2 * r + 1) as f32;
                acc += row[(x + r + 1).min(w - 1)] - row[x.saturating_sub(r)];
            }
        }
        for x in 0..w {
            let mut acc: f32 = (0..=r).map(|k| tmp[k.min(h - 1) * w + x]).sum::<f32>() + tmp[x] * r as f32;
            for y in 0..h {
                mask[y * w + x] = acc / (2 * r + 1) as f32;
                acc += tmp[(y + r + 1).min(h - 1) * w + x] - tmp[y.saturating_sub(r) * w + x];
            }
        }
    }
}

/// The finished picture: `img` (straight alpha, annotations included) on its background.
/// Straight alpha out.
pub fn compose(img: &Bitmap, insets: Option<Rect>, o: &Background) -> Bitmap {
    let l = layout(img.width(), img.height(), insets, o);
    let (ow, oh) = (l.out_w as usize, l.out_h as usize);
    // Premultiplied float accumulation.
    let mut px = vec![[0.0f32; 4]; ow * oh];
    let over = |d: &mut [f32; 4], s: [f32; 4]| {
        for k in 0..4 {
            d[k] = s[k] + d[k] * (1.0 - s[3]);
        }
    };
    // Background.
    match &o.fill {
        Fill::Transparent => {}
        Fill::Color(c) => {
            let a = c[3] as f32 / 255.0;
            let s = [c[0] as f32 / 255.0 * a, c[1] as f32 / 255.0 * a, c[2] as f32 / 255.0 * a, a];
            px.iter_mut().for_each(|p| *p = s);
        }
        Fill::Gradient(c0, c1) => {
            let (w, h) = (ow as f32, oh as f32);
            let d2 = w * w + h * h;
            for y in 0..oh {
                for x in 0..ow {
                    let t = ((x as f32 + 0.5) * w + (y as f32 + 0.5) * h) / d2;
                    let mix = |k: usize| (c0[k] as f32 * (1.0 - t) + c1[k] as f32 * t) / 255.0;
                    let a = mix(3);
                    px[y * ow + x] = [mix(0) * a, mix(1) * a, mix(2) * a, a];
                }
            }
        }
        Fill::Image(b) => {
            // UniformToFill, centred; the picture is premultiplied BGRA.
            let s = (ow as f32 / b.width() as f32).max(oh as f32 / b.height() as f32);
            let (dx, dy) = ((ow as f32 - b.width() as f32 * s) / 2.0, (oh as f32 - b.height() as f32 * s) / 2.0);
            for y in 0..oh {
                for x in 0..ow {
                    let sx = (((x as f32 + 0.5 - dx) / s) as i32).clamp(0, b.width() as i32 - 1) as u32;
                    let sy = (((y as f32 + 0.5 - dy) / s) as i32).clamp(0, b.height() as i32 - 1) as u32;
                    let p = b.pixel(sx, sy);
                    px[y * ow + x] = [p[2] as f32 / 255.0, p[1] as f32 / 255.0, p[0] as f32 / 255.0, p[3] as f32 / 255.0];
                }
            }
        }
    }
    let rad = o.radius as f32;
    // The shadow: the card's shape blurred (sigma = radius / 2), 10 lower, #50000000.
    if o.shadow > 0 {
        let mut mask = vec![0.0f32; ow * oh];
        for y in 0..oh {
            for x in 0..ow {
                mask[y * ow + x] = coverage(x as f32, y as f32 - 10.0, l.card, rad);
            }
        }
        blur_mask(&mut mask, ow, oh, o.shadow as f32 / 2.0);
        for (p, m) in px.iter_mut().zip(&mask) {
            over(p, [0.0, 0.0, 0.0, m * 80.0 / 255.0]);
        }
    }
    // The padding ring in the image's top-left colour.
    let c = img.pixel(0, 0);
    if o.padding > 0 {
        let a = c[3] as f32 / 255.0;
        let ring = [c[2] as f32 / 255.0 * a, c[1] as f32 / 255.0 * a, c[0] as f32 / 255.0 * a, a];
        for y in l.card.y.max(0) as usize..(l.card.bottom() as usize).min(oh) {
            for x in l.card.x.max(0) as usize..(l.card.right() as usize).min(ow) {
                let k = coverage(x as f32, y as f32, l.card, rad);
                if k > 0.0 {
                    over(&mut px[y * ow + x], ring.map(|v| v * k));
                }
            }
        }
    }
    // The image, its corners rounded inside the ring.
    let inner = Rect::new(l.image_at.0, l.image_at.1, l.shown.w, l.shown.h);
    let irad = (rad - o.padding as f32).max(if o.padding == 0 { rad } else { 0.0 });
    for y in 0..l.shown.h {
        for x in 0..l.shown.w {
            let (dx, dy) = ((inner.x + x) as usize, (inner.y + y) as usize);
            if dx >= ow || dy >= oh {
                continue;
            }
            let k = coverage(dx as f32, dy as f32, inner, irad);
            if k <= 0.0 {
                continue;
            }
            let p = img.pixel((l.shown.x + x) as u32, (l.shown.y + y) as u32);
            let a = p[3] as f32 / 255.0 * k;
            over(&mut px[dy * ow + dx], [p[2] as f32 / 255.0 * a, p[1] as f32 / 255.0 * a, p[0] as f32 / 255.0 * a, a]);
        }
    }
    let mut out = Bitmap::new(ow as u32, oh as u32);
    for (i, p) in px.iter().enumerate() {
        let a = p[3].clamp(0.0, 1.0);
        let un = |v: f32| if a > 0.0 { ((v / a).clamp(0.0, 1.0) * 255.0).round() as u8 } else { 0 };
        out.bgra_mut()[i * 4..i * 4 + 4].copy_from_slice(&[un(p[2]), un(p[1]), un(p[0]), (a * 255.0).round() as u8]);
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn opts() -> Background {
        Background { margin: 80, padding: 40, smart_padding: false, radius: 20, shadow: 30, ratio: None, fill: Fill::Color([0x22, 0x22, 0x22, 255]) }
    }

    #[test]
    fn layout_margin_padding_and_ratio() {
        let l = layout(400, 300, None, &opts());
        assert_eq!((l.out_w, l.out_h), (400 + 80 + 160, 300 + 80 + 160));
        assert_eq!(l.image_at, (120, 120));
        let l = layout(400, 300, None, &Background { ratio: Some((16, 9)), ..opts() });
        assert!((l.out_w as f32 / l.out_h as f32 - 16.0 / 9.0).abs() < 0.01);
        assert_eq!(l.out_h, 540, "wider: space added left and right");
    }

    #[test]
    fn smart_padding_finds_the_content_inside_a_uniform_border() {
        let mut b = Bitmap::filled(100, 80, [255, 255, 255, 255]);
        for y in 20..50 {
            for x in 10..70 {
                b.set_pixel(x, y, [0, 0, 0, 255]);
            }
        }
        assert_eq!(smart_insets(&b), Some(Rect::new(10, 20, 60, 30)));
        assert_eq!(smart_insets(&Bitmap::filled(10, 10, [5, 5, 5, 255])), None);
    }

    #[test]
    fn compose_puts_the_card_on_the_background() {
        let img = Bitmap::filled(200, 100, [10, 20, 30, 255]);
        let out = compose(&img, None, &opts());
        assert_eq!((out.width(), out.height()), (440, 340));
        assert_eq!(out.pixel(220, 170), [10, 20, 30, 255], "the image");
        assert_eq!(out.pixel(2, 2), [0x22, 0x22, 0x22, 255], "the background");
        assert_eq!(out.pixel(100, 170), [10, 20, 30, 255], "the ring is the corner colour");
        let shadow = out.pixel(220, 345 - 80 - 10);
        assert!(shadow[0] < 0x22, "darker below the card: {shadow:?}");
        let clear = compose(&img, None, &Background { fill: Fill::Transparent, shadow: 0, ..opts() });
        assert_eq!(clear.pixel(2, 2)[3], 0);
        // The image's own edge pixels are whole, not half see-through.
        let bare = compose(&img, None, &Background { padding: 0, radius: 0, shadow: 0, fill: Fill::Transparent, ..opts() });
        for (x, y) in [(80, 80), (279, 80), (80, 179), (279, 179)] {
            assert_eq!(bare.pixel(x, y), [10, 20, 30, 255], "({x}, {y})");
        }
        assert_eq!(bare.pixel(79, 80)[3], 0);
        assert_eq!(bare.pixel(280, 80)[3], 0);
    }
}
