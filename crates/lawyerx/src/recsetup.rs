//! ShareX's screen recorder setup bar (ShareX/Presentation/ScreenRecording/
//! ScreenRecorderBar): shown after the area is chosen and before recording starts, to set
//! the start delay, sources, cursor and options, then Record or Cancel. It edits a draft of
//! the task's capture settings, written back on Record and on Cancel alike.
//! Spec: docs/port/small-windows-spec.md section 6.
//!
//! System audio and the microphone have their device menus; the camera's is in Task settings.
//! The highlighter's switch works (its settings are in Task settings and the Mouse highlighter
//! window).

use crate::sx::Sx;
use crate::tasksettings::TaskDoc;
use crate::theme;
use egui::{pos2, vec2, Align2, Color32, CornerRadius, Key, Rect as ERect, Sense, Stroke, StrokeKind};

const NOT_YET: &str = "Not in LawyerX yet";

/// The fields the bar edits (SRBS:43-88), as `CaptureSettings.*`.
#[derive(Clone, Debug, PartialEq)]
pub struct Draft {
    pub show_bar: bool,
    pub system_audio: bool,
    pub system_audio_device: String,
    pub microphone: bool,
    pub microphone_device: String,
    pub camera: bool,
    pub show_cursor: bool,
    pub highlighter: bool,
    pub start_delay_on: bool,
    pub start_delay: f64,
    pub fps: f64,
    pub gif_fps: f64,
    pub bitrate: f64,
    pub fixed: bool,
    pub duration: f64,
    pub show_timer: bool,
    pub labels: bool,
}

impl Draft {
    pub fn of(doc: &TaskDoc) -> Self {
        let c = |k: &str| format!("CaptureSettings.{k}");
        Self {
            show_bar: doc.bool(&c("ScreenRecordShowBar")),
            system_audio: doc.bool(&c("ScreenRecordSystemAudio")),
            system_audio_device: doc.str(&c("ScreenRecordSystemAudioDeviceId")).to_string(),
            microphone: doc.bool(&c("ScreenRecordMicrophone")),
            microphone_device: doc.str(&c("ScreenRecordMicrophoneDeviceId")).to_string(),
            camera: doc.bool(&c("ScreenRecordCamera")),
            show_cursor: doc.bool(&c("ScreenRecordShowCursor")),
            highlighter: doc.bool(&c("ScreenRecordMouseHighlighter")),
            start_delay_on: doc.bool(&c("ScreenRecordStartDelayEnabled")),
            start_delay: doc.num(&c("ScreenRecordStartDelay")),
            fps: doc.num(&c("ScreenRecordFPS")),
            gif_fps: doc.num(&c("GIFFPS")),
            bitrate: doc.num(&c("ScreenRecordVideoBitrate")),
            fixed: doc.bool(&c("ScreenRecordFixedDuration")),
            duration: doc.num(&c("ScreenRecordDuration")),
            show_timer: doc.bool(&c("ScreenRecordShowTimer")),
            labels: doc.bool(&c("ScreenRecordShowButtonLabels")),
        }
    }

    /// Writes the fields the bar can change; others stay as they are.
    pub fn write(&self, doc: &mut TaskDoc) {
        let c = |k: &str| format!("CaptureSettings.{k}");
        doc.set(&c("ScreenRecordShowBar"), self.show_bar);
        doc.set(&c("ScreenRecordSystemAudio"), self.system_audio);
        doc.set(&c("ScreenRecordSystemAudioDeviceId"), self.system_audio_device.clone());
        doc.set(&c("ScreenRecordMicrophone"), self.microphone);
        doc.set(&c("ScreenRecordMicrophoneDeviceId"), self.microphone_device.clone());
        doc.set(&c("ScreenRecordCamera"), self.camera);
        doc.set(&c("ScreenRecordShowCursor"), self.show_cursor);
        doc.set(&c("ScreenRecordMouseHighlighter"), self.highlighter);
        doc.set(&c("ScreenRecordStartDelayEnabled"), self.start_delay_on);
        doc.set(&c("ScreenRecordStartDelay"), self.start_delay);
        doc.set(&c("ScreenRecordFPS"), self.fps.round() as i64);
        doc.set(&c("GIFFPS"), self.gif_fps.round() as i64);
        doc.set(&c("ScreenRecordVideoBitrate"), self.bitrate.round() as i64);
        doc.set(&c("ScreenRecordFixedDuration"), self.fixed);
        doc.set(&c("ScreenRecordDuration"), self.duration);
        doc.set(&c("ScreenRecordShowTimer"), self.show_timer);
        doc.set(&c("ScreenRecordShowButtonLabels"), self.labels);
    }
}

