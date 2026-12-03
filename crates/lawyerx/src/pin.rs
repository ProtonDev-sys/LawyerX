//! A capture pinned to the screen: a borderless window that stays above other windows,
//! for keeping a reference in view while you work.
//!
//! Drag anywhere to move it. Scroll to zoom. Escape or double-click closes it. A small
//! strip of actions appears while the pointer is over it, and right-click opens ShareX's
//! pin menu (a native menu, so it is never cut off by a small pin).

use crate::editor::Gpu;
use crate::pipeline::Capture;
use crate::theme::{self, Palette};
use egui::{pos2, vec2, Color32, CornerRadius, Rect as ERect, Sense, Stroke, StrokeKind, TextureId};

pub struct Pin {
    pub capture: Capture,
    tex: Option<[TextureId; 2]>,
    /// Displayed size relative to the capture's own pixels.
    pub zoom: f32,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Action {
    /// Start moving the window with the pointer (the OS does the dragging).
    Drag,
    /// The zoom changed; the window must be resized to `size_for(zoom)`.
    Zoom,
    Copy,
    Edit,
    Close,
    /// Right-click: show the pin's menu.
    Menu,
}

impl Pin {
    pub fn new(capture: Capture) -> Self {
        Self { capture, tex: None, zoom: 1.0 }
    }

    /// Window size in physical pixels for the current zoom.
    pub fn physical_size(&self) -> (u32, u32) {
        let b = &self.capture.bitmap;
        (((b.width() as f32 * self.zoom).round() as u32).max(24), ((b.height() as f32 * self.zoom).round() as u32).max(24))
    }

    pub fn ui(&mut self, ui: &mut egui::Ui, gpu: &mut Gpu) -> Option<Action> {
        let p = Palette::dark();
        if self.tex.is_none() {
            self.tex = gpu.upload_pair(&self.capture.bitmap);
        }
        let full = ui.max_rect();
        let resp = ui.interact(full, ui.scope_id().with("pin"), Sense::click_and_drag());
        if let Some([linear, nearest]) = self.tex {
            // At 100% and above, show true pixels; below, smooth.
            let tex = if self.zoom >= 1.0 { nearest } else { linear };
            ui.painter().image(tex, full, ERect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0)), Color32::WHITE);
        }
        let hovered = ui.rect_contains_pointer(full);
        // A hairline edge separates the pin from whatever is behind it.
        ui.painter().rect_stroke(full, 0.0, Stroke::new(1.0, if hovered { theme::ACCENT } else { Color32::from_black_alpha(90) }), StrokeKind::Inside);

        let mut action = None;
        if hovered && full.width() >= 120.0 && full.height() >= 44.0 {
            let actions = [("clipboard-copy", "Copy", Action::Copy), ("image-editor", "Edit", Action::Edit), ("caption-close", "Close   Esc", Action::Close)];
            let size = 24.0;
            let strip = ERect::from_min_size(pos2(full.max.x - 6.0 - actions.len() as f32 * size - 4.0, full.min.y + 6.0), vec2(actions.len() as f32 * size + 4.0, size + 4.0));
            ui.painter().rect_filled(strip, CornerRadius::same(7), Color32::from_rgba_unmultiplied(14, 15, 17, 235));
            for (n, (icon, tip, a)) in actions.iter().enumerate() {
                let r = ERect::from_min_size(pos2(strip.min.x + 2.0 + n as f32 * size, strip.min.y + 2.0), vec2(size, size));
                let b = ui.interact(r, ui.scope_id().with(("pin-act", n)), Sense::click());
                if b.hovered() {
                    ui.painter().rect_filled(r, CornerRadius::same(5), Color32::from_white_alpha(28));
                }
                crate::icons::paint(ui.painter(), icon, r, 16.0, false);
                if b.clicked() {
                    action = Some(*a);
                }
                b.on_hover_text(*tip);
            }
            if (self.zoom - 1.0).abs() > 0.01 {
                let label = format!("{:.0}%", self.zoom * 100.0);
                let g = ui.painter().layout_no_wrap(label, theme::mono(11.0), p.text);
                let badge = ERect::from_min_size(pos2(full.min.x + 6.0, full.min.y + 6.0), g.size() + vec2(10.0, 6.0));
                ui.painter().rect_filled(badge, CornerRadius::same(4), Color32::from_rgba_unmultiplied(14, 15, 17, 235));
                ui.painter().galley(badge.min + vec2(5.0, 3.0), g, p.text);
            }
        }
        if action.is_some() {
            return action;
        }

        // Count wheel events rather than reading the smoothed scroll: one notch, one step.
        let (scroll, escape) = ui.input(|i| {
            let notches: f32 = i.events.iter().filter_map(|e| if let egui::Event::MouseWheel { delta, .. } = e { Some(delta.y.signum()) } else { None }).sum();
            (notches, i.key_pressed(egui::Key::Escape))
        });
        if escape || resp.double_clicked() {
            return Some(Action::Close);
        }
        if resp.secondary_clicked() {
            return Some(Action::Menu);
        }
        if hovered && scroll != 0.0 {
            let step = if scroll > 0.0 { 1.1 } else { 1.0 / 1.1 };
            // Keep the window within what the GPU and memory allow: 8192 px on the long side.
            let longest = self.capture.bitmap.width().max(self.capture.bitmap.height()).max(1) as f32;
            let z = (self.zoom * step).clamp(0.1, (8192.0 / longest).clamp(0.1, 8.0));
            // Snap to 100% when passing through it: that is the size people want back.
            self.zoom = if (z - 1.0).abs() < 0.06 { 1.0 } else { z };
            return Some(Action::Zoom);
        }
        if resp.drag_started() {
            return Some(Action::Drag);
        }
        None
    }
}
