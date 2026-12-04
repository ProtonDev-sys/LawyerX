//! ShareX's screen recording window (ShareX.ScreenCaptureLib/Presentation/ScreenRecording/
//! ScreenRecordWindow): the dashed frame around the recorded area and the toolbar with the
//! timer, Start/Stop, Pause/Resume, Restart and Abort (with its optional confirmation).
//! Spec: docs/port/capture-windows-spec.md section 1.
//!
//! LawyerX keeps the frame and the toolbar as separate small windows (each excluded from
//! capture and never taking focus), so the recorded area is never covered.

use crate::sx::Sx;
use crate::theme;
use egui::{pos2, vec2, Align2, Color32, CornerRadius, Rect as ERect, Sense, Stroke, StrokeKind};
use std::time::Duration;

/// Toolbar height [dip].
pub const HEIGHT: f32 = 42.0;
/// Goldenrod: waiting, starting and paused.
pub const GOLDENROD: Color32 = Color32::from_rgb(0xDA, 0xA5, 0x20);
/// Red: recording.
pub const RED: Color32 = Color32::from_rgb(0xFF, 0x00, 0x00);

/// SRW.cs:55-60, 143-147: timer 112 + four buttons + three 1-dip gaps + the border.
pub fn width(show_timer: bool, labels: bool, confirm: bool) -> f32 {
    if confirm {
        return 461.0;
    }
    let button = if labels { 86.0 } else { 40.0 };
    (if show_timer { 112.0 } else { 0.0 }) + 4.0 * button + 3.0 + 2.0
}

/// ScreenRecordingStatus.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Status {
    /// Counting down the start delay.
    Waiting,
    /// The recorder is starting.
    Working,
    Recording,
    Paused,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Action {
    StartStop,
    PauseResume,
    Restart,
    /// The Abort button: asks first when that is set.
    RequestAbort,
    CancelAbort,
    ConfirmAbort,
}

pub struct View {
    pub status: Status,
    /// The countdown, the time recorded, or what is left of a fixed duration.
    pub timer: Duration,
    pub show_timer: bool,
    pub labels: bool,
    /// The "Abort this recording?" strip is showing.
    pub confirm: bool,
    pub dark: bool,
}

impl View {
    /// The frame and status dot colour (Red only while recording).
    pub fn accent(&self) -> Color32 {
        if self.status == Status::Recording {
            RED
        } else {
            GOLDENROD
        }
    }
}

/// `mm:ss:ff` (minutes wrap after 59, hundredths).
pub fn format_timer(d: Duration) -> String {
    let cs = d.as_millis() / 10;
    format!("{:02}:{:02}:{:02}", (cs / 6000) % 60, (cs / 100) % 60, cs % 100)
}

/// One toolbar button (`recorder-action`).
#[allow(clippy::too_many_arguments)]
fn button(ui: &mut egui::Ui, sx: &Sx, r: ERect, radius: CornerRadius, icon: Option<&str>, label: &str, show_label: bool, enabled: bool, id: &str) -> bool {
    let resp = ui.interact(r, ui.scope_id().with(("srw", id)), if enabled { Sense::click() } else { Sense::hover() });
    let p = ui.painter();
    let a = if enabled { 1.0 } else { 0.35 };
    p.rect_filled(r, radius, (if enabled && resp.hovered() { sx.control_hover } else { sx.control }).gamma_multiply(a));
    let font = theme::ui(13.0);
    let tw = if show_label { p.layout_no_wrap(label.to_string(), font.clone(), Color32::WHITE).size().x } else { 0.0 };
    let iw = if icon.is_some() { 15.0 } else { 0.0 };
    let gap = if icon.is_some() && show_label { 7.0 } else { 0.0 };
    let mut x = r.center().x - (iw + gap + tw) / 2.0;
    if let Some(i) = icon {
        crate::icons::modern(p, i, ERect::from_min_size(pos2(x, r.center().y - 7.5), vec2(15.0, 15.0)), 15.0, sx.accent_icon.gamma_multiply(a));
        x += iw + gap;
    }
    if show_label {
        p.text(pos2(x, r.center().y), Align2::LEFT_CENTER, label, font, sx.text.gamma_multiply(a));
    }
    let clicked = resp.clicked();
    // Tooltips only when the labels are off.
    if !show_label && icon.is_some() {
        resp.on_hover_text(label);
    }
    clicked
}

