//! What ShareX's Video trimmer and Animated GIF trimmer share: the filmstrip timeline with its
//! selection handles and playhead (VideoTrimmerTimeline / AnimatedGifTrimmerTimeline), the time
//! format, and the accent's halo colours. Spec: docs/port/video-tools-spec.md 5.3.

use crate::sx::Sx;
use egui::{pos2, vec2, Color32, CornerRadius, Pos2, Rect as ERect, Sense, Stroke, StrokeKind};

pub const INSET: f32 = 14.0;
pub const TRACK_TOP: f32 = 12.0;
pub const TRACK_H: f32 = 48.0;

/// VideoTrimmerViewModel.FormatTime: `hh:mm:ss.fff`.
pub fn format_time(seconds: f64) -> String {
    let ms_total = (seconds.max(0.0) * 1000.0).floor() as u64;
    let (h, rest) = (ms_total / 3_600_000, ms_total % 3_600_000);
    format!("{:02}:{:02}:{:02}.{:03}", h, rest / 60_000, rest % 60_000 / 1000, rest % 1000)
}

/// VideoTrimmerViewModel.TryParseTime: `h:m:s.fff`, minutes 0..59, seconds 0..<60.
pub fn parse_time(text: &str) -> Option<f64> {
    let parts: Vec<&str> = text.trim().split(':').collect();
    if parts.len() != 3 || parts.iter().take(2).any(|p| p.is_empty() || !p.bytes().all(|c| c.is_ascii_digit())) {
        return None;
    }
    let h: u64 = parts[0].parse().ok()?;
    let m: u64 = parts[1].parse().ok()?;
    let s = parts[2];
    if s.is_empty() || !s.bytes().all(|c| c.is_ascii_digit() || c == b'.') || s.matches('.').count() > 1 {
        return None;
    }
    let sec: f64 = s.parse().ok()?;
    if m > 59 || !(0.0..60.0).contains(&sec) {
        return None;
    }
    let v = h as f64 * 3600.0 + m as f64 * 60.0 + sec;
    v.is_finite().then_some(v)
}

fn luminance(c: Color32) -> f64 {
    let lin = |v: u8| {
        let s = v as f64 / 255.0;
        if s <= 0.03928 {
            s / 12.92
        } else {
            ((s + 0.055) / 1.055).powf(2.4)
        }
    };
    0.2126 * lin(c.r()) + 0.7152 * lin(c.g()) + 0.0722 * lin(c.b())
}

fn contrast(a: Color32, b: Color32) -> f64 {
    let (la, lb) = (luminance(a), luminance(b));
    (la.max(lb) + 0.05) / (la.min(lb) + 0.05)
}

/// AccentPalette.GetHaloColor: black or white, whichever stands out more against the accent.
pub fn halo(accent: Color32) -> Color32 {
    if contrast(accent, Color32::BLACK) >= contrast(accent, Color32::WHITE) {
        Color32::BLACK
    } else {
        Color32::WHITE
    }
}

/// AccentPalette.GetTextColorOn: #FFFFFF or #111111 on the accent.
pub fn text_on(accent: Color32) -> Color32 {
    let (light, dark) = (Color32::WHITE, Color32::from_rgb(0x11, 0x11, 0x11));
    if contrast(light, accent) >= contrast(dark, accent) {
        light
    } else {
        dark
    }
}

/// What a press or drag on the timeline asks for.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum TimelineAct {
    Start(f64),
    End(f64),
    Seek(f64),
}

/// The timeline's drag (which handle) between frames.
#[derive(Clone, Copy, Default, PartialEq)]
pub struct Drag(u8);

/// A thumbnail on the filmstrip: its texture and where it goes (a cell index for GIFs, the
/// time for videos).
pub struct Thumb<'a> {
    pub texture: &'a egui::TextureHandle,
    pub at: ThumbAt,
}

#[derive(Clone, Copy)]
pub enum ThumbAt {
    Cell(usize),
    Time(f64),
}

