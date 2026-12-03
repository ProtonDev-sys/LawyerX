//! What ShareX's image tool windows share (ShareX.Tools; spec docs/port/image-tools-spec.md
//! section 0): the tool panels and text styles of ToolStyles.axaml, controls at ShareX's base
//! sizes (buttons, text, number and combo boxes 40 high, stretched to their column), the image
//! list with its toolbar and drop hint, the preview pane with ShareX's comparison slider, a
//! background worker, and the requests a tool window sends (file pickers, opening a folder).
//!
//! The eight windows are one `Dialog::Tool(Tool)` each; `Tools` holds them.

use crate::editor::Gpu;
use crate::icons;
use crate::menus::{self, Entry as MenuEntry, Popup};
use crate::settings::Settings;
use crate::sx::Sx;
use crate::theme;
use egui::{pos2, vec2, Align2, Color32, CornerRadius, FontId, Id, Pos2, Rect, Response, Sense, Stroke, StrokeKind, TextureId};
use lx_core::Bitmap;
use std::path::PathBuf;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex};

/// ShareX's image tools, in the order of the Tools menu.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Tool {
    IconConverter,
    ImageCombiner,
    ImageComparer,
    ImageConverter,
    ImageResizer,
    ImageSplitter,
    ImageThumbnailer,
    ImageWatermark,
}

impl Tool {
    pub fn title(self) -> &'static str {
        match self {
            Tool::IconConverter => "LawyerX - Icon converter",
            Tool::ImageCombiner => "LawyerX - Image combiner",
            Tool::ImageComparer => "LawyerX - Image comparer",
            Tool::ImageConverter => "LawyerX - Image converter",
            Tool::ImageResizer => "LawyerX - Image resizer",
            Tool::ImageSplitter => "LawyerX - Image splitter",
            Tool::ImageThumbnailer => "LawyerX - Image thumbnailer",
            Tool::ImageWatermark => "LawyerX - Image watermark",
        }
    }

    /// Width and height in points, as the .axaml (the splitter sizes its height to its content).
    pub fn size(self) -> (f32, f32) {
        match self {
            Tool::IconConverter => (860.0, 570.0),
            Tool::ImageCombiner => (980.0, 650.0),
            Tool::ImageComparer => (1180.0, 760.0),
            Tool::ImageConverter => (1180.0, 650.0),
            Tool::ImageResizer => (1180.0, 650.0),
            Tool::ImageSplitter => (680.0, crate::imgsplitter::HEIGHT),
            Tool::ImageThumbnailer => (900.0, 590.0),
            Tool::ImageWatermark => (1220.0, 700.0),
        }
    }

    /// MinWidth and MinHeight.
    pub fn min_size(self) -> (f32, f32) {
        match self {
            Tool::IconConverter => (720.0, 500.0),
            Tool::ImageCombiner => (820.0, 560.0),
            Tool::ImageComparer => (900.0, 600.0),
            Tool::ImageConverter | Tool::ImageResizer => (960.0, 560.0),
            Tool::ImageSplitter => (580.0, crate::imgsplitter::HEIGHT),
            Tool::ImageThumbnailer => (760.0, 520.0),
            Tool::ImageWatermark => (1000.0, 600.0),
        }
    }
}

