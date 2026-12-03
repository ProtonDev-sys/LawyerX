//! ShareX's Image resizer (ShareX.Tools/Tools/ImageResizer): images resized to a width and
//! height by Fill, Fit or Stretch, saved as PNG or JPEG under a file name template, with a
//! preview of the selected image. Spec: docs/port/image-tools-spec.md section 3.

use crate::editor::Gpu;
use crate::sx::Sx;
use crate::toolwin::{self as tw, ImageList, LastImage, Output, Pick, ToolRequest, Worker, CONTROL_H, HEADING_H};
use egui::{pos2, vec2, Rect, TextureId};
use lx_core::imagetools::layout::{self, ResizeMode};
use lx_core::Bitmap;
use std::path::PathBuf;

const MODES: [ResizeMode; 3] = [ResizeMode::Fill, ResizeMode::Fit, ResizeMode::Stretch];

pub struct ResizerWin {
    pub list: ImageList,
    pub width: i64,
    pub height: i64,
    pub mode: ResizeMode,
    pub out: Output,
    pub message: String,
    source: LastImage,
    preview: Option<(TextureId, (u32, u32))>,
    preview_job: Worker<Option<Bitmap>>,
    run: Worker<Result<Vec<PathBuf>, String>>,
    dirty: bool,
    requests: Vec<ToolRequest>,
}

impl Default for ResizerWin {
    /// ImageResizerViewModel's defaults (`IRVM:49-72`).
    fn default() -> Self {
        Self {
            list: ImageList::default(),
            width: 1920,
            height: 1080,
            mode: ResizeMode::Fit,
            out: Output::new("$filename_resized"),
            message: String::new(),
            source: LastImage::default(),
            preview: None,
            preview_job: Worker::default(),
            run: Worker::default(),
            dirty: false,
            requests: Vec::new(),
        }
    }
}

impl ResizerWin {
    /// AddFiles (`IRVM:122-144`): the folder of the first image becomes the output folder, and
    /// the first image is selected when nothing is.
    pub fn picked(&mut self, slot: u8, paths: Vec<PathBuf>) {
        if slot == 1 {
            if let Some(f) = paths.into_iter().next() {
                self.out.folder = f.to_string_lossy().into_owned();
                self.message.clear();
            }
            return;
        }
        let paths = tw::existing(paths);
        if self.out.folder.trim().is_empty() {
            if let Some(f) = paths.first() {
                self.out.folder = tw::folder_of(f);
            }
        }
        self.list.add(paths);
        if self.list.selected_item().is_none() {
            self.list.select_only((!self.list.items.is_empty()).then_some(0));
        }
        self.message.clear();
        self.dirty = true;
    }

    /// `CanResize` (`IRVM:105-106`).
    pub fn can_resize(&self) -> bool {
        !self.run.busy() && !self.list.items.is_empty() && self.width > 0 && self.height > 0 && self.out.ready()
    }

    fn preview_file(&self) -> Option<&PathBuf> {
        self.list.selected_item().or((!self.list.items.is_empty()).then_some(0)).and_then(|i| self.list.items.get(i))
    }

