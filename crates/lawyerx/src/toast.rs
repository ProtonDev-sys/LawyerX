//! The post-capture card: a small thumbnail in the corner of the screen that confirms
//! what was captured and offers the next step, then gets out of the way.
//!
//! It never takes keyboard focus, so it cannot interrupt typing, and it is hidden from
//! screen capture, so it never appears in the next screenshot.

use crate::editor::Gpu;
use crate::pipeline::Capture;
use crate::theme::{self, Palette};
use egui::{pos2, vec2, Align2, Color32, CornerRadius, Rect as ERect, Sense, Stroke, StrokeKind, TextureId};
use lucide_icons::Icon;
use std::path::PathBuf;
use std::time::Instant;

pub const WIDTH: f32 = 268.0;
const PAD: f32 = 8.0;
const FOOT: f32 = 34.0;
const THUMB_MAX_H: f32 = 156.0;
const THUMB_MIN_H: f32 = 64.0;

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
    Pin,
    Close,
}

fn thumb_height(capture: &Capture) -> f32 {
    let (w, h) = (capture.bitmap.width().max(1) as f32, capture.bitmap.height().max(1) as f32);
    ((WIDTH - PAD * 2.0) * h / w).clamp(THUMB_MIN_H, THUMB_MAX_H)
}

/// Card height in points for this capture.
pub fn height(capture: &Capture) -> f32 {
    PAD + thumb_height(capture) + FOOT
}

fn footer_button(ui: &mut egui::Ui, rect: ERect, icon: Icon, tip: &str, p: &Palette) -> bool {
    let resp = ui.interact(rect, ui.scope_id().with(("toast-btn", rect.min.x as i32)), Sense::click());
    if resp.hovered() {
        ui.painter().rect_filled(rect, CornerRadius::same(theme::RADIUS), p.bg3);
    }
    ui.painter().text(rect.center(), Align2::CENTER_CENTER, theme::icon(icon), theme::ui(15.0), if resp.hovered() { p.text } else { p.dim });
    let clicked = resp.clicked();
    resp.on_hover_text(tip);
    clicked
}

pub fn ui(ui: &mut egui::Ui, toast: &mut Toast, gpu: &mut Gpu, dark: bool) -> Option<Action> {
    let p = Palette::of(dark);
    let full = ui.max_rect();
    ui.painter().rect_filled(full, 0.0, p.bg1);
    ui.painter().rect_stroke(full, 0.0, Stroke::new(1.0, p.line_strong), StrokeKind::Inside);

    if toast.tex.is_none() {
        // Twice the display size, so the thumbnail stays sharp on high-density screens.
        let thumb = toast.capture.bitmap.thumbnail(((WIDTH - PAD * 2.0) * 2.0) as u32, (THUMB_MAX_H * 2.0) as u32);
        toast.tex = gpu.upload(&thumb, false);
    }

    let mut action = None;
    let area = ERect::from_min_size(full.min + vec2(PAD, PAD), vec2(WIDTH - PAD * 2.0, thumb_height(&toast.capture)));
    let resp = ui.interact(area, ui.scope_id().with("toast-thumb"), Sense::click_and_drag());
    ui.painter().rect_filled(area, CornerRadius::same(5), p.bg0);
    if let Some(tex) = toast.tex {
        let (w, h) = (toast.capture.bitmap.width() as f32, toast.capture.bitmap.height() as f32);
        let scale = (area.width() / w).min(area.height() / h).min(1.0);
        let img = ERect::from_center_size(area.center(), vec2(w * scale, h * scale));
        ui.painter().image(tex, img, ERect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0)), Color32::WHITE);
    }
    if resp.hovered() {
        ui.painter().rect_filled(area, CornerRadius::same(5), Color32::from_black_alpha(120));
        let (icon, label) = if toast.video.is_some() { (Icon::Play, "Play") } else { (Icon::Pencil, "Edit") };
        ui.painter().text(area.center() - vec2(0.0, 8.0), Align2::CENTER_CENTER, theme::icon(icon), theme::ui(18.0), Color32::WHITE);
        ui.painter().text(area.center() + vec2(0.0, 12.0), Align2::CENTER_CENTER, label, theme::semibold(12.0), Color32::WHITE);
        ui.ctx().set_cursor_icon(egui::CursorIcon::Grab);
    }
    if resp.drag_started() {
        action = Some(Action::DragOut);
    } else if resp.clicked() {
        action = Some(Action::Edit);
    }

    // Footer: what happened, then what can be done next.
    let foot = ERect::from_min_max(pos2(full.min.x, area.max.y), full.max);
    let y = foot.center().y;
    let (icon, text, ink) = match (&toast.error, toast.copied, &toast.saved) {
        (Some(e), _, _) => (Icon::Info, e.clone(), p.danger),
        _ if toast.video.is_some() && toast.link.is_none() && !toast.uploading => {
            let (_, d, gif) = toast.video.as_ref().unwrap();
            (Icon::Check, format!("{} saved · {}{}", if *gif { "GIF" } else { "Recording" }, crate::recbar::format_elapsed(*d), if toast.copied { " · copied" } else { "" }), p.dim)
        }
        _ if toast.link.is_some() => (Icon::Link, if toast.link_copied { "Uploaded · link copied" } else { "Uploaded" }.to_string(), p.dim),
        _ if toast.uploading => (Icon::Upload, "Uploading…".to_string(), p.dim),
        (None, true, Some(_)) => (Icon::Check, "Copied · Saved".to_string(), p.dim),
        (None, true, None) => (Icon::Check, "Copied".to_string(), p.dim),
        (None, false, Some(_)) => (Icon::Check, "Saved".to_string(), p.dim),
        (None, false, None) => (Icon::Image, format!("{} × {}", toast.capture.bitmap.width(), toast.capture.bitmap.height()), p.dim),
    };
    ui.painter().text(pos2(foot.min.x + PAD + 3.0, y), Align2::LEFT_CENTER, theme::icon(icon), theme::ui(13.0), if toast.error.is_some() { p.danger } else { p.ok });
    ui.painter().text(pos2(foot.min.x + PAD + 23.0, y), Align2::LEFT_CENTER, text, theme::ui(12.0), ink);

    let size = 26.0;
    let mut x = foot.max.x - PAD - size + 2.0;
    if footer_button(ui, ERect::from_min_size(pos2(x, y - size / 2.0), vec2(size, size)), Icon::X, "Dismiss", &p) {
        action = Some(Action::Close);
    }
    x -= size + 2.0;
    if toast.saved.is_some() && footer_button(ui, ERect::from_min_size(pos2(x, y - size / 2.0), vec2(size, size)), Icon::FolderOpen, "Show in folder", &p) {
        action = Some(Action::Reveal);
    }
    if toast.video.is_none() {
        x -= size + 2.0;
        if footer_button(ui, ERect::from_min_size(pos2(x, y - size / 2.0), vec2(size, size)), Icon::Pin, "Pin to screen", &p) {
            action = Some(Action::Pin);
        }
    }

    toast.hovered = ui.rect_contains_pointer(full);
    action
}