/// A file or folder picker a tool window asks for.
#[derive(Clone, Debug, PartialEq)]
pub enum Pick {
    /// Images ("All images"), one or many.
    Images { title: &'static str, many: bool },
    Folder { title: &'static str, start: Option<PathBuf> },
    /// The Icon converter's "Save icon as" (an .ico named after the image).
    SaveIcon { name: String },
}

/// What a tool window asks of the app.
#[derive(Clone, Debug)]
pub enum ToolRequest {
    /// Show a picker; the answer comes back through `Tools::picked` with `slot`.
    Pick { slot: u8, pick: Pick },
    /// Open the folder with this file selected (`FileHelpers.OpenFolderWithFile`).
    Reveal(PathBuf),
    /// Run the after-capture tasks on this image (`UploadManager.RunImageTask`).
    RunImageTask(Arc<Bitmap>),
    SaveSettings,
}

pub const IMAGE_FILTER: &str = "*.png;*.jpg;*.jpeg;*.jpe;*.jfif;*.gif;*.bmp;*.dib;*.tif;*.tiff;*.webp;*.ico;*.heic;*.heif;*.avif";

/// Shows a picker (blocks until it closes) and returns what was chosen.
pub fn run_pick(owner: isize, pick: &Pick) -> Vec<PathBuf> {
    use lx_platform::os::wins;
    match pick {
        Pick::Images { title, many: true } => wins::pick_files(owner, title, "All images", IMAGE_FILTER),
        Pick::Images { title, many: false } => wins::pick_file(owner, title, "All images", IMAGE_FILTER).into_iter().collect(),
        Pick::Folder { title, start } => wins::pick_folder(owner, title, start.as_deref()).into_iter().collect(),
        Pick::SaveIcon { name } => wins::save_file(owner, "Save icon as", name, None, &[("Icon file", "*.ico")], 0, "ico").into_iter().collect(),
    }
}

/// The tool windows. Each starts fresh when it opens, as ShareX makes a new window each time.
#[derive(Default)]
pub struct Tools {
    pub combiner: crate::imgcombiner::CombinerWin,
    pub resizer: crate::imgresizer::ResizerWin,
    pub converter: crate::imgconverter::ConverterWin,
    pub thumbnailer: crate::imgthumbnailer::ThumbnailerWin,
    pub watermark: crate::imgwatermark::WatermarkWin,
    pub icon: crate::iconconverter::IconWin,
    pub comparer: crate::imgcomparer::ComparerWin,
    pub splitter: crate::imgsplitter::SplitterWin,
}

impl Tools {
    pub fn show(&mut self, t: Tool, ui: &mut egui::Ui, gpu: &mut Gpu, s: &mut Settings, dark: bool) -> Vec<ToolRequest> {
        match t {
            Tool::ImageCombiner => self.combiner.show(ui, gpu, s, dark),
            Tool::ImageResizer => self.resizer.show(ui, gpu, dark),
            Tool::ImageConverter => self.converter.show(ui, gpu, dark),
            Tool::ImageThumbnailer => self.thumbnailer.show(ui, dark),
            Tool::ImageWatermark => self.watermark.show(ui, gpu, dark),
            Tool::ImageSplitter => self.splitter.show(ui, dark),
            Tool::IconConverter => self.icon.show(ui, gpu, dark),
            Tool::ImageComparer => self.comparer.show(ui, gpu, dark),
        }
    }

    pub fn picked(&mut self, t: Tool, slot: u8, paths: Vec<PathBuf>) {
        match t {
            Tool::ImageCombiner => self.combiner.picked(paths),
            Tool::ImageResizer => self.resizer.picked(slot, paths),
            Tool::ImageConverter => self.converter.picked(slot, paths),
            Tool::ImageThumbnailer => self.thumbnailer.picked(slot, paths),
            Tool::ImageWatermark => self.watermark.picked(slot, paths),
            Tool::ImageSplitter => self.splitter.picked(slot, paths),
            Tool::IconConverter => self.icon.picked(slot, paths),
            Tool::ImageComparer => self.comparer.picked(slot, paths),
        }
    }

    /// The window closed: the next one starts fresh (its textures went with its surface).
    pub fn closed(&mut self, t: Tool) {
        match t {
            Tool::ImageCombiner => self.combiner = Default::default(),
            Tool::ImageResizer => self.resizer = Default::default(),
            Tool::ImageConverter => self.converter = Default::default(),
            Tool::ImageThumbnailer => self.thumbnailer = Default::default(),
            Tool::ImageWatermark => self.watermark = Default::default(),
            Tool::ImageSplitter => self.splitter = Default::default(),
            Tool::IconConverter => self.icon = Default::default(),
            Tool::ImageComparer => self.comparer = Default::default(),
        }
    }
}

// ---- background work ----

/// A finished job's version and result (`None` if it panicked).
type Slot<T> = Arc<Mutex<Option<(u64, Option<T>)>>>;

/// A job on its own thread; only the newest one's result is kept (ShareX's `_previewVersion`).
/// A job that panics ends as no result, so nothing stays busy.
pub struct Worker<T> {
    slot: Slot<T>,
    /// The version wanted now; `u64::MAX` once the window is gone.
    latest: Arc<AtomicU64>,
    version: u64,
    busy: bool,
}

impl<T> Default for Worker<T> {
    fn default() -> Self {
        Self { slot: Arc::new(Mutex::new(None)), latest: Arc::new(AtomicU64::new(0)), version: 0, busy: false }
    }
}

impl<T> Drop for Worker<T> {
    fn drop(&mut self) {
        self.latest.store(u64::MAX, Ordering::Relaxed);
    }
}

impl<T: Send + 'static> Worker<T> {
    /// Starts `job`, `delay` from now; any earlier job's result is dropped, and an earlier job
    /// still waiting does not run.
    pub fn start(&mut self, ctx: &egui::Context, delay: std::time::Duration, job: impl FnOnce() -> T + Send + 'static) {
        self.version += 1;
        self.busy = true;
        self.latest.store(self.version, Ordering::Relaxed);
        let (slot, latest, version, ctx) = (self.slot.clone(), self.latest.clone(), self.version, ctx.clone());
        std::thread::spawn(move || {
            if !delay.is_zero() {
                std::thread::sleep(delay);
            }
            if latest.load(Ordering::Relaxed) != version {
                return;
            }
            let out = std::panic::catch_unwind(std::panic::AssertUnwindSafe(job)).ok();
            if let Ok(mut s) = slot.lock() {
                // Checked under the lock, so an older job never replaces a newer result.
                if latest.load(Ordering::Relaxed) == version {
                    *s = Some((version, out));
                }
            }
            ctx.request_repaint();
        });
    }

    /// Drops whatever is running.
    pub fn cancel(&mut self) {
        self.version += 1;
        self.latest.store(self.version, Ordering::Relaxed);
        self.busy = false;
    }

    /// The newest job's result, once (`None` also when it failed: then it is no longer busy).
    pub fn take(&mut self) -> Option<T> {
        let mut s = self.slot.lock().ok()?;
        match s.take() {
            Some((v, out)) if v == self.version => {
                self.busy = false;
                out
            }
            _ => None,
        }
    }

    pub fn busy(&self) -> bool {
        self.busy
    }
}

/// A job whose panic becomes an error message, so the window can say it failed as ShareX
/// shows the exception's message.
pub fn guarded<T>(job: impl FnOnce() -> Result<T, String> + Send + 'static) -> impl FnOnce() -> Result<T, String> + Send + 'static {
    move || {
        std::panic::catch_unwind(std::panic::AssertUnwindSafe(job)).unwrap_or_else(|e| {
            let why = e.downcast_ref::<&str>().map(|s| s.to_string()).or_else(|| e.downcast_ref::<String>().cloned()).unwrap_or_else(|| "unexpected error".into());
            Err(why)
        })
    }
}

/// Reads an image file (Windows Imaging Component).
pub fn load(path: &std::path::Path) -> Option<Bitmap> {
    lx_platform::os::image::load(path).map_err(|e| log::warn!("could not read {}: {e}", path.display())).ok()
}

/// A texture for a preview, replacing (and freeing) the old one.
pub fn replace_texture(gpu: &mut Gpu, slot: &mut Option<(TextureId, (u32, u32))>, bitmap: Option<&Bitmap>) {
    if let Some((old, _)) = slot.take() {
        gpu.free(old);
    }
    if let Some(b) = bitmap {
        *slot = gpu.upload(b, false).map(|t| (t, (b.width(), b.height())));
    }
}

/// Files dropped on the window this frame.
pub fn dropped(ui: &egui::Ui) -> Vec<PathBuf> {
    ui.input(|i| i.raw.dropped_files.iter().map(|f| f.path().to_path_buf()).collect())
}

/// The folder of `p`, as `Path.GetDirectoryName`.
pub fn folder_of(p: &std::path::Path) -> String {
    p.parent().map(|d| d.to_string_lossy().into_owned()).unwrap_or_default()
}

/// Indices of files that still exist (`files.Where(File.Exists)`).
pub fn existing(paths: Vec<PathBuf>) -> Vec<PathBuf> {
    paths.into_iter().filter(|p| p.is_file()).collect()
}

// ---- looks (ToolStyles.axaml, ControlStyles.axaml) ----

pub const CONTROL_H: f32 = 40.0;
pub const NOT_YET: &str = "Not in LawyerX yet";

pub fn font(semibold: bool) -> FontId {
    if semibold {
        theme::semibold(13.0)
    } else {
        theme::ui(13.0)
    }
}

pub fn text_w(ui: &egui::Ui, text: &str, f: &FontId) -> f32 {
    ui.painter().layout_no_wrap(text.to_string(), f.clone(), Color32::WHITE).size().x
}

fn dim(c: Color32) -> Color32 {
    c.gamma_multiply(0.35)
}

/// `Border.tool-panel` without its padding.
pub fn panel(p: &egui::Painter, r: Rect, sx: &Sx) {
    p.rect_filled(r, CornerRadius::same(4), sx.bg_panel);
    p.rect_stroke(r, CornerRadius::same(4), Stroke::new(1.0, sx.border), StrokeKind::Inside);
}

/// `TextBlock.section-heading`: 15 SemiBold `Text`, centred in `r` vertically.
pub fn heading(p: &egui::Painter, r: Rect, text: &str, sx: &Sx) {
    p.text(pos2(r.min.x, r.center().y), Align2::LEFT_CENTER, text, theme::semibold(15.0), sx.text);
}

/// Height of a section heading line.
pub const HEADING_H: f32 = 20.0;
/// Height of a 13 px text line.
pub const LINE_H: f32 = 17.0;

/// `TextBlock.row-label` (Normal, secondary) or any one-line text, left, centred vertically.
pub fn label(p: &egui::Painter, r: Rect, text: &str, sx: &Sx, semibold: bool) {
    let f = font(semibold);
    p.text(pos2(r.min.x, r.center().y), Align2::LEFT_CENTER, crate::mainwin::truncate(p, text, f.clone(), r.width().max(1.0)), f, sx.text_secondary);
}

/// `TextBlock.path-text`: Normal, secondary, trimmed with an ellipsis.
pub fn path_text(p: &egui::Painter, r: Rect, text: &str, sx: &Sx) {
    label(p, r, text, sx, false);
}

/// A centred icon over a line or two of text, not hit-testable (the empty hints).
pub fn hint(p: &egui::Painter, r: Rect, icon: &str, size: f32, lines: &[(&str, FontId, Color32)], gap: f32, sx: &Sx) {
    let total = size + lines.len() as f32 * (gap + LINE_H);
    let mut y = r.center().y - total / 2.0;
    icons::modern(p, icon, Rect::from_min_size(pos2(r.center().x - size / 2.0, y), vec2(size, size)), size, sx.text_secondary);
    y += size;
    for (t, f, c) in lines {
        y += gap;
        p.text(pos2(r.center().x, y + LINE_H / 2.0), Align2::CENTER_CENTER, *t, f.clone(), *c);
        y += LINE_H;
    }
}

/// The natural width of a button with an optional 13 px icon and text (padding 10, icon 8 from
/// the text).
pub fn button_w(ui: &egui::Ui, icon: Option<&str>, text: &str) -> f32 {
    let tw = if text.is_empty() { 0.0 } else { text_w(ui, text, &font(false)) };
    let iw = if icon.is_some() { 13.0 } else { 0.0 };
    let gap = if icon.is_some() && !text.is_empty() { 8.0 } else { 0.0 };
    10.0 + iw + gap + tw + 10.0
}

/// A ShareX button (`CS:86-197`): 40 high, control fill, hover fill, 1 px border, 4 px
/// corners, Normal text; 35 % opacity when disabled.
pub fn button(ui: &mut egui::Ui, sx: &Sx, r: Rect, id: Id, icon: Option<&str>, text: &str, enabled: bool) -> Response {
    let resp = ui.interact(r, id, if enabled { Sense::click() } else { Sense::hover() });
    let p = ui.painter();
    p.rect_filled(r, CornerRadius::same(4), if enabled && resp.hovered() { sx.control_hover } else { sx.control });
    p.rect_stroke(r, CornerRadius::same(4), Stroke::new(1.0, sx.control_border), StrokeKind::Inside);
    let ink = if enabled { sx.text } else { dim(sx.text) };
    let f = font(false);
    let tw = if text.is_empty() { 0.0 } else { text_w(ui, text, &f) };
    let iw = if icon.is_some() { 13.0 } else { 0.0 };
    let gap = if icon.is_some() && !text.is_empty() { 8.0 } else { 0.0 };
    let mut x = r.center().x - (iw + gap + tw) / 2.0;
    if let Some(i) = icon {
        icons::modern(ui.painter(), i, Rect::from_min_size(pos2(x, r.center().y - 6.5), vec2(13.0, 13.0)), 13.0, ink);
        x += iw + gap;
    }
    if !text.is_empty() {
        ui.painter().text(pos2(x, r.center().y), Align2::LEFT_CENTER, text, f, ink);
    }
    resp
}

/// A rect of `w` x `h` with its right edge at `right`, centred on `cy`.
pub fn right_of(right: f32, cy: f32, w: f32, h: f32) -> Rect {
    Rect::from_min_size(pos2(right - w, cy - h / 2.0), vec2(w, h))
}

/// A text box (`CS:520-570`): 40 high, padding 8,6, focus keeps the normal border.
pub fn text_box(ui: &mut egui::Ui, sx: &Sx, r: Rect, id: Id, value: &mut String, placeholder: &str, enabled: bool) -> bool {
    let hovered = ui.rect_contains_pointer(r);
    ui.painter().rect_filled(r, CornerRadius::same(4), if enabled && hovered { sx.control_hover } else { sx.control });
    ui.painter().rect_stroke(r, CornerRadius::same(4), Stroke::new(1.0, sx.control_border), StrokeKind::Inside);
    let mut child = ui.new_child(egui::UiBuilder::new().max_rect(r).id_salt(id));
    child.visuals_mut().selection.bg_fill = sx.accent;
    child.visuals_mut().selection.stroke = Stroke::new(1.0, sx.on_accent);
    let mut edit = egui::TextEdit::singleline(value)
        .id(id)
        .font(font(false))
        .text_color(if enabled { sx.text } else { dim(sx.text) })
        .frame(egui::Frame::NONE)
        .margin(egui::Margin::symmetric(8, 6))
        .align(Align2::LEFT_CENTER)
        .desired_width(r.width())
        .min_size(r.size());
    if !placeholder.is_empty() {
        edit = edit.hint_text(egui::RichText::new(placeholder).color(dim(sx.text)));
    }
    child.add_enabled(enabled, edit).changed()
}

/// A number box (NumericUpDown, `CS:732-825`): 40 high, the value centred, up and down
/// buttons 18 wide on the right. Whole numbers between `min` and `max`.
#[allow(clippy::too_many_arguments)]
pub fn number(ui: &mut egui::Ui, sx: &Sx, r: Rect, id: Id, value: &mut i64, min: i64, max: i64, enabled: bool) -> bool {
    let before = *value;
    let hovered = ui.rect_contains_pointer(r);
    let p = ui.painter().clone();
    p.rect_filled(r, CornerRadius::same(4), if enabled && hovered { sx.control_hover } else { sx.control });
    p.rect_stroke(r, CornerRadius::same(4), Stroke::new(1.0, sx.border), StrokeKind::Inside);
    let spin = Rect::from_min_max(pos2(r.max.x - 19.0, r.min.y + 1.0), pos2(r.max.x - 1.0, r.max.y - 1.0));
    let field = Rect::from_min_max(r.min, pos2(spin.min.x, r.max.y));
    // While typing the text is kept as typed; otherwise it shows the value.
    let te_id = id.with("text");
    let focused = ui.memory(|m| m.has_focus(te_id));
    let mut text = if focused { ui.data(|d| d.get_temp::<String>(id)).unwrap_or_else(|| value.to_string()) } else { value.to_string() };
    let mut child = ui.new_child(egui::UiBuilder::new().max_rect(field).id_salt(id));
    child.visuals_mut().selection.bg_fill = sx.accent;
    let out = child.add_enabled(
        enabled,
        egui::TextEdit::singleline(&mut text)
            .id(te_id)
            .font(font(false))
            .text_color(if enabled { sx.text } else { dim(sx.text) })
            .frame(egui::Frame::NONE)
            .margin(egui::Margin::symmetric(8, 0))
            .align(Align2::CENTER_CENTER)
            .desired_width(field.width())
            .min_size(field.size()),
    );
    if out.changed() {
        if let Ok(v) = text.trim().parse::<i64>() {
            *value = v.clamp(min, max);
        }
    }
    if out.has_focus() {
        ui.data_mut(|d| d.insert_temp(id, text));
    } else if out.lost_focus() {
        ui.data_mut(|d| d.remove::<String>(id));
    }
    let halves = [(Rect::from_min_max(spin.min, pos2(spin.max.x, spin.center().y)), 1, "chevron-up"), (Rect::from_min_max(pos2(spin.min.x, spin.center().y), spin.max), -1, "chevron-down")];
    for (rect, dir, icon) in halves {
        let resp = ui.interact(rect, id.with(icon), if enabled { Sense::click() } else { Sense::hover() });
        p.rect_filled(rect, CornerRadius::ZERO, if enabled && resp.hovered() { sx.control_hover } else { sx.control_disabled });
        icons::modern(&p, icon, rect, 10.0, if enabled { sx.text } else { dim(sx.text) });
        if resp.clicked() {
            *value = (*value + dir).clamp(min, max);
        }
    }
    // The wheel spins while the box has focus (Avalonia's ButtonSpinner), one step a notch.
    if enabled && hovered && focused {
        let steps: i64 = ui.input(|i| i.events.iter().map(|e| if let egui::Event::MouseWheel { delta, .. } = e { delta.y.signum() as i64 } else { 0 }).sum());
        if steps != 0 {
            *value = (*value + steps).clamp(min, max);
            ui.data_mut(|d| d.insert_temp(id, value.to_string()));
        }
    }
    *value != before
}

/// A drop-down (ComboBox, `CS:607-654`): 40 high, padding 8,6, a chevron on the right; its
/// list is a popup of the choices. `available[i]` false greys a choice out ("Not in LawyerX
/// yet"). Returns the choice made.
#[allow(clippy::too_many_arguments)]
pub fn combo(ui: &mut egui::Ui, sx: &Sx, r: Rect, id: Id, selected: usize, options: &[&str], available: &[bool], enabled: bool) -> Option<usize> {
    let resp = ui.interact(r, id, if enabled { Sense::click() } else { Sense::hover() });
    let p = ui.painter();
    p.rect_filled(r, CornerRadius::same(4), if enabled && resp.hovered() { sx.control_hover } else { sx.control });
    p.rect_stroke(r, CornerRadius::same(4), Stroke::new(1.0, sx.control_border), StrokeKind::Inside);
    let ink = if enabled { sx.text } else { dim(sx.text) };
    let f = font(false);
    let shown = options.get(selected).copied().unwrap_or("");
    p.text(pos2(r.min.x + 12.0, r.center().y), Align2::LEFT_CENTER, crate::mainwin::truncate(p, shown, f.clone(), r.width() - 44.0), f, ink);
    icons::modern(p, "chevron-down", Rect::from_min_size(pos2(r.max.x - 12.0 - 12.0, r.min.y), vec2(12.0, r.height())), 12.0, ink);
    let pid = id.with("popup");
    // A press on the box dismisses the open list; its click must not open it again.
    let closed_id = id.with("closed-by-press");
    if resp.clicked() && ui.data_mut(|d| d.remove_temp::<bool>(closed_id)).is_some() {
        return None;
    }
    if !ui.input(|i| i.pointer.any_down()) && !resp.clicked() {
        ui.data_mut(|d| d.remove::<bool>(closed_id));
    }
    if resp.clicked() {
        let entries = options
            .iter()
            .enumerate()
            .map(|(i, o)| {
                let ok = available.get(i).copied().unwrap_or(true);
                MenuEntry::Item { icon: None, label: if ok { o.to_string() } else { format!("{o}  (not in LawyerX yet)") }, shortcut: String::new(), checked: Some(i == selected), enabled: ok, action: i as u32 }
            })
            .collect();
        ui.data_mut(|d| d.insert_temp(pid, Popup::new(pid, r.left_bottom() + vec2(0.0, 2.0), entries)));
        return None;
    }
    let mut popup = ui.data(|d| d.get_temp::<Popup>(pid))?;
    match menus::show(ui.ctx(), &mut popup, sx.dark) {
        menus::Outcome::Open => {
            ui.data_mut(|d| d.insert_temp(pid, popup));
            None
        }
        menus::Outcome::Chose(a) => {
            ui.data_mut(|d| d.remove::<Popup>(pid));
            (a as usize != selected).then_some(a as usize)
        }
        menus::Outcome::Dismissed => {
            ui.data_mut(|d| d.remove::<Popup>(pid));
            if ui.rect_contains_pointer(r) {
                ui.data_mut(|d| d.insert_temp(closed_id, true));
            }
            None
        }
    }
}

/// A check box (Fluent, `CS:841-878`): a 20 px box with 4 px corners, accent filled with a
/// check when on, its text 8 to the right. Returns true when toggled.
pub fn check(ui: &mut egui::Ui, sx: &Sx, at: Pos2, id: Id, text: &str, value: &mut bool, semibold: bool, enabled: bool) -> bool {
    let f = font(semibold);
    let w = 20.0 + 8.0 + text_w(ui, text, &f);
    let r = Rect::from_min_size(pos2(at.x, at.y - 16.0), vec2(w, 32.0));
    let resp = ui.interact(r, id, if enabled { Sense::click() } else { Sense::hover() });
    if resp.clicked() {
        *value = !*value;
    }
    let p = ui.painter();
    let b = Rect::from_center_size(pos2(r.min.x + 10.0, at.y), vec2(20.0, 20.0));
    let hover = enabled && resp.hovered();
    if *value {
        p.rect_filled(b, CornerRadius::same(4), if enabled { if hover { sx.accent_end } else { sx.accent } } else { dim(sx.accent) });
        icons::modern(p, "check", b, 14.0, sx.on_accent);
    } else {
        p.rect_filled(b, CornerRadius::same(4), if hover { sx.control_hover } else { sx.control });
        p.rect_stroke(b, CornerRadius::same(4), Stroke::new(1.0, if hover { sx.accent_border } else { sx.text_secondary.gamma_multiply(0.8) }), StrokeKind::Inside);
    }
    p.text(pos2(b.max.x + 8.0, at.y), Align2::LEFT_CENTER, text, f, if enabled { sx.text } else { dim(sx.text) });
    resp.clicked()
}

/// A radio button (Fluent, `CS:880-893`): a 20 px circle, accent filled with a dot when on.
/// Returns true when clicked while off.
#[allow(clippy::too_many_arguments)]
pub fn radio(ui: &mut egui::Ui, sx: &Sx, at: Pos2, id: Id, text: &str, on: bool, f: FontId, enabled: bool) -> (bool, f32) {
    let w = 20.0 + 8.0 + text_w(ui, text, &f);
    let r = Rect::from_min_size(pos2(at.x, at.y - 16.0), vec2(w, 32.0));
    let resp = ui.interact(r, id, if enabled { Sense::click() } else { Sense::hover() });
    let p = ui.painter();
    let c = pos2(r.min.x + 10.0, at.y);
    let hover = enabled && resp.hovered();
    if on {
        p.circle_filled(c, 10.0, if hover { sx.accent_end } else { sx.accent });
        p.circle_filled(c, if hover { 5.0 } else { 4.0 }, sx.on_accent);
    } else {
        p.circle_filled(c, 10.0, sx.control);
        p.circle_stroke(c, 9.5, Stroke::new(1.0, if hover { sx.accent_border } else { sx.text_secondary.gamma_multiply(0.8) }));
    }
    p.text(pos2(c.x + 18.0, at.y), Align2::LEFT_CENTER, text, f, if enabled { sx.text } else { dim(sx.text) });
    (resp.clicked() && !on, w)
}

/// A slider (`CS:827-839`): a 4 px track filled with `Accent.Border` up to the value, and a
/// 20 px thumb with a control-coloured ring. Whole numbers.
#[allow(clippy::too_many_arguments)]
pub fn slider(ui: &mut egui::Ui, sx: &Sx, r: Rect, id: Id, value: &mut i64, min: i64, max: i64, enabled: bool) -> bool {
    let before = *value;
    let resp = ui.interact(r, id, if enabled { Sense::click_and_drag() } else { Sense::hover() });
    let (x0, x1) = (r.min.x + 10.0, r.max.x - 10.0);
    if let Some(pos) = resp.interact_pointer_pos().filter(|_| resp.dragged() || resp.clicked() || resp.is_pointer_button_down_on()) {
        let t = ((pos.x - x0) / (x1 - x0).max(1.0)).clamp(0.0, 1.0);
        *value = (min as f32 + t * (max - min) as f32).round() as i64;
    }
    let t = (*value - min) as f32 / (max - min).max(1) as f32;
    let tx = x0 + t * (x1 - x0);
    let p = ui.painter();
    let track = Rect::from_min_max(pos2(x0, r.center().y - 2.0), pos2(x1, r.center().y + 2.0));
    p.rect_filled(track, CornerRadius::same(2), sx.control_disabled);
    p.rect_filled(Rect::from_min_max(track.min, pos2(tx, track.max.y)), CornerRadius::same(2), if enabled { sx.accent_border } else { dim(sx.accent_border) });
    let c = pos2(tx, r.center().y);
    p.circle_filled(c, 10.0, sx.control);
    p.circle_filled(c, if enabled && resp.hovered() { 7.0 } else { 6.0 }, if enabled { sx.accent_border } else { dim(sx.accent_border) });
    *value != before
}

/// Avalonia's ColorPicker as a swatch button (no alpha): a click opens a colour picker below
/// it. `rgb` is R, G, B.
pub fn colour(ui: &mut egui::Ui, sx: &Sx, r: Rect, id: Id, rgb: &mut [u8; 3], enabled: bool) -> bool {
    let resp = ui.interact(r, id, if enabled { Sense::click() } else { Sense::hover() });
    let p = ui.painter();
    p.rect_filled(r, CornerRadius::same(4), if enabled && resp.hovered() { sx.control_hover } else { sx.control });
    p.rect_stroke(r, CornerRadius::same(4), Stroke::new(1.0, sx.control_border), StrokeKind::Inside);
    let sw = Rect::from_min_max(r.min + vec2(6.0, 6.0), pos2(r.max.x - 30.0, r.max.y - 6.0));
    p.rect_filled(sw, CornerRadius::same(2), Color32::from_rgb(rgb[0], rgb[1], rgb[2]));
    p.rect_stroke(sw, CornerRadius::same(2), Stroke::new(1.0, sx.border), StrokeKind::Inside);
    icons::modern(p, "chevron-down", Rect::from_min_size(pos2(r.max.x - 24.0, r.min.y), vec2(12.0, r.height())), 12.0, if enabled { sx.text } else { dim(sx.text) });
    // Open, and the pass it was last drawn in: a swatch that was hidden closes its picker.
    let open_id = id.with("open");
    let pass = ui.ctx().cumulative_pass_nr();
    let mut open = ui.data(|d| d.get_temp::<(bool, u64)>(open_id)).is_some_and(|(o, at)| o && at + 1 >= pass);
    if resp.clicked() {
        open = !open;
    }
    let mut changed = false;
    if open {
        let mut c = Color32::from_rgb(rgb[0], rgb[1], rgb[2]);
        let area = egui::Area::new(id.with("area")).order(egui::Order::Foreground).fixed_pos(r.left_bottom() + vec2(0.0, 4.0)).fade_in(false).show(ui.ctx(), |ui| {
            egui::Frame::new().fill(sx.bg_menu).stroke(Stroke::new(1.0, sx.border)).corner_radius(CornerRadius::same(6)).inner_margin(egui::Margin::same(8)).show(ui, |ui| {
                if egui::color_picker::color_picker_color32(ui, &mut c, egui::color_picker::Alpha::Opaque) {
                    *rgb = [c.r(), c.g(), c.b()];
                    changed = true;
                }
            });
        });
        let outside = ui.input(|i| i.pointer.any_pressed()) && !area.response.contains_pointer() && !resp.contains_pointer();
        if outside || ui.input(|i| i.key_pressed(egui::Key::Escape)) {
            open = false;
        }
    }
    ui.data_mut(|d| d.insert_temp(open_id, (open, pass)));
    changed
}

/// The message panel under a tool's options (a `tool-panel`, padding 12, wrapped text).
pub fn message(ui: &egui::Ui, sx: &Sx, at: Pos2, w: f32, text: &str) -> f32 {
    let p = ui.painter();
    let galley = p.layout(text.to_string(), font(true), sx.text_secondary, w - 24.0);
    let r = Rect::from_min_size(at, vec2(w, galley.size().y + 24.0));
    panel(p, r, sx);
    p.galley(r.min + vec2(12.0, 12.0), galley, sx.text_secondary);
    r.height()
}

// ---- the image list ----

/// The list of images (a ListBox with `SelectionMode="Multiple"`, Avalonia's rules): a click
/// selects one row, Ctrl+click adds or removes a row, Shift+click selects the range from the
/// last row clicked.
#[derive(Default)]
pub struct ImageList {
    pub items: Vec<PathBuf>,
    /// Selected rows, in the order they were selected; the first is `SelectedItem`.
    pub selected: Vec<usize>,
    /// The row Shift+click ranges from.
    anchor: Option<usize>,
}

/// Fluent ListBoxItem padding 12,9,12,12 around the template's 4,3 margin and a 17 px line.
pub const ROW_H: f32 = 9.0 + 3.0 + LINE_H + 3.0 + 12.0;

impl ImageList {
    pub fn selected_item(&self) -> Option<usize> {
        self.selected.first().copied()
    }

    /// Appends files that exist (duplicates kept, as ShareX). Returns how many.
    pub fn add(&mut self, paths: Vec<PathBuf>) -> usize {
        let paths = existing(paths);
        let n = paths.len();
        self.items.extend(paths);
        n
    }

    pub fn can_remove(&self) -> bool {
        !self.selected.is_empty()
    }

    /// Removes the selected rows (`ICVM:150-165`).
    pub fn remove_selected(&mut self) {
        let mut gone = self.selected.clone();
        gone.sort_unstable();
        for i in gone.into_iter().rev() {
            if i < self.items.len() {
                self.items.remove(i);
            }
        }
        self.selected.clear();
        self.anchor = None;
    }

    /// Selects one row only (the item ShareX sets as SelectedItem).
    pub fn select_only(&mut self, i: Option<usize>) {
        self.selected = i.filter(|i| *i < self.items.len()).into_iter().collect();
        self.anchor = self.selected.first().copied();
    }

    /// A click on row `i` with these modifiers (Avalonia's SelectingItemsControl).
    pub fn click(&mut self, i: usize, ctrl: bool, shift: bool) {
        if shift {
            let a = self.anchor.filter(|a| *a < self.items.len()).unwrap_or(i);
            self.selected = if a <= i { (a..=i).collect() } else { (i..=a).rev().collect() };
        } else if ctrl {
            if self.selected.contains(&i) {
                self.selected.retain(|s| *s != i);
            } else {
                self.selected.push(i);
            }
            self.anchor = Some(i);
        } else {
            self.selected = vec![i];
            self.anchor = Some(i);
        }
    }

    /// Moves the selected item by `by` (-1 up, 1 down), keeping it selected.
    pub fn move_selected(&mut self, by: isize) -> bool {
        let Some(i) = self.selected_item() else { return false };
        let j = i as isize + by;
        if j < 0 || j as usize >= self.items.len() {
            return false;
        }
        let j = j as usize;
        self.items.swap(i, j);
        for s in &mut self.selected {
            if *s == i {
                *s = j;
            } else if *s == j {
                *s = i;
            }
        }
        true
    }

    /// Draws the list in `r`. Returns true when the selection changed.
    pub fn show(&mut self, ui: &mut egui::Ui, sx: &Sx, r: Rect, id: Id, semibold: bool) -> bool {
        let mut changed = false;
        let mut child = ui.new_child(egui::UiBuilder::new().max_rect(r).id_salt(id));
        child.set_clip_rect(r.intersect(ui.clip_rect()));
        egui::ScrollArea::vertical().id_salt(id).auto_shrink([false, false]).show(&mut child, |ui| {
            let w = ui.available_width();
            for i in 0..self.items.len() {
                let (row, resp) = ui.allocate_exact_size(vec2(w, ROW_H), Sense::click());
                let on = self.selected.contains(&i);
                let p = ui.painter();
                if on {
                    p.rect_filled(row, CornerRadius::same(3), sx.accent);
                    p.rect_stroke(row, CornerRadius::same(3), Stroke::new(1.0, sx.accent_border), StrokeKind::Inside);
                } else if resp.hovered() {
                    p.rect_filled(row, CornerRadius::same(3), sx.control_hover);
                }
                let ink = if on { sx.on_accent } else { sx.text };
                let icon_ink = if on { sx.on_accent } else { sx.text_secondary };
                // Content: padding 12,9 then the template's margin 4,3.
                let cy = row.min.y + 9.0 + 3.0 + LINE_H / 2.0;
                let x = row.min.x + 12.0 + 4.0;
                icons::modern(p, "image", Rect::from_min_size(pos2(x, cy - 6.5), vec2(13.0, 13.0)), 13.0, icon_ink);
                let f = font(semibold);
                let text = self.items[i].to_string_lossy();
                let tw = row.max.x - 12.0 - 4.0 - (x + 13.0 + 10.0);
                p.text(pos2(x + 13.0 + 10.0, cy), Align2::LEFT_CENTER, crate::mainwin::truncate(p, &text, f.clone(), tw.max(1.0)), f, ink);
                if resp.clicked() {
                    let m = ui.input(|i| i.modifiers);
                    self.click(i, m.command || m.ctrl, m.shift);
                    changed = true;
                }
            }
        });
        changed
    }
}

/// The list column of the Resizer, Converter, Thumbnailer and Watermark (`IR.axaml:24-70`):
/// `Add...`, remove and the count above the list or its drop hint. Returns (add clicked,
/// remove clicked, selection changed).
pub fn list_panel(ui: &mut egui::Ui, sx: &Sx, r: Rect, list: &mut ImageList, semibold: bool) -> (bool, bool, bool) {
    panel(ui.painter(), r, sx);
    let inner = r.shrink(12.0);
    let add_w = button_w(ui, Some("plus"), "Add...");
    let add = button(ui, sx, Rect::from_min_size(inner.min, vec2(add_w, CONTROL_H)), ui.scope_id().with("tw-add"), Some("plus"), "Add...", true).clicked();
    let rm_r = Rect::from_min_size(pos2(inner.min.x + add_w + 8.0, inner.min.y), vec2(button_w(ui, Some("trash"), ""), CONTROL_H));
    let remove = button(ui, sx, rm_r, ui.scope_id().with("tw-remove"), Some("trash"), "", list.can_remove()).clicked();
    let count = count_text(list.items.len());
    let f = font(semibold);
    ui.painter().text(pos2(inner.max.x, inner.min.y + CONTROL_H / 2.0), Align2::RIGHT_CENTER, count, f.clone(), sx.text_secondary);
    let body = Rect::from_min_max(pos2(inner.min.x, inner.min.y + CONTROL_H + 10.0), inner.max);
    let changed = list.show(ui, sx, body, ui.scope_id().with("tw-list"), semibold);
    if list.items.is_empty() {
        hint(ui.painter(), body, "drag-drop-upload", 42.0, &[("Drop images here or use the Add button", f, sx.text_secondary)], 8.0, sx);
    }
    (add, remove, changed)
}

/// "{0} image" / "{0} images".
pub fn count_text(n: usize) -> String {
    if n == 1 {
        format!("{n} image")
    } else {
        format!("{n} images")
    }
}

// ---- the preview ----

/// ImageComparisonSlider's checkerboard (`SLD:210-243`): 12 px cells, #EBEBEB and #CDCDCD.
pub fn checker(p: &egui::Painter, r: Rect) {
    p.rect_filled(r, CornerRadius::ZERO, Color32::from_rgb(0xEB, 0xEB, 0xEB));
    let dark = Color32::from_rgb(0xCD, 0xCD, 0xCD);
    let p = p.with_clip_rect(r.intersect(p.clip_rect()));
    let mut y = r.min.y;
    let mut row = 0;
    while y < r.max.y {
        let mut x = r.min.x + if row % 2 == 1 { 0.0 } else { 12.0 };
        while x < r.max.x {
            p.rect_filled(Rect::from_min_size(pos2(x, y), vec2(12.0, 12.0)), CornerRadius::ZERO, dark);
            x += 24.0;
        }
        y += 12.0;
        row += 1;
    }
}

/// GetImageBounds (`SLD:245-271`): the image fitted in `bounds`, never enlarged when
/// `down_only`, centred on whole points.
pub fn image_bounds(bounds: Rect, size: (u32, u32), down_only: bool) -> Rect {
    let (iw, ih) = (size.0 as f32, size.1 as f32);
    if iw <= 0.0 || ih <= 0.0 || bounds.width() <= 0.0 || bounds.height() <= 0.0 {
        return bounds;
    }
    let mut s = (bounds.width() / iw).min(bounds.height() / ih);
    if down_only {
        s = s.min(1.0);
    }
    let (w, h) = (iw * s, ih * s);
    let l = (bounds.min.x + (bounds.width() - w) / 2.0).round();
    let t = (bounds.min.y + (bounds.height() - h) / 2.0).round();
    let r = (bounds.min.x + (bounds.width() + w) / 2.0).round();
    let b = (bounds.min.y + (bounds.height() + h) / 2.0).round();
    Rect::from_min_max(pos2(l, t), pos2(l + (r - l).max(1.0), t + (b - t).max(1.0)))
}

fn uv() -> Rect {
    Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0))
}

