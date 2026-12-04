//! ShareX's ColorPickerWindow (ShareX.HelpersLib/Presentation/ColorPicker): the colour box and
//! slider (AdvancedColorPickerControl) with its colour mode, the colour as name, hex, decimal,
//! RGBA, CMYK and HSB fields, the current and previous colour, Copy, recent or standard colours,
//! and picking from the screen or the clipboard. Spec: docs/port/common-dialogs-spec.md section 6.
//!
//! Colours are `[r, g, b, a]`. The maths is ShareX's (ColorHelpers.cs, HSB.cs, CMYK.cs,
//! MyColor.cs), with .NET's rounding (half to even).

use crate::dlgui::{self, Style};
use crate::editor::Gpu;
use crate::menus::{self, Entry as MenuEntry, Popup};
use crate::sx::{self, Sx};
use crate::theme;
use egui::{pos2, vec2, Align2, Color32, CornerRadius, Id, Rect, Sense, Stroke, StrokeKind, TextureId};

pub type Rgba = [u8; 4];

/// HelpersOptions.RecentColorsMax.
pub const RECENT_MAX: usize = 32;

/// ColorHelpers.StandardColors (ColorHelpers.cs:36-70).
pub const STANDARD: [[u8; 3]; 32] = [
    [0, 0, 0], [64, 64, 64], [255, 0, 0], [255, 106, 0], [255, 216, 0], [182, 255, 0], [76, 255, 0], [0, 255, 33],
    [0, 255, 144], [0, 255, 255], [0, 148, 255], [0, 38, 255], [72, 0, 255], [178, 0, 255], [255, 0, 220], [255, 0, 110],
    [255, 255, 255], [128, 128, 128], [127, 0, 0], [127, 51, 0], [127, 106, 0], [91, 127, 0], [38, 127, 0], [0, 127, 14],
    [0, 127, 70], [0, 127, 127], [0, 74, 127], [0, 19, 127], [33, 0, 127], [87, 0, 127], [127, 0, 110], [127, 0, 55],
];

fn round(v: f64) -> f64 {
    v.round_ties_even()
}

fn byte(v: f64) -> u8 {
    round(v).clamp(0.0, 255.0) as u8
}

/// ColorHelpers.ColorToHSB: hue, saturation and brightness, each 0..1.
pub fn to_hsb(c: Rgba) -> (f64, f64, f64) {
    let (r, g, b) = (c[0] as i32, c[1] as i32, c[2] as i32);
    let (mut max, mut min) = if r > g { (r, g) } else { (g, r) };
    if b > max {
        max = b;
    } else if b < min {
        min = b;
    }
    let diff = max - min;
    let bri = max as f64 / 255.0;
    let sat = if max == 0 { 0.0 } else { diff as f64 / max as f64 };
    let q = if diff == 0 { 0.0 } else { 60.0 / diff as f64 };
    let hue = if max == r {
        if g < b { (360.0 + q * (g - b) as f64) / 360.0 } else { q * (g - b) as f64 / 360.0 }
    } else if max == g {
        (120.0 + q * (b - r) as f64) / 360.0
    } else {
        (240.0 + q * (r - g) as f64) / 360.0
    };
    (hue.clamp(0.0, 1.0), sat, bri)
}

/// ColorHelpers.HSBToColor.
pub fn from_hsb(h: f64, s: f64, v: f64, a: u8) -> Rgba {
    let (h, s, v) = (h.clamp(0.0, 1.0), s.clamp(0.0, 1.0), v.clamp(0.0, 1.0));
    let max = round(v * 255.0) as i32;
    let min = round((1.0 - s) * v * 255.0) as i32;
    let q = (max - min) as f64 / 255.0;
    let mid = |base: f64, from: i32, up: bool| -> i32 {
        let d = (h - base) * q * 1530.0;
        round(if up { d + from as f64 } else { -d + from as f64 }) as i32
    };
    let c = |r: i32, g: i32, b: i32| [r.clamp(0, 255) as u8, g.clamp(0, 255) as u8, b.clamp(0, 255) as u8, a];
    if h <= 1.0 / 6.0 {
        c(max, mid(0.0, min, true), min)
    } else if h <= 1.0 / 3.0 {
        c(mid(1.0 / 6.0, max, false), max, min)
    } else if h <= 0.5 {
        c(min, max, mid(1.0 / 3.0, min, true))
    } else if h <= 2.0 / 3.0 {
        c(min, mid(0.5, max, false), max)
    } else if h <= 5.0 / 6.0 {
        c(mid(2.0 / 3.0, min, true), min, max)
    } else {
        c(max, min, mid(5.0 / 6.0, max, false))
    }
}

/// ColorHelpers.ColorToCMYK: cyan, magenta, yellow, key, each 0..1.
pub fn to_cmyk(c: Rgba) -> (f64, f64, f64, f64) {
    if c[0] == 0 && c[1] == 0 && c[2] == 0 {
        return (0.0, 0.0, 0.0, 1.0);
    }
    let (cy, m, y) = (1.0 - c[0] as f64 / 255.0, 1.0 - c[1] as f64 / 255.0, 1.0 - c[2] as f64 / 255.0);
    let k = cy.min(m.min(y));
    ((cy - k) / (1.0 - k), (m - k) / (1.0 - k), (y - k) / (1.0 - k), k)
}

/// ColorHelpers.CMYKToColor.
pub fn from_cmyk(cy: f64, m: f64, y: f64, k: f64, a: u8) -> Rgba {
    let (cy, m, y, k) = (cy.clamp(0.0, 1.0), m.clamp(0.0, 1.0), y.clamp(0.0, 1.0), k.clamp(0.0, 1.0));
    if cy == 0.0 && m == 0.0 && y == 0.0 && k == 1.0 {
        return [0, 0, 0, a];
    }
    let f = |v: f64| byte((1.0 - (v * (1.0 - k) + k)) * 255.0);
    [f(cy), f(m), f(y), a]
}

/// ColorHelpers.ColorToHex: "RRGGBB" (RGB), "RRGGBBAA" (RGBA) or "AARRGGBB" (ARGB).
pub fn hex(c: Rgba) -> String {
    format!("{:02X}{:02X}{:02X}", c[0], c[1], c[2])
}

fn hex_rgba(c: Rgba) -> String {
    format!("{:02X}{:02X}{:02X}{:02X}", c[0], c[1], c[2], c[3])
}

fn hex_argb(c: Rgba) -> String {
    format!("{:02X}{:02X}{:02X}{:02X}", c[3], c[0], c[1], c[2])
}

