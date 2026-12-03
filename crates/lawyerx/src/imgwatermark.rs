//! ShareX's Image watermark (ShareX.Tools/Tools/ImageWatermark): a text or image watermark
//! (size, colour, scale, position, margin, opacity, rotation) put on each image, saved as PNG
//! or JPEG under a file name template, with a preview. Spec: docs/port/image-tools-spec.md
//! section 6.

use crate::editor::Gpu;
use crate::sx::Sx;
use crate::toolwin::{self as tw, ImageList, LastImage, Output, Pick, ToolRequest, Worker, CONTROL_H, HEADING_H};
use egui::{pos2, vec2, Align2, Pos2, Rect, TextureId};
use lx_core::imagetools::watermark::{self, Kind, Options, Position};
use lx_core::Bitmap;
use std::path::{Path, PathBuf};
use std::sync::OnceLock;

const POSITIONS: [&str; 9] = ["Top left", "Top center", "Top right", "Middle left", "Center", "Middle right", "Bottom left", "Bottom center", "Bottom right"];

/// The default typeface and the fallbacks ShareX's FallbackFonts would find for other scripts:
/// Windows' own font files, mapped once.
pub fn fonts() -> &'static [memmap2::Mmap] {
    static F: OnceLock<Vec<memmap2::Mmap>> = OnceLock::new();
    F.get_or_init(|| {
        let dir = std::env::var_os("WINDIR").map(PathBuf::from).unwrap_or_else(|| PathBuf::from(r"C:\Windows")).join("Fonts");
        ["segoeui.ttf", "seguisym.ttf", "seguiemj.ttf", "msyh.ttc", "YuGothM.ttc", "malgun.ttf", "Nirmala.ttc"]
            .iter()
            .filter_map(|n| {
                let f = std::fs::File::open(dir.join(n)).ok()?;
                // SAFETY: system font files are not modified while mapped.
                unsafe { memmap2::Mmap::map(&f) }.ok()
            })
            .collect()
    })
}

fn font_bytes() -> Vec<&'static [u8]> {
    fonts().iter().map(|m| &m[..]).collect()
}

pub struct WatermarkWin {
    pub list: ImageList,
    pub opts: Options,
    pub image_path: String,
    pub out: Output,
    pub message: String,
    source: LastImage,
    mark: LastImage,
    preview: Option<(TextureId, (u32, u32))>,
    preview_size: String,
    preview_job: Worker<Option<(Bitmap, (u32, u32))>>,
    run: Worker<Result<Vec<PathBuf>, String>>,
    dirty: bool,
    requests: Vec<ToolRequest>,
}

impl Default for WatermarkWin {
    /// ImageWatermarkViewModel's defaults (`IWVM:52-95`).
    fn default() -> Self {
        Self {
            list: ImageList::default(),
            opts: Options::default(),
            image_path: String::new(),
            out: Output::new("$filename_watermarked"),
            message: String::new(),
            source: LastImage::default(),
            mark: LastImage::default(),
            preview: None,
            preview_size: String::new(),
            preview_job: Worker::default(),
            run: Worker::default(),
            dirty: false,
            requests: Vec::new(),
        }
    }
}

/// The watermark panel's height (`IW.axaml:75-151`).
fn panel_height(kind: Kind) -> f32 {
    let kind_rows = match kind {
        Kind::Text => CONTROL_H + 10.0 + CONTROL_H + 10.0 + CONTROL_H,
        Kind::Image => CONTROL_H + 10.0 + 32.0,
    };
    1.0 + 16.0 + HEADING_H + 10.0 + CONTROL_H + 10.0 + kind_rows + 10.0 + CONTROL_H + 10.0 + CONTROL_H + 10.0 + 32.0 + 10.0 + 32.0 + 16.0 + 1.0
}

/// Watermarks one image as ShareX's WatermarkImages loop does (`IWVM:428-461`).
pub fn watermark_one(src: &Bitmap, mark: Option<&Bitmap>, opts: &Options, out: &Output) -> Result<Vec<u8>, String> {
    out.encode(&watermark::apply(src, mark, opts, &font_bytes()))
}

impl WatermarkWin {
    pub fn picked(&mut self, slot: u8, paths: Vec<PathBuf>) {
        let Some(first) = paths.first().cloned() else { return };
        match slot {
            1 => {
                self.out.folder = first.to_string_lossy().into_owned();
                self.message.clear();
            }
            2 => {
                self.image_path = first.to_string_lossy().into_owned();
                self.changed();
            }
            _ => {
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
                self.changed();
            }
        }
    }

