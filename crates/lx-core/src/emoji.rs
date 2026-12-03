//! The emoji picker's catalog and the emoji pictures' last steps, as ShareX does them
//! (Presentation/Emoji/EmojiCatalogEntry.cs, WindowsEmojiBitmapRenderer.cs). The glyph itself is
//! drawn by the platform.

use crate::bitmap::Bitmap;
use serde::Deserialize;

#[derive(Clone, Debug, Deserialize)]
pub struct Entry {
    pub name: String,
    pub group: String,
    /// Code points in hex, separated by spaces or dashes ("1f600", "1f44b 1f3fb").
    pub unicode: String,
    #[serde(default)]
    pub keywords: Vec<String>,
}

/// The groups in ShareX's order, then any others alphabetically.
const ORDERED_GROUPS: [&str; 9] = ["Smileys & Emotion", "People & Body", "Animals & Nature", "Food & Drink", "Travel & Places", "Activities", "Objects", "Symbols", "Flags"];

/// The sticker an emoji annotation starts as, and its padding.
pub const STICKER_SIZE: u32 = 160;
pub const STICKER_PADDING: u32 = 14;
/// The picker's tiles.
pub const PREVIEW_SIZE: u32 = 48;
pub const PREVIEW_PADDING: u32 = 6;

pub fn parse_catalog(json: &str) -> Vec<Entry> {
    serde_json::from_str(json.trim_start_matches('\u{feff}')).unwrap_or_default()
}

pub fn groups(catalog: &[Entry]) -> Vec<String> {
    let mut out: Vec<String> = ORDERED_GROUPS.iter().filter(|g| catalog.iter().any(|e| e.group == **g)).map(|g| g.to_string()).collect();
    let mut rest: Vec<String> = catalog.iter().map(|e| e.group.clone()).filter(|g| !out.contains(g)).collect();
    rest.sort();
    rest.dedup();
    out.extend(rest);
    out
}

/// The text to draw.
pub fn glyph(unicode: &str) -> String {
    unicode.split([' ', '-']).filter_map(|p| u32::from_str_radix(p.trim(), 16).ok()).filter_map(char::from_u32).collect()
}

impl Entry {
    /// Lower is better; None when it does not match (EmojiCatalogEntry.GetSearchScore).
    pub fn search_score(&self, search: &str) -> Option<u8> {
        let s = search.trim().to_lowercase();
        if s.is_empty() {
            return None;
        }
        let name = self.name.to_lowercase();
        if name == s {
            return Some(0);
        }
        if name.starts_with(&s) {
            return Some(1);
        }
        if self.keywords.iter().any(|k| k.to_lowercase().starts_with(&s)) {
            return Some(2);
        }
        let index = format!("{} {} {} {} {}", self.name, self.group, self.name, self.group, self.keywords.join(" ")).to_lowercase();
        index.contains(&s).then_some(3)
    }
}

/// The picker's list: a group's emoji, or those of it matching the search, best first.
pub fn query<'a>(catalog: &'a [Entry], group: &str, search: &str) -> Vec<&'a Entry> {
    let in_group = catalog.iter().filter(|e| e.group == group);
    if search.trim().is_empty() {
        return in_group.collect();
    }
    let mut scored: Vec<(u8, &Entry)> = in_group.filter_map(|e| e.search_score(search).map(|s| (s, e))).collect();
    // Stable: equal scores keep the catalog order.
    scored.sort_by_key(|(s, _)| *s);
    scored.into_iter().map(|(_, e)| e).collect()
}

/// The raw drawing's canvas and font size for a square of `size` (2x, 1.32x; at least 64, 24).
pub fn raw_canvas(size: u32) -> (u32, f32) {
    (((size as f32 * 2.0).ceil() as u32).max(64), (size as f32 * 1.32).max(24.0))
}

