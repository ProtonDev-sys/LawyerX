//! Shared controls: the search field and hotkey labels.
//! Everything here is a thin layer over egui's painter and interaction primitives, so
//! each control looks the same in every window.

use crate::theme::{self, Palette};
use egui::{pos2, vec2, Color32, CornerRadius, Rect, Response, Sense, Stroke, StrokeKind, Ui};

/// A single-line text field with an optional leading icon. Returns the edit response.
pub fn text_field(ui: &mut Ui, p: &Palette, text: &mut String, hint: &str, icon: Option<&'static str>, width: f32) -> Response {
    let height = 32.0;
    let (rect, _) = ui.allocate_exact_size(vec2(width, height), Sense::hover());
    let id = ui.scope_id().with(("field", rect.min.x as i32, rect.min.y as i32));
    let focused = ui.memory(|m| m.has_focus(id));
    ui.painter().rect_filled(rect, CornerRadius::same(theme::RADIUS), p.bg1);
    ui.painter().rect_stroke(rect, CornerRadius::same(theme::RADIUS), Stroke::new(1.0, if focused { p.accent_ink } else { p.line_strong }), StrokeKind::Inside);
    let mut inner = rect.shrink2(vec2(10.0, 0.0));
    if let Some(icon) = icon {
        crate::icons::paint(ui.painter(), icon, Rect::from_center_size(pos2(inner.min.x + 8.0, rect.center().y), vec2(16.0, 16.0)), 16.0, false);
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

/// Width `keycaps` would use for this shortcut.
pub fn keycaps_width(ui: &Ui, combo: &str) -> f32 {
    pretty_keys(combo).iter().map(|part| ui.painter().layout_no_wrap(part.clone(), theme::mono(11.0), Color32::WHITE).size().x + 13.0).sum()
}

/// An image's size as "W<sep>H", or nothing when it is not known (imported history).
pub fn dims(w: u32, h: u32, sep: &str) -> String {
    if w == 0 || h == 0 { String::new() } else { format!("{w}{sep}{h}") }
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
