//! ShareX's Image effects window (ShareX.ImageEffectsLib/Presentation/ImageEffectsWindow.axaml,
//! ImageEffectsViewModel.cs): presets, their effects, the selected effect's options and a live
//! preview. It opens in three modes: Presets (Task settings, `.sxie` import), Tool (Tools >
//! Image effects, the hotkey) and Editor (the after-capture "Show image effects window").
//! The other two image effects windows live in `fxpack.rs` and `fxconfirm.rs`.
//! Spec: docs/port/image-effects-spec.md §6.
//!
//! The preview runs off the interface thread, 100 ms after the last change: a quick pass on a
//! downscaled copy (pixel values scaled to match) shows at once, then the exact full-size
//! result replaces it; a newer change abandons an older run between effects.

use crate::editor::Gpu;
use crate::fxopts::OptionsPanel;
use crate::fxui::{self, CONTROL_H, PANEL_PAD, PICKER};
use crate::menus::{self, Entry as MenuEntry, Popup};
use crate::sx::Sx;
use egui::{pos2, vec2, Align2, Color32, CornerRadius, Id, Key, Rect, Sense, Stroke, StrokeKind, TextureId, Ui};
use lx_core::effects::{Category, Ctx, Effect, Kind, Preset};
use lx_core::Bitmap;
use std::path::PathBuf;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

/// The three windows of ShareX.ImageEffectsLib.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum FxDialog {
    Main,
    Packager,
    Confirm,
}

impl FxDialog {
    pub fn size(self) -> (f32, f32) {
        match self {
            FxDialog::Main => (1180.0, 760.0),
            FxDialog::Packager => crate::fxpack::SIZE,
            FxDialog::Confirm => crate::fxconfirm::SIZE,
        }
    }

    pub fn min_size(self) -> (f32, f32) {
        match self {
            FxDialog::Main => (1040.0, 620.0),
            d => d.size(),
        }
    }
}

/// What opens the Image effects window (commands and hotkeys).
#[derive(Clone, Debug, PartialEq)]
pub enum FxCmd {
    /// Tools > Image effects / the hotkey: choose an image, then the window in tool mode.
    Tool,
    /// Tool mode with this image.
    ToolFile(PathBuf),
    /// The preset window (Task settings > Image effects configuration...) of a hotkey row.
    Presets(Option<usize>),
    /// Import an `.sxie` package (and offer to turn the task on).
    Import(PathBuf),
    /// Open a child window (Package image effect, Confirmation), owned by the main one.
    Child(FxDialog),
    /// After capture tasks > Image effect preset > a preset.
    Select(usize),
}

/// What the windows ask of the app.
#[derive(Clone, Debug)]
pub enum FxRequest {
    /// Open a child window (modal to the main one).
    Open(FxDialog),
    /// The same, as the app sees it (owned by the main window).
    OpenChild(FxDialog),
    Close(FxDialog),
    /// Tool mode: Open image..., Load from clipboard, a dropped image.
    PickImage,
    PasteImage,
    LoadImage(PathBuf),
    /// Save image... with this result (and the file path it came from).
    Save(Arc<Bitmap>, String),
    /// Upload image: the result goes through the after capture tasks.
    Upload(Arc<Bitmap>),
    OpenUrl(String),
    /// A click on the preview: show this image.
    ViewImage(Arc<Bitmap>, String),
    /// A dropped `.sxie` package.
    Import(PathBuf),
    /// The packager's Browse buttons, Open effects folder, and the package made.
    PickAssetsFolder,
    PickPackageFile,
    OpenFolder(PathBuf),
    ShowFile(PathBuf),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Mode {
    Presets,
    Tool,
    Editor,
}

/// A preview result.
struct Shown {
    version: u64,
    /// Small enough to show (at most PREVIEW_MAX on its long side).
    display: Bitmap,
    /// The size of the real result.
    size: (u32, u32),
    /// The exact full-size result (None for the quick downscaled pass).
    full: Option<(Arc<Bitmap>, u128)>,
}

#[derive(Default)]
struct Slot {
    shown: Option<Shown>,
    /// Runs still going, by version.
    running: Vec<u64>,
}

/// Images longer than this are previewed downscaled first.
const QUICK_MAX: u32 = 1280;
/// The largest image uploaded for display.
const PREVIEW_MAX: u32 = 2048;

pub struct FxMain {
    pub mode: Mode,
    pub presets: Vec<Preset>,
    pub preset: usize,
    pub effect: Option<usize>,
    /// The hotkey row whose presets these are (None: the default task settings).
    pub row: Option<usize>,
    source: Arc<Bitmap>,
    pub file_path: String,
    /// The preview's state.
    version: u64,
    latest: Arc<AtomicU64>,
    due: Option<Instant>,
    slot: Arc<Mutex<Slot>>,
    tex: Option<(TextureId, u64)>,
    shown_size: (u32, u32),
    display_size: (u32, u32),
    full: Option<(Arc<Bitmap>, u64)>,
    pub error: String,
    pub title: String,
    opts: OptionsPanel,
    popup: Option<(Popup, PopupKind)>,
    /// A child window is open: this one takes no input (ShowDialog).
    pub modal: bool,
    /// Editor mode: Continue was pressed.
    pub accepted: bool,
    pub requests: Vec<FxRequest>,
    /// Seconds since the window opened, for the busy bar's animation.
    started: Instant,
    /// Preset JSON and name for the packager (set when it opens).
    pub package: Option<(String, String)>,
    /// Editor mode: the Continue button has the focus, so Enter presses it.
    continue_focus: bool,
    continue_rect: Rect,
}

#[derive(Clone, Copy, Debug, PartialEq)]
enum PopupKind {
    Presets,
    AddEffect,
}

pub const TITLE: &str = "LawyerX - Image effects";

impl FxMain {
    /// ImageEffectsViewModel's constructor.
    pub fn new(source: Option<Arc<Bitmap>>, mut presets: Vec<Preset>, selected: usize, mode: Mode, file_path: String, dark: bool) -> Self {
        if presets.is_empty() {
            presets.push(Preset::default());
        }
        let preset = selected.min(presets.len() - 1);
        let mut w = FxMain {
            mode,
            presets,
            preset,
            effect: None,
            row: None,
            source: source.unwrap_or_else(|| Arc::new(sample_image(dark))),
            file_path,
            version: 0,
            latest: Arc::new(AtomicU64::new(0)),
            due: None,
            slot: Arc::new(Mutex::new(Slot::default())),
            tex: None,
            shown_size: (0, 0),
            display_size: (0, 0),
            full: None,
            error: String::new(),
            title: TITLE.to_string(),
            opts: OptionsPanel::default(),
            popup: None,
            modal: false,
            accepted: false,
            requests: Vec::new(),
            started: Instant::now(),
            package: None,
            continue_focus: mode == Mode::Editor,
            continue_rect: Rect::NOTHING,
        };
        w.select_preset(preset);
        // InitializeAsync: the first preview without the delay.
        w.due = Some(Instant::now());
        w
    }