/// The comparison slider (`SLD:125-159`): one image fitted over the checkerboard, or two with
/// the left one shown left of a draggable divider. Returns the new divider position.
pub fn comparison(ui: &mut egui::Ui, r: Rect, id: Id, left: Option<(TextureId, (u32, u32))>, right: Option<(TextureId, (u32, u32))>, position: f32, down_only: bool) -> f32 {
    let size = (left.map(|l| l.1 .0).unwrap_or(0).max(right.map(|l| l.1 .0).unwrap_or(0)), left.map(|l| l.1 .1).unwrap_or(0).max(right.map(|l| l.1 .1).unwrap_or(0)));
    let ib = image_bounds(r, size, down_only);
    let p = ui.painter().with_clip_rect(r.intersect(ui.clip_rect()));
    let mut position = position;
    match (left, right) {
        (None, None) => {}
        (Some(one), None) | (None, Some(one)) => {
            checker(&p, ib);
            p.image(one.0, ib, uv(), Color32::WHITE);
        }
        (Some(l), Some(rt)) => {
            let resp = ui.interact(r, id, Sense::click_and_drag());
            if resp.hovered() || resp.dragged() {
                ui.ctx().set_cursor_icon(egui::CursorIcon::ResizeHorizontal);
            }
            if let Some(pos) = resp.interact_pointer_pos().filter(|_| resp.is_pointer_button_down_on() || resp.dragged() || resp.clicked()) {
                position = if ib.width() <= 0.0 { 0.5 } else { ((pos.x - ib.min.x) / ib.width()).clamp(0.0, 1.0) };
            }
            checker(&p, ib);
            p.image(rt.0, ib, uv(), Color32::WHITE);
            let sx = (ib.min.x + ib.width() * position).round();
            let clip = Rect::from_min_max(ib.min, pos2(sx.max(ib.min.x), ib.max.y));
            let pl = p.with_clip_rect(clip.intersect(p.clip_rect()));
            checker(&pl, ib);
            pl.image(l.0, ib, uv(), Color32::WHITE);
            // The divider and handle (`SLD:273-292`).
            let white = Stroke::new(2.0, Color32::WHITE);
            p.line_segment([pos2(sx, ib.min.y), pos2(sx, ib.max.y)], white);
            let h = Rect::from_min_size(pos2(sx - 17.0, ib.center().y - 26.0), vec2(34.0, 52.0));
            p.rect_filled(h, CornerRadius::same(16), Color32::from_rgba_unmultiplied(35, 35, 35, 230));
            p.rect_stroke(h, CornerRadius::same(16), white, StrokeKind::Middle);
            for dx in [-5.0, 5.0] {
                p.line_segment([pos2(sx + dx, h.min.y + 17.0), pos2(sx + dx, h.max.y - 17.0)], white);
            }
        }
    }
    position
}

