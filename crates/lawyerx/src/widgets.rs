//! Shared controls, drawn to the LawyerX design system (docs/design-system.md).
//! Everything here is a thin layer over egui's painter and interaction primitives, so
//! each control looks the same in every window.

use crate::theme::{self, Palette};
use egui::{pos2, vec2, Align2, Color32, CornerRadius, Rect, Response, Sense, Stroke, StrokeKind, Ui};
use lucide_icons::Icon;

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum ButtonKind {
    /// The one action a surface exists for. Accent fill.
    Primary,
    Normal,
    /// No fill until hovered.
    Quiet,
    Danger,
}

/// A text button, optionally with a leading icon. Returns the response.
pub fn button(ui: &mut Ui, p: &Palette, kind: ButtonKind, icon: Option<Icon>, label: &str) -> Response {
    let font = if kind == ButtonKind::Primary { theme::semibold(13.0) } else { theme::ui(13.0) };
    let galley = ui.painter().layout_no_wrap(label.to_string(), font, Color32::WHITE);
    let icon_w = if icon.is_some() { 22.0 } else { 0.0 };
    let size = vec2(galley.size().x + icon_w + 24.0, 30.0);
    let (rect, resp) = ui.allocate_exact_size(size, Sense::click());
    let hovered = resp.hovered();
    let (fill, ink) = match kind {
        ButtonKind::Primary => (Some(if hovered { p.accent.gamma_multiply(0.92) } else { p.accent }), p.on_accent),
        ButtonKind::Normal => (Some(if hovered { p.bg3 } else { p.bg2 }), p.text),
        ButtonKind::Quiet => (hovered.then_some(p.bg2), if hovered { p.text } else { p.dim }),
        ButtonKind::Danger => (Some(if hovered { p.danger.gamma_multiply(0.25) } else { p.bg2 }), p.danger),
    };
    if let Some(fill) = fill {
        ui.painter().rect_filled(rect, CornerRadius::same(theme::RADIUS), fill);
    }
    let mut x = rect.min.x + 12.0;
    if let Some(icon) = icon {
        ui.painter().text(pos2(x, rect.center().y), Align2::LEFT_CENTER, theme::icon(icon), theme::ui(15.0), ink);
        x += icon_w;
    }
    ui.painter().galley_with_override_text_color(pos2(x, rect.center().y - galley.size().y / 2.0), galley, ink);
    resp
}

/// A square icon-only button.
pub fn icon_button(ui: &mut Ui, p: &Palette, icon: Icon, tip: &str) -> Response {
    let (rect, resp) = ui.allocate_exact_size(vec2(28.0, 28.0), Sense::click());
    if resp.hovered() {
        ui.painter().rect_filled(rect, CornerRadius::same(theme::RADIUS), p.bg3);
    }
    ui.painter().text(rect.center(), Align2::CENTER_CENTER, theme::icon(icon), theme::ui(15.0), if resp.hovered() { p.text } else { p.dim });
    resp.on_hover_text(tip)
}

/// An on/off switch. Returns true when it was flipped.
pub fn toggle(ui: &mut Ui, p: &Palette, on: &mut bool) -> bool {
    let (rect, resp) = ui.allocate_exact_size(vec2(36.0, 20.0), Sense::click());
    if resp.clicked() {
        *on = !*on;
    }
    let t = ui.ctx().animate_bool_with_time(resp.id, *on, 0.08);
    let track = if *on { p.accent } else { p.bg3 };
    ui.painter().rect_filled(rect, CornerRadius::same(10), track);
    if !*on {
        ui.painter().rect_stroke(rect, CornerRadius::same(10), Stroke::new(1.0, p.line_strong), StrokeKind::Inside);
    }
    let x = rect.min.x + 10.0 + t * 16.0;
    ui.painter().circle_filled(pos2(x, rect.center().y), 7.0, if *on { p.on_accent } else { p.dim });
    resp.clicked()
}

/// A single-line text field with an optional leading icon. Returns the edit response.
pub fn text_field(ui: &mut Ui, p: &Palette, text: &mut String, hint: &str, icon: Option<Icon>, width: f32) -> Response {
    let height = 32.0;
    let (rect, _) = ui.allocate_exact_size(vec2(width, height), Sense::hover());
    let id = ui.scope_id().with(("field", rect.min.x as i32, rect.min.y as i32));
    let focused = ui.memory(|m| m.has_focus(id));
    ui.painter().rect_filled(rect, CornerRadius::same(theme::RADIUS), p.bg1);
    ui.painter().rect_stroke(rect, CornerRadius::same(theme::RADIUS), Stroke::new(1.0, if focused { p.accent_ink } else { p.line_strong }), StrokeKind::Inside);
    let mut inner = rect.shrink2(vec2(10.0, 0.0));
    if let Some(icon) = icon {
        ui.painter().text(pos2(inner.min.x, rect.center().y), Align2::LEFT_CENTER, theme::icon(icon), theme::ui(15.0), p.faint);
        inner.min.x += 24.0;
    }
    let edit = egui::TextEdit::singleline(text)
        .id(id)
        .frame(egui::Frame::NONE)
        .margin(egui::Margin::ZERO)
        .hint_text(egui::RichText::new(hint).color(p.faint))
        .text_color(p.text)
        .font(theme::ui(13.0))
        .desired_width(inner.width())
        .align(egui::Align2::LEFT_CENTER);
    ui.put(Rect::from_min_max(pos2(inner.min.x, rect.min.y), pos2(inner.max.x, rect.max.y)), edit)
}

