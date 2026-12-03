//! ShareX's Measure window (ShareX.Tools/Tools/Ruler/RulerWindow, RulerOverlayControl,
//! ScreenPixelBuffer), the Ruler hotkey: hover to measure a run of same-coloured pixels, click
//! to keep it, drag a box to measure the content inside it. Spec: docs/port/pin-capture-spec.md
//! section 4.
//!
//! LawyerX difference: windows here have no per-pixel transparency, so instead of one see-through
//! window over the live desktop, each monitor gets a window showing the screenshot the
//! measurements are taken from (the same pixels ShareX measures).

use crate::sx::Sx;
use crate::theme;
use egui::{pos2, vec2, Align2, Color32, CornerRadius, Pos2, Rect as ERect, Shape, Stroke, StrokeKind};
use lx_core::{Bitmap, Point, Rect};
use std::time::{Duration, Instant};

const DRAG_THRESHOLD: i32 = 4;
const HIT_PAD: f32 = 6.0;
const MIN_LINE: i32 = 2;
const END_CAP: f32 = 10.0;
const CROSS: f32 = 20.0;
const LABEL_FONT: f32 = 13.0;
const LABEL_PAD: (f32, f32) = (10.0, 5.0);
const STATUS_FOR: Duration = Duration::from_millis(1400);

/// The screen as it was when the window opened (ScreenPixelBuffer), in screen pixels.
pub struct ScreenBuf {
    pub bounds: Rect,
    /// 0xRRGGBB per pixel, row by row.
    px: Vec<u32>,
}

/// |dR| + |dG| + |dB| <= tolerance (SPB:225-231).
fn close(a: u32, b: u32, tolerance: i32) -> bool {
    let d = |s: u32| ((a >> s) & 0xFF).abs_diff((b >> s) & 0xFF) as i32;
    d(16) + d(8) + d(0) <= tolerance
}

impl ScreenBuf {
    /// `bitmap` covers `bounds` (BGRA).
    pub fn new(bounds: Rect, bitmap: &Bitmap) -> Self {
        let (w, h) = (bounds.w.max(0) as u32, bounds.h.max(0) as u32);
        let mut px = vec![0u32; (w * h) as usize];
        for y in 0..h.min(bitmap.height()) {
            let row = bitmap.row(y);
            for x in 0..w.min(bitmap.width()) {
                let i = x as usize * 4;
                px[(y * w + x) as usize] = (row[i + 2] as u32) << 16 | (row[i + 1] as u32) << 8 | row[i] as u32;
            }
        }
        Self { bounds, px }
    }

    fn right(&self) -> i32 {
        self.bounds.x + self.bounds.w
    }

    fn bottom(&self) -> i32 {
        self.bounds.y + self.bounds.h
    }

    pub fn contains(&self, p: Point) -> bool {
        p.x >= self.bounds.x && p.y >= self.bounds.y && p.x < self.right() && p.y < self.bottom()
    }

    fn get(&self, x: i32, y: i32) -> u32 {
        self.px[((y - self.bounds.y) * self.bounds.w + (x - self.bounds.x)) as usize]
    }

    /// SPB:61-100: the run of pixels close to the one at `p`, along a row or a column.
    pub fn color_run(&self, p: Point, horizontal: bool, tolerance: i32) -> Rect {
        if !self.contains(p) {
            return Rect::new(0, 0, 0, 0);
        }
        let reference = self.get(p.x, p.y);
        if horizontal {
            let mut left = p.x;
            while left > self.bounds.x && close(reference, self.get(left - 1, p.y), tolerance) {
                left -= 1;
            }
            let mut right = p.x + 1;
            while right < self.right() && close(reference, self.get(right, p.y), tolerance) {
                right += 1;
            }
            return Rect::new(left, p.y, right - left, 1);
        }
        let mut top = p.y;
        while top > self.bounds.y && close(reference, self.get(p.x, top - 1), tolerance) {
            top -= 1;
        }
        let mut bottom = p.y + 1;
        while bottom < self.bottom() && close(reference, self.get(p.x, bottom), tolerance) {
            bottom += 1;
        }
        Rect::new(p.x, top, 1, bottom - top)
    }

