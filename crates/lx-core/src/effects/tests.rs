use super::model::*;
use super::*;
use crate::bitmap::Bitmap;
use serde_json::Value;

fn solid(w: u32, h: u32, bgra: [u8; 4]) -> Bitmap {
    Bitmap::filled(w, h, bgra)
}

fn gradient_img(w: u32, h: u32) -> Bitmap {
    let mut b = Bitmap::new(w, h);
    for y in 0..h {
        for x in 0..w {
            b.set_pixel(x, y, [(x * 7) as u8, (y * 11) as u8, ((x + y) * 5) as u8, 255]);
        }
    }
    b
}

fn cx() -> Ctx<'static> {
    Ctx::new(&NoEnv, 7)
}

fn run(e: &Effect, b: Bitmap) -> Bitmap {
    e.apply(b, &cx()).expect("an image")
}

fn fx(kind: Kind, sets: &[(&str, Val)]) -> Effect {
    let mut e = Effect::new(kind, 0);
    for (k, v) in sets {
        e.set(k, v.clone());
    }
    e
}

// ---- JSON ----

fn sharex_defaults_presets() -> Value {
    let v: Value = serde_json::from_str(include_str!("../../../lawyerx/res/sharex-task-defaults.json")).unwrap();
    v["ImageSettings"]["ImageEffectPresets"].clone()
}

#[test]
fn sharex_default_preset_reads_and_matches_get_default_preset() {
    let presets = json::presets_from(Some(&sharex_defaults_presets()));
    assert_eq!(presets.len(), 1);
    let p = &presets[0];
    let mut d = Preset::sharex_default();
    // The default gradient of DrawText is fixed (the blue one), so the presets are equal.
    for e in &mut d.effects {
        e.type_name = e.kind.unwrap().type_name();
    }
    assert_eq!(p, &d);
    assert_eq!(p.effects[0].display_name(), "Canvas: 0, 0, 0, 30");
    assert_eq!(p.effects[1].display_name(), "Text watermark: Text watermark");
    assert_eq!(p.menu_name(), "Name");
    assert_eq!(p.list_name(), "Unnamed preset");
}

#[test]
fn json_round_trip_is_lossless() {
    let src = sharex_defaults_presets();
    let out = json::presets_json(&json::presets_from(Some(&src)));
    assert_eq!(out, src);
    // Unknown types and fields survive.
    let text = r#"{"Name":"x","Effects":[{"$type":"ShareX.ImageEffectsLib.Future, ShareX.ImageEffectsLib","Magic":3,"Enabled":false},
        {"$type":"ShareX.ImageEffectsLib.Blur, ShareX.ImageEffectsLib","Radius":6,"Extra":"keep","Enabled":true,"Name":"Soft"}],"Other":1}"#;
    let p = Preset::parse(text).unwrap();
    assert_eq!(p.effects[0].kind, None);
    assert!(!p.effects[0].enabled);
    assert_eq!(p.effects[1].int("Radius"), 7, "the setter makes it odd");
    assert_eq!(p.effects[1].display_name(), "Soft");
    let back = p.to_json();
    assert_eq!(back["Other"], 1);
    assert_eq!(back["Effects"][0]["Magic"], 3);
    assert_eq!(back["Effects"][1]["Extra"], "keep");
    assert_eq!(back["Effects"][1]["Name"], "Soft");
    assert!(back["Effects"][1].get("Enabled").is_some());
}