/// An indeterminate 4 px progress bar along the top of `r` (Fluent ProgressBar).
pub fn progress(ui: &egui::Ui, sx: &Sx, r: Rect) {
    let bar = Rect::from_min_size(r.min, vec2(r.width(), 4.0));
    let t = (ui.input(|i| i.time) % 1.6 / 1.6) as f32;
    let seg = r.width() * 0.4;
    let x = r.min.x - seg + t * (r.width() + seg);
    let p = ui.painter().with_clip_rect(bar.intersect(ui.clip_rect()));
    p.rect_filled(Rect::from_min_size(pos2(x, bar.min.y), vec2(seg, 4.0)), CornerRadius::same(2), sx.accent);
    ui.ctx().request_repaint();
}

/// The preview pane of the Resizer, Converter and Watermark (`IR.axaml:72-106`).
#[allow(clippy::too_many_arguments)]
pub fn preview_pane(ui: &mut egui::Ui, sx: &Sx, r: Rect, path: &str, size_text: &str, tex: Option<(TextureId, (u32, u32))>, loading: bool, has_images: bool) {
    panel(ui.painter(), r, sx);
    let header = Rect::from_min_size(r.min, vec2(r.width(), 10.0 + LINE_H + 10.0));
    let p = ui.painter();
    p.rect_filled(header.shrink(1.0), CornerRadius { nw: 3, ne: 3, sw: 0, se: 0 }, sx.bg_toolbar);
    p.hline(header.x_range(), header.max.y - 0.5, Stroke::new(1.0, sx.border));
    let f = font(true);
    let sw = if size_text.is_empty() { 0.0 } else { text_w(ui, size_text, &f) + 10.0 };
    path_text(p, Rect::from_min_max(pos2(header.min.x + 12.0, header.min.y), pos2(header.max.x - 12.0 - sw, header.max.y)), path, sx);
    p.text(pos2(header.max.x - 12.0, header.center().y), Align2::RIGHT_CENTER, size_text, f, sx.text_secondary);
    let body = Rect::from_min_max(pos2(r.min.x + 1.0, header.max.y), pos2(r.max.x - 1.0, r.max.y - 1.0));
    if let Some(t) = tex {
        let area = body.shrink(12.0);
        comparison(ui, area, ui.scope_id().with("tw-preview"), None, Some(t), 0.5, true);
        // The click would open ShareX's image viewer.
        ui.interact(area, ui.scope_id().with("tw-preview-click"), Sense::hover()).on_hover_text(NOT_YET);
    }
    if !has_images {
        icons::modern(ui.painter(), "image", Rect::from_center_size(body.center(), vec2(54.0, 54.0)), 54.0, sx.text_secondary);
    }
    if loading {
        progress(ui, sx, body);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_list_removes_and_moves_like_sharex() {
        let mut l = ImageList { items: ["a", "b", "c", "d"].iter().map(PathBuf::from).collect(), ..Default::default() };
        // A click selects one row; Ctrl adds; Shift ranges from the last click.
        l.click(1, false, false);
        l.click(3, false, false);
        assert_eq!(l.selected, vec![3]);
        l.click(0, true, false);
        assert_eq!(l.selected, vec![3, 0]);
        l.click(2, false, true);
        assert_eq!(l.selected, vec![0, 1, 2]);
        l.click(3, true, false);
        l.click(3, true, false);
        assert_eq!(l.selected, vec![0, 1, 2]);
        l.selected = vec![2, 0];
        assert_eq!(l.selected_item(), Some(2));
        assert!(l.move_selected(-1));
        assert_eq!(l.items[1], PathBuf::from("c"));
        assert_eq!(l.selected, vec![1, 0]);
        assert!(!l.move_selected(-5));
        l.remove_selected();
        assert_eq!(l.items, vec![PathBuf::from("b"), PathBuf::from("d")]);
        assert!(l.selected.is_empty());
        assert_eq!(count_text(1), "1 image");
        assert_eq!(count_text(0), "0 images");
    }

    #[test]
    fn images_fit_down_only() {
        let b = Rect::from_min_size(pos2(0.0, 0.0), vec2(200.0, 100.0));
        assert_eq!(image_bounds(b, (50, 50), true), Rect::from_min_size(pos2(75.0, 25.0), vec2(50.0, 50.0)));
        assert_eq!(image_bounds(b, (50, 50), false), Rect::from_min_size(pos2(50.0, 0.0), vec2(100.0, 100.0)));
        assert_eq!(image_bounds(b, (400, 100), true), Rect::from_min_size(pos2(0.0, 25.0), vec2(200.0, 50.0)));
    }

    #[test]
    fn workers_keep_only_the_newest_result() {
        let ctx = egui::Context::default();
        let mut w: Worker<u32> = Worker::default();
        w.start(&ctx, std::time::Duration::from_millis(50), || 1);
        w.start(&ctx, std::time::Duration::ZERO, || 2);
        let t = std::time::Instant::now();
        let mut got = None;
        while t.elapsed() < std::time::Duration::from_secs(5) {
            if let Some(v) = w.take() {
                got = Some(v);
                break;
            }
            std::thread::yield_now();
        }
        assert_eq!(got, Some(2));
        std::thread::sleep(std::time::Duration::from_millis(100));
        assert_eq!(w.take(), None, "the older job's result is dropped");
        assert!(!w.busy());
    }
}

// ---- the Output panel of the Resizer and Watermark (`IR.axaml:132-166`) ----

/// The output options: PNG or JPEG, quality, background, file name template, folder.
#[derive(Clone, Debug, PartialEq)]
pub struct Output {
    pub jpeg: bool,
    pub quality: i64,
    /// R, G, B.
    pub background: [u8; 3],
    pub template: String,
    pub folder: String,
}

impl Output {
    pub fn new(template: &str) -> Self {
        Self { jpeg: false, quality: 90, background: [255, 255, 255], template: template.into(), folder: String::new() }
    }

    pub fn extension(&self) -> &'static str {
        if self.jpeg {
            "jpg"
        } else {
            "png"
        }
    }

    /// Encodes as chosen (`IRS:96-108`): JPEG flattened on the background, PNG as it is.
    pub fn encode(&self, b: &Bitmap) -> Result<Vec<u8>, String> {
        if self.jpeg {
            lx_core::imagetools::convert::jpeg(&lx_core::imagetools::draw::flatten(b, self.background), self.quality.clamp(0, 100) as u8, lx_core::imagetools::convert::Subsampling::S420)
        } else {
            lx_core::encode::png_bytes(b, lx_core::encode::PngEffort::Fast).map_err(|e| e.to_string())
        }
    }

    /// What the preview shows: JPEG flattened (LawyerX does not re-decode the JPEG).
    pub fn preview(&self, b: Bitmap) -> Bitmap {
        if self.jpeg {
            lx_core::imagetools::draw::flatten(&b, self.background)
        } else {
            b
        }
    }

    /// Files ready to go: the folder exists and the template is not blank.
    pub fn ready(&self) -> bool {
        std::path::Path::new(&self.folder).is_dir() && !self.template.trim().is_empty()
    }

    pub fn height(&self) -> f32 {
        let jpeg = if self.jpeg { 32.0 + 10.0 + CONTROL_H + 10.0 } else { 0.0 };
        1.0 + 16.0 + HEADING_H + 10.0 + CONTROL_H + 10.0 + jpeg + LINE_H + 10.0 + CONTROL_H + 10.0 + CONTROL_H + 16.0 + 1.0
    }
}