    /// SPB:131-139.
    pub fn clamp_rect(&self, r: Rect) -> Rect {
        let (l, t) = (r.x.clamp(self.bounds.x, self.right()), r.y.clamp(self.bounds.y, self.bottom()));
        let (rr, b) = ((r.x + r.w).clamp(self.bounds.x, self.right()), (r.y + r.h).clamp(self.bounds.y, self.bottom()));
        Rect::new(l.min(rr), t.min(b), (rr - l).abs(), (b - t).abs())
    }

    /// SPB:141-148.
    pub fn clamp_keep_size(&self, r: Rect) -> Rect {
        let (w, h) = (r.w.min(self.bounds.w), r.h.min(self.bounds.h));
        Rect::new(r.x.clamp(self.bounds.x, self.right() - w), r.y.clamp(self.bounds.y, self.bottom() - h), w, h)
    }

    pub fn clamp_point(&self, p: Point) -> Point {
        Point::new(p.x.clamp(self.bounds.x, self.right() - 1), p.y.clamp(self.bounds.y, self.bottom() - 1))
    }

    /// SPB:102-129: the selection trimmed of rows and columns matching its corner colours.
    pub fn content_bounds(&self, sel: Rect, tolerance: i32) -> Rect {
        let sel = self.clamp_rect(sel);
        if sel.w <= 1 || sel.h <= 1 {
            return sel;
        }
        let (l, t, r, b) = (sel.x, sel.y, sel.x + sel.w, sel.y + sel.h);
        let tl = self.get(l, t);
        let br = self.get(r - 1, b - 1);
        let col = |x: i32, bg: u32| (t..b).any(|y| !close(bg, self.get(x, y), tolerance));
        let row = |y: i32, bg: u32| (l..r).any(|x| !close(bg, self.get(x, y), tolerance));
        let Some(left) = (l..r).find(|&x| col(x, tl)) else { return sel };
        let top = (t..b).find(|&y| row(y, tl));
        let right = (l..r).rev().find(|&x| col(x, br));
        let bottom = (t..b).rev().find(|&y| row(y, br));
        match (top, right, bottom) {
            (Some(top), Some(right), Some(bottom)) if right >= left && bottom >= top => Rect::new(left, top, right + 1 - left, bottom + 1 - top),
            _ => sel,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Axis {
    Horizontal,
    Vertical,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    Line,
    Rectangle,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Measurement {
    pub kind: Kind,
    pub bounds: Rect,
    pub axis: Axis,
    pub sample: Point,
    /// A rectangle's selection before snapping.
    pub source: Rect,
}

/// ROC GetMeasurementText.
pub fn text_of(m: &Measurement) -> String {
    match (m.kind, m.axis) {
        (Kind::Rectangle, _) => format!("{} × {} px", m.bounds.w, m.bounds.h),
        (Kind::Line, Axis::Horizontal) => format!("{} px", m.bounds.w),
        (Kind::Line, Axis::Vertical) => format!("{} px", m.bounds.h),
    }
}

fn rect_from(a: Point, b: Point) -> Rect {
    Rect::new(a.x.min(b.x), a.y.min(b.y), (b.x - a.x).abs() + 1, (b.y - a.y).abs() + 1)
}

#[derive(Clone, Debug, PartialEq)]
pub enum RulerAction {
    Close,
    CopyText(String),
}

pub struct Ruler {
    pub screen: ScreenBuf,
    pub measurements: Vec<Measurement>,
    pub axis: Axis,
    /// Percent, 0-100.
    pub tolerance: i32,
    pub pointer: Option<Point>,
    press: Point,
    drag: Option<Rect>,
    pub hover: Option<Measurement>,
    left_down: bool,
    dragging: bool,
    status_until: Option<Instant>,
}

impl Ruler {
    pub fn new(screen: ScreenBuf) -> Self {
        Self { screen, measurements: Vec::new(), axis: Axis::Horizontal, tolerance: 0, pointer: None, press: Point::new(0, 0), drag: None, hover: None, left_down: false, dragging: false, status_until: None }
    }

    /// round(percent x 255 / 100) (ROC ColorTolerance).
    pub fn color_tolerance(&self) -> i32 {
        // C#'s Math.Round: halves to even.
        (self.tolerance as f64 * 255.0 / 100.0).round_ties_even() as i32
    }

    fn line_at(&self, p: Point, axis: Option<Axis>) -> Option<Measurement> {
        if !self.screen.contains(p) {
            return None;
        }
        let axis = axis.unwrap_or(self.axis);
        let b = self.screen.color_run(p, axis == Axis::Horizontal, self.color_tolerance());
        let len = if axis == Axis::Horizontal { b.w } else { b.h };
        (len >= MIN_LINE).then_some(Measurement { kind: Kind::Line, bounds: b, axis, sample: p, source: Rect::new(0, 0, 0, 0) })
    }

    pub fn pointer_moved(&mut self, p: Point) {
        let moved = self.pointer != Some(p);
        self.pointer = Some(p);
        if self.left_down {
            self.dragging |= (p.x - self.press.x).abs() >= DRAG_THRESHOLD || (p.y - self.press.y).abs() >= DRAG_THRESHOLD;
            if self.dragging {
                self.drag = Some(self.screen.clamp_rect(rect_from(self.press, p)));
            }
            return;
        }
        if moved {
            self.hover = self.line_at(p, None);
        }
    }

    pub fn press_left(&mut self, p: Point) {
        self.pointer = Some(p);
        self.left_down = true;
        self.dragging = false;
        self.press = p;
        self.drag = None;
    }

    pub fn release_left(&mut self, p: Point) {
        if !self.left_down {
            return;
        }
        self.pointer = Some(p);
        if self.dragging {
            let source = self.screen.clamp_rect(rect_from(self.press, p));
            let snapped = self.screen.content_bounds(source, self.color_tolerance());
            if snapped.w > 0 && snapped.h > 0 {
                self.measurements.push(Measurement { kind: Kind::Rectangle, bounds: snapped, axis: self.axis, sample: p, source });
            }
        } else if let Some(m) = self.line_at(p, None) {
            self.measurements.push(m);
        }
        self.hover = None;
        self.drag = None;
        self.left_down = false;
        self.dragging = false;
    }

    /// Middle press toggles the axis at the pointer.
    pub fn press_middle(&mut self, p: Point) {
        self.pointer = Some(p);
        self.toggle_axis();
    }

    pub fn wheel(&mut self, p: Point, dir: i32) {
        self.pointer = Some(p);
        self.tolerance = (self.tolerance + dir.signum()).clamp(0, 100);
        self.hover = self.line_at(p, None);
        self.status_until = Some(Instant::now() + STATUS_FOR);
    }

    pub fn status(&self) -> Option<String> {
        self.status_until.filter(|t| Instant::now() < *t).map(|_| format!("Tolerance: {}%", self.tolerance))
    }

    pub fn set_axis(&mut self, axis: Axis) {
        self.axis = axis;
        if let Some(p) = self.pointer {
            self.hover = self.line_at(p, None);
        }
    }

    pub fn toggle_axis(&mut self) {
        self.set_axis(if self.axis == Axis::Horizontal { Axis::Vertical } else { Axis::Horizontal });
    }

    pub fn clear(&mut self) {
        self.measurements.clear();
        if let Some(p) = self.pointer {
            self.hover = self.line_at(p, None);
        }
    }

    /// Arrows: move the last measurement (ROC Nudge).
    pub fn nudge(&mut self, dx: i32, dy: i32) {
        let Some(m) = self.measurements.last().copied() else { return };
        let n = self.measurements.len() - 1;
        match m.kind {
            Kind::Line => {
                let p = self.screen.clamp_point(Point::new(m.sample.x + dx, m.sample.y + dy));
                if let Some(line) = self.line_at(p, Some(m.axis)) {
                    self.measurements[n] = line;
                }
            }
            Kind::Rectangle => {
                let source = self.screen.clamp_keep_size(Rect::new(m.source.x + dx, m.source.y + dy, m.source.w, m.source.h));
                let bounds = self.screen.content_bounds(source, self.color_tolerance());
                self.measurements[n] = Measurement { bounds, source, ..m };
            }
        }
    }

    pub fn text(&self) -> Option<String> {
        self.measurements.last().map(text_of)
    }

    /// Ends a left press that was lost (the window lost the mouse).
    pub fn cancel_press(&mut self) {
        self.left_down = false;
        self.dragging = false;
        self.drag = None;
    }

    /// Right release: removes the measurement under `at` (its shape or label), or closes.
    pub fn release_right(&mut self, at: Pos2, view: &View) -> bool {
        for i in (0..self.measurements.len()).rev() {
            let m = self.measurements[i];
            let shape = match m.kind {
                Kind::Rectangle => view.rect(m.bounds),
                Kind::Line => {
                    let (a, b) = view.line(&m);
                    ERect::from_two_pos(a, b)
                }
            };
            if shape.union(view.label_rect(&m)).expand(HIT_PAD).contains(at) {
                self.measurements.remove(i);
                return false;
            }
        }
        true
    }

    /// Draws everything in one monitor's window.
    pub fn paint(&self, painter: &egui::Painter, view: &View, accent: Color32) {
        let halo_c = halo(accent);
        let halo = Stroke::new(4.0, Color32::from_rgba_unmultiplied(halo_c.r(), halo_c.g(), halo_c.b(), 125));
        let pen = Stroke::new(2.0, accent);
        for m in &self.measurements {
            self.paint_measurement(painter, view, m, accent, halo, pen);
        }
        if let Some(d) = self.drag.filter(|_| self.dragging) {
            let r = view.rect(d);
            painter.rect(r, 0.0, with_alpha(accent, 22), halo, StrokeKind::Middle);
            for s in Shape::dashed_line(&[r.left_top(), r.right_top(), r.right_bottom(), r.left_bottom(), r.left_top()], Stroke::new(1.0, accent), 5.0, 4.0) {
                painter.add(s);
            }
        } else if let Some(h) = &self.hover {
            self.paint_measurement(painter, view, h, accent, halo, pen);
        }
        if let (Some(text), Some(p)) = (self.status(), self.pointer) {
            let at = view.point(p);
            let size = label_size(painter, &text);
            let mut c = pos2(at.x + 16.0 + size.x / 2.0, at.y + 16.0 + size.y / 2.0);
            let d = view.rect(view.desktop);
            if c.x + size.x / 2.0 > d.max.x - 6.0 {
                c.x = at.x - 16.0 - size.x / 2.0;
            }
            if c.y + size.y / 2.0 > d.max.y - 6.0 {
                c.y = at.y - 16.0 - size.y / 2.0;
            }
            label(painter, view, &text, c, accent);
        }
    }

    fn paint_measurement(&self, painter: &egui::Painter, view: &View, m: &Measurement, accent: Color32, halo: Stroke, pen: Stroke) {
        let text = text_of(m);
        match m.kind {
            Kind::Line => {
                let (a, b) = view.line(m);
                painter.line_segment([a, b], halo);
                painter.line_segment([a, b], pen);
                for p in [a, b] {
                    let h = END_CAP / 2.0;
                    let seg = if m.axis == Axis::Horizontal { [pos2(p.x, p.y - h), pos2(p.x, p.y + h)] } else { [pos2(p.x - h, p.y), pos2(p.x + h, p.y)] };
                    painter.line_segment(seg, pen);
                }
            }
            Kind::Rectangle => {
                let r = view.rect(m.bounds);
                painter.rect(r, 0.0, with_alpha(accent, 28), halo, StrokeKind::Middle);
                painter.rect_stroke(r, 0.0, pen, StrokeKind::Middle);
                let c = r.center();
                painter.line_segment([pos2(c.x - CROSS / 2.0, c.y), pos2(c.x + CROSS / 2.0, c.y)], pen);
                painter.line_segment([pos2(c.x, c.y - CROSS / 2.0), pos2(c.x, c.y + CROSS / 2.0)], pen);
            }
        }
        label(painter, view, &text, view.label_center(m, label_size(painter, &text)), accent);
    }
}

/// One monitor's window: where screen pixels land in it.
pub struct View {
    /// The monitor, in screen pixels.
    pub monitor: Rect,
    pub ppp: f32,
    /// The whole virtual screen (ShareX's one window over every monitor), in screen pixels.
    pub desktop: Rect,
}

impl View {
    pub fn point(&self, p: Point) -> Pos2 {
        pos2((p.x - self.monitor.x) as f32 / self.ppp, (p.y - self.monitor.y) as f32 / self.ppp)
    }

    pub fn screen(&self, p: Pos2) -> Point {
        // Pointer positions are whole physical pixels; egui divided them by the scale.
        Point::new(self.monitor.x + (p.x * self.ppp).round() as i32, self.monitor.y + (p.y * self.ppp).round() as i32)
    }

    pub fn rect(&self, r: Rect) -> ERect {
        ERect::from_min_max(self.point(Point::new(r.x, r.y)), self.point(Point::new(r.x + r.w, r.y + r.h)))
    }

    /// ROC GetLineEndpoints.
    pub fn line(&self, m: &Measurement) -> (Pos2, Pos2) {
        let b = m.bounds;
        if m.axis == Axis::Horizontal {
            (self.point(Point::new(b.x, m.sample.y)), self.point(Point::new(b.x + b.w, m.sample.y)))
        } else {
            (self.point(Point::new(m.sample.x, b.y)), self.point(Point::new(m.sample.x, b.y + b.h)))
        }
    }

    /// ROC GetLineLabelCenter / GetRectangleLabelCenter.
    pub fn label_center(&self, m: &Measurement, size: egui::Vec2) -> Pos2 {
        match m.kind {
            Kind::Rectangle => {
                let r = self.rect(m.bounds);
                let y = if r.max.y + 10.0 + size.y <= self.bottom() { r.max.y + 10.0 + size.y / 2.0 } else { r.min.y - 10.0 - size.y / 2.0 };
                pos2(r.center().x, y)
            }
            Kind::Line => {
                let (a, b) = self.line(m);
                let c = pos2((a.x + b.x) / 2.0, (a.y + b.y) / 2.0);
                let (len, covered) = if m.axis == Axis::Horizontal { ((b.x - a.x).abs(), size.x) } else { ((b.y - a.y).abs(), size.y) };
                if len >= covered {
                    return c;
                }
                let gap = 8.0;
                let (below, above) = if m.axis == Axis::Horizontal {
                    let off = END_CAP / 2.0 + gap + size.y / 2.0;
                    (c.y + off, c.y - off)
                } else {
                    let off = gap + size.y / 2.0;
                    (a.y.max(b.y) + off, a.y.min(b.y) - off)
                };
                pos2(c.x, if below + size.y / 2.0 <= self.bottom() - 6.0 { below } else { above })
            }
        }
    }

    fn label_rect(&self, m: &Measurement) -> ERect {
        let size = label_size_static(&text_of(m));
        self.keep_inside(ERect::from_center_size(self.label_center(m, size), size))
    }

    /// The desktop's bottom edge in this window's points.
    fn bottom(&self) -> f32 {
        self.rect(self.desktop).max.y
    }

    /// Kept 6 inside the whole virtual screen, as ShareX's one window keeps them, so a label
    /// shows only on the monitor it is on.
    fn keep_inside(&self, r: ERect) -> ERect {
        let d = self.rect(self.desktop);
        let x = r.min.x.clamp(d.min.x + 6.0, (d.max.x - 6.0 - r.width()).max(d.min.x + 6.0));
        let y = r.min.y.clamp(d.min.y + 6.0, (d.max.y - 6.0 - r.height()).max(d.min.y + 6.0));
        ERect::from_min_size(pos2(x, y), r.size())
    }
}

/// An approximate label size without a painter (hit-testing): 7.2 px per character.
fn label_size_static(text: &str) -> egui::Vec2 {
    vec2(text.chars().count() as f32 * 7.2 + LABEL_PAD.0 * 2.0, 17.0 + LABEL_PAD.1 * 2.0)
}

fn label_size(painter: &egui::Painter, text: &str) -> egui::Vec2 {
    painter.layout_no_wrap(text.to_string(), theme::semibold(LABEL_FONT), Color32::WHITE).size() + vec2(LABEL_PAD.0 * 2.0, LABEL_PAD.1 * 2.0)
}

/// A capsule filled with the accent, its text in white or #111111, kept 6 px inside the window.
fn label(painter: &egui::Painter, view: &View, text: &str, center: Pos2, accent: Color32) {
    let size = label_size(painter, text);
    let r = view.keep_inside(ERect::from_center_size(center, size));
    painter.rect_filled(r, CornerRadius::same((r.height() / 2.0) as u8), accent);
    painter.text(r.center(), Align2::CENTER_CENTER, text, theme::semibold(LABEL_FONT), text_on(accent));
}

fn with_alpha(c: Color32, a: u8) -> Color32 {
    Color32::from_rgba_unmultiplied(c.r(), c.g(), c.b(), a)
}

fn luminance(c: Color32) -> f64 {
    let ch = |v: u8| {
        let s = v as f64 / 255.0;
        if s <= 0.03928 {
            s / 12.92
        } else {
            ((s + 0.055) / 1.055).powf(2.4)
        }
    };
    0.2126 * ch(c.r()) + 0.7152 * ch(c.g()) + 0.0722 * ch(c.b())
}

fn contrast(a: Color32, b: Color32) -> f64 {
    let (x, y) = (luminance(a), luminance(b));
    (x.max(y) + 0.05) / (x.min(y) + 0.05)
}

/// AccentPalette.GetHaloColor: black or white, whichever contrasts more with the accent.
pub fn halo(accent: Color32) -> Color32 {
    if contrast(accent, Color32::BLACK) >= contrast(accent, Color32::WHITE) {
        Color32::BLACK
    } else {
        Color32::WHITE
    }
}

/// AccentPalette.GetTextColorOn: white or #111111.
pub fn text_on(accent: Color32) -> Color32 {
    let dark = Color32::from_rgb(0x11, 0x11, 0x11);
    if contrast(Color32::WHITE, accent) >= contrast(dark, accent) {
        Color32::WHITE
    } else {
        dark
    }
}

/// The accent the ruler draws in (ShareX.Color.Accent.Start).
pub fn accent(dark: bool) -> Color32 {
    Sx::of(dark).accent
}

/// The open Measure windows: the measurements, and each monitor's part of the screenshot.
pub struct Session {
    pub ruler: Ruler,
    pub monitors: Vec<Rect>,
    slices: Vec<std::sync::Arc<Bitmap>>,
    tex: Vec<Option<egui::TextureId>>,
}

impl Session {
    /// `bitmap` is the whole virtual screen `desktop`; `monitors` get one window each.
    pub fn new(desktop: Rect, bitmap: &Bitmap, monitors: Vec<Rect>) -> Self {
        let slices = monitors.iter().map(|m| std::sync::Arc::new(bitmap.crop(Rect::new(m.x - desktop.x, m.y - desktop.y, m.w, m.h)))).collect();
        let tex = vec![None; monitors.len()];
        Self { ruler: Ruler::new(ScreenBuf::new(desktop, bitmap)), monitors, slices, tex }
    }

    /// Monitor `i`'s window. Returns what the app must do, and whether every window must redraw
    /// (the measurements are shared).
    pub fn ui(&mut self, i: usize, ui: &mut egui::Ui, gpu: &mut crate::editor::Gpu, dark: bool) -> (Vec<RulerAction>, bool) {
        let Some(monitor) = self.monitors.get(i).copied() else { return (Vec::new(), false) };
        let full = ui.max_rect();
        if self.tex[i].is_none() {
            self.tex[i] = gpu.upload(&self.slices[i], true);
        }
        let p = ui.painter().clone();
        if let Some(t) = self.tex[i] {
            p.image(t, full, ERect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0)), Color32::WHITE);
        }
        let view = View { monitor, ppp: ui.ctx().pixels_per_point(), desktop: self.ruler.screen.bounds };
        let _ = ui.interact(full, ui.scope_id().with("ruler"), egui::Sense::click_and_drag());
        ui.ctx().set_cursor_icon(egui::CursorIcon::Crosshair);
        let r = &mut self.ruler;
        let before = (r.measurements.clone(), r.hover, r.axis, r.tolerance, r.drag);
        let mut out = Vec::new();
        let events = ui.input(|inp| (inp.events.clone(), inp.modifiers.shift));
        let step = if events.1 { 10 } else { 1 };
        for e in events.0 {
            match e {
                egui::Event::PointerMoved(at) => r.pointer_moved(view.screen(at)),
                egui::Event::PointerButton { pos, button, pressed, .. } => match (button, pressed) {
                    (egui::PointerButton::Primary, true) => r.press_left(view.screen(pos)),
                    (egui::PointerButton::Primary, false) => r.release_left(view.screen(pos)),
                    (egui::PointerButton::Middle, true) => r.press_middle(view.screen(pos)),
                    (egui::PointerButton::Secondary, false) => {
                        if r.release_right(pos, &view) {
                            out.push(RulerAction::Close);
                        }
                    }
                    _ => {}
                },
                egui::Event::MouseWheel { delta, .. } if delta.y != 0.0 => {
                    if let Some(at) = ui.ctx().pointer_latest_pos() {
                        r.wheel(view.screen(at), if delta.y > 0.0 { 1 } else { -1 });
                    }
                }
                egui::Event::Copy => {
                    if let Some(t) = r.text() {
                        out.push(RulerAction::CopyText(t));
                    }
                }
                egui::Event::Key { key, pressed: true, .. } => match key {
                    egui::Key::ArrowLeft => r.nudge(-step, 0),
                    egui::Key::ArrowRight => r.nudge(step, 0),
                    egui::Key::ArrowUp => r.nudge(0, -step),
                    egui::Key::ArrowDown => r.nudge(0, step),
                    egui::Key::H => r.set_axis(Axis::Horizontal),
                    egui::Key::V => r.set_axis(Axis::Vertical),
                    egui::Key::Space => r.toggle_axis(),
                    egui::Key::Delete => r.clear(),
                    egui::Key::Escape => out.push(RulerAction::Close),
                    _ => {}
                },
                egui::Event::WindowFocused(false) => r.cancel_press(),
                _ => {}
            }
        }
        r.paint(&p, &view, accent(dark));
        if r.status().is_some() {
            ui.ctx().request_repaint_after(Duration::from_millis(100));
        }
        let changed = before != (r.measurements.clone(), r.hover, r.axis, r.tolerance, r.drag);
        (out, changed)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A white 100 x 60 screen at (-50, 10) with a black 20 x 10 box at (10, 20) local.
    fn screen() -> ScreenBuf {
        let mut b = Bitmap::filled(100, 60, [255, 255, 255, 255]);
        for y in 20..30 {
            for x in 10..30 {
                b.set_pixel(x, y, [0, 0, 0, 255]);
            }
        }
        ScreenBuf::new(Rect::new(-50, 10, 100, 60), &b)
    }

    #[test]
    fn runs_and_tolerance() {
        let s = screen();
        // Along the box's row: the black run is 20 px.
        assert_eq!(s.color_run(Point::new(-35, 35), true, 0), Rect::new(-40, 35, 20, 1));
        assert_eq!(s.color_run(Point::new(-35, 35), false, 0), Rect::new(-35, 30, 1, 10));
        // White run across the whole row above the box.
        assert_eq!(s.color_run(Point::new(0, 12), true, 0), Rect::new(-50, 12, 100, 1));
        assert!(close(0x101010, 0x121212, 6) && !close(0x101010, 0x121212, 5));
        let mut r = Ruler::new(screen());
        r.tolerance = 100;
        assert_eq!(r.color_tolerance(), 255);
        r.tolerance = 50;
        assert_eq!(r.color_tolerance(), 128);
    }

    #[test]
    fn rectangles_snap_to_content() {
        let s = screen();
        assert_eq!(s.content_bounds(Rect::new(-48, 15, 60, 40), 0), Rect::new(-40, 30, 20, 10));
        // All one colour: the selection stays.
        assert_eq!(s.content_bounds(Rect::new(10, 12, 20, 5), 0), Rect::new(10, 12, 20, 5));
        assert_eq!(s.clamp_rect(Rect::new(-80, 0, 50, 20)), Rect::new(-50, 10, 20, 10));
        assert_eq!(s.clamp_keep_size(Rect::new(40, 60, 20, 20)), Rect::new(30, 50, 20, 20));
    }

    #[test]
    fn clicks_drags_and_keys() {
        let mut r = Ruler::new(screen());
        r.pointer_moved(Point::new(-35, 35));
        assert_eq!(r.hover.map(|m| m.bounds.w), Some(20));
        r.press_left(Point::new(-35, 35));
        r.release_left(Point::new(-35, 35));
        assert_eq!(r.text().as_deref(), Some("20 px"));
        r.toggle_axis();
        r.press_left(Point::new(-35, 35));
        r.release_left(Point::new(-34, 36));
        assert_eq!(r.text().as_deref(), Some("10 px"));
        // A drag snaps to the box.
        r.press_left(Point::new(-48, 15));
        r.pointer_moved(Point::new(10, 50));
        r.release_left(Point::new(10, 50));
        assert_eq!(r.text().as_deref(), Some("20 × 10 px"));
        r.nudge(1, 0);
        assert_eq!(r.measurements.last().unwrap().source.x, -47);
        r.clear();
        assert!(r.measurements.is_empty());
        r.wheel(Point::new(0, 12), 1);
        assert_eq!(r.status().as_deref(), Some("Tolerance: 1%"));
    }

    #[test]
    fn labels_stay_on_their_monitor_and_rounding_is_sharex() {
        // Two 100 px monitors side by side; a line on the right one.
        let desktop = Rect::new(0, 0, 200, 60);
        let left = View { monitor: Rect::new(0, 0, 100, 60), ppp: 1.0, desktop };
        let m = Measurement { kind: Kind::Line, bounds: Rect::new(150, 30, 40, 1), axis: Axis::Horizontal, sample: Point::new(160, 30), source: Rect::new(0, 0, 0, 0) };
        // In the left window's points the label is past its right edge, so it is not drawn there.
        assert!(left.label_rect(&m).min.x >= 100.0, "{:?}", left.label_rect(&m));
        // 1.75x: a whole pixel comes back as itself.
        let v = View { monitor: Rect::new(0, 0, 4000, 60), ppp: 1.75, desktop };
        for x in [31, 63, 1999] {
            assert_eq!(v.screen(v.point(Point::new(x, 0))).x, x);
        }
        let mut r = Ruler::new(screen());
        r.tolerance = 30;
        assert_eq!(r.color_tolerance(), 76);
        r.tolerance = 70;
        assert_eq!(r.color_tolerance(), 178);
    }

    #[test]
    fn colours_as_accent_palette() {
        let a = Color32::from_rgb(0x09, 0xAA, 0xFF);
        assert_eq!(halo(a), Color32::BLACK);
        assert_eq!(text_on(a), Color32::from_rgb(0x11, 0x11, 0x11));
        assert_eq!(text_on(Color32::from_rgb(0x20, 0x20, 0x60)), Color32::WHITE);
    }
}