    fn effects(&self) -> &[Effect] {
        &self.presets[self.preset].effects
    }

    /// OnSelectedPresetChanged: its effects, the first selected, a new preview.
    fn select_preset(&mut self, i: usize) {
        self.preset = i.min(self.presets.len() - 1);
        self.effect = (!self.effects().is_empty()).then_some(0);
        self.opts.reset();
        self.queue_preview();
    }

    /// QueuePreview: 100 ms after the last change.
    pub fn queue_preview(&mut self) {
        self.version += 1;
        self.latest.store(self.version, Ordering::SeqCst);
        self.due = Some(Instant::now() + Duration::from_millis(100));
    }

    /// ReplaceSource: a new image to preview.
    pub fn set_source(&mut self, b: Bitmap, path: Option<String>) {
        self.source = Arc::new(b);
        self.file_path = path.unwrap_or_default();
        self.queue_preview();
    }

    /// ImportPreset: a preset from JSON, sanitised, added and selected (one without effects
    /// is ignored).
    pub fn import(&mut self, json: &str, effects_folder: &std::path::Path) {
        match Preset::parse(json) {
            Some(mut p) if !p.effects.is_empty() => {
                sanitize(&mut p, effects_folder);
                self.presets.push(p);
                let i = self.presets.len() - 1;
                self.select_preset(i);
            }
            Some(_) => {}
            None => self.error = "Unexpected character encountered while parsing value.".into(),
        }
    }

    /// The preset applied to the full image (Save, Upload, Continue use it afresh).
    pub fn apply_full(&self) -> Option<Bitmap> {
        let env = crate::fxenv::env();
        let cx = Ctx::new(&*env, seed());
        self.presets[self.preset].apply(&self.source, &cx)
    }

    // ---- preset and effect commands ----

    fn new_preset(&mut self) {
        self.presets.push(Preset::default());
        let i = self.presets.len() - 1;
        self.select_preset(i);
    }

    fn remove_preset(&mut self) {
        let i = self.preset;
        self.presets.remove(i);
        if self.presets.is_empty() {
            self.new_preset();
        } else {
            self.select_preset(i.min(self.presets.len() - 1));
        }
    }

    fn duplicate_preset(&mut self) {
        let copy = self.presets[self.preset].clone();
        self.presets.push(copy);
        let i = self.presets.len() - 1;
        self.select_preset(i);
    }

    fn move_preset(&mut self, d: isize) {
        let i = self.preset as isize;
        let j = i + d;
        if j < 0 || j >= self.presets.len() as isize {
            return;
        }
        self.presets.swap(i as usize, j as usize);
        self.preset = j as usize;
    }

    /// AddEffect: after the selected effect (or at the end), selected.
    pub fn add_effect(&mut self, e: Effect) {
        let i = self.effect.map(|k| k + 1).unwrap_or(self.effects().len());
        self.presets[self.preset].effects.insert(i, e);
        self.effect = Some(i);
        self.opts.reset();
        self.queue_preview();
    }

    fn remove_effect(&mut self) {
        let Some(i) = self.effect else { return };
        let fx = &mut self.presets[self.preset].effects;
        fx.remove(i);
        self.effect = if fx.is_empty() { None } else { Some(i.min(fx.len() - 1)) };
        self.opts.reset();
        self.queue_preview();
    }

    fn duplicate_effect(&mut self) {
        if let Some(i) = self.effect {
            let e = self.effects()[i].clone();
            self.add_effect(e);
        }
    }

    /// ClearEffects (after the confirmation window's Yes).
    pub fn clear_effects(&mut self) {
        self.presets[self.preset].effects.clear();
        self.effect = None;
        self.opts.reset();
        self.queue_preview();
    }

    fn move_effect(&mut self, d: isize) {
        let Some(i) = self.effect else { return };
        let j = i as isize + d;
        if j < 0 || j >= self.effects().len() as isize {
            return;
        }
        self.presets[self.preset].effects.swap(i, j as usize);
        self.effect = Some(j as usize);
        self.opts.reset();
        self.queue_preview();
    }

    /// PackagePreset: needs a name.
    fn package_preset(&mut self) {
        let p = &self.presets[self.preset];
        if p.name.trim().is_empty() {
            self.error = "Enter a preset name before creating a package.".into();
            return;
        }
        self.error.clear();
        self.package = Some((p.to_text(), p.name.clone()));
        self.requests.push(FxRequest::Open(FxDialog::Packager));
    }

    // ---- preview ----

    /// Starts a preview run when one is due, and takes in finished results.
    fn pump(&mut self, ctx: &egui::Context, gpu: &mut Gpu) {
        if let Some(due) = self.due {
            let now = Instant::now();
            if now >= due {
                self.due = None;
                self.start_run(ctx);
            } else {
                ctx.request_repaint_after(due - now);
            }
        }
        let shown = self.slot.lock().ok().and_then(|mut s| s.shown.take());
        if let Some(s) = shown {
            if s.version == self.version || s.full.is_some() && self.full.as_ref().is_none_or(|f| f.1 < s.version) {
                if let Some((old, _)) = self.tex.take() {
                    gpu.free(old);
                }
                self.tex = gpu.upload(&s.display, false).map(|t| (t, s.version));
                self.shown_size = s.size;
                self.display_size = (s.display.width(), s.display.height());
                if let Some((full, ms)) = s.full {
                    // ImageEffectsWindow_Title_with_preview: "{0} - {1} × {2} - {3} ms".
                    self.title = format!("{TITLE} - {} × {} - {ms} ms", full.width(), full.height());
                    self.full = Some((full, s.version));
                }
            }
        }
    }

