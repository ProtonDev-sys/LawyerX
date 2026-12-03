//! The controls of ShareX's image effects windows, drawn at ShareX's base sizes
//! (ShareX.Avalonia/Theming/ControlStyles.axaml): 40 px buttons, text boxes, number boxes and
//! combo boxes, the 36 px `picker-button`, `tool-panel` borders, section headings, toggle
//! switches, check boxes and the colour button with its picker flyout. Placed at absolute
//! rectangles, as the windows lay their grids out by hand. Spec: docs/port/image-effects-spec.md.

use crate::icons;
use crate::mainwin::truncate;
use crate::sx::Sx;
use crate::theme;
use egui::{pos2, vec2, Align2, Color32, CornerRadius, FontId, Id, Painter, Rect, Response, Sense, Stroke, StrokeKind, Ui};

/// Button, TextBox, ComboBox and NumericUpDown height.
pub const CONTROL_H: f32 = 40.0;
/// `Button.picker-button`.
pub const PICKER: f32 = 36.0;
/// `tool-panel` padding plus its 1 px border.
pub const PANEL_PAD: f32 = 13.0;

pub fn font() -> FontId {
    theme::ui(13.0)
}

/// Disabled controls (opacity 0.35).
pub fn dim(c: Color32) -> Color32 {
    c.gamma_multiply(0.35)
}

pub fn text_w(p: &Painter, text: &str, font: FontId) -> f32 {
    p.layout_no_wrap(text.to_string(), font, Color32::WHITE).size().x
}

/// `Border.tool-panel`: panel fill, 1 px border, 4 px corners.
pub fn panel(p: &Painter, r: Rect, sx: &Sx) {
    p.rect_filled(r, CornerRadius::same(4), sx.bg_panel);
    p.rect_stroke(r, CornerRadius::same(4), Stroke::new(1.0, sx.border), StrokeKind::Inside);
}

/// `TextBlock.section-heading` (SemiBold 15), left aligned, centred on `y`.
pub fn heading(p: &Painter, x: f32, y: f32, text: &str, sx: &Sx) {
    p.text(pos2(x, y), Align2::LEFT_CENTER, text, theme::semibold(15.0), sx.text);
}

/// `TextBlock.row-label`.
pub fn row_label(p: &Painter, x: f32, y: f32, text: &str, sx: &Sx) {
    p.text(pos2(x, y), Align2::LEFT_CENTER, text, font(), sx.text_secondary);
}

fn face(p: &Painter, r: Rect, sx: &Sx, hover: bool) {
    p.rect_filled(r, CornerRadius::same(4), if hover { sx.control_hover } else { sx.control });
    p.rect_stroke(r, CornerRadius::same(4), Stroke::new(1.0, sx.control_border), StrokeKind::Inside);
}

/// A 36 x 36 icon button (`picker-button`, 16 px icon) with its tooltip.
pub fn icon_button(ui: &mut Ui, sx: &Sx, r: Rect, id: Id, icon: &str, tip: &str, enabled: bool) -> Response {
    let resp = ui.interact(r, id, if enabled { Sense::click() } else { Sense::hover() });
    let p = ui.painter();
    face(p, r, sx, enabled && resp.hovered());
    icons::modern(p, icon, r, 16.0, if enabled { sx.text } else { dim(sx.text) });
    resp.on_hover_text(tip)
}

/// The width a button with this icon and text takes (padding 10, icon 13, spacing 8).
pub fn button_w(p: &Painter, icon: Option<&str>, text: &str) -> f32 {
    let tw = if text.is_empty() { 0.0 } else { text_w(p, text, font()) };
    let iw = match (icon, text.is_empty()) {
        (Some(_), true) => 13.0,
        (Some(_), false) => 13.0 + 8.0,
        (None, _) => 0.0,
    };
    10.0 + iw + tw + 10.0
}

/// A Button: an icon and its text centred.
pub fn button(ui: &mut Ui, sx: &Sx, r: Rect, id: Id, icon: Option<&str>, text: &str, enabled: bool) -> Response {
    let resp = ui.interact(r, id, if enabled { Sense::click() } else { Sense::hover() });
    let p = ui.painter();
    face(p, r, sx, enabled && resp.hovered());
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
    resp
}