#[test]
fn values_read_and_write_as_jsonnet() {
    let e = Effect::from_json(&serde_json::json!({
        "$type": "ShareX.ImageEffectsLib.DrawTextEx, ShareX.ImageEffectsLib",
        "Font": "Segoe UI, 20px, style=Bold, Italic",
        "ShadowColor": "125, 0, 0, 0",
        "Color": "Red",
        "Offset": "3, -4",
        "Placement": "MiddleCenter",
        "Angle": 15
    }))
    .unwrap();
    let f = e.font("Font");
    assert_eq!((f.name.as_str(), f.size, f.unit, f.style), ("Segoe UI", 20.0, FontUnit::Pixel, BOLD | ITALIC));
    assert_eq!(f.pixel_size(), 20.0);
    assert_eq!(f.text(), "Segoe UI, 20px, style=Bold, Italic");
    assert_eq!(e.color("ShadowColor").bgra(), [0, 0, 0, 125]);
    assert_eq!(e.color("Color").name.as_deref(), Some("Red"));
    assert_eq!(e.pair("Offset"), (3, -4));
    assert_eq!(e.enumv("Placement"), 32);
    let j = e.to_json();
    assert_eq!(j["ShadowColor"], "125, 0, 0, 0");
    assert_eq!(j["Color"], "Red");
    assert_eq!(j["Placement"], "MiddleCenter");
    assert_eq!(j["Gradient"]["Type"], "Horizontal");
    // A changed colour is written as numbers.
    let mut e2 = e.clone();
    e2.set("Color", Val::Color(Color::argb(255, 1, 2, 3)));
    assert_eq!(e2.to_json()["Color"], "1, 2, 3");
    // Floats keep a decimal, flags list their names.
    let s = Effect::new(Kind::Shadow, 0).to_json();
    assert_eq!(s["Opacity"].to_string(), "0.6");
    assert_eq!(s["Darkness"].to_string(), "0.0");
    assert_eq!(Effect::new(Kind::TornEdge, 0).to_json()["Sides"], "Top, Bottom, Left, Right");
    assert_eq!(Font::parse("Arial, 11.25pt").unwrap().pixel_size(), 15.0);
}

#[test]
fn setters_clamp_like_sharex() {
    let mut b = Effect::new(Kind::Blur, 0);
    b.set("Radius", Val::Num(1.0));
    assert_eq!(b.int("Radius"), 3);
    b.set("Radius", Val::Num(10.0));
    assert_eq!(b.int("Radius"), 11);
    let mut c = Effect::new(Kind::Crop, 0);
    c.set("Margin", Val::Margins([1, 2, 3, 4]));
    c.set("Margin", Val::Margins([1, -2, 3, 4]));
    assert_eq!(c.margins("Margin"), [1, 2, 3, 4], "a negative side is ignored");
    let mut s = Effect::new(Kind::Shadow, 0);
    s.set("Opacity", Val::Num(3.0));
    assert_eq!(s.f32("Opacity"), 1.0);
    assert_eq!(proper_name("X0Y1"), "X 0 y 1");
    assert_eq!(proper_name("Color2"), "Color 2");
    assert_eq!(proper_name("BitsPerChannel"), "Bits per channel");
}

#[test]
fn summaries() {
    assert_eq!(Effect::new(Kind::ColorDepth, 0).display_name(), "Color depth: 4 bits");
    assert_eq!(Effect::new(Kind::Hue, 0).display_name(), "Hue: 0°");
    assert_eq!(Effect::new(Kind::Resize, 0).display_name(), "Resize: 250px, 0");
    assert_eq!(Effect::new(Kind::Scale, 0).display_name(), "Scale: 100%, 0");
    assert_eq!(Effect::new(Kind::Alpha, 0).display_name(), "Alpha: 1, 0");
    assert_eq!(Effect::new(Kind::Flip, 0).display_name(), "Flip: False, False");
    assert_eq!(Effect::new(Kind::Checkerboard, 0).display_name(), "Checkerboard: 10x10");
    assert_eq!(Effect::new(Kind::Background, 0).display_name(), "Background: 0, 0, 0");
    assert_eq!(Effect::new(Kind::AutoCrop, 0).display_name(), "Auto crop");
    assert_eq!(Effect::new(Kind::Inverse, 0).display_name(), "Inverse");
    let mut t = Effect::new(Kind::Text, 0);
    t.set("Text", Val::Text("A rather long text for a summary".into()));
    assert_eq!(t.display_name(), "Text: A rather long tex...");
    assert_eq!(Kind::ALL.len(), 51);
}

// ---- adjustments ----

