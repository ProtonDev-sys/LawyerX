//! ShareX's Scrolling capture window (ShareX.ScreenCaptureLib/Presentation/ScrollingCapture/
//! ScrollingCaptureWindow): Capture... selects a window and scrolls it while grabbing, the result
//! is shown to pan around, then Upload / Save or Copy; Options... edits ScrollingCaptureOptions.
//! Spec: docs/port/pin-capture-spec.md section 6. The capture itself runs in app.rs.

use crate::sx::Sx;
use crate::theme;
use crate::toolctl::{self, Popups};
use egui::{pos2, vec2, Align2, Color32, CornerRadius, Id, Rect, Sense, Stroke, TextureId};
use lx_core::scrollstitch::Status as Stitched;
use lx_core::Bitmap;
use serde_json::Value;
use std::sync::Arc;

pub const SIZE: (f32, f32) = (900.0, 650.0);
pub const MIN_SIZE: (f32, f32) = (620.0, 440.0);
pub const HELP_URL: &str = "https://getsharex.com/docs/scrolling-screenshot";
pub const PATH: &str = "CaptureSettings.ScrollingCaptureOptions";
/// ScrollMethod, as the combo lists it.
pub const METHODS: [(&str, &str); 4] = [("MouseWheel", "Mouse wheel"), ("DownArrow", "Down arrow"), ("PageDown", "Page down"), ("ScrollMessage", "Scroll message")];
pub const PAGE_DOWN: usize = 2;

/// ShareX's ScrollingCaptureOptions.
#[derive(Clone, Debug, PartialEq)]
pub struct ScrollOpts {
    pub start_delay: i32,
    pub auto_scroll_top: bool,
    pub scroll_delay: i32,
    /// Index into `METHODS`.
    pub method: usize,
    pub amount: i32,
    pub auto_ignore_bottom: bool,
    pub auto_upload: bool,
    pub show_region: bool,
}

impl Default for ScrollOpts {
    fn default() -> Self {
        Self { start_delay: 300, auto_scroll_top: false, scroll_delay: 300, method: 0, amount: 2, auto_ignore_bottom: true, auto_upload: false, show_region: true }
    }
}

impl ScrollOpts {
    pub fn from_value(v: Option<&Value>) -> Self {
        let d = Self::default();
        let Some(v) = v else { return d };
        let int = |k: &str, def: i32| v.get(k).and_then(Value::as_f64).map(|n| n as i32).unwrap_or(def);
        let flag = |k: &str, def: bool| v.get(k).and_then(Value::as_bool).unwrap_or(def);
        Self {
            start_delay: int("StartDelay", d.start_delay),
            auto_scroll_top: flag("AutoScrollTop", d.auto_scroll_top),
            scroll_delay: int("ScrollDelay", d.scroll_delay),
            method: v.get("ScrollMethod").and_then(Value::as_str).and_then(|s| METHODS.iter().position(|(k, _)| *k == s)).unwrap_or(d.method),
            amount: int("ScrollAmount", d.amount),
            auto_ignore_bottom: flag("AutoIgnoreBottomEdge", d.auto_ignore_bottom),
            auto_upload: flag("AutoUpload", d.auto_upload),
            show_region: flag("ShowRegion", d.show_region),
        }
    }

    pub fn to_value(&self) -> Value {
        serde_json::json!({
            "StartDelay": self.start_delay,
            "AutoScrollTop": self.auto_scroll_top,
            "ScrollDelay": self.scroll_delay,
            "ScrollMethod": METHODS[self.method.min(3)].0,
            "ScrollAmount": self.amount,
            "AutoIgnoreBottomEdge": self.auto_ignore_bottom,
            "AutoUpload": self.auto_upload,
            "ShowRegion": self.show_region,
        })
    }
}

/// The status row (SCW.cs SetStatus and the texts it sets).
#[derive(Clone, Debug, PartialEq)]
pub enum Status {
    Ready,
    Capturing,
    Stopping,
    Cancelled,
    Done(Stitched),
    Error(String),
}