    fn changed(&mut self) {
        self.message.clear();
        self.dirty = true;
    }

    /// `HasValidWatermark` (`IWVM:153-155`).
    pub fn valid(&self) -> bool {
        match self.opts.kind {
            Kind::Text => !self.opts.text.trim().is_empty(),
            Kind::Image => Path::new(&self.image_path).is_file(),
        }
    }

    /// `CanApply` (`IWVM:146-147`).
    pub fn can_apply(&self) -> bool {
        !self.run.busy() && !self.list.items.is_empty() && self.valid() && self.out.ready()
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
        if let Some(r) = self.preview_job.take() {
            tw::replace_texture(gpu, &mut self.preview, r.as_ref().map(|(b, _)| b));
            self.preview_size = r.map(|(_, (w, h))| format!("{w} × {h}")).unwrap_or_default();
        }
        match self.run.take() {
            Some(Ok(files)) => {
                if let Some(f) = files.first() {
                    self.requests.push(ToolRequest::Reveal(f.clone()));
                }
            }
            Some(Err(e)) => {
                log::warn!("Image watermark: failed to watermark images: {e}");
                self.message = e;
            }
            None => {}
        }
        let inner = full.shrink(16.0);
        let body = Rect::from_min_max(inner.min, pos2(inner.max.x, inner.max.y - CONTROL_H - 12.0));
        let c0 = Rect::from_min_size(body.min, vec2(340.0, body.height()));
        let c1 = Rect::from_min_size(pos2(c0.max.x + 12.0, body.min.y), vec2(360.0, body.height()));
        let c2 = Rect::from_min_max(pos2(c1.max.x + 12.0, body.min.y), body.max);

        let before = self.list.selected_item();
        let (add, remove, _) = tw::list_panel(ui, &sx, c0, &mut self.list, true);
        if add {
            self.requests.push(ToolRequest::Pick { slot: 0, pick: Pick::Images { title: "Add images", many: true } });
        }
        if remove {
            self.list.remove_selected();
            self.list.select_only((!self.list.items.is_empty()).then_some(0));
            self.changed();
        }
        if self.list.selected_item() != before {
            self.dirty = true;
        }

        // The options column scrolls (`IW.axaml:72-191`).
        let msg_h = if self.message.trim().is_empty() { 0.0 } else { 12.0 + 24.0 + ui.painter().layout(self.message.clone(), tw::font(true), sx.text, c1.width() - 24.0).size().y };
        let total = panel_height(self.opts.kind) + 12.0 + self.out.height() + msg_h;
        let (mut opts, mut out) = (self.opts.clone(), self.out.clone());
        let (image_path, message) = (self.image_path.clone(), self.message.clone());
        let mut asks: (bool, bool, bool) = (false, false, false);
        tw::scroll_column(ui, c1, ui.scope_id().with("iw-column"), total, |ui, at| {
            let w = if total > c1.height() { c1.width() - 14.0 } else { c1.width() };
            asks.0 = watermark_panel(ui, &sx, at, w, &mut opts, &image_path);
            let oy = at.y + panel_height(opts.kind) + 12.0;
            let ev = tw::output_panel(ui, &sx, pos2(at.x, oy), w, &mut out, true);
            asks.1 = ev.browse;
            asks.2 = ev.changed;
            if !message.trim().is_empty() {
                tw::message(ui, &sx, pos2(at.x, oy + out.height() + 12.0), w, &message);
            }
        });
        if opts != self.opts {
            self.opts = opts;
            self.changed();
        }
        if out != self.out {
            self.out = out;
            if asks.2 {
                self.changed();
            } else {
                self.message.clear();
            }
        }
        if asks.0 {
            self.requests.push(ToolRequest::Pick { slot: 2, pick: Pick::Images { title: "Select image", many: false } });
        }
        if asks.1 {
            let start = Some(PathBuf::from(&self.out.folder)).filter(|d| d.is_dir());
            self.requests.push(ToolRequest::Pick { slot: 1, pick: Pick::Folder { title: "Choose output folder", start } });
        }

        let path = self.preview_file().map(|p| p.to_string_lossy().into_owned()).unwrap_or_default();
        tw::preview_pane(ui, &sx, c2, &path, &self.preview_size, self.preview, self.preview_job.busy(), !self.list.items.is_empty());

        if tw::action_button(ui, &sx, inner, "stamp", "Apply watermark", self.can_apply()) {
            let (files, opts, out) = (self.list.items.clone(), self.opts.clone(), self.out.clone());
            let mark_path = (opts.kind == Kind::Image).then(|| PathBuf::from(&self.image_path));
            self.message.clear();
            let ext = out.extension();
            self.run.start(ui.ctx(), std::time::Duration::ZERO, tw::guarded(move || {
                let mark = mark_path.as_deref().and_then(tw::load);
                tw::batch(&files, &out, ext, |src| watermark_one(src, mark.as_ref(), &opts, &out))
            }));
        }
        if std::mem::take(&mut self.dirty) {
            self.refresh(ui.ctx(), gpu);
        }
        std::mem::take(&mut self.requests)
    }

