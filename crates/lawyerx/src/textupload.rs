//! ShareX's TextUploadWindow (ShareX.UploadersLib/Presentation/TextUpload): a text box to type
//! or paste into, its character count, Cancel and Upload. Spec section 3.

use crate::sx::Sx;
use crate::theme;
use crate::uploadui::{self, BUTTON_H, HEADER_H};
use egui::{pos2, Align2, Id, Rect};

pub const SIZE: (f32, f32) = (680.0, 560.0);
pub const MIN: (f32, f32) = (480.0, 380.0);

pub struct TextUploadWin {
    pub text: String,
    select_all: bool,
    first: bool,
}

/// TU.cs:191-199: "{0:N0} character" / "{0:N0} characters" (UTF-16 length, as .NET counts).
pub fn count_text(text: &str) -> String {
    let n = text.encode_utf16().count();
    format!("{} {}", uploadui::thousands(n), if n == 1 { "character" } else { "characters" })
}

impl TextUploadWin {
    /// `content`: the given text, else the clipboard's text (TU.cs:141-150), selected.
    pub fn new(content: Option<String>) -> Self {
        let text = content.unwrap_or_default();
        Self { select_all: !text.is_empty(), text, first: true }
    }

    /// Draws the window. Returns `Some(Some(text))` for Upload, `Some(None)` for Cancel / Escape.
    pub fn show(&mut self, ui: &mut egui::Ui, sx: &Sx) -> Option<Option<String>> {
        let full = ui.max_rect();
        let p = ui.painter().clone();
        p.rect_filled(full, 0.0, sx.bg_main);
        uploadui::header(&p, sx, full, "file-text", "Text upload", Some("Enter or paste the text you want to upload."));
        let bottom = full.max.y - 18.0 - BUTTON_H;
        let card = Rect::from_min_max(pos2(full.min.x + 18.0, full.min.y + HEADER_H + 14.0), pos2(full.max.x - 18.0, bottom - 14.0));
        uploadui::card(&p, sx, card, 6);
        let id = Id::NULL.with("text-upload-box");
        uploadui::text_area(ui, sx, card.shrink(1.0), id, &mut self.text, theme::ui(13.0), 12.0, false, false);
        if std::mem::take(&mut self.first) {
            ui.memory_mut(|m| m.request_focus(id));
            if self.select_all {
                let mut state = egui::text_edit::TextEditState::load(ui.ctx(), id).unwrap_or_default();
                let n = self.text.chars().count();
                state.cursor.set_char_range(Some(egui::text::CCursorRange::two(egui::text::CCursor::new(0), egui::text::CCursor::new(n))));
                state.store(ui.ctx(), id);
            }
        }
        p.text(pos2(full.min.x + 18.0, bottom + BUTTON_H / 2.0), Align2::LEFT_CENTER, count_text(&self.text), theme::semibold(13.0), sx.text_secondary);
        let clicked = uploadui::button_row_right(ui, sx, pos2(full.max.x - 18.0, bottom), BUTTON_H, 7.0, 96.0, 14.0, "tu-btn", &[("Cancel", false, true), ("Upload", true, true)]);
        let (esc, _) = uploadui::keys(ui);
        if clicked[0] || esc {
            return Some(None);
        }
        if clicked[1] {
            return Some(Some(self.text.clone()));
        }
        None
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_count_is_singular_for_one() {
        assert_eq!(count_text(""), "0 characters");
        assert_eq!(count_text("a"), "1 character");
        assert_eq!(count_text(&"x".repeat(1234)), "1,234 characters");
        assert_eq!(count_text("😀"), "2 characters", ".NET counts UTF-16 units");
    }

    #[test]
    fn given_text_is_selected() {
        assert!(TextUploadWin::new(Some("hi".into())).select_all);
        assert!(!TextUploadWin::new(None).select_all);
    }
}
