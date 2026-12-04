//! ShareX's mouse highlighter (ShareX.Tools/Tools/MouseHighlighter): which clicks are shown,
//! how long they live, and drawing them into a monitor's overlay. Pure: the platform layer
//! feeds button events and the time, and puts the pixels on screen.

use crate::Rect;
use tiny_skia::{Color, FillRule, GradientStop, LineCap, Paint, PathBuilder, Point, RadialGradient, SpreadMode, Stroke, Transform};
pub use tiny_skia::{Pixmap, PixmapMut};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Mode {
    Circle,
    Ripple,
}

/// MouseHighlighterOptions, after Validate. Colours are [A, R, G, B].
#[derive(Clone, Debug, PartialEq)]
pub struct Options {
    pub auto_activate: bool,
    pub mode: Mode,
    /// Primary, secondary, middle.
    pub enabled: [bool; 3],
    pub colors: [[u8; 4]; 3],
    pub crosshairs: [bool; 3],
    pub always: [u8; 4],
    pub radius: i32,
    pub fade_delay: f64,
    pub fade_duration: f64,
    pub ripple_size: i32,
    pub ripple_intensity: f64,
    pub ripple_duration: f64,
    pub follow: bool,
}

impl Default for Options {
    fn default() -> Self {
        Self {
            auto_activate: false,
            mode: Mode::Ripple,
            enabled: [true; 3],
            colors: [[166, 54, 169, 225], [166, 89, 184, 106], [166, 242, 193, 78]],
            crosshairs: [false; 3],
            always: [0, 0, 0, 0],
            radius: 20,
            fade_delay: 500.0,
            fade_duration: 250.0,
            ripple_size: 60,
            ripple_intensity: 0.7,
            ripple_duration: 500.0,
            follow: true,
        }
    }
}

/// A .NET Color as ShareX's settings write it: "A, R, G, B", "R, G, B", "#AARRGGBB" or a name.
pub fn parse_color(s: &str) -> Option<[u8; 4]> {
    let s = s.trim();
    let parts: Vec<&str> = s.split(',').map(str::trim).collect();
    let num = |p: &str| p.parse::<u8>().ok();
    match parts.len() {
        4 => return Some([num(parts[0])?, num(parts[1])?, num(parts[2])?, num(parts[3])?]),
        3 => return Some([255, num(parts[0])?, num(parts[1])?, num(parts[2])?]),
        _ => {}
    }
    if let Some(h) = s.strip_prefix('#') {
        let v = u32::from_str_radix(h, 16).ok()?;
        return Some(match h.len() {
            8 => [(v >> 24) as u8, (v >> 16) as u8, (v >> 8) as u8, v as u8],
            6 => [255, (v >> 16) as u8, (v >> 8) as u8, v as u8],
            _ => return None,
        });
    }
    match s.to_ascii_lowercase().as_str() {
        "transparent" | "empty" | "" => Some([0, 0, 0, 0]),
        "black" => Some([255, 0, 0, 0]),
        "white" => Some([255, 255, 255, 255]),
        "red" => Some([255, 255, 0, 0]),
        "lime" => Some([255, 0, 255, 0]),
        "blue" => Some([255, 0, 0, 255]),
        "yellow" => Some([255, 255, 255, 0]),
        _ => None,
    }
}

impl Options {
    /// From the settings object "MouseHighlighterOptions", limits applied as Validate does.
    pub fn from_json(v: &serde_json::Value) -> Self {
        let d = Self::default();
        let b = |k: &str, def: bool| v.get(k).and_then(|x| x.as_bool()).unwrap_or(def);
        let n = |k: &str, def: f64| v.get(k).and_then(|x| x.as_f64()).filter(|x| x.is_finite()).unwrap_or(def);
        let c = |k: &str, def: [u8; 4]| v.get(k).and_then(|x| x.as_str()).and_then(parse_color).unwrap_or(def);
        Self {
            auto_activate: b("AutoActivate", d.auto_activate),
            mode: if v.get("Mode").and_then(|x| x.as_str()) == Some("Circle") { Mode::Circle } else { Mode::Ripple },
            enabled: [b("HighlightPrimaryClicks", true), b("HighlightSecondaryClicks", true), b("HighlightMiddleClicks", true)],
            colors: [c("PrimaryColor", d.colors[0]), c("SecondaryColor", d.colors[1]), c("MiddleColor", d.colors[2])],
            crosshairs: [b("ShowPrimaryReleaseCrosshairs", false), b("ShowSecondaryReleaseCrosshairs", false), b("ShowMiddleReleaseCrosshairs", false)],
            always: c("AlwaysColor", d.always),
            radius: n("Radius", 20.0).clamp(5.0, 500.0) as i32,
            fade_delay: n("FadeDelay", 500.0).clamp(0.0, 10000.0),
            fade_duration: n("FadeDuration", 250.0).clamp(0.0, 10000.0),
            ripple_size: n("RippleSize", 60.0).clamp(10.0, 300.0) as i32,
            ripple_intensity: n("RippleIntensity", 0.7).clamp(0.15, 1.35),
            ripple_duration: n("RippleDuration", 500.0).clamp(60.0, 2000.0),
            follow: b("FollowCursorWhileHeld", true),
        }
    }

