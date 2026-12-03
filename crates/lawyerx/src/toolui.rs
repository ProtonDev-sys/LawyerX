//! The controls of ShareX's tool windows (ShareX.Tools), drawn at ShareX's base sizes
//! (ShareX.Avalonia/Theming/ControlStyles.axaml): 40 px buttons padded 10,6, 40 px text boxes and
//! combo boxes padded 8,6, check boxes, `tool-panel` borders, section headings and row labels
//! (ToolStyles.axaml). Placed at absolute rectangles, as the windows lay their grids out by hand.
//! Spec: docs/port/utility-tools-spec.md.
// The kit is filled in as the tool windows are ported.
#![allow(dead_code)]

use crate::icons;
use crate::menus::{self, Entry, Popup};
use crate::mainwin::truncate;
use crate::sx::Sx;
use crate::theme;
use egui::{pos2, vec2, Align2, Color32, CornerRadius, FontId, Id, Painter, Pos2, Rect, Response, Sense, Stroke, StrokeKind, Ui};

/// Button, TextBox and ComboBox height.
pub const CONTROL_H: f32 = 40.0;
/// Fluent CheckBox height.
pub const CHECK_H: f32 = 32.0;
/// `tool-panel` padding plus its 1 px border.
pub const PANEL_PAD: f32 = 13.0;
/// A 15 px SemiBold heading line.
pub const HEADING_H: f32 = 20.0;

/// Disabled controls (Button: opacity 0.35).
pub fn dim(c: Color32) -> Color32 {
    c.gamma_multiply(0.35)
}

pub fn font() -> FontId {
    theme::ui(13.0)
}

pub fn text_w(p: &Painter, text: &str, font: FontId) -> f32 {
    p.layout_no_wrap(text.to_string(), font, Color32::WHITE).size().x
}

/// `Border.tool-panel`: panel fill, 1 px border, 4 px corners.
pub fn panel(p: &Painter, r: Rect, sx: &Sx) {
    p.rect_filled(r, CornerRadius::same(4), sx.bg_panel);
    p.rect_stroke(r, CornerRadius::same(4), Stroke::new(1.0, sx.border), StrokeKind::Inside);
}

/// `TextBlock.section-heading`, left aligned and centred on `y`.
pub fn heading(p: &Painter, x: f32, y: f32, text: &str, sx: &Sx) {
    p.text(pos2(x, y), Align2::LEFT_CENTER, text, theme::semibold(15.0), sx.text);
}

/// `TextBlock.row-label`, left aligned and centred on `y`.
pub fn row_label(p: &Painter, x: f32, y: f32, text: &str, sx: &Sx) {
    p.text(pos2(x, y), Align2::LEFT_CENTER, text, font(), sx.text_secondary);
}

/// A plain TextBlock: SemiBold 13 in `Text.Secondary` unless told otherwise.
pub fn label(p: &Painter, at: Pos2, align: Align2, text: &str, semibold: bool, color: Color32) {
    p.text(at, align, text, if semibold { theme::semibold(13.0) } else { font() }, color);
}

/// The width a button with this icon and text takes (padding 10, icon 13, gap 8).
pub fn button_w(p: &Painter, icon: Option<&str>, text: &str) -> f32 {
    let tw = if text.is_empty() { 0.0 } else { text_w(p, text, font()) };
    let iw = match (icon, text.is_empty()) {
        (Some(_), true) => 13.0,
        (Some(_), false) => 13.0 + 8.0,
        (None, _) => 0.0,
    };
    10.0 + iw + tw + 10.0
}

