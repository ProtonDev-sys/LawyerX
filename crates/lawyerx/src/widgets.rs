//! Shared controls: hotkey labels and sizes.
//! Everything here is a thin layer over egui's painter and interaction primitives, so
//! each control looks the same in every window.

use crate::theme::{self, Palette};
use egui::{pos2, vec2, Color32, CornerRadius, Rect, Ui};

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

/// Ctrl+C this frame. egui-winit turns Ctrl+C into a Copy event and sends no key press.
pub fn copy_pressed(i: &egui::InputState) -> bool {
    i.events.iter().any(|e| matches!(e, egui::Event::Copy)) || (i.modifiers.command && i.key_pressed(egui::Key::C))
}

/// Shift+Delete this frame. On Windows egui-winit turns it into a Cut event (as it does
/// Ctrl+X, which this does not count).
pub fn shift_delete_pressed(i: &egui::InputState) -> bool {
    i.modifiers.shift && (i.key_pressed(egui::Key::Delete) || (!i.modifiers.command && i.events.iter().any(|e| matches!(e, egui::Event::Cut))))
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
