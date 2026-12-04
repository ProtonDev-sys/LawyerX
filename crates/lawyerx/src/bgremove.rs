//! ShareX's Background remover window (ShareX.Tools/Tools/BackgroundRemover): pick an image and
//! an ONNX model from the models folder, remove the background, compare before and after with a
//! slider, and save the result as PNG. Spec: docs/port/pin-capture-spec.md section 5.
//!
//! ShareX runs the model with ONNX Runtime; LawyerX runs the same .onnx files with Windows ML
//! (built into Windows), with ShareX's pre- and post-processing (`lx_core::bgremove`).
//! Differences: WebP saving is greyed out (no WebP encoder here); errors show in the
//! notification as well as the log (ShareX only logs them).

use crate::sx::Sx;
use crate::theme;
use crate::toolctl::{self, Popups};
use egui::{pos2, vec2, Align2, Color32, CornerRadius, Id, Rect, Sense, Stroke, StrokeKind, TextureId};
use lx_core::Bitmap;
use std::path::{Path, PathBuf};
use std::sync::mpsc::{channel, Receiver, Sender};
use std::sync::Arc;
use std::time::{Duration, Instant};

/// The background worker's job queue and its answers.
type Worker = (Sender<Job>, Receiver<Result<Done, String>>);

pub const SIZE: (f32, f32) = (1080.0, 720.0);
pub const MIN_SIZE: (f32, f32) = (760.0, 520.0);
pub const GUIDE_URL: &str = "https://getsharex.com/docs/background-remover";
const DEVICES: [&str; 3] = ["Automatic", "GPU", "CPU"];
const DEVICE_KEYS: [&str; 3] = ["Auto", "GPU", "CPU"];
const NOTIFY_FOR: Duration = Duration::from_millis(2400);
pub const OPTIONS: &str = "ToolsSettings.BackgroundRemoverOptions";

/// The folder the models are read from (ShareX: PersonalFolder\Models).
pub fn models_folder() -> PathBuf {
    crate::settings::home().join("Models")
}

#[derive(Clone, Debug, PartialEq)]
pub enum BgRequest {
    Browse,
    /// Save as: the suggested file name and the folder of the source.
    SaveAs(String, Option<PathBuf>),
    OpenPath(String),
    /// The model or device changed (written to the task settings).
    SaveSettings,
}

#[derive(Clone, Debug)]
pub struct Model {
    pub path: PathBuf,
    pub name: String,
    pub size: u64,
}

impl Model {
    /// "name.onnx (4.4 MB)".
    pub fn display(&self) -> String {
        format!("{} ({})", self.name, lx_core::bgremove::format_size(self.size))
    }
}

/// `*.onnx` in `dir`, by name (BRVM RefreshModels); the folder is made if missing.
pub fn scan(dir: &Path) -> Vec<Model> {
    let _ = std::fs::create_dir_all(dir);
    let mut out: Vec<Model> = std::fs::read_dir(dir)
        .into_iter()
        .flatten()
        .flatten()
        .filter(|e| e.path().extension().is_some_and(|x| x.eq_ignore_ascii_case("onnx")) && e.path().is_file())
        .map(|e| Model { name: e.file_name().to_string_lossy().into_owned(), size: e.metadata().map(|m| m.len()).unwrap_or(0), path: e.path() })
        .collect();
    out.sort_by(|a, b| a.name.cmp(&b.name));
    out
}

struct Job {
    image: PathBuf,
    model: PathBuf,
    device: lx_platform::os::winml::Device,
}

struct Done {
    source: Bitmap,
    result: Bitmap,
    ms: u128,
}