/// ColorHelpers.HexToColor (RGB: 6 digits; RGBA: 8), after an optional "#" or "0x".
pub fn parse_hex(text: &str, rgba: bool) -> Option<Rgba> {
    let t = text.strip_prefix('#').or_else(|| text.get(..2).filter(|p| p.eq_ignore_ascii_case("0x")).map(|_| &text[2..])).unwrap_or(text);
    if t.len() != if rgba { 8 } else { 6 } || !t.chars().all(|c| c.is_ascii_hexdigit()) {
        return None;
    }
    let v = |i: usize| u8::from_str_radix(&t[i..i + 2], 16).ok();
    Some([v(0)?, v(2)?, v(4)?, if rgba { v(6)? } else { 255 }])
}

/// ColorHelpers.ColorToDecimal (RGB).
pub fn decimal(c: Rgba) -> u32 {
    (c[0] as u32) << 16 | (c[1] as u32) << 8 | c[2] as u32
}

/// ColorHelpers.DecimalToColor (RGB, opaque).
pub fn from_decimal(d: u32) -> Rgba {
    [(d >> 16) as u8, (d >> 8) as u8, d as u8, 255]
}

/// ColorHelpers.ParseColor: "#RRGGBB", "0xRRGGBB", "RRGGBB", or "r, g, b" / "rgb(r g b)",
/// at most 20 characters.
pub fn parse_color(text: &str) -> Option<Rgba> {
    let t = text.trim();
    if t.is_empty() || t.chars().count() > 20 {
        return None;
    }
    if let Some(c) = parse_hex(t, false) {
        return Some(c);
    }
    // ^(?:rgb\()?N(?:\s|,)+N(?:\s|,)+N\)?$, N = [1]?[0-9]?[0-9]|2[0-4][0-9]|25[0-5].
    let inner = t.strip_prefix("rgb(").unwrap_or(t);
    let inner = inner.strip_suffix(')').unwrap_or(inner);
    let number = |n: &str| -> Option<u8> {
        let b = n.as_bytes();
        let ok = match b.len() {
            1 | 2 => true,
            3 => b[0] == b'1' || (b[0] == b'2' && (b[1] <= b'4' || (b[1] == b'5' && b[2] <= b'5'))),
            _ => false,
        };
        (ok && b.iter().all(u8::is_ascii_digit)).then(|| n.parse::<u8>().ok()).flatten()
    };
    let is_sep = |c: char| c == ',' || c.is_whitespace();
    if inner.starts_with(is_sep) || inner.ends_with(is_sep) {
        return None;
    }
    let parts: Vec<&str> = inner.split(is_sep).filter(|s| !s.is_empty()).collect();
    match parts[..] {
        [r, g, b] => Some([number(r)?, number(g)?, number(b)?, 255]),
        _ => None,
    }
}

/// One decimal as .NET's "0.0" writes it (halves away from zero).
fn one(v: f64) -> String {
    format!("{:.1}", (v * 10.0).round() / 10.0)
}

/// MyColor.ToString: "Copy all details".
pub fn details(c: Rgba) -> String {
    let (h, s, b) = to_hsb(c);
    let (cy, m, y, k) = to_cmyk(c);
    let rgba_dec = (c[0] as u32) << 24 | (c[1] as u32) << 16 | (c[2] as u32) << 8 | c[3] as u32;
    let argb_dec = (c[3] as u32) << 24 | (c[0] as u32) << 16 | (c[1] as u32) << 8 | c[2] as u32;
    format!(
        "RGBA (Red, Green, Blue, Alpha) = {}, {}, {}, {}\r\nHSB (Hue, Saturation, Brightness) = {}°, {}%, {}%\r\nCMYK (Cyan, Magenta, Yellow, Key) = {}%, {}%, {}%, {}%\r\nHex (RGB, RGBA, ARGB) = #{}, #{}, #{}\r\nDecimal (RGB, RGBA, ARGB) = {}, {}, {}",
        c[0], c[1], c[2], c[3],
        one(h * 360.0), one(s * 100.0), one(b * 100.0),
        one(cy * 100.0), one(m * 100.0), one(y * 100.0), one(k * 100.0),
        hex(c), hex_rgba(c), hex_argb(c),
        decimal(c), rgba_dec as i32, argb_dec as i32,
    )
}

/// HelpersOptions.RecentColors: most recent first, no repeats, at most 32.
pub fn add_recent(list: &mut Vec<Rgba>, c: Rgba) {
    list.retain(|x| *x != c);
    list.insert(0, c);
    list.truncate(RECENT_MAX);
}

/// A recent colour as ShareX's settings keep it (System.Drawing.Color through its
/// TypeConverter): "r, g, b", or "a, r, g, b" when not opaque.
pub fn color_to_setting(c: Rgba) -> String {
    if c[3] == 255 { format!("{}, {}, {}", c[0], c[1], c[2]) } else { format!("{}, {}, {}, {}", c[3], c[0], c[1], c[2]) }
}

pub fn color_from_setting(s: &str) -> Option<Rgba> {
    // A known colour is kept by its name ("Red").
    if let Some(v) = crate::colors::by_name(s.trim()) {
        return Some([(v >> 16) as u8, (v >> 8) as u8, v as u8, 255]);
    }
    let v: Vec<u8> = s.split(',').map(|p| p.trim().parse::<u8>()).collect::<Result<_, _>>().ok()?;
    match v[..] {
        [r, g, b] => Some([r, g, b, 255]),
        [a, r, g, b] => Some([r, g, b, a]),
        _ => None,
    }
}

/// The colour mode (AdvancedColorPickerControl's DrawStyle), in the combo box's order.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Mode {
    Hue,
    Saturation,
    Brightness,
    Red,
    Green,
    Blue,
}

const MODES: [(Mode, &str); 6] = [(Mode::Hue, "Hue"), (Mode::Saturation, "Saturation"), (Mode::Brightness, "Brightness"), (Mode::Red, "Red"), (Mode::Green, "Green"), (Mode::Blue, "Blue")];

/// The control's own HSV (ACP.cs:258-283), not ColorHelpers.HSBToColor.
fn hsv(hue: f64, sat: f64, val: f64, a: u8) -> Rgba {
    let hue = (hue % 1.0 + 1.0) % 1.0;
    let (sat, val) = (sat.clamp(0.0, 1.0), val.clamp(0.0, 1.0));
    let scaled = hue * 6.0;
    let sector = scaled.floor() as i32 % 6;
    let f = scaled - scaled.floor();
    let p = val * (1.0 - sat);
    let q = val * (1.0 - f * sat);
    let t = val * (1.0 - (1.0 - f) * sat);
    let (r, g, b) = match sector {
        0 => (val, t, p),
        1 => (q, val, p),
        2 => (p, val, t),
        3 => (p, q, val),
        4 => (t, p, val),
        _ => (val, p, q),
    };
    [byte(r * 255.0), byte(g * 255.0), byte(b * 255.0), a]
}

