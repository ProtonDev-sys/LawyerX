//! ShareX's BeforeUploadWindow (ShareX/Presentation/BeforeUpload): where an upload is about to
//! go, with the other destinations it could go to, and a preview. Spec section 9.

use crate::sx::Sx;
use crate::theme;
use crate::uploadui::{self, BUTTON_H, HEADER_H};
use egui::{pos2, vec2, Align2, Color32, CornerRadius, Id, Rect, Sense, Stroke, StrokeKind};
use lx_core::upload::Destination;
use lx_core::Bitmap;
use std::sync::Arc;

pub const SIZE: (f32, f32) = (900.0, 560.0);
pub const MIN: (f32, f32) = (720.0, 460.0);

/// One destination it can go to, with ShareX's label ("Custom [name]").
#[derive(Clone, Debug, PartialEq)]
pub struct Choice {
    pub label: String,
    pub dest: Destination,
}

pub struct BeforeUploadWin {
    pub file_name: String,
    pub choices: Vec<Choice>,
    pub selected: Option<usize>,
    pub preview: Option<Arc<Bitmap>>,
    tex: Option<egui::TextureHandle>,
}

/// BU.cs:248-261.
pub fn prompt(file_name: &str, destination: Option<&str>) -> String {
    match destination {
        Some(d) => format!("{file_name} is about to be uploaded to {d}. You may choose a different destination."),
        None => "Please choose a destination.".into(),
    }
}

/// The label of a custom uploader (BU.cs:241): "Custom [{0}]".
pub fn label(d: &Destination) -> String {
    format!("Custom [{}]", crate::customuploaders::title_of(d))
}

impl BeforeUploadWin {
    /// `choices` in ShareX's order; the first is the task's own destination.
    pub fn new(file_name: String, choices: Vec<Choice>, preview: Option<Arc<Bitmap>>) -> Self {
        let selected = (!choices.is_empty()).then_some(0);
        Self { file_name, choices, selected, preview, tex: None }
    }

