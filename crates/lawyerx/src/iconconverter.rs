//! ShareX's Icon converter (ShareX.Tools/Tools/IconConverter): an image made into an .ico of
//! the chosen sizes (16 to 256) at 8 or 32 bits, saved where the user says. Spec:
//! docs/port/image-tools-spec.md section 7.

use crate::editor::Gpu;
use crate::sx::Sx;
use crate::toolwin::{self as tw, Pick, ToolRequest, Worker, CONTROL_H, HEADING_H, LINE_H};
use egui::{pos2, vec2, Align2, Color32, Rect, TextureId};
use lx_core::imagetools::ico::{self, BitDepth};
use lx_core::Bitmap;
use std::path::PathBuf;
use std::sync::Arc;

pub struct IconWin {
    pub image: Option<PathBuf>,
    source: Option<Arc<Bitmap>>,
    /// 16, 32, 48, 64, 128, 256 (`IKVM:59-84`: all on).
    pub sizes: [bool; 6],
    pub depth: BitDepth,
    pub status: String,
    preview: Option<(TextureId, (u32, u32))>,
    /// The texture still to make from `source`.
    upload: bool,
    job: Worker<Result<Vec<u8>, String>>,
    /// The icon made, waiting for the save dialog's answer.
    made: Option<Vec<u8>>,
    requests: Vec<ToolRequest>,
}

impl Default for IconWin {
    fn default() -> Self {
        Self { image: None, source: None, sizes: [true; 6], depth: BitDepth::TrueColor32, status: String::new(), preview: None, upload: false, job: Worker::default(), made: None, requests: Vec::new() }
    }
}

impl IconWin {
    fn busy(&self) -> bool {
        self.job.busy() || self.made.is_some()
    }

    /// `CanConvert` (`IKVM:167`).
    pub fn can_convert(&self) -> bool {
        self.source.is_some() && self.sizes.iter().any(|s| *s) && !self.busy()
    }

    /// LoadImage (`IKVM:141-165`): plain decoding, no EXIF rotation.
    pub fn load(&mut self, path: &std::path::Path) {
        match tw::load(path) {
            Some(b) => {
                self.source = Some(Arc::new(b));
                self.image = Some(path.to_path_buf());
                self.status.clear();
                self.upload = true;
            }
            None => self.status = "The selected file could not be loaded as an image.".into(),
        }
    }

    pub fn picked(&mut self, slot: u8, paths: Vec<PathBuf>) {
        if slot == 0 {
            if let Some(p) = paths.first() {
                self.load(p);
            }
            return;
        }
        // The save dialog's answer (`IK.cs:77-102`).
        let Some(bytes) = self.made.take() else { return };
        match paths.first() {
            Some(p) => match std::fs::write(p, &bytes) {
                Ok(()) => self.status = format!("Icon saved to {}", p.display()),
                Err(e) => self.status = format!("Failed to create icon: {e}"),
            },
            None => self.status.clear(),
        }
    }

    fn chosen_sizes(&self) -> Vec<u32> {
        ico::SIZES.iter().zip(self.sizes).filter(|(_, on)| *on).map(|(s, _)| *s).collect()
    }