fn unit(v: f64) -> u8 {
    byte(v.clamp(0.0, 1.0) * 255.0)
}

/// One pixel of the box (`slider` false) or the slider, at 0..1 coordinates (ACP.cs:225-256).
pub fn pixel(mode: Mode, slider: bool, x: f64, y: f64, sel: Rgba) -> Rgba {
    let (h, s, b) = to_hsb(sel);
    let o = |c: [u8; 3]| [c[0], c[1], c[2], 255];
    if slider {
        return match mode {
            Mode::Hue => hsv(1.0 - y, 1.0, 1.0, 255),
            Mode::Saturation => hsv(h, 1.0 - y, b, 255),
            Mode::Brightness => hsv(h, s, 1.0 - y, 255),
            Mode::Red => o([unit(1.0 - y), sel[1], sel[2]]),
            Mode::Green => o([sel[0], unit(1.0 - y), sel[2]]),
            Mode::Blue => o([sel[0], sel[1], unit(1.0 - y)]),
        };
    }
    match mode {
        Mode::Hue => hsv(h, x, 1.0 - y, 255),
        Mode::Saturation => hsv(x, s, 1.0 - y, 255),
        Mode::Brightness => hsv(x, 1.0 - y, b, 255),
        Mode::Red => o([sel[0], unit(1.0 - y), unit(x)]),
        Mode::Green => o([unit(1.0 - y), sel[1], unit(x)]),
        Mode::Blue => o([unit(x), unit(1.0 - y), sel[2]]),
    }
}

/// The colour a press or drag at 0..1 coordinates gives (ACP.cs:119-144).
pub fn pick(mode: Mode, slider: bool, x: f64, y: f64, sel: Rgba) -> Rgba {
    let (h, s, b) = to_hsb(sel);
    let a = sel[3];
    match (mode, slider) {
        (Mode::Hue, true) => hsv(1.0 - y, s, b, a),
        (Mode::Hue, false) => hsv(h, x, 1.0 - y, a),
        (Mode::Saturation, true) => hsv(h, 1.0 - y, b, a),
        (Mode::Saturation, false) => hsv(x, s, 1.0 - y, a),
        (Mode::Brightness, true) => hsv(h, s, 1.0 - y, a),
        (Mode::Brightness, false) => hsv(x, 1.0 - y, b, a),
        (Mode::Red, true) => [unit(1.0 - y), sel[1], sel[2], a],
        (Mode::Red, false) => [sel[0], unit(1.0 - y), unit(x), a],
        (Mode::Green, true) => [sel[0], unit(1.0 - y), sel[2], a],
        (Mode::Green, false) => [unit(1.0 - y), sel[1], unit(x), a],
        (Mode::Blue, true) => [sel[0], sel[1], unit(1.0 - y), a],
        (Mode::Blue, false) => [unit(x), unit(1.0 - y), sel[2], a],
    }
}

/// Where the box marker is (0..1) and the slider marker's height (0..1 from the top)
/// (ACP.cs:153-181).
pub fn markers(mode: Mode, sel: Rgba) -> ((f64, f64), f64) {
    let (h, s, b) = to_hsb(sel);
    let n = |v: u8| v as f64 / 255.0;
    let (bx, by) = match mode {
        Mode::Hue => (s, 1.0 - b),
        Mode::Saturation => (h, 1.0 - b),
        Mode::Brightness => (h, 1.0 - s),
        Mode::Red => (n(sel[2]), 1.0 - n(sel[1])),
        Mode::Green => (n(sel[2]), 1.0 - n(sel[0])),
        Mode::Blue => (n(sel[0]), 1.0 - n(sel[1])),
    };
    let v = match mode {
        Mode::Hue => h,
        Mode::Saturation => s,
        Mode::Brightness => b,
        Mode::Red => n(sel[0]),
        Mode::Green => n(sel[1]),
        Mode::Blue => n(sel[2]),
    };
    ((bx, by), 1.0 - v)
}

fn color32(c: Rgba) -> Color32 {
    Color32::from_rgba_unmultiplied(c[0], c[1], c[2], c[3])
}

/// What the window asks of the app.
#[derive(Clone, Debug, PartialEq)]
pub enum PickerOut {
    CopyText(String),
    /// The recent colours changed (saved in the settings, shared by every picker).
    Recent(Vec<Rgba>),
    /// Recent (true) or standard colours shown: ColorPickerOptions.RecentColorsSelected.
    RecentSelected(bool),
    /// Hide this window and pick a colour from the screen.
    PickScreen,
    /// Read the clipboard's text and hand it to `paste`.
    ReadClipboard,
}

/// The editable fields, in tab order: hex, decimal, R, G, B, A, C, M, Y, K, H, S, B.
const FIELDS: usize = 13;

pub struct ColorPicker {
    pub color: Rgba,
    previous: Option<Rgba>,
    pub mode: Mode,
    pub recent: Vec<Rgba>,
    pub recent_selected: bool,
    fields: [String; FIELDS],
    /// Box and slider textures, and the colour, mode and size they were made for.
    tex: Option<([TextureId; 2], (Rgba, Mode, u32))>,
    /// Dragging in the slider (true) or the box.
    drag: Option<bool>,
    menu: Option<(Popup, MenuKind)>,
    pub closed: bool,
    pub out: Vec<PickerOut>,
    /// Picking a colour for a setting (selectionMode): OK and Cancel show, and OK's colour
    /// is the answer.
    pub selecting: bool,
    pub selected: Option<Rgba>,
}

#[derive(Clone, Copy, PartialEq)]
enum MenuKind {
    Mode,
    Copy,
}

impl ColorPicker {
    /// The window as Tools > Color picker opens it (CPW.cs:51-55): red, unless the clipboard
    /// holds a colour (CPW.cs:94-112), which then becomes current with red as previous.
    pub fn new(recent: Vec<Rgba>, recent_selected: bool, clipboard: Option<&str>) -> Self {
        let mut p = Self { color: [255, 0, 0, 255], previous: None, mode: Mode::Hue, recent, recent_selected, fields: Default::default(), tex: None, drag: None, menu: None, closed: false, out: Vec::new(), selecting: false, selected: None };
        p.set(p.color);
        if let Some(c) = clipboard.and_then(parse_color) {
            p.previous = Some(p.color);
            p.set(c);
        }
        p
    }