#[test]
fn colour_matrices() {
    let px = [30u8, 20, 10, 255]; // B, G, R, A
    let inv = run(&Effect::new(Kind::Inverse, 0), solid(1, 1, px));
    assert_eq!(inv.pixel(0, 0), [225, 235, 245, 255]);
    let br = run(&fx(Kind::Brightness, &[("Value", Val::Num(0.5))]), solid(1, 1, px));
    assert_eq!(br.pixel(0, 0), [158, 148, 138, 255]);
    let ct = run(&fx(Kind::Contrast, &[("Value", Val::Num(2.0))]), solid(1, 1, px));
    assert_eq!(ct.pixel(0, 0), [60, 40, 20, 255]);
    let al = run(&fx(Kind::Alpha, &[("Value", Val::Num(0.5)), ("Addition", Val::Num(0.1))]), solid(1, 1, px));
    assert_eq!(al.pixel(0, 0)[3], 153);
    let gray = run(&Effect::new(Kind::Grayscale, 0), solid(1, 1, [0, 0, 255, 255]));
    assert_eq!(gray.pixel(0, 0), [54, 54, 54, 255], "red becomes its luminance (0.212671)");
    let bw = run(&Effect::new(Kind::BlackWhite, 0), solid(2, 1, [100, 100, 100, 255]));
    assert_eq!(bw.pixel(0, 0), [195, 195, 195, 255], "1.5·3·100/255 − 1");
    let hue0 = run(&Effect::new(Kind::Hue, 0), solid(1, 1, px));
    assert_eq!(hue0.pixel(0, 0), px, "angle 0 is the identity");
    let sat0 = run(&fx(Kind::Saturation, &[("Value", Val::Num(0.0))]), solid(1, 1, [0, 255, 0, 255]));
    assert_eq!(sat0.pixel(0, 0), [182, 182, 182, 255]);
    let m = run(&fx(Kind::ColorMatrix, &[("Rr", Val::Num(0.0)), ("Rg", Val::Num(1.0))]), solid(1, 1, px));
    assert_eq!(m.pixel(0, 0), [30, 20, 20, 255], "Red = Green");
}

#[test]
fn gamma_replace_selective_depth() {
    let g = run(&fx(Kind::Gamma, &[("Value", Val::Num(2.0))]), solid(1, 1, [64, 0, 255, 200]));
    assert_eq!(g.pixel(0, 0), [128, 0, 255, 200]);
    let r = run(&fx(Kind::ReplaceColor, &[("SourceColor", Val::Color(Color::argb(255, 10, 20, 30))), ("TargetColor", Val::Color(Color::argb(255, 1, 2, 3)))]), solid(1, 1, [30, 20, 10, 255]));
    assert_eq!(r.pixel(0, 0), [3, 2, 1, 255]);
    let near = run(&fx(Kind::ReplaceColor, &[("SourceColor", Val::Color(Color::argb(255, 10, 20, 30))), ("Threshold", Val::Num(3.0))]), solid(1, 1, [31, 21, 11, 0]));
    assert_eq!(near.pixel(0, 0), [0, 0, 0, 0], "within 3: Transparent, stored premultiplied as transparent black");
    let s = run(&fx(Kind::SelectiveColor, &[("PaletteSize", Val::Num(2.0))]), solid(1, 1, [200, 200, 200, 255]));
    assert_eq!(s.pixel(0, 0), [255, 255, 255, 255]);
    let d = run(&fx(Kind::ColorDepth, &[("BitsPerChannel", Val::Num(1.0))]), solid(1, 1, [127, 128, 200, 9]));
    assert_eq!(d.pixel(0, 0), [0, 255, 255, 9]);
}

// ---- filters ----