impl Status {
    /// Icon, its colour (None: Text.Secondary) and the text.
    pub fn look(&self) -> (&'static str, Option<Color32>, String) {
        match self {
            Status::Ready => ("circle-dashed", None, "Ready".into()),
            Status::Capturing => ("loading", Some(Color32::from_rgb(0x1E, 0x90, 0xFF)), "Capturing...".into()),
            Status::Stopping => ("loading", Some(Color32::from_rgb(0x1E, 0x90, 0xFF)), "Stopping capture...".into()),
            Status::Cancelled => ("circle-dashed", None, "Window selection cancelled".into()),
            Status::Done(Stitched::Failed) => ("circle-x", Some(Color32::from_rgb(0xCD, 0x5C, 0x5C)), "Capture failed".into()),
            Status::Done(Stitched::PartiallySuccessful) => ("warning", Some(Color32::from_rgb(0xDA, 0xA5, 0x20)), "Capture partially successful".into()),
            Status::Done(Stitched::Successful) => ("circle-check", Some(Color32::from_rgb(0x3C, 0xB3, 0x71)), "Capture successful".into()),
            Status::Error(e) => ("circle-x", Some(Color32::from_rgb(0xCD, 0x5C, 0x5C)), e.clone()),
        }
    }
}

#[derive(Clone, Debug, PartialEq)]
pub enum ScrollRequest {
    /// Capture...: select a window, or stop the running capture.
    Capture,
    Upload,
    Copy,
    OpenUrl(String),
    /// Options OK: write them.
    SaveOptions(ScrollOpts),
}

#[derive(Default)]
pub struct ScrollWin {
    pub requests: Vec<ScrollRequest>,
    pub status: Option<Status>,
    /// A selection or capture is running: Capture, Options, Upload and Copy are disabled.
    pub busy: bool,
    result: Option<Arc<Bitmap>>,
    tex: Option<TextureId>,
    stale: bool,
    /// The options overlay, editing a copy.
    options: Option<ScrollOpts>,
    popups: Popups,
}

impl ScrollWin {
    pub fn result(&self) -> Option<Arc<Bitmap>> {
        self.result.clone()
    }

    /// ResetPreview: the preview and the result size go.
    pub fn clear(&mut self) {
        self.result = None;
        self.stale = true;
    }

    /// LoadImage: the result shown from the top.
    pub fn set_result(&mut self, b: Arc<Bitmap>) {
        self.result = Some(b);
        self.stale = true;
    }

    #[cfg(test)]
    pub fn open_options(&mut self, current: ScrollOpts) {
        self.options = Some(current);
    }

    pub fn close_options(&mut self) {
        self.options = None;
    }