/// A focused-looking border for text-like controls.
fn field_frame(p: &Painter, r: Rect, sx: &Sx, focused: bool, hover: bool) {
    p.rect_filled(r, CornerRadius::same(4), if hover && !focused { sx.control_hover } else { sx.control });
    p.rect_stroke(r, CornerRadius::same(4), Stroke::new(1.0, if focused { sx.accent_border } else { sx.control_border }), StrokeKind::Inside);
}

/// A one-line TextBox (padding 8,6) with an optional placeholder.
pub fn text_box(ui: &mut Ui, sx: &Sx, r: Rect, id: Id, value: &mut String, hint: &str, enabled: bool) -> Response {
    let focused = ui.memory(|m| m.has_focus(id));
    let hover = enabled && ui.rect_contains_pointer(r);
    field_frame(ui.painter(), r, sx, focused, hover);
    let mut child = ui.new_child(egui::UiBuilder::new().max_rect(r).id_salt(id));
    child.set_clip_rect(r.intersect(ui.clip_rect()));
    child.visuals_mut().extreme_bg_color = Color32::TRANSPARENT;
    child.visuals_mut().selection.bg_fill = sx.accent;
    child.visuals_mut().selection.stroke = Stroke::new(1.0, sx.on_accent);
    let ink = if enabled { sx.text } else { dim(sx.text) };
    let edit = egui::TextEdit::singleline(value)
        .id(id)
        .font(font())
        .text_color(ink)
        .hint_text(egui::RichText::new(hint).font(font()).color(sx.text_secondary.gamma_multiply(0.6)))
        .frame(egui::Frame::NONE.inner_margin(egui::Margin::symmetric(8, 6)))
        .align(Align2::LEFT_CENTER)
        .desired_width(r.width())
        .min_size(r.size());
    child.add_enabled(enabled, edit)
}

/// A ComboBox face showing `shown`; the caller opens its list on a click.
pub fn combo(ui: &mut Ui, sx: &Sx, r: Rect, id: Id, shown: &str, enabled: bool) -> Response {
    let resp = ui.interact(r, id, if enabled { Sense::click() } else { Sense::hover() });
    let p = ui.painter();
    face(p, r, sx, enabled && resp.hovered());
    let ink = if enabled { sx.text } else { dim(sx.text) };
    p.text(pos2(r.min.x + 12.0, r.center().y), Align2::LEFT_CENTER, truncate(p, shown, font(), r.width() - 44.0), font(), ink);
    icons::modern(p, "chevron-down", Rect::from_min_size(pos2(r.max.x - 12.0 - 12.0, r.min.y), vec2(12.0, r.height())), 12.0, ink);
    resp
}

/// A Fluent ToggleSwitch without text (40 x 20 track) at the left of `r`, centred on it.
pub fn toggle(ui: &mut Ui, sx: &Sx, r: Rect, id: Id, value: &mut bool) -> bool {
    let track = Rect::from_min_size(pos2(r.min.x, r.center().y - 10.0), vec2(40.0, 20.0));
    let resp = ui.interact(track, id, Sense::click());
    if resp.clicked() {
        *value = !*value;
    }
    let p = ui.painter();
    let hover = resp.hovered();
    if *value {
        p.rect_filled(track, CornerRadius::same(10), if hover { sx.accent_end } else { sx.accent });
        p.circle_filled(pos2(track.max.x - 10.0, track.center().y), if hover { 7.0 } else { 6.0 }, sx.on_accent);
    } else {
        p.rect_filled(track, CornerRadius::same(10), if hover { sx.control_hover } else { sx.control });
        p.rect_stroke(track, CornerRadius::same(10), Stroke::new(1.0, sx.text_secondary), StrokeKind::Inside);
        p.circle_filled(pos2(track.min.x + 10.0, track.center().y), if hover { 6.0 } else { 5.0 }, sx.text_secondary);
    }
    resp.clicked()
}

