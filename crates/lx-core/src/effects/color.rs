//! The adjustments (spec §4.1): colour matrices as Skia applies them (unpremultiplied 0..1,
//! offsets in 0..1, clamped), gamma, replace colour, selective colour and colour depth.

use super::model::{Color, Effect, Kind};
use super::raster::par_rows;
use crate::bitmap::Bitmap;

/// A colour matrix in ShareX's row-vector layout: `m[input][output]`, inputs R, G, B, A and
/// the offset row; outputs R, G, B, A.
pub type Matrix = [[f32; 4]; 5];

pub const IDENTITY: Matrix = [[1.0, 0.0, 0.0, 0.0], [0.0, 1.0, 0.0, 0.0], [0.0, 0.0, 1.0, 0.0], [0.0, 0.0, 0.0, 1.0], [0.0, 0.0, 0.0, 0.0]];

const RW: f32 = 0.212671;
const GW: f32 = 0.715160;
const BW: f32 = 0.072169;

/// SkiaColorMatrixManager's matrix for an adjustment effect.
pub fn matrix_of(e: &Effect) -> Matrix {
    let v = |n: &str| e.f32(n);
    match e.kind {
        Some(Kind::Alpha) => alpha(v("Value"), v("Addition")),
        Some(Kind::BlackWhite) => [[1.5, 1.5, 1.5, 0.0], [1.5, 1.5, 1.5, 0.0], [1.5, 1.5, 1.5, 0.0], [0.0, 0.0, 0.0, 1.0], [-1.0, -1.0, -1.0, 0.0]],
        Some(Kind::Brightness) => {
            let x = v("Value");
            [[1.0, 0.0, 0.0, 0.0], [0.0, 1.0, 0.0, 0.0], [0.0, 0.0, 1.0, 0.0], [0.0, 0.0, 0.0, 1.0], [x, x, x, 0.0]]
        }
        Some(Kind::ColorMatrix) => [
            [v("Rr"), v("Gr"), v("Br"), v("Ar")],
            [v("Rg"), v("Gg"), v("Bg"), v("Ag")],
            [v("Rb"), v("Gb"), v("Bb"), v("Ab")],
            [v("Ra"), v("Ga"), v("Ba"), v("Aa")],
            [v("Ro"), v("Go"), v("Bo"), v("Ao")],
        ],
        Some(Kind::Colorize) => {
            let c = e.color("Color");
            let (r, g, b) = (c.r as f32 / 255.0, c.g as f32 / 255.0, c.b as f32 / 255.0);
            let x = v("Value");
            let inv = 1.0 - x;
            [
                [inv + x * r * RW, x * g * RW, x * b * RW, 0.0],
                [x * r * GW, inv + x * g * GW, x * b * GW, 0.0],
                [x * r * BW, x * g * BW, inv + x * b * BW, 0.0],
                [0.0, 0.0, 0.0, 1.0],
                [0.0; 4],
            ]
        }
        Some(Kind::Contrast) => {
            let x = v("Value");
            [[x, 0.0, 0.0, 0.0], [0.0, x, 0.0, 0.0], [0.0, 0.0, x, 0.0], [0.0, 0.0, 0.0, 1.0], [0.0; 4]]
        }
        Some(Kind::Grayscale) => {
            let x = v("Value");
            [[RW * x, RW * x, RW * x, 0.0], [GW * x, GW * x, GW * x, 0.0], [BW * x, BW * x, BW * x, 0.0], [0.0, 0.0, 0.0, 1.0], [0.0; 4]]
        }
        Some(Kind::Hue) => hue(v("Angle")),
        Some(Kind::Inverse) => [[-1.0, 0.0, 0.0, 0.0], [0.0, -1.0, 0.0, 0.0], [0.0, 0.0, -1.0, 0.0], [0.0, 0.0, 0.0, 1.0], [1.0, 1.0, 1.0, 0.0]],
        Some(Kind::Polaroid) => [[1.438, -0.062, -0.062, 0.0], [-0.122, 1.378, -0.122, 0.0], [-0.016, -0.016, 1.483, 0.0], [0.0, 0.0, 0.0, 1.0], [-0.03, 0.05, -0.02, 0.0]],
        Some(Kind::Saturation) => {
            let x = v("Value");
            let k = 1.0 - x;
            [[k * RW + x, k * RW, k * RW, 0.0], [k * GW, k * GW + x, k * GW, 0.0], [k * BW, k * BW, k * BW + x, 0.0], [0.0, 0.0, 0.0, 1.0], [0.0; 4]]
        }
        Some(Kind::Sepia) => {
            let x = v("Value");
            [[0.393 * x, 0.349 * x, 0.272 * x, 0.0], [0.769 * x, 0.686 * x, 0.534 * x, 0.0], [0.189 * x, 0.168 * x, 0.131 * x, 0.0], [0.0, 0.0, 0.0, 1.0], [0.0; 4]]
        }
        _ => IDENTITY,
    }
}

