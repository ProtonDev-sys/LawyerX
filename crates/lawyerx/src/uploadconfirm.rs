//! ShareX's MultiUploadConfirmationWindow and LargeFileUploadWarningWindow (one layout,
//! ShareX/Presentation/UploadConfirmation): an icon, the question, "Don't show this message
//! again." and two buttons. Spec: docs/port/upload-windows-spec.md section 11.

use crate::sx::Sx;
use crate::theme;
use crate::uploadui::{self, BUTTON_H};
use egui::{pos2, vec2, Rect};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    /// "Are you sure you want to upload {0} files?"
    Multi(usize),
    /// "You are attempting to upload a large file."
    LargeFile,
}

/// The answer: go on or not, and the check box (kept either way, MUI/LFI).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Answer {
    pub go: bool,
    pub dont_show_again: bool,
}

pub const WIDTH: f32 = 440.0;

pub struct ConfirmWin {
    pub kind: Kind,
    pub dont_show_again: bool,
}

impl Kind {
    pub fn title(self) -> &'static str {
        match self {
            Kind::Multi(_) => "LawyerX - Upload files",
            Kind::LargeFile => "LawyerX - Large file upload",
        }
    }

    pub fn message(self) -> String {
        match self {
            Kind::Multi(n) => format!("Are you sure you want to upload {n} files?"),
            Kind::LargeFile => "You are attempting to upload a large file.".into(),
        }
    }
}

/// Client height (SizeToContent="Height"): margin 18, the card (padding 14, a 20 line, 14, a 32
/// check box row), 12, the 40 button row, 18.
pub fn height() -> f32 {
    18.0 + 14.0 + 20.0 + 14.0 + 32.0 + 14.0 + 12.0 + BUTTON_H + 18.0
}

impl ConfirmWin {
    pub fn new(kind: Kind) -> Self {
        Self { kind, dont_show_again: false }
    }

    /// Draws the window; returns the answer when a button (or Enter / Escape) gives one.
    pub fn show(&mut self, ui: &mut egui::Ui, sx: &Sx) -> Option<Answer> {
        let full = ui.max_rect();
        let p = ui.painter().clone();
        p.rect_filled(full, 0.0, sx.bg_main);
        let inner = full.shrink(18.0);
        let card = Rect::from_min_size(inner.min, vec2(inner.width(), 14.0 + 20.0 + 14.0 + 32.0 + 14.0));
        uploadui::card(&p, sx, card, 8);
        let (icon, colour) = match self.kind {
            Kind::Multi(_) => ("files", sx.accent_icon),
            Kind::LargeFile => ("warning", uploadui::CANCEL_RED),
        };
        let icon_r = Rect::from_min_size(card.min + vec2(14.0, 14.0), vec2(32.0, 32.0));
        crate::icons::modern(&p, icon, icon_r, 32.0, colour);
        let x = icon_r.max.x + 16.0;
        let g = p.layout(self.kind.message(), theme::ui(15.0), sx.text_secondary, card.max.x - 14.0 - x);
        p.galley(pos2(x, card.min.y + 14.0 + (20.0 - g.size().y).max(0.0) / 2.0), g, sx.text_secondary);
        uploadui::check(ui, sx, pos2(x, card.min.y + 14.0 + 20.0 + 14.0), "Don't show this message again.", &mut self.dont_show_again);
        let ok_label = match self.kind {
            Kind::Multi(_) => "Upload",
            Kind::LargeFile => "Continue",
        };
        let row = pos2(inner.max.x, card.max.y + 12.0);
        let clicked = uploadui::button_row_right(ui, sx, row, BUTTON_H, 7.0, 96.0, 14.0, "uc", &[(ok_label, true, true), ("Cancel", false, true)]);
        let (esc, enter) = uploadui::keys(ui);
        if clicked[0] || enter {
            return Some(Answer { go: true, dont_show_again: self.dont_show_again });
        }
        if clicked[1] || esc {
            return Some(Answer { go: false, dont_show_again: self.dont_show_again });
        }
        None
    }

    /// Closing the window: not confirmed, the check box as it is.
    pub fn closed(&self) -> Answer {
        Answer { go: false, dont_show_again: self.dont_show_again }
    }
}

/// ShareX asks only above ten files (UploadManager.cs:73).
pub fn needs_multi_confirm(count: usize, setting_on: bool) -> bool {
    count > 10 && setting_on
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn more_than_ten_files_are_confirmed() {
        assert!(!needs_multi_confirm(10, true));
        assert!(needs_multi_confirm(11, true));
        assert!(!needs_multi_confirm(50, false));
    }

    #[test]
    fn closing_keeps_the_check_box() {
        let mut w = ConfirmWin::new(Kind::Multi(12));
        w.dont_show_again = true;
        assert_eq!(w.closed(), Answer { go: false, dont_show_again: true });
        assert_eq!(Kind::Multi(12).message(), "Are you sure you want to upload 12 files?");
    }
}