/// A Fluent CheckBox (20 px box) with an optional label; returns true when toggled.
pub fn check(ui: &mut Ui, sx: &Sx, r: Rect, id: Id, value: &mut bool, label: &str, on_accent: bool) -> bool {
    let resp = ui.interact(r, id, Sense::click());
    if resp.clicked() {
        *value = !*value;
    }
    let p = ui.painter();
    let b = Rect::from_center_size(pos2(r.min.x + 10.0, r.center().y), vec2(20.0, 20.0));
    let hover = resp.hovered();
    if *value {
        p.rect_filled(b, CornerRadius::same(4), if on_accent { sx.on_accent } else if hover { sx.accent_end } else { sx.accent });
        icons::modern(p, "check", b, 14.0, if on_accent { sx.accent } else { sx.on_accent });
    } else {
        p.rect_filled(b, CornerRadius::same(4), if hover { sx.control_hover } else { sx.control });
        p.rect_stroke(b, CornerRadius::same(4), Stroke::new(1.0, if on_accent { sx.on_accent } else { sx.text_secondary.gamma_multiply(0.8) }), StrokeKind::Inside);
    }
    if !label.is_empty() {
        p.text(pos2(b.max.x + 8.0, r.center().y), Align2::LEFT_CENTER, truncate(p, label, font(), r.width() - 28.0), font(), sx.text);
    }
    resp.clicked()
}

/// How a number shows: `0` or `0.###`.
pub fn number_text(v: f64, decimals: usize) -> String {
    if decimals == 0 {
        format!("{}", v.round() as i64)
    } else {
        let s = format!("{:.*}", decimals, v);
        let s = s.trim_end_matches('0').trim_end_matches('.');
        if s == "-0" { "0".into() } else { s.to_string() }
    }
}

/// A NumericUpDown: a text field (typed numbers apply as they parse) and, with `spinner`, the
/// up and down buttons. Returns true when the value changed.
#[allow(clippy::too_many_arguments)]
pub fn number(ui: &mut Ui, sx: &Sx, r: Rect, id: Id, value: &mut f64, min: f64, max: f64, step: f64, decimals: usize, spinner: bool) -> bool {
    let before = *value;
    let spin_w = if spinner { 28.0 } else { 0.0 };
    let field = Rect::from_min_max(r.min, pos2(r.max.x - spin_w, r.max.y));
    let edit_id = id.with("text");
    let focused = ui.memory(|m| m.has_focus(edit_id));
    field_frame(ui.painter(), r, sx, focused, ui.rect_contains_pointer(r));
    // While typing, the text is kept as typed; otherwise it follows the value.
    let mut text: String = if focused { ui.data(|d| d.get_temp::<String>(edit_id)).unwrap_or_else(|| number_text(*value, decimals)) } else { number_text(*value, decimals) };
    let mut child = ui.new_child(egui::UiBuilder::new().max_rect(field).id_salt(id));
    child.set_clip_rect(field.intersect(ui.clip_rect()));
    child.visuals_mut().extreme_bg_color = Color32::TRANSPARENT;
    child.visuals_mut().selection.bg_fill = sx.accent;
    let resp = child.add(
        egui::TextEdit::singleline(&mut text)
            .id(edit_id)
            .font(font())
            .text_color(sx.text)
            .frame(egui::Frame::NONE.inner_margin(egui::Margin::symmetric(8, 6)))
            .align(Align2::LEFT_CENTER)
            .desired_width(field.width())
            .min_size(field.size()),
    );
    if resp.changed() {
        if let Ok(v) = text.trim().replace(',', ".").parse::<f64>() {
            *value = v.clamp(min, max);
        }
    }
    if resp.has_focus() {
        ui.data_mut(|d| d.insert_temp(edit_id, text));
    }
    if spinner {
        let p = ui.painter().clone();
        let up = Rect::from_min_max(pos2(r.max.x - spin_w, r.min.y + 1.0), pos2(r.max.x - 1.0, r.center().y));
        let down = Rect::from_min_max(pos2(r.max.x - spin_w, r.center().y), pos2(r.max.x - 1.0, r.max.y - 1.0));
        for (rect, dir, icon) in [(up, 1.0, "chevron-up"), (down, -1.0, "chevron-down")] {
            let b = ui.interact(rect, id.with(icon), Sense::click());
            if b.hovered() {
                p.rect_filled(rect, CornerRadius::same(3), sx.control_hover);
            }
            icons::modern(&p, icon, rect, 12.0, sx.text);
            if b.clicked() {
                *value = ((*value + dir * step) * 1e6).round() / 1e6;
                *value = value.clamp(min, max);
            }
        }
    }
    (*value - before).abs() > 0.0
}