/// AudioCaptureDevices: the output devices and the microphones, (endpoint id, name), read once.
pub type Devices = Vec<(String, String)>;

pub fn audio_devices() -> &'static (Devices, Devices) {
    static DEVICES: std::sync::OnceLock<(Devices, Devices)> = std::sync::OnceLock::new();
    DEVICES.get_or_init(|| (lx_platform::os::record::audio_devices(false), lx_platform::os::record::audio_devices(true)))
}

/// `<n> second(s)`, with up to two decimals for a delay set elsewhere.
pub fn seconds(n: f64) -> String {
    if (n - 1.0).abs() < 1e-9 {
        "1 second".into()
    } else if n.fract().abs() < 1e-9 {
        format!("{} seconds", n as i64)
    } else {
        let s = format!("{n:.2}");
        format!("{} seconds", s.trim_end_matches('0').trim_end_matches('.'))
    }
}

/// SRB.cs:502-536, in pixels: centred over the region, just above it, else just inside its
/// top; kept inside the work area.
pub fn place(region: lx_core::Rect, work: lx_core::Rect, size: (i32, i32), scale: f32) -> (i32, i32) {
    let (w, h) = size;
    let gap = (8.0 * scale).ceil() as i32;
    let inside = region.intersect(&work).unwrap_or(work);
    let mut x = inside.x + inside.w / 2 - w / 2;
    let mut y = region.y - h - gap;
    if y < work.y {
        y = region.y.max(work.y) + gap;
    }
    x = x.clamp(work.x, (work.right() - w).max(work.x));
    y = y.clamp(work.y, (work.bottom() - h).max(work.y));
    (x, y)
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SetupAction {
    Record,
    Cancel,
    /// Move the window with the pointer (the grip).
    Drag,
}

#[derive(Default)]
pub struct RecSetup {
    pub draft: Option<Draft>,
    pub gif: bool,
    /// The Options panel is open, on this tab (0 Recording, 1 Bar).
    options: Option<usize>,
    delay_menu: bool,
    /// A device menu is open: the microphone's (true) or system audio's, under this arrow.
    device_menu: Option<(bool, ERect)>,
    pub error: Option<String>,
    /// The size the content needs, in points.
    pub want: (f32, f32),
}

/// One toolbar control.
struct Ctl<'a> {
    icon: &'a str,
    label: &'a str,
    /// Some(on) for a toggle.
    toggle: Option<bool>,
    enabled: bool,
    tip: String,
}

const H: f32 = 36.0;

impl RecSetup {
    pub fn new(draft: Draft, gif: bool) -> Self {
        Self { draft: Some(draft), gif, ..Default::default() }
    }

    #[cfg(test)]
    pub fn open_for_test(&mut self, options: Option<usize>, delay_menu: bool) {
        self.options = options;
        self.delay_menu = delay_menu;
    }

    /// Losing focus closes the open panel.
    pub fn close_panel(&mut self) {
        self.options = None;
        self.delay_menu = false;
        self.device_menu = None;
    }

    fn ctl_width(&self, ui: &egui::Ui, c: &Ctl) -> f32 {
        let labels = self.draft.as_ref().is_some_and(|d| d.labels);
        if !labels {
            return 10.0 + 16.0 + 10.0;
        }
        let lw = ui.painter().layout_no_wrap(c.label.to_string(), theme::ui(13.0), Color32::WHITE).size().x;
        let ow = if c.toggle.is_some() { 6.0 + ui.painter().layout_no_wrap("Off".into(), theme::ui(11.0), Color32::WHITE).size().x } else { 0.0 };
        10.0 + 16.0 + 6.0 + lw + ow + 10.0
    }

