//! ShareX.Tools' base controls at their own density (ControlStyles.axaml, ToolStyles.axaml),
//! placed in given rectangles: 40 px buttons and number boxes, combo boxes, Fluent toggle
//! switches, colour buttons, tool panels and section headings. Used by the pin, background
//! remover and scrolling capture windows.

use crate::menus::{self, Entry as MenuEntry, Popup};
use crate::sx::Sx;
use crate::theme;
use egui::{pos2, vec2, Align2, Color32, CornerRadius, Id, Rect, Sense, Stroke, StrokeKind};

pub const NOT_YET: &str = "Not in LawyerX yet";

pub fn dim(c: Color32) -> Color32 {
    c.gamma_multiply(0.45)
}

/// Border.tool-panel: Background.Panel, 1 px border, 4 px corners (padding 12 is the caller's).
pub fn panel(p: &egui::Painter, sx: &Sx, r: Rect) {
    p.rect_filled(r, CornerRadius::same(4), sx.bg_panel);
    p.rect_stroke(r, CornerRadius::same(4), Stroke::new(1.0, sx.border), StrokeKind::Inside);
}

/// TextBlock.section-heading: 15 pt, Text colour; `y` is the top of its 20 px line.
pub fn heading(p: &egui::Painter, sx: &Sx, x: f32, y: f32, text: &str) {
    p.text(pos2(x, y + 10.0), Align2::LEFT_CENTER, text, theme::ui(15.0), sx.text);
}

/// TextBlock.row-label: normal weight, Text.Secondary, vertically centred in `r`.
pub fn row_label(p: &egui::Painter, sx: &Sx, r: Rect, text: &str, enabled: bool) {
    p.text(pos2(r.min.x, r.center().y), Align2::LEFT_CENTER, text, theme::ui(13.0), if enabled { sx.text_secondary } else { dim(sx.text_secondary) });
}

/// Plain text, vertically centred in `r`.
pub fn text(p: &egui::Painter, sx: &Sx, r: Rect, text: &str, enabled: bool) {
    p.text(pos2(r.min.x, r.center().y), Align2::LEFT_CENTER, text, theme::ui(13.0), if enabled { sx.text } else { dim(sx.text) });
}

/// The width a button needs for an icon and a label (padding `pad` each side, 7 px gap).
pub fn button_w(ctx: &egui::Context, icon: bool, label: &str, pad: f32) -> f32 {
    let tw = if label.is_empty() { 0.0 } else { ctx.fonts_mut(|f| f.layout_no_wrap(label.to_string(), theme::semibold(13.0), Color32::WHITE).size().x) };
    pad * 2.0 + tw + if icon { 16.0 + if label.is_empty() { 0.0 } else { 7.0 } } else { 0.0 }
}

/// A Button: Control.Background (hover Control.Hover), 1 px border, 4 px corners, an optional
/// 16 px icon then a semibold label, centred.
#[allow(clippy::too_many_arguments)]
pub fn button(ui: &egui::Ui, sx: &Sx, r: Rect, id: Id, enabled: bool, icon: Option<&str>, label: &str, gap: f32) -> egui::Response {
    let resp = ui.interact(r, id, if enabled { Sense::click() } else { Sense::hover() });
    let p = ui.painter();
    let hover = enabled && resp.hovered();
    p.rect_filled(r, CornerRadius::same(4), if hover { sx.control_hover } else { sx.control });
    p.rect_stroke(r, CornerRadius::same(4), Stroke::new(1.0, sx.control_border), StrokeKind::Inside);
    let ink = if enabled { sx.text } else { dim(sx.text) };
    let font = theme::semibold(13.0);
    let tw = if label.is_empty() { 0.0 } else { p.layout_no_wrap(label.to_string(), font.clone(), Color32::WHITE).size().x };
    let iw = if icon.is_some() { 16.0 + if label.is_empty() { 0.0 } else { gap } } else { 0.0 };
    let x0 = r.center().x - (iw + tw) / 2.0;
    if let Some(i) = icon {
        crate::icons::modern(p, i, Rect::from_min_size(pos2(x0, r.center().y - 8.0), vec2(16.0, 16.0)), 16.0, ink);
    }
    if !label.is_empty() {
        p.text(pos2(x0 + iw, r.center().y), Align2::LEFT_CENTER, label, font, ink);
    }
    resp
}

