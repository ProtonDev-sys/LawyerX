//! ShareX's Pin to screen window (ShareX.Tools/Tools/PinToScreen/PinToScreenStartupWindow), the
//! Pin to screen hotkey: pin a region of the screen, the clipboard's image or an image file.
//! Spec: docs/port/pin-capture-spec.md section 3.

use crate::sx::Sx;
use crate::theme;
use crate::toolctl;
use egui::{pos2, vec2, Align2, Color32, CornerRadius, Id, Rect, Sense, Stroke, StrokeKind};

pub const WIDTH: f32 = 560.0;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum StartRequest {
    Region,
    Clipboard,
    File,
    Close,
}

/// PTSVM messages.
pub const NO_REGION: &str = "No region selected.";
pub const NO_CLIPBOARD_IMAGE: &str = "The clipboard does not contain an image.";
pub const NO_IMAGE: &str = "No image was selected.";

pub fn unable_to_load(why: &str) -> String {
    format!("Unable to load the image. {why}")
}

#[derive(Default)]
pub struct PinStartWin {
    pub requests: Vec<StartRequest>,
    /// The last selection's error (PTSVM ErrorMessage).
    pub error: String,
    /// A selection is running (PTSVM IsBusy): the three buttons are disabled.
    pub busy: bool,
}

/// The panel's height: padding 12, heading 20, 6, the 17 px description, 12.
const PANEL_H: f32 = 12.0 + 20.0 + 6.0 + 17.0 + 12.0;
const BUTTON_H: f32 = 88.0;

impl PinStartWin {
    /// The window's content height (SizeToContent="Height") for this width.
    pub fn height(&self, ctx: &egui::Context) -> f32 {
        let mut h = 16.0 + PANEL_H + 12.0 + BUTTON_H + 16.0;
        if !self.error.trim().is_empty() {
            let g = ctx.fonts_mut(|f| f.layout(self.error.clone(), theme::ui(13.0), Color32::WHITE, WIDTH - 32.0));
            h += 12.0 + g.size().y;
        }
        h
    }

    pub fn show(&mut self, ui: &mut egui::Ui, dark: bool) {
        let sx = Sx::of(dark);
        let full = ui.max_rect();
        let p = ui.painter().clone();
        p.rect_filled(full, 0.0, sx.bg_main);
        let area = full.shrink(16.0);
        let panel = Rect::from_min_size(area.min, vec2(area.width(), PANEL_H));
        toolctl::panel(&p, &sx, panel);
        toolctl::heading(&p, &sx, panel.min.x + 12.0, panel.min.y + 12.0, "Choose an image");
        p.text(pos2(panel.min.x + 12.0, panel.min.y + 12.0 + 20.0 + 6.0), Align2::LEFT_TOP, "Pin an image above your other windows for quick reference.", theme::ui(13.0), sx.text_secondary);

        let y = panel.max.y + 12.0;
        let w = (area.width() - 20.0) / 3.0;
        let buttons = [("region", "Select region...", StartRequest::Region), ("clipboard-paste", "From clipboard", StartRequest::Clipboard), ("folder-open", "Select image...", StartRequest::File)];
        for (n, (icon, label, req)) in buttons.into_iter().enumerate() {
            let r = Rect::from_min_size(pos2(area.min.x + n as f32 * (w + 10.0), y), vec2(w, BUTTON_H));
            let en = !self.busy;
            let resp = ui.interact(r, Id::NULL.with(("pin-start", n)), if en { Sense::click() } else { Sense::hover() });
            p.rect_filled(r, CornerRadius::same(4), if en && resp.hovered() { sx.control_hover } else { sx.control });
            p.rect_stroke(r, CornerRadius::same(4), Stroke::new(1.0, sx.control_border), StrokeKind::Inside);
            let ink = if en { sx.text } else { toolctl::dim(sx.text) };
            // Icon 24 then 8 then the label, centred as one block.
            let block = 24.0 + 8.0 + 17.0;
            let top = r.center().y - block / 2.0;
            crate::icons::modern(&p, icon, Rect::from_center_size(pos2(r.center().x, top + 12.0), vec2(24.0, 24.0)), 24.0, ink);
            p.text(pos2(r.center().x, top + 24.0 + 8.0 + 8.5), Align2::CENTER_CENTER, label, theme::semibold(13.0), ink);
            if resp.clicked() {
                self.requests.push(req);
            }
        }
        if !self.error.trim().is_empty() {
            let g = p.layout(self.error.clone(), theme::ui(13.0), cancel_red(dark), area.width());
            p.galley(pos2(area.min.x, y + BUTTON_H + 12.0), g, cancel_red(dark));
        }
        if ui.input(|i| i.events.iter().any(|e| matches!(e, egui::Event::Key { key: egui::Key::Escape, pressed: false, .. }))) {
            self.requests.push(StartRequest::Close);
        }
    }
}

/// ShareX.Brush.TaskMode.Cancel.Border (#EF4444 in both themes).
fn cancel_red(_dark: bool) -> Color32 {
    Color32::from_rgb(0xEF, 0x44, 0x44)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn grows_for_an_error() {
        let ctx = egui::Context::default();
        let mut w = PinStartWin::default();
        let (mut base, mut with_error) = (0.0, 0.0);
        let mut out = ctx.run_ui(Default::default(), |ui| {
            base = w.height(ui.ctx());
            w.error = NO_REGION.into();
            with_error = w.height(ui.ctx());
        });
        out.textures_delta.clear();
        assert_eq!(base, 16.0 + PANEL_H + 12.0 + 88.0 + 16.0);
        assert!(with_error > base + 12.0);
        assert_eq!(unable_to_load("bad file"), "Unable to load the image. bad file");
    }

    #[test]
    fn every_icon_exists() {
        for k in ["region", "clipboard-paste", "folder-open"] {
            assert!(crate::icons::modern_exists(k), "{k}");
        }
    }
}