/// A Button: control fill, hover fill, 1 px border, 4 px corners; an icon and its text centred.
pub fn button(ui: &mut Ui, sx: &Sx, r: Rect, id: Id, icon: Option<&str>, text: &str, enabled: bool) -> Response {
    let resp = ui.interact(r, id, if enabled { Sense::click() } else { Sense::hover() });
    let p = ui.painter();
    p.rect_filled(r, CornerRadius::same(4), if enabled && resp.hovered() { sx.control_hover } else { sx.control });
    p.rect_stroke(r, CornerRadius::same(4), Stroke::new(1.0, sx.border), StrokeKind::Inside);
    let ink = if enabled { sx.text } else { dim(sx.text) };
    let tw = if text.is_empty() { 0.0 } else { text_w(p, text, font()) };
    let iw = if icon.is_some() { if text.is_empty() { 13.0 } else { 21.0 } } else { 0.0 };
    let x0 = r.center().x - (iw + tw) / 2.0;
    if let Some(i) = icon {
        icons::modern(p, i, Rect::from_min_size(pos2(x0, r.min.y), vec2(13.0, r.height())), 13.0, ink);
    }
    if !text.is_empty() {
        p.text(pos2(x0 + iw, r.center().y), Align2::LEFT_CENTER, text, font(), ink);
    }
    if !enabled {
        return resp.on_hover_cursor(egui::CursorIcon::Default);
    }
    resp
}

/// A ShareX button LawyerX cannot do yet: greyed out, with the tooltip saying so.
pub fn button_soon(ui: &mut Ui, sx: &Sx, r: Rect, id: Id, icon: Option<&str>, text: &str) {
    button(ui, sx, r, id, icon, text, false).on_hover_text(NOT_YET);
}

pub const NOT_YET: &str = "Not in LawyerX yet";

/// Options of a text box.
#[derive(Clone, Copy, Default)]
pub struct BoxOpts<'a> {
    pub hint: &'a str,
    pub read_only: bool,
    pub mono: bool,
    pub disabled: bool,
}

/// A TextBox (40 high, padding 8,6, control fill, 4 px corners) holding one line.
pub fn text_box(ui: &mut Ui, sx: &Sx, r: Rect, id: Id, value: &mut String, o: BoxOpts) -> Response {
    let hover = !o.disabled && ui.rect_contains_pointer(r);
    let p = ui.painter().clone();
    p.rect_filled(r, CornerRadius::same(4), if hover { sx.control_hover } else { sx.control });
    p.rect_stroke(r, CornerRadius::same(4), Stroke::new(1.0, sx.border), StrokeKind::Inside);
    let font = if o.mono { theme::mono(13.0) } else { font() };
    let ink = if o.disabled { dim(sx.text) } else { sx.text };
    let mut child = ui.new_child(egui::UiBuilder::new().max_rect(r).id_salt(id));
    child.set_clip_rect(r.intersect(ui.clip_rect()));
    child.visuals_mut().extreme_bg_color = Color32::TRANSPARENT;
    child.visuals_mut().selection.bg_fill = sx.accent;
    child.visuals_mut().selection.stroke = Stroke::new(1.0, sx.on_accent);
    let hint = egui::RichText::new(o.hint).font(font.clone()).color(sx.text_secondary.gamma_multiply(0.6));
    fn edit<'t>(v: &'t mut dyn egui::TextBuffer, id: Id, font: FontId, ink: Color32, hint: egui::RichText, r: Rect) -> egui::TextEdit<'t> {
        egui::TextEdit::singleline(v)
            .id(id)
            .font(font)
            .text_color(ink)
            .hint_text(hint)
            .frame(egui::Frame::NONE.inner_margin(egui::Margin::symmetric(8, 6)))
            .align(Align2::LEFT_CENTER)
            .desired_width(r.width())
            .min_size(r.size())
    }
    if o.read_only || o.disabled {
        let mut shown: &str = value.as_str();
        child.add_enabled(!o.disabled, edit(&mut shown, id, font, ink, hint, r))
    } else {
        child.add(edit(value, id, font, ink, hint, r))
    }
}

