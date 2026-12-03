//! The capture overlay: a frozen image of every monitor, on which the user picks a region.
//!
//! One window per monitor shows that monitor's frame straight from the GPU. All
//! selection state lives in `Session` in physical virtual-desktop pixels, so a drag can
//! start on one monitor and end on another, and so the result is pixel-exact whatever
//! each monitor's scale factor is.

use crate::theme;
use egui::{pos2, vec2, Color32, Pos2, Rect as ERect, Stroke, StrokeKind, TextureId};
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
    /// Copy this text (a ruler measurement).
    Text(String),
}

/// What the selected area will be used for.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub enum Purpose {
    #[default]
    Screenshot,
    Record,
    RecordGif,
    /// The area is pinned to the screen.
    Pin,
    /// The text in the area is read and copied.
    Ocr,
    /// QR codes in the area are read and copied.
    QrCode,
    /// The area (or window) is scrolled and captured whole.
    Scroll,
    /// A click copies the colour under the pointer; there is no selection.
    ColorPicker,
    /// Drag to measure; the measurement stays until the next drag, Enter or C copies it.
    Ruler,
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
    /// The hotkey list is shown (F1).
    pub tips: bool,
    /// The last ruler measurement: from and to, in desktop pixels.
    pub measured: Option<(Point, Point)>,
}