pub fn alpha(value: f32, add: f32) -> Matrix {
    [[1.0, 0.0, 0.0, 0.0], [0.0, 1.0, 0.0, 0.0], [0.0, 0.0, 1.0, 0.0], [0.0, 0.0, 0.0, value], [0.0, 0.0, 0.0, add]]
}

/// SkiaColorMatrixManager.Mask: every pixel the colour, alpha × colour alpha × opacity.
pub fn mask(opacity: f32, c: &Color) -> Matrix {
    [[0.0; 4], [0.0; 4], [0.0; 4], [0.0, 0.0, 0.0, c.a as f32 / 255.0 * opacity], [c.r as f32 / 255.0, c.g as f32 / 255.0, c.b as f32 / 255.0, 0.0]]
}

pub fn hue(angle: f32) -> Matrix {
    let a = angle * (std::f64::consts::PI / 180.0) as f32;
    // Math.Cos and Math.Sin in doubles, cast to float.
    let (c, s) = ((a as f64).cos() as f32, (a as f64).sin() as f32);
    [
        [(RW + c * (1.0 - RW)) + s * -RW, (RW + c * -RW) + s * 0.143, (RW + c * -RW) + s * -(1.0 - RW), 0.0],
        [(GW + c * -GW) + s * -GW, (GW + c * (1.0 - GW)) + s * 0.14, (GW + c * -GW) + s * GW, 0.0],
        [(BW + c * -BW) + s * (1.0 - BW), (BW + c * -BW) + s * -0.283, (BW + c * (1.0 - BW)) + s * BW, 0.0],
        [0.0, 0.0, 0.0, 1.0],
        [0.0; 4],
    ]
}

/// ImageColorMatrix.Apply: Skia's colour matrix filter (spec §2), in place.
pub fn apply_matrix(b: &mut Bitmap, m: &Matrix) {
    let row = b.stride();
    // A matrix that ignores alpha and the other channels' cross terms on opaque pixels could
    // use tables; the general path is fast enough across cores.
    par_rows(b.bgra_mut(), row, |_, band| {
        for p in band.chunks_exact_mut(4) {
            let (r, g, bl, a) = (p[2] as f32 / 255.0, p[1] as f32 / 255.0, p[0] as f32 / 255.0, p[3] as f32 / 255.0);
            let out = |c: usize| {
                let v = r * m[0][c] + g * m[1][c] + bl * m[2][c] + a * m[3][c] + m[4][c];
                (v.clamp(0.0, 1.0) * 255.0 + 0.5) as u8
            };
            let (nr, ng, nb, na) = (out(0), out(1), out(2), out(3));
            p[0] = nb;
            p[1] = ng;
            p[2] = nr;
            p[3] = na;
        }
    });
}

/// SkiaColorMatrixManager.ChangeGamma: a table on R, G, B; `value` clamped to 0.1..5.
pub fn gamma(mut b: Bitmap, value: f32) -> Bitmap {
    // `1 / value` is a float division; Math.Pow works in doubles.
    let inv = (1.0f32 / value.clamp(0.1, 5.0)) as f64;
    let mut t = [0u8; 256];
    for (x, o) in t.iter_mut().enumerate() {
        *o = (255.0 * (x as f64 / 255.0).powf(inv)).round_ties_even().clamp(0.0, 255.0) as u8;
    }
    let row = b.stride();
    par_rows(b.bgra_mut(), row, |_, band| {
        for p in band.chunks_exact_mut(4) {
            p[0] = t[p[0] as usize];
            p[1] = t[p[1] as usize];
            p[2] = t[p[2] as usize];
        }
    });
    b
}