    pub fn show(&mut self, ui: &mut egui::Ui, gpu: &mut Gpu, dark: bool) -> Vec<ToolRequest> {
        let sx = Sx::of(dark);
        let full = ui.max_rect();
        ui.painter().rect_filled(full, 0.0, sx.bg_main);
        let dropped = tw::dropped(ui);
        if !dropped.is_empty() {
            self.picked(0, dropped);
        }
        if let Some(b) = self.preview_job.take() {
            tw::replace_texture(gpu, &mut self.preview, b.as_ref());
        }
        match self.run.take() {
            Some(Ok(files)) => {
                if let Some(f) = files.first() {
                    self.requests.push(ToolRequest::Reveal(f.clone()));
                }
            }
            Some(Err(e)) => {
                log::warn!("Image resizer: failed to resize images: {e}");
                self.message = e;
            }
            None => {}
        }
        let inner = full.shrink(16.0);
        let body = Rect::from_min_max(inner.min, pos2(inner.max.x, inner.max.y - CONTROL_H - 12.0));
        let c0 = Rect::from_min_size(body.min, vec2(360.0, body.height()));
        let c1 = Rect::from_min_size(pos2(c0.max.x + 12.0, body.min.y), vec2(340.0, body.height()));
        let c2 = Rect::from_min_max(pos2(c1.max.x + 12.0, body.min.y), body.max);

        let before = self.list.selected_item();
        let (add, remove, _) = tw::list_panel(ui, &sx, c0, &mut self.list, true);
        if add {
            self.requests.push(ToolRequest::Pick { slot: 0, pick: Pick::Images { title: "Add images", many: true } });
        }
        if remove {
            self.list.remove_selected();
            self.list.select_only((!self.list.items.is_empty()).then_some(0));
            self.message.clear();
            self.dirty = true;
        }
        if self.list.selected_item() != before {
            self.dirty = true;
        }

        // Resize image (`IR.axaml:109-130`).
        let rh = 1.0 + 16.0 + HEADING_H + 3.0 * (10.0 + CONTROL_H) + 16.0 + 1.0;
        let r = Rect::from_min_size(c1.min, vec2(c1.width(), rh));
        tw::panel(ui.painter(), r, &sx);
        let c = r.shrink(17.0);
        tw::heading(ui.painter(), Rect::from_min_size(c.min, vec2(c.width(), HEADING_H)), "Resize image", &sx);
        let mut y = c.min.y + HEADING_H + 10.0;
        let field = |y: f32| Rect::from_min_max(pos2(c.min.x + 100.0, y), pos2(c.max.x, y + CONTROL_H));
        let (mut w, mut h) = (self.width, self.height);
        for (i, (text, v)) in [("Width", &mut w), ("Height", &mut h)].into_iter().enumerate() {
            tw::label(ui.painter(), Rect::from_min_size(pos2(c.min.x, y), vec2(90.0, CONTROL_H)), text, &sx, false);
            tw::number(ui, &sx, field(y), ui.scope_id().with(("size", i)), v, 1, 10000, true);
            y += CONTROL_H + 10.0;
        }
        if (w, h) != (self.width, self.height) {
            (self.width, self.height) = (w, h);
            self.changed();
        }
        tw::label(ui.painter(), Rect::from_min_size(pos2(c.min.x, y), vec2(90.0, CONTROL_H)), "Resize mode", &sx, false);
        let current = MODES.iter().position(|m| *m == self.mode).unwrap_or(1);
        if let Some(i) = tw::combo(ui, &sx, field(y), ui.scope_id().with("mode"), current, &["Fill", "Fit", "Stretch"], &[], true) {
            self.mode = MODES[i];
            self.changed();
        }

        // Output (`IR.axaml:132-166`) and the message.
        let oy = r.max.y + 12.0;
        let before = self.out.clone();
        let ev = tw::output_panel(ui, &sx, pos2(c1.min.x, oy), c1.width(), &mut self.out, false);
        if ev.changed {
            self.changed();
        } else if self.out != before {
            self.message.clear();
        }
        if ev.browse {
            let start = Some(PathBuf::from(&self.out.folder)).filter(|d| d.is_dir());
            self.requests.push(ToolRequest::Pick { slot: 1, pick: Pick::Folder { title: "Choose output folder", start } });
        }
        if !self.message.trim().is_empty() {
            tw::message(ui, &sx, pos2(c1.min.x, oy + self.out.height() + 12.0), c1.width(), &self.message);
        }

        // Preview (`IR.axaml:72-106`).
        let path = self.preview_file().map(|p| p.to_string_lossy().into_owned()).unwrap_or_default();
        tw::preview_pane(ui, &sx, c2, &path, &format!("{} × {}", self.width, self.height), self.preview, self.preview_job.busy(), !self.list.items.is_empty());

        if tw::action_button(ui, &sx, inner, "resize", "Resize image", self.can_resize()) {
            let (files, out, (w, h), mode) = (self.list.items.clone(), self.out.clone(), (self.width as u32, self.height as u32), self.mode);
            self.message.clear();
            let ext = out.extension();
            self.run.start(ui.ctx(), std::time::Duration::ZERO, tw::guarded(move || tw::batch(&files, &out, ext, |src| out.encode(&layout::resize(src, w, h, mode)))));
        }

        if std::mem::take(&mut self.dirty) {
            self.refresh(ui.ctx(), gpu);
        }
        std::mem::take(&mut self.requests)
    }

