//! ShareX's pinned image window (ShareX.Tools/Tools/PinToScreen/PinToScreenWindow): an image
//! kept above other windows, shown pixel for pixel at 100%.
//! Spec: docs/port/pin-capture-spec.md section 1.
//!
//! Wheel scales (Ctrl + wheel: opacity), double-click minimises to a small preview, a drag
//! moves it, middle click resets, right click closes. A toolbar (Copy, scale, Options, Close)
//! shows at the top while the pointer is over it.
//!
//! LawyerX difference: windows here have no per-pixel transparency, so ShareX's 10 px shadow
//! margin is the system's own window shadow instead (same look, no transparent band).

use crate::editor::Gpu;
use crate::pipeline::Capture;
use crate::sx::Sx;
use crate::theme;
use egui::{pos2, vec2, Align2, Color32, CornerRadius, CursorIcon, Rect as ERect, Sense, Stroke, StrokeKind, TextureId};
use lx_core::{Point, Rect};
use serde_json::Value;

/// ShareX's ImageContentAlignment, as the Placement combo lists it (PTOVM:44-51).
pub const PLACEMENTS: [(&str, &str); 9] = [
    ("TopLeft", "Top left"),
    ("TopCenter", "Top center"),
    ("TopRight", "Top right"),
    ("MiddleLeft", "Middle left"),
    ("MiddleCenter", "Center"),
    ("MiddleRight", "Middle right"),
    ("BottomLeft", "Bottom left"),
    ("BottomCenter", "Bottom center"),
    ("BottomRight", "Bottom right"),
];

/// Where the options live in a TaskSettings document.
pub const PATH: &str = "ToolsSettings.PinToScreenOptions";

/// ShareX's PinToScreenOptions (PinToScreenContracts.cs).
#[derive(Clone, Debug, PartialEq)]
pub struct PinOptions {
    pub initial_scale: i32,
    pub scale_step: i32,
    pub high_quality: bool,
    pub initial_opacity: i32,
    pub opacity_step: i32,
    /// Index into `PLACEMENTS`.
    pub placement: usize,
    pub placement_offset: i32,
    pub top_most: bool,
    pub keep_center: bool,
    pub background: Color32,
    pub shadow: bool,
    pub border: bool,
    pub border_size: i32,
    pub border_color: Color32,
    pub minimize: (i32, i32),
}

impl Default for PinOptions {
    fn default() -> Self {
        Self {
            initial_scale: 100,
            scale_step: 10,
            high_quality: true,
            initial_opacity: 100,
            opacity_step: 10,
            placement: 8,
            placement_offset: 10,
            top_most: true,
            keep_center: true,
            background: Color32::WHITE,
            shadow: true,
            border: true,
            border_size: 2,
            border_color: Color32::from_rgb(0x64, 0x95, 0xED),
            minimize: (100, 100),
        }
    }
}

impl PinOptions {
    /// From a PinToScreenOptions object; missing or unreadable fields take ShareX's defaults.
    pub fn from_value(v: Option<&Value>) -> Self {
        let d = Self::default();
        let Some(v) = v else { return d };
        let int = |k: &str, def: i32| v.get(k).and_then(Value::as_f64).map(|n| n as i32).unwrap_or(def);
        let flag = |k: &str, def: bool| v.get(k).and_then(Value::as_bool).unwrap_or(def);
        let color = |k: &str, def: Color32| v.get(k).and_then(Value::as_str).and_then(crate::colors::parse_drawing).unwrap_or(def);
        let placement = v.get("Placement").and_then(Value::as_str).and_then(|s| PLACEMENTS.iter().position(|(k, _)| *k == s)).unwrap_or(d.placement);
        let minimize = v.get("MinimizeSize").and_then(Value::as_str).and_then(|s| {
            let (w, h) = s.split_once(',')?;
            Some((w.trim().parse().ok()?, h.trim().parse().ok()?))
        });
        Self {
            initial_scale: int("InitialScale", d.initial_scale),
            scale_step: int("ScaleStep", d.scale_step),
            high_quality: flag("HighQualityScale", d.high_quality),
            initial_opacity: int("InitialOpacity", d.initial_opacity),
            opacity_step: int("OpacityStep", d.opacity_step),
            placement,
            placement_offset: int("PlacementOffset", d.placement_offset),
            top_most: flag("TopMost", d.top_most),
            keep_center: flag("KeepCenterLocation", d.keep_center),
            background: color("BackgroundColor", d.background),
            shadow: flag("Shadow", d.shadow),
            border: flag("Border", d.border),
            border_size: int("BorderSize", d.border_size),
            border_color: color("BorderColor", d.border_color),
            minimize: minimize.unwrap_or(d.minimize),
        }
    }