    /// Draws a toolbar control; returns its click.
    fn draw_ctl(&self, ui: &mut egui::Ui, sx: &Sx, r: ERect, c: &Ctl, radius: CornerRadius, record: bool, id: &str) -> bool {
        let resp = ui.interact(r, ui.scope_id().with(("rs", id)), if c.enabled { Sense::click() } else { Sense::hover() });
        let p = ui.painter().clone();
        let on = c.toggle == Some(true) && c.enabled;
        let hover = c.enabled && resp.hovered();
        let (fill, border, ink) = if record {
            let base = if !c.enabled { Color32::from_rgb(0xB8, 0x32, 0x3F).gamma_multiply(0.35) } else if resp.is_pointer_button_down_on() { Color32::from_rgb(0xA0, 0x29, 0x35) } else if hover { Color32::from_rgb(0xCA, 0x3E, 0x4B) } else { Color32::from_rgb(0xB8, 0x32, 0x3F) };
            (base, base, Color32::WHITE)
        } else if on {
            (sx.accent, sx.accent_border, sx.on_accent)
        } else {
            (if hover { sx.control_hover } else { sx.control }, sx.control_border, if c.enabled { sx.text } else { sx.text.gamma_multiply(0.35) })
        };
        p.rect_filled(r, radius, fill);
        p.rect_stroke(r, radius, Stroke::new(1.0, border), StrokeKind::Inside);
        let labels = self.draft.as_ref().is_some_and(|d| d.labels);
        let mut x = if labels { r.min.x + 10.0 } else { r.center().x - 8.0 };
        crate::icons::modern(&p, c.icon, ERect::from_min_size(pos2(x, r.center().y - 8.0), vec2(16.0, 16.0)), 16.0, ink);
        if labels {
            x += 16.0 + 6.0;
            let g = p.layout_no_wrap(c.label.to_string(), theme::ui(13.0), ink);
            let w = g.size().x;
            p.galley(pos2(x, r.center().y - g.size().y / 2.0), g, ink);
            if let Some(state) = c.toggle {
                p.text(pos2(x + w + 6.0, r.center().y), Align2::LEFT_CENTER, if state { "On" } else { "Off" }, theme::ui(11.0), ink.gamma_multiply(0.8));
            }
        }
        let clicked = resp.clicked();
        resp.on_hover_ui(|ui| {
            ui.vertical_centered(|ui| {
                ui.label(&c.tip);
            });
        });
        clicked
    }

