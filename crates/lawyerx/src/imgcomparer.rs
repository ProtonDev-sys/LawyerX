//! ShareX's Image comparer (ShareX.Tools/Tools/ImageComparer): two images shown with a
//! draggable divider, or as a black and white map of the pixels that differ, with the share
//! of matching pixels. Spec: docs/port/image-tools-spec.md section 8.

use crate::editor::Gpu;
use crate::sx::Sx;
use crate::toolwin::{self as tw, Pick, ToolRequest, CONTROL_H};
use egui::{pos2, vec2, Align2, Color32, Rect, TextureId};
use lx_core::imagetools::compare::{self, Comparison};
use lx_core::imagetools::{draw, fit_long_side, Sampling};
use lx_core::Bitmap;
use std::path::PathBuf;

/// Previews are at most this long on either side (`CPVM:43`).
const MAX_PREVIEW: u32 = 2048;

#[derive(Default)]
pub struct ComparerWin {
    pub paths: [Option<PathBuf>; 2],
    images: [Option<Bitmap>; 2],
    pub diff_view: bool,
    pub result: Option<Comparison>,
    /// Divider position, 0..1 (`SLD`: 0.5).
    pub divider: Option<f32>,
    textures: [Option<(TextureId, (u32, u32))>; 3],
    /// Textures still to make (image 1, image 2, diff).
    upload: [bool; 3],
    status: String,
    requests: Vec<ToolRequest>,
}

/// `v` (0 or more) in hundredths as .NET's "0.##" rounds it: to 15 significant digits first,
/// then half away from zero in decimal.
fn hundredths(v: f64) -> u128 {
    let e = format!("{:.14e}", v.max(0.0));
    let Some((mantissa, exp)) = e.split_once('e') else { return 0 };
    let digits: u128 = mantissa.replace('.', "").parse().unwrap_or(0);
    let shift = exp.parse::<i32>().unwrap_or(0) - 14 + 2;
    if shift >= 0 {
        digits * 10u128.pow(shift as u32)
    } else {
        let d = 10u128.pow((-shift) as u32);
        (digits + d / 2) / d
    }
}

/// "Similarity: {0:0.##}%" (`CPVM:217`).
pub fn similarity_text(c: Option<&Comparison>) -> String {
    match c {
        None => "Similarity: -".into(),
        Some(c) => {
            let h = hundredths(c.similarity());
            let s = format!("{}.{:02}", h / 100, h % 100);
            let s = s.trim_end_matches('0').trim_end_matches('.');
            format!("Similarity: {s}%")
        }
    }
}

impl ComparerWin {
    /// SelectImageAsync then UpdateComparison (`CPVM:142-225`).
    pub fn picked(&mut self, slot: u8, paths: Vec<PathBuf>) {
        let Some(p) = paths.into_iter().next() else { return };
        let i = (slot as usize).min(1);
        match tw::load(&p) {
            Some(b) => {
                self.images[i] = Some(b);
                self.paths[i] = Some(p);
                self.upload[i] = true;
            }
            None => {
                self.status = "The selected file could not be loaded as an image.".into();
                return;
            }
        }
        self.result = match (&self.images[0], &self.images[1]) {
            (Some(a), Some(b)) => Some(compare::compare(a, b, MAX_PREVIEW)),
            _ => None,
        };
        self.upload[2] = true;
        self.status = match &self.result {
            Some(c) => format!("{} of {} pixels match.", c.matching, c.total),
            None => "Select two images to compare.".into(),
        };
    }