    /// As ShareX writes PinToScreenOptions.
    pub fn to_value(&self) -> Value {
        serde_json::json!({
            "InitialScale": self.initial_scale,
            "ScaleStep": self.scale_step,
            "HighQualityScale": self.high_quality,
            "InitialOpacity": self.initial_opacity,
            "OpacityStep": self.opacity_step,
            "Placement": PLACEMENTS[self.placement.min(8)].0,
            "PlacementOffset": self.placement_offset,
            "TopMost": self.top_most,
            "KeepCenterLocation": self.keep_center,
            "BackgroundColor": crate::colors::drawing_text(self.background),
            "Shadow": self.shadow,
            "Border": self.border,
            "BorderSize": self.border_size,
            "BorderColor": crate::colors::drawing_text(self.border_color),
            "MinimizeSize": format!("{}, {}", self.minimize.0, self.minimize.1),
        })
    }
}

/// HelpersLib Helpers.GetPosition: where an object of `size` goes in `area` for a placement.
pub fn position(placement: usize, offset: i32, area: Rect, size: (i32, i32)) -> Point {
    let (w, h) = size;
    let mid_x = (area.w as f32 / 2.0 - w as f32 / 2.0).round_ties_even() as i32;
    let mid_y = (area.h as f32 / 2.0 - h as f32 / 2.0).round_ties_even() as i32;
    let right = area.w - w;
    let bottom = area.h - h;
    let (x, y) = match placement {
        1 => (mid_x, offset),
        2 => (right - offset, offset),
        3 => (offset, mid_y),
        4 => (mid_x, mid_y),
        5 => (right - offset, mid_y),
        6 => (offset, bottom - offset),
        7 => (mid_x, bottom - offset),
        8 => (right - offset, bottom - offset),
        _ => (offset, offset),
    };
    Point::new(area.x + x, area.y + y)
}

pub struct Pin {
    pub capture: Capture,
    tex: Option<[TextureId; 2]>,
    pub options: PinOptions,
    /// The hotkey row whose Tools settings the options came from (by name), else the defaults.
    pub owner: Option<String>,
    /// Percent, 20-500.
    pub scale: i32,
    /// Percent, 10-100.
    pub opacity: i32,
    pub minimized: bool,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Action {
    /// Start moving the window with the pointer (the OS does the dragging).
    Drag,
    /// The size changed: resize to `window_px`, around the centre when the option says so.
    Resize,
    /// The opacity changed: apply `alpha()`.
    Opacity,
    Copy,
    Options,
    Close,
    /// Arrow keys: move the window by this many physical pixels.
    Move(i32, i32),
}

impl Pin {
    pub fn new(capture: Capture, options: PinOptions, owner: Option<String>) -> Self {
        let scale = options.initial_scale.clamp(20, 500);
        let opacity = options.initial_opacity.clamp(10, 100);
        Self { capture, tex: None, options, owner, scale, opacity, minimized: false }
    }