pub fn ui(ui: &mut egui::Ui, view: &View) -> Option<Action> {
    let sx = Sx::of(view.dark);
    let full = ui.max_rect();
    let p = ui.painter().clone();
    p.rect_filled(full, CornerRadius::same(8), sx.bg_toolbar);
    let inner = full.shrink(1.0);
    let h = 40.0;
    let y = inner.min.y;
    let mut action = None;
    if view.confirm {
        // SRW.axaml:188-205: the question, Cancel and Abort.
        let abort = ERect::from_min_size(pos2(inner.max.x - 86.0, y), vec2(86.0, h));
        let cancel = ERect::from_min_size(pos2(abort.min.x - 1.0 - 86.0, y), vec2(86.0, h));
        p.text(pos2(inner.min.x + 10.0, inner.center().y), Align2::LEFT_CENTER, "Abort this recording?", theme::semibold(13.0), sx.text);
        if button(ui, &sx, cancel, CornerRadius::ZERO, None, "Cancel", true, true, "cancel") {
            action = Some(Action::CancelAbort);
        }
        if button(ui, &sx, abort, CornerRadius { nw: 0, sw: 0, ne: 7, se: 7 }, None, "Abort", true, true, "abort-yes") {
            action = Some(Action::ConfirmAbort);
        }
    } else {
        let mut x = inner.min.x;
        if view.show_timer {
            let t = ERect::from_min_size(pos2(x, y), vec2(112.0, h));
            p.rect_filled(t, CornerRadius { nw: 7, sw: 7, ne: 0, se: 0 }, sx.bg_panel);
            let text = format_timer(view.timer);
            let tw = p.layout_no_wrap(text.clone(), theme::mono(14.0), Color32::WHITE).size().x;
            let x0 = t.center().x - (8.0 + 9.0 + tw) / 2.0;
            p.circle_filled(pos2(x0 + 4.0, t.center().y), 4.0, view.accent());
            p.text(pos2(x0 + 8.0 + 9.0, t.center().y), Align2::LEFT_CENTER, text, theme::mono(14.0), sx.text_secondary);
            x = t.max.x + 1.0;
        }
        let bw = if view.labels { 86.0 } else { 40.0 };
        let (start_icon, start) = match view.status {
            Status::Waiting => ("circle-play", "Start"),
            _ => ("stop", "Stop"),
        };
        let (pause_icon, pause) = match view.status {
            Status::Recording => ("pause", "Pause"),
            Status::Working => ("pause", "Pause"),
            _ => ("play", "Resume"),
        };
        let can_restart = matches!(view.status, Status::Recording | Status::Paused);
        let items: [(&str, &str, bool, Action, CornerRadius); 4] = [
            (start_icon, start, true, Action::StartStop, CornerRadius { nw: 7, sw: 7, ne: 0, se: 0 }),
            (pause_icon, pause, view.status != Status::Working, Action::PauseResume, CornerRadius::ZERO),
            ("reset", "Restart", can_restart, Action::Restart, CornerRadius::ZERO),
            ("close", "Abort", true, Action::RequestAbort, CornerRadius { nw: 0, sw: 0, ne: 7, se: 7 }),
        ];
        for (k, (icon, label, enabled, act, radius)) in items.into_iter().enumerate() {
            let r = ERect::from_min_size(pos2(x, y), vec2(bw, h));
            if button(ui, &sx, r, radius, Some(icon), label, view.labels, enabled, &format!("b{k}")) {
                action = Some(act);
            }
            x = r.max.x + 1.0;
        }
    }
    p.rect_stroke(full, CornerRadius::same(8), Stroke::new(1.0, sx.border), StrokeKind::Inside);
    action
}

/// One side of the recording frame (RecordingRegionBorder): 1 px, dashes 5 on / 5 off, dark
/// at phase 0 and the accent at phase 5, counted from the frame's top-left corner.
/// `strip` and `origin` are in desktop pixels.
pub fn paint_frame(ui: &egui::Ui, strip: lx_core::Rect, origin: lx_core::Point, accent: Color32) {
    let ppp = ui.ctx().pixels_per_point();
    let p = ui.painter();
    let dark = Color32::from_rgba_unmultiplied(20, 20, 20, 220);
    let full = ui.max_rect();
    p.rect_filled(full, 0.0, dark);
    let horizontal = strip.w >= strip.h;
    let (start, len, base) = if horizontal { (strip.x, strip.w, origin.x) } else { (strip.y, strip.h, origin.y) };
    let mut i = 0;
    while i < len {
        let phase = (start + i - base).rem_euclid(10);
        let run = (10 - phase).min(len - i);
        if phase >= 5 {
            let a = i as f32 / ppp;
            let b = (i + run) as f32 / ppp;
            let r = if horizontal { ERect::from_min_max(pos2(full.min.x + a, full.min.y), pos2(full.min.x + b, full.max.y)) } else { ERect::from_min_max(pos2(full.min.x, full.min.y + a), pos2(full.max.x, full.min.y + b)) };
            p.rect_filled(r, 0.0, accent);
        } else {
            // Up to the accent part of this period.
            let skip = (5 - phase).min(len - i);
            i += skip;
            continue;
        }
        i += run;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn timer_reads_minutes_seconds_hundredths() {
        assert_eq!(format_timer(Duration::from_millis(0)), "00:00:00");
        assert_eq!(format_timer(Duration::from_millis(75_430)), "01:15:43");
        assert_eq!(format_timer(Duration::from_secs(3725)), "02:05:00");
    }

    #[test]
    fn toolbar_widths_as_sharex() {
        assert_eq!(width(true, false, false), 277.0);
        assert_eq!(width(true, true, false), 461.0);
        assert_eq!(width(false, true, false), 349.0);
        assert_eq!(width(false, false, false), 165.0);
        assert_eq!(width(false, false, true), 461.0);
    }

    #[test]
    fn every_bar_icon_exists() {
        for k in ["circle-play", "stop", "pause", "play", "reset", "close"] {
            assert!(crate::icons::modern_exists(k), "{k}");
        }
    }
}