    /// RefreshPreviewAsync (`IWVM:342-406`).
    fn refresh(&mut self, ctx: &egui::Context, gpu: &mut Gpu) {
        let Some(file) = self.preview_file().filter(|f| f.is_file()).cloned() else {
            self.preview_job.cancel();
            tw::replace_texture(gpu, &mut self.preview, None);
            self.preview_size.clear();
            return;
        };
        let (source, mark, opts, out) = (self.source.clone(), self.mark.clone(), self.opts.clone(), self.out.clone());
        let mark_path = (opts.kind == Kind::Image).then(|| PathBuf::from(&self.image_path)).filter(|p| p.is_file());
        self.preview_job.start(ctx, tw::PREVIEW_DELAY, move || {
            let src = source.get(&file)?;
            let m = mark_path.as_deref().and_then(|p| mark.get(p));
            let shown = watermark::preview(&src, m.as_deref(), &opts, &font_bytes(), 1600);
            Some((out.preview(shown), (src.width(), src.height())))
        });
    }

    #[cfg(test)]
    pub fn wait_preview(&mut self, gpu: &mut Gpu) -> bool {
        let t = std::time::Instant::now();
        while t.elapsed() < std::time::Duration::from_secs(10) {
            if let Some(r) = self.preview_job.take() {
                tw::replace_texture(gpu, &mut self.preview, r.as_ref().map(|(b, _)| b));
                self.preview_size = r.as_ref().map(|(_, (w, h))| format!("{w} × {h}")).unwrap_or_default();
                return r.is_some();
            }
            std::thread::sleep(std::time::Duration::from_millis(5));
        }
        false
    }
}

/// A labelled slider with its value and unit on the right (columns 110,*,Auto).
#[allow(clippy::too_many_arguments)]
fn slider_row(ui: &mut egui::Ui, sx: &Sx, c: Rect, y: f32, text: &str, value: &mut i64, min: i64, max: i64, unit: &str) {
    tw::label(ui.painter(), Rect::from_min_size(pos2(c.min.x, y), vec2(110.0, 32.0)), text, sx, false);
    let shown = format!("{value}{unit}");
    let pw = tw::text_w(ui, &shown, &tw::font(true)).max(40.0);
    tw::slider(ui, sx, Rect::from_min_max(pos2(c.min.x + 120.0, y), pos2(c.max.x - pw - 10.0, y + 32.0)), ui.scope_id().with(("iw-slider", text)), value, min, max, true);
    ui.painter().text(pos2(c.max.x, y + 16.0), Align2::RIGHT_CENTER, shown, tw::font(true), sx.text);
}