/// What the Output panel did this frame.
#[derive(Default)]
pub struct OutputEvents {
    /// An option that changes the preview.
    pub changed: bool,
    pub browse: bool,
}

/// The Output panel at `at`, `w` wide. `colour_left` keeps the colour button its natural
/// width (the Watermark's `HorizontalAlignment="Left"`).
pub fn output_panel(ui: &mut egui::Ui, sx: &Sx, at: Pos2, w: f32, o: &mut Output, colour_left: bool) -> OutputEvents {
    let mut ev = OutputEvents::default();
    let r = Rect::from_min_size(at, vec2(w, o.height()));
    panel(ui.painter(), r, sx);
    let c = r.shrink(17.0);
    heading(ui.painter(), Rect::from_min_size(c.min, vec2(c.width(), HEADING_H)), "Output", sx);
    let mut y = c.min.y + HEADING_H + 10.0;
    let field = |y: f32, h: f32| Rect::from_min_max(pos2(c.min.x + 120.0, y), pos2(c.max.x, y + h));
    label(ui.painter(), Rect::from_min_size(pos2(c.min.x, y), vec2(110.0, CONTROL_H)), "Output format", sx, false);
    if let Some(i) = combo(ui, sx, field(y, CONTROL_H), ui.scope_id().with("tw-format"), o.jpeg as usize, &["PNG", "JPEG"], &[], true) {
        o.jpeg = i == 1;
        ev.changed = true;
    }
    y += CONTROL_H + 10.0;
    if o.jpeg {
        label(ui.painter(), Rect::from_min_size(pos2(c.min.x, y), vec2(110.0, 32.0)), "JPEG quality", sx, false);
        let f = field(y, 32.0);
        let pct = format!("{}%", o.quality);
        let pw = text_w(ui, &pct, &font(true)).max(40.0);
        ev.changed |= slider(ui, sx, Rect::from_min_max(f.min, pos2(f.max.x - pw - 10.0, f.max.y)), ui.scope_id().with("tw-quality"), &mut o.quality, 0, 100, true);
        ui.painter().text(pos2(f.max.x, f.center().y), Align2::RIGHT_CENTER, pct, font(true), sx.text);
        y += 32.0 + 10.0;
        label(ui.painter(), Rect::from_min_size(pos2(c.min.x, y), vec2(110.0, CONTROL_H)), "Background color", sx, false);
        let f = field(y, CONTROL_H);
        let cr = if colour_left { Rect::from_min_size(f.min, vec2(70.0, CONTROL_H)) } else { f };
        ev.changed |= colour(ui, sx, cr, ui.scope_id().with("tw-background"), &mut o.background, true);
        y += CONTROL_H + 10.0;
    }
    label(ui.painter(), Rect::from_min_size(pos2(c.min.x, y), vec2(c.width(), LINE_H)), "File name template", sx, false);
    y += LINE_H + 10.0;
    text_box(ui, sx, Rect::from_min_size(pos2(c.min.x, y), vec2(c.width(), CONTROL_H)), ui.scope_id().with("tw-template"), &mut o.template, "", true);
    y += CONTROL_H + 10.0;
    let bw = button_w(ui, None, "Browse...");
    let br = Rect::from_min_size(pos2(c.max.x - bw, y), vec2(bw, CONTROL_H));
    path_text(ui.painter(), Rect::from_min_max(pos2(c.min.x, y), pos2(br.min.x - 8.0, br.max.y)), &o.folder, sx);
    ev.browse = button(ui, sx, br, ui.scope_id().with("tw-browse"), None, "Browse...", true).clicked();
    ev
}

