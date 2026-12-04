//! ShareX's icon pack prompt (ShareX/Presentation/IconPackPrompt): "Choose your icons" with a
//! card for each pack (eight icons drawn in it, its name and a line about it); picking a card
//! applies the pack at once, Continue closes. Shown once, over the main window.
//! Spec: docs/port/common-dialogs-spec.md section 10.

use crate::dlgui::{self, Style};
use crate::sx::{self, Sx};
use crate::theme;
use egui::{pos2, vec2, Align2, CornerRadius, Id, Rect, Sense, Stroke, StrokeKind};

pub const WIDTH: f32 = 620.0;
pub const HEIGHT: f32 = 336.0;

/// Main menu commands that look clearly different in the two packs (IPP.cs:40-50).
const PREVIEW: [&str; 8] = ["region", "screen-recording", "image-upload", "image-editor", "clipboard", "history", "screen-color-picker", "settings"];

#[derive(Clone, Debug, PartialEq)]
pub enum PackRequest {
    /// Use the Legacy pack (true) or the Modern one.
    Choose(bool),
    Close,
}

#[derive(Default)]
pub struct IconPackPrompt {
    pub requests: Vec<PackRequest>,
}

impl IconPackPrompt {
    pub fn ui(&mut self, ui: &mut egui::Ui, legacy: bool, dark: bool) {
        let sx = Sx::of(dark);
        let full = ui.max_rect();
        let p = ui.painter().clone();
        p.rect_filled(full, 0.0, sx.bg_main);
        let ctx = ui.ctx().clone();

        // Header: toolbar fill, padding 18,14; the Theme icon in a 40 px tile; title and subtitle.
        let title_f = theme::semibold(19.0);
        let sub_f = theme::ui(sx::FONT);
        let th = ctx.fonts_mut(|f| f.row_height(&title_f));
        let text_x = full.min.x + 18.0 + 40.0 + 12.0;
        let sub = p.layout("LawyerX has new icons. Pick the look you prefer.".into(), sub_f, sx.text_secondary, full.max.x - 18.0 - text_x);
        let stack = th + 2.0 + sub.size().y;
        let band = Rect::from_min_size(full.min, vec2(full.width(), 14.0 + stack.max(40.0) + 14.0));
        p.rect_filled(band, 0.0, sx.bg_toolbar);
        let tile = Rect::from_min_size(pos2(full.min.x + 18.0, band.center().y - 20.0), vec2(40.0, 40.0));
        dlgui::icon_tile(&p, tile, 8, sx.bg_panel, "theme", 20.0, sx.accent_icon);
        let ty = band.center().y - stack / 2.0;
        p.text(pos2(text_x, ty), Align2::LEFT_TOP, "Choose your icons", title_f, sx.text);
        p.galley(pos2(text_x, ty + th + 2.0), sub, sx.text_secondary);

        // The two cards, 12 apart.
        let cw = (full.width() - 36.0 - 12.0) / 2.0;
        let desc_f = theme::ui(12.0);
        let cards = [(false, "Modern", "Clean line icons that follow your theme colors."), (true, "Legacy", "Colorful, detailed icons in a classic style.")];
        let descs: Vec<_> = cards.iter().map(|(_, _, d)| p.layout(d.to_string(), desc_f.clone(), sx.text_secondary, cw - 4.0 - 24.0)).collect();
        let pack_f = theme::semibold(15.0);
        let pack_h = ctx.fonts_mut(|f| f.row_height(&pack_f));
        let desc_h = descs.iter().map(|g| g.size().y).fold(0.0, f32::max);
        let card_h = 2.0 + 12.0 + (12.0 + 2.0 * 34.0 + 12.0) + 10.0 + pack_h + 10.0 + desc_h + 12.0 + 2.0;
        let y = band.max.y + 16.0;
        for (i, ((is_legacy, name, _), desc)) in cards.iter().zip(descs).enumerate() {
            let r = Rect::from_min_size(pos2(full.min.x + 18.0 + i as f32 * (cw + 12.0), y), vec2(cw, card_h));
            let resp = ui.interact(r, Id::NULL.with(("ipp-card", i)), Sense::click());
            let selected = legacy == *is_legacy;
            p.rect_filled(r, CornerRadius::same(10), if resp.hovered() { sx.control_hover } else { sx.bg_panel });
            p.rect_stroke(r, CornerRadius::same(10), Stroke::new(2.0, if selected { sx.accent_border } else { sx.border }), StrokeKind::Inside);
            let inner = r.shrink(14.0);
            // The preview: the main background, 8 px corners, padding 10,12, four columns.
            let pv = Rect::from_min_size(inner.min, vec2(inner.width(), 12.0 + 68.0 + 12.0));
            p.rect_filled(pv, CornerRadius::same(8), sx.bg_main);
            let grid = pv.shrink2(vec2(10.0, 12.0));
            for (k, icon) in PREVIEW.iter().enumerate() {
                let cell = Rect::from_min_size(pos2(grid.min.x + (k % 4) as f32 * grid.width() / 4.0, grid.min.y + (k / 4) as f32 * 34.0), vec2(grid.width() / 4.0, 34.0));
                crate::icons::modern_in(&p, icon, cell, 22.0, sx.text, *is_legacy);
            }
            let ty = pv.max.y + 10.0;
            p.text(pos2(inner.min.x, ty + pack_h / 2.0), Align2::LEFT_CENTER, *name, pack_f.clone(), sx.text);
            if selected {
                crate::icons::modern_in(&p, "circle-check", Rect::from_center_size(pos2(inner.max.x - 9.0, ty + pack_h / 2.0), vec2(18.0, 18.0)), 18.0, sx.accent_icon, false);
            }
            p.galley(pos2(inner.min.x, ty + pack_h + 10.0), desc, sx.text_secondary);
            if resp.clicked() && !selected {
                self.requests.push(PackRequest::Choose(*is_legacy));
            }
        }

        // "You can change this anytime..." and Continue (primary: 8 px corners, 38 high,
        // padding 20,6, SemiBold).
        let by = y + card_h + 16.0;
        let cont_f = theme::semibold(sx::FONT);
        let bw = dlgui::text_w(&ctx, "Continue", &cont_f) + 40.0 + 2.0;
        let btn = Rect::from_min_size(pos2(full.max.x - 18.0 - bw, by), vec2(bw, 38.0));
        let note = p.layout("You can change this anytime in Application settings.".into(), theme::ui(11.0), sx.text_secondary, btn.min.x - 16.0 - full.min.x - 18.0);
        p.galley(pos2(full.min.x + 18.0, btn.center().y - note.size().y / 2.0), note, sx.text_secondary);
        let resp = ui.interact(btn, Id::NULL.with("ipp-continue"), Sense::click());
        dlgui::paint_button(&p, &sx, btn, Style::Primary, true, resp.hovered(), resp.is_pointer_button_down_on());
        p.text(btn.center(), Align2::CENTER_CENTER, "Continue", cont_f, sx.on_accent);
        // Continue is the default button.
        if resp.clicked() || ui.input(|i| i.key_pressed(egui::Key::Enter)) {
            self.requests.push(PackRequest::Close);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn picking_a_card_and_continuing() {
        let ctx = egui::Context::default();
        let mut w = IconPackPrompt::default();
        let screen = Some(Rect::from_min_size(pos2(0.0, 0.0), vec2(WIDTH, HEIGHT)));
        dlgui::frame(&ctx, egui::RawInput { screen_rect: screen, ..Default::default() }, |ui| w.ui(ui, false, true));
        // The Legacy card is on the right.
        let at = pos2(WIDTH - 60.0, 200.0);
        for ev in [vec![egui::Event::PointerMoved(at)], vec![egui::Event::PointerButton { pos: at, button: egui::PointerButton::Primary, pressed: true, modifiers: Default::default() }], vec![egui::Event::PointerButton { pos: at, button: egui::PointerButton::Primary, pressed: false, modifiers: Default::default() }]] {
            dlgui::frame(&ctx, egui::RawInput { screen_rect: screen, events: ev, ..Default::default() }, |ui| w.ui(ui, false, true));
        }
        assert_eq!(w.requests, vec![PackRequest::Choose(true)]);
        let enter = egui::Event::Key { key: egui::Key::Enter, physical_key: None, pressed: true, repeat: false, modifiers: Default::default() };
        dlgui::frame(&ctx, egui::RawInput { screen_rect: screen, events: vec![enter], ..Default::default() }, |ui| w.ui(ui, true, true));
        assert_eq!(w.requests.last(), Some(&PackRequest::Close));
    }
}