/// A multi-line read-only text area filling `r`, scrolled as needed.
pub fn text_area(ui: &mut Ui, sx: &Sx, r: Rect, id: Id, value: &str, mono: bool, hint: &str) {
    let p = ui.painter().clone();
    p.rect_filled(r, CornerRadius::same(4), sx.control);
    p.rect_stroke(r, CornerRadius::same(4), Stroke::new(1.0, sx.border), StrokeKind::Inside);
    let inner = r.shrink(1.0);
    let mut child = ui.new_child(egui::UiBuilder::new().max_rect(inner).id_salt(id));
    child.set_clip_rect(inner.intersect(ui.clip_rect()));
    child.visuals_mut().selection.bg_fill = sx.accent;
    child.visuals_mut().selection.stroke = Stroke::new(1.0, sx.on_accent);
    let font = if mono { theme::mono(13.0) } else { font() };
    let hint = egui::RichText::new(hint).font(font.clone()).color(sx.text_secondary.gamma_multiply(0.6));
    egui::ScrollArea::both().id_salt(id.with("scroll")).auto_shrink([false, false]).show(&mut child, |ui| {
        let mut shown: &str = value;
        ui.add(egui::TextEdit::multiline(&mut shown).font(font).text_color(sx.text).hint_text(hint).frame(egui::Frame::NONE.inner_margin(egui::Margin::symmetric(8, 6))).desired_width(f32::INFINITY).min_size(inner.size()));
    });
}

/// A CheckBox (Fluent: a 20 px box, 8 px to its text) whose text is SemiBold unless `normal`.
pub fn check(ui: &mut Ui, sx: &Sx, at: Pos2, id: Id, text: &str, value: &mut bool, enabled: bool, normal: bool) -> Response {
    let f = if normal { font() } else { theme::semibold(13.0) };
    let w = 20.0 + if text.is_empty() { 0.0 } else { 8.0 + text_w(ui.painter(), text, f.clone()) };
    let r = Rect::from_min_size(at, vec2(w, CHECK_H));
    let resp = ui.interact(r, id, if enabled { Sense::click() } else { Sense::hover() });
    if resp.clicked() {
        *value = !*value;
    }
    let p = ui.painter();
    let b = Rect::from_center_size(pos2(r.min.x + 10.0, r.center().y), vec2(20.0, 20.0));
    let hover = enabled && resp.hovered();
    if *value {
        let fill = if !enabled { dim(sx.accent) } else if hover { sx.accent_end } else { sx.accent };
        p.rect_filled(b, CornerRadius::same(4), fill);
        icons::modern(p, "check", b, 14.0, sx.on_accent);
    } else {
        p.rect_filled(b, CornerRadius::same(4), if hover { sx.control_hover } else { sx.control });
        p.rect_stroke(b, CornerRadius::same(4), Stroke::new(1.0, if enabled { sx.text_secondary.gamma_multiply(0.8) } else { dim(sx.text_secondary) }), StrokeKind::Inside);
    }
    if !text.is_empty() {
        p.text(pos2(b.max.x + 8.0, r.center().y), Align2::LEFT_CENTER, text, f, if enabled { sx.text } else { dim(sx.text) });
    }
    resp
}

/// The width of a check box with this text.
pub fn check_w(p: &Painter, text: &str, normal: bool) -> f32 {
    20.0 + 8.0 + text_w(p, text, if normal { font() } else { theme::semibold(13.0) })
}

/// A ComboBox face showing `shown`; open its choices with `Menus::open` when it is clicked.
pub fn combo(ui: &mut Ui, sx: &Sx, r: Rect, id: Id, shown: &str, enabled: bool) -> Response {
    let resp = ui.interact(r, id, if enabled { Sense::click() } else { Sense::hover() });
    let p = ui.painter();
    p.rect_filled(r, CornerRadius::same(4), if enabled && resp.hovered() { sx.control_hover } else { sx.control });
    p.rect_stroke(r, CornerRadius::same(4), Stroke::new(1.0, sx.border), StrokeKind::Inside);
    let ink = if enabled { sx.text } else { dim(sx.text) };
    p.text(pos2(r.min.x + 8.0 + 4.0, r.center().y), Align2::LEFT_CENTER, truncate(p, shown, font(), r.width() - 44.0), font(), ink);
    icons::modern(p, "chevron-down", Rect::from_min_size(pos2(r.max.x - 12.0 - 12.0, r.min.y), vec2(12.0, r.height())), 12.0, ink);
    resp
}