#[test]
fn box_blur_counts_transparent_pixels() {
    // White, then two transparent black pixels; range 3 (half 1).
    let mut b = Bitmap::new(3, 1);
    b.set_pixel(0, 0, [255, 255, 255, 255]);
    filter::box_blur(&mut b, 3);
    // H: x0 = 255/2 = 127, x1 = 255/3 = 85, x2 = 0; V passes on one row keep them; H again:
    // x0 = (127+85)/2 = 106, x1 = (127+85+0)/3 = 70, x2 = 85/2 = 42.
    assert_eq!(b.pixel(0, 0), [106, 106, 106, 106]);
    assert_eq!(b.pixel(1, 0), [70, 70, 70, 70]);
    assert_eq!(b.pixel(2, 0), [42, 42, 42, 42]);
    let mut flat = solid(40, 30, [9, 99, 199, 255]);
    filter::box_blur(&mut flat, 7);
    assert!(flat.bgra().chunks_exact(4).all(|p| p == [9, 99, 199, 255]));
}

#[test]
fn convolution_kernels() {
    let flat = solid(5, 5, [50, 100, 150, 255]);
    let s = filter::convolve(&flat, &filter::Kernel::smooth());
    assert!(s.bgra().chunks_exact(4).all(|p| p[3] == 255 && (p[0] as i32 - 50).abs() <= 1));
    let e = filter::convolve(&flat, &filter::Kernel::edge_detect());
    assert_eq!(e.pixel(2, 2), [127, 127, 127, 255], "flat: just the offset");
    let em = filter::convolve(&flat, &filter::Kernel::emboss());
    assert_eq!(em.pixel(2, 2), [127, 127, 127, 255]);
    // A vertical step: edge detect sees rows above minus rows below.
    let mut step = solid(3, 3, [0, 0, 0, 255]);
    for x in 0..3 {
        step.set_pixel(x, 2, [90, 90, 90, 255]);
    }
    assert_eq!(filter::convolve(&step, &filter::Kernel::edge_detect()).pixel(1, 1), [255, 255, 255, 255]);
    let k = filter::Kernel::gaussian_row(31, 5.0);
    assert!((k.k.iter().sum::<f64>() - 1.0).abs() < 1e-12);
    // Each pass sums doubles and truncates, so a flat image loses a level per pass (ShareX too).
    let g = filter::gaussian_blur(&flat, 15);
    assert!(g.bgra().chunks_exact(4).all(|p| p == [48, 98, 149, 253]));
}

#[test]
fn pixelate_weights_by_alpha() {
    let mut b = Bitmap::new(2, 1);
    b.set_pixel(0, 0, [200, 200, 200, 255]);
    b.set_pixel(1, 0, [0, 0, 0, 0]);
    let p = filter::pixelate(b, 2, 0, &Color::named("Black"));
    // Colour only from the opaque pixel; alpha (255·1 + 0) / 2.
    assert_eq!(p.pixel(0, 0), [200, 200, 200, 127]);
    assert_eq!(p.pixel(1, 0), [200, 200, 200, 127]);
    let edge = filter::pixelate(gradient_img(5, 5), 2, 0, &Color::named("Black"));
    assert_eq!(edge.pixel(4, 4), gradient_img(5, 5).pixel(4, 4), "a 1x1 block at the edge");
}

#[test]
fn rgb_split_and_outline() {
    let mut b = Bitmap::new(5, 1);
    b.set_pixel(2, 0, [10, 20, 30, 255]);
    let s = filter::rgb_split(&b, (-1, 0), (0, 0), (1, 0));
    // x = 1 takes red from x = 2; x = 3 takes blue from x = 2.
    assert_eq!(s.pixel(1, 0), [0, 0, 30, 85]);
    assert_eq!(s.pixel(3, 0), [10, 0, 0, 85]);
    let mut dot = Bitmap::new(7, 7);
    dot.set_pixel(3, 3, [0, 0, 0, 255]);
    let o = filter::make_outline(&dot, 0, 2, &Color::named("Red"));
    assert_eq!(o.pixel(3, 3)[3], 0, "distance 0 is not > 0");
    assert_eq!(o.pixel(4, 3), [0, 0, 255, 255]);
    assert_eq!(o.pixel(4, 4)[3], 149, "√2: (byte)(255·(2 − 1.414))");
    assert_eq!(o.pixel(5, 3)[3], 0);
}