    fn busy(&self) -> bool {
        self.due.is_some() || self.slot.lock().map(|s| !s.running.is_empty()).unwrap_or(false)
    }

    fn start_run(&mut self, ctx: &egui::Context) {
        let version = self.version;
        let preset = self.presets[self.preset].clone();
        let source = self.source.clone();
        let latest = self.latest.clone();
        let slot = self.slot.clone();
        let ctx = ctx.clone();
        self.error.clear();
        if let Ok(mut s) = slot.lock() {
            s.running.push(version);
        }
        let guard_slot = slot.clone();
        let spawned = std::thread::Builder::new().name("lx-effects-preview".into()).spawn(move || {
            // However the run ends (even a panic), it is no longer running.
            struct Done(Arc<Mutex<Slot>>, u64, egui::Context);
            impl Drop for Done {
                fn drop(&mut self) {
                    if let Ok(mut s) = self.0.lock() {
                        s.running.retain(|v| *v != self.1);
                    }
                    self.2.request_repaint();
                }
            }
            let _done = Done(slot.clone(), version, ctx.clone());
            let env = crate::fxenv::env();
            let stale = || latest.load(Ordering::SeqCst) != version;
            let post = |shown: Shown| {
                if let Ok(mut s) = slot.lock() {
                    s.shown = Some(shown);
                }
                ctx.request_repaint();
            };
            let (w, h) = (source.width(), source.height());
            // The quick pass: a downscaled copy with pixel values scaled the same.
            if w.max(h) > QUICK_MAX {
                let s = QUICK_MAX as f64 / w.max(h) as f64;
                let small = source.thumbnail(QUICK_MAX, QUICK_MAX);
                let cx = Ctx::new(&*env, seed());
                if let Some(out) = preset.scaled(s).apply_cancellable(&small, &cx, &stale) {
                    if !stale() {
                        let size = ((out.width() as f64 / s).round() as u32, (out.height() as f64 / s).round() as u32);
                        post(Shown { version, display: out, size, full: None });
                    }
                }
            }
            if !stale() {
                let t = Instant::now();
                let cx = Ctx::new(&*env, seed());
                if let Some(out) = preset.apply_cancellable(&source, &cx, &stale) {
                    let ms = t.elapsed().as_millis();
                    if !stale() {
                        let display = if out.width().max(out.height()) > PREVIEW_MAX { out.thumbnail(PREVIEW_MAX, PREVIEW_MAX) } else { out.clone() };
                        let size = (out.width(), out.height());
                        post(Shown { version, display, size, full: Some((Arc::new(out), ms)) });
                    }
                }
            }
        });
        if spawned.is_err() {
            if let Ok(mut s) = guard_slot.lock() {
                s.running.retain(|v| *v != version);
            }
            self.error = "Could not start the preview.".into();
        }
    }

    /// The full-size result of the current settings, if the preview has it.
    pub fn current_full(&self) -> Option<Arc<Bitmap>> {
        self.full.as_ref().filter(|f| f.1 == self.version).map(|f| f.0.clone())
    }

    // ---- drawing ----

    pub fn show(&mut self, ui: &mut Ui, gpu: &mut Gpu, dark: bool) {
        let sx = Sx::of(dark);
        let ctx = ui.ctx().clone();
        // Keys see the state before this frame's controls (a popup's Escape, a text box's Enter).
        let before = (self.popup.is_some() || self.opts.busy(), ctx.text_edit_focused());
        self.pump(&ctx, gpu);
        let full = ui.max_rect();
        let p = ui.painter().clone();
        p.rect_filled(full, 0.0, sx.bg_main);
        let c = full.shrink(16.0);
        let bottom = Rect::from_min_max(pos2(c.min.x, c.max.y - CONTROL_H), c.max);
        let top = Rect::from_min_max(c.min, pos2(c.max.x, bottom.min.y - 12.0));
        let left = Rect::from_min_size(top.min, vec2(320.0, top.height()));
        let mid = Rect::from_min_size(pos2(left.max.x + 12.0, top.min.y), vec2(360.0, top.height()));
        let right = Rect::from_min_max(pos2(mid.max.x + 12.0, top.min.y), top.max);
        let presets_panel = Rect::from_min_size(left.min, vec2(left.width(), PANEL_PAD * 2.0 + PICKER + 10.0 + CONTROL_H + 10.0 + CONTROL_H));
        let effects_panel = Rect::from_min_max(pos2(left.min.x, presets_panel.max.y + 12.0), left.max);
        let en = !self.modal;
        let mut input = ui.new_child(egui::UiBuilder::new().max_rect(full).id_salt("fx-main"));
        self.presets_panel(&mut input, &sx, presets_panel);
        self.effects_panel(&mut input, &sx, effects_panel);
        fxui::panel(&p, mid, &sx);
        let index = self.effect;
        let preset = self.preset;
        let effect = index.and_then(|i| self.presets[preset].effects.get_mut(i).map(|e| (i, e)));
        if self.opts.show(&mut input, &sx, mid.shrink(PANEL_PAD), effect, dark) {
            self.queue_preview();
        }
        self.preview(&mut input, &sx, right);
        self.bottom_bar(&mut input, &sx, bottom);
        self.popups(&ctx, dark);
        if en {
            // A click anywhere but Continue moves the focus off it.
            if ctx.input(|i| i.pointer.any_pressed() && i.pointer.interact_pos().is_some_and(|p| !self.continue_rect.contains(p))) {
                self.continue_focus = false;
            }
            self.keys(&ctx, before);
            self.drops(&ctx);
        } else {
            // A child window is open (ShowDialog): this one takes no input, and is not greyed.
            egui::Area::new(Id::NULL.with("fx-modal")).order(egui::Order::Foreground).fixed_pos(full.min).fade_in(false).constrain(false).show(&ctx, |ui| {
                ui.allocate_rect(full, Sense::click_and_drag());
            });
        }
        if self.busy() {
            ctx.request_repaint_after(Duration::from_millis(30));
        }
    }