/// Runs the model off the window's thread; the session stays loaded between runs.
fn spawn_worker() -> (Sender<Job>, Receiver<Result<Done, String>>) {
    let (tx, jobs) = channel::<Job>();
    let (done, rx) = channel();
    let _ = std::thread::Builder::new().name("lx-bg-remover".into()).spawn(move || {
        let mut cached: Option<lx_platform::os::winml::Model> = None;
        while let Ok(job) = jobs.recv() {
            let t = Instant::now();
            let out = (|| -> Result<Done, String> {
                let source = lx_platform::os::image::load(&job.image)?;
                if source.width() == 0 || source.height() == 0 {
                    return Err("Selected image is empty.".into());
                }
                let (model, was_cached) = lx_platform::os::winml::Model::load(cached.take(), &job.model, job.device)?;
                let (w, h, last) = lx_core::bgremove::input_layout(&model.input_shape);
                let (shape, input) = lx_core::bgremove::input_tensor(&source, w, h, last);
                let output = model.run(&shape, &input);
                let device = model.device_name.clone();
                cached = Some(model);
                let output = output?;
                let (mw, mh, mask) = lx_core::bgremove::mask(&output.values, &output.shape)?;
                let result = lx_core::bgremove::apply(&source, &mask, mw, mh);
                log::info!("Background removal (execution={device}, model={}, {}): total={} ms", job.model.display(), if was_cached { "cached" } else { "not cached" }, t.elapsed().as_millis());
                Ok(Done { source, result, ms: t.elapsed().as_millis() })
            })();
            if done.send(out).is_err() {
                break;
            }
        }
    });
    (tx, rx)
}

pub struct BgRemoverWin {
    pub requests: Vec<BgRequest>,
    folder: PathBuf,
    models: Vec<Model>,
    model: Option<usize>,
    device: usize,
    image_path: Option<PathBuf>,
    source: Option<Arc<Bitmap>>,
    result: Option<Arc<Bitmap>>,
    /// Textures of the source and the result in this window, made again when they change.
    tex: [Option<TextureId>; 2],
    stale: [bool; 2],
    slider: f32,
    processing: bool,
    notice: Option<(String, &'static str, Instant)>,
    worker: Option<Worker>,
    popups: Popups,
    loaded: bool,
}

impl Default for BgRemoverWin {
    fn default() -> Self {
        Self::new(models_folder())
    }
}

impl BgRemoverWin {
    pub fn new(folder: PathBuf) -> Self {
        Self { requests: Vec::new(), folder, models: Vec::new(), model: None, device: 0, image_path: None, source: None, result: None, tex: [None; 2], stale: [false; 2], slider: 0.5, processing: false, notice: None, worker: None, popups: Popups::default(), loaded: false }
    }

    /// Reads the saved model and device, and lists the models (BRVM constructor).
    pub fn load_options(&mut self, s: &crate::settings::Settings) {
        let doc = s.task_doc();
        self.device = DEVICE_KEYS.iter().position(|k| *k == doc.str(&format!("{OPTIONS}.SelectedDevice"))).unwrap_or(0);
        let saved = doc.str(&format!("{OPTIONS}.SelectedModelFileName")).to_string();
        self.refresh(&saved);
        self.loaded = true;
    }

    fn refresh(&mut self, keep: &str) {
        let keep = self.model.and_then(|i| self.models.get(i)).map(|m| m.name.clone()).unwrap_or_else(|| keep.to_string());
        self.models = scan(&self.folder);
        self.model = self.models.iter().position(|m| m.name.eq_ignore_ascii_case(&keep)).or((!self.models.is_empty()).then_some(0));
    }

    #[cfg(test)]
    pub fn set_images(&mut self, path: &str, source: Bitmap, result: Option<Bitmap>, slider: f32) {
        self.image_path = Some(PathBuf::from(path));
        self.source = Some(Arc::new(source));
        self.result = result.map(Arc::new);
        self.stale = [true, true];
        self.slider = slider;
    }

    #[cfg(test)]
    pub fn notify_for_test(&mut self, text: &str) {
        self.notify(text.into(), "eraser");
    }

    pub fn has_image(&self) -> bool {
        self.image_path.is_some()
    }

    fn notify(&mut self, text: String, icon: &'static str) {
        self.notice = Some((text, icon, Instant::now()));
    }

    /// An image chosen with Browse or dropped on the window (BRVM LoadImage).
    pub fn load_image(&mut self, path: &Path) {
        if self.processing {
            return;
        }
        match lx_platform::os::image::load(path) {
            Ok(b) => {
                self.source = Some(Arc::new(b));
                self.result = None;
                self.stale = [true, true];
                self.image_path = Some(path.to_path_buf());
            }
            Err(e) => {
                log::warn!("Background remover: failed to load image '{}': {e}", path.display());
                self.notify(format!("Unable to load the image. {e}"), "warning");
            }
        }
    }