    pub fn ui(&mut self, ui: &mut egui::Ui, dark: bool) -> Option<SetupAction> {
        let sx = Sx::of(dark);
        let mut d = self.draft.clone()?;
        let full = ui.max_rect();
        let p = ui.painter().clone();
        p.rect_filled(full, CornerRadius::same(8), sx.bg_toolbar);
        p.rect_stroke(full, CornerRadius::same(8), Stroke::new(1.0, sx.border), StrokeKind::Inside);
        let mut action = None;
        let top = full.min.y + 3.0 + 2.0;
        let mut x = full.min.x + 3.0;
        // Grip.
        let grip = ERect::from_min_size(pos2(x + 3.0, top), vec2(24.0, H));
        let gr = ui.interact(grip, ui.scope_id().with("rs-grip"), Sense::drag());
        if gr.hovered() || gr.dragged() {
            ui.ctx().set_cursor_icon(egui::CursorIcon::Move);
        }
        if gr.drag_started() {
            action = Some(SetupAction::Drag);
        }
        crate::icons::modern(&p, "grip", grip, 16.0, sx.text_secondary);
        x = grip.max.x + 3.0;
        let square = CornerRadius::same(4);
        let left = CornerRadius { nw: 5, sw: 5, ne: 0, se: 0 };
        let right = CornerRadius { nw: 0, sw: 0, ne: 5, se: 5 };
        // Record.
        let rec = Ctl { icon: "circle", label: "Record", toggle: None, enabled: self.error.is_none(), tip: "Record".into() };
        let w = self.ctl_width(ui, &rec);
        let r = ERect::from_min_size(pos2(x + 3.0, top), vec2(w, H));
        if self.draw_ctl(ui, &sx, r, &rec, square, true, "record") {
            action = Some(SetupAction::Record);
        }
        x = r.max.x + 3.0;
        // A split control: toggle joined to an arrow.
        let split = |this: &mut Self, ui: &mut egui::Ui, x: &mut f32, c: Ctl, arrow_enabled: bool, id: &str| -> (bool, bool, ERect) {
            let w = this.ctl_width(ui, &c);
            let r = ERect::from_min_size(pos2(*x + 3.0, top), vec2(w, H));
            let a = ERect::from_min_size(pos2(r.max.x, top), vec2(30.0, H));
            let t = this.draw_ctl(ui, &sx, r, &c, left, false, id);
            let tip = format!("{} options", c.label);
            let arrow = Ctl { icon: "chevron-down", label: "", toggle: None, enabled: arrow_enabled, tip: if arrow_enabled { tip } else { format!("{tip}\n{NOT_YET}") } };
            let saved = this.draft.as_ref().map(|d| d.labels);
            if let Some(dd) = this.draft.as_mut() {
                dd.labels = false;
            }
            let ac = this.draw_ctl(ui, &sx, a, &arrow, right, false, &format!("{id}-arrow"));
            if let (Some(dd), Some(l)) = (this.draft.as_mut(), saved) {
                dd.labels = l;
            }
            *x = a.max.x + 3.0;
            (t, ac, a)
        };
        let delay_tip = format!("Start delay\n{}", if d.start_delay_on { seconds(d.start_delay) } else { "Off".into() });
        let (t, a, arrow_r) = split(self, ui, &mut x, Ctl { icon: if d.start_delay_on { "timer" } else { "timer-off" }, label: "Start delay", toggle: Some(d.start_delay_on), enabled: true, tip: delay_tip }, true, "delay");
        if t {
            d.start_delay_on = !d.start_delay_on;
        }
        if a {
            self.delay_menu = !self.delay_menu;
            self.options = None;
        }
        if !self.gif {
            let (outs, mics) = audio_devices();
            let name = |id: &str, all: &[(String, String)], default: &str| all.iter().find(|(i, _)| i == id).map(|(_, n)| n.clone()).unwrap_or_else(|| default.to_string());
            let tip = format!("System audio\n{}", name(&d.system_audio_device, outs, "Default output device"));
            let (t, a, r) = split(self, ui, &mut x, Ctl { icon: if d.system_audio { "volume" } else { "mute" }, label: "System audio", toggle: Some(d.system_audio), enabled: true, tip }, true, "audio");
            if t {
                d.system_audio = !d.system_audio;
            }
            if a {
                self.device_menu = if matches!(self.device_menu, Some((false, _))) { None } else { Some((false, r)) };
                self.delay_menu = false;
                self.options = None;
            }
            let tip = format!("Microphone\n{}", name(&d.microphone_device, mics, "Default microphone"));
            let (t, a, r) = split(self, ui, &mut x, Ctl { icon: if d.microphone { "microphone" } else { "microphone-off" }, label: "Microphone", toggle: Some(d.microphone), enabled: true, tip }, true, "mic");
            if t {
                d.microphone = !d.microphone;
            }
            if a {
                self.device_menu = if matches!(self.device_menu, Some((true, _))) { None } else { Some((true, r)) };
                self.delay_menu = false;
                self.options = None;
            }
        }
        let (t, _, _) = split(self, ui, &mut x, Ctl { icon: if d.camera { "webcam" } else { "webcam-off" }, label: "Camera", toggle: Some(d.camera), enabled: true, tip: "Camera".into() }, false, "camera");
        if t {
            d.camera = !d.camera;
        }
        let cursor = Ctl { icon: "pointer", label: "Cursor", toggle: Some(d.show_cursor), enabled: true, tip: "Cursor".into() };
        let w = self.ctl_width(ui, &cursor);
        let r = ERect::from_min_size(pos2(x + 3.0, top), vec2(w, H));
        if self.draw_ctl(ui, &sx, r, &cursor, square, false, "cursor") {
            d.show_cursor = !d.show_cursor;
        }
        x = r.max.x + 3.0;
        let (t, _, _) = split(self, ui, &mut x, Ctl { icon: "pointer-click", label: "Mouse highlighter", toggle: Some(d.highlighter), enabled: true, tip: "Mouse highlighter".into() }, false, "highlighter");
        if t {
            d.highlighter = !d.highlighter;
        }
        let opts = Ctl { icon: "settings", label: "Options", toggle: None, enabled: true, tip: "Options".into() };
        let w = self.ctl_width(ui, &opts);
        let r = ERect::from_min_size(pos2(x + 3.0, top), vec2(w, H));
        if self.draw_ctl(ui, &sx, r, &opts, square, false, "options") {
            // Opening the panel that is open closes it.
            self.options = if self.options.is_some() { None } else { Some(0) };
            self.delay_menu = false;
        }
        x = r.max.x + 3.0;
        // Cancel: 28 x 28, transparent.
        let close = ERect::from_min_size(pos2(x + 3.0, top + (H - 28.0) / 2.0), vec2(28.0, 28.0));
        let cr = ui.interact(close, ui.scope_id().with("rs-close"), Sense::click());
        if cr.hovered() {
            p.rect_filled(close, CornerRadius::same(4), if cr.is_pointer_button_down_on() { sx.control } else { sx.control_hover });
        }
        crate::icons::modern(&p, "close", close, 16.0, sx.text);
        if cr.on_hover_text("Cancel").clicked() {
            action = Some(SetupAction::Cancel);
        }
        let bar_w = close.max.x + 3.0 + 3.0 - full.min.x;
        let mut height = 3.0 + 2.0 + H + 2.0 + 3.0;
        let mut width = bar_w;

        // The error line.
        if let Some(e) = &self.error {
            let g = p.layout(e.clone(), theme::semibold(13.0), sx.text, 550f32.min(full.width() - 16.0).max(100.0));
            p.galley(pos2(full.min.x + 8.0, full.min.y + height + 3.0), g.clone(), sx.text);
            height += 6.0 + g.size().y;
            width = width.max(g.size().x + 16.0);
        }

        // The start delay menu, below its arrow, left edges aligned.
        if self.delay_menu {
            let m = ERect::from_min_size(pos2(arrow_r.min.x - 36.0 - 3.0, full.min.y + height + 6.0), vec2(150.0, 5.0 * 30.0 + 8.0));
            p.rect_filled(m, CornerRadius::same(6), sx.bg_panel);
            p.rect_stroke(m, CornerRadius::same(6), Stroke::new(1.0, sx.border), StrokeKind::Inside);
            for n in 1..=5 {
                let r = ERect::from_min_size(pos2(m.min.x + 4.0, m.min.y + 4.0 + (n - 1) as f32 * 30.0), vec2(m.width() - 8.0, 30.0));
                let resp = ui.interact(r, ui.scope_id().with(("rs-delay", n)), Sense::click());
                if resp.hovered() {
                    p.rect_filled(r, CornerRadius::same(4), sx.control_hover);
                }
                if (d.start_delay - n as f64).abs() < 1e-9 {
                    p.circle_filled(pos2(r.min.x + 12.0, r.center().y), 3.5, sx.text);
                }
                p.text(pos2(r.min.x + 26.0, r.center().y), Align2::LEFT_CENTER, seconds(n as f64), theme::ui(13.0), sx.text);
                if resp.clicked() {
                    d.start_delay = n as f64;
                    self.delay_menu = false;
                }
            }
            height = m.max.y - full.min.y + 3.0;
            width = width.max(m.max.x - full.min.x + 3.0);
        }

        // A device menu: the default, then each device; the chosen one has a dot.
        if let Some((mic, arrow)) = self.device_menu {
            let (outs, mics) = audio_devices();
            let all = if mic { mics } else { outs };
            let current = if mic { d.microphone_device.clone() } else { d.system_audio_device.clone() };
            let mut items: Vec<(String, String)> = vec![(String::new(), if mic { "Default microphone".into() } else { "Default output device".into() })];
            items.extend(all.iter().cloned());
            let w = items.iter().map(|(_, n)| p.layout_no_wrap(n.clone(), theme::ui(13.0), Color32::WHITE).size().x).fold(150.0f32, f32::max) + 40.0;
            let m = ERect::from_min_size(pos2(arrow.max.x - w, full.min.y + height + 6.0), vec2(w, items.len() as f32 * 30.0 + 8.0));
            let m = m.translate(vec2((full.min.x + 3.0 - m.min.x).max(0.0), 0.0));
            p.rect_filled(m, CornerRadius::same(6), sx.bg_panel);
            p.rect_stroke(m, CornerRadius::same(6), Stroke::new(1.0, sx.border), StrokeKind::Inside);
            for (n, (id, label)) in items.iter().enumerate() {
                let r = ERect::from_min_size(pos2(m.min.x + 4.0, m.min.y + 4.0 + n as f32 * 30.0), vec2(m.width() - 8.0, 30.0));
                let resp = ui.interact(r, ui.scope_id().with(("rs-device", mic, n)), Sense::click());
                if resp.hovered() {
                    p.rect_filled(r, CornerRadius::same(4), sx.control_hover);
                }
                if *id == current {
                    p.circle_filled(pos2(r.min.x + 12.0, r.center().y), 3.5, sx.text);
                }
                p.text(pos2(r.min.x + 26.0, r.center().y), Align2::LEFT_CENTER, label, theme::ui(13.0), sx.text);
                if resp.clicked() {
                    if mic {
                        d.microphone_device = id.clone();
                        d.microphone = true;
                    } else {
                        d.system_audio_device = id.clone();
                        d.system_audio = true;
                    }
                    self.device_menu = None;
                }
            }
            height = m.max.y - full.min.y + 3.0;
            width = width.max(m.max.x - full.min.x + 3.0);
        }

        // The Options panel (SRB.cs:431-460).
        if let Some(tab) = self.options {
            let pw = width.max(400.0) - 6.0;
            let panel_top = full.min.y + height + 3.0;
            let rows = if tab == 0 { if self.gif { 3 } else { 4 } } else { 3 };
            let ph = 12.0 + 28.0 + 8.0 + 32.0 + 8.0 + rows as f32 * 40.0 + 12.0;
            let panel = ERect::from_min_size(pos2(full.min.x + 3.0, panel_top), vec2(pw, ph));
            p.rect_filled(panel, CornerRadius::same(6), sx.bg_panel);
            p.rect_stroke(panel, CornerRadius::same(6), Stroke::new(1.0, sx.border), StrokeKind::Inside);
            let inner = panel.shrink(12.0);
            p.text(pos2(inner.min.x, inner.min.y + 14.0), Align2::LEFT_CENTER, "Options", theme::semibold(14.0), sx.text);
            let pc = ERect::from_min_size(pos2(inner.max.x - 28.0, inner.min.y), vec2(28.0, 28.0));
            let pcr = ui.interact(pc, ui.scope_id().with("rs-panel-close"), Sense::click());
            if pcr.hovered() {
                p.rect_filled(pc, CornerRadius::same(4), sx.control_hover);
            }
            crate::icons::modern(&p, "close", pc, 16.0, sx.text);
            if pcr.on_hover_text("Close").clicked() {
                self.options = None;
            }
            // Tabs.
            let mut tx = inner.min.x;
            let ty = inner.min.y + 28.0 + 8.0;
            for (k, name) in ["Recording", "Bar"].into_iter().enumerate() {
                let tw = p.layout_no_wrap(name.to_string(), theme::ui(14.0), Color32::WHITE).size().x + 20.0;
                let r = ERect::from_min_size(pos2(tx, ty), vec2(tw, 32.0));
                let resp = ui.interact(r, ui.scope_id().with(("rs-tab", k)), Sense::click());
                let active = tab == k;
                p.text(r.center(), Align2::CENTER_CENTER, name, theme::ui(14.0), if active || resp.hovered() { sx.text } else { sx.text_secondary });
                if active {
                    p.hline((r.min.x + 6.0)..=(r.max.x - 6.0), r.max.y - 2.0, Stroke::new(2.0, sx.accent));
                }
                if resp.clicked() {
                    self.options = Some(k);
                }
                tx = r.max.x + 4.0;
            }
            let body = ERect::from_min_max(pos2(inner.min.x, ty + 32.0 + 8.0), inner.max);
            let mut c = ui.new_child(egui::UiBuilder::new().max_rect(body).layout(egui::Layout::top_down(egui::Align::Min)));
            c.spacing_mut().item_spacing.y = 10.0;
            let row = |c: &mut egui::Ui, label: &str, enabled: bool, value: &mut f64, min: f64, max: f64, step: f64, decimals: usize| {
                let (r, _) = c.allocate_exact_size(vec2(body.width(), 30.0), Sense::hover());
                c.painter().text(pos2(r.min.x, r.center().y), Align2::LEFT_CENTER, label, theme::semibold(13.0), if enabled { sx.text } else { sx.text.gamma_multiply(0.45) });
                let mut cc = c.new_child(egui::UiBuilder::new().max_rect(r).layout(egui::Layout::right_to_left(egui::Align::Center)));
                crate::settingsui::number_box(&mut cc, &sx, value, min, max, step, decimals, enabled);
            };
            if tab == 0 {
                if self.gif {
                    row(&mut c, "GIF FPS:", true, &mut d.gif_fps, 1.0, 30.0, 1.0, 0);
                } else {
                    row(&mut c, "Screen recording FPS:", true, &mut d.fps, 1.0, 120.0, 1.0, 0);
                    row(&mut c, "Video bitrate (kbps):", true, &mut d.bitrate, 100.0, 200000.0, 100.0, 0);
                }
                crate::settingsui::check_box_response(&mut c, &sx, "Use fixed duration", &mut d.fixed, true);
                let fixed = d.fixed;
                row(&mut c, "Duration (seconds):", fixed, &mut d.duration, 0.1, 86400.0, 0.1, 1);
            } else {
                crate::settingsui::check_box_response(&mut c, &sx, "Show recorder bar before recording", &mut d.show_bar, true);
                crate::settingsui::check_box_response(&mut c, &sx, "Show recording timer", &mut d.show_timer, true);
                crate::settingsui::check_box_response(&mut c, &sx, "Show recording toolbar button labels", &mut d.labels, true);
            }
            height = panel.max.y - full.min.y + 3.0;
            width = width.max(pw + 6.0);
        }

        // Escape: the open panel or menu, else cancel.
        if ui.input(|i| i.key_pressed(Key::Escape)) && !ui.ctx().text_edit_focused() {
            if self.options.is_some() || self.delay_menu || self.device_menu.is_some() {
                self.close_panel();
            } else {
                action = Some(SetupAction::Cancel);
            }
        }
        self.draft = Some(d);
        self.want = (width.ceil(), height.ceil());
        action
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn delay_texts() {
        assert_eq!(seconds(1.0), "1 second");
        assert_eq!(seconds(3.0), "3 seconds");
        assert_eq!(seconds(2.5), "2.5 seconds");
        assert_eq!(seconds(1.25), "1.25 seconds");
    }

    #[test]
    fn bar_sits_above_the_region_or_just_inside() {
        let work = lx_core::Rect::new(0, 0, 1920, 1040);
        let (x, y) = place(lx_core::Rect::new(500, 400, 800, 400), work, (400, 46), 1.0);
        assert_eq!((x, y), (500 + 400 - 200, 400 - 46 - 8));
        // A region at the top: just inside its top edge.
        let (_, y) = place(lx_core::Rect::new(0, 0, 1920, 1080), work, (400, 46), 1.0);
        assert_eq!(y, 8);
    }

    #[test]
    fn draft_round_trips_the_fields_it_edits() {
        let mut doc = TaskDoc::default();
        let mut d = Draft::of(&doc);
        assert!(d.show_bar && d.system_audio && !d.start_delay_on);
        d.start_delay_on = true;
        d.start_delay = 2.0;
        d.fps = 60.0;
        d.write(&mut doc);
        let back = Draft::of(&doc);
        assert_eq!(back, d);
    }

    #[test]
    fn every_bar_icon_exists() {
        for k in ["grip", "circle", "timer", "timer-off", "volume", "mute", "microphone-off", "webcam-off", "pointer", "pointer-click", "chevron-down", "settings", "close"] {
            assert!(crate::icons::modern_exists(k), "{k}");
        }
    }
}
