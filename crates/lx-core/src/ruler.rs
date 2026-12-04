//! The geometry and texts of ShareX's classic ruler (ShareX.Tools/Controls/
//! ClassicRulerOverlayControl.cs): a rectangle drawn, moved and resized over a frozen screen, in
//! whole pixels of that screenshot. Spec: docs/port/utility-tools-spec.md section 9.

use crate::geom::{Point, Rect};

/// Edges a resize handle moves.
pub const LEFT: u8 = 1;
pub const TOP: u8 = 2;
pub const RIGHT: u8 = 4;
pub const BOTTOM: u8 = 8;

/// The eight handles, clockwise from the top left (HandleEdges).
pub const HANDLES: [u8; 8] = [LEFT | TOP, TOP, RIGHT | TOP, RIGHT, RIGHT | BOTTOM, BOTTOM, LEFT | BOTTOM, LEFT];

/// A pointer press turns into a drag after this many pixels.
pub const DRAG_THRESHOLD: i32 = 4;

/// The screenshot's size, which every rectangle stays inside.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Area {
    pub w: i32,
    pub h: i32,
}

impl Area {
    pub fn clamp_point(&self, p: Point) -> Point {
        Point::new(p.x.clamp(0, self.w - 1), p.y.clamp(0, self.h - 1))
    }

    /// CreateRectangle: corners inclusive; with `square`, the larger side, kept on screen.
    pub fn rect_between(&self, start: Point, end: Point, square: bool) -> Rect {
        let (mut dx, mut dy) = (end.x - start.x, end.y - start.y);
        if square {
            let avail_w = if dx < 0 { start.x } else { self.w - 1 - start.x };
            let avail_h = if dy < 0 { start.y } else { self.h - 1 - start.y };
            let side = dx.abs().max(dy.abs()).min(avail_w.min(avail_h));
            dx = if dx < 0 { -side } else { side };
            dy = if dy < 0 { -side } else { side };
        }
        Rect::new(start.x.min(start.x + dx), start.y.min(start.y + dy), dx.abs() + 1, dy.abs() + 1)
    }

    /// Move: kept inside the area.
    pub fn moved(&self, r: Rect, dx: i32, dy: i32) -> Rect {
        let (w, h) = (r.w.min(self.w), r.h.min(self.h));
        Rect::new((r.x + dx).clamp(0, self.w - w), (r.y + dy).clamp(0, self.h - h), w, h)
    }

    /// Clamp: inside the area and at least one pixel.
    pub fn clamped(&self, r: Rect) -> Rect {
        let left = r.x.clamp(0, self.w - 1);
        let top = r.y.clamp(0, self.h - 1);
        let right = (r.x + r.w).clamp(left + 1, self.w);
        let bottom = (r.y + r.h).clamp(top + 1, self.h);
        Rect::from_ltrb(left, top, right, bottom)
    }

    /// Resize: the handle's edges follow the pointer.
    pub fn resized(&self, src: Rect, edges: u8, p: Point) -> Rect {
        let (mut l, mut t, mut r, mut b) = (src.x, src.y, src.x + src.w - 1, src.y + src.h - 1);
        if edges & LEFT != 0 {
            l = p.x;
        }
        if edges & RIGHT != 0 {
            r = p.x;
        }
        if edges & TOP != 0 {
            t = p.y;
        }
        if edges & BOTTOM != 0 {
            b = p.y;
        }
        self.clamped(self.rect_between(Point::new(l, t), Point::new(r, b), false))
    }
}

/// A handle's centre (GetHandleCenter), in pixels.
pub fn handle_center(r: Rect, edges: u8) -> (f64, f64) {
    let x = if edges & LEFT != 0 {
        r.x as f64
    } else if edges & RIGHT != 0 {
        (r.x + r.w) as f64
    } else {
        r.x as f64 + r.w as f64 / 2.0
    };
    let y = if edges & TOP != 0 {
        r.y as f64
    } else if edges & BOTTOM != 0 {
        (r.y + r.h) as f64
    } else {
        r.y as f64 + r.h as f64 / 2.0
    };
    (x, y)
}

/// The handle under a pixel (handles are `size` px circles), if any.
pub fn handle_at(r: Rect, p: Point, size: f64) -> Option<u8> {
    let radius = size / 2.0;
    HANDLES.into_iter().find(|&e| {
        let (cx, cy) = handle_center(r, e);
        let (dx, dy) = (p.x as f64 + 0.5 - cx, p.y as f64 + 0.5 - cy);
        dx * dx + dy * dy <= radius * radius
    })
}