    fn presets_panel(&mut self, ui: &mut Ui, sx: &Sx, r: Rect) {
        let p = ui.painter().clone();
        fxui::panel(&p, r, sx);
        let inner = r.shrink(PANEL_PAD);
        let y0 = inner.min.y;
        fxui::heading(&p, inner.min.x, y0 + PICKER / 2.0, "Presets", sx);
        let tips = [("plus", "New preset"), ("minus", "Remove preset"), ("copy", "Duplicate preset"), ("arrow-up", "Move up"), ("arrow-down", "Move down")];
        let mut x = inner.max.x - (5.0 * PICKER + 4.0 * 4.0);
        for (k, (icon, tip)) in tips.iter().enumerate() {
            let br = Rect::from_min_size(pos2(x, y0), vec2(PICKER, PICKER));
            if fxui::icon_button(ui, sx, br, Id::NULL.with(("fx-preset-btn", k)), icon, tip, true).clicked() {
                match k {
                    0 => self.new_preset(),
                    1 => self.remove_preset(),
                    2 => self.duplicate_preset(),
                    3 => self.move_preset(-1),
                    _ => self.move_preset(1),
                }
            }
            x += PICKER + 4.0;
        }
        let cr = Rect::from_min_size(pos2(inner.min.x, y0 + PICKER + 10.0), vec2(inner.width(), CONTROL_H));
        let shown = self.presets[self.preset].list_name();
        let resp = fxui::combo(ui, sx, cr, Id::NULL.with("fx-preset-combo"), &shown, true);
        if resp.clicked() {
            let entries = self.presets.iter().enumerate().map(|(i, p)| MenuEntry::Item { icon: None, label: p.list_name(), shortcut: String::new(), checked: Some(i == self.preset), enabled: true, action: i as u32 }).collect();
            self.popup = Some((Popup::new(Id::NULL.with("fx-preset-popup"), cr.left_bottom(), entries), PopupKind::Presets));
        }
        let tr = Rect::from_min_size(pos2(inner.min.x, cr.max.y + 10.0), vec2(inner.width(), CONTROL_H));
        let mut name = self.presets[self.preset].name.clone();
        if fxui::text_box(ui, sx, tr, Id::NULL.with(("fx-preset-name", self.preset)), &mut name, "Preset name", true).changed() {
            self.presets[self.preset].name = name;
        }
    }

    fn effects_panel(&mut self, ui: &mut Ui, sx: &Sx, r: Rect) {
        let p = ui.painter().clone();
        fxui::panel(&p, r, sx);
        let inner = r.shrink(PANEL_PAD);
        let y0 = inner.min.y;
        fxui::heading(&p, inner.min.x, y0 + PICKER / 2.0, "Effects", sx);
        if fxui::icon_button(ui, sx, Rect::from_min_size(pos2(inner.max.x - PICKER, y0), vec2(PICKER, PICKER)), Id::NULL.with("fx-refresh"), "refresh", "Refresh preview", true).clicked() {
            self.queue_preview();
        }
        let nr = Rect::from_min_size(pos2(inner.min.x, y0 + PICKER + 10.0), vec2(inner.width(), CONTROL_H));
        let has_effect = self.effect.is_some();
        let mut name = self.effect.map(|i| self.effects()[i].name.clone()).unwrap_or_default();
        if fxui::text_box(ui, sx, nr, Id::NULL.with(("fx-effect-name", self.preset, self.effect)), &mut name, "Custom effect name", has_effect).changed() {
            if let Some(i) = self.effect {
                self.presets[self.preset].effects[i].name = name;
            }
        }
        let buttons_y = inner.max.y - PICKER;
        let list = Rect::from_min_max(pos2(inner.min.x, nr.max.y + 10.0), pos2(inner.max.x, buttons_y - 10.0));
        self.effect_list(ui, sx, list);
        // Add, remove, duplicate, move up, move down, clear: six equal columns.
        let cw = (inner.width() - 5.0 * 4.0) / 6.0;
        let icons = [("plus", "Add effect", true), ("minus", "Remove effect", has_effect), ("copy", "Duplicate effect", has_effect), ("arrow-up", "Move up", has_effect), ("arrow-down", "Move down", has_effect), ("eraser", "Clear effects", true)];
        for (k, (icon, tip, on)) in icons.iter().enumerate() {
            let cell_x = inner.min.x + k as f32 * (cw + 4.0);
            let br = Rect::from_min_size(pos2(cell_x + (cw - PICKER) / 2.0, buttons_y), vec2(PICKER, PICKER));
            if fxui::icon_button(ui, sx, br, Id::NULL.with(("fx-effect-btn", k)), icon, tip, *on).clicked() {
                match k {
                    0 => {
                        let entries = Category::ALL
                            .iter()
                            .map(|cat| {
                                let items = Kind::ALL.iter().filter(|k| k.category() == *cat).map(|k| MenuEntry::Item { icon: Some(k.icon()), label: k.label().to_string(), shortcut: String::new(), checked: None, enabled: true, action: Kind::ALL.iter().position(|x| x == k).unwrap() as u32 }).collect();
                                MenuEntry::Sub { icon: None, label: cat.label().to_string(), entries: items }
                            })
                            .collect();
                        self.popup = Some((Popup::new(Id::NULL.with("fx-add-popup"), br.left_bottom(), entries), PopupKind::AddEffect));
                    }
                    1 => self.remove_effect(),
                    2 => self.duplicate_effect(),
                    3 => self.move_effect(-1),
                    4 => self.move_effect(1),
                    _ => self.requests.push(FxRequest::Open(FxDialog::Confirm)),
                }
            }
        }
    }

