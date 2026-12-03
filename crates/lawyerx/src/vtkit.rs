//! Shared parts of the video tool windows (docs/port/video-tools-spec.md): ShareX's tool styles
//! (`tool-panel`, `section-heading`, `row-label`, `path-text`) and its 40 px Fluent controls
//! (Button, ComboBox, NumericUpDown, TextBox, CheckBox, ToggleSwitch, Slider, RadioButton,
//! ProgressBar), drawn at fixed rectangles as the windows lay them out; the file dialogs the
//! windows ask for; and the one place that owns all seven windows for `dialogs.rs`.

use crate::commands::Dialog;
use crate::menus::{self, Entry as MenuEntry, Popup};
use crate::sx::Sx;
use crate::theme;
use egui::{pos2, vec2, Align2, Color32, CornerRadius, FontId, Id, Pos2, Rect as ERect, Response, Sense, Stroke, StrokeKind, Ui};
use std::path::PathBuf;

pub const NOT_YET: &str = "Not in LawyerX yet";
/// Control height (ShareX's Button, TextBox, ComboBox and NumericUpDown).
pub const H: f32 = 40.0;
/// ShareX's TaskMode.Cancel.Border, used for error text.
pub const ERROR_RED: Color32 = Color32::from_rgb(0xEF, 0x44, 0x44);
/// "Goldenrod", the warning cards' border and icon.
pub const GOLDENROD: Color32 = Color32::from_rgb(0xDA, 0xA5, 0x20);

pub fn normal(size: f32) -> FontId {
    theme::ui(size)
}

pub fn semi(size: f32) -> FontId {
    theme::semibold(size)
}

/// Greys a colour as a disabled control (ShareX: opacity 0.35 on buttons).
pub fn dim(c: Color32) -> Color32 {
    c.gamma_multiply(0.4)
}

pub fn text_w(ui: &Ui, text: &str, font: &FontId) -> f32 {
    ui.painter().layout_no_wrap(text.to_string(), font.clone(), Color32::WHITE).size().x
}

/// `Border.tool-panel`: panel fill, 1 px border, 4 px corners.
pub fn panel(ui: &Ui, sx: &Sx, r: ERect) {
    let p = ui.painter();
    p.rect_filled(r, CornerRadius::same(4), sx.bg_panel);
    p.rect_stroke(r, CornerRadius::same(4), Stroke::new(1.0, sx.border), StrokeKind::Inside);
}

/// A panel with its own radius and fill (`section-card`, `info-card`).
pub fn card(ui: &Ui, r: ERect, radius: u8, fill: Color32, border: Color32) {
    let p = ui.painter();
    p.rect_filled(r, CornerRadius::same(radius), fill);
    p.rect_stroke(r, CornerRadius::same(radius), Stroke::new(1.0, border), StrokeKind::Inside);
}

/// Text at the left of `r`, vertically centred, cut with an ellipsis to fit.
pub fn label(ui: &Ui, r: ERect, text: &str, font: FontId, color: Color32) {
    let p = ui.painter();
    let shown = crate::mainwin::truncate(p, text, font.clone(), r.width().max(1.0));
    p.text(pos2(r.min.x, r.center().y), Align2::LEFT_CENTER, shown, font, color);
}

/// Text centred in `r`.
pub fn label_centred(ui: &Ui, r: ERect, text: &str, font: FontId, color: Color32) {
    ui.painter().text(r.center(), Align2::CENTER_CENTER, text, font, color);
}

/// Wrapped text from the top-left of `r`; returns its height.
pub fn wrapped(ui: &Ui, r: ERect, text: &str, font: FontId, color: Color32) -> f32 {
    let g = ui.painter().layout(text.to_string(), font, color, r.width().max(1.0));
    let h = g.size().y;
    ui.painter().galley(r.min, g, color);
    h
}

pub fn wrapped_height(ui: &Ui, text: &str, font: FontId, width: f32) -> f32 {
    ui.painter().layout(text.to_string(), font, Color32::WHITE, width.max(1.0)).size().y
}

/// The natural width of a ShareX button: padding 10, an optional 13 px icon 8 from the text.
pub fn button_w(ui: &Ui, icon: Option<&str>, label: &str) -> f32 {
    let tw = if label.is_empty() { 0.0 } else { text_w(ui, label, &normal(13.0)) };
    let iw = if icon.is_some() { 13.0 } else { 0.0 };
    let gap = if icon.is_some() && !label.is_empty() { 8.0 } else { 0.0 };
    10.0 + iw + gap + tw + 10.0
}