const DRAG_THRESHOLD: i32 = 3;
/// ShareX's magnifier: 15 pixels across, each drawn 10 px wide.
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
            zoom: 10.0,
            revision: 0,
            purpose: Purpose::Screenshot,
            tips: false,
            measured: None,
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
        if self.purpose == Purpose::ColorPicker {
            None
        } else if self.purpose == Purpose::Ruler {
            if self.dragged { self.selection } else { self.measured.map(|(a, b)| Rect::from_corners(a, b)) }
        } else if self.dragged {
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
        let Some(anchor) = self.anchor.take() else { return };
        if self.purpose == Purpose::Ruler {
            if self.dragged {
                self.measured = Some((anchor, self.cursor));
            }
        } else if self.purpose == Purpose::ColorPicker {
            if let Some(c) = self.pixel_at(self.cursor) {
                self.outcome = Some(Outcome::Color(hex(c)));
            }
        } else if self.dragged {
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

/// Width, height, length and angle of a ruler line from `a` to `b` (pixels inclusive, angle
/// counter-clockwise from the right, as on paper).
pub fn ruler_text(a: Point, b: Point) -> String {
    let r = Rect::from_corners(a, b);
    let (dx, dy) = ((b.x - a.x) as f64, (b.y - a.y) as f64);
    let length = (dx * dx + dy * dy).sqrt();
    let angle = (-dy).atan2(dx).to_degrees();
    format!("W: {} H: {} Length: {:.1} px Angle: {:.1}°", r.w, r.h, length, angle)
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
///
/// The look follows ShareX's region capture: a light dim, the selection with a black line
/// under marching white dashes, blue information labels in Verdana, and a round magnifier
/// beside the pointer.
pub fn draw(ui: &mut egui::Ui, s: &mut Session, monitor: &MonitorInfo, tex: Option<FrameTex>, fx: &mut Effects) {
    let ppp = ui.ctx().pixels_per_point();
    let origin = monitor.rect;
    let full = ui.max_rect();
    let to_local = |p: Point| -> Pos2 { pos2((p.x - origin.x) as f32 / ppp, (p.y - origin.y) as f32 / ppp) };
    let rect_local = |r: Rect| -> ERect { ERect::from_min_max(to_local(Point::new(r.x, r.y)), to_local(Point::new(r.right(), r.bottom()))) };

    // ---- input ----
    let (pos, pressed, released, secondary, scroll, space, keys, time) = ui.input(|i| {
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
            (i.key_pressed(egui::Key::Escape), i.key_pressed(egui::Key::Enter), i.key_pressed(egui::Key::C), nudge, i.key_pressed(egui::Key::P), i.key_pressed(egui::Key::F1)),
            i.time,
        )
    });
    let (escape, enter, copy_colour, nudge, pin, f1) = keys;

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
    // Ruler: Enter or C copies the measurement (the line being drawn, else the last one).
    let ruler_line = if s.purpose == Purpose::Ruler { s.anchor.filter(|_| s.dragged).map(|a| (a, s.cursor)).or(s.measured) } else { None };
    if s.purpose == Purpose::Ruler && (enter || copy_colour) {
        if let Some((a, b)) = ruler_line {
            s.outcome = Some(Outcome::Text(ruler_text(a, b)));
        }
    } else if enter {
        if let Some(r) = s.active() {
            s.outcome = Some(Outcome::Region(r));
        } else if s.purpose == Purpose::ColorPicker {
            if let Some(c) = s.pixel_at(s.cursor) {
                s.outcome = Some(Outcome::Color(hex(c)));
            }
        }
    }
    if pin && s.purpose == Purpose::Screenshot {
        if let Some(r) = s.active() {
            s.outcome = Some(Outcome::Pin(r));
        }
    }
    if copy_colour && s.purpose != Purpose::Ruler {
        if let Some(c) = s.pixel_at(s.cursor) {
            s.outcome = Some(Outcome::Color(hex(c)));
        }
    }
    if f1 {
        s.tips = !s.tips;
        s.revision += 1;
    }
    if scroll != 0.0 {
        s.zoom = (s.zoom * if scroll > 0.0 { 1.25 } else { 0.8 }).clamp(4.0, 24.0);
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

    // ShareX dims the screen by 20 % and leaves the active area clear.
    let dim = Color32::from_black_alpha(51);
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

    let desktop = s.desktop();
    let cursor_here = origin.contains(s.cursor);
    let c = to_local(s.cursor);

    if let Some(a) = active {
        let r = rect_local(a).expand(0.5 / ppp);
        let path = [r.left_top(), r.right_top(), r.right_bottom(), r.left_bottom(), r.left_top()];
        let px = 1.0 / ppp;
        painter.add(egui::Shape::line(path.to_vec(), Stroke::new(px, Color32::BLACK)));
        // The dashes march while a selection is being drawn, at ShareX's 15 px a second.
        let offset = if s.dragged { (time as f32 * 15.0) % 10.0 } else { 0.0 };
        painter.extend(egui::Shape::dashed_line_with_offset(&path, Stroke::new(px, Color32::WHITE), &[5.0], &[5.0], offset));
        if s.dragged {
            ui.ctx().request_repaint_after(std::time::Duration::from_millis(33));
        }
        if let Some((p, q)) = ruler_line {
            let (lp, lq) = (to_local(p), to_local(q));
            painter.line_segment([lp, lq], Stroke::new(3.0 / ppp, Color32::BLACK));
            painter.line_segment([lp, lq], Stroke::new(1.0 / ppp, Color32::WHITE));
        }

        // "X: Y: W: H:" above the area's top-left, on the monitor that holds that corner.
        let anchor_px = Point::new(a.x, a.y);
        if origin.contains(anchor_px) || (a.intersect(&origin).is_some() && !s.monitors.iter().any(|m| m.rect.contains(anchor_px))) {
            let text = match ruler_line {
                Some((p, q)) => ruler_text(p, q),
                None => format!("X: {} Y: {} W: {} H: {}", a.x - desktop.x, a.y - desktop.y, a.w, a.h),
            };
            let size = info_size(&painter, &text);
            let mut at = pos2(r.min.x.max(full.min.x), r.min.y - size.y - 3.0);
            if at.y < full.min.y + 2.0 {
                at = pos2(r.min.x.max(full.min.x) + 3.0, r.min.y.max(full.min.y) + 3.0);
            }
            info_box(&painter, &text, at, full);
        }
    }

    if cursor_here {
        let mut lines = format!("X: {} Y: {}", s.cursor.x - desktop.x, s.cursor.y - desktop.y);
        if s.purpose == Purpose::ColorPicker {
            if let Some(col) = s.pixel_at(s.cursor) {
                lines.push_str(&format!("\nR: {} G: {} B: {}\nHex: {}", col[2], col[1], col[0], hex(col)));
            }
        }
        let text = if s.dragged { None } else { Some(lines) };
        if let Some(t) = tex {
            draw_magnifier(&painter, s, monitor, t, c, full, ppp, text.as_deref());
        } else if let Some(text) = &text {
            info_box(&painter, text, c + vec2(10.0, 10.0), full);
        }
        draw_tips(&painter, s, full);
    }
}

const INFO_PAD: egui::Vec2 = vec2(5.0, 3.0);

fn info_size(painter: &egui::Painter, text: &str) -> egui::Vec2 {
    painter.layout(text.to_string(), theme::info(12.0), Color32::WHITE, f32::INFINITY).size() + INFO_PAD * 2.0
}

/// ShareX's information label: white text on translucent blue, with a light outer and a
/// dark inner border. Kept inside `bounds`.
fn info_box(painter: &egui::Painter, text: &str, at: Pos2, bounds: ERect) -> ERect {
    let galley = painter.layout(text.to_string(), theme::info(12.0), Color32::WHITE, f32::INFINITY);
    let size = galley.size() + INFO_PAD * 2.0;
    let x = at.x.clamp(bounds.min.x + 2.0, (bounds.max.x - size.x - 2.0).max(bounds.min.x + 2.0));
    let y = at.y.clamp(bounds.min.y + 2.0, (bounds.max.y - size.y - 2.0).max(bounds.min.y + 2.0));
    let rect = ERect::from_min_size(pos2(x.round(), y.round()), size);
    painter.rect_filled(rect, 0.0, Color32::from_rgba_unmultiplied(42, 131, 199, 200));
    painter.rect_stroke(rect, 0.0, Stroke::new(1.0, Color32::from_rgba_unmultiplied(255, 255, 255, 150)), StrokeKind::Outside);
    painter.rect_stroke(rect, 0.0, Stroke::new(1.0, Color32::from_rgba_unmultiplied(0, 81, 145, 150)), StrokeKind::Inside);
    painter.galley(rect.min + INFO_PAD, galley, Color32::WHITE);
    rect
}

#[allow(clippy::too_many_arguments)]
fn draw_magnifier(painter: &egui::Painter, s: &Session, monitor: &MonitorInfo, tex: FrameTex, c: Pos2, full: ERect, ppp: f32, text: Option<&str>) {
    // Snap the cell size to whole physical pixels so the magnified grid is exact.
    let cell = (s.zoom * ppp).round().max(2.0) / ppp;
    let side = cell * LOUPE_CELLS as f32;
    let text_size = text.map(|t| info_size(painter, t)).unwrap_or(egui::Vec2::ZERO);
    let gap = 10.0;
    let block = vec2(side.max(text_size.x), side + if text.is_some() { text_size.y + 4.0 } else { 0.0 });
    let mut at = pos2(c.x + gap, c.y + gap);
    if at.x + block.x > full.max.x - 2.0 {
        at.x = c.x - gap - block.x;
    }
    if at.y + block.y > full.max.y - 2.0 {
        at.y = c.y - gap - block.y;
    }
    at = pos2((at.x * ppp).round() / ppp, (at.y * ppp).round() / ppp);
    let view = ERect::from_min_size(at, vec2(side, side));
    let centre = view.center();
    let radius = side / 2.0;

    // The magnified pixels, as a textured disc.
    let half = LOUPE_CELLS / 2;
    let (mw, mh) = (monitor.rect.w as f32, monitor.rect.h as f32);
    let lx = (s.cursor.x - monitor.rect.x - half) as f32;
    let ly = (s.cursor.y - monitor.rect.y - half) as f32;
    let uv = ERect::from_min_max(pos2(lx / mw, ly / mh), pos2((lx + LOUPE_CELLS as f32) / mw, (ly + LOUPE_CELLS as f32) / mh));
    let uv_at = |p: Pos2| pos2(uv.min.x + (p.x - view.min.x) / side * uv.width(), uv.min.y + (p.y - view.min.y) / side * uv.height());
    let mut mesh = egui::Mesh::with_texture(tex.nearest);
    let segments = 72u32;
    mesh.vertices.push(egui::epaint::Vertex { pos: centre, uv: uv_at(centre), color: Color32::WHITE });
    for k in 0..=segments {
        let a = k as f32 / segments as f32 * std::f32::consts::TAU;
        let p = centre + vec2(a.cos(), a.sin()) * radius;
        mesh.vertices.push(egui::epaint::Vertex { pos: p, uv: uv_at(p), color: Color32::WHITE });
        if k > 0 {
            mesh.indices.extend_from_slice(&[0, k, k + 1]);
        }
    }
    painter.add(egui::Shape::mesh(mesh));

    // Pixel grid, clipped to the disc.
    let chord = |d: f32| (radius * radius - d * d).max(0.0).sqrt();
    if cell >= 5.0 {
        let grid = Stroke::new(1.0 / ppp, Color32::from_black_alpha(75));
        for i in 1..LOUPE_CELLS {
            let o = i as f32 * cell - radius;
            let h = chord(o);
            painter.line_segment([pos2(centre.x + o, centre.y - h), pos2(centre.x + o, centre.y + h)], grid);
            painter.line_segment([pos2(centre.x - h, centre.y + o), pos2(centre.x + h, centre.y + o)], grid);
        }
    }
    // The centre row and column in light blue, leaving the centre pixel itself clear.
    let band = Color32::from_rgba_unmultiplied(173, 216, 230, 125);
    let reach = chord(cell / 2.0);
    let inner = cell / 2.0;
    for (a, b) in [(-reach, -inner), (inner, reach)] {
        painter.line_segment([pos2(centre.x, centre.y + a), pos2(centre.x, centre.y + b)], Stroke::new(cell, band));
        painter.line_segment([pos2(centre.x + a, centre.y), pos2(centre.x + b, centre.y)], Stroke::new(cell, band));
    }
    let pixel = ERect::from_center_size(centre, vec2(cell, cell));
    painter.rect_stroke(pixel, 0.0, Stroke::new(1.0 / ppp, Color32::BLACK), StrokeKind::Inside);
    painter.rect_stroke(pixel.shrink(1.0 / ppp), 0.0, Stroke::new(1.0 / ppp, Color32::WHITE), StrokeKind::Inside);
    // White ring with a thin black edge, as ShareX.
    painter.circle_stroke(centre, radius + 1.0, Stroke::new(2.0, Color32::WHITE));
    painter.circle_stroke(centre, radius + 2.5, Stroke::new(1.0, Color32::BLACK));

    if let Some(t) = text {
        let at = pos2(view.center().x - text_size.x / 2.0, view.max.y + 6.0);
        info_box(painter, t, at, full);
    }
}

fn draw_tips(painter: &egui::Painter, s: &Session, full: ERect) {
    let at = full.min + vec2(12.0, 12.0);
    if !s.tips {
        info_box(painter, "Press F1 to show hotkeys", at, full);
        return;
    }
    let mut lines: Vec<&str> = match s.purpose {
        Purpose::ColorPicker => vec!["[Click] Copy colour", "[Enter] Copy colour"],
        Purpose::Ruler => vec!["[Drag] Measure", "[Enter] or [C] Copy the measurement"],
        Purpose::Scroll => vec!["[Click] The window to scroll", "[Drag] The area that scrolls", "Then: move the mouse to stop"],
        Purpose::Record | Purpose::RecordGif => vec!["[Drag] Area to record", "[Click] Window or screen"],
        _ => vec!["[Drag] Capture region", "[Click] Capture window or screen", "[Enter] Capture hovered window"],
    };
    if s.purpose == Purpose::Screenshot {
        lines.extend(["[P] Pin to screen", "[C] Copy colour"]);
    }
    lines.extend(["[Space] Move selection", "[Arrow keys] Move cursor (Shift: 10 px)", "[Mouse wheel] Magnifier zoom", "[Right click / Esc] Cancel", "[F1] Hide hotkeys"]);
    info_box(painter, &lines.join("\n"), at, full);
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

#[cfg(test)]
mod ruler_tests {
    use super::*;

    #[test]
    fn ruler_keeps_the_measurement_and_reports_it() {
        let m = vec![MonitorInfo { id: "M".into(), rect: Rect::new(0, 0, 1920, 1080), scale: 1.0, primary: true, hdr: false, refresh_hz: 60.0 }];
        let mut s = Session::new(m, Point::new(100, 100));
        s.purpose = Purpose::Ruler;
        s.press();
        s.set_cursor(Point::new(400, 500));
        s.release();
        assert_eq!(s.outcome, None, "releasing keeps the ruler open");
        assert_eq!(s.measured, Some((Point::new(100, 100), Point::new(400, 500))));
        assert_eq!(s.active(), Some(Rect::new(100, 100, 301, 401)));
        assert_eq!(ruler_text(Point::new(100, 100), Point::new(400, 500)), "W: 301 H: 401 Length: 500.0 px Angle: -53.1°");
        assert_eq!(ruler_text(Point::new(0, 10), Point::new(10, 0)), "W: 11 H: 11 Length: 14.1 px Angle: 45.0°");
    }
}