    /// The effects ListBox: rows of a check box (Enabled) and the effect's display name.
    fn effect_list(&mut self, ui: &mut Ui, sx: &Sx, r: Rect) {
        let p = ui.painter().clone();
        p.rect_filled(r, CornerRadius::same(4), sx.control);
        p.rect_stroke(r, CornerRadius::same(4), Stroke::new(1.0, sx.control_border), StrokeKind::Inside);
        let body = r.shrink(1.0);
        let mut child = ui.new_child(egui::UiBuilder::new().max_rect(body).id_salt(("fx-list", self.preset)));
        child.set_clip_rect(body.intersect(ui.clip_rect()));
        let mut select = None;
        let mut toggled = false;
        let row_h = 32.0;
        let count = self.effects().len();
        let preset = self.preset;
        child.spacing_mut().item_spacing.y = 0.0;
        egui::ScrollArea::vertical().id_salt(("fx-list-scroll", preset)).auto_shrink([false, false]).show_rows(&mut child, row_h, count, |ui, range| {
            for i in range {
                let (row, resp) = ui.allocate_exact_size(vec2(ui.available_width(), row_h), Sense::click());
                let selected = self.effect == Some(i);
                let p = ui.painter();
                if selected {
                    p.rect_filled(row, 0.0, sx.accent);
                } else if resp.hovered() {
                    p.rect_filled(row, 0.0, sx.control_hover);
                }
                let e = &mut self.presets[preset].effects[i];
                let mut on = e.enabled;
                let cb = Rect::from_min_size(pos2(row.min.x + 4.0, row.min.y), vec2(20.0, row_h));
                if fxui::check(ui, sx, cb, Id::NULL.with(("fx-enabled", preset, i)), &mut on, "", selected) {
                    e.enabled = on;
                    toggled = true;
                }
                let name = e.display_name();
                let x = cb.max.x + 6.0;
                let ink = if selected { sx.on_accent } else { sx.text };
                let text = crate::mainwin::truncate(ui.painter(), &name, fxui::font(), row.max.x - x - 4.0);
                ui.painter().text(pos2(x, row.center().y), Align2::LEFT_CENTER, text, fxui::font(), ink);
                if resp.clicked() {
                    select = Some(i);
                }
            }
        });
        if toggled {
            self.queue_preview();
        }
        if let Some(i) = select {
            if self.effect != Some(i) {
                self.effect = Some(i);
                self.opts.reset();
            }
        }
    }