    pub fn show(&mut self, ui: &mut egui::Ui, gpu: &mut Gpu, dark: bool) -> Vec<ToolRequest> {
        let sx = Sx::of(dark);
        let full = ui.max_rect();
        ui.painter().rect_filled(full, 0.0, sx.bg_main);
        if !self.busy() {
            if let Some(f) = tw::dropped(ui).first() {
                self.load(f);
            }
        }
        if std::mem::take(&mut self.upload) {
            let shown = self.source.as_ref().map(|b| {
                let (w, h) = lx_core::imagetools::fit_long_side(b.width(), b.height(), 2048);
                if (w, h) == (b.width(), b.height()) { (**b).clone() } else { lx_core::imagetools::draw::scaled(b, w, h, lx_core::imagetools::Sampling::Mitchell) }
            });
            tw::replace_texture(gpu, &mut self.preview, shown.as_ref());
        }
        match self.job.take() {
            Some(Ok(bytes)) => {
                self.made = Some(bytes);
                let name = self.image.as_ref().and_then(|p| p.file_stem()).map(|s| format!("{}.ico", s.to_string_lossy())).unwrap_or_else(|| "icon.ico".into());
                self.requests.push(ToolRequest::Pick { slot: 1, pick: Pick::SaveIcon { name } });
            }
            Some(Err(e)) => self.status = format!("Failed to create icon: {e}"),
            None => {}
        }
        if self.busy() {
            ui.ctx().set_cursor_icon(egui::CursorIcon::Wait);
        }
        let inner = full.shrink(16.0);

        // Image (`IK.axaml:40-55`).
        let top = Rect::from_min_size(inner.min, vec2(inner.width(), 1.0 + 12.0 + CONTROL_H + 12.0 + 1.0));
        tw::panel(ui.painter(), top, &sx);
        let c = top.shrink(13.0);
        let hw = tw::text_w(ui, "Image", &crate::theme::semibold(15.0));
        tw::heading(ui.painter(), Rect::from_min_size(c.min, vec2(hw, c.height())), "Image", &sx);
        let bw = tw::button_w(ui, None, "Browse...");
        let br = tw::right_of(c.max.x, c.center().y, bw, CONTROL_H);
        let path = self.image.as_ref().map(|p| p.to_string_lossy().into_owned()).unwrap_or_else(|| "No image selected".into());
        tw::path_text(ui.painter(), Rect::from_min_max(pos2(c.min.x + hw + 12.0, c.min.y), pos2(br.min.x - 12.0, c.max.y)), &path, &sx);
        if tw::button(ui, &sx, br, ui.scope_id().with("ik-browse"), None, "Browse...", !self.busy()).clicked() {
            self.requests.push(ToolRequest::Pick { slot: 0, pick: Pick::Images { title: "Select image", many: false } });
        }

        // Status and Convert... (`IK.axaml:133-147`).
        let bw = tw::button_w(ui, Some("file-download"), "Convert...");
        let status = ui.painter().layout(self.status.clone(), tw::font(false), sx.text_secondary, (inner.width() - bw - 12.0).max(1.0));
        let row_h = CONTROL_H.max(status.size().y);
        let br = Rect::from_min_size(pos2(inner.max.x - bw, inner.max.y - row_h / 2.0 - CONTROL_H / 2.0), vec2(bw, CONTROL_H));
        ui.painter().galley(pos2(inner.min.x, inner.max.y - row_h / 2.0 - status.size().y / 2.0), status, sx.text_secondary);
        if tw::button(ui, &sx, br, ui.scope_id().with("ik-convert"), Some("file-download"), "Convert...", self.can_convert()).clicked() {
            self.status = "Creating icon...".into();
            let (src, sizes, depth) = (self.source.clone(), self.chosen_sizes(), self.depth);
            self.job.start(ui.ctx(), std::time::Duration::ZERO, move || ico::convert(src.as_deref().ok_or("The source image is empty.")?, &sizes, depth));
        }

        // Options and preview (`IK.axaml:57-131`).
        let mid = Rect::from_min_max(pos2(inner.min.x, top.max.y + 12.0), pos2(inner.max.x, inner.max.y - row_h - 12.0));
        let opt = Rect::from_min_size(mid.min, vec2(340.0, mid.height()));
        tw::panel(ui.painter(), opt, &sx);
        let c = opt.shrink(17.0);
        tw::heading(ui.painter(), Rect::from_min_size(c.min, vec2(c.width(), HEADING_H)), "Sizes", &sx);
        let col_w = (c.width() - 12.0) / 2.0;
        let gy = c.min.y + HEADING_H + 8.0;
        for (i, size) in ico::SIZES.iter().enumerate() {
            let (row, col) = (i / 2, i % 2);
            let at = pos2(c.min.x + col as f32 * (col_w + 12.0), gy + row as f32 * (32.0 + 10.0) + 16.0);
            let mut on = self.sizes[i];
            tw::check(ui, &sx, at, ui.scope_id().with(("ik-size", i)), &format!("{size} pixels"), &mut on, false, !self.busy());
            self.sizes[i] = on;
        }
        let by = gy + 3.0 * 32.0 + 2.0 * 10.0 + 20.0;
        tw::heading(ui.painter(), Rect::from_min_size(pos2(c.min.x, by), vec2(c.width(), HEADING_H)), "Bit depth", &sx);
        let mut ry = by + HEADING_H + 8.0;
        for (depth, text) in [(BitDepth::Palette8, "8 bits (256 colors)"), (BitDepth::TrueColor32, "32 bits (16.7M colors)")] {
            if tw::radio(ui, &sx, pos2(c.min.x, ry + 16.0), ui.scope_id().with(("ik-depth", text)), text, self.depth == depth, tw::font(false), !self.busy()).0 {
                self.depth = depth;
            }
            ry += 32.0 + 8.0;
        }
        let pv = Rect::from_min_max(pos2(opt.max.x + 12.0, mid.min.y), mid.max);
        tw::panel(ui.painter(), pv, &sx);
        let pa = pv.shrink(17.0);
        match (self.preview, &self.source) {
            (Some((tex, size)), Some(src)) => {
                let details = format!("{} × {} pixels", src.width(), src.height());
                let text_y = pa.max.y - LINE_H / 2.0;
                ui.painter().text(pos2(pa.center().x, text_y), Align2::CENTER_CENTER, details, tw::font(false), sx.text_secondary);
                let area = Rect::from_min_max(pa.min, pos2(pa.max.x, pa.max.y - LINE_H - 12.0)).shrink(8.0);
                let r = tw::image_bounds(area, size, false);
                ui.painter().with_clip_rect(pv.shrink(1.0)).image(tex, r, Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0)), Color32::WHITE);
            }
            _ => tw::hint(
                ui.painter(),
                pa,
                "file-image",
                46.0,
                &[("Drop an image here", crate::theme::semibold(16.0), sx.text), ("or use Browse to choose a file", tw::font(false), sx.text_secondary)],
                10.0,
                &sx,
            ),
        }
        std::mem::take(&mut self.requests)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_icon_is_made_then_saved_where_the_dialog_says() {
        let dir = std::env::temp_dir().join(format!("lawyerx-test-icon-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let a = dir.join("app.png");
        std::fs::write(&a, lx_core::encode::png_bytes(&Bitmap::filled(64, 64, [200, 100, 50, 255]), lx_core::encode::PngEffort::Fast).unwrap()).unwrap();
        let mut w = IconWin::default();
        assert!(!w.can_convert());
        w.picked(0, vec![dir.join("missing.png")]);
        assert_eq!(w.status, "The selected file could not be loaded as an image.");
        w.picked(0, vec![a.clone()]);
        assert!(w.status.is_empty());
        assert!(w.can_convert());
        w.sizes = [false; 6];
        assert!(!w.can_convert(), "no size chosen");
        w.sizes[1] = true;
        assert_eq!(w.chosen_sizes(), vec![32]);
        // As show() does: the icon is made, then the save dialog answers.
        w.made = Some(ico::convert(w.source.as_deref().unwrap(), &w.chosen_sizes(), w.depth).unwrap());
        assert!(!w.can_convert(), "busy until saved");
        let out = dir.join("app.ico");
        w.picked(1, vec![out.clone()]);
        assert_eq!(w.status, format!("Icon saved to {}", out.display()));
        assert_eq!(&std::fs::read(&out).unwrap()[..6], &[0, 0, 1, 0, 1, 0]);
        // Cancelling the dialog clears the status.
        w.made = Some(vec![1]);
        w.picked(1, vec![]);
        assert!(w.status.is_empty());
        let _ = std::fs::remove_dir_all(&dir);
    }
}
