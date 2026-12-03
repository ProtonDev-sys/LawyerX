//! ShareX's image effects (ShareX.ImageEffectsLib): all 51 effects as pure functions on
//! straight BGRA bitmaps, presets in ShareX's JSON, and `.sxie` packages.
//! Spec: docs/port/image-effects-spec.md.
//!
//! Effects that need the outside world (fonts, image files, a folder's images, the name
//! parser) ask the host through [`Env`]; randomness comes from [`Ctx::rng`], seedable for tests.
//! Each effect works on whole rows across cores where it pays; nothing allocates per pixel.

pub mod color;
pub mod draw;
pub mod edges;
pub mod filter;
pub mod geom;
pub mod json;
pub mod model;
pub mod names;
pub mod package;
pub mod raster;
pub mod text;

pub use model::{Category, Color, Effect, Field, Font, Gradient, Kind, Preset, Ty, Val};

use crate::bitmap::Bitmap;
use std::cell::Cell;
use std::sync::Arc;

/// What effects need from the host.
pub trait Env: Sync {
    /// The font file GDI picks for a family and style: its bytes and the face index in a
    /// collection. None draws nothing (as Skia with no typeface would still draw the default;
    /// hosts should fall back to a default face themselves).
    fn font(&self, family: &str, bold: bool, italic: bool) -> Option<(Arc<Vec<u8>>, u32)>;
    /// An image file an effect points at, after ShareX's path safety checks.
    fn load_image(&self, path: &str) -> Option<Bitmap>;
    /// The .png and .jpg files in a folder (Particles), after the safety checks.
    fn image_files(&self, folder: &str) -> Vec<String>;
    /// NameParser(NameParserType.Text) with the image's size (`%width`, `%height`, dates).
    fn expand_text(&self, text: &str, width: u32, height: u32) -> String;
}

/// An `Env` with nothing: no fonts, no files, text as typed.
pub struct NoEnv;

impl Env for NoEnv {
    fn font(&self, _: &str, _: bool, _: bool) -> Option<(Arc<Vec<u8>>, u32)> {
        None
    }
    fn load_image(&self, _: &str) -> Option<Bitmap> {
        None
    }
    fn image_files(&self, _: &str) -> Vec<String> {
        Vec::new()
    }
    fn expand_text(&self, text: &str, _: u32, _: u32) -> String {
        text.to_string()
    }
}

/// RandomFast: a small xorshift generator; `next(min, max)` is inclusive like ShareX's.
pub struct Rng(Cell<u64>);

impl Rng {
    pub fn new(seed: u64) -> Self {
        Rng(Cell::new(seed.wrapping_mul(0x9E37_79B9_7F4A_7C15) | 1))
    }

    /// Seeded from the clock.
    pub fn from_time() -> Self {
        let t = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_nanos() as u64).unwrap_or(1);
        Rng::new(t)
    }

    fn step(&self) -> u64 {
        let mut x = self.0.get();
        x ^= x << 13;
        x ^= x >> 7;
        x ^= x << 17;
        self.0.set(x);
        x
    }

    /// A number in `min..=max` (`RandomFast.Next(min, max)`); `min` when max < min.
    pub fn next(&self, min: i32, max: i32) -> i32 {
        if max <= min {
            return min;
        }
        let span = (max as i64 - min as i64 + 1) as u64;
        (min as i64 + (self.step() % span) as i64) as i32
    }

    pub fn pick<'a, T>(&self, items: &'a [T]) -> Option<&'a T> {
        (!items.is_empty()).then(|| &items[self.next(0, items.len() as i32 - 1) as usize])
    }
}

/// Everything an effect runs with.
pub struct Ctx<'a> {
    pub env: &'a dyn Env,
    pub rng: Rng,
}

impl<'a> Ctx<'a> {
    pub fn new(env: &'a dyn Env, seed: u64) -> Self {
        Ctx { env, rng: Rng::new(seed) }
    }
}