    /// The preview: checkered, the result fitted (never enlarged), the busy bar and the error.
    fn preview(&mut self, ui: &mut Ui, sx: &Sx, r: Rect) {
        let p = ui.painter().clone();
        let clip = p.with_clip_rect(r);
        fxui::checker(&clip, r, sx);
        if let Some((tex, _)) = self.tex {
            let ppp = ui.ctx().pixels_per_point();
            // The real result's size in points (Stretch Uniform, DownOnly).
            let (w, h) = (self.shown_size.0 as f32 / ppp, self.shown_size.1 as f32 / ppp);
            let s = (r.width() / w).min(r.height() / h).min(1.0);
            let ir = Rect::from_center_size(r.center(), vec2(w * s, h * s));
            clip.image(tex, ir, Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0)), Color32::WHITE);
        }
        p.rect_stroke(r, CornerRadius::same(4), Stroke::new(1.0, sx.border), StrokeKind::Inside);
        let resp = ui.interact(r, Id::NULL.with("fx-preview"), Sense::click()).on_hover_cursor(egui::CursorIcon::PointingHand);
        if resp.clicked() {
            let img = self.current_full().or_else(|| self.full.as_ref().map(|f| f.0.clone()));
            if let Some(img) = img {
                let name = if self.file_path.is_empty() { "Image effects preview".to_string() } else { std::path::Path::new(&self.file_path).file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default() };
                self.requests.push(FxRequest::ViewImage(img, name));
            }
        }
        if self.busy() {
            // An indeterminate ProgressBar, 4 high, at the top.
            let bar = Rect::from_min_size(r.min, vec2(r.width(), 4.0));
            clip.rect_filled(bar, 0.0, sx.control);
            let t = self.started.elapsed().as_secs_f32();
            let seg = r.width() * 0.3;
            let x = r.min.x - seg + (t * 0.8).fract() * (r.width() + seg);
            clip.rect_filled(Rect::from_min_size(pos2(x, r.min.y), vec2(seg, 4.0)).intersect(bar), 2.0, sx.accent);
        }
        if !self.error.is_empty() {
            let g = p.layout(self.error.clone(), fxui::font(), sx.error, r.width() - 32.0);
            let br = Rect::from_min_size(pos2(r.max.x - 8.0 - g.size().x - 16.0, r.max.y - 8.0 - g.size().y - 8.0), g.size() + vec2(16.0, 8.0));
            p.rect_filled(br, CornerRadius::same(4), sx.bg_panel);
            p.galley(br.min + vec2(8.0, 4.0), g, sx.error);
        }
    }

    fn bottom_bar(&mut self, ui: &mut Ui, sx: &Sx, r: Rect) {
        let p = ui.painter().clone();
        let tool = self.mode == Mode::Tool;
        let editor = self.mode == Mode::Editor;
        let mut x = r.min.x;
        let mut left = |ui: &mut Ui, icon: &str, text: &str, enabled: bool| {
            let w = fxui::button_w(&p, Some(icon), text);
            let br = Rect::from_min_size(pos2(x, r.min.y), vec2(w, CONTROL_H));
            x += w + 8.0;
            fxui::button(ui, sx, br, Id::NULL.with(("fx-bottom", text)), Some(icon), text, enabled).clicked()
        };
        if tool && left(ui, "folder-open", "Open image...", true) {
            self.requests.push(FxRequest::PickImage);
        }
        if tool && left(ui, "clipboard-paste", "Load from clipboard", true) {
            self.requests.push(FxRequest::PasteImage);
        }
        if left(ui, "package", "Package preset...", true) {
            self.package_preset();
        }
        if left(ui, "external-link", "Image effects page...", true) {
            self.requests.push(FxRequest::OpenUrl("https://getsharex.com/image-effects".into()));
        }
        // Right side, from the right: Close / Cancel, then Upload or Continue, then Save.
        let mut xr = r.max.x;
        let place = |xr: &mut f32, icon: Option<&str>, text: &str| {
            let w = fxui::button_w(&p, icon, text).max(if icon.is_none() { 80.0 } else { 0.0 });
            *xr -= w;
            let br = Rect::from_min_size(pos2(*xr, r.min.y), vec2(w, CONTROL_H));
            *xr -= 8.0;
            br
        };
        let close = place(&mut xr, None, if editor { "Cancel" } else { "Close" });
        if fxui::button(ui, sx, close, Id::NULL.with(("fx-bottom", "close")), None, if editor { "Cancel" } else { "Close" }, true).clicked() {
            self.requests.push(FxRequest::Close(FxDialog::Main));
        }
        if editor {
            let br = place(&mut xr, None, "Continue");
            self.continue_rect = br;
            if fxui::button(ui, sx, br, Id::NULL.with(("fx-bottom", "Continue")), None, "Continue", true).clicked() {
                self.accepted = true;
                self.requests.push(FxRequest::Close(FxDialog::Main));
            }
            if self.continue_focus {
                // The focused button's ring.
                p.rect_stroke(br.expand(1.0), CornerRadius::same(5), Stroke::new(2.0, sx.text), StrokeKind::Outside);
            }
        }
        if tool {
            let br = place(&mut xr, Some("upload"), "Upload image");
            if fxui::button(ui, sx, br, Id::NULL.with(("fx-bottom", "upload")), Some("upload"), "Upload image", true).clicked() {
                if let Some(b) = self.current_full().or_else(|| self.apply_full().map(Arc::new)) {
                    self.requests.push(FxRequest::Upload(b));
                }
            }
            let br = place(&mut xr, Some("save"), "Save image...");
            if fxui::button(ui, sx, br, Id::NULL.with(("fx-bottom", "save")), Some("save"), "Save image...", true).clicked() {
                if let Some(b) = self.current_full().or_else(|| self.apply_full().map(Arc::new)) {
                    self.requests.push(FxRequest::Save(b, self.file_path.clone()));
                }
            }
        }
    }

    fn popups(&mut self, ctx: &egui::Context, dark: bool) {
        let Some((popup, kind)) = &mut self.popup else { return };
        let kind = *kind;
        match menus::show(ctx, popup, dark) {
            menus::Outcome::Chose(a) => {
                self.popup = None;
                match kind {
                    PopupKind::Presets => self.select_preset(a as usize),
                    PopupKind::AddEffect => {
                        if let Some(k) = Kind::ALL.get(a as usize) {
                            self.add_effect(Effect::new(*k, seed() as u32 % 3));
                        }
                    }
                }
            }
            menus::Outcome::Dismissed => self.popup = None,
            menus::Outcome::Open => {}
        }
    }

    /// Delete removes the selected effect, F5 refreshes, Escape closes; Enter continues in
    /// editor mode (its Continue button has the focus).
    fn keys(&mut self, ctx: &egui::Context, (popup_before, typing_before): (bool, bool)) {
        if popup_before || self.popup.is_some() || self.opts.busy() {
            return;
        }
        let typing = typing_before || ctx.text_edit_focused();
        let (del, f5, esc, enter) = ctx.input(|i| (i.key_pressed(Key::Delete), i.key_pressed(Key::F5), i.key_pressed(Key::Escape), i.key_pressed(Key::Enter)));
        if del && !typing && self.effect.is_some() {
            self.remove_effect();
        }
        if f5 {
            self.queue_preview();
        }
        if esc {
            self.requests.push(FxRequest::Close(FxDialog::Main));
        }
        if enter && !typing && self.continue_focus && self.mode == Mode::Editor {
            self.accepted = true;
            self.requests.push(FxRequest::Close(FxDialog::Main));
        }
    }

    /// Dropped files: `.sxie` packages are imported; in tool mode an image replaces the source.
    fn drops(&mut self, ctx: &egui::Context) {
        let files: Vec<PathBuf> = ctx.input(|i| i.raw.dropped_files.iter().map(|f| f.path().to_path_buf()).collect());
        for f in files {
            let name = f.to_string_lossy().to_lowercase();
            if self.mode == Mode::Tool && lx_core::effects::package::is_image_file(&name) {
                self.requests.push(FxRequest::LoadImage(f));
                break;
            }
            if name.ends_with(".sxie") {
                self.requests.push(FxRequest::Import(f));
            }
        }
    }
}

#[cfg(test)]
impl FxMain {
    pub fn select_effect_for_test(&mut self, i: usize) {
        self.effect = Some(i);
        self.opts.reset();
    }

    /// The preview has its full-size result.
    pub fn settled_for_test(&self) -> bool {
        !self.busy() && self.full.as_ref().is_some_and(|f| f.1 == self.version)
    }

    pub fn open_gradient_for_test(&mut self, field: usize) {
        self.opts.open_gradient_for_test(field, pos2(360.0, 330.0));
    }
}

/// SanitizeImportedPreset: image paths outside the effects folder are cleared.
pub fn sanitize(p: &mut Preset, folder: &std::path::Path) {
    use lx_core::effects::Val;
    for e in &mut p.effects {
        let key = match e.kind {
            Some(Kind::Image) => "ImageLocation",
            Some(Kind::BackgroundImage) => "ImageFilePath",
            Some(Kind::Particles) => "ImageFolder",
            _ => continue,
        };
        let path = e.text(key).to_string();
        if !path.is_empty() && !crate::fxenv::is_in_folder(&path, folder) {
            e.set(key, Val::Text(String::new()));
        }
    }
}

/// A seed for the effects' randomness (Slice, Torn edge, Particles, default gradients).
pub fn seed() -> u64 {
    std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_nanos() as u64).unwrap_or(1)
}