/// A ShareX Button: control fill, hover fill, 1 px border, 4 px corners, Normal 13 text,
/// optional icon 8 px before the text, content centred. Disabled draws at 35 % opacity.
#[allow(clippy::too_many_arguments)]
pub fn button(ui: &mut Ui, sx: &Sx, r: ERect, id: impl std::hash::Hash + std::fmt::Debug, icon: Option<&str>, label: &str, enabled: bool, tip: Option<&str>) -> Response {
    let resp = ui.interact(r, ui.scope_id().with(("vt-btn", id)), if enabled { Sense::click() } else { Sense::hover() });
    let p = ui.painter();
    let hover = enabled && resp.hovered();
    let fill = if hover { sx.control_hover } else { sx.control };
    let alpha = if enabled { 1.0 } else { 0.35 };
    p.rect_filled(r, CornerRadius::same(4), fill.gamma_multiply(alpha));
    p.rect_stroke(r, CornerRadius::same(4), Stroke::new(1.0, sx.border.gamma_multiply(alpha)), StrokeKind::Inside);
    let ink = sx.text.gamma_multiply(alpha);
    let font = normal(13.0);
    let tw = if label.is_empty() { 0.0 } else { text_w(ui, label, &font) };
    let iw = if icon.is_some() { 13.0 } else { 0.0 };
    let gap = if icon.is_some() && !label.is_empty() { 8.0 } else { 0.0 };
    let mut x = r.center().x - (iw + gap + tw) / 2.0;
    if let Some(i) = icon {
        crate::icons::modern(ui.painter(), i, ERect::from_min_size(pos2(x, r.center().y - 6.5), vec2(13.0, 13.0)), 13.0, ink);
        x += iw + gap;
    }
    if !label.is_empty() {
        ui.painter().text(pos2(x, r.center().y), Align2::LEFT_CENTER, label, font, ink);
    }
    match tip {
        Some(t) => resp.on_hover_text(t),
        None => resp,
    }
}

/// A button ShareX has that LawyerX cannot do yet: drawn disabled with the "Not in LawyerX yet" tip.
pub fn button_soon(ui: &mut Ui, sx: &Sx, r: ERect, id: impl std::hash::Hash + std::fmt::Debug, icon: Option<&str>, label: &str) {
    button(ui, sx, r, id, icon, label, false, None).on_hover_text(NOT_YET);
}

/// A ComboBox (40 high, padding 8,6, chevron at the right). Returns its response; the caller
/// opens the list on a click with [`Dropdowns::open`].
pub fn combo_box(ui: &mut Ui, sx: &Sx, r: ERect, id: impl std::hash::Hash + std::fmt::Debug, shown: &str, enabled: bool) -> Response {
    let resp = ui.interact(r, ui.scope_id().with(("vt-combo", id)), if enabled { Sense::click() } else { Sense::hover() });
    let p = ui.painter();
    let fill = if !enabled { sx.control_disabled } else if resp.hovered() { sx.control_hover } else { sx.control };
    p.rect_filled(r, CornerRadius::same(4), fill);
    p.rect_stroke(r, CornerRadius::same(4), Stroke::new(1.0, sx.border), StrokeKind::Inside);
    let ink = if enabled { sx.text } else { dim(sx.text) };
    let font = normal(13.0);
    let tr = ERect::from_min_max(pos2(r.min.x + 12.0, r.min.y), pos2(r.max.x - 32.0, r.max.y));
    label(ui, tr, shown, font, ink);
    crate::icons::modern(ui.painter(), "chevron-down", ERect::from_min_size(pos2(r.max.x - 26.0, r.min.y), vec2(12.0, r.height())), 12.0, ink);
    resp
}

/// The open drop-down list of one window, tagged with which combo opened it.
#[derive(Default)]
pub struct Dropdowns {
    open: Option<(Popup, &'static str)>,
}

impl Dropdowns {
    /// Opens `options` below `r`, the current one checked. `available[i]` false greys a choice.
    pub fn open(&mut self, tag: &'static str, r: ERect, options: &[String], selected: usize, available: &[bool]) {
        let entries = options
            .iter()
            .enumerate()
            .map(|(i, o)| {
                let ok = available.get(i).copied().unwrap_or(true);
                MenuEntry::Item { icon: None, label: if ok { o.clone() } else { format!("{o}  (not in LawyerX yet)") }, shortcut: String::new(), checked: Some(i == selected), enabled: ok, action: i as u32 }
            })
            .collect();
        self.open = Some((Popup::new(Id::NULL.with(("vt-dropdown", tag)), r.left_bottom(), entries), tag));
    }