    /// The image area in physical pixels on a screen of this UI scale (PTW.cs:195-206).
    pub fn image_px(&self, ui_scale: f32) -> (u32, u32) {
        if self.minimized {
            let (w, h) = self.options.minimize;
            return (((w as f32 * ui_scale).round_ties_even() as u32).max(1), ((h as f32 * ui_scale).round_ties_even() as u32).max(1));
        }
        let s = self.scale as f32 / 100.0;
        let b = &self.capture.bitmap;
        (((b.width() as f32 * s).round_ties_even() as u32).max(1), ((b.height() as f32 * s).round_ties_even() as u32).max(1))
    }

    /// The border in physical pixels (PTW.cs:208-209).
    pub fn border_px(&self, ui_scale: f32) -> u32 {
        if self.options.border {
            ((self.options.border_size.clamp(1, 30) as f32 * ui_scale).round_ties_even() as u32).max(1)
        } else {
            0
        }
    }

    pub fn window_px(&self, ui_scale: f32) -> (u32, u32) {
        let (w, h) = self.image_px(ui_scale);
        let b = self.border_px(ui_scale) * 2;
        (w + b, h + b)
    }

    /// Whole-window opacity: 1 while minimised.
    pub fn alpha(&self) -> f32 {
        if self.minimized {
            1.0
        } else {
            self.opacity as f32 / 100.0
        }
    }

    /// Wheel or +/-: scale by steps; false when nothing changed (PTW.cs:222-231).
    pub fn change_scale(&mut self, direction: i32) -> bool {
        if self.minimized {
            return false;
        }
        let v = (self.scale + direction * self.options.scale_step.max(1)).clamp(20, 500);
        let changed = v != self.scale;
        self.scale = v;
        changed
    }

    pub fn change_opacity(&mut self, direction: i32) -> bool {
        if self.minimized {
            return false;
        }
        let v = (self.opacity + direction * self.options.opacity_step.max(1)).clamp(10, 100);
        let changed = v != self.opacity;
        self.opacity = v;
        changed
    }

    pub fn reset(&mut self) {
        self.scale = 100;
        self.opacity = 100;
    }

    pub fn toggle_minimized(&mut self) {
        self.minimized = !self.minimized;
    }

    pub fn ui(&mut self, ui: &mut egui::Ui, gpu: &mut Gpu, dark: bool) -> Vec<Action> {
        let sx = Sx::of(dark);
        if self.tex.is_none() {
            self.tex = gpu.upload_pair(&self.capture.bitmap);
        }
        let mut out = Vec::new();
        let full = ui.max_rect();
        let ppp = ui.ctx().pixels_per_point();
        let p = ui.painter().clone();
        let border = self.border_px(ppp) as f32 / ppp;
        let image = full.shrink(border);
        p.rect_filled(image, 0.0, self.options.background);
        if let Some([linear, nearest]) = self.tex {
            let tex = if self.options.high_quality { linear } else { nearest };
            p.image(tex, image, ERect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0)), Color32::WHITE);
        }
        if border > 0.0 {
            p.rect_stroke(full, 0.0, Stroke::new(border, self.options.border_color), StrokeKind::Inside);
        }