#[test]
fn sizes_of_shadow_glow_reflection() {
    let b = solid(20, 10, [0, 0, 255, 255]);
    let sh = run(&fx(Kind::Shadow, &[("Offset", Val::Pair(3, -2))]), b.clone());
    assert_eq!((sh.width(), sh.height()), (20 + 20 + 3, 10 + 20 + 2));
    assert_eq!(sh.pixel(10, 12), [0, 0, 255, 255], "the image at (max(size, −ox + size), max(size, −oy + size))");
    let gl = run(&Effect::new(Kind::Glow, 0), b.clone());
    assert_eq!((gl.width(), gl.height()), (60, 50));
    let rf = run(&Effect::new(Kind::Reflection, 0), b.clone());
    assert_eq!((rf.width(), rf.height()), (20, 12));
    assert_eq!(rf.pixel(0, 10)[3], 255);
    assert_eq!(rf.pixel(0, 11)[3], 0);
}

#[test]
fn slice_and_edges_are_seeded() {
    let b = gradient_img(64, 64);
    let a = filter::slice(&b, 5, 20, 0, 10, &Rng::new(1));
    let c = filter::slice(&b, 5, 20, 0, 10, &Rng::new(1));
    assert_eq!(a, c);
    let t = edges::torn_edges(b.clone(), 8, 10, 15, true, &Rng::new(3));
    assert_eq!(t.pixel(0, 0)[3], 0);
    assert_eq!(t.pixel(32, 32)[3], 255);
    let w = edges::wavy_edges(b, 8, 10, 15);
    assert_eq!(w.pixel(0, 63)[3], 0);
    assert_eq!(w.pixel(32, 32)[3], 255);
    let r = Rng::new(9);
    assert!((0..1000).all(|_| (0..=2).contains(&r.next(0, 2))));
}

// ---- manipulations ----

#[test]
fn canvas_crop_resize_sizes() {
    let b = gradient_img(100, 50);
    let c = run(&fx(Kind::Canvas, &[("Margin", Val::Margins([1, 2, 3, 4])), ("Color", Val::Color(Color::named("Red")))]), b.clone());
    assert_eq!((c.width(), c.height()), (104, 56));
    assert_eq!(c.pixel(0, 0), [0, 0, 255, 255]);
    assert_eq!(c.pixel(1, 2), b.pixel(0, 0));
    let p = run(&fx(Kind::Canvas, &[("Margin", Val::Margins([10, 10, 10, 10])), ("MarginMode", Val::Enum(1))]), b.clone());
    assert_eq!((p.width(), p.height()), (120, 60));
    let cr = run(&fx(Kind::Crop, &[("Margin", Val::Margins([10, 5, 20, 5]))]), b.clone());
    assert_eq!((cr.width(), cr.height()), (70, 40));
    assert!(fx(Kind::Crop, &[("Margin", Val::Margins([60, 0, 60, 0]))]).apply(b.clone(), &cx()).is_none(), "ShareX returns null");
    let r = run(&Effect::new(Kind::Resize, 0), b.clone());
    assert_eq!((r.width(), r.height()), (250, 125));
    let big = run(&fx(Kind::Resize, &[("Mode", Val::Enum(1))]), b.clone());
    assert_eq!(big.width(), 100, "ResizeIfBigger leaves a smaller image");
    let s = run(&fx(Kind::Scale, &[("WidthPercentage", Val::Num(50.0))]), b.clone());
    assert_eq!((s.width(), s.height()), (50, 25));
    let grow = run(&fx(Kind::ForceProportions, &[("ProportionalWidth", Val::Num(1.0)), ("ProportionalHeight", Val::Num(1.0))]), b.clone());
    assert_eq!((grow.width(), grow.height()), (100, 100));
    assert_eq!(grow.pixel(0, 25), b.pixel(0, 0), "centred");
    let crop = run(&fx(Kind::ForceProportions, &[("Method", Val::Enum(1))]), b.clone());
    assert_eq!((crop.width(), crop.height()), (50, 50));
    assert_eq!(crop.pixel(0, 0), b.pixel(25, 0));
}

