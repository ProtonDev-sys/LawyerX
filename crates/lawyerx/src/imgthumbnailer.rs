//! ShareX's Image thumbnailer (ShareX.Tools/Tools/ImageThumbnailer): a centred, cropped
//! thumbnail of each image, on white, saved as JPEG under a file name template. Spec:
//! docs/port/image-tools-spec.md section 5.

use crate::sx::Sx;
use crate::toolwin::{self as tw, ImageList, Pick, ToolRequest, Worker, CONTROL_H, HEADING_H, LINE_H};
use egui::{pos2, vec2, Align2, Rect};
use lx_core::imagetools::{convert, draw, layout};
use std::path::PathBuf;

pub struct ThumbnailerWin {
    pub list: ImageList,
    pub width: i64,
    pub height: i64,
    pub quality: i64,
    pub template: String,
    pub folder: String,
    pub message: String,
    run: Worker<Result<Vec<PathBuf>, String>>,
    requests: Vec<ToolRequest>,
}

impl Default for ThumbnailerWin {
    /// ImageThumbnailerViewModel's defaults (`ITVM:44-57`).
    fn default() -> Self {
        Self { list: ImageList::default(), width: 150, height: 150, quality: 90, template: "$filename_th".into(), folder: String::new(), message: String::new(), run: Worker::default(), requests: Vec::new() }
    }
}

/// One thumbnail as ShareX writes it (`ITVM:199-225`): cover crop, on white, JPEG 4:2:0.
pub fn thumbnail_jpeg(src: &lx_core::Bitmap, w: u32, h: u32, quality: u8) -> Result<Vec<u8>, String> {
    convert::jpeg(&draw::flatten(&layout::thumbnail(src, w, h), [255, 255, 255]), quality, convert::Subsampling::S420)
}

/// "Generated {0} thumbnail." / "Generated {0} thumbnails."
pub fn generated(n: usize) -> String {
    if n == 1 {
        format!("Generated {n} thumbnail.")
    } else {
        format!("Generated {n} thumbnails.")
    }
}

impl ThumbnailerWin {
    pub fn picked(&mut self, slot: u8, paths: Vec<PathBuf>) {
        if slot == 1 {
            if let Some(f) = paths.into_iter().next() {
                self.folder = f.to_string_lossy().into_owned();
                self.message.clear();
            }
            return;
        }
        let paths = tw::existing(paths);
        if self.folder.trim().is_empty() {
            if let Some(f) = paths.first() {
                self.folder = tw::folder_of(f);
            }
        }
        self.list.add(paths);
        self.message.clear();
    }

    /// `CanGenerate` (`ITVM:72-73`).
    pub fn can_generate(&self) -> bool {
        !self.run.busy() && !self.list.items.is_empty() && self.width > 0 && self.height > 0 && std::path::Path::new(&self.folder).is_dir() && !self.template.trim().is_empty()
    }