    pub fn show(&mut self, ui: &mut egui::Ui, gpu: &mut crate::editor::Gpu, current: &ScrollOpts, dark: bool) {
        if self.stale {
            if let Some(t) = self.tex.take() {
                gpu.free(t);
            }
            self.tex = self.result.as_ref().and_then(|b| gpu.upload(b, true));
            self.stale = false;
            // A new result is shown from its top-left.
            ui.ctx().data_mut(|d| d.remove::<egui::Vec2>(Id::NULL.with("scroll-pan")));
        }
        let sx = Sx::of(dark);
        let full = ui.max_rect();
        let p = ui.painter().clone();
        p.rect_filled(full, 0.0, sx.bg_main);
        let id = |k: &str| Id::NULL.with(("scroll-win", k.to_string()));
        let ctx = ui.ctx().clone();
        let modal = self.options.is_some();
        let area = Rect::from_min_max(pos2(full.min.x + 12.0, full.min.y), pos2(full.max.x - 12.0, full.max.y - 12.0));

        // The docked toolbar: padding 8, 34 px compact buttons 6 apart, Help at the right.
        let bar = Rect::from_min_size(area.min, vec2(area.width(), 8.0 + 34.0 + 8.0));
        p.rect_filled(bar, CornerRadius { nw: 0, ne: 0, sw: 4, se: 4 }, sx.bg_panel);
        for seg in [[bar.left_top(), bar.left_bottom()], [bar.right_top(), bar.right_bottom()], [bar.left_bottom(), bar.right_bottom()]] {
            p.line_segment(seg, Stroke::new(1.0, sx.border));
        }
        let has = self.result.is_some();
        let idle = !self.busy && !modal;
        let buttons: [(&str, &str, bool, Option<ScrollRequest>); 4] = [
            ("scan-line", "Capture...", idle, Some(ScrollRequest::Capture)),
            ("upload", "Upload / Save", idle && has, Some(ScrollRequest::Upload)),
            ("copy", "Copy", idle && has, Some(ScrollRequest::Copy)),
            ("settings", "Options...", idle, None),
        ];
        let mut x = bar.min.x + 8.0;
        for (icon, label, en, req) in buttons {
            let w = toolctl::button_w(&ctx, true, label, 10.0);
            let r = Rect::from_min_size(pos2(x, bar.min.y + 8.0), vec2(w, 34.0));
            x += w + 6.0;
            if toolctl::button(ui, &sx, r, id(label), en, Some(icon), label, 7.0).clicked() {
                match req {
                    Some(r) => self.requests.push(r),
                    None => self.options = Some(current.clone()),
                }
            }
        }
        let help = Rect::from_min_size(pos2(bar.max.x - 8.0 - 34.0, bar.min.y + 8.0), vec2(34.0, 34.0));
        let hr = toolctl::button(ui, &sx, help, id("help"), !modal, Some("help"), "", 0.0);
        if hr.clicked() {
            self.requests.push(ScrollRequest::OpenUrl(HELP_URL.into()));
        }
        hr.on_hover_text("Scrolling screenshot help");

        // The status row: icon 17, text, the result's size.
        let status_h = 20.0;
        let srow = Rect::from_min_max(pos2(area.min.x, area.max.y - status_h), area.max);
        let (icon, ink, text) = self.status.clone().unwrap_or(Status::Ready).look();
        crate::icons::modern(&p, icon, Rect::from_min_size(pos2(srow.min.x, srow.center().y - 8.5), vec2(17.0, 17.0)), 17.0, ink.unwrap_or(sx.text_secondary));
        p.text(pos2(srow.min.x + 17.0 + 8.0, srow.center().y), Align2::LEFT_CENTER, text, theme::ui(13.0), sx.text_secondary);
        if let Some(b) = &self.result {
            p.text(pos2(srow.max.x, srow.center().y), Align2::RIGHT_CENTER, format!("{}x{}", b.width(), b.height()), theme::ui(13.0), sx.text_secondary);
        }

        // The preview: a tool panel with 1 px padding, the image unscaled and centred; left drag pans.
        let prev = Rect::from_min_max(pos2(area.min.x, bar.max.y + 8.0), pos2(area.max.x, srow.min.y - 8.0));
        toolctl::panel(&p, &sx, prev);
        let view = prev.shrink(1.0);
        match (&self.result, self.tex) {
            (Some(b), Some(tex)) => self.preview(ui, &p, view, b.width() as f32, b.height() as f32, tex, &sx, modal),
            _ => {
                let c = view.center();
                crate::icons::modern(&p, "scrolling-capture", Rect::from_center_size(pos2(c.x, c.y - 4.0 - 24.0 + 8.0), vec2(48.0, 48.0)), 48.0, sx.text_secondary);
                p.text(pos2(c.x, c.y + 8.0 + 8.0 + 8.0), Align2::CENTER_CENTER, "Select a scrollable window to begin", theme::ui(13.0), sx.text_secondary);
            }
        }

        if modal {
            self.options_overlay(ui, full, &sx, dark);
        }
    }

