//! ShareX's DragDropUploadWindow (ShareX/Presentation/DragDropUpload): a small accent square in
//! a corner of the screen that uploads what is dropped on it. Spec section 8.

use crate::sx::Sx;
use crate::theme;
use crate::uploadui;
use egui::{pos2, vec2, CornerRadius, Rect, Stroke, StrokeKind};

/// The drop window's application settings (ApplicationConfig.Drop*).
#[derive(Clone, Debug, PartialEq)]
pub struct DropSettings {
    /// DropSize clamped to 10..300 (DD.cs:71).
    pub size: f32,
    /// DropOffset, at least 0.
    pub offset: i32,
    /// DropAlignment (ImageContentAlignment), e.g. "BottomRight".
    pub alignment: String,
    pub opacity: u8,
    pub hover_opacity: u8,
}

impl DropSettings {
    pub fn of(app: &crate::appsettings::AppDoc) -> Self {
        Self {
            size: (app.num("DropSize") as i64).clamp(10, 300) as f32,
            offset: (app.num("DropOffset") as i64).clamp(0, 100_000) as i32,
            alignment: app.str("DropAlignment").to_string(),
            opacity: (app.num("DropOpacity") as i64).clamp(1, 255) as u8,
            hover_opacity: (app.num("DropHoverOpacity") as i64).clamp(1, 255) as u8,
        }
    }
}

/// DD.cs:95-122: where the window goes in the primary screen's working area (`area` x, y, w, h in
/// pixels) for a window `w` pixels square.
pub fn position(alignment: &str, area: (i32, i32, i32, i32), w: i32, offset: i32) -> (i32, i32) {
    let (ax, ay, aw, ah) = area;
    let a = alignment.to_ascii_lowercase();
    let x = if a.ends_with("left") {
        ax + offset
    } else if a.ends_with("center") {
        ax + (aw - w) / 2
    } else {
        ax + aw - w - offset
    };
    let y = if a.starts_with("top") {
        ay + offset
    } else if a.starts_with("middle") {
        ay + (ah - w) / 2
    } else {
        ay + ah - w - offset
    };
    (x, y)
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Action {
    /// A left press: move the window with the pointer (BeginMoveDrag).
    Move,
    /// A right press closes it.
    Close,
}

pub struct DropWin {
    pub settings: DropSettings,
    /// A file is being dragged over it.
    pub hovered: bool,
}

impl DropWin {
    pub fn new(settings: DropSettings) -> Self {
        Self { settings, hovered: false }
    }

    /// The window's opacity now (DD.cs:76-78, 216-226). Not applied yet: LawyerX's windows
    /// cannot be see-through.
    #[cfg(test)]
    pub fn opacity(&self) -> u8 {
        if self.hovered { self.settings.hover_opacity } else { self.settings.opacity }
    }

    pub fn show(&mut self, ui: &mut egui::Ui, sx: &Sx) -> Option<Action> {
        let full = ui.max_rect();
        let p = ui.painter().clone();
        let size = self.settings.size;
        uploadui::accent_fill(&p, sx, full, 10, 1.0);
        let border = if self.hovered { 3.0 } else { 2.0 };
        p.rect_stroke(full, CornerRadius::same(10), Stroke::new(border, sx.on_accent), StrokeKind::Inside);
        let icon = (size / 3.0).clamp(16.0, 42.0);
        let font = (size / 7.0).clamp(10.0, 20.0);
        let show_icon = size >= 35.0;
        let show_text = size >= 55.0;
        let text = show_text.then(|| p.layout("Drop here".into(), theme::semibold(font), sx.on_accent, (full.width() - 12.0).max(1.0)));
        let h = if show_icon { icon } else { 0.0 } + if show_icon && show_text { 5.0 } else { 0.0 } + text.as_ref().map(|g| g.size().y).unwrap_or(0.0);
        let mut y = full.center().y - h / 2.0;
        if show_icon {
            crate::icons::modern(&p, "upload", Rect::from_min_size(pos2(full.center().x - icon / 2.0, y), vec2(icon, icon)), icon, sx.on_accent);
            y += icon + 5.0;
        }
        if let Some(g) = text {
            p.galley(pos2(full.center().x - g.size().x / 2.0, y), g, sx.on_accent);
        }
        let resp = ui.interact(full, ui.scope_id().with("drop-surface"), egui::Sense::click_and_drag());
        if resp.hovered() {
            ui.ctx().set_cursor_icon(egui::CursorIcon::Move);
        }
        let (left, right) = ui.input(|i| (i.pointer.primary_pressed(), i.pointer.secondary_pressed()));
        if right && resp.hovered() {
            return Some(Action::Close);
        }
        if left && resp.hovered() {
            return Some(Action::Move);
        }
        None
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_window_sits_in_its_corner() {
        let area = (0, 0, 1920, 1040);
        assert_eq!(position("BottomRight", area, 150, 5), (1765, 885));
        assert_eq!(position("TopLeft", area, 150, 5), (5, 5));
        assert_eq!(position("MiddleCenter", area, 150, 5), (885, 445));
        assert_eq!(position("TopCenter", area, 100, 0), (910, 0));
    }

    #[test]
    fn settings_are_clamped_as_sharex_does() {
        let mut app = crate::appsettings::AppDoc::default();
        let d = DropSettings::of(&app);
        assert_eq!((d.size, d.offset, d.alignment.as_str(), d.opacity, d.hover_opacity), (150.0, 5, "BottomRight", 100, 255), "ShareX's defaults");
        app.set("DropSize", 1000);
        app.set("DropOpacity", 0);
        let d = DropSettings::of(&app);
        assert_eq!((d.size, d.opacity), (300.0, 1));
        let mut w = DropWin::new(d);
        assert_eq!(w.opacity(), 1);
        w.hovered = true;
        assert_eq!(w.opacity(), 255);
    }
}