/// A Fluent ProgressBar: a rounded track with the done part in the accent.
pub fn progress(p: &Painter, r: Rect, percent: f64, sx: &Sx) {
    let radius = CornerRadius::same((r.height() / 2.0).min(3.0) as u8);
    p.rect_filled(r, radius, sx.control_hover);
    let w = r.width() * (percent.clamp(0.0, 100.0) / 100.0) as f32;
    if w > 0.5 {
        p.rect_filled(Rect::from_min_size(r.min, vec2(w, r.height())), radius, sx.accent);
    }
}

/// The open drop-down of a window (one at a time), and which control it belongs to.
#[derive(Default)]
pub struct Menus {
    open: Option<(Popup, u32)>,
}

impl Menus {
    /// Opens `options` under `r` for control `tag`, the `selected` one ticked.
    pub fn open_choices(&mut self, id: Id, r: Rect, tag: u32, options: &[&str], selected: usize) {
        let entries = options.iter().enumerate().map(|(i, o)| Entry::Item { icon: None, label: o.to_string(), shortcut: String::new(), checked: Some(i == selected), enabled: true, action: i as u32 }).collect();
        self.open = Some((Popup::new(id.with(("choices", tag)), r.left_bottom(), entries), tag));
    }

    pub fn open(&mut self, id: Id, at: Pos2, tag: u32, entries: Vec<Entry>) {
        self.open = Some((Popup::new(id.with(("menu", tag)), at, entries), tag));
    }

    pub fn is_open(&self) -> bool {
        self.open.is_some()
    }

    /// Shows the open menu; returns (control, chosen entry) once something is picked.
    pub fn show(&mut self, ctx: &egui::Context, dark: bool) -> Option<(u32, u32)> {
        let (popup, tag) = self.open.as_mut()?;
        match menus::show(ctx, popup, dark) {
            menus::Outcome::Open => None,
            menus::Outcome::Chose(a) => {
                let tag = *tag;
                self.open = None;
                Some((tag, a))
            }
            menus::Outcome::Dismissed => {
                self.open = None;
                None
            }
        }
    }
}

/// A file dropped on the window this frame, with where the pointer was.
pub fn dropped_file(ui: &Ui) -> Option<(std::path::PathBuf, Option<Pos2>)> {
    ui.input(|i| {
        let path = i.raw.dropped_files.first().map(|f| f.path().to_path_buf())?;
        let ppp = i.pixels_per_point;
        let at = lx_platform::os::tools::cursor_in_window_under().map(|(x, y)| pos2(x as f32 / ppp, y as f32 / ppp));
        Some((path, at))
    })
}

/// A Fluent ToggleSwitch with no On/Off text: a 40x20 pill, its knob at the right and the pill
/// in the accent when on. `r` is the row; the switch sits at its right end, centred.
pub fn toggle(ui: &mut Ui, sx: &Sx, row: Rect, id: Id, value: &mut bool, enabled: bool) -> Response {
    let r = Rect::from_min_size(pos2(row.max.x - 40.0, row.center().y - 10.0), vec2(40.0, 20.0));
    let resp = ui.interact(r, id, if enabled { Sense::click() } else { Sense::hover() });
    if resp.clicked() {
        *value = !*value;
    }
    let p = ui.painter();
    let hover = enabled && resp.hovered();
    let knob_r = if hover { 7.0 } else { 6.0 };
    if *value {
        let fill = if !enabled { dim(sx.accent) } else if hover { sx.accent_end } else { sx.accent };
        p.rect_filled(r, CornerRadius::same(10), fill);
        p.circle_filled(pos2(r.max.x - 10.0, r.center().y), knob_r, if enabled { sx.on_accent } else { dim(sx.on_accent) });
    } else {
        let ink = if enabled { sx.text_secondary.gamma_multiply(0.8) } else { dim(sx.text_secondary) };
        p.rect_filled(r, CornerRadius::same(10), if hover { sx.control_hover } else { sx.control });
        p.rect_stroke(r, CornerRadius::same(10), Stroke::new(1.0, ink), StrokeKind::Inside);
        p.circle_filled(pos2(r.min.x + 10.0, r.center().y), knob_r, if enabled { sx.text } else { dim(sx.text) });
    }
    resp
}