/// The watermark panel (`IW.axaml:75-151`). Returns whether "Browse..." (image) was clicked.
fn watermark_panel(ui: &mut egui::Ui, sx: &Sx, at: Pos2, w: f32, o: &mut Options, image_path: &str) -> bool {
    let r = Rect::from_min_size(at, vec2(w, panel_height(o.kind)));
    tw::panel(ui.painter(), r, sx);
    let c = r.shrink(17.0);
    tw::heading(ui.painter(), Rect::from_min_size(c.min, vec2(c.width(), HEADING_H)), "Watermark", sx);
    let mut y = c.min.y + HEADING_H + 10.0;
    let field = |y: f32| Rect::from_min_max(pos2(c.min.x + 120.0, y), pos2(c.max.x, y + CONTROL_H));
    let label = |ui: &egui::Ui, y: f32, h: f32, text: &str| tw::label(ui.painter(), Rect::from_min_size(pos2(c.min.x, y), vec2(110.0, h)), text, sx, false);
    label(ui, y, CONTROL_H, "Watermark type");
    if let Some(i) = tw::combo(ui, sx, field(y), ui.scope_id().with("iw-kind"), (o.kind == Kind::Image) as usize, &["Text", "Image"], &[], true) {
        o.kind = if i == 1 { Kind::Image } else { Kind::Text };
    }
    y += CONTROL_H + 10.0;
    let mut browse = false;
    match o.kind {
        Kind::Text => {
            label(ui, y, CONTROL_H, "Text");
            tw::text_box(ui, sx, field(y), ui.scope_id().with("iw-text"), &mut o.text, "", true);
            y += CONTROL_H + 10.0;
            label(ui, y, CONTROL_H, "Font size");
            let mut size = o.text_size.round() as i64;
            if tw::number(ui, sx, field(y), ui.scope_id().with("iw-size"), &mut size, 1, 500, true) {
                o.text_size = size as f32;
            }
            y += CONTROL_H + 10.0;
            label(ui, y, CONTROL_H, "Color");
            tw::colour(ui, sx, Rect::from_min_size(field(y).min, vec2(70.0, CONTROL_H)), ui.scope_id().with("iw-colour"), &mut o.text_color, true);
            y += CONTROL_H + 10.0;
        }
        Kind::Image => {
            label(ui, y, CONTROL_H, "Image");
            let bw = tw::button_w(ui, None, "Browse...");
            let br = Rect::from_min_size(pos2(c.max.x - bw, y), vec2(bw, CONTROL_H));
            tw::path_text(ui.painter(), Rect::from_min_max(pos2(c.min.x + 118.0, y), pos2(br.min.x - 8.0, br.max.y)), image_path, sx);
            browse = tw::button(ui, sx, br, ui.scope_id().with("iw-browse-image"), None, "Browse...", true).clicked();
            y += CONTROL_H + 10.0;
            slider_row(ui, sx, c, y, "Scale", &mut o.image_scale, 1, 100, "%");
            y += 32.0 + 10.0;
        }
    }
    label(ui, y, CONTROL_H, "Position");
    let p = Position::ALL.iter().position(|v| *v == o.position).unwrap_or(8);
    if let Some(i) = tw::combo(ui, sx, field(y), ui.scope_id().with("iw-position"), p, &POSITIONS, &[], true) {
        o.position = Position::ALL[i];
    }
    y += CONTROL_H + 10.0;
    label(ui, y, CONTROL_H, "Margin");
    tw::number(ui, sx, field(y), ui.scope_id().with("iw-margin"), &mut o.margin, 0, 10000, true);
    y += CONTROL_H + 10.0;
    slider_row(ui, sx, c, y, "Opacity", &mut o.opacity, 0, 100, "%");
    y += 32.0 + 10.0;
    let mut rot = o.rotation.round() as i64;
    slider_row(ui, sx, c, y, "Rotation", &mut rot, -180, 180, "°");
    o.rotation = rot as f32;
    browse
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_watermark_needs_text_or_an_image_file() {
        let mut w = WatermarkWin::default();
        assert!(w.valid(), "default text");
        w.opts.text = "  ".into();
        assert!(!w.valid());
        w.opts.kind = Kind::Image;
        assert!(!w.valid(), "no image chosen");
        w.picked(2, vec![PathBuf::from(r"C:\Windows\System32\does-not-exist.png")]);
        assert!(!w.valid());
    }

    #[test]
    fn applying_writes_watermarked_files() {
        if fonts().is_empty() {
            return;
        }
        let dir = std::env::temp_dir().join(format!("lawyerx-test-watermark-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let a = dir.join("photo.png");
        std::fs::write(&a, lx_core::encode::png_bytes(&Bitmap::filled(400, 300, [0, 0, 0, 255]), lx_core::encode::PngEffort::Fast).unwrap()).unwrap();
        let mut w = WatermarkWin::default();
        w.picked(0, vec![a.clone()]);
        assert!(w.can_apply());
        let (opts, out) = (w.opts.clone(), w.out.clone());
        let files = tw::batch(&[a], &out, "png", |src| watermark_one(src, None, &opts, &out)).unwrap();
        assert_eq!(files, vec![dir.join("photo_watermarked.png")]);
        let back = lx_core::encode::decode_png(&std::fs::read(&files[0]).unwrap()).unwrap();
        let lit = (200..400).flat_map(|x| (200..300).map(move |y| (x, y))).filter(|&(x, y)| back.pixel(x, y)[0] > 100).count();
        assert!(lit > 100, "white text bottom right");
        let _ = std::fs::remove_dir_all(&dir);
    }
}