    /// ColorPickerWindowIntegration.PickColor: `current` is both the colour and the previous
    /// one; OK answers with the colour, Cancel or closing with nothing (CPW.cs:78-97).
    pub fn selecting(current: Rgba, recent: Vec<Rgba>, recent_selected: bool) -> Self {
        let mut p = Self::new(recent, recent_selected, None);
        p.set(current);
        p.previous = Some(current);
        p.selecting = true;
        p
    }

    /// OK (CPW.cs:403-408).
    fn accept(&mut self) {
        self.selected = Some(self.color);
        self.remember();
        self.closed = true;
    }

    #[cfg(test)]
    pub fn previous(&self) -> Option<Rgba> {
        self.previous
    }

    /// CPW.cs:114-140: the colour, and every field shown from it.
    pub fn set(&mut self, c: Rgba) {
        self.color = c;
        let (h, s, b) = to_hsb(c);
        let (cy, m, y, k) = to_cmyk(c);
        let r = |v: f64| format!("{}", round(v) as i64);
        self.fields = [
            format!("#{}", hex(c)),
            decimal(c).to_string(),
            c[0].to_string(),
            c[1].to_string(),
            c[2].to_string(),
            c[3].to_string(),
            r(cy * 100.0),
            r(m * 100.0),
            r(y * 100.0),
            r(k * 100.0),
            r(h * 360.0),
            r(s * 100.0),
            r(b * 100.0),
        ];
    }

    /// A colour from somewhere else (the palette, the screen, the clipboard): the current one
    /// becomes the previous one.
    pub fn take(&mut self, c: Rgba) {
        self.previous = Some(self.color);
        self.set(c);
    }

    /// "Pick color from clipboard" (CPW.cs:286-306).
    pub fn paste(&mut self, text: &str) {
        if let Some(c) = parse_color(text) {
            self.take(c);
        }
    }

    /// The screen colour picker's result (CPW.cs:264-271): taken and remembered.
    pub fn picked(&mut self, c: Rgba) {
        self.take(c);
        self.remember();
    }

    fn remember(&mut self) {
        add_recent(&mut self.recent, self.color);
        self.out.push(PickerOut::Recent(self.recent.clone()));
    }

    /// The window closes: the colour is remembered (CPW.cs:79-85).
    pub fn close(&mut self) {
        if !self.closed {
            self.closed = true;
            // A colour being picked for a setting is remembered only on OK.
            if !self.selecting {
                self.remember();
            }
        }
    }

    /// A field was typed in (CPW.cs:152-212).
    fn edited(&mut self, i: usize) {
        let f = &self.fields;
        // An emptied box counts as 0, as NumericUpDown's null Value does (CPW.cs:410).
        let n = |j: usize, max: i64| if f[j].trim().is_empty() { Some(0) } else { f[j].trim().parse::<i64>().ok().map(|v| v.clamp(0, max)) };
        let c = self.color;
        let new = match i {
            0 => {
                let t = f[0].trim();
                parse_hex(t, t.trim_start_matches('#').len() == 8)
            }
            1 => n(1, 16_777_215).map(|d| from_decimal(d as u32)),
            2..=5 => match (n(2, 255), n(3, 255), n(4, 255), n(5, 255)) {
                (Some(r), Some(g), Some(b), Some(a)) => Some([r as u8, g as u8, b as u8, a as u8]),
                _ => None,
            },
            6..=9 => match (n(6, 100), n(7, 100), n(8, 100), n(9, 100)) {
                (Some(cy), Some(m), Some(y), Some(k)) => Some(from_cmyk(cy as f64 / 100.0, m as f64 / 100.0, y as f64 / 100.0, k as f64 / 100.0, c[3])),
                _ => None,
            },
            _ => match (n(10, 360), n(11, 100), n(12, 100)) {
                (Some(h), Some(s), Some(b)) => Some(from_hsb(h as f64 / 360.0, s as f64 / 100.0, b as f64 / 100.0, c[3])),
                _ => None,
            },
        };
        if let Some(new) = new {
            let typed = self.fields[i].clone();
            self.set(new);
            // The field being typed in keeps its text.
            self.fields[i] = typed;
        }
    }

    /// The window's height for its palette rows (SizeToContent="Height").
    pub fn height(&self) -> f32 {
        16.0 + 376.0 + 12.0 + self.palette_h() + 16.0
    }

    fn palette(&self) -> Vec<Rgba> {
        if self.recent_selected { self.recent.clone() } else { STANDARD.iter().map(|c| [c[0], c[1], c[2], 255]).collect() }
    }

    fn palette_h(&self) -> f32 {
        let rows = self.palette().len().min(RECENT_MAX).div_ceil(16);
        1.0 + 12.0 + 32.0 + 10.0 + rows as f32 * 21.0 + 12.0 + 1.0
    }