/// Draws the 72 px timeline in `r` and returns what the pointer asked for. `enabled` is the
/// view model's CanEdit; `loaded` whether there is a video or GIF.
#[allow(clippy::too_many_arguments)]
pub fn timeline(ui: &mut egui::Ui, sx: &Sx, r: ERect, id: &str, drag: &mut Drag, duration: f64, start: f64, end: f64, position: f64, thumbs: &[Thumb], loaded: bool, enabled: bool) -> (egui::Response, Option<TimelineAct>) {
    let resp = ui.interact(r, ui.scope_id().with(("timeline", id)), if enabled { Sense::click_and_drag() } else { Sense::hover() });
    let tw = (r.width() - INSET * 2.0).max(1.0);
    let x_of = |v: f64| r.min.x + INSET + (v / duration.max(0.001)) as f32 * tw;
    let p = ui.painter().clone();
    let track = ERect::from_min_size(pos2(r.min.x + INSET, r.min.y + TRACK_TOP), vec2(tw, TRACK_H));
    p.rect_filled(track, CornerRadius::same(4), sx.control);
    let mut act = None;
    if loaded {
        let clip = p.with_clip_rect(track.intersect(p.clip_rect()));
        let cell = tw / 12.0;
        for t in thumbs {
            let size = t.texture.resolution_vec2();
            let crop_w = size.x.min(size.y * cell / TRACK_H);
            let crop_h = size.y.min(size.x * TRACK_H / cell);
            let uv = ERect::from_min_size(pos2((size.x - crop_w) / 2.0 / size.x, (size.y - crop_h) / 2.0 / size.y), vec2(crop_w / size.x, crop_h / size.y));
            let x = match t.at {
                ThumbAt::Cell(i) => track.min.x + i as f32 * cell,
                ThumbAt::Time(v) => x_of(v),
            };
            clip.image(t.texture.id(), ERect::from_min_size(pos2(x, track.min.y), vec2(cell, TRACK_H)), uv, Color32::WHITE);
        }
        let shade = Color32::from_black_alpha(180);
        clip.rect_filled(ERect::from_min_max(track.min, pos2(x_of(start), track.max.y)), 0.0, shade);
        clip.rect_filled(ERect::from_min_max(pos2(x_of(end), track.min.y), pos2(x_of(duration), track.max.y)), 0.0, shade);
        let (halo_c, grip) = (halo(sx.accent), text_on(sx.accent));
        let (l, rr) = (x_of(start), x_of(end));
        let frame = ERect::from_min_max(pos2(l, track.min.y - 1.0), pos2(rr, track.max.y + 1.0));
        p.rect_stroke(frame, CornerRadius::same(4), Stroke::new(4.0, halo_c), StrokeKind::Middle);
        p.rect_stroke(frame, CornerRadius::same(4), Stroke::new(2.0, sx.accent), StrokeKind::Middle);
        for x in [l, rr] {
            let h = ERect::from_min_size(pos2(x - 5.0, track.min.y - 3.0), vec2(10.0, TRACK_H + 6.0));
            p.rect_filled(h, CornerRadius::same(3), sx.accent);
            p.rect_stroke(h, CornerRadius::same(3), Stroke::new(1.0, halo_c), StrokeKind::Middle);
            p.line_segment([pos2(x, track.min.y + 16.0), pos2(x, track.max.y - 16.0)], Stroke::new(2.0, grip));
        }
        let x = x_of(position);
        p.line_segment([pos2(x, r.min.y + 4.0), pos2(x, track.max.y + 8.0)], Stroke::new(4.0, Color32::BLACK));
        p.line_segment([pos2(x, r.min.y + 4.0), pos2(x, track.max.y + 8.0)], Stroke::new(2.0, Color32::WHITE));
        p.circle_filled(pos2(x, r.min.y + 5.0), 4.0, Color32::WHITE);

        if enabled {
            let value = |pt: Pos2| (((pt.x - r.min.x - INSET) / tw).clamp(0.0, 1.0) as f64) * duration;
            if resp.is_pointer_button_down_on() && *drag == Drag(0) {
                if let Some(pt) = resp.interact_pointer_pos() {
                    resp.request_focus();
                    let (ds, de) = ((pt.x - l).abs(), (pt.x - rr).abs());
                    let on_track = pt.y >= track.min.y - 3.0 && pt.y <= track.max.y + 3.0;
                    *drag = if on_track && ds.min(de) <= 12.0 { if ds < de { Drag(1) } else { Drag(2) } } else { Drag(3) };
                }
            }
            if *drag != Drag(0) {
                if let Some(pt) = resp.interact_pointer_pos().or_else(|| ui.input(|i| i.pointer.latest_pos())) {
                    let v = value(pt);
                    act = Some(match *drag {
                        Drag(1) => TimelineAct::Start(v),
                        Drag(2) => TimelineAct::End(v),
                        _ => TimelineAct::Seek(v),
                    });
                }
                if !ui.input(|i| i.pointer.primary_down()) {
                    *drag = Drag(0);
                }
            }
        }
    }
    if !ui.input(|i| i.pointer.primary_down()) {
        *drag = Drag(0);
    }
    (resp, act)
}

/// The start or end time box: shows `value` and gives back the typed text on Enter or when it
/// loses focus (OnStartTimeLostFocus / OnStartTimeKeyDown).
pub fn time_box(ui: &mut egui::Ui, sx: &Sx, r: ERect, id: &str, value: f64, text: &mut Option<String>, enabled: bool) -> Option<String> {
    let mut s = text.clone().unwrap_or_else(|| format_time(value));
    let resp = crate::vtkit::text_box(ui, sx, r, id, &mut s, "", enabled, true);
    if resp.has_focus() || resp.changed() {
        *text = Some(s.clone());
    }
    let enter = resp.has_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter));
    if resp.lost_focus() || enter {
        *text = None;
        return Some(s);
    }
    if !resp.has_focus() && !resp.lost_focus() {
        *text = None;
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn times_format_and_parse_as_sharex() {
        assert_eq!(format_time(3725.5), "01:02:05.500");
        assert_eq!(format_time(-1.0), "00:00:00.000");
        assert_eq!(parse_time("00:01:02.250"), Some(62.25));
        assert_eq!(parse_time(" 1:2:3 "), Some(3723.0));
        assert_eq!(parse_time("00:60:00"), None);
        assert_eq!(parse_time("00:00:60"), None);
        assert_eq!(parse_time("1:2"), None);
        assert_eq!(parse_time("-1:00:00"), None);
    }

    #[test]
    fn halo_follows_contrast() {
        assert_eq!(halo(Color32::from_rgb(0x09, 0xAA, 0xFF)), Color32::BLACK);
        assert_eq!(halo(Color32::from_rgb(0x20, 0x20, 0x80)), Color32::WHITE);
        assert_eq!(text_on(Color32::from_rgb(0x09, 0xAA, 0xFF)), Color32::from_rgb(0x11, 0x11, 0x11));
    }
}
