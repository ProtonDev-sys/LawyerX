//! The capture overlay: a frozen image of every monitor, on which the user picks a region.
//!
//! One window per monitor shows that monitor's frame straight from the GPU. All
//! selection state lives in `Session` in physical virtual-desktop pixels, so a drag can
//! start on one monitor and end on another, and so the result is pixel-exact whatever
//! each monitor's scale factor is.

use crate::theme::{self, Palette, ACCENT};
use egui::{pos2, vec2, Align2, Color32, CornerRadius, Pos2, Rect as ERect, Stroke, StrokeKind, TextureId};
use lx_core::{Point, Rect};
use lx_platform::{MonitorInfo, WindowInfo};

/// What the user asked the overlay for.
#[derive(Clone, Debug, PartialEq)]
pub enum Outcome {
    Cancelled,
    Region(Rect),
    /// Copy this colour value (already formatted) instead of an image.
    Color(String),
    /// Capture this area and pin it to the screen.
    Pin(Rect),
}

/// What the selected area will be used for.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub enum Purpose {
    #[default]
    Screenshot,
    Record,
    RecordGif,
}

pub struct Session {
    pub purpose: Purpose,
    pub monitors: Vec<MonitorInfo>,
    pub windows: Vec<WindowInfo>,
    /// Colour of the frozen frame under the pointer, with the position it was read at.
    /// The host reads this single pixel from the GPU when the pointer moves, which is
    /// far cheaper than copying whole frames to memory for a readout.
    pub pixel: Option<(Point, [u8; 4])>,
    pub cursor: Point,
    anchor: Option<Point>,
    dragged: bool,
    pub selection: Option<Rect>,
    pub outcome: Option<Outcome>,
    pub zoom: f32,
    /// Bumped whenever something changed that every overlay window must redraw.
    pub revision: u64,
}

const DRAG_THRESHOLD: i32 = 3;
const LOUPE_CELLS: i32 = 15;

impl Session {
    pub fn new(monitors: Vec<MonitorInfo>, cursor: Point) -> Self {
        Self {
            monitors,
            windows: Vec::new(),
            pixel: None,
            cursor,
            anchor: None,
            dragged: false,
            selection: None,
            outcome: None,
            zoom: 8.0,
            revision: 0,
            purpose: Purpose::Screenshot,
        }
    }

    fn desktop(&self) -> Rect {
        self.monitors.iter().fold(Rect::default(), |a, m| a.union(&m.rect))
    }

    fn monitor_at(&self, p: Point) -> Option<&MonitorInfo> {
        self.monitors.iter().find(|m| m.rect.contains(p))
    }

    /// The thing a plain click would capture: the topmost window under the cursor,
    /// clipped to the desktop, or else the monitor under the cursor.
    pub fn snap_target(&self) -> Option<Rect> {
        let desktop = self.desktop();
        if let Some(w) = self.windows.iter().find(|w| w.rect.contains(self.cursor)) {
            return w.rect.intersect(&desktop);
        }
        self.monitor_at(self.cursor).map(|m| m.rect)
    }

    /// The rectangle currently highlighted: the drag selection, or the snap target.
    pub fn active(&self) -> Option<Rect> {
        if self.dragged {
            self.selection
        } else if self.anchor.is_none() {
            self.snap_target()
        } else {
            None
        }
    }

    pub fn pixel_at(&self, p: Point) -> Option<[u8; 4]> {
        self.pixel.filter(|(at, _)| *at == p).map(|(_, px)| px)
    }

    fn set_cursor(&mut self, p: Point) {
        if p == self.cursor {
            return;
        }
        // Holding space moves the whole selection instead of resizing it.
        self.cursor = p;
        if let Some(a) = self.anchor {
            if !self.dragged && ((p.x - a.x).abs() > DRAG_THRESHOLD || (p.y - a.y).abs() > DRAG_THRESHOLD) {
                self.dragged = true;
            }
            if self.dragged {
                self.selection = Rect::from_corners(a, p).intersect(&self.desktop());
            }
        }
        self.revision += 1;
    }

    fn press(&mut self) {
        self.anchor = Some(self.cursor);
        self.dragged = false;
        self.selection = None;
        self.revision += 1;
    }