#[test]
fn rotate_skew_flip_autocrop() {
    let b = gradient_img(40, 20);
    let r = run(&fx(Kind::Rotate, &[("Angle", Val::Num(90.0))]), b.clone());
    assert_eq!((r.width(), r.height()), (20, 40));
    let k = run(&fx(Kind::Skew, &[("Horizontally", Val::Num(10.0))]), b.clone());
    assert_eq!((k.width(), k.height()), (50, 20));
    let f = run(&fx(Kind::Flip, &[("Horizontally", Val::Bool(true))]), b.clone());
    assert_eq!(f.pixel(0, 0), b.pixel(39, 0));
    let mut framed = solid(30, 20, [255, 255, 255, 255]);
    framed.set_pixel(10, 5, [0, 0, 0, 255]);
    framed.set_pixel(12, 9, [0, 0, 0, 255]);
    let a = run(&Effect::new(Kind::AutoCrop, 0), framed.clone());
    assert_eq!((a.width(), a.height()), (3, 5));
    let ap = run(&fx(Kind::AutoCrop, &[("Padding", Val::Num(2.0))]), framed);
    assert_eq!((ap.width(), ap.height()), (7, 9));
    assert_eq!(ap.pixel(0, 0), [255, 255, 255, 255]);
    let rc = run(&Effect::new(Kind::RoundedCorners, 0), b.clone());
    assert_eq!(rc.pixel(0, 0)[3], 0);
    assert_eq!(rc.pixel(20, 10), b.pixel(20, 10));
}

// ---- drawings ----

#[test]
fn background_checker_border() {
    let mut b = Bitmap::new(20, 20);
    b.set_pixel(5, 5, [1, 2, 3, 255]);
    let bg = run(&Effect::new(Kind::Background, 0), b.clone());
    assert_eq!(bg.pixel(0, 0), [0, 0, 0, 255]);
    assert_eq!(bg.pixel(5, 5), [1, 2, 3, 255]);
    let ck = run(&Effect::new(Kind::Checkerboard, 0), b.clone());
    assert_eq!(ck.pixel(0, 0), [0xD3, 0xD3, 0xD3, 255]);
    assert_eq!(ck.pixel(10, 0), [255, 255, 255, 255]);
    assert_eq!(ck.pixel(10, 10), [0xD3, 0xD3, 0xD3, 255]);
    let bd = run(&fx(Kind::Border, &[("Size", Val::Num(3.0))]), b.clone());
    assert_eq!((bd.width(), bd.height()), (26, 26));
    assert_eq!(bd.pixel(1, 13), [0, 0, 0, 255]);
    assert_eq!(bd.pixel(8, 8), [1, 2, 3, 255]);
    assert_eq!(draw::position(1024, (5, 5), (100, 50), (20, 10)), (75, 35));
    assert_eq!(draw::position(32, (5, 5), (101, 50), (20, 10)), (40, 20), "round(40.5) is 40");
}

/// Loads the fonts from Windows' font folder when there.
struct WinFonts;

impl Env for WinFonts {
    fn font(&self, family: &str, bold: bool, _italic: bool) -> Option<(std::sync::Arc<Vec<u8>>, u32)> {
        let name = match (family.to_ascii_lowercase().as_str(), bold) {
            ("arial", false) => "arial.ttf",
            ("arial", true) => "arialbd.ttf",
            _ => "segoeui.ttf",
        };
        std::fs::read(format!(r"C:\Windows\Fonts\{name}")).ok().map(|d| (std::sync::Arc::new(d), 0))
    }
    fn load_image(&self, _: &str) -> Option<Bitmap> {
        Some(solid(4, 4, [0, 255, 0, 255]))
    }
    fn image_files(&self, _: &str) -> Vec<String> {
        vec!["a.png".into()]
    }
    fn expand_text(&self, text: &str, w: u32, h: u32) -> String {
        text.replace("%width", &w.to_string()).replace("%height", &h.to_string())
    }
}