/// A NumericUpDown filling `r`: the value (with `suffix`, as ShareX's FormatString "0'%'"), and
/// the up/down spinner unless `spinner` is false. Returns true when the value changed.
#[allow(clippy::too_many_arguments)]
pub fn number(ui: &mut egui::Ui, sx: &Sx, r: Rect, id: Id, value: &mut i32, min: i32, max: i32, step: i32, suffix: &str, spinner: bool, enabled: bool) -> bool {
    let before = *value;
    let p = ui.painter().clone();
    p.rect_filled(r, CornerRadius::same(4), sx.control);
    p.rect_stroke(r, CornerRadius::same(4), Stroke::new(1.0, sx.control_border), StrokeKind::Inside);
    let spin_w = if spinner { 28.0 } else { 0.0 };
    let field = Rect::from_min_max(pos2(r.min.x + 8.0, r.min.y + 4.0), pos2(r.max.x - spin_w - 4.0, r.max.y - 4.0));
    let mut child = ui.new_child(egui::UiBuilder::new().id_salt(id).max_rect(field).layout(egui::Layout::left_to_right(egui::Align::Center)));
    {
        let ink = if enabled { sx.text } else { dim(sx.text) };
        let v = child.visuals_mut();
        v.override_text_color = Some(ink);
        for w in [&mut v.widgets.inactive, &mut v.widgets.hovered, &mut v.widgets.active, &mut v.widgets.noninteractive] {
            w.bg_stroke = Stroke::NONE;
            w.bg_fill = Color32::TRANSPARENT;
            w.weak_bg_fill = Color32::TRANSPARENT;
            w.fg_stroke = Stroke::new(1.0, ink);
        }
    }
    let mut v = *value as f64;
    child.add_enabled(enabled, egui::DragValue::new(&mut v).range(min as f64..=max as f64).speed(step as f64 * 0.2).max_decimals(0).suffix(suffix));
    *value = (v.round() as i32).clamp(min, max);
    if spinner {
        let up = Rect::from_min_max(pos2(r.max.x - spin_w, r.min.y + 1.0), pos2(r.max.x - 1.0, r.center().y));
        let down = Rect::from_min_max(pos2(r.max.x - spin_w, r.center().y), pos2(r.max.x - 1.0, r.max.y - 1.0));
        for (rect, dir, icon) in [(up, 1, "chevron-up"), (down, -1, "chevron-down")] {
            let resp = ui.interact(rect, id.with(icon), if enabled { Sense::click() } else { Sense::hover() });
            if enabled && resp.hovered() {
                p.rect_filled(rect, CornerRadius::same(3), sx.control_hover);
            }
            crate::icons::modern(&p, icon, rect, 12.0, if enabled { sx.text } else { dim(sx.text) });
            if resp.clicked() {
                *value = (*value + dir * step).clamp(min, max);
            }
        }
    }
    *value != before
}