    fn changed(&mut self) {
        self.message.clear();
        self.dirty = true;
    }

    /// RefreshPreviewAsync (`IRVM:277-336`): 100 ms after the last change, at most 1600 px.
    fn refresh(&mut self, ctx: &egui::Context, gpu: &mut Gpu) {
        let Some(file) = self.preview_file().filter(|f| f.is_file()).cloned() else {
            self.preview_job.cancel();
            tw::replace_texture(gpu, &mut self.preview, None);
            return;
        };
        let (source, out, mode) = (self.source.clone(), self.out.clone(), self.mode);
        let (pw, ph) = lx_core::imagetools::fit_long_side(self.width.max(1) as u32, self.height.max(1) as u32, 1600);
        self.preview_job.start(ctx, tw::PREVIEW_DELAY, move || { let src = source.get(&file)?; Some(out.preview(layout::resize(&src, pw, ph, mode))) });
    }

    #[cfg(test)]
    pub fn wait_preview(&mut self, gpu: &mut Gpu) -> bool {
        let t = std::time::Instant::now();
        while t.elapsed() < std::time::Duration::from_secs(10) {
            if let Some(b) = self.preview_job.take() {
                tw::replace_texture(gpu, &mut self.preview, b.as_ref());
                return b.is_some();
            }
            std::thread::sleep(std::time::Duration::from_millis(5));
        }
        false
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn adding_sets_the_folder_and_selects_the_first() {
        let dir = std::env::temp_dir().join(format!("lawyerx-test-resizer-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let a = dir.join("a.png");
        std::fs::write(&a, lx_core::encode::png_bytes(&Bitmap::filled(40, 20, [9, 9, 9, 255]), lx_core::encode::PngEffort::Fast).unwrap()).unwrap();
        let mut w = ResizerWin::default();
        assert!(!w.can_resize());
        w.picked(0, vec![a.clone(), dir.join("gone.png")]);
        assert_eq!(w.list.items, vec![a.clone()]);
        assert_eq!(w.list.selected, vec![0]);
        assert_eq!(w.out.folder, dir.to_string_lossy());
        assert!(w.can_resize());
        // A run writes {name}_resized.png at the chosen size, transparent around a fitted image.
        let (files, out) = (w.list.items.clone(), w.out.clone());
        let done = tw::batch(&files, &out, "png", |src| out.encode(&layout::resize(src, 100, 100, ResizeMode::Fit))).unwrap();
        assert_eq!(done, vec![dir.join("a_resized.png")]);
        let back = lx_core::encode::decode_png(&std::fs::read(&done[0]).unwrap()).unwrap();
        assert_eq!((back.width(), back.height()), (100, 100));
        assert_eq!(back.pixel(50, 5)[3], 0);
        // JPEG is flattened on the background.
        let jo = Output { jpeg: true, ..out };
        let j = tw::batch(&files, &jo, jo.extension(), |src| jo.encode(&layout::resize(src, 10, 10, ResizeMode::Stretch))).unwrap();
        assert_eq!(j, vec![dir.join("a_resized.jpg")]);
        let _ = std::fs::remove_dir_all(&dir);
    }
}