    pub fn is_open(&self) -> bool {
        self.open.is_some()
    }

    /// Shows the open list; returns the tag and the index chosen.
    pub fn show(&mut self, ctx: &egui::Context, dark: bool) -> Option<(&'static str, usize)> {
        let (popup, tag) = self.open.as_mut()?;
        let tag = *tag;
        match menus::show(ctx, popup, dark) {
            menus::Outcome::Open => None,
            menus::Outcome::Dismissed => {
                self.open = None;
                None
            }
            menus::Outcome::Chose(a) => {
                self.open = None;
                Some((tag, a as usize))
            }
        }
    }

    pub fn close(&mut self) {
        self.open = None;
    }
}

/// A TextBox: 40 high, padding 8,6, 4 px corners; `placeholder` in the secondary colour when empty.
#[allow(clippy::too_many_arguments)]
pub fn text_box(ui: &mut Ui, sx: &Sx, r: ERect, id: impl std::hash::Hash + std::fmt::Debug, value: &mut String, placeholder: &str, enabled: bool, centred: bool) -> Response {
    let p = ui.painter().clone();
    let fill = if !enabled { sx.control_disabled } else { sx.control };
    p.rect_filled(r, CornerRadius::same(4), fill);
    p.rect_stroke(r, CornerRadius::same(4), Stroke::new(1.0, sx.border), StrokeKind::Inside);
    let mut child = ui.new_child(egui::UiBuilder::new().max_rect(r).id_salt(("vt-text", id)));
    child.set_clip_rect(r.intersect(ui.clip_rect()));
    let edit = egui::TextEdit::singleline(value)
        .font(normal(13.0))
        .text_color(if enabled { sx.text } else { dim(sx.text) })
        .frame(egui::Frame::NONE.inner_margin(egui::Margin::symmetric(8, 6)))
        .align(if centred { Align2::CENTER_CENTER } else { Align2::LEFT_CENTER })
        .hint_text(egui::RichText::new(placeholder).color(sx.text_secondary.gamma_multiply(0.6)))
        .desired_width(r.width())
        .min_size(r.size());
    child.add_enabled(enabled, edit)
}

/// A NumericUpDown: 40 high, centred value, spin buttons at the right; whole numbers.
/// Returns true when the value changed.
#[allow(clippy::too_many_arguments)]
pub fn number(ui: &mut Ui, sx: &Sx, r: ERect, id: impl std::hash::Hash + std::fmt::Debug + Copy, value: &mut f64, min: f64, max: f64, step: f64, enabled: bool) -> bool {
    let p = ui.painter().clone();
    let resp_hover = ui.rect_contains_pointer(r);
    let fill = if !enabled { sx.control_disabled } else if resp_hover { sx.control_hover } else { sx.control };
    p.rect_filled(r, CornerRadius::same(4), fill);
    p.rect_stroke(r, CornerRadius::same(4), Stroke::new(1.0, sx.border), StrokeKind::Inside);
    let spin_w = 24.0;
    let field = ERect::from_min_max(r.min, pos2(r.max.x - spin_w, r.max.y));
    let before = *value;
    let mut child = ui.new_child(egui::UiBuilder::new().max_rect(field).id_salt(("vt-num", id)).layout(egui::Layout::centered_and_justified(egui::Direction::LeftToRight)));
    let wv = &mut child.visuals_mut().widgets;
    for w in [&mut wv.inactive, &mut wv.hovered, &mut wv.active, &mut wv.noninteractive] {
        w.bg_stroke = Stroke::NONE;
        w.bg_fill = Color32::TRANSPARENT;
        w.weak_bg_fill = Color32::TRANSPARENT;
        w.fg_stroke = Stroke::new(1.0, if enabled { sx.text } else { dim(sx.text) });
    }
    child.visuals_mut().override_text_color = Some(if enabled { sx.text } else { dim(sx.text) });
    child.style_mut().override_font_id = Some(normal(13.0));
    child.add_enabled(enabled, egui::DragValue::new(value).range(min..=max).speed(step.max(1.0) * 0.25).max_decimals(0));
    if step.fract() == 0.0 {
        // FormatString "0": the boxes hold whole numbers, whatever is typed.
        *value = value.round().clamp(min, max);
    }
    let up = ERect::from_min_max(pos2(r.max.x - spin_w, r.min.y + 2.0), pos2(r.max.x - 2.0, r.center().y));
    let down = ERect::from_min_max(pos2(r.max.x - spin_w, r.center().y), pos2(r.max.x - 2.0, r.max.y - 2.0));
    for (rect, dir, icon) in [(up, 1.0, "chevron-up"), (down, -1.0, "chevron-down")] {
        let resp = ui.interact(rect, ui.scope_id().with(("vt-spin", id, icon)), if enabled { Sense::click() } else { Sense::hover() });
        if enabled && resp.hovered() {
            p.rect_filled(rect, CornerRadius::same(3), sx.control_hover);
        }
        crate::icons::modern(&p, icon, rect, 10.0, if enabled { sx.text } else { dim(sx.text) });
        if resp.clicked() {
            *value = (*value + dir * step).clamp(min, max);
        }
    }
    if enabled && resp_hover {
        let scroll: f32 = ui.input(|i| i.events.iter().map(|e| if let egui::Event::MouseWheel { delta, .. } = e { delta.y } else { 0.0 }).sum());
        if scroll != 0.0 {
            *value = (*value + scroll.signum() as f64 * step).clamp(min, max);
        }
    }
    (*value - before).abs() > f64::EPSILON
}

/// A CheckBox at `at` (20 px box 8 from its text). Returns true when it changed.
#[allow(clippy::too_many_arguments)]
pub fn check(ui: &mut Ui, sx: &Sx, r: ERect, id: impl std::hash::Hash + std::fmt::Debug, text: &str, value: &mut bool, enabled: bool, font: FontId) -> bool {
    let resp = ui.interact(r, ui.scope_id().with(("vt-check", id)), if enabled { Sense::click() } else { Sense::hover() });
    let before = *value;
    if resp.clicked() {
        *value = !*value;
    }
    let p = ui.painter();
    let b = ERect::from_center_size(pos2(r.min.x + 10.0, r.center().y), vec2(20.0, 20.0));
    if *value {
        let fill = if enabled { if resp.hovered() { sx.accent_end } else { sx.accent } } else { dim(sx.accent) };
        p.rect_filled(b, CornerRadius::same(4), fill);
        crate::icons::modern(p, "check", b, 14.0, sx.on_accent);
    } else {
        let fill = if !enabled { sx.control_disabled } else if resp.hovered() { sx.control_hover } else { sx.control };
        p.rect_filled(b, CornerRadius::same(4), fill);
        p.rect_stroke(b, CornerRadius::same(4), Stroke::new(1.0, if enabled { sx.text_secondary.gamma_multiply(0.8) } else { dim(sx.text_secondary) }), StrokeKind::Inside);
    }
    if !text.is_empty() {
        let tr = ERect::from_min_max(pos2(b.max.x + 8.0, r.min.y), r.max);
        label(ui, tr, text, font, if enabled { sx.text } else { dim(sx.text) });
    }
    before != *value
}

/// The width a check box with this text takes.
pub fn check_w(ui: &Ui, text: &str, font: &FontId) -> f32 {
    20.0 + 8.0 + text_w(ui, text, font)
}

/// A Fluent ToggleSwitch without On/Off text: 40 x 20 track at the right of `r`.
pub fn switch(ui: &mut Ui, sx: &Sx, r: ERect, id: impl std::hash::Hash + std::fmt::Debug, value: &mut bool, enabled: bool) -> bool {
    let track = ERect::from_min_size(pos2(r.max.x - 40.0, r.center().y - 10.0), vec2(40.0, 20.0));
    let resp = ui.interact(track.expand(4.0), ui.scope_id().with(("vt-switch", id)), if enabled { Sense::click() } else { Sense::hover() });
    let before = *value;
    if resp.clicked() {
        *value = !*value;
    }
    let p = ui.painter();
    let hover = enabled && resp.hovered();
    let knob = if hover { 7.0 } else { 6.0 };
    if *value {
        p.rect_filled(track, CornerRadius::same(10), if enabled { sx.accent } else { dim(sx.accent) });
        p.circle_filled(pos2(track.max.x - 10.0, track.center().y), knob, sx.on_accent);
    } else {
        let ink = if enabled { sx.text } else { dim(sx.text) };
        if hover {
            p.rect_filled(track, CornerRadius::same(10), sx.control_hover);
        }
        p.rect_stroke(track, CornerRadius::same(10), Stroke::new(1.0, ink), StrokeKind::Inside);
        p.circle_filled(pos2(track.min.x + 10.0, track.center().y), knob - 1.0, ink);
    }
    before != *value
}

/// A switch row (`Grid ColumnDefinitions="*,Auto" MinHeight="30"`): Normal text left, switch right.
pub fn switch_row(ui: &mut Ui, sx: &Sx, r: ERect, id: impl std::hash::Hash + std::fmt::Debug, text: &str, value: &mut bool, enabled: bool) -> bool {
    let tr = ERect::from_min_max(r.min, pos2(r.max.x - 48.0, r.max.y));
    label(ui, tr, text, normal(13.0), if enabled { sx.text_secondary } else { dim(sx.text_secondary) });
    switch(ui, sx, r, id, value, enabled)
}

/// A RadioButton: 20 px ring, checked = accent fill with a dot; Normal text 8 px after.
pub fn radio(ui: &mut Ui, sx: &Sx, r: ERect, id: impl std::hash::Hash + std::fmt::Debug, text: &str, selected: bool, enabled: bool, tip: Option<&str>) -> Response {
    let resp = ui.interact(r, ui.scope_id().with(("vt-radio", id)), if enabled { Sense::click() } else { Sense::hover() });
    let p = ui.painter();
    let c = pos2(r.min.x + 10.0, r.center().y);
    if selected {
        p.circle_filled(c, 10.0, if enabled { sx.accent } else { dim(sx.accent) });
        p.circle_filled(c, 4.0, sx.on_accent);
    } else {
        p.circle_filled(c, 10.0, if enabled && resp.hovered() { sx.control_hover } else { sx.control });
        p.circle_stroke(c, 9.5, Stroke::new(1.0, if enabled { sx.text_secondary.gamma_multiply(0.8) } else { dim(sx.text_secondary) }));
    }
    label(ui, ERect::from_min_max(pos2(r.min.x + 28.0, r.min.y), r.max), text, normal(13.0), if enabled { sx.text } else { dim(sx.text) });
    match tip {
        Some(t) => resp.on_hover_text(t),
        None => resp,
    }
}

pub fn radio_w(ui: &Ui, text: &str) -> f32 {
    28.0 + text_w(ui, text, &normal(13.0))
}

/// A horizontal Slider: 4 px track (accent up to the value), 20 px thumb with a 4 px ring.
/// Returns the response; `value` follows drags and clicks.
#[allow(clippy::too_many_arguments)]
pub fn slider(ui: &mut Ui, sx: &Sx, r: ERect, id: impl std::hash::Hash + std::fmt::Debug, value: &mut f64, min: f64, max: f64, step: f64, enabled: bool) -> Response {
    let resp = ui.interact(r, ui.scope_id().with(("vt-slider", id)), if enabled { Sense::click_and_drag() } else { Sense::hover() });
    let x0 = r.min.x + 10.0;
    let x1 = r.max.x - 10.0;
    if enabled && (resp.dragged() || resp.clicked() || resp.drag_started()) {
        if let Some(pt) = resp.interact_pointer_pos() {
            let f = ((pt.x - x0) / (x1 - x0).max(1.0)).clamp(0.0, 1.0) as f64;
            let mut v = min + f * (max - min);
            if step > 0.0 {
                v = (v / step).round() * step;
            }
            *value = v.clamp(min, max);
        }
    }
    let f = if max > min { ((*value - min) / (max - min)).clamp(0.0, 1.0) as f32 } else { 0.0 };
    let x = x0 + f * (x1 - x0);
    let y = r.center().y;
    let p = ui.painter();
    let rest = if sx.dark { Color32::from_rgb(0x55, 0x55, 0x55) } else { Color32::from_rgb(0xC8, 0xC8, 0xCC) };
    let accent = if enabled { sx.accent_border } else { dim(sx.accent_border) };
    p.rect_filled(ERect::from_min_max(pos2(x0, y - 2.0), pos2(x1, y + 2.0)), CornerRadius::same(2), rest);
    p.rect_filled(ERect::from_min_max(pos2(x0, y - 2.0), pos2(x, y + 2.0)), CornerRadius::same(2), accent);
    p.circle_filled(pos2(x, y), 10.0, sx.control);
    let ring = if enabled && (resp.hovered() || resp.dragged()) { 3.0 } else { 4.0 };
    p.circle_filled(pos2(x, y), 10.0 - ring, accent);
    resp
}

/// A ProgressBar: rounded track, accent value; `None` = indeterminate (a moving segment).
pub fn progress(ui: &Ui, sx: &Sx, r: ERect, fraction: Option<f32>) {
    let p = ui.painter();
    let radius = CornerRadius::same((r.height() / 2.0).floor() as u8);
    let track = if sx.dark { Color32::from_rgb(0x45, 0x45, 0x45) } else { Color32::from_rgb(0xD6, 0xD6, 0xDA) };
    p.rect_filled(r, radius, track);
    match fraction {
        Some(f) => {
            let w = r.width() * f.clamp(0.0, 1.0);
            if w > 0.0 {
                p.rect_filled(ERect::from_min_size(r.min, vec2(w, r.height())), radius, sx.accent);
            }
        }
        None => {
            let t = ui.input(|i| i.time) as f32;
            let seg = r.width() * 0.3;
            let phase = (t * 0.8).fract();
            let x = r.min.x - seg + phase * (r.width() + seg);
            let a = x.max(r.min.x);
            let b = (x + seg).min(r.max.x);
            if b > a {
                p.rect_filled(ERect::from_min_max(pos2(a, r.min.y), pos2(b, r.max.y)), radius, sx.accent);
            }
            ui.ctx().request_repaint();
        }
    }
}

/// Paints an icon in a square at `c`.
pub fn icon(ui: &Ui, name: &str, c: Pos2, size: f32, color: Color32) {
    crate::icons::modern(ui.painter(), name, ERect::from_center_size(c, vec2(size, size)), size, color);
}

/// Files dropped on the window this frame.
pub fn dropped(ui: &Ui) -> Vec<PathBuf> {
    ui.ctx().input(|i| i.raw.dropped_files.iter().map(|f| f.path().to_path_buf()).filter(|p| !p.as_os_str().is_empty()).collect())
}

/// ShareX's `ToSizeString()` (decimal units, two decimals).
pub fn size_string(size: u64) -> String {
    const SUFFIX: [&str; 7] = ["B", "KB", "MB", "GB", "TB", "PB", "EB"];
    if size < 1000 {
        return format!("{size} B");
    }
    let place = ((size as f64).ln() / 1000f64.ln()).floor() as usize;
    let place = place.min(SUFFIX.len() - 1);
    format!("{:.2} {}", size as f64 / 1000f64.powi(place as i32), SUFFIX[place])
}

/// A whole number with thousands separators (C#'s "N0" in English).
pub fn thousands(n: u64) -> String {
    let s = n.to_string();
    let mut out = String::new();
    for (i, c) in s.chars().enumerate() {
        if i > 0 && (s.len() - i) % 3 == 0 {
            out.push(',');
        }
        out.push(c);
    }
    out
}

/// A file or folder dialog a video tool window asks the app to show.
#[derive(Clone, Debug, PartialEq)]
pub struct Pick {
    /// The window that gets the answer.
    pub dialog: Dialog,
    /// Which of that window's questions this is.
    pub slot: &'static str,
    pub kind: PickKind,
    pub title: String,
    /// Filter name and pattern (`*.mp4;*.mkv`), first filter; "All files" is added after it.
    pub filter: Option<(String, String)>,
    pub start: Option<PathBuf>,
    /// The suggested file name of a save dialog.
    pub name: String,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PickKind {
    File,
    Files,
    Folder,
    Save,
}

impl Pick {
    pub fn new(dialog: Dialog, slot: &'static str, kind: PickKind, title: &str) -> Self {
        Self { dialog, slot, kind, title: title.to_string(), filter: None, start: None, name: String::new() }
    }