/// A row of a settings panel: its text (Normal weight) at the left, a toggle switch at the right.
pub fn toggle_row(ui: &mut Ui, sx: &Sx, row: Rect, id: Id, text: &str, value: &mut bool, enabled: bool) -> bool {
    let ink = if enabled { sx.text_secondary } else { dim(sx.text_secondary) };
    ui.painter().text(pos2(row.min.x, row.center().y), Align2::LEFT_CENTER, text, font(), ink);
    toggle(ui, sx, row, id, value, enabled).clicked()
}

/// A NumericUpDown (40 high, the value centred, spinner buttons 18 wide at the right).
pub fn number(ui: &mut Ui, sx: &Sx, r: Rect, id: Id, value: &mut f64, min: f64, max: f64, enabled: bool) -> bool {
    let p = ui.painter().clone();
    p.rect_filled(r, CornerRadius::same(4), sx.control);
    p.rect_stroke(r, CornerRadius::same(4), Stroke::new(1.0, sx.border), StrokeKind::Inside);
    let before = *value;
    let spin = Rect::from_min_max(pos2(r.max.x - 19.0, r.min.y + 1.0), pos2(r.max.x - 1.0, r.max.y - 1.0));
    let field = Rect::from_min_max(pos2(r.min.x + 8.0, r.min.y), pos2(spin.min.x, r.max.y));
    let mut child = ui.new_child(egui::UiBuilder::new().max_rect(field).id_salt(id).layout(egui::Layout::centered_and_justified(egui::Direction::LeftToRight)));
    let wv = &mut child.visuals_mut().widgets;
    for w in [&mut wv.inactive, &mut wv.hovered, &mut wv.active, &mut wv.noninteractive] {
        w.bg_stroke = Stroke::NONE;
        w.bg_fill = Color32::TRANSPARENT;
        w.weak_bg_fill = Color32::TRANSPARENT;
        w.fg_stroke = Stroke::new(1.0, if enabled { sx.text } else { dim(sx.text) });
    }
    child.add_enabled(enabled, egui::DragValue::new(value).range(min..=max).speed(0.2).max_decimals(0));
    p.rect_filled(spin, CornerRadius { nw: 0, ne: 3, sw: 0, se: 3 }, sx.control_disabled);
    let half = spin.height() / 2.0;
    for (i, (icon, dir)) in [("chevron-up", 1.0), ("chevron-down", -1.0)].into_iter().enumerate() {
        let b = Rect::from_min_size(pos2(spin.min.x, spin.min.y + i as f32 * half), vec2(spin.width(), half));
        let resp = ui.interact(b, id.with(icon), if enabled { Sense::click() } else { Sense::hover() });
        if enabled && resp.hovered() {
            p.rect_filled(b, 0.0, sx.control_hover);
        }
        icons::modern(&p, icon, b, 10.0, if enabled { sx.text } else { dim(sx.text) });
        if resp.clicked() {
            *value = (*value + dir).clamp(min, max);
        }
    }
    (*value - before).abs() > f64::EPSILON
}

/// An indeterminate Fluent ProgressBar: a segment sweeping across the track.
pub fn progress_busy(ui: &Ui, r: Rect, sx: &Sx) {
    let p = ui.painter();
    p.rect_filled(r, 0.0, sx.control_hover);
    let t = (ui.input(|i| i.time) % 2.0) as f32 / 2.0;
    let w = r.width() * 0.3;
    let x = r.min.x - w + (r.width() + w) * t;
    let seg = Rect::from_min_max(pos2(x.max(r.min.x), r.min.y), pos2((x + w).min(r.max.x), r.max.y));
    if seg.width() > 0.0 {
        p.rect_filled(seg, 0.0, sx.accent);
    }
    ui.ctx().request_repaint();
}

/// Text wrapped to `max_w` and centred under `top`.
pub fn wrapped_centred(p: &Painter, top: Pos2, max_w: f32, text: &str, color: Color32) -> f32 {
    let mut job = egui::text::LayoutJob::simple(text.to_string(), font(), color, max_w);
    job.halign = egui::Align::Center;
    let g = p.layout_job(job);
    let h = g.size().y;
    p.galley(pos2(top.x, top.y), g, color);
    h
}
