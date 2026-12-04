//! ShareX's AccentPalette and ThemeManager.ApplyAccentColor: from one accent colour (the one
//! picked in Application settings > Theme, or Windows' own), the fill, the text on it, and the
//! accent text and borders that stay readable on each theme's backgrounds (WCAG AA).

use std::sync::RwLock;

pub type Rgb = [u8; 3];

const TEXT_CONTRAST: f64 = 4.5;
const NON_TEXT_CONTRAST: f64 = 3.0;
const GRADIENT_DARKEN: f64 = 0.10;
const LIGHT_TEXT: Rgb = [0xFF, 0xFF, 0xFF];
const DARK_TEXT: Rgb = [0x11, 0x11, 0x11];
const WHITE: Rgb = [255, 255, 255];
const BLACK: Rgb = [0, 0, 0];
const STEPS: i32 = 100;
/// ShareX's default accent.
pub const DEFAULT: Rgb = [0x09, 0xAA, 0xFF];

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Palette {
    pub accent: Rgb,
    pub fill_start: Rgb,
    pub fill_end: Rgb,
    pub on_fill: Rgb,
    pub text: Rgb,
    pub border: Rgb,
}

fn lin(c: u8) -> f64 {
    let v = c as f64 / 255.0;
    if v <= 0.03928 {
        v / 12.92
    } else {
        ((v + 0.055) / 1.055).powf(2.4)
    }
}

pub fn luminance(c: Rgb) -> f64 {
    0.2126 * lin(c[0]) + 0.7152 * lin(c[1]) + 0.0722 * lin(c[2])
}

pub fn contrast(a: Rgb, b: Rgb) -> f64 {
    let (x, y) = (luminance(a), luminance(b));
    (x.max(y) + 0.05) / (x.min(y) + 0.05)
}

fn blend(from: Rgb, to: Rgb, t: f64) -> Rgb {
    let f = |a: u8, b: u8| (a as f64 + (b as f64 - a as f64) * t).round() as u8;
    [f(from[0], to[0]), f(from[1], to[1]), f(from[2], to[2])]
}

fn darken(c: Rgb, amount: f64) -> Rgb {
    let k = (1.0 - amount).clamp(0.0, 1.0);
    [(c[0] as f64 * k).round() as u8, (c[1] as f64 * k).round() as u8, (c[2] as f64 * k).round() as u8]
}

fn fill_contrast(text: Rgb, fill: Rgb) -> f64 {
    contrast(text, fill).min(contrast(text, darken(fill, GRADIENT_DARKEN)))
}

fn nudge(accent: Rgb, text: Rgb, target: Rgb) -> (Rgb, i32) {
    for step in 0..=STEPS {
        let fill = blend(accent, target, step as f64 / STEPS as f64);
        if fill_contrast(text, fill) >= TEXT_CONTRAST {
            return (fill, step);
        }
    }
    (target, STEPS + 1)
}

/// GetFill: the fill nudged as little as needed for white or dark text on it.
fn fill(accent: Rgb) -> (Rgb, Rgb) {
    let light = nudge(accent, LIGHT_TEXT, BLACK);
    let dark = nudge(accent, DARK_TEXT, WHITE);
    if light.1 != dark.1 {
        return if light.1 < dark.1 { (light.0, LIGHT_TEXT) } else { (dark.0, DARK_TEXT) };
    }
    if fill_contrast(LIGHT_TEXT, light.0) >= fill_contrast(DARK_TEXT, dark.0) {
        (light.0, LIGHT_TEXT)
    } else {
        (dark.0, DARK_TEXT)
    }
}

fn reach(c: Rgb, target: Rgb, ok: impl Fn(Rgb) -> bool) -> Rgb {
    (0..=STEPS).map(|s| blend(c, target, s as f64 / STEPS as f64)).find(|x| ok(*x)).unwrap_or(target)
}

impl Palette {
    /// AccentPalette.Create for a theme's surfaces.
    pub fn new(accent: Rgb, surfaces: &[Rgb]) -> Self {
        let (fill_start, on_fill) = fill(accent);
        let avg = surfaces.iter().map(|s| luminance(*s)).sum::<f64>() / surfaces.len().max(1) as f64;
        let away = if avg < 0.5 { WHITE } else { BLACK };
        let meets = |c: Rgb, r: f64| surfaces.iter().all(|s| contrast(c, *s) >= r);
        Palette { accent, fill_start, fill_end: darken(fill_start, GRADIENT_DARKEN), on_fill, text: reach(accent, away, |c| meets(c, TEXT_CONTRAST)), border: reach(fill_start, away, |c| meets(c, NON_TEXT_CONTRAST)) }
    }
}