    /// The result saved (Save, or Save as once a path was chosen).
    pub fn save_to(&mut self, path: &Path) {
        let Some(result) = self.result.clone() else { return };
        let out = lx_core::encode::png_bytes(&result, lx_core::encode::PngEffort::Fast).map_err(|e| e.to_string()).and_then(|b| std::fs::write(path, b).map_err(|e| e.to_string()));
        match out {
            Ok(()) => self.notify(format!("Image saved.\nFile path: {}", path.display()), "save"),
            Err(e) => {
                log::warn!("Background remover: failed to save {}: {e}", path.display());
                self.notify(format!("Unable to save the image. {e}"), "warning");
            }
        }
    }

    fn suggested_name(&self) -> String {
        match self.image_path.as_ref().and_then(|p| p.file_stem()) {
            Some(n) => format!("{}-output.png", n.to_string_lossy()),
            None => "image-output.png".into(),
        }
    }

    fn device(&self) -> lx_platform::os::winml::Device {
        use lx_platform::os::winml::Device;
        [Device::Auto, Device::Gpu, Device::Cpu][self.device.min(2)]
    }

    pub fn show(&mut self, ui: &mut egui::Ui, gpu: &mut crate::editor::Gpu, s: &mut crate::settings::Settings, dark: bool) {
        if !self.loaded {
            self.load_options(s);
        }
        // A finished run.
        if let Some((_, rx)) = &self.worker {
            let got = match rx.try_recv() {
                Ok(out) => Some(out),
                Err(std::sync::mpsc::TryRecvError::Empty) => None,
                // The worker ended (it panicked): start a new one next time.
                Err(std::sync::mpsc::TryRecvError::Disconnected) => {
                    self.worker = None;
                    self.processing.then(|| Err("The background removal stopped unexpectedly.".to_string()))
                }
            };
            if let Some(out) = got {
                self.processing = false;
                match out {
                    Ok(d) => {
                        self.source = Some(Arc::new(d.source));
                        self.result = Some(Arc::new(d.result));
                        self.stale = [true, true];
                        self.slider = 0.0;
                        self.notify(format!("Background removed in {} ms.", d.ms), "eraser");
                    }
                    Err(e) => {
                        log::warn!("Background removal failed: {e}");
                        self.notify(format!("Background removal failed. {e}"), "warning");
                    }
                }
            }
        }
        if self.processing {
            ui.ctx().request_repaint_after(Duration::from_millis(50));
            ui.ctx().set_cursor_icon(egui::CursorIcon::Wait);
        }
        for (k, img) in [self.source.clone(), self.result.clone()].into_iter().enumerate() {
            if self.stale[k] {
                if let Some(t) = self.tex[k].take() {
                    gpu.free(t);
                }
                self.tex[k] = img.and_then(|b| gpu.upload(&b, false));
                self.stale[k] = false;
            }
        }

        let sx = Sx::of(dark);
        let full = ui.max_rect();
        let p = ui.painter().clone();
        p.rect_filled(full, 0.0, sx.bg_main);
        let area = full.shrink(16.0);
        let id = |k: &str| Id::NULL.with(("bg-remover", k.to_string()));
        let busy = self.processing;
        let ctx = ui.ctx().clone();

        // Panel 1: the image and the model rows.
        let top = Rect::from_min_size(area.min, vec2(area.width(), 12.0 + 40.0 + 8.0 + 40.0 + 12.0));
        toolctl::panel(&p, &sx, top);
        let inner = top.shrink(12.0);
        let font = theme::ui(13.0);
        let label_w = |t: &str| p.layout_no_wrap(t.to_string(), theme::semibold(13.0), Color32::WHITE).size().x;
        // Row 1: Image | path | Browse...
        let r1 = Rect::from_min_size(inner.min, vec2(inner.width(), 40.0));
        p.text(pos2(r1.min.x, r1.center().y), Align2::LEFT_CENTER, "Image", theme::semibold(13.0), sx.text);
        let bw = toolctl::button_w(&ctx, false, "Browse...", 10.0);
        let browse = Rect::from_min_size(pos2(r1.max.x - bw, r1.min.y), vec2(bw, 40.0));
        let path_x = r1.min.x + label_w("Image") + 12.0;
        let shown = self.image_path.as_ref().map(|p| p.display().to_string()).unwrap_or_else(|| "No image selected".into());
        p.text(pos2(path_x, r1.center().y), Align2::LEFT_CENTER, crate::mainwin::truncate(&p, &shown, font.clone(), browse.min.x - 12.0 - path_x), font.clone(), sx.text_secondary);
        if toolctl::button(ui, &sx, browse, id("browse"), !busy, None, "Browse...", 0.0).clicked() {
            self.requests.push(BgRequest::Browse);
        }
        // Row 2: Models | [model, refresh, folder, help, Device, device] | Remove Background.
        let r2 = Rect::from_min_size(pos2(inner.min.x, r1.max.y + 8.0), vec2(inner.width(), 40.0));
        p.text(pos2(r2.min.x, r2.center().y), Align2::LEFT_CENTER, "Models", theme::semibold(13.0), sx.text);
        let rw = toolctl::button_w(&ctx, false, "Remove Background", 10.0);
        let remove = Rect::from_min_size(pos2(r2.max.x - rw, r2.min.y), vec2(rw, 40.0));
        let mid = Rect::from_min_max(pos2(r2.min.x + label_w("Models") + 12.0, r2.min.y), pos2(remove.min.x - 12.0, r2.max.y));
        let dev_w = 88.0f32.max(DEVICES.iter().map(|d| label_w(d)).fold(0.0, f32::max) + 46.0);
        let dev = Rect::from_min_size(pos2(mid.max.x - dev_w, mid.center().y - 16.0), vec2(dev_w, 32.0));
        let dev_label_w = label_w("Device");
        let dev_label_x = dev.min.x - 8.0 - dev_label_w;
        let help = Rect::from_min_size(pos2(dev_label_x - 8.0 - 4.0 - 40.0, mid.min.y), vec2(40.0, 40.0));
        let folder = help.translate(vec2(-44.0, 0.0));
        let refresh = folder.translate(vec2(-44.0, 0.0));
        let combo = Rect::from_min_max(pos2(mid.min.x, mid.center().y - 16.0), pos2(refresh.min.x - 4.0, mid.center().y + 16.0));
        let names: Vec<String> = self.models.iter().map(Model::display).collect();
        let name_refs: Vec<&str> = names.iter().map(String::as_str).collect();
        let mut sel = self.model.unwrap_or(usize::MAX);
        let changed_model = self.popups.combo(ui, &sx, combo, id("model"), &mut sel, &name_refs, &[], !busy);
        if changed_model {
            self.model = Some(sel);
            if let Some(m) = self.models.get(sel) {
                s.task_mut().set(&format!("{OPTIONS}.SelectedModelFileName"), m.name.clone());
                self.requests.push(BgRequest::SaveSettings);
            }
        }
        ui.interact(combo, id("model-tip"), Sense::hover()).on_hover_text("Background removal model");
        let no_models = self.models.is_empty();
        for (r, icon, tip, key) in [(refresh, "refresh", "Refresh models", "refresh"), (folder, "folder-open", "Open models folder", "folder"), (help, "help", "Open guide page...", "help")] {
            let en = key == "help" || !busy;
            let resp = ui.interact(r, id(key), if en { Sense::click() } else { Sense::hover() });
            let highlighted = key == "help" && no_models;
            if highlighted {
                // Button.guide-highlight: accent, its opacity pulsing 0.4 - 1 - 0.4 every 1.2 s.
                let t = ctx.input(|i| i.time) % 1.2 / 1.2;
                let a = 0.4 + 0.6 * (1.0 - (t as f32 * 2.0 - 1.0).abs());
                p.rect_filled(r, CornerRadius::same(4), sx.accent.gamma_multiply(a));
                p.rect_stroke(r, CornerRadius::same(4), Stroke::new(1.0, sx.accent_border.gamma_multiply(a)), StrokeKind::Inside);
                crate::icons::modern(&p, icon, Rect::from_center_size(r.center(), vec2(17.0, 17.0)), 17.0, sx.on_accent.gamma_multiply(a));
                ctx.request_repaint_after(Duration::from_millis(33));
            } else {
                p.rect_filled(r, CornerRadius::same(4), if en && resp.hovered() { sx.control_hover } else { sx.control });
                p.rect_stroke(r, CornerRadius::same(4), Stroke::new(1.0, sx.control_border), StrokeKind::Inside);
                crate::icons::modern(&p, icon, Rect::from_center_size(r.center(), vec2(17.0, 17.0)), 17.0, if en { sx.text } else { toolctl::dim(sx.text) });
            }
            let clicked = resp.clicked();
            resp.on_hover_text(tip);
            if clicked {
                match key {
                    "refresh" => self.refresh(""),
                    "folder" => {
                        let _ = std::fs::create_dir_all(&self.folder);
                        self.requests.push(BgRequest::OpenPath(self.folder.display().to_string()));
                        self.refresh("");
                    }
                    _ => self.requests.push(BgRequest::OpenPath(GUIDE_URL.into())),
                }
            }
        }
        p.text(pos2(dev_label_x, mid.center().y), Align2::LEFT_CENTER, "Device", theme::semibold(13.0), sx.text);
        if self.popups.combo(ui, &sx, dev, id("device"), &mut self.device, &DEVICES, &[], !busy) {
            s.task_mut().set(&format!("{OPTIONS}.SelectedDevice"), DEVICE_KEYS[self.device]);
            self.requests.push(BgRequest::SaveSettings);
        }
        ui.interact(dev, id("device-tip"), Sense::hover()).on_hover_text("Processing device");
        let can_remove = self.has_image() && self.model.is_some_and(|i| i < self.models.len()) && !busy;
        if toolctl::button(ui, &sx, remove, id("remove"), can_remove, None, "Remove Background", 0.0).clicked() {
            if let (Some(image), Some(model)) = (self.image_path.clone(), self.model.and_then(|i| self.models.get(i)).map(|m| m.path.clone())) {
                let device = self.device();
                let worker = self.worker.get_or_insert_with(spawn_worker);
                if worker.0.send(Job { image, model, device }).is_ok() {
                    self.processing = true;
                }
            }
        }

        // Bottom: Save and Save as...
        let by = area.max.y - 40.0;
        let sa_w = toolctl::button_w(&ctx, true, "Save as...", 10.0) + 1.0;
        let sv_w = toolctl::button_w(&ctx, true, "Save", 10.0) + 1.0;
        let save_as = Rect::from_min_size(pos2(area.max.x - sa_w, by), vec2(sa_w, 40.0));
        let save = Rect::from_min_size(pos2(save_as.min.x - 8.0 - sv_w, by), vec2(sv_w, 40.0));
        let can_save = self.result.is_some() && !busy;
        if toolctl::button(ui, &sx, save, id("save"), can_save, Some("save"), "Save", 8.0).clicked() {
            // BRW.cs:87-97: a PNG source is overwritten; anything else asks where.
            match self.image_path.clone().filter(|p| p.extension().is_some_and(|x| x.eq_ignore_ascii_case("png"))) {
                Some(path) => self.save_to(&path),
                None => self.requests.push(BgRequest::SaveAs(self.suggested_name(), self.image_path.as_ref().and_then(|p| p.parent().map(Path::to_path_buf)))),
            }
        }
        if toolctl::button(ui, &sx, save_as, id("save-as"), can_save, Some("save-as"), "Save as...", 8.0).clicked() {
            self.requests.push(BgRequest::SaveAs(self.suggested_name(), self.image_path.as_ref().and_then(|p| p.parent().map(Path::to_path_buf))));
        }

        // Panel 2: the preview.
        let prev = Rect::from_min_max(pos2(area.min.x, top.max.y + 12.0), pos2(area.max.x, by - 12.0));
        toolctl::panel(&p, &sx, prev);
        if !self.has_image() {
            p.text(prev.center(), Align2::CENTER_CENTER, "Select an image to preview it here.", theme::ui(16.0), sx.text);
        } else if let Some(src) = self.source.clone() {
            self.comparison(ui, &p, prev.shrink(12.0), &src);
        }

        // The notification toast.
        self.toast(ui, &sx, area);
        self.popups.show(ui.ctx(), &sx, None);
    }