/// SkiaImageHelpers.ReplaceColor.
pub fn replace_color(mut b: Bitmap, source: &Color, target: &Color, auto: bool, threshold: i32) -> Bitmap {
    let mut src = source.bgra();
    if auto {
        let p = b.pixel(0, 0);
        src = p;
    }
    let tgt = target.bgra();
    let row = b.stride();
    par_rows(b.bgra_mut(), row, |_, band| {
        for p in band.chunks_exact_mut(4) {
            let hit = if threshold == 0 {
                p[..4] == src
            } else {
                (p[0] as i32 - src[0] as i32).abs() + (p[1] as i32 - src[1] as i32).abs() + (p[2] as i32 - src[2] as i32).abs() <= threshold
            };
            if hit {
                p.copy_from_slice(&tgt);
            }
        }
    });
    b
}

/// ColorHelpers.PerceivedBrightness.
pub fn perceived_brightness(r: u8, g: u8, b: u8) -> i32 {
    let (r, g, b) = (r as f64, g as f64, b as f64);
    (r * r * 0.299 + g * g * 0.587 + b * b * 0.114).sqrt() as i32
}

/// SkiaImageHelpers.SelectiveColor: each pixel takes the palette colour nearest in perceived
/// brightness (the palette runs from light to dark in `size` steps).
pub fn selective_color(mut b: Bitmap, light: &Color, dark: &Color, size: i32) -> Bitmap {
    let size = size.max(2);
    // Lerp truncated per channel; one colour per brightness, the first kept.
    let lerp = |a: u8, c: u8, t: f32| (a as f32 + (c as f32 - a as f32) * t) as i32 as u8;
    let mut palette: Vec<(i32, [u8; 3])> = Vec::new();
    for i in 0..size {
        let t = i as f32 / (size - 1) as f32;
        let c = [lerp(light.b, dark.b, t), lerp(light.g, dark.g, t), lerp(light.r, dark.r, t)];
        let key = perceived_brightness(c[2], c[1], c[0]);
        if !palette.iter().any(|p| p.0 == key) {
            palette.push((key, c));
        }
    }
    // Dictionary.Aggregate((cur, next) => |cur - pb| < |next - pb| ? cur : next): on a tie the
    // later entry wins. Every brightness 0..=255 is worked out once.
    let mut lut = [[0u8; 3]; 256];
    for (pb, slot) in lut.iter_mut().enumerate() {
        let pb = pb as i32;
        let mut best = palette[0];
        for &next in &palette[1..] {
            if (best.0 - pb).abs() >= (next.0 - pb).abs() {
                best = next;
            }
        }
        *slot = best.1;
    }
    let row = b.stride();
    par_rows(b.bgra_mut(), row, |_, band| {
        for p in band.chunks_exact_mut(4) {
            let pb = perceived_brightness(p[2], p[1], p[0]).clamp(0, 255) as usize;
            p[..3].copy_from_slice(&lut[pb]);
        }
    });
    b
}

/// SkiaImageHelpers.ColorDepth: each of R, G, B to the nearest of 2^bits levels.
pub fn color_depth(mut b: Bitmap, bits: i32) -> Bitmap {
    if !(1..=8).contains(&bits) {
        return b;
    }
    let n = 2f64.powi(bits);
    let interval = 255.0 / (n - 1.0);
    let mut t = [0u8; 256];
    for (c, o) in t.iter_mut().enumerate() {
        *o = ((c as f64 / interval).round_ties_even() * interval).round_ties_even() as u8;
    }
    let row = b.stride();
    par_rows(b.bgra_mut(), row, |_, band| {
        for p in band.chunks_exact_mut(4) {
            p[0] = t[p[0] as usize];
            p[1] = t[p[1] as usize];
            p[2] = t[p[2] as usize];
        }
    });
    b
}