/// A selectable pill, used for filters.
pub fn chip(ui: &mut Ui, p: &Palette, label: &str, selected: bool) -> Response {
    let galley = ui.painter().layout_no_wrap(label.to_string(), theme::ui(12.0), Color32::WHITE);
    let (rect, resp) = ui.allocate_exact_size(vec2(galley.size().x + 20.0, 24.0), Sense::click());
    let (fill, ink) = if selected {
        (p.text, p.bg0)
    } else if resp.hovered() {
        (p.bg3, p.text)
    } else {
        (p.bg2, p.dim)
    };
    ui.painter().rect_filled(rect, CornerRadius::same(12), fill);
    ui.painter().galley_with_override_text_color(pos2(rect.min.x + 10.0, rect.center().y - galley.size().y / 2.0), galley, ink);
    resp
}

/// Key caps for a shortcut such as `ctrl+shift+KeyS`, drawn at `right_centre`,
/// growing leftwards. Returns the total width used.
pub fn keycaps(ui: &Ui, p: &Palette, right_centre: egui::Pos2, combo: &str) -> f32 {
    let parts = pretty_keys(combo);
    let mut x = right_centre.x;
    for part in parts.iter().rev() {
        let galley = ui.painter().layout_no_wrap(part.clone(), theme::mono(11.0), p.text);
        let w = galley.size().x + 10.0;
        let rect = Rect::from_min_size(pos2(x - w, right_centre.y - 9.0), vec2(w, 18.0));
        ui.painter().rect_filled(rect, CornerRadius::same(4), p.bg3);
        ui.painter().galley_with_override_text_color(pos2(rect.min.x + 5.0, rect.center().y - galley.size().y / 2.0), galley, p.text);
        x -= w + 3.0;
    }
    right_centre.x - x
}

/// Turns a stored hotkey (`ctrl+shift+KeyS`) into display parts (`Ctrl`, `Shift`, `S`).
pub fn pretty_keys(combo: &str) -> Vec<String> {
    combo
        .split('+')
        .map(|part| part.trim())
        .filter(|part| !part.is_empty())
        .map(|part| {
            let lower = part.to_ascii_lowercase();
            match lower.as_str() {
                "ctrl" | "control" => "Ctrl".to_string(),
                "shift" => "Shift".to_string(),
                "alt" | "option" => "Alt".to_string(),
                "super" | "cmd" | "command" | "meta" | "win" => if cfg!(target_os = "macos") { "Cmd" } else { "Win" }.to_string(),
                "printscreen" => "PrtSc".to_string(),
                "escape" => "Esc".to_string(),
                "backquote" => "`".to_string(),
                _ => {
                    if let Some(letter) = part.strip_prefix("Key").or_else(|| lower.strip_prefix("key").map(|_| &part[3..])) {
                        letter.to_ascii_uppercase()
                    } else if let Some(digit) = part.strip_prefix("Digit") {
                        digit.to_string()
                    } else {
                        part.to_string()
                    }
                }
            }
        })
        .collect()
}

/// A settings row: label and description on the left, the control placed by `add`
/// on the right.
pub fn setting_row(ui: &mut Ui, p: &Palette, label: &str, description: &str, add: impl FnOnce(&mut Ui)) {
    let height = if description.is_empty() { 40.0 } else { 52.0 };
    let width = ui.available_width();
    let (rect, _) = ui.allocate_exact_size(vec2(width, height), Sense::hover());
    let text_y = if description.is_empty() { rect.center().y } else { rect.min.y + 17.0 };
    ui.painter().text(pos2(rect.min.x, text_y), Align2::LEFT_CENTER, label, theme::ui(13.0), p.text);
    if !description.is_empty() {
        ui.painter().text(pos2(rect.min.x, rect.min.y + 36.0), Align2::LEFT_CENTER, description, theme::ui(11.5), p.dim);
    }
    let mut child = ui.new_child(egui::UiBuilder::new().max_rect(rect).layout(egui::Layout::right_to_left(egui::Align::Center)));
    add(&mut child);
    ui.painter().hline(rect.x_range(), rect.max.y, Stroke::new(1.0, p.line));
}

pub fn section(ui: &mut Ui, p: &Palette, title: &str) {
    ui.add_space(18.0);
    let (rect, _) = ui.allocate_exact_size(vec2(ui.available_width(), 22.0), Sense::hover());
    ui.painter().text(pos2(rect.min.x, rect.center().y), Align2::LEFT_CENTER, title.to_uppercase(), theme::semibold(11.0), p.faint);
}

#[cfg(test)]
mod tests {
    use super::pretty_keys;

    #[test]
    fn hotkeys_are_shown_as_people_say_them() {
        assert_eq!(pretty_keys("ctrl+shift+KeyS"), ["Ctrl", "Shift", "S"]);
        assert_eq!(pretty_keys("PrintScreen"), ["PrtSc"]);
        assert_eq!(pretty_keys("alt+PrintScreen"), ["Alt", "PrtSc"]);
        assert_eq!(pretty_keys("ctrl+shift+alt+F9"), ["Ctrl", "Shift", "Alt", "F9"]);
        assert_eq!(pretty_keys("ctrl+Digit4"), ["Ctrl", "4"]);
    }
}

/// Width `keycaps` would use for this shortcut.
pub fn keycaps_width(ui: &Ui, combo: &str) -> f32 {
    pretty_keys(combo).iter().map(|part| ui.painter().layout_no_wrap(part.clone(), theme::mono(11.0), Color32::WHITE).size().x + 13.0).sum()
}
