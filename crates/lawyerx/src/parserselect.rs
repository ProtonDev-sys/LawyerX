//! ShareX's ParserSelectWindow (ShareX.UploadersLib/Presentation/ParserSelect): one button per
//! option of `{select:a|b|c}`, ten to a column, all as wide as the widest. Spec section 5.

use crate::sx::Sx;
use crate::theme;
use crate::uploadui::{self, BUTTON_H};
use egui::{pos2, vec2, Id, Rect};

const PER_COLUMN: usize = 10;
const GAP: f32 = 6.0;
const MARGIN: f32 = 8.0;

pub struct ParserSelectWin {
    pub texts: Vec<String>,
}

/// (columns, rows) of the button grid.
pub fn grid(n: usize) -> (usize, usize) {
    if n == 0 {
        return (0, 0);
    }
    (n.div_ceil(PER_COLUMN), n.min(PER_COLUMN))
}

/// The window's client size for buttons `button_w` wide (SizeToContent, min 200x50).
pub fn size(n: usize, button_w: f32) -> (f32, f32) {
    let (cols, rows) = grid(n);
    let w = 2.0 * MARGIN + cols as f32 * button_w + cols.saturating_sub(1) as f32 * GAP;
    let h = 2.0 * MARGIN + rows as f32 * BUTTON_H + rows.saturating_sub(1) as f32 * GAP;
    (w.max(200.0), h.max(50.0))
}

impl ParserSelectWin {
    /// Empty options are dropped (PS.cs:50).
    pub fn new(texts: Vec<String>) -> Self {
        Self { texts: texts.into_iter().filter(|t| !t.is_empty()).collect() }
    }

    /// The widest button: text at 16 with padding 12 and the 1 px border on each side.
    pub fn button_w(&self, p: &egui::Painter) -> f32 {
        self.texts.iter().map(|t| p.layout_no_wrap(t.clone(), theme::ui(16.0), egui::Color32::WHITE).size().x).fold(0.0, f32::max).ceil() + 24.0 + 2.0
    }

    /// Selected: closing returns the first (spec 0.5).
    pub fn closed(&self) -> String {
        self.texts.first().cloned().unwrap_or_default()
    }

    /// Draws the buttons; returns the one clicked.
    pub fn show(&mut self, ui: &mut egui::Ui, sx: &Sx) -> Option<String> {
        let full = ui.max_rect();
        let p = ui.painter().clone();
        p.rect_filled(full, 0.0, sx.bg_main);
        let bw = self.button_w(&p);
        let mut picked = None;
        for (i, t) in self.texts.iter().enumerate() {
            let (col, row) = (i / PER_COLUMN, i % PER_COLUMN);
            let r = Rect::from_min_size(pos2(full.min.x + MARGIN + col as f32 * (bw + GAP), full.min.y + MARGIN + row as f32 * (BUTTON_H + GAP)), vec2(bw, BUTTON_H));
            let resp = uploadui::button(ui, sx, r, Id::NULL.with(("ps", i)), "", None, 0.0, false, true);
            p.text(r.center(), egui::Align2::CENTER_CENTER, t, theme::ui(16.0), sx.text);
            if resp.clicked() {
                picked = Some(t.clone());
            }
        }
        picked
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ten_buttons_to_a_column() {
        assert_eq!(grid(3), (1, 3));
        assert_eq!(grid(10), (1, 10));
        assert_eq!(grid(11), (2, 10));
        assert_eq!(grid(25), (3, 10));
        assert_eq!(size(2, 80.0), (200.0, 16.0 + 80.0 + 6.0), "at least 200 wide");
        assert_eq!(size(12, 150.0).0, 16.0 + 300.0 + 6.0);
    }

    #[test]
    fn empty_options_are_dropped_and_closing_takes_the_first() {
        let w = ParserSelectWin::new(vec!["".into(), "jpg".into(), "png".into()]);
        assert_eq!(w.texts, vec!["jpg", "png"]);
        assert_eq!(w.closed(), "jpg");
    }
}
