//! ShareX's Image converter (ShareX.Tools/Tools/ImageConverter): images saved as PNG, JPEG,
//! WebP, GIF or BMP with each format's options, under a file name template, with a preview of
//! the converted image. Spec: docs/port/image-tools-spec.md section 4.

use crate::editor::Gpu;
use crate::sx::Sx;
use crate::toolwin::{self as tw, ImageList, LastImage, Pick, ToolRequest, Worker, CONTROL_H, HEADING_H, LINE_H};
use egui::{pos2, vec2, Align2, Pos2, Rect, TextureId};
use lx_core::imagetools::convert::{self, Depth, Format, GifQuality, Options, PngFilter, Subsampling};
use lx_core::imagetools::{draw, fit_long_side, Sampling};
use lx_core::Bitmap;
use std::path::PathBuf;

const FORMATS: [&str; 5] = ["PNG", "JPEG", "WebP", "GIF", "BMP"];
const DEPTHS: [Depth; 3] = [Depth::Automatic, Depth::Bit32, Depth::Bit24];
const DEPTH_NAMES: [&str; 3] = ["Automatically detect", "32 bit", "24 bit"];
const FILTERS: [PngFilter; 6] = [PngFilter::Automatic, PngFilter::None, PngFilter::Sub, PngFilter::Up, PngFilter::Average, PngFilter::Paeth];
const FILTER_NAMES: [&str; 6] = ["Automatic (all filters)", "No filtering", "Sub (left pixel)", "Up (pixel above)", "Average (left and above)", "Paeth (prediction)"];
const SUBSAMPLINGS: [Subsampling; 3] = [Subsampling::S420, Subsampling::S422, Subsampling::S444];
const SUBSAMPLING_NAMES: [&str; 3] = ["4:2:0 (smaller files)", "4:2:2 (balanced)", "4:4:4 (full color resolution)"];
const GIF_NAMES: [&str; 5] = [
    "Default .NET encoding (Fast encoding but average quality)",
    "Octree quantizer 256 colors (Slow encoding but better quality)",
    "Octree quantizer 16 colors",
    "Palette quantizer grayscale 256 colors",
    "Adaptive quantizer 256 colors",
];
const EFFORT_HINT: &str = "Lower values encode faster. Higher values produce smaller files. All values preserve image quality.";
const PNG_LEVEL_HINT: &str = "0 = no compression, 1 = fastest, 9 = smallest files. All levels are lossless.";
const SUBSAMPLING_HINT: &str = "4:4:4 preserves more color detail around text and sharp edges, but usually produces larger files.";

pub struct ConverterWin {
    pub list: ImageList,
    pub opts: Options,
    pub template: String,
    pub folder: String,
    pub message: String,
    source: LastImage,
    preview: Option<(TextureId, (u32, u32))>,
    preview_size: String,
    preview_job: Worker<Option<(Bitmap, (u32, u32))>>,
    run: Worker<Result<Vec<PathBuf>, String>>,
    dirty: bool,
    requests: Vec<ToolRequest>,
}

impl Default for ConverterWin {
    /// ImageConverterViewModel's defaults (`CVVM:66-105`).
    fn default() -> Self {
        Self {
            list: ImageList::default(),
            opts: Options::default(),
            template: "$filename_converted".into(),
            folder: String::new(),
            message: String::new(),
            source: LastImage::default(),
            preview: None,
            preview_size: String::new(),
            preview_job: Worker::default(),
            run: Worker::default(),
            dirty: false,
            requests: Vec::new(),
        }
    }
}

/// `HasBackgroundColor` (`CVVM:160`).
pub fn has_background(o: &Options) -> bool {
    o.format == Format::Jpeg || o.format == Format::Png && o.png_depth != Depth::Bit32 || o.format == Format::Bmp && o.bmp_depth != Depth::Bit32
}

/// A tooltip over `r`.
fn tip(ui: &egui::Ui, r: Rect, id: egui::Id, text: &str) {
    ui.interact(r, id, egui::Sense::hover()).on_hover_text(text);
}

/// The Output panel's height for these options (`CV.axaml:74-153`).
fn output_height(o: &Options) -> f32 {
    let label_combo = LINE_H + 8.0 + CONTROL_H;
    let row2 = match o.format {
        Format::Webp => 32.0 + 10.0 + 32.0,
        Format::Jpeg => 32.0,
        Format::Png => 3.0 * label_combo + 2.0 * 8.0,
        Format::Bmp | Format::Gif => label_combo,
    };
    let row3 = if o.format == Format::Jpeg { 10.0 + label_combo } else { 0.0 };
    let row4 = if has_background(o) { 10.0 + CONTROL_H } else { 0.0 };
    1.0 + 16.0 + HEADING_H + 10.0 + CONTROL_H + 10.0 + row2 + row3 + row4 + 10.0 + LINE_H + 10.0 + CONTROL_H + 16.0 + 1.0
}

