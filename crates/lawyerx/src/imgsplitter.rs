//! ShareX's Image splitter (ShareX.Tools/Tools/ImageSplitter): an image, an output folder, and
//! a grid of columns x rows; each tile is saved as `{name}{n}.png`. Spec:
//! docs/port/image-tools-spec.md section 2.

use crate::sx::Sx;
use crate::toolwin::{self as tw, Pick, ToolRequest, Worker, CONTROL_H, HEADING_H, LINE_H};
use egui::{pos2, vec2, Align2, Rect};
use std::path::{Path, PathBuf};

/// The window sizes its height to its content (`IS.axaml:15`): margins 16, three panels, the
/// button, 12 apart.
pub const HEIGHT: f32 = 16.0 + PANEL_H + 12.0 + PANEL_H + 12.0 + LAYOUT_H + 12.0 + CONTROL_H + 16.0;
/// A `tool-panel` (padding 12, border 1) around a 40 high button.
const PANEL_H: f32 = 1.0 + 12.0 + CONTROL_H + 12.0 + 1.0;
/// The layout panel (padding 16): heading, 14, label, 6, number box.
const LAYOUT_H: f32 = 1.0 + 16.0 + HEADING_H + 14.0 + LINE_H + 6.0 + CONTROL_H + 16.0 + 1.0;

pub struct SplitterWin {
    pub image: String,
    pub folder: String,
    pub rows: i64,
    pub columns: i64,
    worker: Worker<Vec<PathBuf>>,
    requests: Vec<ToolRequest>,
}

impl Default for SplitterWin {
    /// ImageSplitterViewModel's defaults (`ISVM:36-46`).
    fn default() -> Self {
        Self { image: String::new(), folder: String::new(), rows: 1, columns: 1, worker: Worker::default(), requests: Vec::new() }
    }
}

/// SplitImage (`ISVM:142-171`): the tiles saved as PNG in `folder`; the files written, or none
/// when one could not be saved (ShareX then opens nothing and only logs it).
pub fn split_to_files(image: &Path, rows: u32, columns: u32, folder: &Path) -> Vec<PathBuf> {
    let Some(src) = tw::load(image) else { return Vec::new() };
    let name = image.file_stem().map(|s| s.to_string_lossy().into_owned()).unwrap_or_default();
    let mut out = Vec::new();
    for (i, tile) in lx_core::imagetools::layout::split(&src, rows, columns).iter().enumerate() {
        let path = folder.join(format!("{name}{}.png", i + 1));
        let bytes = match lx_core::encode::png_bytes(tile, lx_core::encode::PngEffort::Fast) {
            Ok(b) => b,
            Err(e) => {
                log::warn!("Image splitter: failed to split image: {e}");
                return Vec::new();
            }
        };
        if let Err(e) = lx_core::imagetools::write_file(&path, &bytes) {
            log::warn!("Image splitter: failed to split image: {e}");
            return Vec::new();
        }
        out.push(path);
    }
    out
}

impl SplitterWin {
    /// `CanProcess` (`ISVM:54-55`).
    pub fn can_process(&self) -> bool {
        !self.worker.busy() && Path::new(&self.image).is_file() && Path::new(&self.folder).is_dir() && (self.rows > 1 || self.columns > 1)
    }

    /// SetImageFile (`ISVM:89-101`).
    pub fn set_image(&mut self, path: &Path) {
        if !path.is_file() {
            return;
        }
        self.image = path.to_string_lossy().into_owned();
        if self.folder.trim().is_empty() {
            self.folder = tw::folder_of(path);
        }
    }

    pub fn picked(&mut self, slot: u8, paths: Vec<PathBuf>) {
        let Some(first) = paths.into_iter().next() else { return };
        if slot == 0 {
            self.set_image(&first);
        } else {
            self.folder = first.to_string_lossy().into_owned();
        }
    }