    pub fn ui(&mut self, ui: &mut egui::Ui, gpu: &mut Gpu, dark: bool) {
        let sx = Sx::of(dark);
        let full = ui.max_rect();
        let p = ui.painter().clone();
        p.rect_filled(full, 0.0, sx.bg_main);
        let ctx = ui.ctx().clone();
        let inner = full.shrink(16.0);
        let font = theme::ui(sx::FONT);
        let label_h = ctx.fonts_mut(|f| f.row_height(&font));
        let panel = |r: Rect| {
            p.rect_filled(r, CornerRadius::same(4), sx.bg_panel);
            p.rect_stroke(r, CornerRadius::same(4), Stroke::new(1.0, sx.border), StrokeKind::Inside);
        };
        let modal = self.menu.is_some();

        // Left: the colour box and slider (342 x 300), then "Color mode".
        let left = Rect::from_min_size(inner.min, vec2(370.0, 376.0));
        panel(left);
        let picker = Rect::from_min_size(pos2(left.center().x - 171.0, left.min.y + 13.0), vec2(342.0, 300.0));
        self.picker_ui(ui, gpu, picker, modal);
        let row = Rect::from_min_size(pos2(left.min.x + 13.0, picker.max.y + 10.0), vec2(344.0, 40.0));
        let label_w = dlgui::text_w(&ctx, "Color mode", &font);
        p.text(pos2(row.min.x, row.center().y), Align2::LEFT_CENTER, "Color mode", font.clone(), sx.text);
        let combo = Rect::from_min_max(pos2(row.min.x + label_w + 10.0, row.min.y), row.max);
        let cr = ui.interact(combo, Id::NULL.with("cp-mode"), if modal { Sense::hover() } else { Sense::click() });
        dlgui::paint_button(&p, &sx, combo, Style::Normal, true, cr.hovered(), false);
        let mode_name = MODES.iter().find(|(m, _)| *m == self.mode).map(|m| m.1).unwrap_or("Hue");
        p.text(pos2(combo.min.x + 12.0, combo.center().y), Align2::LEFT_CENTER, mode_name, font.clone(), sx.text);
        crate::icons::modern(&p, "chevron-down", Rect::from_center_size(pos2(combo.max.x - 18.0, combo.center().y), vec2(12.0, 12.0)), 12.0, sx.text);
        if cr.clicked() {
            let entries = MODES.iter().enumerate().map(|(i, (m, l))| MenuEntry::Item { icon: None, label: l.to_string(), shortcut: String::new(), checked: Some(*m == self.mode), enabled: true, action: i as u32 }).collect();
            self.menu = Some((Popup::new(Id::NULL.with("cp-mode-menu"), combo.left_bottom(), entries), MenuKind::Mode));
        }

        // Right: the fields.
        let right = Rect::from_min_max(pos2(left.max.x + 12.0, inner.min.y), pos2(inner.max.x, left.max.y));
        panel(right);
        let body = right.shrink(13.0);
        let row_h = label_h + 4.0 + 40.0;
        let cell = |row: usize, col: usize, cols: usize| -> Rect {
            let w = (body.width() - 8.0 * (cols as f32 - 1.0)) / cols as f32;
            Rect::from_min_size(pos2(body.min.x + col as f32 * (w + 8.0), body.min.y + row as f32 * (row_h + 9.0)), vec2(w, row_h))
        };
        let labelled = |r: Rect, text: &str| -> Rect {
            p.text(pos2(r.center().x, r.min.y), Align2::CENTER_TOP, text, font.clone(), sx.text);
            Rect::from_min_max(pos2(r.min.x, r.max.y - 40.0), r.max)
        };
        // Row 0: Color name (read-only), Hex, Decimal.
        let name_box = labelled(cell(0, 0, 3), "Color name");
        p.rect_filled(name_box, CornerRadius::same(4), sx.control);
        p.rect_stroke(name_box, CornerRadius::same(4), Stroke::new(1.0, sx.border), StrokeKind::Inside);
        p.text(name_box.center(), Align2::CENTER_CENTER, crate::mainwin::truncate(&p, crate::colors::name_of(self.color[0], self.color[1], self.color[2]), font.clone(), name_box.width() - 16.0), font.clone(), sx.text);
        let mut boxes: Vec<(usize, Rect)> = vec![(0, labelled(cell(0, 1, 3), "Hex")), (1, labelled(cell(0, 2, 3), "Decimal"))];
        for (i, l) in ["Red", "Green", "Blue", "Alpha"].iter().enumerate() {
            boxes.push((2 + i, labelled(cell(1, i, 4), l)));
        }
        for (i, l) in ["Cyan %", "Magenta %", "Yellow %", "Key %"].iter().enumerate() {
            boxes.push((6 + i, labelled(cell(2, i, 4), l)));
        }
        for (i, l) in ["Hue °", "Saturation %", "Brightness %"].iter().enumerate() {
            boxes.push((10 + i, labelled(cell(3, i, 3), l)));
        }
        let mut edited = None;
        for (i, r) in boxes {
            if field(ui, &sx, r, Id::NULL.with(("cp-field", i)), &mut self.fields[i], modal) {
                edited = Some(i);
            }
        }
        if let Some(i) = edited {
            self.edited(i);
        }

        // Row 4: Current, Previous (click to swap), Copy.
        let cur = labelled(cell(4, 0, 3), "Current");
        swatch(&p, &sx, cur, Some(self.color));
        let prev = labelled(cell(4, 1, 3), "Previous");
        swatch(&p, &sx, prev, self.previous);
        let pr = ui.interact(prev, Id::NULL.with("cp-prev"), if modal { Sense::hover() } else { Sense::click() });
        if pr.clicked() {
            if let Some(old) = self.previous {
                self.previous = Some(self.color);
                self.set(old);
            }
        }
        let copy = Rect::from_min_max(pos2(cell(4, 2, 3).min.x, prev.min.y), cell(4, 2, 3).max);
        let cpr = ui.interact(copy, Id::NULL.with("cp-copy"), if modal { Sense::hover() } else { Sense::click() });
        dlgui::paint_button(&p, &sx, copy, Style::Normal, true, cpr.hovered(), false);
        let tw = dlgui::text_w(&ctx, "Copy", &font);
        let x0 = copy.center().x - (16.0 + 8.0 + tw + 8.0 + 11.0) / 2.0;
        crate::icons::modern(&p, "copy", Rect::from_min_size(pos2(x0, copy.center().y - 8.0), vec2(16.0, 16.0)), 16.0, sx.text);
        p.text(pos2(x0 + 24.0, copy.center().y), Align2::LEFT_CENTER, "Copy", font.clone(), sx.text);
        crate::icons::modern(&p, "chevron-down", Rect::from_min_size(pos2(x0 + 24.0 + tw + 8.0, copy.center().y - 5.5), vec2(11.0, 11.0)), 11.0, sx.text);
        if cpr.clicked() {
            let labels = ["Copy all details", "Copy RGB", "Copy hexadecimal", "Copy HSB", "Copy CMYK", "Copy decimal"];
            let entries = labels.iter().enumerate().map(|(i, l)| MenuEntry::plain(*l, i as u32)).collect();
            // BottomEdgeAlignedRight: under the button, its right edge on the button's.
            let w = 200.0;
            self.menu = Some((Popup::new(Id::NULL.with("cp-copy-menu"), pos2(copy.max.x - w, copy.max.y), entries), MenuKind::Copy));
        }

        // Bottom left: recent or standard colours.
        let pal = Rect::from_min_size(pos2(inner.min.x, left.max.y + 12.0), vec2(370.0, self.palette_h()));
        panel(pal);
        let pb = pal.shrink(13.0);
        let mut x = pb.min.x;
        for (on, label) in [(true, "Recent colors"), (false, "Standard colors")] {
            let w = 20.0 + 8.0 + dlgui::text_w(&ctx, label, &font);
            let r = Rect::from_min_size(pos2(x, pb.min.y), vec2(w, 32.0));
            let resp = ui.interact(r, Id::NULL.with(("cp-radio", label)), if modal { Sense::hover() } else { Sense::click() });
            radio(&p, &sx, r, label, self.recent_selected == on, resp.hovered());
            if resp.clicked() && self.recent_selected != on {
                self.recent_selected = on;
                self.out.push(PickerOut::RecentSelected(on));
            }
            x += w + 8.0;
        }
        let colors = self.palette();
        for (i, c) in colors.iter().take(RECENT_MAX).enumerate() {
            let r = Rect::from_min_size(pos2(pb.min.x + (i % 16) as f32 * 21.0, pb.min.y + 32.0 + 10.0 + (i / 16) as f32 * 21.0), vec2(21.0, 21.0));
            let resp = ui.interact(r, Id::NULL.with(("cp-swatch", i)), if modal { Sense::hover() } else { Sense::click() });
            if resp.hovered() {
                p.rect_filled(r, CornerRadius::same(4), sx.control_hover);
            }
            p.rect_filled(r.shrink(1.0), CornerRadius::same(3), color32(*c));
            if resp.clicked() {
                self.take(*c);
            }
        }

        // Bottom right: pick from screen, pick from clipboard, and OK and Cancel when picking
        // for a setting.
        let y = pal.max.y - 40.0;
        let mut right = inner.max.x;
        if self.selecting {
            let cancel = Rect::from_min_size(pos2(right - 96.0, y), vec2(96.0, 40.0));
            let ok = Rect::from_min_size(pos2(cancel.min.x - 8.0 - 96.0, y), vec2(96.0, 40.0));
            right = ok.min.x - 8.0;
            if dlgui::button(ui, &sx, ok, Id::NULL.with("cp-ok"), "OK", dlgui::Style::Primary, !modal).clicked() {
                self.accept();
            }
            if dlgui::button(ui, &sx, cancel, Id::NULL.with("cp-cancel"), "Cancel", dlgui::Style::Normal, !modal).clicked() {
                self.close();
            }
            if !modal && self.menu.is_none() && !ui.ctx().text_edit_focused() && ui.input(|i| i.key_pressed(egui::Key::Enter)) {
                self.accept();
            }
        }
        let clip = Rect::from_min_size(pos2(right - 38.0, y), vec2(38.0, 40.0));
        let screen = Rect::from_min_size(pos2(clip.min.x - 8.0 - 38.0, y), vec2(38.0, 40.0));
        if dlgui::icon_button(ui, &sx, screen, Id::NULL.with("cp-screen"), "screen-color-picker", 16.0, !modal, Some("Pick color from screen...")).clicked() {
            self.out.push(PickerOut::PickScreen);
        }
        if dlgui::icon_button(ui, &sx, clip, Id::NULL.with("cp-clip"), "clipboard-paste", 16.0, !modal, Some("Pick color from clipboard")).clicked() {
            self.out.push(PickerOut::ReadClipboard);
        }

        // The open menu.
        if let Some((popup, kind)) = self.menu.as_mut() {
            match menus::show(&ctx, popup, dark) {
                menus::Outcome::Open => {}
                menus::Outcome::Dismissed => self.menu = None,
                menus::Outcome::Chose(a) => {
                    let kind = *kind;
                    self.menu = None;
                    match kind {
                        MenuKind::Mode => self.mode = MODES.get(a as usize).map(|m| m.0).unwrap_or(Mode::Hue),
                        MenuKind::Copy => self.copy(a),
                    }
                }
            }
        } else if ui.input(|i| i.key_pressed(egui::Key::Escape)) {
            // CPW.cs:388-394.
            self.close();
        }
    }