    fn release(&mut self) {
        let Some(_) = self.anchor.take() else { return };
        if self.dragged {
            if let Some(sel) = self.selection {
                self.outcome = Some(Outcome::Region(sel));
            }
        } else if let Some(t) = self.snap_target() {
            self.outcome = Some(Outcome::Region(t));
        }
        self.dragged = false;
        self.revision += 1;
    }

    fn cancel_or_back(&mut self) {
        if self.anchor.is_some() {
            // First escape abandons the drag, the second closes the overlay.
            self.anchor = None;
            self.dragged = false;
            self.selection = None;
        } else {
            self.outcome = Some(Outcome::Cancelled);
        }
        self.revision += 1;
    }

    fn move_anchor(&mut self, dx: i32, dy: i32) {
        if let Some(a) = &mut self.anchor {
            a.x += dx;
            a.y += dy;
        }
    }
}

fn hex(c: [u8; 4]) -> String {
    format!("#{:02X}{:02X}{:02X}", c[2], c[1], c[0])
}

/// Textures of one monitor's frozen frame: smooth for the full view, nearest for the loupe.
#[derive(Clone, Copy)]
pub struct FrameTex {
    pub linear: TextureId,
    pub nearest: TextureId,
}

/// Requests the window host must carry out, because egui cannot.
#[derive(Default)]
pub struct Effects {
    /// Move the OS cursor by this many pixels (arrow-key nudging).
    pub nudge: Option<(i32, i32)>,
}