/// The drawn glyph cut to its visible pixels and fitted, aspect kept, into a `size` square
/// less `padding` on each side, centred, with Catmull-Rom sampling. Premultiplied BGRA.
pub fn square(raw: &Bitmap, size: u32, padding: u32) -> Option<Bitmap> {
    let (w, h) = (raw.width(), raw.height());
    let (mut x0, mut y0, mut x1, mut y1) = (w, h, 0, 0);
    let mut any = false;
    for y in 0..h {
        for x in 0..w {
            if raw.pixel(x, y)[3] != 0 {
                any = true;
                x0 = x0.min(x);
                y0 = y0.min(y);
                x1 = x1.max(x);
                y1 = y1.max(y);
            }
        }
    }
    if !any {
        return None;
    }
    let src = raw.crop(crate::geom::Rect::new(x0 as i32, y0 as i32, (x1 - x0 + 1) as i32, (y1 - y0 + 1) as i32));
    let avail = (size as f32 - 2.0 * padding as f32).max(1.0);
    let scale = (avail / src.width() as f32).min(avail / src.height() as f32);
    let (dw, dh) = ((src.width() as f32 * scale).max(1.0), (src.height() as f32 * scale).max(1.0));
    let (left, top) = ((size as f32 - dw) / 2.0, (size as f32 - dh) / 2.0);
    let mut out = Bitmap::new(size, size);
    let kernel = |t: f32| {
        // Catmull-Rom (B = 0, C = 1/2).
        let t = t.abs();
        if t < 1.0 {
            1.5 * t * t * t - 2.5 * t * t + 1.0
        } else if t < 2.0 {
            -0.5 * t * t * t + 2.5 * t * t - 4.0 * t + 2.0
        } else {
            0.0
        }
    };
    let (sw, sh) = (src.width() as i32, src.height() as i32);
    for y in 0..size {
        let cy = y as f32 + 0.5;
        if cy < top || cy > top + dh {
            continue;
        }
        let v = (cy - top) / scale - 0.5;
        let vy = v.floor() as i32;
        let wy: [f32; 4] = std::array::from_fn(|k| kernel(v - (vy - 1 + k as i32) as f32));
        for x in 0..size {
            let cx = x as f32 + 0.5;
            if cx < left || cx > left + dw {
                continue;
            }
            let u = (cx - left) / scale - 0.5;
            let ux = u.floor() as i32;
            let wx: [f32; 4] = std::array::from_fn(|k| kernel(u - (ux - 1 + k as i32) as f32));
            let mut acc = [0.0f32; 4];
            for (j, wyj) in wy.iter().enumerate() {
                let sy = (vy - 1 + j as i32).clamp(0, sh - 1) as u32;
                for (i, wxi) in wx.iter().enumerate() {
                    let sx = (ux - 1 + i as i32).clamp(0, sw - 1) as u32;
                    let p = src.pixel(sx, sy);
                    let wgt = wyj * wxi;
                    for c in 0..4 {
                        acc[c] += p[c] as f32 * wgt;
                    }
                }
            }
            // Premultiplied: no colour above its alpha.
            let a = acc[3].round().clamp(0.0, 255.0);
            let px = [acc[0].round().clamp(0.0, a) as u8, acc[1].round().clamp(0.0, a) as u8, acc[2].round().clamp(0.0, a) as u8, a as u8];
            out.set_pixel(x, y, px);
        }
    }
    Some(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn catalog() -> Vec<Entry> {
        parse_catalog(r#"[{"name":"grinning face","group":"Smileys & Emotion","unicode":"1f600","keywords":["face","grin"]},
            {"name":"face with tears of joy","group":"Smileys & Emotion","unicode":"1f602","keywords":["joy","laugh"]},
            {"name":"waving hand: light skin tone","group":"People & Body","unicode":"1f44b 1f3fb","keywords":["wave"]},
            {"name":"zzz","group":"Zebra","unicode":"1f4a4"}]"#)
    }

    #[test]
    fn groups_come_in_sharex_order_then_the_rest() {
        assert_eq!(groups(&catalog()), vec!["Smileys & Emotion", "People & Body", "Zebra"]);
    }

    #[test]
    fn search_ranks_name_then_keyword_then_anywhere() {
        let c = catalog();
        let names = |q: &str| query(&c, "Smileys & Emotion", q).iter().map(|e| e.name.clone()).collect::<Vec<_>>();
        assert_eq!(names(""), vec!["grinning face", "face with tears of joy"]);
        assert_eq!(names("face"), vec!["face with tears of joy", "grinning face"], "name prefix before keyword");
        assert_eq!(names("joy"), vec!["face with tears of joy"]);
        assert_eq!(names("emotion").len(), 2, "the group name counts");
        assert!(names("rocket").is_empty());
        assert_eq!(glyph("1f44b 1f3fb"), "\u{1F44B}\u{1F3FB}");
        assert_eq!(glyph("0023-fe0f-20e3"), "#\u{FE0F}\u{20E3}");
    }

    #[test]
    fn square_trims_and_centres_with_padding() {
        let mut raw = Bitmap::new(100, 100);
        for y in 10..30 {
            for x in 50..90 {
                raw.set_pixel(x, y, [255, 255, 255, 255]);
            }
        }
        let s = square(&raw, 160, 14).unwrap();
        // 40 x 20 fitted into 132: 132 x 66, centred.
        assert_eq!(s.pixel(80, 80)[3], 255);
        assert_eq!(s.pixel(20, 80)[3], 255);
        assert_eq!(s.pixel(10, 80)[3], 0, "padding");
        assert_eq!(s.pixel(80, 40)[3], 0, "above the fitted glyph");
        assert!(square(&Bitmap::new(10, 10), 48, 6).is_none());
    }
}