    pub fn show(&mut self, ui: &mut egui::Ui, gpu: &mut Gpu, dark: bool) -> Vec<ToolRequest> {
        let sx = Sx::of(dark);
        for i in 0..3 {
            if std::mem::take(&mut self.upload[i]) {
                let b = match i {
                    2 => self.result.as_ref().map(|c| c.diff.clone()),
                    _ => self.images[i].as_ref().map(|b| {
                        let (w, h) = fit_long_side(b.width(), b.height(), MAX_PREVIEW);
                        if (w, h) == (b.width(), b.height()) { b.clone() } else { draw::scaled(b, w, h, Sampling::Linear) }
                    }),
                };
                tw::replace_texture(gpu, &mut self.textures[i], b.as_ref());
            }
        }
        let full = ui.max_rect();
        ui.painter().rect_filled(full, 0.0, sx.bg_main);
        let inner = full.shrink(16.0);

        // Image 1 and Image 2 (`CP.axaml:37-67`).
        let ph = 1.0 + 12.0 + CONTROL_H + 12.0 + 1.0;
        let half = (inner.width() - 12.0) / 2.0;
        for i in 0..2 {
            let r = Rect::from_min_size(pos2(inner.min.x + i as f32 * (half + 12.0), inner.min.y), vec2(half, ph));
            tw::panel(ui.painter(), r, &sx);
            let c = r.shrink(13.0);
            let title = format!("Image {}", i + 1);
            let f = crate::theme::semibold(16.0);
            let tw_ = tw::text_w(ui, &title, &f);
            ui.painter().text(pos2(c.min.x, c.center().y), Align2::LEFT_CENTER, &title, f, sx.text);
            let bw = tw::button_w(ui, None, "Choose...");
            let br = tw::right_of(c.max.x, c.center().y, bw, CONTROL_H);
            let path = self.paths[i].as_ref().map(|p| p.to_string_lossy().into_owned()).unwrap_or_else(|| "No image selected".into());
            tw::path_text(ui.painter(), Rect::from_min_max(pos2(c.min.x + tw_ + 12.0, c.min.y), pos2(br.min.x - 12.0, c.max.y)), &path, &sx);
            if tw::button(ui, &sx, br, ui.scope_id().with(("cp-choose", i)), None, "Choose...", true).clicked() {
                let title = if i == 0 { "Select Image 1" } else { "Select Image 2" };
                self.requests.push(ToolRequest::Pick { slot: i as u8, pick: Pick::Images { title, many: false } });
            }
        }

        // The comparison (`CP.axaml:69-110`).
        let body = Rect::from_min_max(pos2(inner.min.x, inner.min.y + ph + 12.0), inner.max);
        tw::panel(ui.painter(), body, &sx);
        let header = Rect::from_min_size(body.min, vec2(body.width(), 12.0 + 32.0 + 12.0));
        let p = ui.painter();
        p.rect_filled(header.shrink(1.0), egui::CornerRadius { nw: 3, ne: 3, sw: 0, se: 0 }, sx.bg_toolbar);
        p.hline(header.x_range(), header.max.y - 0.5, egui::Stroke::new(1.0, sx.border));
        let mut x = header.min.x + 16.0;
        for (diff, text) in [(false, "Slider"), (true, "Diff View")] {
            let (clicked, w) = tw::radio(ui, &sx, pos2(x, header.center().y), ui.scope_id().with(("cp-mode", diff)), text, self.diff_view == diff, tw::font(true), true);
            if clicked {
                self.diff_view = diff;
            }
            x += w + 16.0;
        }
        // White in both themes, green at 100 % (`CPVM:218-220`).
        let full_match = self.result.as_ref().is_some_and(|c| (c.similarity() - 100.0).abs() < 0.0001);
        ui.painter().text(pos2(header.max.x - 16.0, header.center().y), Align2::RIGHT_CENTER, similarity_text(self.result.as_ref()), crate::theme::semibold(16.0), if full_match { Color32::from_rgb(16, 185, 129) } else { Color32::WHITE });
        let area = Rect::from_min_max(pos2(body.min.x + 1.0, header.max.y), pos2(body.max.x - 1.0, body.max.y - 1.0));
        if self.result.is_none() {
            ui.painter().text(area.center(), Align2::CENTER_CENTER, "Select Image 1 and Image 2 to show the comparison preview.", crate::theme::ui(16.0), sx.text_secondary);
        } else if self.diff_view {
            if let Some((tex, size)) = self.textures[2] {
                let r = tw::image_bounds(area.shrink(12.0), size, false);
                ui.painter().with_clip_rect(area).image(tex, r, Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0)), Color32::WHITE);
            }
        } else {
            let pos = tw::comparison(ui, area.shrink(12.0), ui.scope_id().with("cp-slider"), self.textures[0], self.textures[1], self.divider.unwrap_or(0.5), false);
            self.divider = Some(pos);
        }
        let _ = &self.status;
        std::mem::take(&mut self.requests)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn similarity_reads_as_sharex() {
        assert_eq!(similarity_text(None), "Similarity: -");
        let c = |m, t| Comparison { diff: Bitmap::new(1, 1), matching: m, total: t };
        assert_eq!(similarity_text(Some(&c(1, 1))), "Similarity: 100%");
        assert_eq!(similarity_text(Some(&c(1, 2))), "Similarity: 50%");
        assert_eq!(similarity_text(Some(&c(1, 3))), "Similarity: 33.33%");
        assert_eq!(similarity_text(Some(&c(199, 200))), "Similarity: 99.5%");
        assert_eq!(similarity_text(Some(&c(2469, 20000))), "Similarity: 12.35%", "12.345 rounds up as in .NET");
    }

    #[test]
    fn two_images_are_compared() {
        let dir = std::env::temp_dir().join(format!("lawyerx-test-compare-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let a = dir.join("a.png");
        let b = dir.join("b.png");
        std::fs::write(&a, lx_core::encode::png_bytes(&Bitmap::filled(10, 10, [1, 2, 3, 255]), lx_core::encode::PngEffort::Fast).unwrap()).unwrap();
        let mut other = Bitmap::filled(10, 10, [1, 2, 3, 255]);
        other.set_pixel(0, 0, [0, 0, 0, 255]);
        std::fs::write(&b, lx_core::encode::png_bytes(&other, lx_core::encode::PngEffort::Fast).unwrap()).unwrap();
        let mut w = ComparerWin::default();
        w.picked(0, vec![a]);
        assert!(w.result.is_none());
        w.picked(1, vec![b]);
        let r = w.result.as_ref().unwrap();
        assert_eq!((r.matching, r.total), (99, 100));
        assert_eq!(w.status, "99 of 100 pixels match.");
        let _ = std::fs::remove_dir_all(&dir);
    }
}