#[test]
fn text_effects_draw_where_sharex_puts_them() {
    if WinFonts.font("Arial", false, false).is_none() {
        return;
    }
    let cx = Ctx::new(&WinFonts, 1);
    let b = solid(300, 100, [255, 255, 255, 255]);
    let wm = Effect::new(Kind::TextWatermark, 0).apply(b.clone(), &cx).unwrap();
    // Bottom right, 5 px in: the box's background colour (42, 47, 56) inside its border.
    let changed: Vec<(u32, u32)> = (0..100).flat_map(|y| (0..300).map(move |x| (x, y))).filter(|&(x, y)| wm.pixel(x, y) != [255, 255, 255, 255]).collect();
    let (min_x, max_x) = (changed.iter().map(|p| p.0).min().unwrap(), changed.iter().map(|p| p.0).max().unwrap());
    let max_y = changed.iter().map(|p| p.1).max().unwrap();
    assert_eq!((max_x, max_y), (294, 94));
    assert!(min_x > 150 && min_x < 230, "box starts at {min_x}");
    let tx = Effect::new(Kind::Text, 0).apply(b.clone(), &cx).unwrap();
    assert_ne!(tx, b);
    assert_eq!(tx.pixel(299, 99), [255, 255, 255, 255]);
    let none = Effect::new(Kind::Text, 0).apply(b.clone(), &Ctx::new(&NoEnv, 1)).unwrap();
    assert_eq!(none, b, "no font: unchanged");
}

#[test]
fn image_and_particles_use_the_host() {
    let cx = Ctx::new(&WinFonts, 1);
    let b = solid(20, 20, [0, 0, 0, 255]);
    let im = fx(Kind::Image, &[("ImageLocation", Val::Text("x.png".into())), ("Placement", Val::Enum(32))]).apply(b.clone(), &cx).unwrap();
    assert_eq!(im.pixel(9, 9)[1], 255);
    assert_eq!(im.pixel(0, 0), [0, 0, 0, 255]);
    let pt = fx(Kind::Particles, &[("ImageFolder", Val::Text("f".into())), ("ImageCount", Val::Num(5.0))]).apply(b.clone(), &cx).unwrap();
    assert!(pt.bgra().chunks_exact(4).any(|p| p[1] == 255));
}

#[test]
fn transparent_pixels_are_transparent_black_after_an_effect() {
    // Inverse turns transparent black into transparent white, which Skia stores as 0.
    let mut b = solid(4, 1, [0, 0, 0, 0]);
    b.set_pixel(0, 0, [10, 20, 30, 255]);
    let out = run(&Effect::new(Kind::Inverse, 0), b);
    assert_eq!(out.pixel(1, 0), [0, 0, 0, 0]);
    // Translucent colours keep what premultiplied storage keeps.
    let t = run(&Effect::new(Kind::Brightness, 0), solid(1, 1, [101, 7, 255, 3]));
    assert_eq!(t.pixel(0, 0), [85, 0, 255, 3]);
    // Huge values leave the image alone instead of exhausting memory.
    let big = run(&fx(Kind::Border, &[("Size", Val::Num(1e9))]), solid(5, 5, [1, 1, 1, 255]));
    assert_eq!((big.width(), big.height()), (5, 5));
    let px = run(&fx(Kind::Pixelate, &[("Size", Val::Num(600_000_000.0)), ("BorderSize", Val::Num(1.0))]), gradient_img(8, 8));
    assert_eq!(px.width(), 8);
    let both = run(&fx(Kind::Pixelate, &[("Size", Val::Num(600_000_000.0)), ("BorderSize", Val::Num(1e9))]), gradient_img(8, 8));
    assert_eq!(both.width(), 8);
    assert!(Font::parse("Arial, 12€").is_none(), "no panic on odd text");
}

// ---- presets ----

#[test]
fn preset_applies_enabled_effects_in_order() {
    let mut p = Preset::default();
    p.effects.push(fx(Kind::Canvas, &[("Margin", Val::Margins([0, 0, 0, 30]))]));
    let mut off = Effect::new(Kind::Inverse, 0);
    off.enabled = false;
    p.effects.push(off);
    let out = p.apply(&solid(10, 10, [1, 2, 3, 255]), &cx()).unwrap();
    assert_eq!((out.width(), out.height()), (10, 40));
    assert_eq!(out.pixel(0, 0), [1, 2, 3, 255]);
    let blur = Effect::new(Kind::Blur, 0).scaled(0.5);
    assert_eq!(blur.int("Radius"), 9, "8 made odd");
    let canvas = fx(Kind::Canvas, &[("Margin", Val::Margins([10, 10, 10, 10])), ("MarginMode", Val::Enum(1))]).scaled(0.5);
    assert_eq!(canvas.margins("Margin"), [10; 4], "percentages are not scaled");
}