        let resp = ui.interact(full, ui.scope_id().with("pin"), Sense::click_and_drag());
        let hovered = ui.rect_contains_pointer(full);
        // The toolbar: over the window, when it is at least 155 x 55 (PTW.cs:255-258).
        let mut on_toolbar = false;
        if hovered && full.width() >= 155.0 && full.height() >= 55.0 {
            let label = format!("{}%", self.scale);
            let tw = p.layout_no_wrap(label.clone(), theme::ui(13.0), Color32::WHITE).size().x;
            let widths = [34.0, tw + 16.0, 34.0, 34.0];
            let inner_w: f32 = widths.iter().sum::<f32>() + 2.0 * 3.0;
            let bar = ERect::from_min_size(pos2(full.center().x - (inner_w + 8.0) / 2.0, full.min.y), vec2(inner_w + 8.0, 32.0 + 8.0));
            on_toolbar = ui.rect_contains_pointer(bar);
            p.rect_filled(bar, CornerRadius::same(4), sx.bg_panel);
            p.rect_stroke(bar, CornerRadius::same(4), Stroke::new(1.0, sx.border), StrokeKind::Inside);
            let mut x = bar.min.x + 4.0;
            let tips = ["Copy image", "Reset scale and opacity", "Options", "Close"];
            for (n, w) in widths.iter().enumerate() {
                let r = ERect::from_min_size(pos2(x, bar.min.y + 4.0), vec2(*w, 32.0));
                x += w + 2.0;
                let b = ui.interact(r, ui.scope_id().with(("pin-tool", n)), Sense::click());
                if b.hovered() {
                    p.rect_filled(r, CornerRadius::same(4), sx.control_hover);
                }
                match n {
                    1 => {
                        p.text(r.center(), Align2::CENTER_CENTER, &label, theme::ui(13.0), sx.text);
                    }
                    _ => {
                        let icon = ["copy", "", "settings", "close"][n];
                        crate::icons::modern(&p, icon, ERect::from_center_size(r.center(), vec2(16.0, 16.0)), 16.0, sx.text);
                    }
                }
                let clicked = b.clicked();
                b.on_hover_text(tips[n]);
                if clicked {
                    match n {
                        0 => out.push(Action::Copy),
                        1 => {
                            self.reset();
                            out.extend([Action::Resize, Action::Opacity]);
                        }
                        2 => out.push(Action::Options),
                        _ => out.push(Action::Close),
                    }
                }
            }
        }
        if !out.is_empty() {
            return out;
        }

        if !on_toolbar && hovered {
            let dragging = resp.dragged();
            ui.ctx().set_cursor_icon(if dragging { CursorIcon::Grabbing } else { CursorIcon::Grab });
        }
        let (notches, ctrl, plain, released) = ui.input(|i| {
            let notches: i32 = i.events.iter().filter_map(|e| if let egui::Event::MouseWheel { delta, .. } = e { Some(delta.y.signum() as i32) } else { None }).sum();
            let released = |b: egui::PointerButton| i.events.iter().any(|e| matches!(e, egui::Event::PointerButton { button, pressed: false, .. } if *button == b));
            (notches, i.modifiers.ctrl, i.modifiers.is_none(), (released(egui::PointerButton::Secondary), released(egui::PointerButton::Middle)))
        });
        if hovered && !on_toolbar {
            if released.0 {
                return vec![Action::Close];
            }
            if released.1 && !self.minimized {
                self.reset();
                return vec![Action::Resize, Action::Opacity];
            }
            if resp.double_clicked() {
                self.toggle_minimized();
                return vec![Action::Resize, Action::Opacity];
            }
            if notches != 0 && !self.minimized {
                let dir = notches.signum();
                if ctrl {
                    if self.change_opacity(dir) {
                        out.push(Action::Opacity);
                    }
                } else if plain && self.change_scale(dir) {
                    out.push(Action::Resize);
                }
            }
        }
        // Keys (PTW.cs:324-357): arrows move (Shift: 10 px), Ctrl+C copies, +/- scale (Ctrl: opacity).
        enum Key {
            Do(Action),
            Scale(i32),
            Fade(i32),
        }
        let keys: Vec<Key> = ui.input(|i| {
            let d = if i.modifiers.shift { 10 } else { 1 };
            i.events
                .iter()
                .filter_map(|e| match e {
                    egui::Event::Copy => Some(Key::Do(Action::Copy)),
                    egui::Event::Key { key, pressed: true, modifiers, .. } => match key {
                        egui::Key::ArrowLeft => Some(Key::Do(Action::Move(-d, 0))),
                        egui::Key::ArrowRight => Some(Key::Do(Action::Move(d, 0))),
                        egui::Key::ArrowUp => Some(Key::Do(Action::Move(0, -d))),
                        egui::Key::ArrowDown => Some(Key::Do(Action::Move(0, d))),
                        egui::Key::Plus | egui::Key::Equals | egui::Key::Minus => {
                            let dir = if *key == egui::Key::Minus { -1 } else { 1 };
                            Some(if modifiers.ctrl { Key::Fade(dir) } else { Key::Scale(dir) })
                        }
                        _ => None,
                    },
                    _ => None,
                })
                .collect()
        });
        for k in keys {
            match k {
                Key::Do(a) => out.push(a),
                Key::Fade(dir) => {
                    if self.change_opacity(dir) {
                        out.push(Action::Opacity);
                    }
                }
                Key::Scale(dir) => {
                    if self.change_scale(dir) {
                        out.push(Action::Resize);
                    }
                }
            }
        }
        if resp.drag_started_by(egui::PointerButton::Primary) && !on_toolbar {
            out.push(Action::Drag);
        }
        out
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::Arc;