/// Draws one monitor's overlay window and feeds its input into the session.
pub fn draw(ui: &mut egui::Ui, s: &mut Session, monitor: &MonitorInfo, tex: Option<FrameTex>, fx: &mut Effects) {
    let ppp = ui.ctx().pixels_per_point();
    let origin = monitor.rect;
    let full = ui.max_rect();
    let to_local = |p: Point| -> Pos2 { pos2((p.x - origin.x) as f32 / ppp, (p.y - origin.y) as f32 / ppp) };
    let rect_local = |r: Rect| -> ERect { ERect::from_min_max(to_local(Point::new(r.x, r.y)), to_local(Point::new(r.right(), r.bottom()))) };

    // ---- input ----
    let (pos, pressed, released, secondary, scroll, space, keys) = ui.input(|i| {
        let mut nudge = (0, 0);
        let step = if i.modifiers.shift { 10 } else { 1 };
        for (key, dx, dy) in [
            (egui::Key::ArrowLeft, -1, 0),
            (egui::Key::ArrowRight, 1, 0),
            (egui::Key::ArrowUp, 0, -1),
            (egui::Key::ArrowDown, 0, 1),
        ] {
            if i.key_pressed(key) {
                nudge = (nudge.0 + dx * step, nudge.1 + dy * step);
            }
        }
        (
            i.pointer.latest_pos(),
            i.pointer.primary_pressed(),
            i.pointer.primary_released(),
            i.pointer.secondary_pressed(),
            i.smooth_scroll_delta.y,
            i.key_down(egui::Key::Space),
            (i.key_pressed(egui::Key::Escape), i.key_pressed(egui::Key::Enter), i.key_pressed(egui::Key::C), nudge, i.key_pressed(egui::Key::P)),
        )
    });
    let (escape, enter, copy_colour, nudge, pin) = keys;

    if let Some(pos) = pos {
        let p = Point::new(origin.x + (pos.x * ppp).round() as i32, origin.y + (pos.y * ppp).round() as i32);
        if space && s.anchor.is_some() {
            s.move_anchor(p.x - s.cursor.x, p.y - s.cursor.y);
        }
        s.set_cursor(p);
    }
    if pressed {
        s.press();
    }
    if released {
        s.release();
    }
    if secondary || escape {
        s.cancel_or_back();
    }
    if enter {
        if let Some(r) = s.active() {
            s.outcome = Some(Outcome::Region(r));
        }
    }
    if pin && s.purpose == Purpose::Screenshot {
        if let Some(r) = s.active() {
            s.outcome = Some(Outcome::Pin(r));
        }
    }
    if copy_colour {
        if let Some(c) = s.pixel_at(s.cursor) {
            s.outcome = Some(Outcome::Color(hex(c)));
        }
    }
    if scroll != 0.0 {
        s.zoom = (s.zoom * if scroll > 0.0 { 1.25 } else { 0.8 }).clamp(3.0, 24.0);
        s.revision += 1;
    }
    if nudge != (0, 0) {
        fx.nudge = Some(nudge);
    }
    ui.ctx().set_cursor_icon(egui::CursorIcon::Crosshair);

    // ---- paint ----
    let painter = ui.painter().clone();
    if let Some(t) = tex {
        painter.image(t.linear, full, ERect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0)), Color32::WHITE);
    }

    let dim = Color32::from_black_alpha(112);
    let active = s.active();
    let hole = active.and_then(|a| a.intersect(&origin)).map(rect_local);
    match hole {
        Some(h) => {
            // Four bands around the hole, so the selected pixels are never blended over.
            painter.rect_filled(ERect::from_min_max(full.min, pos2(full.max.x, h.min.y)), 0.0, dim);
            painter.rect_filled(ERect::from_min_max(pos2(full.min.x, h.max.y), full.max), 0.0, dim);
            painter.rect_filled(ERect::from_min_max(pos2(full.min.x, h.min.y), pos2(h.min.x, h.max.y)), 0.0, dim);
            painter.rect_filled(ERect::from_min_max(pos2(h.max.x, h.min.y), pos2(full.max.x, h.max.y)), 0.0, dim);
        }
        None => {
            painter.rect_filled(full, 0.0, dim);
        }
    }

    let cursor_here = origin.contains(s.cursor);
    let c = to_local(s.cursor);

    // Guides through the cursor, drawn on every monitor so they read as one line.
    let guide = Stroke::new(1.0, Color32::from_white_alpha(46));
    if s.cursor.y >= origin.y && s.cursor.y < origin.bottom() {
        painter.hline(full.x_range(), c.y + 0.5 / ppp, guide);
    }
    if s.cursor.x >= origin.x && s.cursor.x < origin.right() {
        painter.vline(c.x + 0.5 / ppp, full.y_range(), guide);
    }

    if let Some(a) = active {
        let r = rect_local(a);
        let dragging = s.dragged;
        let stroke = Stroke::new(if dragging { 1.5 } else { 1.0 }, if dragging { ACCENT } else { ACCENT.gamma_multiply(0.85) });
        painter.rect_stroke(r, 0.0, stroke, StrokeKind::Outside);

        // Size badge, anchored to the selection's top-left on the monitor that holds it.
        let anchor_px = Point::new(a.x, a.y);
        if origin.contains(anchor_px) || (a.intersect(&origin).is_some() && !s.monitors.iter().any(|m| m.rect.contains(anchor_px))) {
            let text = format!("{} × {}", a.w, a.h);
            let galley = painter.layout_no_wrap(text, theme::mono(12.0), Color32::WHITE);
            let pad = vec2(7.0, 3.0);
            let size = galley.size() + pad * 2.0;
            let mut at = pos2(r.min.x.max(full.min.x), r.min.y - size.y - 6.0);
            if at.y < full.min.y + 4.0 {
                at.y = r.min.y.max(full.min.y) + 6.0;
                at.x += 6.0;
            }
            at.x = at.x.min(full.max.x - size.x - 4.0);
            let badge = ERect::from_min_size(at, size);
            painter.rect_filled(badge, CornerRadius::same(4), Color32::from_rgba_unmultiplied(14, 15, 17, 235));
            painter.galley(badge.min + pad, galley, Color32::WHITE);
        }
    }

    if cursor_here {
        if let Some(t) = tex {
            draw_loupe(&painter, s, monitor, t, c, full, ppp);
        }
        draw_hint(&painter, s, full);
    }
}