/// A Fluent ToggleSwitch (40 x 20 track, no on/off text) at the right end of `row`.
pub fn toggle(ui: &egui::Ui, sx: &Sx, row: Rect, id: Id, value: &mut bool, enabled: bool) -> bool {
    let track = Rect::from_min_size(pos2(row.max.x - 40.0, row.center().y - 10.0), vec2(40.0, 20.0));
    let resp = ui.interact(track.expand(4.0), id, if enabled { Sense::click() } else { Sense::hover() });
    let before = *value;
    if resp.clicked() {
        *value = !*value;
    }
    let p = ui.painter();
    let hover = enabled && resp.hovered();
    let a = if enabled { 1.0 } else { 0.45 };
    if *value {
        p.rect_filled(track, CornerRadius::same(10), (if hover { sx.accent_end } else { sx.accent }).gamma_multiply(a));
        p.circle_filled(pos2(track.max.x - 10.0, track.center().y), if hover { 7.0 } else { 6.0 }, sx.on_accent);
    } else {
        p.rect_filled(track, CornerRadius::same(10), if hover { sx.control_hover } else { sx.control });
        p.rect_stroke(track, CornerRadius::same(10), Stroke::new(1.0, sx.text_secondary.gamma_multiply(a)), StrokeKind::Inside);
        p.circle_filled(pos2(track.min.x + 10.0, track.center().y), if hover { 6.0 } else { 5.0 }, sx.text_secondary.gamma_multiply(a));
    }
    before != *value
}

/// A Fluent check box (20 px box) with its text; returns true when toggled.
pub fn check(ui: &egui::Ui, sx: &Sx, r: Rect, id: Id, label: &str, value: &mut bool, enabled: bool) -> bool {
    let resp = ui.interact(r, id, if enabled { Sense::click() } else { Sense::hover() });
    let before = *value;
    if resp.clicked() {
        *value = !*value;
    }
    let p = ui.painter();
    let b = Rect::from_center_size(pos2(r.min.x + 10.0, r.center().y), vec2(20.0, 20.0));
    let hover = enabled && resp.hovered();
    if *value {
        p.rect_filled(b, CornerRadius::same(4), if hover { sx.accent_end } else { sx.accent });
        crate::icons::modern(p, "check", b, 14.0, sx.on_accent);
    } else {
        p.rect_filled(b, CornerRadius::same(4), if hover { sx.control_hover } else { sx.control });
        p.rect_stroke(b, CornerRadius::same(4), Stroke::new(1.0, sx.text_secondary.gamma_multiply(0.8)), StrokeKind::Inside);
    }
    p.text(pos2(b.max.x + 8.0, r.center().y), Align2::LEFT_CENTER, label, theme::ui(13.0), if enabled { sx.text } else { dim(sx.text) });
    before != *value
}

/// The open combo list or colour flyout of one window, kept between frames.
#[derive(Default)]
pub struct Popups {
    combo: Option<(Popup, Id)>,
    chosen: Option<(Id, usize)>,
    /// The colour button whose flyout is open, and the button's rectangle.
    color: Option<(Id, Rect)>,
}

impl Popups {
    /// A ComboBox filling `r` (padding 8,6, chevron at the right). `available[i]` false greys a
    /// choice with "(not in LawyerX yet)".
    #[allow(clippy::too_many_arguments)]
    pub fn combo(&mut self, ui: &egui::Ui, sx: &Sx, r: Rect, id: Id, selected: &mut usize, options: &[&str], available: &[bool], enabled: bool) -> bool {
        let mut changed = false;
        if let Some((cid, i)) = self.chosen {
            if cid == id {
                self.chosen = None;
                if i < options.len() && *selected != i {
                    *selected = i;
                    changed = true;
                }
            }
        }
        let resp = ui.interact(r, id, if enabled { Sense::click() } else { Sense::hover() });
        let p = ui.painter();
        p.rect_filled(r, CornerRadius::same(4), if enabled && resp.hovered() { sx.control_hover } else { sx.control });
        p.rect_stroke(r, CornerRadius::same(4), Stroke::new(1.0, sx.control_border), StrokeKind::Inside);
        let ink = if enabled { sx.text } else { dim(sx.text) };
        let shown = options.get(*selected).copied().unwrap_or("");
        let font = theme::ui(13.0);
        p.text(pos2(r.min.x + 9.0, r.center().y), Align2::LEFT_CENTER, crate::mainwin::truncate(p, shown, font.clone(), r.width() - 40.0), font, ink);
        crate::icons::modern(p, "chevron-down", Rect::from_min_size(pos2(r.max.x - 24.0, r.min.y), vec2(12.0, r.height())), 12.0, ink);
        if resp.clicked() {
            let entries = options
                .iter()
                .enumerate()
                .map(|(i, o)| {
                    let ok = available.get(i).copied().unwrap_or(true);
                    MenuEntry::Item { icon: None, label: if ok { o.to_string() } else { format!("{o}  (not in LawyerX yet)") }, shortcut: String::new(), checked: Some(i == *selected), enabled: ok, action: i as u32 }
                })
                .collect();
            self.combo = Some((Popup::new(id.with("popup"), r.left_bottom(), entries), id));
        }
        changed
    }