    #[allow(clippy::too_many_arguments)]
    fn preview(&mut self, ui: &mut egui::Ui, p: &egui::Painter, view: Rect, iw: f32, ih: f32, tex: TextureId, sx: &Sx, modal: bool) {
        let ppp = ui.ctx().pixels_per_point();
        // Stretch="None": one image pixel per screen pixel.
        let (w, h) = (iw / ppp, ih / ppp);
        let key = Id::NULL.with("scroll-pan");
        let mut pan: egui::Vec2 = ui.ctx().data(|d| d.get_temp(key)).unwrap_or_default();
        let max = vec2((w - view.width()).max(0.0), (h - view.height()).max(0.0));
        let resp = ui.interact(view, Id::NULL.with("scroll-preview"), if modal { Sense::hover() } else { Sense::drag() });
        if resp.dragged_by(egui::PointerButton::Primary) {
            pan -= resp.drag_delta();
        }
        if resp.hovered() && !modal {
            let d = ui.input(|i| i.smooth_scroll_delta);
            pan -= d;
        }
        pan = pan.clamp(egui::Vec2::ZERO, max);
        ui.ctx().data_mut(|d| d.insert_temp(key, pan));
        if resp.dragged() {
            ui.ctx().set_cursor_icon(egui::CursorIcon::Move);
        }
        // Centred when smaller than the view.
        let x0 = if w < view.width() { (view.center().x - w / 2.0).round() } else { view.min.x - pan.x };
        let y0 = if h < view.height() { (view.center().y - h / 2.0).round() } else { view.min.y - pan.y };
        let img = Rect::from_min_size(pos2(x0, y0), vec2(w, h));
        p.with_clip_rect(view).image(tex, img, Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0)), Color32::WHITE);
        // Scroll bars (ScrollViewer, Auto): thin thumbs along the right and bottom edges.
        let thumb = |len: f32, total: f32, off: f32, max: f32| -> (f32, f32) {
            let size = (len * len / total).max(24.0).min(len);
            let pos = if max > 0.0 { (len - size) * off / max } else { 0.0 };
            (pos, size)
        };
        if max.y > 0.0 {
            let (pos, size) = thumb(view.height(), h, pan.y, max.y);
            p.rect_filled(Rect::from_min_size(pos2(view.max.x - 6.0, view.min.y + pos), vec2(4.0, size)), CornerRadius::same(2), sx.text_secondary.gamma_multiply(0.5));
        }
        if max.x > 0.0 {
            let (pos, size) = thumb(view.width(), w, pan.x, max.x);
            p.rect_filled(Rect::from_min_size(pos2(view.min.x + pos, view.max.y - 6.0), vec2(size, 4.0)), CornerRadius::same(2), sx.text_secondary.gamma_multiply(0.5));
        }
    }

    /// The options overlay (SCW.axaml:133-222): a 500 wide panel over a dimmed window.
    fn options_overlay(&mut self, ui: &mut egui::Ui, full: Rect, sx: &Sx, _dark: bool) {
        let p = ui.painter().clone();
        // Blocks the window below.
        let _ = ui.interact(full, Id::NULL.with("scroll-modal"), Sense::click_and_drag());
        p.rect_filled(full, 0.0, sx.overlay_modal);
        let Some(o) = self.options.as_mut() else { return };
        let page_down = o.method == PAGE_DOWN;
        let grid_rows = if page_down { 3.0 } else { 4.0 };
        let h: f32 = 18.0 + 24.0 + 14.0 + (grid_rows * 40.0 + (grid_rows - 1.0) * 9.0) + 14.0 + (4.0 * 32.0 + 3.0 * 8.0) + 14.0 + 40.0 + 18.0;
        let panel = Rect::from_center_size(full.center(), vec2(500.0, h.min(620.0)));
        toolctl::panel(&p, sx, panel);
        let inner = panel.shrink(18.0);
        crate::icons::modern(&p, "settings", Rect::from_min_size(pos2(inner.min.x, inner.min.y + 2.0), vec2(20.0, 20.0)), 20.0, sx.accent_icon);
        toolctl::heading(&p, sx, inner.min.x + 20.0 + 10.0, inner.min.y + 2.0, "Scrolling capture options");
        let id = |k: &str| Id::NULL.with(("scroll-opts", k.to_string()));
        let mut y = inner.min.y + 24.0 + 14.0;
        let row = |y: f32| Rect::from_min_size(pos2(inner.min.x, y), vec2(inner.width(), 40.0));
        let hint_w = ["ms", "times"].iter().map(|t| p.layout_no_wrap(t.to_string(), theme::ui(13.0), Color32::WHITE).size().x).fold(0.0, f32::max);
        let field = |r: Rect| Rect::from_min_max(pos2(r.min.x + 170.0 + 8.0, r.min.y), pos2(r.max.x - 8.0 - hint_w, r.max.y));
        for (label, key, hint) in [("Start delay:", "start", "ms"), ("Scroll delay:", "delay", "ms")] {
            let r = row(y);
            toolctl::row_label(&p, sx, r, label, true);
            let v = if key == "start" { &mut o.start_delay } else { &mut o.scroll_delay };
            toolctl::number(ui, sx, field(r), id(key), v, 100, 5000, 100, "", true, true);
            p.text(pos2(r.max.x - hint_w, r.center().y), Align2::LEFT_CENTER, hint, theme::ui(13.0), sx.text_secondary);
            y += 40.0 + 9.0;
        }
        let r = row(y);
        toolctl::row_label(&p, sx, r, "Scroll method:", true);
        let names: Vec<&str> = METHODS.iter().map(|(_, n)| *n).collect();
        self.popups.combo(ui, sx, Rect::from_min_max(pos2(r.min.x + 178.0, r.center().y - 16.0), pos2(r.max.x, r.center().y + 16.0)), id("method"), &mut o.method, &names, &[], true);
        y += 40.0 + 9.0;
        if o.method != PAGE_DOWN {
            let r = row(y);
            toolctl::row_label(&p, sx, r, "Scroll amount:", true);
            toolctl::number(ui, sx, field(r), id("amount"), &mut o.amount, 1, 6, 1, "", true, true);
            p.text(pos2(r.max.x - hint_w, r.center().y), Align2::LEFT_CENTER, "times", theme::ui(13.0), sx.text_secondary);
            y += 40.0;
        } else {
            y -= 9.0;
        }
        y += 14.0;
        for (label, key) in [("Automatically scroll to top", "top"), ("Auto ignore bottom edge", "bottom"), ("Show scrolling capture region", "region"), ("Automatically upload / save", "upload")] {
            let r = Rect::from_min_size(pos2(inner.min.x, y), vec2(inner.width(), 32.0));
            let v = match key {
                "top" => &mut o.auto_scroll_top,
                "bottom" => &mut o.auto_ignore_bottom,
                "region" => &mut o.show_region,
                _ => &mut o.auto_upload,
            };
            toolctl::check(ui, sx, r, id(key), label, v, true);
            y += 32.0 + 8.0;
        }
        let ctx = ui.ctx().clone();
        let ok_w = toolctl::button_w(&ctx, false, "OK", 10.0).max(60.0);
        let cancel_w = toolctl::button_w(&ctx, false, "Cancel", 10.0);
        let by = inner.max.y - 40.0;
        let ok = Rect::from_min_size(pos2(inner.max.x - ok_w, by), vec2(ok_w, 40.0));
        let cancel = Rect::from_min_size(pos2(ok.min.x - 8.0 - cancel_w, by), vec2(cancel_w, 40.0));
        if toolctl::button(ui, sx, cancel, id("cancel"), true, None, "Cancel", 0.0).clicked() {
            self.options = None;
            return;
        }
        if toolctl::button(ui, sx, ok, id("ok"), true, None, "OK", 0.0).clicked() {
            let o = self.options.take().unwrap_or_default();
            self.requests.push(ScrollRequest::SaveOptions(o));
            return;
        }
        self.popups.show(ui.ctx(), sx, None);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn options_read_and_write_as_sharex() {
        let defaults = crate::tasksettings::sharex_defaults();
        let v = crate::tasksettings::lookup(defaults, PATH);
        let o = ScrollOpts::from_value(v);
        assert_eq!(o, ScrollOpts::default());
        assert_eq!(&o.to_value(), v.unwrap());
        let changed = ScrollOpts { method: 3, amount: 5, auto_upload: true, ..o };
        assert_eq!(ScrollOpts::from_value(Some(&changed.to_value())), changed);
    }

    #[test]
    fn statuses_as_sharex() {
        assert_eq!(Status::Ready.look().2, "Ready");
        assert_eq!(Status::Done(Stitched::PartiallySuccessful).look().0, "warning");
        assert_eq!(Status::Done(Stitched::Successful).look().2, "Capture successful");
        for k in ["scan-line", "upload", "copy", "settings", "help", "scrolling-capture", "circle-dashed", "loading", "circle-x", "warning", "circle-check"] {
            assert!(crate::icons::modern_exists(k), "{k}");
        }
    }
}