    fn pin(w: u32, h: u32) -> Pin {
        let capture = Capture { bitmap: Arc::new(lx_core::Bitmap::new(w, h)), rect: Rect::new(0, 0, w as i32, h as i32), app: String::new(), title: String::new() };
        Pin::new(capture, PinOptions::default(), None)
    }

    #[test]
    fn options_read_and_write_as_sharex() {
        let defaults = crate::tasksettings::sharex_defaults();
        let v = crate::tasksettings::lookup(defaults, PATH);
        let o = PinOptions::from_value(v);
        assert_eq!(o, PinOptions::default());
        assert_eq!(&o.to_value(), v.unwrap());
        let mut changed = o.clone();
        changed.placement = 4;
        changed.background = Color32::from_rgb(1, 2, 3);
        changed.minimize = (50, 60);
        assert_eq!(PinOptions::from_value(Some(&changed.to_value())), changed);
    }

    #[test]
    fn sizes_are_pixel_for_pixel() {
        let mut p = pin(300, 200);
        assert_eq!(p.image_px(1.5), (300, 200));
        assert_eq!(p.border_px(1.5), 3);
        assert_eq!(p.window_px(1.0), (304, 204));
        assert!(p.change_scale(1));
        assert_eq!(p.scale, 110);
        assert_eq!(p.image_px(1.0), (330, 220));
        p.toggle_minimized();
        assert_eq!(p.image_px(1.25), (125, 125));
        assert!(!p.change_scale(1), "no scaling while minimised");
        assert_eq!(p.alpha(), 1.0);
        p.toggle_minimized();
        p.options.border = false;
        assert_eq!(p.border_px(2.0), 0);
    }

    #[test]
    fn scale_and_opacity_clamp() {
        let mut p = pin(10, 10);
        for _ in 0..100 {
            p.change_scale(1);
            p.change_opacity(-1);
        }
        assert_eq!((p.scale, p.opacity), (500, 10));
        assert!(!p.change_scale(1));
        p.reset();
        assert_eq!((p.scale, p.opacity), (100, 100));
        p.options.initial_scale = 5;
        p.options.initial_opacity = 0;
        let q = Pin::new(p.capture.clone(), p.options.clone(), None);
        assert_eq!((q.scale, q.opacity), (20, 10));
    }

    #[test]
    fn placement_as_helpers_get_position() {
        let area = Rect::new(100, 50, 1000, 800);
        assert_eq!(position(0, 10, area, (200, 100)), Point::new(110, 60));
        assert_eq!(position(4, 10, area, (200, 100)), Point::new(500, 400));
        assert_eq!(position(8, 10, area, (200, 100)), Point::new(890, 740));
        assert_eq!(position(7, 10, area, (201, 101)), Point::new(500, 739));
    }

    #[test]
    fn every_pin_icon_exists() {
        for k in ["copy", "settings", "close"] {
            assert!(crate::icons::modern_exists(k), "{k}");
        }
    }
}