    /// ImageComparisonSlider: the image fitted (up or down) on a checkerboard, the result right of
    /// the divider and the source left of it; dragging moves the divider.
    fn comparison(&mut self, ui: &mut egui::Ui, p: &egui::Painter, r: Rect, src: &Bitmap) {
        let (iw, ih) = (src.width() as f32, src.height() as f32);
        if iw <= 0.0 || ih <= 0.0 {
            return;
        }
        let scale = (r.width() / iw).min(r.height() / ih);
        let (w, h) = (iw * scale, ih * scale);
        let l = (r.min.x + (r.width() - w) / 2.0).round();
        let rr = (r.min.x + (r.width() + w) / 2.0).round();
        let t = (r.min.y + (r.height() - h) / 2.0).round();
        let img = Rect::from_min_max(pos2(l, t), pos2(rr, (t + h).round()));
        let checker = |clip: Rect| {
            let cp = p.with_clip_rect(clip);
            cp.rect_filled(img, 0.0, Color32::from_rgb(0xEB, 0xEB, 0xEB));
            let cell = 12.0;
            let mut y = img.min.y;
            let mut row = 0;
            while y < img.max.y {
                let mut x = img.min.x + if row % 2 == 1 { cell } else { 0.0 };
                while x < img.max.x {
                    cp.rect_filled(Rect::from_min_size(pos2(x, y), vec2(cell, cell)).intersect(img), 0.0, Color32::from_rgb(0xCD, 0xCD, 0xCD));
                    x += cell * 2.0;
                }
                y += cell;
                row += 1;
            }
        };
        let uv = Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0));
        let [left, right] = self.tex;
        let Some(left) = left else { return };
        let Some(right) = right.filter(|_| self.result.is_some()) else {
            checker(img);
            p.image(left, img, uv, Color32::WHITE);
            return;
        };
        let resp = ui.interact(r, Id::NULL.with("bg-compare"), Sense::drag());
        if let Some(pos) = resp.interact_pointer_pos().filter(|_| resp.dragged() || resp.drag_started()) {
            self.slider = ((pos.x - img.min.x) / img.width().max(1.0)).clamp(0.0, 1.0);
        }
        if resp.hovered() || resp.dragged() {
            ui.ctx().set_cursor_icon(egui::CursorIcon::ResizeHorizontal);
        }
        checker(img);
        p.image(right, img, uv, Color32::WHITE);
        let sxp = (img.min.x + img.width() * self.slider).round();
        let left_clip = Rect::from_min_max(img.min, pos2(sxp, img.max.y));
        if left_clip.width() > 0.0 {
            checker(left_clip);
            p.with_clip_rect(left_clip).image(left, img, uv, Color32::WHITE);
        }
        let white = Stroke::new(2.0, Color32::WHITE);
        p.line_segment([pos2(sxp, img.min.y), pos2(sxp, img.max.y)], white);
        let handle = Rect::from_center_size(pos2(sxp, img.center().y), vec2(34.0, 52.0));
        p.rect(handle, CornerRadius::same(16), Color32::from_rgba_unmultiplied(35, 35, 35, 230), white, StrokeKind::Middle);
        for dx in [-5.0, 5.0] {
            p.line_segment([pos2(sxp + dx, handle.min.y + 17.0), pos2(sxp + dx, handle.max.y - 17.0)], white);
        }
    }

    fn toast(&mut self, ui: &mut egui::Ui, sx: &Sx, area: Rect) {
        let Some((text, icon, at)) = self.notice.clone() else { return };
        let p = ui.painter();
        let g = p.layout(text.clone(), theme::ui(13.0), sx.text, 640.0 - 28.0 - 28.0);
        let size = vec2(14.0 + 18.0 + 10.0 + g.size().x + 14.0, g.size().y.max(18.0) + 20.0);
        let r = Rect::from_min_size(pos2(area.center().x - size.x / 2.0, area.max.y + 16.0 - 68.0 - size.y), size);
        let resp = ui.interact(r, Id::NULL.with("bg-toast"), Sense::click());
        let hovered = resp.hovered();
        if !hovered && at.elapsed() > NOTIFY_FOR {
            self.notice = None;
            return;
        }
        if hovered {
            // Kept open while the pointer is on it.
            self.notice = Some((text, icon, Instant::now()));
        }
        p.rect_filled(r.translate(vec2(0.0, 6.0)).expand(2.0), CornerRadius::same(10), Color32::from_black_alpha(40));
        p.rect_filled(r, CornerRadius::same(8), sx.bg_popup);
        p.rect_stroke(r, CornerRadius::same(8), Stroke::new(1.0, sx.border), StrokeKind::Inside);
        crate::icons::modern(p, icon, Rect::from_center_size(pos2(r.min.x + 14.0 + 9.0, r.center().y), vec2(18.0, 18.0)), 18.0, sx.text);
        p.galley(pos2(r.min.x + 14.0 + 18.0 + 10.0, r.center().y - g.size().y / 2.0), g, sx.text);
        if resp.clicked() {
            self.notice = None;
        }
        ui.ctx().set_cursor_icon(if hovered { egui::CursorIcon::PointingHand } else { egui::CursorIcon::Default });
        ui.ctx().request_repaint_after(Duration::from_millis(100));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn models_are_listed_by_name() {
        let dir = std::env::temp_dir().join(format!("lx-bg-models-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        assert!(scan(&dir).is_empty(), "made empty");
        std::fs::write(dir.join("b.onnx"), [0u8; 2048]).unwrap();
        std::fs::write(dir.join("a.ONNX"), [0u8; 10]).unwrap();
        std::fs::write(dir.join("notes.txt"), "x").unwrap();
        let m = scan(&dir);
        assert_eq!(m.iter().map(|m| m.display()).collect::<Vec<_>>(), vec!["a.ONNX (10 B)", "b.onnx (2 KB)"]);
        let mut w = BgRemoverWin::new(dir.clone());
        w.refresh("b.onnx");
        assert_eq!(w.model, Some(1));
        assert_eq!(w.suggested_name(), "image-output.png");
        w.image_path = Some(PathBuf::from("C:/x/photo.jpg"));
        assert_eq!(w.suggested_name(), "photo-output.png");
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// The whole Remove background path on a real model, when rembg's u2netp is on this PC:
    /// a dark disc on a light background comes back with a mask that is not all one value.
    #[test]
    fn removes_a_background_with_a_real_model() {
        let Some(home) = std::env::var_os("USERPROFILE") else { return };
        let model = std::path::Path::new(&home).join(".rembg/models/u2netp/u2netp.onnx");
        if !model.is_file() {
            eprintln!("no model; skipped");
            return;
        }
        let mut src = Bitmap::filled(200, 150, [240, 240, 240, 255]);
        for y in 0..150u32 {
            for x in 0..200u32 {
                if (x as i32 - 100).pow(2) + (y as i32 - 75).pow(2) < 50 * 50 {
                    src.set_pixel(x, y, [40, 40, 200, 255]);
                }
            }
        }
        let path = std::env::temp_dir().join(format!("lx-bg-src-{}.png", std::process::id()));
        std::fs::write(&path, lx_core::encode::png_bytes(&src, lx_core::encode::PngEffort::Fast).unwrap()).unwrap();
        let (tx, rx) = spawn_worker();
        tx.send(Job { image: path.clone(), model, device: lx_platform::os::winml::Device::Cpu }).unwrap();
        let done = rx.recv_timeout(Duration::from_secs(60)).expect("an answer").expect("removed");
        let _ = std::fs::remove_file(&path);
        assert_eq!((done.result.width(), done.result.height()), (200, 150));
        let alphas: Vec<u8> = (0..150).flat_map(|y| (0..200).map(move |x| (x, y))).map(|(x, y)| done.result.pixel(x, y)[3]).collect();
        let (lo, hi) = (alphas.iter().min().unwrap(), alphas.iter().max().unwrap());
        eprintln!("alpha {lo}..{hi} in {} ms", done.ms);
        assert!(hi > lo, "a mask with some variation");
    }

    #[test]
    fn every_icon_exists() {
        for k in ["refresh", "folder-open", "help", "save", "save-as", "eraser", "warning"] {
            assert!(crate::icons::modern_exists(k), "{k}");
        }
    }
}