impl Effect {
    /// ImageEffect.Apply. None when the effect left no image (ShareX's null result, which
    /// stops the chain). Unknown effects pass the image through.
    pub fn apply(&self, bmp: Bitmap, cx: &Ctx) -> Option<Bitmap> {
        use Kind::*;
        let Some(kind) = self.kind else { return Some(bmp) };
        if bmp.width() == 0 || bmp.height() == 0 {
            return Some(bmp);
        }
        let out = match kind {
            Alpha | BlackWhite | Brightness | ColorMatrix | Colorize | Contrast | Grayscale | Hue | Inverse | Polaroid | Saturation | Sepia => {
                let mut b = bmp;
                color::apply_matrix(&mut b, &color::matrix_of(self));
                b
            }
            Gamma => color::gamma(bmp, self.f32("Value")),
            ReplaceColor => color::replace_color(bmp, &self.color("SourceColor"), &self.color("TargetColor"), self.flag("AutoSourceColor"), self.int("Threshold")),
            SelectiveColor => color::selective_color(bmp, &self.color("LightColor"), &self.color("DarkColor"), self.int("PaletteSize").clamp(2, 100)),
            ColorDepth => color::color_depth(bmp, self.int("BitsPerChannel")),
            Blur => {
                let mut b = bmp;
                filter::box_blur(&mut b, self.int("Radius"));
                b
            }
            GaussianBlur => filter::gaussian_blur(&bmp, self.int("Radius")),
            ConvolutionMatrix => filter::convolve(&bmp, &filter::Kernel::matrix_convolution(self)),
            EdgeDetect => filter::convolve(&bmp, &filter::Kernel::edge_detect()),
            Emboss => filter::convolve(&bmp, &filter::Kernel::emboss()),
            MeanRemoval => filter::convolve(&bmp, &filter::Kernel::mean_removal()),
            Sharpen => filter::convolve(&bmp, &filter::Kernel::sharpen()),
            Smooth => filter::convolve(&bmp, &filter::Kernel::smooth()),
            Glow => filter::glow(&bmp, self.int("Size"), self.f32("Strength"), &self.color("Color"), self.pair("Offset"), self.flag("UseGradient").then(|| self.gradient("Gradient")).as_ref()),
            Outline => filter::outline(bmp, self.int("Size"), &self.color("Color"), self.int("Padding"), self.flag("OutlineOnly")),
            Pixelate => filter::pixelate(bmp, self.int("Size"), self.int("BorderSize"), &self.color("BorderColor")),
            Reflection => filter::reflection(&bmp, self.int("Percentage"), self.int("MaxAlpha"), self.int("MinAlpha"), self.int("Offset"), self.flag("Skew"), self.int("SkewSize")),
            RgbSplit => filter::rgb_split(&bmp, self.pair("OffsetRed"), self.pair("OffsetGreen"), self.pair("OffsetBlue")),
            Shadow => filter::shadow(&bmp, self.f32("Opacity"), self.int("Size"), self.f32("Darkness") + 1.0, &self.color("Color"), self.pair("Offset"), self.flag("AutoResize")),
            Slice => {
                let (a, b) = (self.int("MinSliceHeight"), self.int("MaxSliceHeight"));
                let (c, d) = (self.int("MinSliceShift"), self.int("MaxSliceShift"));
                filter::slice(&bmp, a.min(b), a.max(b), c.min(d), c.max(d), &cx.rng)
            }
            TornEdge => edges::torn_edges(bmp, self.int("Depth"), self.int("Range"), self.enumv("Sides"), self.flag("CurvedEdges"), &cx.rng),
            WaveEdge => edges::wavy_edges(bmp, self.int("Depth"), self.int("Range"), self.enumv("Sides")),
            AutoCrop => geom::auto_crop(bmp, self.enumv("Sides"), self.int("Padding")),
            Canvas => geom::canvas(bmp, self.margins("Margin"), self.enumv("MarginMode") == 1, &self.color("Color")),
            Crop => geom::crop(bmp, self.margins("Margin")),
            Flip => geom::flip(bmp, self.flag("Horizontally"), self.flag("Vertically")),
            ForceProportions => geom::force_proportions(bmp, self.int("ProportionalWidth"), self.int("ProportionalHeight"), self.enumv("Method") == 1, &self.color("GrowFillColor")),
            Resize => geom::resize(bmp, self.int("Width"), self.int("Height"), self.enumv("Mode")),
            Rotate => geom::rotate(bmp, self.f32("Angle"), self.flag("Upsize"), self.flag("Clip")),
            RoundedCorners => geom::rounded_corners(&bmp, self.int("CornerRadius")),
            Scale => geom::scale(bmp, self.f32("WidthPercentage"), self.f32("HeightPercentage")),
            Skew => geom::skew(bmp, self.int("Horizontally"), self.int("Vertically")),
            Background => draw::background(&bmp, &self.color("Color"), self.flag("UseGradient").then(|| self.gradient("Gradient")).as_ref()),
            BackgroundImage => draw::background_image(bmp, self.text("ImageFilePath"), self.flag("Center"), self.flag("Tile"), cx),
            Border => draw::border(bmp, self, cx),
            Checkerboard => draw::checkerboard(&bmp, self.int("Size"), &self.color("Color"), &self.color("Color2")),
            Image => draw::image(bmp, self, cx),
            Particles => draw::particles(bmp, self, cx),
            Text => text::draw_text_ex(bmp, self, cx),
            TextWatermark => text::draw_text(bmp, self, cx),
        };
        (out.width() > 0 && out.height() > 0).then_some(out)
    }
}

impl Preset {
    /// ImageEffectPreset.ApplyEffects: each enabled effect in turn on a copy; None when an
    /// effect leaves no image.
    pub fn apply(&self, bmp: &Bitmap, cx: &Ctx) -> Option<Bitmap> {
        self.apply_cancellable(bmp, cx, &|| false)
    }

    /// As `apply`, stopping between effects when `cancel` says so (returns None then).
    pub fn apply_cancellable(&self, bmp: &Bitmap, cx: &Ctx, cancel: &dyn Fn() -> bool) -> Option<Bitmap> {
        let mut out = bmp.clone();
        for e in self.effects.iter().filter(|e| e.enabled) {
            if cancel() {
                return None;
            }
            out = e.apply(out, cx)?;
        }
        Some(out)
    }

    /// A copy whose pixel values are scaled by `s` (for a preview of a downscaled image).
    pub fn scaled(&self, s: f64) -> Preset {
        Preset { name: self.name.clone(), effects: self.effects.iter().map(|e| e.scaled(s)).collect(), extra: self.extra.clone() }
    }
}

#[cfg(test)]
mod tests;