/// The checkered background of transparent previews (`ShareX.Brush.Checkered`).
pub fn checker(p: &Painter, r: Rect, sx: &Sx) {
    p.rect_filled(r, 0.0, sx.checker.0);
    let s = 8.0;
    let p = p.with_clip_rect(r.intersect(p.clip_rect()));
    let mut y = r.min.y;
    let mut row = 0;
    while y < r.max.y {
        let mut x = r.min.x + if row % 2 == 1 { s } else { 0.0 };
        while x < r.max.x {
            p.rect_filled(Rect::from_min_size(pos2(x, y), vec2(s, s)), 0.0, sx.checker.1);
            x += 2.0 * s;
        }
        y += s;
        row += 1;
    }
}

/// A colour as egui shows it (straight to premultiplied).
pub fn color32(c: &lx_core::effects::Color) -> Color32 {
    Color32::from_rgba_unmultiplied(c.r, c.g, c.b, c.a)
}

/// The colour button: a 28 x 24 swatch and `#RRGGBB` / `#AARRGGBB`.
pub fn color_button(ui: &mut Ui, sx: &Sx, r: Rect, id: Id, c: &lx_core::effects::Color) -> Response {
    let resp = ui.interact(r, id, Sense::click());
    let p = ui.painter();
    face(p, r, sx, resp.hovered());
    let sw = Rect::from_min_size(pos2(r.min.x + 10.0, r.center().y - 12.0), vec2(28.0, 24.0));
    checker(p, sw, sx);
    p.rect_filled(sw, CornerRadius::same(3), color32(c));
    p.rect_stroke(sw, CornerRadius::same(3), Stroke::new(1.0, Color32::from_rgb(112, 112, 112)), StrokeKind::Inside);
    p.text(pos2(sw.max.x + 8.0, r.center().y), Align2::LEFT_CENTER, c.hex(), font(), sx.text);
    resp
}

/// An open colour picker flyout: which control it edits and the colour being picked.
#[derive(Clone, Debug)]
pub struct Picker {
    pub id: Id,
    pub anchor: egui::Pos2,
    pub hsva: egui::ecolor::Hsva,
}

impl Picker {
    pub fn new(id: Id, anchor: egui::Pos2, c: &lx_core::effects::Color) -> Self {
        Picker { id, anchor, hsva: egui::ecolor::Hsva::from_srgba_unmultiplied([c.r, c.g, c.b, c.a]) }
    }

    pub fn color(&self) -> lx_core::effects::Color {
        let [r, g, b, a] = self.hsva.to_srgba_unmultiplied();
        lx_core::effects::Color::argb(a, r, g, b)
    }
}

/// Shows the picker flyout (ColorView, min width 320, alpha). Returns (changed, still open).
pub fn show_picker(ctx: &egui::Context, sx: &Sx, picker: &mut Picker) -> (bool, bool) {
    let mut changed = false;
    let mut inside = false;
    egui::Area::new(picker.id.with("picker")).order(egui::Order::Foreground).fixed_pos(picker.anchor).fade_in(false).constrain(true).show(ctx, |ui| {
        let frame = egui::Frame::new().fill(sx.bg_popup).stroke(Stroke::new(1.0, sx.border)).corner_radius(CornerRadius::same(6)).inner_margin(egui::Margin::same(12));
        let r = frame
            .show(ui, |ui| {
                ui.set_min_width(320.0);
                ui.spacing_mut().slider_width = 296.0;
                changed = egui::color_picker::color_picker_hsva_2d(ui, &mut picker.hsva, egui::color_picker::Alpha::BlendOrAdditive);
                let c = picker.color();
                ui.label(egui::RichText::new(c.hex()).font(font()).color(sx.text));
            })
            .response;
        inside = r.rect.contains(ui.ctx().pointer_latest_pos().unwrap_or_default());
    });
    let close = ctx.input(|i| i.key_pressed(egui::Key::Escape) || (i.pointer.any_pressed() && !inside));
    (changed, !close)
}