    /// CPW.cs:332-386: copying also remembers the colour.
    fn copy(&mut self, which: u32) {
        let c = self.color;
        let (h, s, b) = to_hsb(c);
        let (cy, m, y, k) = to_cmyk(c);
        let text = match which {
            0 => details(c),
            1 => format!("{}, {}, {}", c[0], c[1], c[2]),
            2 => format!("#{}", hex(c)),
            3 => format!("{}°, {}%, {}%", one(h * 360.0), one(s * 100.0), one(b * 100.0)),
            4 => format!("{}%, {}%, {}%, {}%", one(cy * 100.0), one(m * 100.0), one(y * 100.0), one(k * 100.0)),
            _ => decimal(c).to_string(),
        };
        self.remember();
        self.out.push(PickerOut::CopyText(text));
    }

    /// The colour box and slider: 12 apart, the slider 30 wide (ACP.cs:29-30), a grey frame,
    /// a ring in the box and a bar on the slider.
    fn picker_ui(&mut self, ui: &mut egui::Ui, gpu: &mut Gpu, r: Rect, modal: bool) {
        let p = ui.painter().clone();
        let bx = Rect::from_min_size(r.min, vec2(r.width() - 30.0 - 12.0, r.height()));
        let sl = Rect::from_min_size(pos2(bx.max.x + 12.0, r.min.y), vec2(30.0, r.height()));
        let ppp = ui.ctx().pixels_per_point();
        let key = (self.color, self.mode, ppp.to_bits());
        if self.tex.as_ref().is_none_or(|(_, k)| *k != key) {
            if let Some((t, _)) = self.tex.take() {
                t.into_iter().for_each(|t| gpu.free(t));
            }
            let mut make = |rect: Rect, slider: bool| -> Option<TextureId> {
                let (w, h) = (((rect.width() * ppp).round() as u32).max(1), ((rect.height() * ppp).round() as u32).max(1));
                let mut bgra = Vec::with_capacity((w * h * 4) as usize);
                for y in 0..h {
                    let ny = y as f64 / (h.max(2) - 1) as f64;
                    for x in 0..w {
                        let nx = x as f64 / (w.max(2) - 1) as f64;
                        let c = pixel(self.mode, slider, nx, ny, self.color);
                        bgra.extend_from_slice(&[c[2], c[1], c[0], 255]);
                    }
                }
                lx_core::Bitmap::from_bgra(w, h, bgra).and_then(|b| gpu.upload(&b, false))
            };
            match (make(bx, false), make(sl, true)) {
                (Some(a), Some(b)) => self.tex = Some(([a, b], key)),
                (a, b) => a.into_iter().chain(b).for_each(|t| gpu.free(t)),
            }
        }
        let uv = Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0));
        if let Some(([a, b], _)) = self.tex {
            p.image(a, bx, uv, Color32::WHITE);
            p.image(b, sl, uv, Color32::WHITE);
        }
        let frame = Stroke::new(1.0, Color32::from_rgb(95, 95, 95));
        p.rect_stroke(bx, 0.0, frame, StrokeKind::Inside);
        p.rect_stroke(sl, 0.0, frame, StrokeKind::Inside);
        let ((mx, my), sy) = markers(self.mode, self.color);
        let at = pos2(bx.min.x + mx as f32 * bx.width(), bx.min.y + my as f32 * bx.height());
        p.circle_stroke(at, 6.0, Stroke::new(3.0, Color32::BLACK));
        p.circle_stroke(at, 6.0, Stroke::new(1.5, Color32::WHITE));
        let y = sl.min.y + sy as f32 * sl.height();
        let bar = Rect::from_min_max(pos2(sl.min.x - 3.0, y - 5.0), pos2(sl.max.x + 3.0, y + 5.0));
        p.rect_stroke(bar, 0.0, Stroke::new(3.0, Color32::BLACK), StrokeKind::Middle);
        p.rect_stroke(bar, 0.0, Stroke::new(1.0, Color32::WHITE), StrokeKind::Middle);

        // A press in either starts a drag that follows the pointer (ACP.cs:88-117).
        let resp = ui.interact(r, Id::NULL.with("cp-picker"), if modal { Sense::hover() } else { Sense::click_and_drag() });
        let (pointer, pressed) = ui.input(|i| (i.pointer.interact_pos(), i.pointer.primary_pressed().then(|| i.pointer.press_origin()).flatten()));
        // Only a left press inside the box or the slider starts picking (ACP.cs:88-97).
        if self.drag.is_none() && resp.hovered() && !modal {
            if let Some(at) = pressed.filter(|a| bx.contains(*a) || sl.contains(*a)) {
                self.drag = Some(sl.contains(at));
            }
        }
        if let (Some(slider), Some(at)) = (self.drag, pointer) {
            let f = |v: f32, a: f32, len: f32| ((v - a) / (len - 1.0).max(1.0)).clamp(0.0, 1.0) as f64;
            let (x, y) = (f(at.x, bx.min.x, bx.width()), f(at.y, bx.min.y, bx.height()));
            let syv = f(at.y, sl.min.y, sl.height());
            let c = pick(self.mode, slider, x, if slider { syv } else { y }, self.color);
            if c != self.color {
                self.set(c);
            }
        }
        if !ui.input(|i| i.pointer.primary_down()) {
            self.drag = None;
        }
    }
}