    pub fn filter(mut self, name: &str, pattern: &str) -> Self {
        self.filter = Some((name.to_string(), pattern.to_string()));
        self
    }

    pub fn start(mut self, dir: Option<PathBuf>) -> Self {
        self.start = dir.filter(|d| d.is_dir());
        self
    }

    pub fn name(mut self, name: &str) -> Self {
        self.name = name.to_string();
        self
    }
}

/// Shows a pick on the UI thread (the shell dialogs are modal to `owner`).
pub fn run_pick(owner: isize, pick: &Pick) -> Vec<PathBuf> {
    use lx_platform::os::{pick as p, wins};
    let mut filters: Vec<(&str, &str)> = Vec::new();
    if let Some((n, s)) = &pick.filter {
        filters.push((n.as_str(), s.as_str()));
    }
    match pick.kind {
        PickKind::File | PickKind::Files => {
            filters.push(("All files (*.*)", "*.*"));
            p::open_files(owner, &pick.title, &filters, pick.start.as_deref(), pick.kind == PickKind::Files)
        }
        PickKind::Folder => wins::pick_folder(owner, &pick.title, pick.start.as_deref()).into_iter().collect(),
        PickKind::Save => {
            let ext = pick.filter.as_ref().and_then(|(_, s)| s.split(';').next()).map(|s| s.trim_start_matches("*.").to_string()).unwrap_or_default();
            if filters.is_empty() {
                filters.push(("All files (*.*)", "*.*"));
            }
            wins::save_file(owner, &pick.title, &pick.name, pick.start.as_deref(), &filters, 0, &ext).into_iter().collect()
        }
    }
}

/// What a video tool window asks of the app.
#[derive(Clone, Debug, PartialEq)]
pub enum VtRequest {
    Pick(Pick),
    /// Open the folder with this file selected (ShareX's OpenFolderWithFile).
    Reveal(PathBuf),
    /// Upload this file with the default task settings.
    Upload(PathBuf),
    /// The default task settings changed; save them.
    Save,
    Close,
}

/// A message card over the whole window (ShareX shows a message box): an icon, a title, the
/// text and an OK button. Returns true when it is dismissed (OK or Escape).
pub fn message_card(ui: &mut Ui, sx: &Sx, full: ERect, id: &str, title: &str, text: &str, error: bool) -> bool {
    let mut done = false;
    egui::Area::new(ui.scope_id().with(("vt-message", id))).order(egui::Order::Foreground).fixed_pos(full.min).fade_in(false).constrain(false).show(ui.ctx(), |ui| {
        ui.set_clip_rect(full);
        ui.allocate_rect(full, Sense::click());
        let p = ui.painter().clone();
        p.rect_filled(full, 0.0, sx.overlay_modal);
        let w = 460.0f32.min(full.width() - 32.0);
        let galley = p.layout(text.to_string(), normal(13.0), sx.text, w - 36.0);
        let h = 18.0 + 28.0 + 12.0 + galley.size().y + 16.0 + 34.0 + 18.0;
        let card = ERect::from_center_size(full.center(), vec2(w, h));
        p.rect_filled(card, CornerRadius::same(4), sx.bg_panel);
        p.rect_stroke(card, CornerRadius::same(4), Stroke::new(1.0, sx.border), StrokeKind::Inside);
        let x = card.min.x + 18.0;
        let mut y = card.min.y + 18.0;
        crate::icons::modern(&p, if error { "circle-x" } else { "warning" }, ERect::from_min_size(pos2(x, y + 4.0), vec2(20.0, 20.0)), 20.0, if error { ERROR_RED } else { GOLDENROD });
        p.text(pos2(x + 30.0, y + 14.0), Align2::LEFT_CENTER, title, semi(15.0), sx.text);
        y += 28.0 + 12.0;
        p.galley(pos2(x, y), galley.clone(), sx.text);
        y += galley.size().y + 16.0;
        let ok = ERect::from_min_size(pos2(card.max.x - 18.0 - 84.0, y), vec2(84.0, 34.0));
        if button(ui, sx, ok, ("vt-message-ok", id), None, "OK", true, None).clicked() {
            done = true;
        }
    });
    if ui.input(|i| i.key_pressed(egui::Key::Escape) || i.key_pressed(egui::Key::Enter)) {
        done = true;
    }
    done
}

/// Saving the settings file while someone types would write it on every key; a window's edits
/// go into the settings at once and are saved when no text box has the keyboard.
#[derive(Default)]
pub struct SaveGate {
    pending: bool,
}

impl SaveGate {
    pub fn changed(&mut self) {
        self.pending = true;
    }

    /// True when the settings should be saved now.
    pub fn due(&mut self, ctx: &egui::Context) -> bool {
        if self.pending && !ctx.text_edit_focused() {
            self.pending = false;
            return true;
        }
        false
    }
}
