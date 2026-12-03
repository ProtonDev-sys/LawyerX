//! The after-capture notification, as ShareX's toast window: the captured image itself,
//! fitted into at most 400 x 300, with a 1 px border. Hovering shows a dark bar along the
//! top with the link or file path.
//!
//! Left click opens the editor (or plays a recording), right click closes it, middle click
//! shows the file in its folder, and dragging it drops the file into another app.
//!
//! It never takes keyboard focus, so it cannot interrupt typing, and it is hidden from
//! screen capture, so it never appears in the next screenshot.

use crate::editor::Gpu;
use crate::pipeline::Capture;
use crate::theme;
use egui::{pos2, vec2, Align2, Color32, Rect as ERect, Sense, Stroke, StrokeKind, TextureId};
use std::path::PathBuf;
use std::time::Instant;

/// ShareX's default toast size: the image is fitted inside this.
const MAX_W: f32 = 400.0;
const MAX_H: f32 = 300.0;
/// Small captures get a window no smaller than this, the image centred in it.
const MIN_W: f32 = 180.0;
const MIN_H: f32 = 100.0;
const BAR_H: f32 = 40.0;

pub struct Toast {
    pub capture: Capture,
    pub tex: Option<TextureId>,
    pub copied: bool,
    pub saved: Option<PathBuf>,
    pub error: Option<String>,
    pub deadline: Instant,
    pub hovered: bool,
    /// An upload of this capture is in progress.
    pub uploading: bool,
    /// Link from a finished upload.
    pub link: Option<String>,
    /// The link was also put on the clipboard.
    pub link_copied: bool,
    /// Which capture this card is for.
    pub seq: u64,
    /// Set for a recording: its file, length, and whether it is a GIF.
    pub video: Option<(PathBuf, std::time::Duration, bool)>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Action {
    Edit,
    /// Drag the capture into another application.
    DragOut,
    Reveal,
    Close,
}

fn fitted(capture: &Capture) -> (f32, f32) {
    let (w, h) = (capture.bitmap.width().max(1) as f32, capture.bitmap.height().max(1) as f32);
    let s = (MAX_W / w).min(MAX_H / h).min(1.0);
    (w * s, h * s)
}

/// Window size in points for this capture.
pub fn size(capture: &Capture) -> (f32, f32) {
    let (w, h) = fitted(capture);
    (w.max(MIN_W).round() + 2.0, h.max(MIN_H).round() + 2.0)
}

/// The line shown in the hover bar: the link, else the file, else what happened.
fn content_text(t: &Toast) -> (String, bool) {
    if let Some(e) = &t.error {
        return (e.clone(), true);
    }
    if let Some(link) = &t.link {
        return (if t.link_copied { format!("{link}  (copied)") } else { link.clone() }, false);
    }
    if t.uploading {
        return ("Uploading…".into(), false);
    }
    if let Some((path, d, gif)) = &t.video {
        return (format!("{}  ·  {} {}", path.display(), if *gif { "GIF" } else { "Video" }, crate::recbar::format_elapsed(*d)), false);
    }
    if let Some(p) = &t.saved {
        return (p.display().to_string(), false);
    }
    let size = format!("{} x {}", t.capture.bitmap.width(), t.capture.bitmap.height());
    (if t.copied { format!("{size}  ·  copied to clipboard") } else { size }, false)
}

pub fn ui(ui: &mut egui::Ui, toast: &mut Toast, gpu: &mut Gpu, _dark: bool) -> Option<Action> {
    let full = ui.max_rect();
    ui.painter().rect_filled(full, 0.0, Color32::BLACK);
    if toast.tex.is_none() {
        // Twice the display size, so the image stays sharp on high-density screens.
        let thumb = toast.capture.bitmap.thumbnail((MAX_W * 2.0) as u32, (MAX_H * 2.0) as u32);
        toast.tex = gpu.upload(&thumb, false);
    }
    let inner = full.shrink(1.0);
    if let Some(tex) = toast.tex {
        let (w, h) = fitted(&toast.capture);
        let img = ERect::from_center_size(inner.center(), vec2(w.min(inner.width()), h.min(inner.height())));
        ui.painter().image(tex, img, ERect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0)), Color32::WHITE);
    }

    let resp = ui.interact(full, ui.scope_id().with("toast"), Sense::click_and_drag());
    let (text, is_error) = content_text(toast);
    // Results worth reading (a link, text read from the area, an error) stay visible.
    if resp.hovered() || is_error || toast.uploading || toast.link.is_some() {
        let bar = ERect::from_min_size(inner.min, vec2(inner.width(), BAR_H.min(inner.height())));
        ui.painter().rect_filled(bar, 0.0, if is_error { Color32::from_rgba_unmultiplied(120, 20, 20, 200) } else { Color32::from_black_alpha(100) });
        let shown = crate::mainwin::truncate(ui.painter(), &text, theme::ui(12.5), bar.width() - 16.0);
        // A soft shadow keeps the text readable on light images.
        ui.painter().text(pos2(bar.min.x + 8.0, bar.center().y + 1.0), Align2::LEFT_CENTER, &shown, theme::ui(12.5), Color32::from_black_alpha(200));
        ui.painter().text(pos2(bar.min.x + 8.0, bar.center().y), Align2::LEFT_CENTER, shown, theme::ui(12.5), Color32::WHITE);
    }
    ui.painter().rect_stroke(full, 0.0, Stroke::new(1.0, Color32::from_gray(if resp.hovered() { 140 } else { 80 })), StrokeKind::Inside);
    if resp.hovered() {
        ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
    }

    let (middle, secondary) = ui.input(|i| (i.pointer.button_clicked(egui::PointerButton::Middle), i.pointer.button_clicked(egui::PointerButton::Secondary)));
    let mut action = None;
    if resp.drag_started_by(egui::PointerButton::Primary) {
        action = Some(Action::DragOut);
    } else if resp.clicked() {
        action = Some(Action::Edit);
    } else if resp.hovered() && secondary {
        action = Some(Action::Close);
    } else if resp.hovered() && middle {
        action = Some(Action::Reveal);
    }
    let tip = if toast.video.is_some() { "Click: play · Right click: close · Middle click: show in folder · Drag: drop the file into an app" } else { "Click: edit · Right click: close · Middle click: show in folder · Drag: drop the file into an app" };
    resp.on_hover_text(tip);

    toast.hovered = ui.rect_contains_pointer(full);
    action
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::Arc;

    fn capture(w: u32, h: u32) -> Capture {
        Capture { bitmap: Arc::new(lx_core::Bitmap::new(w, h)), rect: lx_core::Rect::new(0, 0, w as i32, h as i32), app: String::new(), title: String::new() }
    }

    #[test]
    fn toast_fits_the_image_inside_400_by_300() {
        assert_eq!(size(&capture(1920, 1080)), (402.0, 227.0));
        assert_eq!(size(&capture(600, 1200)), (152.0f32.max(MIN_W) + 2.0, 302.0));
        // Small captures are shown at 100 % in a window that is not tiny.
        assert_eq!(size(&capture(50, 40)), (MIN_W + 2.0, MIN_H + 2.0));
    }
}