    pub fn show(&mut self, ui: &mut egui::Ui, dark: bool) -> Vec<ToolRequest> {
        let sx = Sx::of(dark);
        let full = ui.max_rect();
        ui.painter().rect_filled(full, 0.0, sx.bg_main);
        let dropped = tw::dropped(ui);
        if !dropped.is_empty() {
            self.picked(0, dropped);
        }
        match self.run.take() {
            Some(Ok(files)) => {
                self.message = generated(files.len());
                if let Some(f) = files.first() {
                    self.requests.push(ToolRequest::Reveal(f.clone()));
                }
            }
            Some(Err(e)) => {
                log::warn!("Image thumbnailer: failed to generate thumbnails: {e}");
                self.message = format!("Generation failed: {e}");
            }
            None => {}
        }
        let inner = full.shrink(16.0);
        let body = Rect::from_min_max(inner.min, pos2(inner.max.x, inner.max.y - CONTROL_H - 12.0));
        let right = Rect::from_min_max(pos2(body.max.x - 360.0, body.min.y), body.max);
        let left = Rect::from_min_max(body.min, pos2(right.min.x - 12.0, body.max.y));
        let (add, remove, _) = tw::list_panel(ui, &sx, left, &mut self.list, true);
        if add {
            self.requests.push(ToolRequest::Pick { slot: 0, pick: Pick::Images { title: "Add images", many: true } });
        }
        if remove {
            self.list.remove_selected();
            self.message.clear();
        }

        // Thumbnail size (`IT.axaml:71-92`).
        let sh = 1.0 + 16.0 + HEADING_H + 10.0 + CONTROL_H + 10.0 + CONTROL_H + 10.0 + 32.0 + 16.0 + 1.0;
        let r = Rect::from_min_size(right.min, vec2(right.width(), sh));
        tw::panel(ui.painter(), r, &sx);
        let c = r.shrink(17.0);
        tw::heading(ui.painter(), Rect::from_min_size(c.min, vec2(c.width(), HEADING_H)), "Thumbnail size", &sx);
        let mut y = c.min.y + HEADING_H + 10.0;
        let before = (self.width, self.height, self.quality, self.template.clone());
        let (mut w, mut h) = (self.width, self.height);
        for (i, (text, v)) in [("Width", &mut w), ("Height", &mut h)].into_iter().enumerate() {
            tw::label(ui.painter(), Rect::from_min_size(pos2(c.min.x, y), vec2(90.0, CONTROL_H)), text, &sx, false);
            tw::number(ui, &sx, Rect::from_min_max(pos2(c.min.x + 100.0, y), pos2(c.max.x, y + CONTROL_H)), ui.scope_id().with(("it-size", i)), v, 1, 10000, true);
            y += CONTROL_H + 10.0;
        }
        (self.width, self.height) = (w, h);
        tw::label(ui.painter(), Rect::from_min_size(pos2(c.min.x, y), vec2(90.0, 32.0)), "JPEG quality", &sx, false);
        let pct = format!("{}%", self.quality);
        let pw = tw::text_w(ui, &pct, &tw::font(false)).max(40.0);
        tw::slider(ui, &sx, Rect::from_min_max(pos2(c.min.x + 100.0, y), pos2(c.max.x - pw - 10.0, y + 32.0)), ui.scope_id().with("it-quality"), &mut self.quality, 0, 100, true);
        ui.painter().text(pos2(c.max.x, y + 16.0), Align2::RIGHT_CENTER, pct, tw::font(false), sx.text);

        // Output (`IT.axaml:94-105`).
        let oh = 1.0 + 16.0 + HEADING_H + 10.0 + LINE_H + 10.0 + CONTROL_H + 10.0 + CONTROL_H + 16.0 + 1.0;
        let o = Rect::from_min_size(pos2(right.min.x, r.max.y + 12.0), vec2(right.width(), oh));
        tw::panel(ui.painter(), o, &sx);
        let c = o.shrink(17.0);
        tw::heading(ui.painter(), Rect::from_min_size(c.min, vec2(c.width(), HEADING_H)), "Output", &sx);
        let mut y = c.min.y + HEADING_H + 10.0;
        tw::label(ui.painter(), Rect::from_min_size(pos2(c.min.x, y), vec2(c.width(), LINE_H)), "File name template", &sx, false);
        y += LINE_H + 10.0;
        tw::text_box(ui, &sx, Rect::from_min_size(pos2(c.min.x, y), vec2(c.width(), CONTROL_H)), ui.scope_id().with("it-template"), &mut self.template, "$filename_th", true);
        y += CONTROL_H + 10.0;
        let bw = tw::button_w(ui, None, "Browse...");
        let br = Rect::from_min_size(pos2(c.max.x - bw, y), vec2(bw, CONTROL_H));
        tw::path_text(ui.painter(), Rect::from_min_max(pos2(c.min.x, y), pos2(br.min.x - 8.0, br.max.y)), &self.folder, &sx);
        if tw::button(ui, &sx, br, ui.scope_id().with("it-browse"), None, "Browse...", true).clicked() {
            let start = Some(PathBuf::from(&self.folder)).filter(|d| d.is_dir());
            self.requests.push(ToolRequest::Pick { slot: 1, pick: Pick::Folder { title: "Choose output folder", start } });
        }
        if (self.width, self.height, self.quality, self.template.clone()) != before {
            self.message.clear();
        }
        if !self.message.trim().is_empty() {
            tw::message(ui, &sx, pos2(right.min.x, o.max.y + 12.0), right.width(), &self.message);
        }

        if tw::action_button(ui, &sx, inner, "images", "Generate thumbnails", self.can_generate()) {
            let (files, (w, h), q) = (self.list.items.clone(), (self.width as u32, self.height as u32), self.quality.clamp(0, 100) as u8);
            let out = tw::Output { template: self.template.clone(), folder: self.folder.clone(), ..tw::Output::new("") };
            self.message = "Generating thumbnails...".into();
            self.run.start(ui.ctx(), std::time::Duration::ZERO, tw::guarded(move || tw::batch(&files, &out, "jpg", |src| thumbnail_jpeg(src, w, h, q))));
        }
        std::mem::take(&mut self.requests)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn thumbnails_are_jpegs_of_the_chosen_size() {
        let dir = std::env::temp_dir().join(format!("lawyerx-test-thumbs-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let a = dir.join("wide.png");
        std::fs::write(&a, lx_core::encode::png_bytes(&lx_core::Bitmap::filled(400, 100, [0, 0, 0, 0]), lx_core::encode::PngEffort::Fast).unwrap()).unwrap();
        let mut w = ThumbnailerWin::default();
        w.picked(0, vec![a.clone()]);
        assert!(w.list.selected.is_empty(), "adding does not select");
        assert!(w.can_generate());
        let out = tw::Output { template: w.template.clone(), folder: w.folder.clone(), ..tw::Output::new("") };
        let files = tw::batch(&[a], &out, "jpg", |src| thumbnail_jpeg(src, 150, 150, 90)).unwrap();
        assert_eq!(files, vec![dir.join("wide_th.jpg")]);
        let back = tw::load(&files[0]).unwrap();
        assert_eq!((back.width(), back.height()), (150, 150));
        assert!(back.pixel(75, 75)[0] > 245, "transparent becomes white");
        assert_eq!(generated(1), "Generated 1 thumbnail.");
        assert_eq!(generated(3), "Generated 3 thumbnails.");
        let _ = std::fs::remove_dir_all(&dir);
    }
}