// ---- packages ----

#[test]
fn zip_round_trip_and_safe_names() {
    let entries = vec![package::Entry { name: "Config.json".into(), data: b"{\"Name\":\"x\"}".to_vec() }, package::Entry { name: "x/a.png".into(), data: vec![7; 5000] }];
    let z = package::write_zip(&entries);
    let back = package::read_zip(&z).unwrap();
    assert_eq!(back.len(), 2);
    assert_eq!(back[1].name, "x/a.png");
    assert_eq!(back[1].data, vec![7; 5000]);
    let d = std::path::Path::new("D:\\fx");
    assert!(package::safe_target(d, "../evil.png").is_none());
    assert!(package::safe_target(d, "C:\\evil.png").is_none());
    assert!(package::safe_target(d, "/evil.png").is_none());
    assert_eq!(package::safe_target(d, "a/./b/../c.png").unwrap(), d.join("a").join("c.png"));
    assert!(package::is_image_file("A.PNG") && !package::is_image_file("a.json"));
}


/// Timings of heavy effects on a 4K capture: `cargo test -p lx-core --release bench_effects_4k
/// -- --ignored --nocapture`.
#[test]
#[ignore]
fn bench_effects_4k() {
    let img = gradient_img(3840, 2160);
    let cx = Ctx::new(&WinFonts, 1);
    let cases: Vec<(&str, Effect)> = vec![
        ("Gaussian blur r15", Effect::new(Kind::GaussianBlur, 0)),
        ("Blur r15 (box, 4 passes)", Effect::new(Kind::Blur, 0)),
        ("Glow 20", Effect::new(Kind::Glow, 0)),
        ("Shadow 10", Effect::new(Kind::Shadow, 0)),
        ("Outline 3", fx(Kind::Outline, &[("Size", Val::Num(3.0))])),
        ("Pixelate 10 + border", fx(Kind::Pixelate, &[("BorderSize", Val::Num(1.0))])),
        ("Sharpen (3x3)", Effect::new(Kind::Sharpen, 0)),
        ("Sepia (colour matrix)", Effect::new(Kind::Sepia, 0)),
        ("Rotate 15°", fx(Kind::Rotate, &[("Angle", Val::Num(15.0))])),
        ("Scale 50% (Mitchell)", fx(Kind::Scale, &[("WidthPercentage", Val::Num(50.0))])),
        ("Rounded corners 20", Effect::new(Kind::RoundedCorners, 0)),
        ("Torn edge", Effect::new(Kind::TornEdge, 0)),
        ("Text watermark", Effect::new(Kind::TextWatermark, 0)),
    ];
    let time = |name: &str, f: &dyn Fn() -> Option<Bitmap>| {
        let _ = f();
        let runs = 3;
        let t = std::time::Instant::now();
        for _ in 0..runs {
            assert!(f().is_some());
        }
        eprintln!("{name:<28} {:>7.1} ms", t.elapsed().as_secs_f64() * 1000.0 / runs as f64);
    };
    for (name, e) in &cases {
        time(name, &|| e.apply(img.clone(), &cx));
    }
    let p = Preset::sharex_default();
    time("ShareX default preset", &|| p.apply(&img, &cx));
    // The window's quick preview pass: downscaled to 1280 with values scaled.
    let s = 1280.0 / 3840.0;
    let small = img.thumbnail(1280, 1280);
    let g = Preset { effects: vec![Effect::new(Kind::GaussianBlur, 0)], ..Default::default() }.scaled(s);
    time("Preview pass: Gaussian r15", &|| g.apply(&small, &cx));
}