/// CreateSampleImage: 720 x 480, a diagonal gradient and an isometric cube in the accent.
pub fn sample_image(dark: bool) -> Bitmap {
    use resvg::tiny_skia as ts;
    let sx = Sx::of(dark);
    let c = |c: Color32| ts::Color::from_rgba8(c.r(), c.g(), c.b(), c.a());
    let mut pm = ts::Pixmap::new(720, 480).unwrap();
    if let Some(g) = ts::LinearGradient::new(ts::Point::from_xy(0.0, 0.0), ts::Point::from_xy(720.0, 480.0), vec![ts::GradientStop::new(0.0, c(sx.bg_main)), ts::GradientStop::new(1.0, c(sx.bg_panel))], ts::SpreadMode::Pad, ts::Transform::identity()) {
        pm.fill_rect(ts::Rect::from_xywh(0.0, 0.0, 720.0, 480.0).unwrap(), &ts::Paint { shader: g, anti_alias: true, ..Default::default() }, ts::Transform::identity(), None);
    }
    let (bx, by, s) = ((720.0 - 200.0) / 2.0, (480.0 - 200.0) / 2.0, 200.0f32);
    let q = s / 4.0;
    let cx = bx + s / 2.0;
    let hex = [(cx, by), (bx + s, by + q), (bx + s, by + s - q), (cx, by + s), (bx, by + s - q), (bx, by + q)];
    let center = (cx, by + s / 2.0);
    let blend = |a: Color32, b: Color32, t: f32| Color32::from_rgba_unmultiplied((a.r() as f32 * (1.0 - t) + b.r() as f32 * t) as u8, (a.g() as f32 * (1.0 - t) + b.g() as f32 * t) as u8, (a.b() as f32 * (1.0 - t) + b.b() as f32 * t) as u8, (a.a() as f32 * (1.0 - t) + b.a() as f32 * t) as u8);
    let poly = |pts: &[(f32, f32)]| {
        let mut b = ts::PathBuilder::new();
        b.move_to(pts[0].0, pts[0].1);
        for p in &pts[1..] {
            b.line_to(p.0, p.1);
        }
        b.close();
        b.finish().unwrap()
    };
    let fill = |pm: &mut ts::Pixmap, pts: &[(f32, f32)], col: Color32| {
        let mut paint = ts::Paint::default();
        paint.set_color(c(col));
        paint.anti_alias = true;
        pm.fill_path(&poly(pts), &paint, ts::FillRule::Winding, ts::Transform::identity(), None);
    };
    fill(&mut pm, &[hex[0], hex[1], center, hex[5]], blend(sx.accent, sx.on_accent, 0.16));
    fill(&mut pm, &[hex[5], center, hex[3], hex[4]], sx.accent);
    fill(&mut pm, &[hex[1], hex[2], hex[3], center], sx.accent_end);
    let mut stroke_paint = ts::Paint::default();
    let o = sx.on_accent;
    stroke_paint.set_color(ts::Color::from_rgba8(o.r(), o.g(), o.b(), 100));
    stroke_paint.anti_alias = true;
    let stroke = ts::Stroke { width: 2.0, line_join: ts::LineJoin::Round, ..Default::default() };
    pm.stroke_path(&poly(&hex), &stroke_paint, &stroke, ts::Transform::identity(), None);
    for p in [hex[3], hex[1], hex[5]] {
        let mut b = ts::PathBuilder::new();
        b.move_to(p.0, p.1);
        b.line_to(center.0, center.1);
        if let Some(path) = b.finish() {
            pm.stroke_path(&path, &stroke_paint, &stroke, ts::Transform::identity(), None);
        }
    }
    let mut data = pm.take();
    for px in data.chunks_exact_mut(4) {
        let a = px[3] as u32;
        let u = |v: u8| (v as u32 * 255 + a / 2).checked_div(a).map_or(0, |x| x.min(255) as u8);
        let (r, g, b) = (u(px[0]), u(px[1]), u(px[2]));
        px[0] = b;
        px[1] = g;
        px[2] = r;
    }
    Bitmap::from_bgra(720, 480, data).unwrap()
}

/// All three windows' state, kept in `Dialogs`.
#[derive(Default)]
pub struct Fx {
    pub main: Option<FxMain>,
    pub packager: Option<crate::fxpack::Packager>,
    pub confirm: Option<crate::fxconfirm::Confirm>,
    pub requests: Vec<FxRequest>,
    /// The main window just closed: its state, for the app to keep its presets and go on.
    pub finished: Option<FxMain>,
    /// The title shown on the main window.
    shown_title: String,
}