fn draw_loupe(painter: &egui::Painter, s: &Session, monitor: &MonitorInfo, tex: FrameTex, c: Pos2, full: ERect, ppp: f32) {
    let p = Palette::dark();
    // Snap the cell size to whole physical pixels so the magnified grid is exact.
    let cell = (s.zoom * ppp).round().max(2.0) / ppp;
    let side = cell * LOUPE_CELLS as f32;
    let info_h = 40.0;
    let size = vec2(side, side + info_h);
    let gap = 20.0;
    let mut at = pos2(c.x + gap, c.y + gap);
    if at.x + size.x > full.max.x - 8.0 {
        at.x = c.x - gap - size.x;
    }
    if at.y + size.y > full.max.y - 8.0 {
        at.y = c.y - gap - size.y;
    }
    // Align to the pixel grid for crisp edges.
    at = pos2((at.x * ppp).round() / ppp, (at.y * ppp).round() / ppp);
    let outer = ERect::from_min_size(at, size);
    let view = ERect::from_min_size(at, vec2(side, side));

    painter.rect_filled(outer.expand(1.0), CornerRadius::same(7), Color32::from_black_alpha(160));
    painter.rect_filled(outer, CornerRadius::same(6), p.bg1);

    let half = LOUPE_CELLS / 2;
    let (mw, mh) = (monitor.rect.w as f32, monitor.rect.h as f32);
    let lx = (s.cursor.x - monitor.rect.x - half) as f32;
    let ly = (s.cursor.y - monitor.rect.y - half) as f32;
    let uv = ERect::from_min_max(pos2(lx / mw, ly / mh), pos2((lx + LOUPE_CELLS as f32) / mw, (ly + LOUPE_CELLS as f32) / mh));
    painter.with_clip_rect(view).image(tex.nearest, view, uv, Color32::WHITE);

    if cell >= 6.0 {
        let grid = Stroke::new(1.0 / ppp, Color32::from_black_alpha(40));
        for i in 1..LOUPE_CELLS {
            let o = i as f32 * cell;
            painter.vline(view.min.x + o, view.y_range(), grid);
            painter.hline(view.x_range(), view.min.y + o, grid);
        }
    }
    let centre = ERect::from_min_size(view.min + vec2(half as f32 * cell, half as f32 * cell), vec2(cell, cell));
    painter.rect_stroke(centre, 0.0, Stroke::new(1.0, Color32::BLACK), StrokeKind::Outside);
    painter.rect_stroke(centre.expand(1.0), 0.0, Stroke::new(1.0, ACCENT), StrokeKind::Outside);

    let info = ERect::from_min_max(pos2(outer.min.x, view.max.y), outer.max);
    painter.hline(info.x_range(), info.min.y, Stroke::new(1.0, p.line));
    let colour = s.pixel_at(s.cursor);
    let swatch = ERect::from_min_size(info.min + vec2(8.0, 9.0), vec2(22.0, 22.0));
    if let Some(col) = colour {
        painter.rect_filled(swatch, CornerRadius::same(4), Color32::from_rgb(col[2], col[1], col[0]));
    }
    painter.rect_stroke(swatch, CornerRadius::same(4), Stroke::new(1.0, p.line_strong), StrokeKind::Inside);
    let tx = swatch.max.x + 8.0;
    painter.text(
        pos2(tx, info.min.y + 6.0),
        Align2::LEFT_TOP,
        colour.map(hex).unwrap_or_else(|| "·······".into()),
        theme::mono(12.0),
        p.text,
    );
    painter.text(
        pos2(tx, info.min.y + 21.0),
        Align2::LEFT_TOP,
        format!("{}, {}", s.cursor.x, s.cursor.y),
        theme::mono(11.0),
        p.dim,
    );
}