/// The big button at the bottom right of a tool window.
pub fn action_button(ui: &mut egui::Ui, sx: &Sx, inner: Rect, icon: &str, text: &str, enabled: bool) -> bool {
    let bw = button_w(ui, Some(icon), text);
    let br = Rect::from_min_size(pos2(inner.max.x - bw, inner.max.y - CONTROL_H), vec2(bw, CONTROL_H));
    button(ui, sx, br, ui.scope_id().with(("tw-action", text)), Some(icon), text, enabled).clicked()
}

/// Writes `outputs` of `inputs` with `make` (load, process, encode), as the batch tools do:
/// sources that are gone or unreadable are skipped; the first error stops the run.
pub fn batch(inputs: &[PathBuf], out: &Output, ext: &str, make: impl Fn(&Bitmap) -> Result<Vec<u8>, String>) -> Result<Vec<PathBuf>, String> {
    let mut files = Vec::new();
    for f in inputs {
        if !f.is_file() {
            continue;
        }
        let Some(src) = load(f) else { continue };
        let bytes = make(&src)?;
        let path = lx_core::imagetools::output_path(std::path::Path::new(&out.folder), &out.template, f, ext);
        lx_core::imagetools::write_file(&path, &bytes).map_err(|e| e.to_string())?;
        files.push(path);
    }
    Ok(files)
}