/// AccentSurfaceKeys of each theme: main, panel, popup, menu, toolbar, control, control hover.
const DARK_SURFACES: [Rgb; 7] = [[0x27, 0x27, 0x27], [0x24, 0x24, 0x24], [0x2E, 0x2E, 0x2E], [0x2B, 0x2B, 0x2B], [0x22, 0x22, 0x22], [0x2E, 0x2E, 0x2E], [0x3A, 0x3A, 0x3A]];
const LIGHT_SURFACES: [Rgb; 7] = [[0xF5, 0xF5, 0xF7], [0xFD, 0xFD, 0xFD], [0xFD, 0xFD, 0xFD], [0xF2, 0xF2, 0xF2], [0xFD, 0xFD, 0xFD], [0xF5, 0xF5, 0xF7], [0xEB, 0xEB, 0xEF]];

/// The palettes in use (dark, light); None means ShareX's default accent as drawn by `Sx`.
static CURRENT: RwLock<Option<(Rgb, Palette, Palette)>> = RwLock::new(None);

/// ApplyAccentColor; true when the accent changed.
pub fn apply(accent: Rgb) -> bool {
    if CURRENT.read().ok().and_then(|c| c.map(|c| c.0)) == Some(accent) {
        return false;
    }
    let set = (accent != DEFAULT).then(|| (accent, Palette::new(accent, &DARK_SURFACES), Palette::new(accent, &LIGHT_SURFACES)));
    let changed = CURRENT.read().map(|c| c.map(|c| c.0) != set.map(|s| s.0)).unwrap_or(true);
    if let Ok(mut c) = CURRENT.write() {
        *c = set;
    }
    changed
}

/// The palette for a theme, when the accent is not ShareX's default.
pub fn current(dark: bool) -> Option<Palette> {
    CURRENT.read().ok().and_then(|c| c.map(|(_, d, l)| if dark { d } else { l }))
}

/// The accent the settings ask for: Windows' accent when following it (and it can be read),
/// otherwise ThemeOptions.AccentColorHex.
pub fn from_settings(app: &crate::appsettings::AppDoc) -> Rgb {
    if app.bool("ThemeOptions.UseSystemAccentColor") {
        if let Some(c) = lx_platform::os::wins::system_accent() {
            return c;
        }
    }
    parse_hex(app.str("ThemeOptions.AccentColorHex")).unwrap_or(DEFAULT)
}

/// "#RRGGBB" (or "#AARRGGBB", the alpha dropped as ShareX's Opaque does).
pub fn parse_hex(s: &str) -> Option<Rgb> {
    let h = s.trim().trim_start_matches('#');
    let v = u32::from_str_radix(h, 16).ok()?;
    match h.len() {
        6 | 8 => Some([(v >> 16) as u8, (v >> 8) as u8, v as u8]),
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_default_accent_gives_sharexs_own_colours() {
        // ShareXTheme.axaml's resolved values for #09AAFF.
        let d = Palette::new(DEFAULT, &DARK_SURFACES);
        assert_eq!(d.fill_start, DEFAULT);
        assert_eq!(d.on_fill, DARK_TEXT);
        assert_eq!(d.fill_end, [0x08, 0x99, 0xE6]);
        let l = Palette::new(DEFAULT, &LIGHT_SURFACES);
        assert!(contrast(l.text, [0xFD, 0xFD, 0xFD]) >= TEXT_CONTRAST);
        assert!(contrast(l.border, [0xF5, 0xF5, 0xF7]) >= NON_TEXT_CONTRAST);
    }

    #[test]
    fn every_palette_is_readable() {
        for accent in [[0xFF, 0xFF, 0x00], [0x10, 0x10, 0x60], [0xEC, 0x48, 0x99], [0x64, 0x74, 0x8B], [0, 0, 0], [255, 255, 255]] {
            for surfaces in [&DARK_SURFACES[..], &LIGHT_SURFACES[..]] {
                let p = Palette::new(accent, surfaces);
                assert!(fill_contrast(p.on_fill, p.fill_start) >= TEXT_CONTRAST, "{accent:?}");
                assert!(surfaces.iter().all(|s| contrast(p.text, *s) >= TEXT_CONTRAST), "{accent:?}");
                assert!(surfaces.iter().all(|s| contrast(p.border, *s) >= NON_TEXT_CONTRAST), "{accent:?}");
            }
        }
    }

    #[test]
    fn hex_reads_both_lengths() {
        assert_eq!(parse_hex("#6366F1"), Some([0x63, 0x66, 0xF1]));
        assert_eq!(parse_hex("#FF6366F1"), Some([0x63, 0x66, 0xF1]));
        assert_eq!(parse_hex("nope"), None);
    }
}