    /// Draws the window. `Some(Some(dest))`: upload there; `Some(None)`: cancel.
    pub fn show(&mut self, ui: &mut egui::Ui, sx: &Sx) -> Option<Option<Destination>> {
        let full = ui.max_rect();
        let p = ui.painter().clone();
        p.rect_filled(full, 0.0, sx.bg_main);
        let chosen = self.selected.and_then(|i| self.choices.get(i)).map(|c| c.label.clone());
        uploadui::header(&p, sx, full, "upload", "Before upload", Some(&prompt(&self.file_name, chosen.as_deref())));
        let body = Rect::from_min_max(pos2(full.min.x + 18.0, full.min.y + HEADER_H + 14.0), pos2(full.max.x - 18.0, full.max.y - 18.0));
        let row_top = body.max.y - BUTTON_H;
        let left = Rect::from_min_max(body.min, pos2(body.min.x + 360.0, row_top - 10.0));
        let right = Rect::from_min_max(pos2(left.max.x + 14.0, body.min.y), pos2(body.max.x, row_top - 10.0));

        // Destinations.
        uploadui::card(&p, sx, left, 6);
        let band = Rect::from_min_size(left.min + vec2(8.0, 8.0), vec2(left.width() - 16.0, 31.0));
        p.rect_filled(band, CornerRadius::same(6), sx.bg_toolbar);
        crate::icons::modern(&p, "upload", Rect::from_min_size(pos2(band.min.x + 10.0, band.center().y - 8.0), vec2(16.0, 16.0)), 16.0, sx.accent_icon);
        p.text(pos2(band.min.x + 10.0 + 16.0 + 7.0, band.center().y), Align2::LEFT_CENTER, "Destination", theme::semibold(13.0), sx.text_secondary);
        let mut y = band.max.y + 6.0 + 2.0;
        for (i, c) in self.choices.iter().enumerate() {
            let r = Rect::from_min_size(pos2(left.min.x + 8.0 + 4.0 + 2.0, y), vec2(left.width() - 16.0 - 8.0 - 4.0, 28.0));
            let resp = ui.interact(r, Id::NULL.with(("bu-dest", i)), Sense::click());
            if resp.clicked() {
                self.selected = Some(i);
            }
            radio(&p, sx, r, &c.label, self.selected == Some(i), resp.hovered());
            y += 28.0;
        }

        // Preview.
        uploadui::card(&p, sx, right, 6);
        let inside = right.shrink(1.0);
        match &self.preview {
            Some(b) => {
                uploadui::checker(&p, sx, inside, 6);
                let tex = self.tex.get_or_insert_with(|| uploadui::texture(ui.ctx(), "before-upload-preview", b, 2048));
                let img = uploadui::fit(inside.shrink(10.0), tex.resolution_vec2());
                p.image(tex.id(), img, Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0)), Color32::WHITE);
                uploadui::size_badge(&p, inside, &format!("{} \u{d7} {}", b.width(), b.height()));
                ui.interact(inside, Id::NULL.with("bu-preview"), Sense::hover()).on_hover_text("Image viewer: Not in LawyerX yet");
            }
            None => {
                let text = if self.file_name.is_empty() { "No preview available".to_string() } else { self.file_name.clone() };
                let g = p.layout(text, theme::semibold(13.0), sx.text_secondary, 320.0);
                let h = 48.0 + 8.0 + g.size().y;
                let top = inside.center().y - h / 2.0;
                crate::icons::modern(&p, "file-text", Rect::from_min_size(pos2(inside.center().x - 24.0, top), vec2(48.0, 48.0)), 48.0, sx.text.gamma_multiply(0.45));
                p.galley(pos2(inside.center().x - g.size().x / 2.0, top + 56.0), g, sx.text_secondary);
            }
        }

        let can = self.selected.is_some();
        let clicked = uploadui::button_row_right(ui, sx, pos2(body.max.x, row_top), BUTTON_H, 7.0, 96.0, 14.0, "bu-btn", &[("Cancel", false, true), ("Upload", true, can)]);
        let (esc, enter) = uploadui::keys(ui);
        if clicked[0] || esc {
            return Some(None);
        }
        if (clicked[1] || enter) && can {
            return Some(self.selected.and_then(|i| self.choices.get(i)).map(|c| c.dest.clone()));
        }
        None
    }
}

/// A Fluent radio button (Normal weight, padding 7,1): a 20 px ring, filled with the accent
/// and a dot when checked.
fn radio(p: &egui::Painter, sx: &Sx, r: Rect, label: &str, on: bool, hover: bool) {
    let c = pos2(r.min.x + 10.0, r.center().y);
    if on {
        p.circle_filled(c, 10.0, if hover { sx.accent_end } else { sx.accent });
        p.circle_filled(c, 4.0, sx.on_accent);
    } else {
        p.circle_filled(c, 10.0, if hover { sx.control_hover } else { sx.control });
        p.circle_stroke(c, 9.5, Stroke::new(1.0, sx.text_secondary.gamma_multiply(0.8)));
    }
    let t = crate::mainwin::truncate(p, label, theme::ui(13.0), r.width() - 28.0);
    p.text(pos2(r.min.x + 20.0 + 8.0, r.center().y), Align2::LEFT_CENTER, t, theme::ui(13.0), sx.text);
    let _ = StrokeKind::Inside;
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_prompt_names_the_file_and_destination() {
        assert_eq!(prompt("Shot.png", Some("Custom [Catbox]")), "Shot.png is about to be uploaded to Custom [Catbox]. You may choose a different destination.");
        assert_eq!(prompt("Shot.png", None), "Please choose a destination.");
    }

    #[test]
    fn the_first_choice_starts_selected() {
        let d = |n: &str| Destination { name: n.into(), url: "https://x.org".into(), ..Default::default() };
        let w = BeforeUploadWin::new("a.png".into(), vec![Choice { label: label(&d("A")), dest: d("A") }, Choice { label: label(&d("B")), dest: d("B") }], None);
        assert_eq!(w.selected, Some(0));
        assert_eq!(w.choices[1].label, "Custom [B]");
        assert_eq!(BeforeUploadWin::new("a.png".into(), Vec::new(), None).selected, None);
    }
}
