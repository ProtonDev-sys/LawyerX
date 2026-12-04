//! ShareX's Auto capture window (ShareX/Presentation/AutoCapture/AutoCaptureWindow): the
//! region (custom or full screen), repeat time, minimise-to-tray and wait-for-tasks options,
//! Start/Stop, and the status bar with the time left and the count.
//! Spec: docs/port/capture-windows-spec.md section 2.

use crate::sx::Sx;
use crate::theme;
use egui::{pos2, vec2, Align2, Color32, CornerRadius, Rect as ERect, Sense, Stroke, StrokeKind};
use lx_core::Rect;
use std::time::Duration;

#[derive(Clone, Debug, PartialEq)]
pub enum AutoRequest {
    Start,
    Stop,
    SelectRegion,
    /// Settings changed (written to ApplicationConfig).
    Save,
}

/// What the running timer looks like now.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Running {
    pub delay: Duration,
    /// Time left until the next capture.
    pub left: Duration,
}

#[derive(Default)]
pub struct AutoCaptureWin {
    pub requests: Vec<AutoRequest>,
    fullscreen: bool,
    /// The custom region while Fullscreen is chosen.
    remembered: Option<String>,
    /// A change not yet written to disk (saved once the pointer is up).
    dirty: bool,
}

/// `X: {0}, Y: {1}, Width: {2}, Height: {3}`, or `No region selected`.
pub fn region_text(r: Rect) -> String {
    if r.w <= 0 || r.h <= 0 {
        "No region selected".into()
    } else {
        format!("X: {}, Y: {}, Width: {}, Height: {}", r.x, r.y, r.w, r.h)
    }
}

/// ACW.cs:190-207: `Time left: {0} s ({1}%) — Total: {2}`, and the bar's percent.
pub fn status_text(r: Running, total: u64) -> (String, u32) {
    let delay = r.delay.as_secs_f64().max(0.001);
    let left = r.left.as_secs_f64().min(delay);
    let percent = (100.0 - left / delay * 100.0).clamp(0.0, 100.0) as u32;
    (format!("Time left: {left:.1} s ({percent}%) — Total: {total}"), percent)
}