/// A 40 px box with centred text (a TextBox or NumericUpDown without spinners). True when typed in.
fn field(ui: &mut egui::Ui, sx: &Sx, r: Rect, id: Id, value: &mut String, modal: bool) -> bool {
    let focused = ui.memory(|m| m.focused()) == Some(id);
    ui.painter().rect_filled(r, CornerRadius::same(4), sx.control);
    ui.painter().rect_stroke(r, CornerRadius::same(4), Stroke::new(1.0, if focused { sx.accent_border } else { sx.border }), StrokeKind::Inside);
    let mut child = ui.new_child(egui::UiBuilder::new().max_rect(r));
    // An open menu takes the next click itself (and closes); the boxes stay as they are.
    let _ = modal;
    egui::TextEdit::singleline(value)
        .id(id)
        .font(theme::ui(sx::FONT))
        .text_color(sx.text)
        .frame(egui::Frame::NONE.inner_margin(egui::Margin::symmetric(8, 6)))
        .align(Align2::CENTER_CENTER)
        .desired_width(r.width())
        .min_size(r.size())
        .show(&mut child)
        .response
        .changed()
}

/// A colour on the small checkerboard in a 1 px frame (the Current / Previous boxes).
fn swatch(p: &egui::Painter, sx: &Sx, r: Rect, c: Option<Rgba>) {
    dlgui::checker(&p.with_clip_rect(r.shrink(1.0)), r.shrink(1.0), sx, 4.0);
    if let Some(c) = c {
        p.rect_filled(r.shrink(1.0), CornerRadius::same(3), color32(c));
    }
    p.rect_stroke(r, CornerRadius::same(4), Stroke::new(1.0, sx.border), StrokeKind::Inside);
}

