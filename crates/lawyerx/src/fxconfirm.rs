//! ShareX's image effects Confirmation window (ShareX.ImageEffectsLib/Presentation/
//! ImageEffectsConfirmationWindow.axaml): a message and Yes / No. Spec §8.

use crate::fxui::{self, CONTROL_H};
use crate::sx::Sx;
use crate::theme;
use egui::{pos2, vec2, Id, Key, Rect, Ui};

/// 460 wide, the height of its contents.
pub const SIZE: (f32, f32) = (460.0, 16.0 + 22.0 + 16.0 + CONTROL_H + 16.0);

pub struct Confirm {
    pub message: String,
    /// Yes (true) or No (false), once answered.
    pub answer: Option<bool>,
}

impl Confirm {
    pub fn new(message: &str) -> Self {
        Confirm { message: message.to_string(), answer: None }
    }

    pub fn show(&mut self, ui: &mut Ui, dark: bool) {
        let sx = Sx::of(dark);
        let full = ui.max_rect();
        let p = ui.painter().clone();
        p.rect_filled(full, 0.0, sx.bg_main);
        let c = full.shrink(16.0);
        let g = p.layout(self.message.clone(), theme::ui(16.0), sx.text, c.width());
        p.galley(c.min, g, sx.text);
        let by = c.max.y - CONTROL_H;
        let nw = fxui::button_w(&p, None, "No").max(64.0);
        let yw = fxui::button_w(&p, None, "Yes").max(64.0);
        let no = Rect::from_min_size(pos2(c.max.x - nw, by), vec2(nw, CONTROL_H));
        let yes = Rect::from_min_size(pos2(no.min.x - 8.0 - yw, by), vec2(yw, CONTROL_H));
        if fxui::button(ui, &sx, yes, Id::NULL.with("fx-confirm-yes"), None, "Yes", true).clicked() {
            self.answer = Some(true);
        }
        let esc = ui.input(|i| i.key_pressed(Key::Escape));
        if fxui::button(ui, &sx, no, Id::NULL.with("fx-confirm-no"), None, "No", true).clicked() || esc {
            self.answer = Some(false);
        }
    }
}