impl AutoCaptureWin {
    pub fn show(&mut self, ui: &mut egui::Ui, s: &mut crate::settings::Settings, running: Option<Running>, total: u64, desktop: Rect, dark: bool) {
        let sx = Sx::of(dark);
        let full = ui.max_rect();
        let p = ui.painter().clone();
        p.rect_filled(full, 0.0, sx.bg_main);
        let status_h = 8.0 + 20.0 + 6.0 + 4.0 + 8.0;
        let content = ERect::from_min_max(full.min + vec2(14.0, 14.0), pos2(full.max.x - 14.0, full.max.y - status_h - 14.0));
        let region = crate::tasksettings::parse_rect(s.app_doc().str("AutoCaptureRegion"));
        let mut changed = false;
        let mut c = ui.new_child(egui::UiBuilder::new().max_rect(content).layout(egui::Layout::top_down(egui::Align::Min)));
        c.spacing_mut().item_spacing.y = 12.0;
        let w = content.width();
        let panel = |c: &mut egui::Ui, h: f32| -> ERect {
            let (r, _) = c.allocate_exact_size(vec2(w, h), Sense::hover());
            c.painter().rect_filled(r, CornerRadius::same(4), sx.bg_panel);
            c.painter().rect_stroke(r, CornerRadius::same(4), Stroke::new(1.0, sx.border), StrokeKind::Inside);
            r
        };
        // Panel 1: the region.
        let r1 = panel(&mut c, 14.0 + 24.0 + 10.0 + 40.0 + 14.0);
        let inner = r1.shrink(14.0);
        let half = (inner.width() - 8.0) / 2.0;
        for (k, label) in ["Custom region", "Fullscreen"].into_iter().enumerate() {
            let rr = ERect::from_min_size(pos2(inner.min.x + k as f32 * (half + 8.0), inner.min.y), vec2(half, 24.0));
            let resp = ui.interact(rr, ui.scope_id().with(("ac-radio", k)), Sense::click());
            let on = self.fullscreen == (k == 1);
            let dot = pos2(rr.min.x + 10.0, rr.center().y);
            if on {
                p.circle_filled(dot, 10.0, sx.accent);
                p.circle_filled(dot, 4.0, sx.on_accent);
            } else {
                p.circle_stroke(dot, 9.5, Stroke::new(1.0, if resp.hovered() { sx.accent_border } else { sx.text_secondary }));
            }
            p.text(pos2(rr.min.x + 28.0, rr.center().y), Align2::LEFT_CENTER, label, theme::ui(13.0), sx.text);
            if resp.clicked() && !on {
                let d = s.app_mut();
                if k == 1 {
                    // Fullscreen: the region becomes the virtual screen; the custom one is kept.
                    self.remembered = Some(d.str("AutoCaptureRegion").to_string());
                    d.set("AutoCaptureRegion", crate::tasksettings::rect_text(desktop));
                } else if let Some(old) = self.remembered.take() {
                    d.set("AutoCaptureRegion", old);
                }
                self.fullscreen = k == 1;
                changed = true;
            }
        }
        let row = inner.min.y + 24.0 + 10.0;
        let btn_label = "Select region...";
        let bw = 10.0 + 16.0 + 7.0 + p.layout_no_wrap(btn_label.into(), theme::ui(13.0), Color32::WHITE).size().x + 10.0;
        let boxr = ERect::from_min_max(pos2(inner.min.x, row), pos2(inner.max.x - bw - 8.0, row + 40.0));
        p.rect_filled(boxr, CornerRadius::same(4), sx.control);
        p.rect_stroke(boxr, CornerRadius::same(4), Stroke::new(1.0, sx.border), StrokeKind::Inside);
        let text = region_text(crate::tasksettings::parse_rect(s.app_doc().str("AutoCaptureRegion")));
        p.text(pos2(boxr.min.x + 9.0, boxr.center().y), Align2::LEFT_CENTER, crate::mainwin::truncate(&p, &text, theme::ui(13.0), boxr.width() - 18.0), theme::ui(13.0), sx.text_secondary);
        let br = ERect::from_min_size(pos2(inner.max.x - bw, row), vec2(bw, 40.0));
        let en = !self.fullscreen;
        let resp = ui.interact(br, ui.scope_id().with("ac-select"), if en { Sense::click() } else { Sense::hover() });
        let a = if en { 1.0 } else { 0.35 };
        p.rect_filled(br, CornerRadius::same(4), (if en && resp.hovered() { sx.control_hover } else { sx.control }).gamma_multiply(a));
        p.rect_stroke(br, CornerRadius::same(4), Stroke::new(1.0, sx.control_border), StrokeKind::Inside);
        crate::icons::modern(&p, "region", ERect::from_min_size(pos2(br.min.x + 10.0, br.center().y - 8.0), vec2(16.0, 16.0)), 16.0, sx.text.gamma_multiply(a));
        p.text(pos2(br.min.x + 10.0 + 16.0 + 7.0, br.center().y), Align2::LEFT_CENTER, btn_label, theme::ui(13.0), sx.text.gamma_multiply(a));
        if resp.clicked() {
            self.requests.push(AutoRequest::SelectRegion);
        }

        // Panel 2: timing.
        let r2 = panel(&mut c, 14.0 + 32.0 + 12.0 + 24.0 + 8.0 + 24.0 + 14.0);
        let inner = r2.shrink(14.0);
        let mut rc = ui.new_child(egui::UiBuilder::new().max_rect(ERect::from_min_size(inner.min, vec2(inner.width(), 32.0))).layout(egui::Layout::left_to_right(egui::Align::Center)));
        rc.spacing_mut().item_spacing.x = 8.0;
        rc.label(egui::RichText::new("Repeat time:").font(theme::ui(13.0)).color(sx.text_secondary));
        let mut secs = s.app_doc().num("AutoCaptureRepeatTime");
        if crate::settingsui::number_box(&mut rc, &sx, &mut secs, 1.0, 86400.0, 0.1, 1, true) {
            s.app_mut().set("AutoCaptureRepeatTime", (secs * 10.0).round() / 10.0);
            changed = true;
        }
        rc.label(egui::RichText::new("seconds").font(theme::ui(13.0)).color(sx.text_secondary));
        let mut cc = ui.new_child(egui::UiBuilder::new().max_rect(ERect::from_min_max(pos2(inner.min.x, inner.min.y + 32.0 + 12.0), inner.max)).layout(egui::Layout::top_down(egui::Align::Min)));
        cc.spacing_mut().item_spacing.y = 8.0;
        for (label, key) in [("Automatically minimize to tray", "AutoCaptureMinimizeToTray"), ("Wait until tasks complete", "AutoCaptureWaitUpload")] {
            let mut v = s.app_doc().bool(key);
            if crate::settingsui::check_box_response(&mut cc, &sx, label, &mut v, true).clicked() {
                s.app_mut().set(key, v);
                changed = true;
            }
        }

        // Start / Stop, 240 x 42, centred.
        let (er, _) = c.allocate_exact_size(vec2(w, 42.0), Sense::hover());
        let exec = ERect::from_center_size(er.center(), vec2(240.0, 42.0));
        let can = region.w > 0 && region.h > 0;
        let resp = ui.interact(exec, ui.scope_id().with("ac-exec"), if can { Sense::click() } else { Sense::hover() });
        let a = if can { 1.0 } else { 0.35 };
        // A plain button (no class in ACW.axaml:90-102).
        p.rect_filled(exec, CornerRadius::same(4), (if can && resp.hovered() { sx.control_hover } else { sx.control }).gamma_multiply(a));
        p.rect_stroke(exec, CornerRadius::same(4), Stroke::new(1.0, sx.control_border.gamma_multiply(a)), StrokeKind::Inside);
        let (icon, label) = if running.is_some() { ("stop", "Stop") } else { ("play", "Start") };
        let lw = p.layout_no_wrap(label.into(), theme::semibold(13.0), Color32::WHITE).size().x;
        let x0 = exec.center().x - (16.0 + 8.0 + lw) / 2.0;
        crate::icons::modern(&p, icon, ERect::from_min_size(pos2(x0, exec.center().y - 8.0), vec2(16.0, 16.0)), 16.0, sx.text.gamma_multiply(a));
        p.text(pos2(x0 + 24.0, exec.center().y), Align2::LEFT_CENTER, label, theme::semibold(13.0), sx.text.gamma_multiply(a));
        if resp.clicked() {
            self.requests.push(if running.is_some() { AutoRequest::Stop } else { AutoRequest::Start });
        }

        // Status bar.
        let bar = ERect::from_min_max(pos2(full.min.x, full.max.y - status_h), full.max);
        p.rect_filled(bar, 0.0, sx.bg_panel);
        p.hline(bar.x_range(), bar.min.y, Stroke::new(1.0, sx.border));
        let (text, percent, icon_ink, icon) = match running {
            Some(r) => {
                let (t, pc) = status_text(r, total);
                (t, pc, Color32::from_rgb(0x1E, 0x90, 0xFF), "timer")
            }
            None => ("Ready".to_string(), 0, if total > 0 { Color32::from_rgb(0x80, 0x80, 0x80) } else { sx.text_secondary }, "timer"),
        };
        let line = bar.min.y + 8.0 + 10.0;
        crate::icons::modern(&p, icon, ERect::from_min_size(pos2(bar.min.x + 12.0, line - 8.0), vec2(16.0, 16.0)), 16.0, icon_ink);
        p.text(pos2(bar.min.x + 12.0 + 16.0 + 7.0, line), Align2::LEFT_CENTER, text, theme::ui(13.0), sx.text_secondary);
        let track = ERect::from_min_size(pos2(bar.min.x + 12.0, line + 10.0 + 6.0), vec2(bar.width() - 24.0, 4.0));
        p.rect_filled(track, CornerRadius::same(2), sx.control);
        p.rect_filled(ERect::from_min_size(track.min, vec2(track.width() * percent as f32 / 100.0, 4.0)), CornerRadius::same(2), sx.accent);
        if running.is_some() {
            ui.ctx().request_repaint_after(Duration::from_millis(250));
        }
        if changed {
            self.dirty = true;
        }
        if self.dirty && !ui.input(|i| i.pointer.any_down()) {
            self.dirty = false;
            self.requests.push(AutoRequest::Save);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn texts_as_sharex() {
        assert_eq!(region_text(Rect::new(0, 0, 0, 0)), "No region selected");
        assert_eq!(region_text(Rect::new(10, 20, 300, 200)), "X: 10, Y: 20, Width: 300, Height: 200");
        let (t, p) = status_text(Running { delay: Duration::from_secs(60), left: Duration::from_secs(15) }, 3);
        assert_eq!((t.as_str(), p), ("Time left: 15.0 s (75%) — Total: 3", 75));
    }

    #[test]
    fn every_auto_capture_icon_exists() {
        for k in ["region", "play", "stop", "timer"] {
            assert!(crate::icons::modern_exists(k), "{k}");
        }
    }
}