fn draw_hint(painter: &egui::Painter, s: &Session, full: ERect) {
    let p = Palette::dark();
    let parts: &[(&str, &str)] = if s.anchor.is_some() {
        &[("Release", "capture"), ("Space", "move"), ("Esc", "back")]
    } else {
        match s.purpose {
            Purpose::Screenshot => &[("Drag", "region"), ("Click", "window"), ("P", "pin"), ("C", "copy colour"), ("Esc", "cancel")],
            Purpose::Record => &[("Drag", "area to record"), ("Click", "window or screen"), ("Esc", "cancel")],
            Purpose::RecordGif => &[("Drag", "area for a GIF"), ("Click", "window or screen"), ("Esc", "cancel")],
        }
    };
    let key_font = theme::mono(11.0);
    let label_font = theme::ui(12.0);
    let mut widths = Vec::new();
    let mut total = 0.0;
    for (k, l) in parts {
        let kg = painter.layout_no_wrap((*k).to_string(), key_font.clone(), p.text);
        let lg = painter.layout_no_wrap((*l).to_string(), label_font.clone(), p.dim);
        total += kg.size().x + 10.0 + 6.0 + lg.size().x + 16.0;
        widths.push((kg, lg));
    }
    total -= 16.0;
    let h = 30.0;
    let bar = ERect::from_center_size(pos2(full.center().x, full.max.y - 56.0), vec2(total + 24.0, h));
    painter.rect_filled(bar, CornerRadius::same(8), Color32::from_rgba_unmultiplied(14, 15, 17, 232));
    painter.rect_stroke(bar, CornerRadius::same(8), Stroke::new(1.0, Color32::from_white_alpha(18)), StrokeKind::Inside);
    let mut x = bar.min.x + 12.0;
    for (kg, lg) in widths {
        let kw = kg.size().x + 10.0;
        let key = ERect::from_min_size(pos2(x, bar.center().y - 9.0), vec2(kw, 18.0));
        painter.rect_filled(key, CornerRadius::same(4), p.bg3);
        painter.galley(pos2(key.min.x + 5.0, key.center().y - kg.size().y / 2.0), kg, p.text);
        x += kw + 6.0;
        let lw = lg.size().x;
        painter.galley(pos2(x, bar.center().y - lg.size().y / 2.0), lg, p.dim);
        x += lw + 16.0;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn monitors() -> Vec<MonitorInfo> {
        let m = |id: &str, x: i32| MonitorInfo { id: id.into(), rect: Rect::new(x, 0, 2560, 1440), scale: 1.25, primary: x == 0, hdr: false, refresh_hz: 60.0 };
        vec![m("L", -2560), m("C", 0), m("R", 2560)]
    }

    fn window(x: i32, y: i32, w: i32, h: i32) -> WindowInfo {
        WindowInfo { id: 1, rect: Rect::new(x, y, w, h), title: String::new(), app: String::new(), pid: 0 }
    }

    #[test]
    fn click_without_drag_captures_window_under_cursor() {
        let mut s = Session::new(monitors(), Point::new(500, 500));
        s.windows = vec![window(100, 100, 800, 600), window(0, 0, 2560, 1440)];
        s.press();
        s.set_cursor(Point::new(501, 501)); // jitter below the drag threshold
        s.release();
        assert_eq!(s.outcome, Some(Outcome::Region(Rect::new(100, 100, 800, 600))));
    }

    #[test]
    fn click_on_empty_desktop_captures_the_monitor() {
        let mut s = Session::new(monitors(), Point::new(-100, 50));
        s.press();
        s.release();
        assert_eq!(s.outcome, Some(Outcome::Region(Rect::new(-2560, 0, 2560, 1440))));
    }

    #[test]
    fn drag_spans_monitors_and_is_pixel_inclusive() {
        let mut s = Session::new(monitors(), Point::new(-10, 10));
        s.press();
        s.set_cursor(Point::new(9, 29));
        s.release();
        assert_eq!(s.outcome, Some(Outcome::Region(Rect::new(-10, 10, 20, 20))));
    }

    #[test]
    fn drag_is_clipped_to_the_desktop() {
        let mut s = Session::new(monitors(), Point::new(10, 10));
        s.press();
        s.set_cursor(Point::new(100, 5000));
        s.release();
        assert_eq!(s.outcome, Some(Outcome::Region(Rect::new(10, 10, 91, 1430))));
    }

    #[test]
    fn escape_first_abandons_drag_then_cancels() {
        let mut s = Session::new(monitors(), Point::new(10, 10));
        s.press();
        s.set_cursor(Point::new(200, 200));
        s.cancel_or_back();
        assert_eq!(s.outcome, None);
        assert_eq!(s.selection, None);
        s.cancel_or_back();
        assert_eq!(s.outcome, Some(Outcome::Cancelled));
    }

    #[test]
    fn window_partly_off_screen_is_clipped() {
        let mut s = Session::new(monitors(), Point::new(2600, 1400));
        s.windows = vec![window(2500, 1300, 4000, 400)];
        assert_eq!(s.snap_target(), Some(Rect::new(2500, 1300, 2620, 140)));
    }
}