/// Runs `f` inside a vertical scroll area over `r` whose content is `height` high; `f` gets the
/// content's top-left corner.
pub fn scroll_column(ui: &mut egui::Ui, r: Rect, id: Id, height: f32, f: impl FnOnce(&mut egui::Ui, Pos2)) {
    let mut child = ui.new_child(egui::UiBuilder::new().max_rect(r).id_salt(id));
    child.set_clip_rect(r.intersect(ui.clip_rect()));
    egui::ScrollArea::vertical().id_salt(id).auto_shrink([false, false]).scroll_bar_visibility(egui::scroll_area::ScrollBarVisibility::VisibleWhenNeeded).show(&mut child, |ui| {
        let (top, _) = ui.allocate_exact_size(vec2(r.width() - if height > r.height() { 14.0 } else { 0.0 }, height), Sense::hover());
        f(ui, top.min);
    });
}

/// The last image a preview decoded, so dragging a slider does not reread the file.
#[derive(Clone, Default)]
pub struct LastImage(Arc<Mutex<Option<Decoded>>>);

/// The path, its file time when read, and the image.
type Decoded = (PathBuf, Option<std::time::SystemTime>, Arc<Bitmap>);

impl LastImage {
    /// The image at `path`, read again when the file was saved since.
    pub fn get(&self, path: &std::path::Path) -> Option<Arc<Bitmap>> {
        let time = std::fs::metadata(path).and_then(|m| m.modified()).ok();
        if let Some((p, t, b)) = self.0.lock().ok()?.as_ref() {
            if p == path && *t == time {
                return Some(b.clone());
            }
        }
        let b = Arc::new(load(path)?);
        if let Ok(mut s) = self.0.lock() {
            *s = Some((path.to_path_buf(), time, b.clone()));
        }
        Some(b)
    }
}

/// How long the batch tools wait after a change before making the preview (`IRVM:291`).
pub const PREVIEW_DELAY: std::time::Duration = std::time::Duration::from_millis(100);