    /// A 40 px colour button with a 20 x 20 swatch; a click opens a colour flyout below it.
    pub fn color_button(&mut self, ui: &egui::Ui, sx: &Sx, r: Rect, id: Id, tip: &str, enabled: bool, value: Color32) {
        let resp = ui.interact(r, id, if enabled { Sense::click() } else { Sense::hover() });
        let p = ui.painter();
        p.rect_filled(r, CornerRadius::same(4), if enabled && resp.hovered() { sx.control_hover } else { sx.control });
        p.rect_stroke(r, CornerRadius::same(4), Stroke::new(1.0, sx.control_border), StrokeKind::Inside);
        let sw = Rect::from_center_size(r.center(), vec2(20.0, 20.0));
        p.rect_filled(sw, CornerRadius::same(3), if enabled { value } else { value.gamma_multiply(0.45) });
        p.rect_stroke(sw, CornerRadius::same(3), Stroke::new(1.0, sx.border), StrokeKind::Inside);
        if resp.clicked() {
            self.color = if self.color.is_some_and(|(c, _)| c == id) { None } else { Some((id, r)) };
        }
        resp.on_hover_text(tip);
    }

    /// Draws the open list or flyout; call once per frame after the controls. `color` is the
    /// colour of the open flyout's button, changed in place; returns true when it changed.
    pub fn show(&mut self, ctx: &egui::Context, sx: &Sx, color: Option<(Id, &mut Color32)>) -> bool {
        if let Some((popup, id)) = self.combo.as_mut() {
            match menus::show(ctx, popup, sx.dark) {
                menus::Outcome::Open => {}
                menus::Outcome::Dismissed => self.combo = None,
                menus::Outcome::Chose(a) => {
                    self.chosen = Some((*id, a as usize));
                    self.combo = None;
                    ctx.request_repaint();
                }
            }
        }
        let mut changed = false;
        if let Some((open, button)) = self.color {
            let at = button.left_bottom() + vec2(0.0, 4.0);
            let area = egui::Area::new(open.with("flyout")).fixed_pos(at).order(egui::Order::Foreground).fade_in(false);
            let resp = area.show(ctx, |ui| {
                egui::Frame::new().fill(sx.bg_popup).stroke(Stroke::new(1.0, sx.border)).corner_radius(CornerRadius::same(8)).inner_margin(egui::Margin::same(12)).show(ui, |ui| {
                    if let Some((cid, c)) = color {
                        if cid == open {
                            changed = egui::widgets::color_picker::color_picker_color32(ui, c, egui::widgets::color_picker::Alpha::OnlyBlend);
                        }
                    }
                });
            });
            // A press outside the flyout closes it (its own button toggles it).
            let pressed_at = ctx.input(|i| if i.pointer.any_pressed() { i.pointer.interact_pos() } else { None });
            let outside = pressed_at.is_some_and(|p| !resp.response.rect.contains(p) && !button.contains(p));
            if outside || ctx.input(|i| i.key_pressed(egui::Key::Escape)) {
                self.color = None;
            }
        }
        changed
    }

    /// The id of the colour button whose flyout is open.
    pub fn open_color(&self) -> Option<Id> {
        self.color.map(|(id, _)| id)
    }
}