impl Fx {
    pub fn title(d: FxDialog) -> &'static str {
        match d {
            FxDialog::Main => TITLE,
            FxDialog::Packager => "LawyerX - Package image effect",
            FxDialog::Confirm => "LawyerX - Confirmation",
        }
    }

    /// The main window's title when it changed ("... - W × H - ms").
    pub fn title_change(&mut self, d: FxDialog) -> Option<String> {
        if d != FxDialog::Main {
            return None;
        }
        let t = self.main.as_ref()?.title.clone();
        (t != self.shown_title).then(|| {
            self.shown_title = t.clone();
            t
        })
    }

    pub fn ui(&mut self, d: FxDialog, ui: &mut Ui, gpu: &mut Gpu, dark: bool) {
        match d {
            FxDialog::Main => {
                if let Some(m) = self.main.as_mut() {
                    m.modal = self.packager.is_some() || self.confirm.is_some();
                    m.show(ui, gpu, dark);
                    for r in &mut m.requests {
                        // Child windows open owned by this one.
                        if let FxRequest::Open(d) = r {
                            *r = FxRequest::OpenChild(*d);
                        }
                        match r {
                            FxRequest::OpenChild(FxDialog::Packager) => {
                                if let Some((json, name)) = m.package.take() {
                                    self.packager = Some(crate::fxpack::Packager::new(json, &name, crate::fxenv::effects_folder()));
                                }
                            }
                            FxRequest::OpenChild(FxDialog::Confirm) => self.confirm = Some(crate::fxconfirm::Confirm::new("Clear all effects from the selected preset?")),
                            _ => {}
                        }
                    }
                    self.requests.append(&mut m.requests);
                }
            }
            FxDialog::Packager => {
                if let Some(p) = self.packager.as_mut() {
                    p.show(ui, dark);
                    self.requests.append(&mut p.requests);
                }
            }
            FxDialog::Confirm => {
                if let Some(c) = self.confirm.as_mut() {
                    c.show(ui, dark);
                    if let Some(yes) = c.answer.take() {
                        if yes {
                            if let Some(m) = self.main.as_mut() {
                                m.clear_effects();
                            }
                        }
                        self.requests.push(FxRequest::Close(FxDialog::Confirm));
                    }
                }
            }
        }
    }

    /// A window closed (by its own buttons or the system's close button).
    pub fn closed(&mut self, d: FxDialog) {
        match d {
            FxDialog::Main => {
                // The app closes the child windows with it.
                self.finished = self.main.take();
                self.shown_title.clear();
                self.packager = None;
                self.confirm = None;
            }
            FxDialog::Packager => self.packager = None,
            FxDialog::Confirm => self.confirm = None,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use lx_core::effects::{Effect, Kind};

    fn names(w: &FxMain) -> Vec<Kind> {
        w.effects().iter().filter_map(|e| e.kind).collect()
    }

    #[test]
    fn preset_and_effect_commands_follow_sharex() {
        let mut w = FxMain::new(None, vec![Preset::sharex_default()], 5, Mode::Presets, String::new(), true);
        assert_eq!((w.preset, w.effect), (0, Some(0)), "index clamped, first effect selected");
        // AddEffect goes after the selected effect and is selected.
        w.add_effect(Effect::new(Kind::Blur, 0));
        assert_eq!(names(&w), [Kind::Canvas, Kind::Blur, Kind::TextWatermark]);
        assert_eq!(w.effect, Some(1));
        w.duplicate_effect();
        assert_eq!(names(&w), [Kind::Canvas, Kind::Blur, Kind::Blur, Kind::TextWatermark]);
        w.move_effect(1);
        assert_eq!((names(&w)[3], w.effect), (Kind::Blur, Some(3)));
        w.move_effect(1);
        assert_eq!(w.effect, Some(3), "already last");
        // Remove selects the one now at that index, or the last.
        w.remove_effect();
        assert_eq!((names(&w).len(), w.effect), (3, Some(2)));
        w.clear_effects();
        assert_eq!((names(&w).len(), w.effect), (0, None));
        // Presets: new, duplicate, move; removing the last one leaves a new empty one.
        w.new_preset();
        assert_eq!((w.presets.len(), w.preset), (2, 1));
        w.duplicate_preset();
        assert_eq!((w.presets.len(), w.preset), (3, 2));
        w.move_preset(-1);
        assert_eq!(w.preset, 1);
        for _ in 0..3 {
            w.remove_preset();
        }
        assert_eq!((w.presets.len(), w.preset), (1, 0));
        // Packaging needs a name.
        w.package_preset();
        assert_eq!(w.error, "Enter a preset name before creating a package.");
        w.presets[0].name = "Neon".into();
        w.package_preset();
        assert!(w.package.is_some() && matches!(w.requests.last(), Some(FxRequest::Open(FxDialog::Packager))));
    }

    #[test]
    fn import_adds_a_preset_with_effects_only() {
        let mut w = FxMain::new(None, vec![], 0, Mode::Presets, String::new(), true);
        assert_eq!(w.presets.len(), 1, "an empty list gets one preset");
        let folder = std::path::Path::new(r"C:\fx");
        w.import(r#"{"Name":"Empty","Effects":[]}"#, folder);
        assert_eq!(w.presets.len(), 1);
        w.import(r#"{"Name":"Img","Effects":[{"$type":"ShareX.ImageEffectsLib.DrawImage, ShareX.ImageEffectsLib","ImageLocation":"D:\\elsewhere\\a.png"},{"$type":"ShareX.ImageEffectsLib.DrawImage, ShareX.ImageEffectsLib","ImageLocation":"C:\\fx\\Img\\b.png"}]}"#, folder);
        assert_eq!((w.presets.len(), w.preset), (2, 1), "{}", w.error);
        assert_eq!(w.effects()[0].text("ImageLocation"), "", "outside the effects folder: cleared");
        assert_eq!(w.effects()[1].text("ImageLocation"), r"C:\fx\Img\b.png");
    }

    #[test]
    fn the_task_the_hotkey_and_the_menus_are_wired() {
        use crate::tasksettings::{TaskDoc, TaskView, AFTER_CAPTURE};
        let mut doc = TaskDoc::default();
        let v = TaskView::of(&doc);
        assert!(!v.image_effects && !v.effects_window && !v.effects_region_only && !v.effects_random);
        doc.set_flag("AfterCaptureJob", AFTER_CAPTURE, "AddImageEffects", true);
        doc.set("ImageSettings.ShowImageEffectsWindowAfterCapture", true);
        doc.set("ImageSettings.ImageEffectOnlyRegionCapture", true);
        doc.set("ImageSettings.UseRandomImageEffect", true);
        let v = TaskView::of(&doc);
        assert!(v.image_effects && v.effects_window && v.effects_region_only && v.effects_random);
        assert!(crate::tasksettings::honoured("ImageSettings.ImageEffectPresets"));
        assert_eq!(crate::jobs::Job::ImageEffects.run(false), Some(crate::jobs::Run::Cmd(crate::commands::Cmd::Effects(FxCmd::Tool))));
        assert_eq!(crate::app::command::parse("--image-effect"), Some(crate::app::command::IMAGE_EFFECT));
        assert!(crate::app::command::takes_path(crate::app::command::IMAGE_EFFECT));
        // After capture tasks: "Add image effects" is live, followed by the preset submenu.
        let s = crate::settings::Settings::default();
        let mut b = crate::commands::Builder::default();
        let entries = b.after_capture(&s);
        let i = entries.iter().position(|e| matches!(e, MenuEntry::Item { label, enabled: true, .. } if label == "Add image effects")).expect("live");
        match &entries[i + 1] {
            MenuEntry::Sub { label, entries, .. } => {
                assert_eq!(label, "Image effect preset");
                assert!(matches!(&entries[0], MenuEntry::Item { label, checked: Some(true), .. } if label == "Name"), "ShareX's default preset, selected");
            }
            _ => panic!("no preset submenu"),
        }
    }
}
