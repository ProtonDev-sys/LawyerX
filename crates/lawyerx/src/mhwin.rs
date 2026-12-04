//! ShareX's Mouse highlighter window (ShareX.Tools/Tools/MouseHighlighter/MouseHighlighterWindow):
//! the start / stop button, the recording tip, and the highlighter's settings (the same controls
//! as Task settings > Tools > Mouse highlighter, on the default task).

use crate::settings::Settings;
use crate::settingsui::SettingsUi;
use crate::sx::Sx;
use crate::theme;
use egui::{pos2, vec2, Align2, Color32, CornerRadius, Key, Rect, Sense, Stroke, StrokeKind};

pub const TITLE: &str = "LawyerX - Mouse highlighter";
pub const SIZE: (f32, f32) = (620.0, 690.0);
pub const MIN: (f32, f32) = (520.0, 460.0);

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum MhRequest {
    /// Start or stop highlighting by hand.
    Toggle,
    /// The settings changed: save them, and the running highlighter takes them.
    Changed,
    /// A colour button: pick a colour for this default-task field ([r, g, b, a]).
    PickColor(String, [u8; 4]),
    Close,
}

#[derive(Default)]
pub struct MouseHighlighterWin {
    pub requests: Vec<MhRequest>,
    ui: Option<SettingsUi>,
}

/// RefreshState: the button's words.
pub fn toggle_text(manual: bool, recording: bool) -> &'static str {
    match (recording, manual) {
        (true, true) => "Stop highlighting when recording stops",
        (true, false) => "Keep highlighting after recording",
        (false, true) => "Stop highlighting",
        (false, false) => "Start highlighting",
    }
}

impl MouseHighlighterWin {
    pub fn show(&mut self, ui: &mut egui::Ui, s: &mut Settings, dark: bool, manual: bool, recording: bool) {
        let sx = Sx::of(dark);
        let full = ui.max_rect();
        let p = ui.painter().clone();
        p.rect_filled(full, 0.0, sx.bg_main);
        let settings = self.ui.get_or_insert_with(|| SettingsUi::new(""));
        if ui.input(|i| i.key_pressed(Key::Escape)) && !settings.popup_open() {
            self.requests.push(MhRequest::Close);
        }
        let inner = full.shrink(20.0);
        let mut y = inner.min.y;
        // The button.
        let text = toggle_text(manual, recording);
        let font = theme::semibold(13.0);
        let tw = p.layout_no_wrap(text.into(), font.clone(), Color32::WHITE).size().x;
        let b = Rect::from_min_size(pos2(inner.min.x, y), vec2(tw + 32.0, 34.0));
        let r = ui.interact(b, ui.scope_id().with("mh-toggle"), Sense::click());
        p.rect_filled(b, CornerRadius::same(4), if r.hovered() { sx.control_hover } else { sx.control });
        p.rect_stroke(b, CornerRadius::same(4), Stroke::new(1.0, sx.control_border), StrokeKind::Inside);
        p.text(b.center(), Align2::CENTER_CENTER, text, font, sx.text);
        if r.clicked() {
            self.requests.push(MhRequest::Toggle);
        }
        y = b.max.y + 14.0;
        // The recording tip.
        let tip_text = "To highlight clicks in recordings, enable the mouse highlighter option in Task settings \u{2192} Capture \u{2192} Screen recorder.";
        let galley = p.layout(tip_text.into(), theme::ui(13.0), sx.text_secondary, inner.width() - 24.0 - 18.0 - 10.0);
        let tip = Rect::from_min_size(pos2(inner.min.x, y), vec2(inner.width(), galley.size().y + 24.0));
        p.rect_filled(tip, CornerRadius::same(6), sx.bg_panel);
        p.rect_stroke(tip, CornerRadius::same(6), Stroke::new(1.0, sx.border), StrokeKind::Inside);
        crate::icons::modern(&p, "info", Rect::from_min_size(pos2(tip.min.x + 12.0, tip.min.y + 12.0), vec2(18.0, 18.0)), 18.0, sx.accent_icon);
        p.galley(pos2(tip.min.x + 12.0 + 18.0 + 10.0, tip.min.y + 12.0), galley, sx.text_secondary);
        y = tip.max.y + 14.0;
        // The settings, on the default task.
        let before = s.task_doc().clone();
        let area = Rect::from_min_max(pos2(inner.min.x, y), inner.max);
        let doc = s.task_mut();
        settings.single(ui, &sx, area, |pg| {
            let mut c = crate::bind::Ctx::new(doc, false);
            crate::taskwin::highlighter_page(pg, &mut c);
        });
        if *s.task_doc() != before {
            self.requests.push(MhRequest::Changed);
        }
        if let Some((path, c)) = settings.pick.take() {
            self.requests.push(MhRequest::PickColor(path, c));
        }
    }
}

#[cfg(test)]
mod tests {
    #[test]
    fn the_button_says_what_it_will_do() {
        assert_eq!(super::toggle_text(false, false), "Start highlighting");
        assert_eq!(super::toggle_text(true, false), "Stop highlighting");
        assert_eq!(super::toggle_text(false, true), "Keep highlighting after recording");
        assert_eq!(super::toggle_text(true, true), "Stop highlighting when recording stops");
    }
}
