//! The control bar shown while recording: elapsed time, pause, stop.
//!
//! It floats next to the recorded area, never takes keyboard focus, and is excluded
//! from capture, so it can sit inside the recorded area without appearing in the video.

use crate::theme::{self, Palette};
use egui::{pos2, vec2, Align2, CornerRadius, Rect as ERect, Sense, Stroke, StrokeKind};
use std::time::Duration;

pub const WIDTH: f32 = 216.0;
pub const HEIGHT: f32 = 40.0;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Action {
    TogglePause,
    Stop,
}

pub struct View {
    pub elapsed: Duration,
    pub paused: bool,
    /// Still setting up the encoder; nothing is being written yet.
    pub starting: bool,
    pub gif: bool,
    /// Seconds since the bar appeared, for the pulse of the recording dot.
    pub clock: f64,
    /// "Show recording timer".
    pub show_timer: bool,
}

pub fn format_elapsed(d: Duration) -> String {
    let s = d.as_secs();
    if s >= 3600 {
        format!("{}:{:02}:{:02}", s / 3600, (s / 60) % 60, s % 60)
    } else {
        format!("{}:{:02}", s / 60, s % 60)
    }
}

fn button(ui: &mut egui::Ui, rect: ERect, icon: &'static str, tip: &str, p: &Palette) -> bool {
    let resp = ui.interact(rect, ui.scope_id().with(("recbar", rect.min.x as i32)), Sense::click());
    if resp.hovered() {
        ui.painter().rect_filled(rect, CornerRadius::same(theme::RADIUS), p.bg3);
    }
    crate::icons::paint(ui.painter(), icon, rect, 16.0, false);
    let clicked = resp.clicked();
    resp.on_hover_text(tip);
    clicked
}

pub fn ui(ui: &mut egui::Ui, view: &View) -> Option<Action> {
    // The bar is always dark: it sits over arbitrary content and must stay readable.
    let p = Palette::dark();
    let full = ui.max_rect();
    ui.painter().rect_filled(full, 0.0, p.bg1);
    ui.painter().rect_stroke(full, 0.0, Stroke::new(1.0, p.line_strong), StrokeKind::Inside);
    let y = full.center().y;

    // Status dot: red and pulsing while recording, a pause glyph when paused.
    let dot = pos2(full.min.x + 18.0, y);
    if view.paused {
        crate::icons::paint(ui.painter(), "pause", ERect::from_center_size(dot, vec2(16.0, 16.0)), 14.0, true);
    } else if view.starting {
        ui.painter().circle_stroke(dot, 5.0, Stroke::new(1.5, p.dim));
    } else {
        let pulse = 0.65 + 0.35 * ((view.clock * std::f64::consts::PI).sin().abs() as f32);
        ui.painter().circle_filled(dot, 5.5, p.danger.gamma_multiply(pulse));
    }
    let time = if view.starting { "Starting…".to_string() } else if view.show_timer { format_elapsed(view.elapsed) } else { "Recording".to_string() };
    let font = if view.starting { theme::ui(12.5) } else { theme::mono(13.0) };
    ui.painter().text(pos2(full.min.x + 32.0, y), Align2::LEFT_CENTER, time, font, if view.paused { p.dim } else { p.text });
    let kind = if view.gif { "GIF" } else { "Video" };
    let kg = ui.painter().layout_no_wrap(kind.to_string(), theme::semibold(10.5), p.dim);
    let badge = ERect::from_min_size(pos2(full.min.x + 100.0, y - 9.0), vec2(kg.size().x + 12.0, 18.0));
    ui.painter().rect_filled(badge, CornerRadius::same(4), p.bg3);
    ui.painter().galley(pos2(badge.min.x + 6.0, y - kg.size().y / 2.0), kg, p.dim);

    let size = 28.0;
    let mut action = None;
    let stop = ERect::from_min_size(pos2(full.max.x - 6.0 - size, y - size / 2.0), vec2(size, size));
    if button(ui, stop, "stop", "Stop and save   (press the record shortcut again)", &p) {
        action = Some(Action::Stop);
    }
    let pause = ERect::from_min_size(pos2(stop.min.x - 2.0 - size, y - size / 2.0), vec2(size, size));
    let (icon, tip) = if view.paused { ("play", "Resume") } else { ("pause", "Pause") };
    if !view.starting && button(ui, pause, icon, tip, &p) {
        action = Some(Action::TogglePause);
    }
    action
}

#[cfg(test)]
mod tests {
    use super::format_elapsed;
    use std::time::Duration;

    #[test]
    fn elapsed_time_reads_like_a_clock() {
        assert_eq!(format_elapsed(Duration::from_millis(900)), "0:00");
        assert_eq!(format_elapsed(Duration::from_secs(75)), "1:15");
        assert_eq!(format_elapsed(Duration::from_secs(3725)), "1:02:05");
    }
}