    pub fn show(&mut self, ui: &mut egui::Ui, dark: bool) -> Vec<ToolRequest> {
        let sx = Sx::of(dark);
        let full = ui.max_rect();
        ui.painter().rect_filled(full, 0.0, sx.bg_main);
        if let Some(files) = self.worker.take() {
            if let Some(first) = files.first() {
                self.requests.push(ToolRequest::Reveal(first.clone()));
            }
        }
        if let Some(f) = tw::dropped(ui).into_iter().next() {
            self.set_image(&f);
        }
        let inner = full.shrink(16.0);
        let mut y = inner.min.y;
        for (slot, title, value) in [(0u8, "Image", self.image.clone()), (1, "Output folder", self.folder.clone())] {
            let r = Rect::from_min_size(pos2(inner.min.x, y), vec2(inner.width(), PANEL_H));
            tw::panel(ui.painter(), r, &sx);
            let c = r.shrink(13.0);
            let hw = tw::text_w(ui, title, &crate::theme::semibold(15.0));
            tw::heading(ui.painter(), Rect::from_min_size(c.min, vec2(hw, c.height())), title, &sx);
            let bw = tw::button_w(ui, None, "Browse...");
            let br = tw::right_of(c.max.x, c.center().y, bw, CONTROL_H);
            tw::path_text(ui.painter(), Rect::from_min_max(pos2(c.min.x + hw + 12.0, c.min.y), pos2(br.min.x - 12.0, c.max.y)), &value, &sx);
            if tw::button(ui, &sx, br, ui.scope_id().with(("browse", slot)), None, "Browse...", true).clicked() {
                let pick = if slot == 0 {
                    Pick::Images { title: "Choose image", many: false }
                } else {
                    Pick::Folder { title: "Choose output folder", start: Some(PathBuf::from(&self.folder)).filter(|d| d.is_dir()) }
                };
                self.requests.push(ToolRequest::Pick { slot, pick });
            }
            y += PANEL_H + 12.0;
        }
        // Split layout (`IS.axaml:48-68`).
        let r = Rect::from_min_size(pos2(inner.min.x, y), vec2(inner.width(), LAYOUT_H));
        tw::panel(ui.painter(), r, &sx);
        let c = r.shrink(17.0);
        tw::heading(ui.painter(), Rect::from_min_size(c.min, vec2(c.width(), HEADING_H)), "Split layout", &sx);
        let gy = c.min.y + HEADING_H + 14.0;
        let grid = format!("{} × {}", self.columns, self.rows);
        let gf = crate::theme::semibold(28.0);
        let gw = tw::text_w(ui, &grid, &gf);
        let side = (c.width() - gw - 48.0) / 2.0;
        let mut cols = self.columns;
        let mut rows = self.rows;
        for (i, (label, value)) in [("Columns", &mut cols), ("Rows", &mut rows)].into_iter().enumerate() {
            let x = if i == 0 { c.min.x } else { c.max.x - side };
            tw::label(ui.painter(), Rect::from_min_size(pos2(x, gy), vec2(side, LINE_H)), label, &sx, false);
            tw::number(ui, &sx, Rect::from_min_size(pos2(x, gy + LINE_H + 6.0), vec2(side, CONTROL_H)), ui.scope_id().with(("count", i)), value, 1, 100, true);
        }
        (self.columns, self.rows) = (cols, rows);
        let block = Rect::from_min_size(pos2(c.min.x + side + 24.0, gy), vec2(gw, LINE_H + 6.0 + CONTROL_H));
        ui.painter().text(block.center(), Align2::CENTER_CENTER, grid, gf, sx.accent_text);
        y += LAYOUT_H + 12.0;
        // Split image (`IS.axaml:70-77`).
        let bw = tw::button_w(ui, Some("split"), "Split image");
        let br = Rect::from_min_size(pos2(inner.max.x - bw, y), vec2(bw, CONTROL_H));
        if tw::button(ui, &sx, br, ui.scope_id().with("split"), Some("split"), "Split image", self.can_process()).clicked() {
            let (image, folder, rows, columns) = (PathBuf::from(&self.image), PathBuf::from(&self.folder), self.rows as u32, self.columns as u32);
            self.worker.start(ui.ctx(), std::time::Duration::ZERO, move || split_to_files(&image, rows, columns, &folder));
        }
        std::mem::take(&mut self.requests)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn temp_dir(name: &str) -> PathBuf {
        let d = std::env::temp_dir().join(format!("lawyerx-test-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        std::fs::create_dir_all(&d).unwrap();
        d
    }

    #[test]
    fn splitting_writes_numbered_pngs_and_defaults_the_folder() {
        let dir = temp_dir("split");
        let img = dir.join("photo.png");
        std::fs::write(&img, lx_core::encode::png_bytes(&lx_core::Bitmap::filled(10, 7, [1, 2, 3, 255]), lx_core::encode::PngEffort::Fast).unwrap()).unwrap();
        let mut w = SplitterWin::default();
        assert!(!w.can_process());
        w.picked(0, vec![img.clone()]);
        assert_eq!(w.folder, dir.to_string_lossy());
        assert!(!w.can_process(), "1 x 1 does not split");
        w.columns = 3;
        assert!(w.can_process());
        let out = dir.join("tiles");
        std::fs::create_dir_all(&out).unwrap();
        let files = split_to_files(&img, 2, 3, &out);
        assert_eq!(files.len(), 6);
        assert_eq!(files[5], out.join("photo6.png"));
        let tile = lx_core::encode::decode_png(&std::fs::read(&files[0]).unwrap()).unwrap();
        assert_eq!((tile.width(), tile.height()), (3, 3));
        // A missing file is not taken.
        w.set_image(&dir.join("missing.png"));
        assert_eq!(w.image, img.to_string_lossy());
        let _ = std::fs::remove_dir_all(&dir);
    }
}