/// .NET's "0.00": 15 significant digits, then half away from zero.
fn two(v: f64) -> String {
    crate::indexer::dotnet_fixed(v, 2)
}

/// GetSelectionText: the rectangle on screen (`origin` is the screenshot's top left).
pub fn selection_text(r: Rect, origin: Point) -> String {
    let (x, y) = (origin.x + r.x, origin.y + r.y);
    let (right, bottom) = (x + r.w - 1, y + r.h - 1);
    let (dx, dy) = ((right - x) as f64, (bottom - y) as f64);
    let distance = (dx * dx + dy * dy).sqrt();
    let angle = dy.atan2(dx) * 180.0 / std::f64::consts::PI;
    let area = r.w as i64 * r.h as i64;
    let perimeter = 2 * (r.w as i64 + r.h as i64);
    format!(
        "X: {x} | Y: {y} | Right: {right} | Bottom: {bottom}\r\nWidth: {} px | Height: {} px | Area: {area} px | Perimeter: {perimeter} px\r\nDistance: {} px | Angle: {}\u{00B0}",
        r.w,
        r.h,
        two(distance),
        two(angle)
    )
}

/// GetPointerText without custom info: the pointer on screen.
pub fn pointer_text(p: Point, origin: Point) -> String {
    format!("X: {} Y: {}", origin.x + p.x, origin.y + p.y)
}

/// GetPointerText with custom info on but no format: RGB, Hex (ColorToHex) and the position.
pub fn pointer_color_text(rgb: [u8; 3], p: Point, origin: Point) -> String {
    format!("RGB: {}, {}, {}\r\nHex: {:02X}{:02X}{:02X}\r\nX: {} Y: {}", rgb[0], rgb[1], rgb[2], rgb[0], rgb[1], rgb[2], origin.x + p.x, origin.y + p.y)
}

/// GetMagnifierPixelCount: 3..35, odd.
pub fn magnifier_count(n: i32) -> i32 {
    let c = n.clamp(3, 35);
    if c % 2 == 0 { c - 1 } else { c }
}

#[cfg(test)]
mod tests {
    use super::*;

    const A: Area = Area { w: 1920, h: 1080 };

    #[test]
    fn rectangles_are_drawn_moved_and_resized_as_sharex() {
        assert_eq!(A.rect_between(Point::new(10, 10), Point::new(5, 20), false), Rect::new(5, 10, 6, 11));
        // Square keeps the larger side, limited to what fits on screen.
        assert_eq!(A.rect_between(Point::new(1900, 10), Point::new(1910, 100), true), Rect::new(1900, 10, 20, 20));
        assert_eq!(A.moved(Rect::new(1900, 0, 100, 100), 50, -5), Rect::new(1820, 0, 100, 100));
        assert_eq!(A.resized(Rect::new(100, 100, 50, 50), LEFT | TOP, Point::new(160, 90)), Rect::new(149, 90, 12, 60));
        assert_eq!(A.clamped(Rect::new(-5, -5, 3, 3)), Rect::new(0, 0, 1, 1));
        assert_eq!(handle_at(Rect::new(100, 100, 50, 50), Point::new(100, 100), 15.0), Some(LEFT | TOP));
        assert_eq!(handle_at(Rect::new(100, 100, 50, 50), Point::new(125, 149), 15.0), Some(BOTTOM));
        assert_eq!(handle_at(Rect::new(100, 100, 50, 50), Point::new(125, 125), 15.0), None);
    }

    #[test]
    fn texts_read_as_sharex_writes_them() {
        let t = selection_text(Rect::new(10, 20, 101, 51), Point::new(-1920, 0));
        assert_eq!(t, "X: -1910 | Y: 20 | Right: -1810 | Bottom: 70\r\nWidth: 101 px | Height: 51 px | Area: 5151 px | Perimeter: 304 px\r\nDistance: 111.80 px | Angle: 26.57\u{00B0}");
        assert_eq!(pointer_text(Point::new(5, 6), Point::new(100, 0)), "X: 105 Y: 6");
        assert_eq!(pointer_color_text([255, 16, 0], Point::new(1, 2), Point::new(0, 0)), "RGB: 255, 16, 0\r\nHex: FF1000\r\nX: 1 Y: 2");
        assert_eq!((magnifier_count(15), magnifier_count(16), magnifier_count(1), magnifier_count(99)), (15, 15, 3, 35));
    }
}
