//! ShareX's ClipboardUploadWindow (ShareX/Presentation/ClipboardUpload): what the clipboard
//! holds, shown before it is uploaded. Spec section 7.

use crate::sx::Sx;
use crate::theme;
use crate::uploadui::{self, BUTTON_H, HEADER_H};
use egui::{pos2, Align2, Id, Rect};
use lx_core::Bitmap;
use std::path::PathBuf;
use std::sync::Arc;

pub const SIZE: (f32, f32) = (620.0, 500.0);
pub const MIN: (f32, f32) = (480.0, 380.0);

/// What the clipboard held when the window opened, in ShareX's order of checking (CB.cs:78-127).
#[derive(Clone, Debug)]
pub enum Content {
    Image(Arc<Bitmap>),
    Text(String),
    Files(Vec<PathBuf>),
    Empty,
}

impl Content {
    /// Image first, then text, then files.
    pub fn pick(image: Option<Bitmap>, text: Option<String>, files: Vec<PathBuf>) -> Content {
        if let Some(b) = image {
            return Content::Image(Arc::new(b));
        }
        if let Some(t) = text.filter(|t| !t.is_empty()) {
            return Content::Text(t);
        }
        if !files.is_empty() {
            return Content::Files(files);
        }
        Content::Empty
    }

    pub fn summary(&self) -> String {
        match self {
            Content::Image(b) => format!("Clipboard content: Image, Size: {} \u{d7} {}", b.width(), b.height()),
            Content::Text(t) => format!("Clipboard content: Text, Length: {}", t.encode_utf16().count()),
            Content::Files(f) => format!("Clipboard content: Files, Count: {}", f.len()),
            Content::Empty => "Clipboard is empty or contains unsupported data.".into(),
        }
    }
}

pub struct ClipUploadWin {
    pub content: Content,
    /// Opened from the main window's clipboard upload: the check box is shown.
    pub show_dont_show_again: bool,
    pub dont_show_again: bool,
    tex: Option<egui::TextureHandle>,
}

impl ClipUploadWin {
    pub fn new(content: Content, show_dont_show_again: bool) -> Self {
        Self { content, show_dont_show_again, dont_show_again: false, tex: None }
    }

    /// Draws the window. `Some(true)`: upload; `Some(false)`: cancel.
    pub fn show(&mut self, ui: &mut egui::Ui, sx: &Sx) -> Option<bool> {
        let full = ui.max_rect();
        let p = ui.painter().clone();
        p.rect_filled(full, 0.0, sx.bg_main);
        uploadui::header(&p, sx, full, "clipboard", "Clipboard upload", Some(&self.content.summary()));
        let bottom = full.max.y - 18.0 - BUTTON_H;
        let card = Rect::from_min_max(pos2(full.min.x + 18.0, full.min.y + HEADER_H + 14.0), pos2(full.max.x - 18.0, bottom - 14.0));
        uploadui::card(&p, sx, card, 6);
        let inside = card.shrink(1.0);
        match &self.content {
            Content::Image(b) => {
                uploadui::checker(&p, sx, inside, 5);
                let tex = self.tex.get_or_insert_with(|| uploadui::texture(ui.ctx(), "clip-preview", b, 2048));
                let r = uploadui::fit(inside.shrink(10.0), tex.resolution_vec2());
                p.image(tex.id(), r, Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0)), egui::Color32::WHITE);
                let hover = ui.interact(inside, Id::NULL.with("clip-image"), egui::Sense::hover());
                if hover.hovered() {
                    ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
                }
                hover.on_hover_text("Image viewer: Not in LawyerX yet");
            }
            Content::Text(t) => {
                let mut shown = t.clone();
                uploadui::text_area(ui, sx, inside, Id::NULL.with("clip-text"), &mut shown, theme::ui(13.0), 12.0, false, true);
            }
            Content::Files(files) => {
                let mut y = inside.min.y + 6.0;
                let clip = p.with_clip_rect(inside);
                for f in files {
                    if y > inside.max.y {
                        break;
                    }
                    let s = f.to_string_lossy();
                    // ListBoxItem: padding 12,9 in a 6 padded list.
                    clip.text(pos2(inside.min.x + 6.0 + 12.0, y + 9.0), Align2::LEFT_TOP, crate::mainwin::truncate(&clip, &s, theme::semibold(13.0), inside.width() - 36.0), theme::semibold(13.0), sx.text_secondary);
                    y += 17.0 + 18.0;
                }
            }
            Content::Empty => {
                let g = p.layout(self.content.summary(), theme::semibold(13.0), sx.text_secondary, (inside.width() - 48.0).max(10.0));
                p.galley(inside.center() - g.size() / 2.0, g, sx.text_secondary);
            }
        }
        if self.show_dont_show_again {
            uploadui::check(ui, sx, pos2(full.min.x + 18.0, bottom + (BUTTON_H - 32.0) / 2.0), "Don't show this window again", &mut self.dont_show_again);
        }
        let can = !matches!(self.content, Content::Empty);
        let clicked = uploadui::button_row_right(ui, sx, pos2(full.max.x - 18.0, bottom), BUTTON_H, 7.0, 92.0, 14.0, "cb-btn", &[("Cancel", false, true), ("Upload", true, can)]);
        let (esc, enter) = uploadui::keys(ui);
        if clicked[0] || esc {
            return Some(false);
        }
        if (clicked[1] || enter) && can {
            return Some(true);
        }
        None
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn images_come_before_text_and_files() {
        let files = vec![PathBuf::from(r"C:\a.txt")];
        assert!(matches!(Content::pick(Some(Bitmap::filled(4, 3, [0; 4])), Some("x".into()), files.clone()), Content::Image(_)));
        assert!(matches!(Content::pick(None, Some("x".into()), files.clone()), Content::Text(_)));
        assert!(matches!(Content::pick(None, Some(String::new()), files.clone()), Content::Files(_)));
        assert!(matches!(Content::pick(None, None, Vec::new()), Content::Empty));
    }

    #[test]
    fn summaries_read_as_sharex_writes_them() {
        assert_eq!(Content::Image(Arc::new(Bitmap::filled(640, 480, [0; 4]))).summary(), "Clipboard content: Image, Size: 640 \u{d7} 480");
        assert_eq!(Content::Text("hello".into()).summary(), "Clipboard content: Text, Length: 5");
        assert_eq!(Content::Files(vec![PathBuf::new(); 3]).summary(), "Clipboard content: Files, Count: 3");
    }
}