/// A Fluent radio button: a 20 px ring, filled with the accent and a dot when on.
fn radio(p: &egui::Painter, sx: &Sx, r: Rect, label: &str, on: bool, hover: bool) {
    let c = pos2(r.min.x + 10.0, r.center().y);
    if on {
        p.circle_filled(c, 10.0, sx.accent);
        p.circle_filled(c, if hover { 5.0 } else { 4.0 }, sx.on_accent);
    } else {
        p.circle_filled(c, 10.0, sx.control);
        p.circle_stroke(c, 9.5, Stroke::new(1.0, if hover { sx.accent_border } else { sx.text_secondary }));
    }
    p.text(pos2(r.min.x + 28.0, r.center().y), Align2::LEFT_CENTER, label, theme::ui(sx::FONT), sx.text);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn hsb_and_cmyk_follow_sharex() {
        assert_eq!(to_hsb([255, 0, 0, 255]), (0.0, 1.0, 1.0));
        let (h, s, b) = to_hsb([0, 128, 255, 255]);
        assert!(((h * 360.0) - 209.882).abs() < 0.01 && (s - 1.0).abs() < 1e-9 && (b - 1.0).abs() < 1e-9, "{h} {s} {b}");
        // HSBToColor round trips the primaries and greys.
        for c in [[255, 0, 0, 255], [0, 255, 0, 255], [0, 0, 255, 255], [128, 128, 128, 255], [255, 255, 0, 255], [0, 0, 0, 7]] {
            let (h, s, b) = to_hsb(c);
            assert_eq!(from_hsb(h, s, b, c[3]), c);
        }
        assert_eq!(from_hsb(200.0 / 360.0, 0.5, 0.8, 255), [102, 170, 204, 255]);
        assert_eq!(to_cmyk([0, 0, 0, 255]), (0.0, 0.0, 0.0, 1.0));
        let (c, m, y, k) = to_cmyk([255, 128, 0, 255]);
        assert!((c - 0.0).abs() < 1e-9 && (m - 127.0 / 255.0).abs() < 1e-9 && (y - 1.0).abs() < 1e-9 && k.abs() < 1e-9);
        assert_eq!(from_cmyk(0.0, 0.5, 1.0, 0.0, 255), [255, 128, 0, 255]);
        assert_eq!(from_cmyk(0.0, 0.0, 0.0, 1.0, 9), [0, 0, 0, 9]);
    }

    #[test]
    fn hex_decimal_and_parsing() {
        assert_eq!(hex([9, 170, 255, 255]), "09AAFF");
        assert_eq!(parse_hex("#09aaff", false), Some([9, 170, 255, 255]));
        assert_eq!(parse_hex("0x09AAFF80", true), Some([9, 170, 255, 128]));
        assert_eq!(parse_hex("09AAF", false), None);
        assert_eq!(parse_hex("GGAAFF", false), None);
        assert_eq!(decimal([1, 2, 3, 255]), 66051);
        assert_eq!(from_decimal(16_777_215), [255, 255, 255, 255]);
        assert_eq!(parse_color(" #FF8000 "), Some([255, 128, 0, 255]));
        assert_eq!(parse_color("rgb(10, 20, 30)"), Some([10, 20, 30, 255]));
        assert_eq!(parse_color("10 20 30"), Some([10, 20, 30, 255]));
        assert_eq!(parse_color("10, 20, 256"), None);
        assert_eq!(parse_color("01, 2, 199"), Some([1, 2, 199, 255]));
        assert_eq!(parse_color("001, 2, 3"), None, "three digits must start with 1 or 2");
        assert_eq!(parse_color(",1,2,3"), None);
        assert_eq!(parse_color("rgb( 1 2 3 )"), None);
        assert_eq!(parse_color("not a colour at all"), None);
        assert_eq!(parse_color("#FF8000                 x"), None, "over 20 characters");
    }

    #[test]
    fn one_decimal_rounds_halves_away_from_zero() {
        assert_eq!(one(236.25), "236.3");
        assert_eq!(one(0.25), "0.3");
        assert_eq!(copy_text([0, 5, 80, 255], 3), "236.3°, 100.0%, 31.4%");
    }

    fn copy_text(c: Rgba, which: u32) -> String {
        let mut p = ColorPicker::new(vec![], true, None);
        p.set(c);
        p.copy(which);
        p.out.into_iter().find_map(|o| if let PickerOut::CopyText(t) = o { Some(t) } else { None }).unwrap()
    }

    #[test]
    fn details_text() {
        let d = details([255, 128, 0, 255]);
        assert!(d.starts_with("RGBA (Red, Green, Blue, Alpha) = 255, 128, 0, 255\r\nHSB (Hue, Saturation, Brightness) = 30.1°, 100.0%, 100.0%\r\n"), "{d}");
        assert!(d.contains("Hex (RGB, RGBA, ARGB) = #FF8000, #FF8000FF, #FFFF8000"));
        assert!(d.ends_with("Decimal (RGB, RGBA, ARGB) = 16744448, -8388353, -32768"), "{d}");
    }

    #[test]
    fn recent_colours() {
        let mut list = vec![[1, 1, 1, 255], [2, 2, 2, 255]];
        add_recent(&mut list, [2, 2, 2, 255]);
        assert_eq!(list, vec![[2, 2, 2, 255], [1, 1, 1, 255]]);
        for i in 0..40 {
            add_recent(&mut list, [i, 0, 0, 255]);
        }
        assert_eq!(list.len(), RECENT_MAX);
        assert_eq!(color_to_setting([1, 2, 3, 255]), "1, 2, 3");
        assert_eq!(color_to_setting([1, 2, 3, 4]), "4, 1, 2, 3");
        assert_eq!(color_from_setting("4, 1, 2, 3"), Some([1, 2, 3, 4]));
        assert_eq!(color_from_setting("Red"), Some([255, 0, 0, 255]));
        assert_eq!(color_from_setting("Not a colour"), None);
    }

    #[test]
    fn the_box_and_slider() {
        let red = [255, 0, 0, 255];
        // Hue mode: the slider is the hue at full colour; the box saturation across,
        // brightness down.
        assert_eq!(pixel(Mode::Hue, true, 0.0, 0.0, red), [255, 0, 0, 255]);
        assert_eq!(pixel(Mode::Hue, false, 0.0, 0.0, red), [255, 255, 255, 255]);
        assert_eq!(pixel(Mode::Hue, false, 1.0, 1.0, red), [0, 0, 0, 255]);
        assert_eq!(pick(Mode::Hue, false, 1.0, 0.0, [10, 20, 30, 40]), [0, 127, 255, 40], "alpha kept");
        assert_eq!(pick(Mode::Red, true, 0.3, 0.0, [1, 2, 3, 4]), [255, 2, 3, 4]);
        assert_eq!(markers(Mode::Hue, red), ((1.0, 0.0), 1.0));
        assert_eq!(markers(Mode::Blue, [0, 255, 128, 255]).1, 1.0 - 128.0 / 255.0);
    }

    #[test]
    fn picking_for_a_setting_answers_on_ok_only() {
        let mut p = ColorPicker::selecting([10, 20, 30, 40], Vec::new(), true);
        assert_eq!((p.color, p.previous()), ([10, 20, 30, 40], Some([10, 20, 30, 40])));
        p.close();
        assert!(p.closed && p.selected.is_none() && p.recent.is_empty(), "Cancel: no answer, nothing remembered");
        let mut p = ColorPicker::selecting([10, 20, 30, 40], Vec::new(), true);
        p.take([1, 2, 3, 255]);
        p.accept();
        assert_eq!(p.selected, Some([1, 2, 3, 255]));
        assert_eq!(p.recent.first(), Some(&[1, 2, 3, 255]));
    }

    #[test]
    fn opening_takes_a_colour_from_the_clipboard() {
        let p = ColorPicker::new(vec![], true, Some("#336699"));
        assert_eq!((p.color, p.previous()), ([0x33, 0x66, 0x99, 255], Some([255, 0, 0, 255])));
        let p = ColorPicker::new(vec![], true, Some("hello"));
        assert_eq!((p.color, p.previous()), ([255, 0, 0, 255], None));
    }

    #[test]
    fn typing_in_a_field() {
        let mut p = ColorPicker::new(vec![], false, None);
        p.fields[0] = "#00FF0080".into();
        p.edited(0);
        assert_eq!(p.color, [0, 255, 0, 128]);
        assert_eq!(p.fields[0], "#00FF0080", "the field being typed in keeps its text");
        assert_eq!(p.fields[5], "128");
        p.fields[1] = "255".into();
        p.edited(1);
        assert_eq!(p.color, [0, 0, 255, 255], "decimal is opaque RGB");
        p.fields[10] = "120".into();
        p.edited(10);
        assert_eq!(p.color, [0, 255, 0, 255]);
        p.fields[3] = "".into();
        p.edited(3);
        assert_eq!(p.color, [0, 0, 0, 255], "an emptied box is 0");
        p.fields[3] = "x".into();
        p.edited(3);
        assert_eq!(p.color, [0, 0, 0, 255], "text that is no number changes nothing");
        p.fields[3] = "0".into();
        p.fields[2] = "999".into();
        p.edited(2);
        assert_eq!(p.color[0], 255, "clamped");
    }

    #[test]
    fn closing_and_copying_remember_the_colour() {
        let mut p = ColorPicker::new(vec![[1, 2, 3, 255]], true, None);
        p.copy(2);
        assert_eq!(p.out, vec![PickerOut::Recent(vec![[255, 0, 0, 255], [1, 2, 3, 255]]), PickerOut::CopyText("#FF0000".into())]);
        p.out.clear();
        p.close();
        p.close();
        assert_eq!(p.out.len(), 1);
    }
}