/// The folder panel's height.
const FOLDER_H: f32 = 1.0 + 16.0 + CONTROL_H + 16.0 + 1.0;

impl ConverterWin {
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
        if self.list.selected_item().is_none() {
            self.list.select_only((!self.list.items.is_empty()).then_some(0));
        }
        self.message.clear();
        self.dirty = true;
    }

    /// `CanConvert` (`CVVM:162-163`). WebP cannot be written yet.
    pub fn can_convert(&self) -> bool {
        !self.run.busy() && !self.list.items.is_empty() && std::path::Path::new(&self.folder).is_dir() && !self.template.trim().is_empty() && self.opts.format.can_encode()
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
                log::warn!("Image converter: failed to convert images: {e}");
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

        // The options column scrolls (`CV.axaml:72-169`).
        let msg_h = if self.message.trim().is_empty() { 0.0 } else { 12.0 + 24.0 + ui.painter().layout(self.message.clone(), tw::font(true), sx.text, c1.width() - 24.0).size().y };
        let total = output_height(&self.opts) + 12.0 + FOLDER_H + msg_h;
        let mut browse = false;
        let mut opts = self.opts.clone();
        let mut template = self.template.clone();
        let (folder, message) = (self.folder.clone(), self.message.clone());
        tw::scroll_column(ui, c1, ui.scope_id().with("cv-column"), total, |ui, at| {
            let w = if total > c1.height() { c1.width() - 14.0 } else { c1.width() };
            output_panel(ui, &sx, at, w, &mut opts, &mut template);
            let fy = at.y + output_height(&opts) + 12.0;
            let fr = Rect::from_min_size(pos2(at.x, fy), vec2(w, FOLDER_H));
            tw::panel(ui.painter(), fr, &sx);
            let c = fr.shrink(17.0);
            let bw = tw::button_w(ui, None, "Browse...");
            let br = Rect::from_min_size(pos2(c.max.x - bw, c.min.y), vec2(bw, CONTROL_H));
            tw::path_text(ui.painter(), Rect::from_min_max(c.min, pos2(br.min.x - 8.0, c.max.y)), &folder, &sx);
            browse = tw::button(ui, &sx, br, ui.scope_id().with("cv-browse"), None, "Browse...", true).clicked();
            if !message.trim().is_empty() {
                tw::message(ui, &sx, pos2(at.x, fr.max.y + 12.0), w, &message);
            }
        });
        if opts != self.opts {
            self.opts = opts;
            self.message.clear();
            self.dirty = true;
        }
        if template != self.template {
            self.template = template;
            self.message.clear();
        }
        if browse {
            let start = Some(PathBuf::from(&self.folder)).filter(|d| d.is_dir());
            self.requests.push(ToolRequest::Pick { slot: 1, pick: Pick::Folder { title: "Choose output folder", start } });
        }

        let path = self.preview_file().map(|p| p.to_string_lossy().into_owned()).unwrap_or_default();
        tw::preview_pane(ui, &sx, c2, &path, &self.preview_size, self.preview, self.preview_job.busy(), !self.list.items.is_empty());

        if tw::action_button(ui, &sx, inner, "refresh", "Convert images", self.can_convert()) {
            let (files, opts) = (self.list.items.clone(), self.opts.clone());
            let out = tw::Output { template: self.template.clone(), folder: self.folder.clone(), ..tw::Output::new("") };
            self.message.clear();
            self.run.start(ui.ctx(), std::time::Duration::ZERO, tw::guarded(move || tw::batch(&files, &out, opts.format.extension(), |src| convert::encode(src, &opts))));
        }
        if std::mem::take(&mut self.dirty) {
            self.refresh(ui.ctx(), gpu);
        }
        std::mem::take(&mut self.requests)
    }

    /// RefreshPreviewAsync (`CVVM:341-409`): the converted image, at most 1600 px.
    fn refresh(&mut self, ctx: &egui::Context, gpu: &mut Gpu) {
        let Some(file) = self.preview_file().filter(|f| f.is_file()).cloned() else {
            self.preview_job.cancel();
            tw::replace_texture(gpu, &mut self.preview, None);
            self.preview_size.clear();
            return;
        };
        let (source, opts) = (self.source.clone(), self.opts.clone());
        self.preview_job.start(ctx, tw::PREVIEW_DELAY, move || {
            let src = source.get(&file)?;
            let (w, h) = fit_long_side(src.width(), src.height(), 1600);
            let small = if (w, h) == (src.width(), src.height()) { (*src).clone() } else { draw::scaled(&src, w, h, Sampling::CatmullRom) };
            // An image that cannot be encoded shows no preview (`CVVM:394-401`).
            let shown = convert::preview(&small, &opts).ok()?;
            Some((shown, (src.width(), src.height())))
        });
    }

    #[cfg(test)]
    pub fn refresh_soon(&mut self) {
        self.dirty = true;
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

/// A label over a combo, 8 apart; returns the choice.
#[allow(clippy::too_many_arguments)]
fn labelled_combo(ui: &mut egui::Ui, sx: &Sx, x: f32, y: &mut f32, w: f32, text: &str, hint: Option<&str>, selected: usize, options: &[&str]) -> Option<usize> {
    let lr = Rect::from_min_size(pos2(x, *y), vec2(w, LINE_H));
    tw::label(ui.painter(), lr, text, sx, false);
    *y += LINE_H + 8.0;
    let cr = Rect::from_min_size(pos2(x, *y), vec2(w, CONTROL_H));
    if let Some(h) = hint {
        tip(ui, lr, ui.scope_id().with(("cv-tip", text)), h);
    }
    let picked = tw::combo(ui, sx, cr, ui.scope_id().with(("cv-combo", text)), selected, options, &[], true);
    if let Some(h) = hint {
        if ui.rect_contains_pointer(cr) {
            tip(ui, cr, ui.scope_id().with(("cv-tip2", text)), h);
        }
    }
    *y += CONTROL_H;
    picked
}

/// A labelled slider with its value on the right (columns 110,*,Auto).
#[allow(clippy::too_many_arguments)]
fn slider_row(ui: &mut egui::Ui, sx: &Sx, c: Rect, y: f32, text: &str, value: &mut i64, suffix: &str, hint: Option<&str>) {
    let lr = Rect::from_min_size(pos2(c.min.x, y), vec2(110.0, 32.0));
    tw::label(ui.painter(), lr, text, sx, false);
    let shown = format!("{value}{suffix}");
    let pw = tw::text_w(ui, &shown, &tw::font(true)).max(40.0);
    let sr = Rect::from_min_max(pos2(c.min.x + 120.0, y), pos2(c.max.x - pw - 10.0, y + 32.0));
    tw::slider(ui, sx, sr, ui.scope_id().with(("cv-slider", text)), value, 0, 100, true);
    ui.painter().text(pos2(c.max.x, y + 16.0), Align2::RIGHT_CENTER, shown, tw::font(true), sx.text);
    if let Some(h) = hint {
        tip(ui, lr, ui.scope_id().with(("cv-stip", text)), h);
    }
}

/// The Output panel (`CV.axaml:74-153`).
fn output_panel(ui: &mut egui::Ui, sx: &Sx, at: Pos2, w: f32, o: &mut Options, template: &mut String) {
    let r = Rect::from_min_size(at, vec2(w, output_height(o)));
    tw::panel(ui.painter(), r, sx);
    let c = r.shrink(17.0);
    tw::heading(ui.painter(), Rect::from_min_size(c.min, vec2(c.width(), HEADING_H)), "Output", sx);
    let mut y = c.min.y + HEADING_H + 10.0;
    tw::label(ui.painter(), Rect::from_min_size(pos2(c.min.x, y), vec2(110.0, CONTROL_H)), "Output format:", sx, false);
    let current = Format::ALL.iter().position(|f| *f == o.format).unwrap_or(0);
    let available: Vec<bool> = Format::ALL.iter().map(|f| f.can_encode()).collect();
    if let Some(i) = tw::combo(ui, sx, Rect::from_min_max(pos2(c.min.x + 120.0, y), pos2(c.max.x, y + CONTROL_H)), ui.scope_id().with("cv-format"), current, &FORMATS, &available, true) {
        o.format = Format::ALL[i];
    }
    y += CONTROL_H + 10.0;
    match o.format {
        Format::Webp | Format::Jpeg => {
            if o.format == Format::Webp {
                let mut lossless = o.webp_lossless;
                tw::check(ui, sx, pos2(c.min.x, y + 16.0), ui.scope_id().with("cv-lossless"), "Lossless", &mut lossless, true, true);
                o.webp_lossless = lossless;
                y += 32.0 + 10.0;
            }
            if o.format == Format::Webp && o.webp_lossless {
                let mut e = o.webp_effort as i64;
                slider_row(ui, sx, c, y, "Compression effort:", &mut e, "", Some(EFFORT_HINT));
                o.webp_effort = e as u8;
            } else {
                let mut q = o.quality as i64;
                slider_row(ui, sx, c, y, "Quality:", &mut q, "%", None);
                o.quality = q as u8;
            }
            y += 32.0;
        }
        Format::Png => {
            let d = DEPTHS.iter().position(|v| *v == o.png_depth).unwrap_or(0);
            if let Some(i) = labelled_combo(ui, sx, c.min.x, &mut y, c.width(), "PNG bit depth:", None, d, &DEPTH_NAMES) {
                o.png_depth = DEPTHS[i];
            }
            y += 8.0;
            let levels: Vec<String> = (0..10).map(|n| n.to_string()).collect();
            let levels: Vec<&str> = levels.iter().map(String::as_str).collect();
            if let Some(i) = labelled_combo(ui, sx, c.min.x, &mut y, c.width(), "PNG compression level:", Some(PNG_LEVEL_HINT), o.png_level.min(9) as usize, &levels) {
                o.png_level = i as u8;
            }
            y += 8.0;
            let f = FILTERS.iter().position(|v| *v == o.png_filter).unwrap_or(0);
            if let Some(i) = labelled_combo(ui, sx, c.min.x, &mut y, c.width(), "PNG filter:", None, f, &FILTER_NAMES) {
                o.png_filter = FILTERS[i];
            }
        }
        Format::Bmp => {
            let d = DEPTHS.iter().position(|v| *v == o.bmp_depth).unwrap_or(2);
            if let Some(i) = labelled_combo(ui, sx, c.min.x, &mut y, c.width(), "BMP bit depth:", None, d, &DEPTH_NAMES) {
                o.bmp_depth = DEPTHS[i];
            }
        }
        Format::Gif => {
            let q = GifQuality::ALL.iter().position(|v| *v == o.gif_quality).unwrap_or(4);
            if let Some(i) = labelled_combo(ui, sx, c.min.x, &mut y, c.width(), "Quality:", None, q, &GIF_NAMES) {
                o.gif_quality = GifQuality::ALL[i];
            }
        }
    }
    if o.format == Format::Jpeg {
        y += 10.0;
        let s = SUBSAMPLINGS.iter().position(|v| *v == o.subsampling).unwrap_or(0);
        if let Some(i) = labelled_combo(ui, sx, c.min.x, &mut y, c.width(), "JPEG chroma subsampling:", Some(SUBSAMPLING_HINT), s, &SUBSAMPLING_NAMES) {
            o.subsampling = SUBSAMPLINGS[i];
        }
    }
    if has_background(o) {
        y += 10.0;
        tw::label(ui.painter(), Rect::from_min_size(pos2(c.min.x, y), vec2(110.0, CONTROL_H)), "Background color:", sx, false);
        tw::colour(ui, sx, Rect::from_min_max(pos2(c.min.x + 120.0, y), pos2(c.max.x, y + CONTROL_H)), ui.scope_id().with("cv-background"), &mut o.background, true);
        y += CONTROL_H;
    }
    y += 10.0;
    tw::label(ui.painter(), Rect::from_min_size(pos2(c.min.x, y), vec2(c.width(), LINE_H)), "File name template:", sx, false);
    y += LINE_H + 10.0;
    tw::text_box(ui, sx, Rect::from_min_size(pos2(c.min.x, y), vec2(c.width(), CONTROL_H)), ui.scope_id().with("cv-template"), template, "", true);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn background_shows_only_where_the_output_has_no_alpha() {
        let mut o = Options::default();
        assert!(has_background(&o), "PNG automatic");
        o.png_depth = Depth::Bit32;
        assert!(!has_background(&o));
        o.format = Format::Jpeg;
        assert!(has_background(&o));
        o.format = Format::Gif;
        assert!(!has_background(&o));
        o.format = Format::Bmp;
        assert!(has_background(&o), "BMP 24 bit by default");
        o.bmp_depth = Depth::Bit32;
        assert!(!has_background(&o));
    }

    #[test]
    fn converting_writes_each_format() {
        let dir = std::env::temp_dir().join(format!("lawyerx-test-converter-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let a = dir.join("shot.png");
        std::fs::write(&a, lx_core::encode::png_bytes(&Bitmap::filled(30, 20, [9, 90, 200, 255]), lx_core::encode::PngEffort::Fast).unwrap()).unwrap();
        let mut w = ConverterWin::default();
        w.picked(0, vec![a.clone()]);
        assert!(w.can_convert());
        w.opts.format = Format::Webp;
        assert!(w.can_convert(), "WebP is written too");
        let out = tw::Output { template: w.template.clone(), folder: w.folder.clone(), ..tw::Output::new("") };
        for f in [Format::Png, Format::Jpeg, Format::Gif, Format::Bmp, Format::Webp] {
            let opts = Options { format: f, ..Default::default() };
            let files = tw::batch(std::slice::from_ref(&a), &out, f.extension(), |src| convert::encode(src, &opts)).unwrap();
            assert_eq!(files, vec![dir.join(format!("shot_converted.{}", f.extension()))]);
            assert!(std::fs::metadata(&files[0]).unwrap().len() > 20);
        }
        let _ = std::fs::remove_dir_all(&dir);
    }
}
