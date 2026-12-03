//! Icons: the ShareX icon set (CC BY 3.0, see res/icons/NOTICE.md), embedded as SVG and
//! rasterised on demand at the exact pixel size each window needs, so they stay sharp at
//! every scale factor. Rasterised textures are cached per interface context.

use egui::{Color32, ColorImage, Context, Rect, TextureHandle, TextureOptions};
use std::collections::HashMap;

include!(concat!(env!("OUT_DIR"), "/icons.rs"));

#[derive(Clone, Default)]
struct Cache(HashMap<(&'static str, u32), Option<TextureHandle>>);

fn source(name: &str) -> Option<(&'static str, &'static [u8])> {
    ICONS.binary_search_by(|(n, _)| (*n).cmp(name)).ok().map(|i| ICONS[i])
}

/// Rasterises an icon to straight RGBA at `px` x `px`.
pub fn rasterize(name: &str, px: u32) -> Option<ColorImage> {
    let (_, svg) = source(name)?;
    let tree = resvg::usvg::Tree::from_data(svg, &resvg::usvg::Options::default()).ok()?;
    let mut pixmap = resvg::tiny_skia::Pixmap::new(px, px)?;
    let size = tree.size();
    let scale = px as f32 / size.width().max(size.height());
    resvg::render(&tree, resvg::tiny_skia::Transform::from_scale(scale, scale), &mut pixmap.as_mut());
    // tiny-skia stores premultiplied RGBA, which is what egui textures expect.
    Some(ColorImage::from_rgba_premultiplied([px as usize, px as usize], pixmap.data()))
}

/// The texture for `name` at `size_pt` points in this context, or None if there is no such icon.
pub fn texture(ctx: &Context, name: &'static str, size_pt: f32) -> Option<TextureHandle> {
    let px = (size_pt * ctx.pixels_per_point()).round().max(1.0) as u32;
    let id = egui::Id::NULL.with("lx-icon-cache");
    if let Some(hit) = ctx.data(|d| d.get_temp::<Cache>(id).and_then(|c| c.0.get(&(name, px)).cloned())) {
        return hit;
    }
    let tex = rasterize(name, px).map(|img| ctx.load_texture(format!("icon-{name}-{px}"), img, TextureOptions::LINEAR));
    ctx.data_mut(|d| {
        d.get_temp_mut_or_default::<Cache>(id).0.insert((name, px), tex.clone());
    });
    tex
}

/// Paints an icon centred in `rect` at `size_pt`. Dimmed icons are drawn at reduced alpha.
pub fn paint(painter: &egui::Painter, name: &'static str, rect: Rect, size_pt: f32, dimmed: bool) {
    if let Some(tex) = texture(painter.ctx(), name, size_pt) {
        let r = Rect::from_center_size(rect.center(), egui::vec2(size_pt, size_pt));
        // Snap to the pixel grid: icons are drawn 1:1 and must not be resampled.
        let ppp = painter.ctx().pixels_per_point();
        let snapped = Rect::from_min_size(egui::pos2((r.min.x * ppp).round() / ppp, (r.min.y * ppp).round() / ppp), r.size());
        let tint = if dimmed { Color32::from_white_alpha(110) } else { Color32::WHITE };
        painter.image(tex.id(), snapped, Rect::from_min_max(egui::pos2(0.0, 0.0), egui::pos2(1.0, 1.0)), tint);
    }
}

#[cfg(test)]
pub fn exists(name: &str) -> bool {
    source(name).is_some()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn icons_are_embedded_sorted_and_render() {
        assert!(ICONS.len() > 500);
        assert!(ICONS.windows(2).all(|w| w[0].0 < w[1].0), "binary search needs sorted names");
        for name in ["camera", "capture-region", "after-capture-tasks", "workflows", "settings", "history"] {
            let img = rasterize(name, 20).unwrap_or_else(|| panic!("{name} should render"));
            assert_eq!([img.width(), img.height()], [20, 20]);
            assert!(img.pixels().iter().any(|p| p.a() > 200), "{name} has visible pixels");
        }
        assert!(rasterize("no-such-icon", 16).is_none());
    }
}

#[cfg(test)]
mod sheet {
    /// Writes a contact sheet of named icons for checking by eye:
    /// `LAWYERX_TEST_OUT=dir cargo test -p lawyerx icon_sheet -- --ignored`
    #[test]
    #[ignore = "writes an image for review"]
    fn icon_sheet() {
        let names: Vec<&str> = std::env::var("LAWYERX_ICON_NAMES").ok().map(|v| v.split(',').map(|s| -> &'static str { Box::leak(s.trim().to_string().into_boxed_str()) }).collect()).unwrap_or_else(|| vec!["capture-screen", "capture-region", "window", "monitor", "region", "last-region", "screen-recording", "animated-gif-maker", "scrolling-capture", "text-recognition", "auto-capture", "upload", "file-upload", "upload-clipboard", "workflows", "wrench", "after-capture-tasks", "after-upload-tasks", "destinations", "settings", "keyboard", "screenshots-folder", "history", "image-history", "bug", "heart", "info", "image-editor", "pin", "screen-color-picker", "ruler", "qr-code", "clipboard-copy", "save", "folder-open", "trash", "camera", "exit"]);
        let px = 32u32;
        let cols = 8;
        let rows = names.len().div_ceil(cols);
        let (w, h) = (cols as u32 * (px + 16), rows as u32 * (px + 16));
        let mut out = lx_core::Bitmap::filled(w, h, [0x2b, 0x2b, 0x2b, 255]);
        for (i, n) in names.iter().enumerate() {
            let Some(img) = super::rasterize(n, px) else { panic!("missing {n}") };
            let (x0, y0) = ((i % cols) as u32 * (px + 16) + 8, (i / cols) as u32 * (px + 16) + 8);
            for (j, p) in img.pixels().iter().enumerate() {
                let (x, y) = (x0 + j as u32 % px, y0 + j as u32 / px);
                let a = p.a() as u32;
                let bg = out.pixel(x, y);
                // premultiplied over
                let mix = |c: u8, b: u8| (c as u32 + b as u32 * (255 - a) / 255).min(255) as u8;
                out.set_pixel(x, y, [mix(p.b(), bg[0]), mix(p.g(), bg[1]), mix(p.r(), bg[2]), 255]);
            }
        }
        if let Some(dir) = std::env::var_os("LAWYERX_TEST_OUT") {
            std::fs::write(std::path::Path::new(&dir).join("icon-sheet.png"), lx_core::encode::png_bytes(&out, lx_core::encode::PngEffort::Fast).unwrap()).unwrap();
        }
    }
}