    /// ShowReleaseCrosshairs.
    fn release_crosshairs(&self, button: usize) -> bool {
        self.enabled[button] && self.crosshairs[button]
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct Highlight {
    pub pos: (i32, i32),
    /// 0 primary, 1 secondary, 2 middle.
    pub button: usize,
    /// Milliseconds on the highlighter's clock.
    pub started: f64,
    pub released: Option<f64>,
    pub crosshairs: bool,
    id: u64,
}

/// MouseHighlighterService's state: the cursor, the effects alive, the button held.
#[derive(Clone, Debug, Default)]
pub struct State {
    pub cursor: (i32, i32),
    pub highlights: Vec<Highlight>,
    held: [Option<u64>; 3],
    next_id: u64,
}

impl State {
    pub fn new(cursor: (i32, i32)) -> Self {
        Self { cursor, ..Default::default() }
    }

    fn held_mut(&mut self, button: usize) -> Option<&mut Highlight> {
        let id = self.held[button]?;
        self.highlights.iter_mut().find(|h| h.id == id)
    }

    /// MoveCursor: held highlights follow, unless a ripple is told not to.
    pub fn move_cursor(&mut self, o: &Options, pos: (i32, i32)) {
        self.cursor = pos;
        if o.mode != Mode::Ripple || o.follow {
            for b in 0..3 {
                if let Some(h) = self.held_mut(b) {
                    h.pos = pos;
                }
            }
        }
    }

    pub fn press(&mut self, o: &Options, button: usize, pos: (i32, i32), time: f64) {
        if button > 2 || !o.enabled[button] {
            return;
        }
        if let Some(prev) = self.held_mut(button) {
            prev.released = Some(time);
        }
        self.next_id += 1;
        let id = self.next_id;
        self.highlights.push(Highlight { pos, button, started: time, released: None, crosshairs: false, id });
        self.held[button] = Some(id);
    }

    pub fn release(&mut self, o: &Options, button: usize, pos: (i32, i32), time: f64) {
        if button > 2 {
            return;
        }
        let Some(h) = self.held_mut(button) else { return };
        h.released = Some(time);
        self.held[button] = None;
        if o.mode == Mode::Ripple && o.release_crosshairs(button) {
            self.next_id += 1;
            let id = self.next_id;
            self.highlights.push(Highlight { pos, button, started: time, released: Some(time), crosshairs: true, id });
        }
    }

    /// UpdateOptions: everything alive is dropped.
    pub fn reset(&mut self) {
        self.highlights.clear();
        self.held = [None; 3];
    }

    /// OnTick: finished effects go; at most 64 are kept, oldest released first.
    pub fn tick(&mut self, o: &Options, time: f64) {
        let life = if o.mode == Mode::Ripple { o.ripple_duration } else { o.fade_delay + o.fade_duration };
        self.highlights.retain(|h| h.released.is_none_or(|r| time - r < life));
        while self.highlights.len() > 64 {
            let Some(i) = self.highlights.iter().position(|h| h.released.is_some()) else { break };
            self.highlights.remove(i);
        }
    }
}

fn around(c: (i32, i32), r: i32) -> Rect {
    Rect::new(c.0 - r, c.1 - r, r * 2 + 1, r * 2 + 1)
}

/// GetEffectBounds: the part of `screen` anything is drawn on, or None.
pub fn effect_bounds(s: &State, o: &Options, screen: Rect) -> Option<Rect> {
    let mut bounds: Option<Rect> = None;
    let mut add = |r: Rect| {
        if let Some(r) = r.intersect(&screen) {
            bounds = Some(match bounds {
                Some(b) => b.union(&r),
                None => r,
            });
        }
    };
    if o.mode == Mode::Circle && o.always[0] > 0 {
        add(around(s.cursor, o.radius + 2));
    }
    for h in &s.highlights {
        if o.colors[h.button][0] == 0 {
            continue;
        }
        let r = if o.mode == Mode::Ripple { o.ripple_size / 2 + 12 } else { o.radius + 2 };
        add(around(h.pos, r));
    }
    bounds.and_then(|b| b.intersect(&screen))
}

/// FadeOpacity (circle mode).
fn fade_opacity(h: &Highlight, o: &Options, time: f64) -> f64 {
    let Some(r) = h.released else { return 1.0 };
    let age = time - r - o.fade_delay;
    if age < 0.0 {
        1.0
    } else if o.fade_duration == 0.0 {
        0.0
    } else {
        (1.0 - age / o.fade_duration).clamp(0.0, 1.0)
    }
}

/// A paint colour with `opacity` applied. `bgra` swaps red and blue, so the pixmap's bytes
/// are what a Windows layered window takes (BGRA, premultiplied).
fn color(c: [u8; 4], opacity: f64, bgra: bool) -> Color {
    let a = (c[0] as f64 * opacity).round().clamp(0.0, 255.0) as u8;
    let (r, b) = if bgra { (c[3], c[1]) } else { (c[1], c[3]) };
    Color::from_rgba8(r, c[2], b, a)
}

fn circle(cx: f32, cy: f32, r: f32) -> Option<tiny_skia::Path> {
    PathBuilder::from_circle(cx, cy, r.max(0.1))
}

/// Draws everything alive into `pm`, whose top-left is `origin` in screen pixels.
pub fn draw(s: &State, o: &Options, time: f64, pm: &mut PixmapMut, origin: (i32, i32), bgra: bool) {
    pm.fill(Color::TRANSPARENT);
    let tf = Transform::from_translate(-origin.0 as f32, -origin.1 as f32);
    let mut paint = Paint { anti_alias: true, ..Default::default() };
    if o.mode == Mode::Circle && o.always[0] > 0 {
        if let Some(p) = circle(s.cursor.0 as f32, s.cursor.1 as f32, o.radius as f32) {
            paint.set_color(color(o.always, 1.0, bgra));
            pm.fill_path(&p, &paint, FillRule::Winding, tf, None);
        }
    }
    for h in &s.highlights {
        let c = o.colors[h.button];
        let (x, y) = (h.pos.0 as f32, h.pos.1 as f32);
        if o.mode == Mode::Circle {
            if let Some(p) = circle(x, y, o.radius as f32) {
                paint.shader = tiny_skia::Shader::SolidColor(color(c, fade_opacity(h, o, time), bgra));
                pm.fill_path(&p, &paint, FillRule::Winding, tf, None);
            }
            continue;
        }
        let progress = ((time - h.started) / o.ripple_duration).clamp(0.0, 1.0);
        let fade = h.released.map_or(1.0, |r| 1.0 - ((time - r) / o.ripple_duration).clamp(0.0, 1.0));
        let radius = (o.ripple_size as f64 / 2.0 * (0.35 + 0.65 * progress)) as f32;
        let ring_color = color(c, fade * o.ripple_intensity, bgra);
        let stroke = Stroke { width: (3.0 * o.ripple_intensity) as f32, line_cap: LineCap::Butt, ..Default::default() };
        paint.shader = tiny_skia::Shader::SolidColor(ring_color);
        if h.crosshairs {
            let gap = radius * 0.4;
            let mut pb = PathBuilder::new();
            for (a, b) in [((x - radius, y), (x - gap, y)), ((x + gap, y), (x + radius, y)), ((x, y - radius), (x, y - gap)), ((x, y + gap), (x, y + radius))] {
                pb.move_to(a.0, a.1);
                pb.line_to(b.0, b.1);
            }
            if let Some(p) = pb.finish() {
                pm.stroke_path(&p, &paint, &stroke, tf, None);
            }
            continue;
        }
        // The glow: the disc blurred with sigma 3, as a soft radial edge.
        let glow = color(c, fade * o.ripple_intensity * 0.3, bgra);
        let outer = radius + 6.0;
        let stop = |p: f32| (p / outer).clamp(0.0, 1.0);
        let mut faded = glow;
        faded.set_alpha(0.0);
        let mut half = glow;
        half.set_alpha(glow.alpha() * 0.5);
        if let Some(shader) = RadialGradient::new(
            Point::from_xy(x, y),
            0.0,
            Point::from_xy(x, y),
            outer,
            vec![GradientStop::new(0.0, glow), GradientStop::new(stop(radius - 6.0), glow), GradientStop::new(stop(radius), half), GradientStop::new(1.0, faded)],
            SpreadMode::Pad,
            Transform::identity(),
        ) {
            if let Some(p) = circle(x, y, outer) {
                let g = Paint { anti_alias: true, shader, ..Default::default() };
                pm.fill_path(&p, &g, FillRule::Winding, tf, None);
            }
        }
        if let Some(p) = circle(x, y, radius) {
            pm.stroke_path(&p, &paint, &stroke, tf, None);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn options_read_sharex_json_and_clamp() {
        let v = serde_json::json!({"Mode": "Circle", "PrimaryColor": "166, 54, 169, 225", "AlwaysColor": "Transparent", "Radius": 900, "RippleIntensity": 9.0, "HighlightMiddleClicks": false});
        let o = Options::from_json(&v);
        assert_eq!(o.mode, Mode::Circle);
        assert_eq!(o.colors[0], [166, 54, 169, 225]);
        assert_eq!(o.always, [0, 0, 0, 0]);
        assert_eq!(o.radius, 500);
        assert_eq!(o.ripple_intensity, 1.35);
        assert!(!o.enabled[2]);
        assert_eq!(parse_color("#80FF0000"), Some([128, 255, 0, 0]));
    }

    #[test]
    fn presses_live_until_their_fade_ends() {
        let o = Options::default();
        let mut s = State::new((0, 0));
        s.press(&o, 0, (100, 100), 0.0);
        s.move_cursor(&o, (110, 105));
        assert_eq!(s.highlights[0].pos, (110, 105), "a held ripple follows the cursor");
        s.release(&o, 0, (110, 105), 100.0);
        s.tick(&o, 599.0);
        assert_eq!(s.highlights.len(), 1);
        s.tick(&o, 600.0);
        assert!(s.highlights.is_empty(), "gone after the ripple duration");
        // A disabled button draws nothing.
        let off = Options { enabled: [true, false, true], ..Options::default() };
        s.press(&off, 1, (5, 5), 0.0);
        assert!(s.highlights.is_empty());
    }

    #[test]
    fn crosshairs_mark_a_release_and_bounds_cover_the_effect() {
        let o = Options { crosshairs: [true, false, false], ..Options::default() };
        let mut s = State::new((0, 0));
        s.press(&o, 0, (200, 200), 0.0);
        s.release(&o, 0, (200, 200), 10.0);
        assert!(s.highlights.iter().any(|h| h.crosshairs));
        let screen = Rect::new(0, 0, 1920, 1080);
        let b = effect_bounds(&s, &o, screen).unwrap();
        assert_eq!((b.x, b.y, b.w, b.h), (158, 158, 85, 85), "ripple size / 2 + 12 around the click");
        assert!(effect_bounds(&State::new((0, 0)), &o, screen).is_none(), "nothing to draw: hidden");
    }

    #[test]
    fn a_ripple_draws_pixels_where_it_is() {
        let o = Options::default();
        let mut s = State::new((0, 0));
        s.press(&o, 0, (50, 50), 0.0);
        let mut pm = Pixmap::new(100, 100).unwrap();
        draw(&s, &o, 250.0, &mut pm.as_mut(), (0, 0), false);
        let a = |x: u32, y: u32| pm.pixel(x, y).unwrap().alpha();
        // Radius at half progress: 30 * (0.35 + 0.65 * 0.5) = 20.25.
        assert!(a(70, 50) > 0, "the ring");
        assert_eq!(a(0, 0), 0, "nothing far away");
    }
}
