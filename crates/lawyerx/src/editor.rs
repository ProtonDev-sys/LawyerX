//! The annotation editor.
//!
//! One toolbar, one canvas, one status line. Every tool has a single-letter key, and
//! Enter finishes the job (copy the result and close), so marking up a capture is:
//! press a letter, drag, press Enter.
//!
//! Drawing goes through `paint_item`, which is also what `export` runs against an
//! offscreen surface. The exported image is therefore the picture that was on screen,
//! rendered again at exactly one image pixel per pixel.

use crate::gfx::{Painter, Surface};
use crate::theme::{self, Palette};
use egui::{pos2, vec2, Align2, Color32, CornerRadius, Key, Pos2, Rect as ERect, Sense, Shape as EShape, Stroke, StrokeKind, TextureId, Vec2};
use lx_core::annotate::{self, Document, Item, Pt, Shape, Style};
use lx_core::ocr::OcrResult;
use lx_core::redact;
use lx_core::{Bitmap, Rect};
use std::collections::HashMap;
use std::sync::Arc;

/// Lets interface code create and free textures in the window it is drawing into.
pub struct Gpu<'a> {
    pub painter: &'a Painter,
    pub surface: &'a mut Surface,
}

impl Gpu<'_> {
    pub fn upload(&mut self, bitmap: &Bitmap, nearest: bool) -> Option<TextureId> {
        if bitmap.width() == 0 || bitmap.height() == 0 {
            return None;
        }
        self.painter.upload_bgra(self.surface, bitmap.width(), bitmap.height(), bitmap.bgra(), nearest).ok()
    }

    /// One texture, two samplers: [smooth, nearest].
    pub fn upload_pair(&mut self, bitmap: &Bitmap) -> Option<[TextureId; 2]> {
        if bitmap.width() == 0 || bitmap.height() == 0 {
            return None;
        }
        self.painter.upload_bgra_pair(self.surface, bitmap.width(), bitmap.height(), bitmap.bgra()).ok()
    }

    pub fn free(&mut self, id: TextureId) {
        self.surface.free_texture(id);
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Tool {
    Select,
    Arrow,
    Line,
    Rect,
    Ellipse,
    Pen,
    Highlight,
    Text,
    Step,
    Blur,
    Pixelate,
    Redact,
    Crop,
}

struct ToolInfo {
    tool: Tool,
    /// A ShareX icon (the white variants are drawn for the dark toolbar).
    icon: &'static str,
    name: &'static str,
    key: Key,
    letter: &'static str,
}

/// In ShareX's order, with Redact (an addition) after the other two hiding tools.
const TOOLS: &[ToolInfo] = &[
    ToolInfo { tool: Tool::Select, icon: "select", name: "Select and move", key: Key::V, letter: "V" },
    ToolInfo { tool: Tool::Rect, icon: "rectangle", name: "Rectangle", key: Key::R, letter: "R" },
    ToolInfo { tool: Tool::Ellipse, icon: "ellipse", name: "Ellipse", key: Key::E, letter: "E" },
    ToolInfo { tool: Tool::Pen, icon: "freehand", name: "Freehand", key: Key::P, letter: "P" },
    ToolInfo { tool: Tool::Line, icon: "line-white", name: "Line", key: Key::L, letter: "L" },
    ToolInfo { tool: Tool::Arrow, icon: "arrow-white", name: "Arrow", key: Key::A, letter: "A" },
    ToolInfo { tool: Tool::Text, icon: "text-white", name: "Text", key: Key::T, letter: "T" },
    ToolInfo { tool: Tool::Step, icon: "step", name: "Step", key: Key::N, letter: "N" },
    ToolInfo { tool: Tool::Blur, icon: "blur-white", name: "Blur", key: Key::B, letter: "B" },
    ToolInfo { tool: Tool::Pixelate, icon: "pixelate", name: "Pixelate", key: Key::X, letter: "X" },
    ToolInfo { tool: Tool::Redact, icon: "smart-eraser", name: "Redact (solid, cannot be undone by a viewer)", key: Key::D, letter: "D" },
    ToolInfo { tool: Tool::Highlight, icon: "highlight", name: "Highlight", key: Key::H, letter: "H" },
    ToolInfo { tool: Tool::Crop, icon: "crop", name: "Crop", key: Key::C, letter: "C" },
];

/// ShareX draws white icon variants on its dark toolbar; the light toolbar uses the normal ones.
fn themed(icon: &'static str, dark: bool) -> &'static str {
    if dark {
        return icon;
    }
    match icon {
        "line-white" => "line",
        "arrow-white" => "arrow",
        "text-white" => "text",
        "blur-white" => "blur",
        "text-recognition-white" => "text-recognition",
        other => other,
    }
}

/// Height kept free at the top for the floating toolbar.
const TOOLBAR_ZONE: f32 = 52.0;

/// ShareX's transparent-canvas checkerboard: 15 px squares in two greys.
fn checkerboard(painter: &egui::Painter, rect: ERect, dark: bool) {
    let (a, b) = if dark { (Color32::from_gray(46), Color32::from_gray(39)) } else { (Color32::from_gray(255), Color32::from_gray(230)) };
    painter.rect_filled(rect, 0.0, a);
    let cell = 15.0;
    let mut mesh = egui::Mesh::default();
    let cols = (rect.width() / cell).ceil() as i32;
    let rows = (rect.height() / cell).ceil() as i32;
    for y in 0..rows {
        for x in 0..cols {
            if (x + y) % 2 == 1 {
                let r = ERect::from_min_size(pos2(rect.min.x + x as f32 * cell, rect.min.y + y as f32 * cell), vec2(cell, cell)).intersect(rect);
                mesh.add_colored_rect(r, b);
            }
        }
    }
    painter.add(EShape::mesh(mesh));
}

/// Annotation colours. Chosen to stay distinct from each other and readable on both
/// light and dark screenshots.
pub const COLORS: &[[u8; 3]] = &[
    [0xE5, 0x35, 0x35],
    [0xF2, 0x8C, 0x28],
    [0xF2, 0xC2, 0x30],
    [0x2F, 0xB3, 0x6A],
    [0x2D, 0x8C, 0xF0],
    [0x9B, 0x5D, 0xE5],
    [0x14, 0x15, 0x17],
    [0xFF, 0xFF, 0xFF],
];

const WIDTHS: &[f32] = &[2.0, 4.0, 8.0];

/// Whole-image rotations and flips (ShareX's Image menu).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Transform {
    RotateCw,
    RotateCcw,
    Rotate180,
    FlipHorizontal,
    FlipVertical,
    /// Background, padding, rounded corners and shadow.
    Beautify(lx_core::beautify::Beautify),
}

impl Transform {
    pub fn apply(self, b: &Bitmap) -> Bitmap {
        match self {
            Transform::RotateCw => b.rotate_cw(),
            Transform::RotateCcw => b.rotate_ccw(),
            Transform::Rotate180 => b.rotate_180(),
            Transform::FlipHorizontal => b.flip_horizontal(),
            Transform::FlipVertical => b.flip_vertical(),
            // Padding shrinks so the result still fits in one texture.
            Transform::Beautify(o) => match lx_core::beautify::fitted(&o, b.width(), b.height(), 16_384) {
                Some(o) => lx_core::beautify::beautify(b, &o),
                None => b.clone(),
            },
        }
    }
}

/// What the editor asks its host to do.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Request {
    Copy { close: bool },
    /// Read the text in the image; the host answers with `set_text_result`.
    Recognize,
    /// Put this text on the clipboard.
    CopyText,
    /// Pin the result to the screen.
    Pin,
    Save,
    /// Upload the result to the chosen destination.
    Upload,
    /// Flatten the annotations into the image and rotate or flip it; the host answers with
    /// `replace_base`.
    Transform(Transform),
    Close,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum TextPurpose {
    Copy,
    FindSensitive,
}

enum Drag {
    Create(u64),
    Move { id: u64, last: Pt },
    Handle { id: u64, first: bool },
    Pan { last: Pos2 },
    Crop { from: Pt, to: Pt },
}

struct EffectTex {
    key: (Rect, u8, [u8; 3]),
    tex: TextureId,
}

struct TextEditing {
    /// Existing item being edited, or `None` for a new one.
    id: Option<u64>,
    at: Pt,
    buf: String,
    focused_once: bool,
}

pub struct Editor {
    pub base: Arc<Bitmap>,
    pub doc: Document,
    pub source: String,
    tool: Tool,
    style: Style,
    selected: Option<u64>,
    drag: Option<Drag>,
    /// Screen pixels per image pixel.
    zoom: f32,
    /// Offset of the image's top-left from the canvas centre position, in points.
    pan: Vec2,
    fit: bool,
    base_tex: Option<[TextureId; 2]>,
    effects: HashMap<u64, EffectTex>,
    text: Option<TextEditing>,
    pub requests: Vec<Request>,
    pub dark: bool,
    /// Why text recognition was asked for, while it is running.
    waiting: Option<TextPurpose>,
    /// Sensitive items found and not yet redacted or dismissed.
    findings: Vec<redact::Finding>,
    /// Text ready for the host to copy.
    pub text_to_copy: Option<String>,
    notice: Option<String>,
    /// The colour and thickness dropdown is open.
    style_open: bool,
    /// The Image menu, while open.
    image_menu: Option<crate::menus::Popup>,
    /// The image and annotations before each rotate or flip, so undo can go back past it.
    before_transform: Vec<(Arc<Bitmap>, Document)>,
    /// Transforms undone, so redo can bring them back.
    after_transform: Vec<(Arc<Bitmap>, Document)>,
    /// Textures of a replaced image, freed on the next frame (when the GPU is at hand).
    retired: Vec<TextureId>,
    /// What Image > Beautify does (from Task settings).
    pub beautify: lx_core::beautify::Beautify,
}

/// Maps image pixels to interface points.
#[derive(Clone, Copy)]
pub struct Xf {
    pub origin: Pos2,
    /// Points per image pixel.
    pub scale: f32,
}

impl Xf {
    pub fn p(&self, p: Pt) -> Pos2 {
        pos2(self.origin.x + p.x * self.scale, self.origin.y + p.y * self.scale)
    }

    pub fn inv(&self, p: Pos2) -> Pt {
        Pt::new((p.x - self.origin.x) / self.scale, (p.y - self.origin.y) / self.scale)
    }

    pub fn rect(&self, r: Rect) -> ERect {
        ERect::from_min_max(self.p(Pt::new(r.x as f32, r.y as f32)), self.p(Pt::new(r.right() as f32, r.bottom() as f32)))
    }
}

fn rgb(c: [u8; 3]) -> Color32 {
    Color32::from_rgb(c[0], c[1], c[2])
}

fn luminance(c: [u8; 3]) -> f32 {
    (0.2126 * c[0] as f32 + 0.7152 * c[1] as f32 + 0.0722 * c[2] as f32) / 255.0
}

fn effect_code(shape: &Shape) -> Option<u8> {
    match shape {
        Shape::Highlight { .. } => Some(0),
        Shape::Blur { .. } => Some(1),
        Shape::Pixelate { .. } => Some(2),
        _ => None,
    }
}

/// Computes an effect item's pixels from the untouched base image.
fn effect_bitmap(base: &Bitmap, item: &Item) -> Option<(Rect, Bitmap)> {
    let (a, b) = item.shape.ends()?;
    let rect = annotate::pixel_rect(a, b, base.width(), base.height())?;
    let strength = annotate::effect_strength(rect);
    let bmp = match item.shape {
        Shape::Highlight { .. } => annotate::highlight(base, rect, item.style.rgb),
        Shape::Blur { .. } => annotate::blur(base, rect, strength),
        Shape::Pixelate { .. } => annotate::pixelate(base, rect, strength),
        _ => return None,
    };
    Some((rect, bmp))
}

fn text_font(size_points: f32) -> egui::FontId {
    theme::semibold(size_points.max(1.0))
}

/// Measured size of a text item in image pixels.
fn text_size(painter: &egui::Painter, item: &Item) -> Option<(f32, f32)> {
    let Shape::Text { text, .. } = &item.shape else { return None };
    // Measure at a fixed scale so the answer does not depend on the current zoom.
    let g = painter.layout_no_wrap(text.clone(), text_font(item.style.size), Color32::WHITE);
    Some((g.size().x, g.size().y))
}

/// Draws one annotation. Used for the screen and for export.
pub fn paint_item(painter: &egui::Painter, item: &Item, xf: &Xf, effect: Option<(TextureId, Rect)>) {
    let color = rgb(item.style.rgb);
    let w = (item.style.width * xf.scale).max(1.0);
    match &item.shape {
        Shape::Arrow { from, to } => {
            let poly = annotate::arrow_polygon(*from, *to, item.style.width.max(1.5));
            if poly.len() == 7 {
                let s = |i: usize| xf.p(poly[i]);
                // Two convex pieces: the tessellator only fills convex polygons correctly.
                painter.add(EShape::convex_polygon(vec![s(0), s(1), s(5), s(6)], color, Stroke::NONE));
                painter.add(EShape::convex_polygon(vec![s(2), s(3), s(4)], color, Stroke::NONE));
            }
        }
        Shape::Line { from, to } => {
            painter.line_segment([xf.p(*from), xf.p(*to)], Stroke::new(w, color));
            painter.circle_filled(xf.p(*from), w / 2.0, color);
            painter.circle_filled(xf.p(*to), w / 2.0, color);
        }
        Shape::Rect { a, b } => {
            let r = ERect::from_two_pos(xf.p(*a), xf.p(*b));
            painter.rect_stroke(r, CornerRadius::same((w * 0.6).min(6.0) as u8), Stroke::new(w, color), StrokeKind::Middle);
        }
        Shape::Ellipse { a, b } => {
            let r = ERect::from_two_pos(xf.p(*a), xf.p(*b));
            painter.add(EShape::ellipse_stroke(r.center(), r.size() / 2.0, Stroke::new(w, color)));
        }
        Shape::Pen { points } => {
            if points.len() == 1 {
                painter.circle_filled(xf.p(points[0]), w / 2.0, color);
            } else if points.len() > 1 {
                let pts: Vec<Pos2> = points.iter().map(|p| xf.p(*p)).collect();
                painter.circle_filled(pts[0], w / 2.0, color);
                painter.circle_filled(*pts.last().unwrap(), w / 2.0, color);
                painter.add(EShape::line(pts, Stroke::new(w, color)));
            }
        }
        Shape::Text { at, text } => {
            let font = text_font(item.style.size * xf.scale);
            let pos = xf.p(*at);
            // A thin halo in the opposite tone keeps text readable on any background.
            let halo = if luminance(item.style.rgb) > 0.55 { Color32::from_black_alpha(190) } else { Color32::from_white_alpha(215) };
            let d = (item.style.size * xf.scale * 0.05).clamp(0.75, 2.0);
            for (dx, dy) in [(-d, 0.0), (d, 0.0), (0.0, -d), (0.0, d), (-d, -d), (d, -d), (-d, d), (d, d)] {
                painter.text(pos + vec2(dx, dy), Align2::LEFT_TOP, text, font.clone(), halo);
            }
            painter.text(pos, Align2::LEFT_TOP, text, font, color);
        }
        Shape::Step { at, number } => {
            let r = annotate::step_radius(item.style.size) * xf.scale;
            let c = xf.p(*at);
            let ink = if luminance(item.style.rgb) > 0.6 { Color32::from_rgb(0x14, 0x15, 0x17) } else { Color32::WHITE };
            painter.circle_filled(c, r + (1.5 * xf.scale).max(1.0), ink);
            painter.circle_filled(c, r, color);
            painter.text(c, Align2::CENTER_CENTER, number.to_string(), theme::semibold((item.style.size * xf.scale).max(1.0)), ink);
        }
        Shape::Highlight { .. } | Shape::Blur { .. } | Shape::Pixelate { .. } => {
            if let Some((tex, rect)) = effect {
                painter.image(tex, xf.rect(rect), ERect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0)), Color32::WHITE);
            }
        }
        Shape::Redact { a, b } => {
            painter.rect_filled(ERect::from_two_pos(xf.p(*a), xf.p(*b)), 0.0, Color32::from_rgb(0x0B, 0x0B, 0x0C));
        }
    }
}

impl Editor {
    pub fn new(base: Arc<Bitmap>, source: String, dark: bool) -> Self {
        let doc = Document::new(base.width(), base.height());
        Self {
            base,
            doc,
            source,
            tool: Tool::Arrow,
            style: Style::default(),
            selected: None,
            drag: None,
            zoom: 1.0,
            pan: Vec2::ZERO,
            fit: true,
            base_tex: None,
            effects: HashMap::new(),
            text: None,
            requests: Vec::new(),
            dark,
            waiting: None,
            findings: Vec::new(),
            text_to_copy: None,
            notice: None,
            style_open: false,
            image_menu: None,
            before_transform: Vec::new(),
            after_transform: Vec::new(),
            retired: Vec::new(),
            beautify: lx_core::beautify::Beautify::default(),
        }
    }

    /// A good first window size (in physical pixels) for this image on a monitor of
    /// the given size and scale: the image at 100% if it fits, never tiny.
    pub fn preferred_window(&self, monitor_w: u32, monitor_h: u32, scale: f32) -> (u32, u32) {
        let chrome_w = (48.0 * scale) as u32;
        let chrome_h = ((TOOLBAR_ZONE + 48.0) * scale) as u32;
        let w = (self.base.width() + chrome_w).clamp((780.0 * scale) as u32, (monitor_w as f32 * 0.86) as u32);
        let h = (self.base.height() + chrome_h).clamp((480.0 * scale) as u32, (monitor_h as f32 * 0.84) as u32);
        (w, h)
    }

    /// Replaces the image after a rotate or flip (the annotations are already in it). The
    /// previous image and annotations are kept for undo.
    pub fn replace_base(&mut self, bitmap: Bitmap) {
        let fresh = Document::new(bitmap.width(), bitmap.height());
        let old_doc = std::mem::replace(&mut self.doc, fresh);
        let old_base = std::mem::replace(&mut self.base, Arc::new(bitmap));
        self.before_transform.push((old_base, old_doc));
        self.after_transform.clear();
        self.reset_view();
    }

    /// Undo, reaching back past rotations and flips.
    fn undo(&mut self) {
        if self.doc.can_undo() {
            self.doc.undo();
        } else if let Some((base, doc)) = self.before_transform.pop() {
            let now_base = std::mem::replace(&mut self.base, base);
            let now_doc = std::mem::replace(&mut self.doc, doc);
            self.after_transform.push((now_base, now_doc));
            self.reset_view();
        }
        self.selected = None;
    }

    /// Redo, including a rotate or flip that was undone.
    fn redo(&mut self) {
        if self.doc.can_redo() {
            self.doc.redo();
        } else if let Some((base, doc)) = self.after_transform.pop() {
            let now_base = std::mem::replace(&mut self.base, base);
            let now_doc = std::mem::replace(&mut self.doc, doc);
            self.before_transform.push((now_base, now_doc));
            self.reset_view();
        }
        self.selected = None;
    }

    fn can_redo(&self) -> bool {
        self.doc.can_redo() || !self.after_transform.is_empty()
    }

    fn can_undo(&self) -> bool {
        self.doc.can_undo() || !self.before_transform.is_empty()
    }

    /// After the image itself changed: new textures, fit to the window, nothing selected.
    fn reset_view(&mut self) {
        self.retired.extend(self.base_tex.take().into_iter().flatten());
        self.retired.extend(self.effects.drain().map(|(_, e)| e.tex));
        self.selected = None;
        self.drag = None;
        self.findings.clear();
        self.fit = true;
    }

    fn sync_textures(&mut self, gpu: &mut Gpu) {
        for tex in self.retired.drain(..) {
            gpu.free(tex);
        }
        if self.base_tex.is_none() {
            self.base_tex = gpu.upload_pair(&self.base);
        }
        // Drop effect textures whose item is gone, refresh those whose inputs changed.
        let live: Vec<u64> = self.doc.items().iter().filter(|i| effect_code(&i.shape).is_some()).map(|i| i.id).collect();
        let stale: Vec<u64> = self.effects.keys().copied().filter(|id| !live.contains(id)).collect();
        for id in stale {
            if let Some(e) = self.effects.remove(&id) {
                gpu.free(e.tex);
            }
        }
        for item in self.doc.items() {
            let Some(code) = effect_code(&item.shape) else { continue };
            let Some((a, b)) = item.shape.ends() else { continue };
            let Some(rect) = annotate::pixel_rect(a, b, self.base.width(), self.base.height()) else { continue };
            let key = (rect, code, if code == 0 { item.style.rgb } else { [0; 3] });
            if self.effects.get(&item.id).map(|e| e.key == key).unwrap_or(false) {
                continue;
            }
            if let Some(old) = self.effects.remove(&item.id) {
                gpu.free(old.tex);
            }
            if let Some((_, bmp)) = effect_bitmap(&self.base, item) {
                if let Some(tex) = gpu.upload(&bmp, false) {
                    self.effects.insert(item.id, EffectTex { key, tex });
                }
            }
        }
    }

    fn ask_text(&mut self, purpose: TextPurpose) {
        if self.waiting.is_none() {
            self.waiting = Some(purpose);
            self.notice = Some(match purpose {
                TextPurpose::Copy => "Reading text…".into(),
                TextPurpose::FindSensitive => "Looking for sensitive information…".into(),
            });
            self.requests.push(Request::Recognize);
        }
    }

    /// The host calls this with the result of the text recognition it was asked for.
    pub fn set_text_result(&mut self, result: Result<OcrResult, String>) {
        let Some(purpose) = self.waiting.take() else { return };
        match (purpose, result) {
            (_, Err(e)) => self.notice = Some(format!("Could not read text: {e}")),
            (TextPurpose::Copy, Ok(ocr)) => {
                let text = ocr.text();
                if text.trim().is_empty() {
                    self.notice = Some("No text found in this image".into());
                } else {
                    self.notice = Some(format!("Copied {} lines of text", ocr.lines.len()));
                    self.text_to_copy = Some(text);
                    self.requests.push(Request::CopyText);
                }
            }
            (TextPurpose::FindSensitive, Ok(ocr)) => {
                self.findings = redact::scan(&ocr);
                self.notice = if self.findings.is_empty() { Some("Nothing sensitive found. Check by eye before sharing.".into()) } else { None };
            }
        }
    }

    /// Covers one finding with opaque boxes, slightly larger than the text.
    fn redact_finding(&mut self, finding: &redact::Finding) {
        for r in &finding.rects {
            let r = r.inflate(2);
            self.doc.add(Shape::Redact { a: Pt::new(r.x as f32, r.y as f32), b: Pt::new(r.right() as f32, r.bottom() as f32) }, self.style);
        }
    }

    fn redact_all(&mut self) {
        if self.findings.is_empty() {
            return;
        }
        self.doc.checkpoint();
        for f in std::mem::take(&mut self.findings) {
            self.redact_finding(&f);
        }
        self.notice = Some("Redacted. Check by eye before sharing.".into());
    }
    fn set_tool(&mut self, tool: Tool) {
        self.commit_text();
        self.tool = tool;
        if tool != Tool::Select {
            self.selected = None;
        }
    }

    fn commit_text(&mut self) {
        let Some(t) = self.text.take() else { return };
        let text = t.buf.trim_end().to_string();
        match (t.id, text.is_empty()) {
            (Some(id), true) => {
                self.doc.checkpoint();
                self.doc.remove(id);
            }
            (Some(id), false) => {
                if self.doc.get(id).map(|i| !matches!(&i.shape, Shape::Text { text: old, .. } if *old == text)).unwrap_or(false) {
                    self.doc.checkpoint();
                    self.doc.edit(id, |i| i.shape = Shape::Text { at: t.at, text });
                }
            }
            (None, false) => {
                self.doc.checkpoint();
                let id = self.doc.add(Shape::Text { at: t.at, text }, self.style);
                self.selected = Some(id);
            }
            (None, true) => {}
        }
    }

    fn apply_style(&mut self, f: impl Fn(&mut Style)) {
        f(&mut self.style);
        if let Some(id) = self.selected {
            self.doc.checkpoint();
            self.doc.edit(id, |i| f(&mut i.style));
        }
    }

    // ---- interface ----

    pub fn ui(&mut self, ui: &mut egui::Ui, gpu: &mut Gpu) {
        let p = Palette::of(self.dark);
        self.sync_textures(gpu);
        let full = ui.max_rect();
        checkerboard(ui.painter(), full, self.dark);
        self.keys(ui);
        // The image sits below the floating toolbar, as in ShareX.
        let canvas = ERect::from_min_max(pos2(full.min.x, full.min.y + TOOLBAR_ZONE), full.max);
        self.canvas(ui, canvas, &p);
        let bar = self.toolbar(ui, full, &p);
        self.style_popup(ui, bar, &p);
        self.info(ui, full);
        // Effect textures may have changed during this frame's input handling.
        self.sync_textures(gpu);
    }

    fn keys(&mut self, ui: &mut egui::Ui) {
        if self.text.is_some() {
            let (esc, commit) = ui.input(|i| (i.key_pressed(Key::Escape), i.key_pressed(Key::Enter) && i.modifiers.command));
            if esc {
                // Escape leaves the text box, keeping what was typed.
                self.commit_text();
            } else if commit {
                self.commit_text();
            }
            return;
        }
        let mut tool = None;
        let mut requests = Vec::new();
        let mut text_purpose = None;
        let (undo, redo, delete, nudge, width_step, color_pick, escape) = ui.input(|i| {
            let cmd = i.modifiers.command;
            for t in TOOLS {
                if !cmd && !i.modifiers.alt && i.key_pressed(t.key) {
                    tool = Some(t.tool);
                }
            }
            if cmd && i.key_pressed(Key::C) {
                requests.push(Request::Copy { close: false });
            }
            if cmd && i.key_pressed(Key::U) {
                requests.push(Request::Upload);
            }
            if cmd && i.key_pressed(Key::S) {
                requests.push(Request::Save);
            }
            if cmd && i.key_pressed(Key::T) {
                text_purpose = Some(TextPurpose::Copy);
            }
            if cmd && i.key_pressed(Key::R) {
                text_purpose = Some(TextPurpose::FindSensitive);
            }
            if !cmd && i.key_pressed(Key::Enter) {
                requests.push(Request::Copy { close: true });
            }
            let mut nudge = (0.0, 0.0);
            let step = if i.modifiers.shift { 10.0 } else { 1.0 };
            for (k, dx, dy) in [(Key::ArrowLeft, -1.0, 0.0), (Key::ArrowRight, 1.0, 0.0), (Key::ArrowUp, 0.0, -1.0), (Key::ArrowDown, 0.0, 1.0)] {
                if i.key_pressed(k) {
                    nudge = (nudge.0 + dx * step, nudge.1 + dy * step);
                }
            }
            let mut color = None;
            for (n, k) in [Key::Num1, Key::Num2, Key::Num3, Key::Num4, Key::Num5, Key::Num6, Key::Num7, Key::Num8].iter().enumerate() {
                if !cmd && i.key_pressed(*k) {
                    color = Some(n);
                }
            }
            (
                cmd && !i.modifiers.shift && i.key_pressed(Key::Z),
                (cmd && i.key_pressed(Key::Y)) || (cmd && i.modifiers.shift && i.key_pressed(Key::Z)),
                i.key_pressed(Key::Delete) || i.key_pressed(Key::Backspace),
                nudge,
                i.key_pressed(Key::CloseBracket) as i32 - i.key_pressed(Key::OpenBracket) as i32,
                color,
                i.key_pressed(Key::Escape),
            )
        });
        self.requests.extend(requests);
        if let Some(purpose) = text_purpose {
            self.ask_text(purpose);
        }
        if let Some(t) = tool {
            self.set_tool(t);
        }
        if undo {
            self.undo();
        }
        if redo {
            self.redo();
        }
        if delete {
            if let Some(id) = self.selected.take() {
                self.doc.checkpoint();
                self.doc.remove(id);
            }
        }
        if nudge != (0.0, 0.0) {
            if let Some(id) = self.selected {
                self.doc.checkpoint();
                self.doc.edit(id, |i| i.shape.translate(nudge.0, nudge.1));
            }
        }
        if width_step != 0 {
            self.apply_style(|s| s.width = (s.width + width_step as f32 * if s.width >= 8.0 { 2.0 } else { 1.0 }).clamp(1.0, 40.0));
        }
        if let Some(n) = color_pick {
            self.apply_style(|s| s.rgb = COLORS[n]);
        }
        if escape {
            if self.drag.is_some() {
                self.drag = None;
            } else if self.selected.is_some() {
                self.selected = None;
            } else {
                self.requests.push(Request::Close);
            }
        }
    }

    /// One 26 px toolbar button with a ShareX icon; the current tool gets a lit frame.
    fn icon_button(&self, ui: &mut egui::Ui, rect: ERect, icon: &'static str, tip: &str, active: bool, enabled: bool, p: &Palette) -> bool {
        let resp = ui.interact(rect, ui.scope_id().with(("ib", rect.min.x as i32, rect.min.y as i32)), if enabled { Sense::click() } else { Sense::hover() });
        if active {
            ui.painter().rect_filled(rect, CornerRadius::same(theme::RADIUS), theme::ACCENT.gamma_multiply(0.30));
            ui.painter().rect_stroke(rect, CornerRadius::same(theme::RADIUS), Stroke::new(1.0, theme::ACCENT), StrokeKind::Inside);
        } else if resp.hovered() && enabled {
            ui.painter().rect_filled(rect, CornerRadius::same(theme::RADIUS), p.bg3);
            ui.painter().rect_stroke(rect, CornerRadius::same(theme::RADIUS), Stroke::new(1.0, p.line_strong), StrokeKind::Inside);
        }
        crate::icons::paint(ui.painter(), themed(icon, p.dark), rect, 16.0, !enabled);
        let clicked = resp.clicked();
        resp.on_hover_text(tip);
        clicked
    }

    /// ShareX's image editor toolbar: one rounded strip centred at the top of the window
    /// with the tasks, the tools, the colour and size of the current tool, and the edits.
    fn toolbar(&mut self, ui: &mut egui::Ui, full: ERect, p: &Palette) -> ERect {
        enum B {
            Act(&'static str, &'static str, Act),
            Tool(usize),
            Style,
            Sep,
        }
        #[derive(Clone, Copy)]
        enum Act {
            Save,
            Copy,
            Upload,
            Pin,
            Undo,
            Redo,
            Delete,
            Ocr,
            Sensitive,
            Done,
            ImageMenu,
        }
        let mut items = vec![
            B::Act("save", "Save image   Ctrl+S", Act::Save),
            B::Act("clipboard-copy", "Copy image to clipboard   Ctrl+C", Act::Copy),
            B::Act("upload", "Upload image   Ctrl+U", Act::Upload),
            B::Act("pin", "Pin to screen", Act::Pin),
            B::Sep,
        ];
        items.extend((0..TOOLS.len()).map(B::Tool));
        items.extend([
            B::Sep,
            B::Style,
            B::Sep,
            B::Act("undo", "Undo   Ctrl+Z", Act::Undo),
            B::Act("redo", "Redo   Ctrl+Y", Act::Redo),
            B::Act("trash", "Delete   Delete", Act::Delete),
            B::Act("rotate-right", "Image: rotate and flip", Act::ImageMenu),
            B::Sep,
            B::Act("text-recognition-white", "Copy the text in this image (OCR)   Ctrl+T", Act::Ocr),
            B::Act("shield", "Find sensitive information   Ctrl+R", Act::Sensitive),
            B::Sep,
            B::Act("circle-check", "Copy and close   Enter", Act::Done),
        ]);
        let btn = 26.0;
        let style_w = 50.0;
        let width_of = |b: &B| match b {
            B::Sep => 9.0,
            B::Style => style_w + 1.0,
            _ => btn + 1.0,
        };
        let total: f32 = items.iter().map(width_of).sum::<f32>() + 8.0;
        // Narrow windows: keep it on screen; it starts at the left edge instead of centred.
        let x0 = (full.center().x - total / 2.0).max(full.min.x + 4.0);
        let bar = ERect::from_min_size(pos2(x0, full.min.y + 8.0), vec2(total, btn + 8.0));
        ui.painter().rect_filled(bar.translate(vec2(0.0, 2.0)).expand(1.0), CornerRadius::same(theme::RADIUS_LG + 1), Color32::from_black_alpha(70));
        ui.painter().rect_filled(bar, CornerRadius::same(theme::RADIUS_LG), p.bg1);
        ui.painter().rect_stroke(bar, CornerRadius::same(theme::RADIUS_LG), Stroke::new(1.0, p.line_strong), StrokeKind::Inside);
        // The bar swallows clicks so they never reach the canvas underneath.
        let _ = ui.interact(bar, ui.scope_id().with("toolbar-bg"), Sense::click());

        let mut x = bar.min.x + 4.0;
        let y = bar.min.y + 4.0;
        let mut pick = None;
        let mut act = None;
        let mut image_anchor = bar.left_bottom();
        for b in &items {
            match b {
                B::Sep => {
                    ui.painter().vline(x + 4.0, (bar.min.y + 8.0)..=(bar.max.y - 8.0), Stroke::new(1.0, p.line_strong));
                }
                B::Tool(i) => {
                    let t = &TOOLS[*i];
                    let r = ERect::from_min_size(pos2(x + 1.0, y), vec2(btn, btn));
                    if self.icon_button(ui, r, t.icon, &format!("{}   {}", t.name, t.letter), self.tool == t.tool, true, p) {
                        pick = Some(t.tool);
                    }
                }
                B::Act(icon, tip, a) => {
                    let enabled = match a {
                        Act::Undo => self.can_undo(),
                        Act::Redo => self.can_redo(),
                        Act::Delete => self.selected.is_some(),
                        _ => true,
                    };
                    let r = ERect::from_min_size(pos2(x + 1.0, y), vec2(btn, btn));
                    let lit = (matches!(a, Act::Sensitive) && !self.findings.is_empty()) || (matches!(a, Act::ImageMenu) && self.image_menu.is_some());
                    if self.icon_button(ui, r, icon, tip, lit, enabled, p) {
                        act = Some(*a);
                        if matches!(a, Act::ImageMenu) {
                            image_anchor = pos2(r.min.x, r.max.y + 6.0);
                        }
                    }
                }
                B::Style => {
                    // Colour swatch and thickness of the current tool, as ShareX's border colour and size.
                    let r = ERect::from_min_size(pos2(x + 1.0, y), vec2(style_w, btn));
                    let resp = ui.interact(r, ui.scope_id().with("style"), Sense::click());
                    if resp.hovered() || self.style_open {
                        ui.painter().rect_filled(r, CornerRadius::same(theme::RADIUS), p.bg3);
                        ui.painter().rect_stroke(r, CornerRadius::same(theme::RADIUS), Stroke::new(1.0, p.line_strong), StrokeKind::Inside);
                    }
                    let sw = ERect::from_center_size(pos2(r.min.x + 13.0, r.center().y), vec2(16.0, 16.0));
                    ui.painter().rect_filled(sw, 0.0, rgb(self.style.rgb));
                    ui.painter().rect_stroke(sw, 0.0, Stroke::new(1.0, Color32::WHITE), StrokeKind::Outside);
                    ui.painter().rect_stroke(sw.expand(1.0), 0.0, Stroke::new(1.0, Color32::BLACK), StrokeKind::Outside);
                    ui.painter().text(pos2(r.min.x + 26.0, r.center().y), Align2::LEFT_CENTER, format!("{:.0}", self.style.width), theme::ui(12.0), p.text);
                    let c = pos2(r.max.x - 7.0, r.center().y + 1.0);
                    ui.painter().add(EShape::convex_polygon(vec![c + vec2(-3.0, -2.0), c + vec2(3.0, -2.0), c + vec2(0.0, 2.0)], p.text, Stroke::NONE));
                    if resp.clicked() {
                        self.style_open = !self.style_open;
                    }
                    resp.on_hover_text("Colour (1-8) and thickness ([ and ])");
                }
            }
            x += width_of(b);
        }
        if let Some(t) = pick {
            self.set_tool(t);
        }
        match act {
            Some(Act::Save) => self.requests.push(Request::Save),
            Some(Act::Copy) => self.requests.push(Request::Copy { close: false }),
            Some(Act::Upload) => self.requests.push(Request::Upload),
            Some(Act::Pin) => self.requests.push(Request::Pin),
            Some(Act::Undo) => self.undo(),
            Some(Act::Redo) => self.redo(),
            Some(Act::Delete) => {
                if let Some(id) = self.selected.take() {
                    self.doc.checkpoint();
                    self.doc.remove(id);
                }
            }
            Some(Act::Ocr) => self.ask_text(TextPurpose::Copy),
            Some(Act::Sensitive) => self.ask_text(TextPurpose::FindSensitive),
            Some(Act::Done) => self.requests.push(Request::Copy { close: true }),
            Some(Act::ImageMenu) => {
                self.image_menu = match self.image_menu.take() {
                    Some(_) => None,
                    None => {
                        use crate::menus::Entry;
                        let entries = vec![
                            Entry::item("rotate-right", "Rotate 90° clockwise", 0),
                            Entry::item("rotate-left", "Rotate 90° anticlockwise", 1),
                            Entry::item("rotate-view", "Rotate 180°", 2),
                            Entry::Sep,
                            Entry::item("flip-horizontal", "Flip horizontally", 3),
                            Entry::item("flip-vertical", "Flip vertically", 4),
                            Entry::Sep,
                            Entry::item("image-beautifier", "Beautify", 5),
                        ];
                        Some(crate::menus::Popup::new(ui.scope_id().with("image-menu"), image_anchor, entries))
                    }
                };
            }
            None => {}
        }
        if let Some(menu) = self.image_menu.as_mut() {
            match crate::menus::show(ui.ctx(), menu, p.dark) {
                crate::menus::Outcome::Open => {}
                crate::menus::Outcome::Dismissed => self.image_menu = None,
                crate::menus::Outcome::Chose(a) => {
                    self.image_menu = None;
                    let t = [Transform::RotateCw, Transform::RotateCcw, Transform::Rotate180, Transform::FlipHorizontal, Transform::FlipVertical, Transform::Beautify(self.beautify)][a as usize % 6];
                    self.commit_text();
                    self.requests.push(Request::Transform(t));
                }
            }
        }
        bar
    }

    /// The colour and thickness dropdown under the toolbar.
    fn style_popup(&mut self, ui: &mut egui::Ui, bar: ERect, p: &Palette) {
        if !self.style_open {
            return;
        }
        let cell = 22.0;
        let w = COLORS.len() as f32 * (cell + 4.0) + 12.0;
        let h = cell + 8.0 + 30.0 + 14.0;
        // Under the style button, which is the 4 actions + separator + tools + separator in.
        let at_x = bar.min.x + 4.0 + 4.0 * 27.0 + 9.0 + TOOLS.len() as f32 * 27.0 + 9.0;
        let panel = ERect::from_min_size(pos2(at_x, bar.max.y + 4.0), vec2(w, h));
        let mut close = false;
        let mut color = None;
        let mut width = None;
        egui::Area::new(ui.scope_id().with("style-popup")).order(egui::Order::Foreground).fixed_pos(panel.min).fade_in(false).show(ui.ctx(), |ui| {
            let painter = ui.painter().clone();
            painter.rect_filled(panel, 0.0, p.bg0);
            painter.rect_stroke(panel, 0.0, Stroke::new(1.0, p.line_strong), StrokeKind::Inside);
            let bg = ui.allocate_rect(panel, Sense::click());
            let _ = bg;
            for (n, c) in COLORS.iter().enumerate() {
                let r = ERect::from_min_size(pos2(panel.min.x + 8.0 + n as f32 * (cell + 4.0), panel.min.y + 8.0), vec2(cell, cell));
                let resp = ui.interact(r, ui.scope_id().with(("col", n)), Sense::click());
                painter.rect_filled(r, 0.0, rgb(*c));
                let on = self.style.rgb == *c;
                painter.rect_stroke(r, 0.0, Stroke::new(if on { 2.0 } else { 1.0 }, if on { theme::ACCENT } else { p.line_strong }), StrokeKind::Outside);
                if resp.clicked() {
                    color = Some(*c);
                }
                resp.on_hover_text(format!("Colour   {}", n + 1));
            }
            for (n, wd) in WIDTHS.iter().enumerate() {
                let r = ERect::from_min_size(pos2(panel.min.x + 8.0 + n as f32 * 60.0, panel.min.y + cell + 16.0), vec2(56.0, 26.0));
                let resp = ui.interact(r, ui.scope_id().with(("wd", n)), Sense::click());
                let on = (self.style.width - wd).abs() < 0.5;
                if on || resp.hovered() {
                    painter.rect_filled(r, 0.0, p.bg2);
                    painter.rect_stroke(r, 0.0, Stroke::new(1.0, if on { theme::ACCENT } else { p.line_strong }), StrokeKind::Inside);
                }
                painter.line_segment([pos2(r.min.x + 8.0, r.center().y), pos2(r.min.x + 30.0, r.center().y)], Stroke::new(*wd, p.text));
                painter.text(pos2(r.max.x - 6.0, r.center().y), Align2::RIGHT_CENTER, format!("{wd:.0}"), theme::ui(12.0), p.text);
                if resp.clicked() {
                    width = Some(*wd);
                }
            }
        });
        if let Some(c) = color {
            self.apply_style(|s| s.rgb = c);
            close = true;
        }
        if let Some(w) = width {
            self.apply_style(|s| {
                s.width = w;
                s.size = 14.0 + w * 2.0;
            });
            close = true;
        }
        let (escape, pressed_outside) = ui.input(|i| (i.key_pressed(Key::Escape), i.pointer.any_pressed() && i.pointer.interact_pos().map(|p| !panel.contains(p) && !bar.contains(p)).unwrap_or(false)));
        if close || escape || pressed_outside {
            self.style_open = false;
        }
    }

    /// Image size and zoom in the corner, and any notice in the middle, as small labels.
    fn info(&mut self, ui: &mut egui::Ui, full: ERect) {
        let out = self.doc.output_rect();
        let text = format!("{} x {}   {:.0}%", out.w, out.h, self.zoom * 100.0);
        let ink = Color32::from_gray(225);
        let g = ui.painter().layout_no_wrap(text, theme::ui(12.0), ink);
        let r = ERect::from_min_size(pos2(full.max.x - g.size().x - 20.0, full.max.y - g.size().y - 14.0), g.size() + vec2(12.0, 6.0));
        ui.painter().rect_filled(r, CornerRadius::same(theme::RADIUS), Color32::from_black_alpha(160));
        ui.painter().galley(r.min + vec2(6.0, 3.0), g, ink);
        let notice = match &self.notice {
            Some(n) => Some(n.clone()),
            None if self.text.is_some() => Some("Type, then click away or press Esc".to_string()),
            None => None,
        };
        if let Some(n) = notice {
            let g = ui.painter().layout_no_wrap(n, theme::ui(12.5), Color32::WHITE);
            let r = ERect::from_center_size(pos2(full.center().x, full.max.y - 26.0), g.size() + vec2(20.0, 10.0));
            ui.painter().rect_filled(r, CornerRadius::same(theme::RADIUS_LG), Color32::from_black_alpha(190));
            ui.painter().galley(r.min + vec2(10.0, 5.0), g, Color32::WHITE);
        }
    }

    fn canvas(&mut self, ui: &mut egui::Ui, canvas: ERect, p: &Palette) {
        let ppp = ui.ctx().pixels_per_point();
        let (iw, ih) = (self.base.width() as f32, self.base.height() as f32);
        let margin = 24.0;
        let fit_zoom = (((canvas.width() - margin * 2.0) * ppp / iw).min((canvas.height() - margin * 2.0) * ppp / ih)).clamp(0.02, 1.0);
        if self.fit {
            self.zoom = fit_zoom;
            self.pan = Vec2::ZERO;
        }

        let resp = ui.interact(canvas, ui.scope_id().with("canvas"), Sense::click_and_drag());
        let hover = resp.hover_pos();

        // Zoom about the pointer; scroll pans.
        let (zoom_delta, scroll, cmd, fit_key, full_key, space, middle) = ui.input(|i| {
            (
                i.zoom_delta(),
                i.smooth_scroll_delta,
                i.modifiers.command,
                i.modifiers.command && i.key_pressed(Key::Num0),
                i.modifiers.command && i.key_pressed(Key::Num1),
                i.key_down(Key::Space),
                i.pointer.middle_down(),
            )
        });
        let scale_before = self.zoom / ppp;
        let size_before = vec2(iw, ih) * scale_before;
        let origin_before = canvas.center() - size_before / 2.0 + self.pan;
        if resp.hovered() && zoom_delta != 1.0 {
            let anchor = hover.unwrap_or(canvas.center());
            let img = Xf { origin: origin_before, scale: scale_before }.inv(anchor);
            self.zoom = (self.zoom * zoom_delta).clamp(0.05, 32.0);
            self.fit = false;
            let s = self.zoom / ppp;
            let new_origin = pos2(anchor.x - img.x * s, anchor.y - img.y * s);
            self.pan = new_origin - (canvas.center() - vec2(iw, ih) * s / 2.0);
        } else if resp.hovered() && scroll != Vec2::ZERO && !cmd {
            self.pan += scroll;
            self.fit = false;
        }
        if fit_key {
            self.fit = true;
        }
        if full_key {
            self.zoom = 1.0;
            self.pan = Vec2::ZERO;
            self.fit = false;
        }

        let scale = self.zoom / ppp;
        let size = vec2(iw, ih) * scale;
        // Snap the image origin to physical pixels so 100% zoom is pixel-exact.
        let raw = canvas.center() - size / 2.0 + self.pan;
        let origin = pos2((raw.x * ppp).round() / ppp, (raw.y * ppp).round() / ppp);
        let xf = Xf { origin, scale };
        let painter = ui.painter().with_clip_rect(canvas);
        let image_rect = ERect::from_min_size(origin, size);

        // ---- paint ----
        painter.rect_filled(image_rect.expand(1.0), 0.0, p.line_strong);
        if let Some([linear, nearest]) = self.base_tex {
            // Nearest sampling when magnified shows true pixels; linear when reduced avoids shimmer.
            let tex = if self.zoom >= 1.0 { nearest } else { linear };
            painter.image(tex, image_rect, ERect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0)), Color32::WHITE);
        }
        let editing_id = self.text.as_ref().and_then(|t| t.id);
        for pass_effects in [true, false] {
            for item in self.doc.items() {
                if item.shape.is_effect() != pass_effects || Some(item.id) == editing_id {
                    continue;
                }
                let effect = self.effects.get(&item.id).map(|e| (e.tex, e.key.0));
                paint_item(&painter, item, &xf, effect);
            }
        }
        // Outside the crop is dimmed rather than hidden, so the crop can be reconsidered.
        let crop = match &self.drag {
            Some(Drag::Crop { from, to }) => annotate::pixel_rect(*from, *to, self.base.width(), self.base.height()),
            _ => self.doc.crop(),
        };
        if let Some(c) = crop {
            let r = xf.rect(c);
            let dim = Color32::from_black_alpha(140);
            painter.rect_filled(ERect::from_min_max(image_rect.min, pos2(image_rect.max.x, r.min.y)), 0.0, dim);
            painter.rect_filled(ERect::from_min_max(pos2(image_rect.min.x, r.max.y), image_rect.max), 0.0, dim);
            painter.rect_filled(ERect::from_min_max(pos2(image_rect.min.x, r.min.y), pos2(r.min.x, r.max.y)), 0.0, dim);
            painter.rect_filled(ERect::from_min_max(pos2(r.max.x, r.min.y), pos2(image_rect.max.x, r.max.y)), 0.0, dim);
            painter.rect_stroke(r, 0.0, Stroke::new(1.0, theme::ACCENT), StrokeKind::Outside);
        }

        // Selection outline and handles.
        let measure = |item: &Item| text_size(&painter, item);
        if let Some(item) = self.selected.and_then(|id| self.doc.get(id)) {
            if let Some((a, b)) = item.shape.ends() {
                for h in [a, b] {
                    let c = xf.p(h);
                    painter.rect_filled(ERect::from_center_size(c, vec2(9.0, 9.0)), CornerRadius::same(2), Color32::WHITE);
                    painter.rect_stroke(ERect::from_center_size(c, vec2(9.0, 9.0)), CornerRadius::same(2), Stroke::new(1.5, theme::ACCENT), StrokeKind::Inside);
                }
            } else {
                let (mn, mx) = item.bounds(measure(item));
                painter.rect_stroke(ERect::from_min_max(xf.p(mn), xf.p(mx)).expand(3.0), CornerRadius::same(3), Stroke::new(1.0, theme::ACCENT), StrokeKind::Outside);
            }
        }

        // ---- sensitive-information suggestions ----
        if !self.findings.is_empty() {
            let mut redact_one = None;
            for (n, f) in self.findings.iter().enumerate() {
                for r in &f.rects {
                    let sr = xf.rect(r.inflate(2));
                    painter.rect_filled(sr, CornerRadius::same(2), theme::ACCENT.gamma_multiply(0.22));
                    painter.rect_stroke(sr, CornerRadius::same(2), Stroke::new(1.5, theme::ACCENT), StrokeKind::Outside);
                    let hit = ui.interact(sr.intersect(canvas), ui.scope_id().with(("finding", n, r.x, r.y)), Sense::click());
                    if hit.clicked() {
                        redact_one = Some(n);
                    }
                    hit.on_hover_text(format!("{}: {}\nClick to redact", f.kind.label(), f.preview));
                }
            }
            if let Some(n) = redact_one {
                let f = self.findings.remove(n);
                self.doc.checkpoint();
                self.redact_finding(&f);
            }
            // One banner with the two decisions: cover them all, or leave them.
            let count = self.findings.len();
            if count > 0 {
                let text = if count == 1 { "1 sensitive item found".to_string() } else { format!("{count} sensitive items found") };
                let tg = painter.layout_no_wrap(text, theme::ui(12.5), Color32::WHITE);
                let bw = tg.size().x + 16.0 + 92.0 + 6.0 + 70.0 + 14.0;
                let banner = ERect::from_min_size(pos2(canvas.center().x - bw / 2.0, canvas.min.y + 12.0), vec2(bw, 38.0));
                painter.rect_filled(banner, CornerRadius::same(9), Color32::from_rgba_unmultiplied(14, 15, 17, 242));
                painter.rect_stroke(banner, CornerRadius::same(9), Stroke::new(1.0, theme::ACCENT.gamma_multiply(0.6)), StrokeKind::Inside);
                painter.galley(pos2(banner.min.x + 14.0, banner.center().y - tg.size().y / 2.0), tg, Color32::WHITE);
                let all = ERect::from_min_size(pos2(banner.max.x - 8.0 - 70.0 - 6.0 - 92.0, banner.min.y + 5.0), vec2(92.0, 28.0));
                let all_resp = ui.interact(all, ui.scope_id().with("redact-all"), Sense::click());
                painter.rect_filled(all, CornerRadius::same(theme::RADIUS), if all_resp.hovered() { theme::ACCENT.gamma_multiply(0.92) } else { theme::ACCENT });
                painter.text(all.center(), Align2::CENTER_CENTER, "Redact all", theme::semibold(12.5), Color32::from_rgb(0x17, 0x14, 0x08));
                let no = ERect::from_min_size(pos2(banner.max.x - 8.0 - 70.0, banner.min.y + 5.0), vec2(70.0, 28.0));
                let no_resp = ui.interact(no, ui.scope_id().with("redact-dismiss"), Sense::click());
                if no_resp.hovered() {
                    painter.rect_filled(no, CornerRadius::same(theme::RADIUS), Color32::from_white_alpha(24));
                }
                painter.text(no.center(), Align2::CENTER_CENTER, "Dismiss", theme::ui(12.5), Color32::from_rgb(0xC8, 0xCB, 0xD0));
                if all_resp.clicked() {
                    self.redact_all();
                } else if no_resp.clicked() {
                    self.findings.clear();
                }
            }
        }

        // ---- text box ----
        if let Some(t) = &mut self.text {
            let font = text_font(self.style.size * scale);
            let pos = xf.p(t.at);
            let rect = ERect::from_min_size(pos, vec2((canvas.max.x - pos.x).max(60.0), (canvas.max.y - pos.y).max(20.0)));
            let edit = egui::TextEdit::multiline(&mut t.buf)
                .frame(egui::Frame::NONE)
                .margin(egui::Margin::ZERO)
                .font(font)
                .text_color(rgb(self.style.rgb))
                .desired_width(rect.width())
                .desired_rows(1);
            let mut child = ui.new_child(egui::UiBuilder::new().max_rect(rect));
            let r = child.add(edit);
            painter.rect_stroke(r.rect.expand(3.0), CornerRadius::same(3), Stroke::new(1.0, theme::ACCENT), StrokeKind::Outside);
            if !t.focused_once {
                r.request_focus();
                t.focused_once = true;
            } else if r.lost_focus() {
                self.commit_text();
            }
        }

        // ---- pointer ----
        let pos_img = hover.map(|h| xf.inv(h));
        let tol = 5.0 / scale;
        let panning = space || middle;
        if resp.drag_started() || (resp.clicked() && self.drag.is_none()) {
            // A drag is only recognised after the pointer has travelled a few pixels, so
            // the shape must start at the press position, not at the current one.
            let origin = ui.input(|i| i.pointer.press_origin()).or(resp.interact_pointer_pos());
            if let Some(start) = origin {
                let at = xf.inv(start);
                if panning {
                    self.drag = Some(Drag::Pan { last: start });
                } else {
                    self.begin(at, tol, &measure, resp.clicked());
                }
            }
        }
        if resp.dragged() {
            if let Some(cur) = resp.interact_pointer_pos() {
                self.drag_to(xf.inv(cur), cur);
            }
        }
        if resp.drag_stopped() {
            self.end_drag();
        }
        ui.ctx().set_cursor_icon(if panning || matches!(self.drag, Some(Drag::Pan { .. })) {
            egui::CursorIcon::Grab
        } else {
            match self.tool {
                Tool::Select => match pos_img.and_then(|at| self.doc.hit(at, tol, &measure)) {
                    Some(_) => egui::CursorIcon::Move,
                    None => egui::CursorIcon::Default,
                },
                Tool::Text => egui::CursorIcon::Text,
                _ => egui::CursorIcon::Crosshair,
            }
        });
    }

    fn begin(&mut self, at: Pt, tol: f32, measure: &dyn Fn(&Item) -> Option<(f32, f32)>, click_only: bool) {
        if self.text.is_some() {
            self.commit_text();
            return;
        }
        match self.tool {
            Tool::Select => {
                // Grabbing an end handle of the selected item reshapes it.
                if let Some(item) = self.selected.and_then(|id| self.doc.get(id)) {
                    if let Some((a, b)) = item.shape.ends() {
                        let id = item.id;
                        if at.dist(a) <= tol * 1.6 {
                            self.doc.checkpoint();
                            self.drag = Some(Drag::Handle { id, first: true });
                            return;
                        }
                        if at.dist(b) <= tol * 1.6 {
                            self.doc.checkpoint();
                            self.drag = Some(Drag::Handle { id, first: false });
                            return;
                        }
                    }
                }
                self.selected = self.doc.hit(at, tol, measure);
                if let Some(id) = self.selected {
                    if let Some(item) = self.doc.get(id) {
                        self.style = item.style;
                    }
                    if !click_only {
                        self.doc.checkpoint();
                        self.drag = Some(Drag::Move { id, last: at });
                    }
                }
            }
            Tool::Text => {
                // Clicking existing text edits it; elsewhere starts a new one.
                let existing = self.doc.hit(at, tol, measure).and_then(|id| self.doc.get(id)).and_then(|i| match &i.shape {
                    Shape::Text { at, text } => Some((i.id, *at, text.clone(), i.style)),
                    _ => None,
                });
                self.text = Some(match existing {
                    Some((id, pos, buf, style)) => {
                        self.style = style;
                        TextEditing { id: Some(id), at: pos, buf, focused_once: false }
                    }
                    None => TextEditing { id: None, at, buf: String::new(), focused_once: false },
                });
            }
            Tool::Step => {
                self.doc.checkpoint();
                let number = self.doc.next_step();
                let id = self.doc.add(Shape::Step { at, number }, self.style);
                self.selected = Some(id);
            }
            Tool::Crop => {
                self.drag = Some(Drag::Crop { from: at, to: at });
            }
            tool => {
                if click_only {
                    return;
                }
                let shape = match tool {
                    Tool::Arrow => Shape::Arrow { from: at, to: at },
                    Tool::Line => Shape::Line { from: at, to: at },
                    Tool::Rect => Shape::Rect { a: at, b: at },
                    Tool::Ellipse => Shape::Ellipse { a: at, b: at },
                    Tool::Pen => Shape::Pen { points: vec![at] },
                    Tool::Highlight => Shape::Highlight { a: at, b: at },
                    Tool::Blur => Shape::Blur { a: at, b: at },
                    Tool::Pixelate => Shape::Pixelate { a: at, b: at },
                    Tool::Redact => Shape::Redact { a: at, b: at },
                    _ => return,
                };
                self.doc.checkpoint();
                let mut style = self.style;
                if tool == Tool::Highlight && style.rgb != COLORS[2] && style.rgb != COLORS[3] && style.rgb != COLORS[1] {
                    // A highlighter in a dark colour would hide the text; default to yellow.
                    style.rgb = COLORS[2];
                }
                let id = self.doc.add(shape, style);
                self.drag = Some(Drag::Create(id));
            }
        }
    }

    fn drag_to(&mut self, at: Pt, screen: Pos2) {
        match &mut self.drag {
            Some(Drag::Create(id)) => {
                let id = *id;
                self.doc.edit(id, |item| match &mut item.shape {
                    Shape::Pen { points } => {
                        // Skip points closer than half a pixel: smaller strokes, same look.
                        if points.last().map(|l| l.dist(at) >= 0.5).unwrap_or(true) {
                            points.push(at);
                        }
                    }
                    shape => {
                        if let Some((a, _)) = shape.ends() {
                            shape.set_ends(a, at);
                        }
                    }
                });
            }
            Some(Drag::Move { id, last }) => {
                let (dx, dy) = (at.x - last.x, at.y - last.y);
                *last = at;
                let id = *id;
                self.doc.edit(id, |item| item.shape.translate(dx, dy));
            }
            Some(Drag::Handle { id, first }) => {
                let (id, first) = (*id, *first);
                self.doc.edit(id, |item| {
                    if let Some((a, b)) = item.shape.ends() {
                        if first {
                            item.shape.set_ends(at, b);
                        } else {
                            item.shape.set_ends(a, at);
                        }
                    }
                });
            }
            Some(Drag::Pan { last }) => {
                self.pan += screen - *last;
                *last = screen;
                self.fit = false;
            }
            Some(Drag::Crop { to, .. }) => *to = at,
            None => {}
        }
    }

    fn end_drag(&mut self) {
        match self.drag.take() {
            Some(Drag::Create(id)) => {
                // A drag that went nowhere is a slip, not a shape.
                let tiny = self.doc.get(id).map(|i| match &i.shape {
                    Shape::Pen { points } => points.len() < 2,
                    s => s.ends().map(|(a, b)| a.dist(b) < 3.0).unwrap_or(false),
                });
                if tiny == Some(true) {
                    self.doc.remove(id);
                    self.doc.undo();
                } else {
                    self.selected = Some(id);
                }
            }
            Some(Drag::Crop { from, to }) => {
                if let Some(rect) = annotate::pixel_rect(from, to, self.base.width(), self.base.height()) {
                    if rect.w >= 4 && rect.h >= 4 {
                        self.doc.checkpoint();
                        self.doc.set_crop(Some(rect));
                        self.fit = true;
                    }
                }
            }
            _ => {}
        }
    }

    // ---- export ----

    /// Renders the document to a bitmap at one pixel per image pixel.
    pub fn export(&self, painter: &mut Painter, fonts: &theme::Fonts) -> Option<Bitmap> {
        let out = self.doc.output_rect();
        if out.is_empty() {
            return None;
        }
        if !self.doc.is_modified() {
            return Some((*self.base).clone());
        }
        if self.doc.items().is_empty() {
            return Some(self.base.crop(out));
        }
        let mut surface = painter.create_offscreen(out.w as u32, out.h as u32).ok()?;
        let cropped = self.base.crop(out);
        let base_tex = painter.upload_bgra(&mut surface, cropped.width(), cropped.height(), cropped.bgra(), true).ok()?;
        let mut effects: HashMap<u64, (TextureId, Rect)> = HashMap::new();
        for item in self.doc.items() {
            if let Some((rect, bmp)) = effect_bitmap(&self.base, item) {
                if let Ok(tex) = painter.upload_bgra(&mut surface, bmp.width(), bmp.height(), bmp.bgra(), true) {
                    effects.insert(item.id, (tex, rect));
                }
            }
        }
        // A private context at scale 1, so text is laid out for image pixels.
        let ctx = egui::Context::default();
        theme::install(&ctx, fonts, true);
        let screen = ERect::from_min_size(pos2(0.0, 0.0), vec2(out.w as f32, out.h as f32));
        let input = egui::RawInput { screen_rect: Some(screen), ..Default::default() };
        let xf = Xf { origin: pos2(-(out.x as f32), -(out.y as f32)), scale: 1.0 };
        let mut output = ctx.run_ui(input, |ui| {
            let painter = ui.painter().with_clip_rect(screen);
            painter.image(base_tex, screen, ERect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0)), Color32::WHITE);
            for pass_effects in [true, false] {
                for item in self.doc.items() {
                    if item.shape.is_effect() == pass_effects {
                        paint_item(&painter, item, &xf, effects.get(&item.id).copied());
                    }
                }
            }
        });
        let prims = ctx.tessellate(std::mem::take(&mut output.shapes), 1.0);
        let result = painter.paint(&mut surface, [0.0, 0.0, 0.0, 1.0], 1.0, &prims, &mut output.textures_delta);
        output.textures_delta.clear();
        result.ok()?;
        painter.read_offscreen(&surface).ok()
    }
}

#[cfg(test)]
mod tests {
    //! These tests run the real editor against a real Direct3D device, but with no
    //! window: input is synthetic and frames are rendered offscreen.
    use super::*;
    use lx_platform::os::Gfx;

    struct Rig {
        painter: Painter,
        surface: Surface,
        fonts: theme::Fonts,
        ctx: egui::Context,
        editor: Editor,
        size: Vec2,
        time: f64,
    }

    /// Image point to screen point for a 400x300 image in an 800x600 window at scale 1:
    /// the canvas is everything below the toolbar's zone.
    fn screen(x: f32, y: f32) -> Pos2 {
        pos2(200.0 + x, TOOLBAR_ZONE + (600.0 - TOOLBAR_ZONE - 300.0) / 2.0 + y)
    }

    impl Rig {
        fn new(base: Bitmap) -> Option<Self> {
            let gfx = Gfx::new().ok()?;
            let d = gfx.device(0);
            let painter = Painter::new(&d.device, &d.ctx).ok()?;
            let surface = painter.create_offscreen(800, 600).ok()?;
            let fonts = theme::Fonts::load();
            let ctx = egui::Context::default();
            theme::install(&ctx, &fonts, true);
            let editor = Editor::new(Arc::new(base), "test".into(), true);
            let mut rig = Self { painter, surface, fonts, ctx, editor, size: vec2(800.0, 600.0), time: 0.0 };
            rig.frame(vec![]);
            Some(rig)
        }

        fn frame(&mut self, events: Vec<egui::Event>) {
            self.time += 1.0 / 60.0;
            let input = egui::RawInput { screen_rect: Some(ERect::from_min_size(pos2(0.0, 0.0), self.size)), time: Some(self.time), events, focused: true, ..Default::default() };
            let (painter, surface, editor) = (&self.painter, &mut self.surface, &mut self.editor);
            let mut out = self.ctx.run_ui(input, |ui| {
                let mut gpu = Gpu { painter, surface: &mut *surface };
                editor.ui(ui, &mut gpu);
            });
            let prims = self.ctx.tessellate(std::mem::take(&mut out.shapes), out.pixels_per_point);
            self.painter.paint(&mut self.surface, [0.0, 0.0, 0.0, 1.0], out.pixels_per_point, &prims, &mut out.textures_delta).unwrap();
        }

        fn key(&mut self, key: Key) {
            let ev = |pressed| egui::Event::Key { key, physical_key: None, pressed, repeat: false, modifiers: egui::Modifiers::NONE };
            self.frame(vec![ev(true)]);
            self.frame(vec![ev(false)]);
        }

        fn drag(&mut self, from: Pos2, to: Pos2) {
            let button = |pos, pressed| egui::Event::PointerButton { pos, button: egui::PointerButton::Primary, pressed, modifiers: egui::Modifiers::NONE };
            self.frame(vec![egui::Event::PointerMoved(from)]);
            self.frame(vec![button(from, true)]);
            for i in 1..=6 {
                let t = i as f32 / 6.0;
                self.frame(vec![egui::Event::PointerMoved(from + (to - from) * t)]);
            }
            self.frame(vec![button(to, false)]);
            self.frame(vec![]);
        }

        fn click(&mut self, at: Pos2) {
            let button = |pressed| egui::Event::PointerButton { pos: at, button: egui::PointerButton::Primary, pressed, modifiers: egui::Modifiers::NONE };
            self.frame(vec![egui::Event::PointerMoved(at)]);
            self.frame(vec![button(true)]);
            self.frame(vec![button(false)]);
            self.frame(vec![]);
        }

        fn export(&mut self) -> Bitmap {
            self.editor.export(&mut self.painter, &self.fonts).expect("export")
        }

        fn screenshot(&mut self, name: &str) {
            self.frame(vec![]);
            let bmp = self.painter.read_offscreen(&self.surface).unwrap();
            if let Some(dir) = std::env::var_os("LAWYERX_TEST_OUT") {
                let path = std::path::Path::new(&dir).join(name);
                std::fs::write(path, lx_core::encode::png_bytes(&bmp, lx_core::encode::PngEffort::Fast).unwrap()).unwrap();
            }
        }
    }

    fn white() -> Bitmap {
        Bitmap::filled(400, 300, [255, 255, 255, 255])
    }

    fn is_red(px: [u8; 4]) -> bool {
        px[2] > 180 && px[1] < 110 && px[0] < 110
    }

    macro_rules! rig {
        ($base:expr) => {
            match Rig::new($base) {
                Some(r) => r,
                None => {
                    eprintln!("skipped: no Direct3D device available");
                    return;
                }
            }
        };
    }

    #[test]
    fn rotating_flattens_annotations_and_undo_goes_back_past_it() {
        let mut rig = rig!(white());
        rig.drag(screen(50.0, 150.0), screen(250.0, 150.0));
        assert_eq!(rig.editor.doc.items().len(), 1);
        // What the host does for Request::Transform.
        let flat = rig.export();
        rig.editor.replace_base(Transform::RotateCw.apply(&flat));
        rig.frame(vec![]);
        assert_eq!((rig.editor.base.width(), rig.editor.base.height()), (300, 400));
        assert!(rig.editor.doc.items().is_empty(), "the arrow is part of the image now");
        assert!(is_red(rig.editor.base.pixel(150, 150)), "and turned with it");
        let ctrl = egui::Modifiers { ctrl: true, command: true, ..Default::default() };
        let z = |pressed| egui::Event::Key { key: Key::Z, physical_key: None, pressed, repeat: false, modifiers: ctrl };
        rig.frame(vec![egui::Event::ModifiersChanged(ctrl), z(true)]);
        rig.frame(vec![z(false), egui::Event::ModifiersChanged(egui::Modifiers::NONE)]);
        assert_eq!((rig.editor.base.width(), rig.editor.base.height()), (400, 300));
        assert_eq!(rig.editor.doc.items().len(), 1, "the arrow is editable again");
        let y = |pressed| egui::Event::Key { key: Key::Y, physical_key: None, pressed, repeat: false, modifiers: ctrl };
        rig.frame(vec![egui::Event::ModifiersChanged(ctrl), y(true)]);
        rig.frame(vec![y(false), egui::Event::ModifiersChanged(egui::Modifiers::NONE)]);
        assert_eq!((rig.editor.base.width(), rig.editor.base.height()), (300, 400), "redo turns it again");
    }

    #[test]
    fn the_tallest_scrolling_capture_still_opens() {
        let mut rig = rig!(Bitmap::filled(1000, 16_384, [255, 255, 255, 255]));
        rig.frame(vec![]);
        assert!(rig.editor.base_tex.is_some(), "a 16,384 px tall image must fit in one texture");
    }

    #[test]
    fn every_tool_icon_exists_and_keys_are_unique() {
        for t in TOOLS {
            assert!(crate::icons::exists(t.icon), "missing icon {}", t.icon);
            assert!(crate::icons::exists(themed(t.icon, false)), "missing light icon for {}", t.icon);
        }
        let mut keys: Vec<_> = TOOLS.iter().map(|t| t.letter).collect();
        keys.sort();
        keys.dedup();
        assert_eq!(keys.len(), TOOLS.len());
    }

    #[test]
    fn unmodified_export_is_the_original_pixels() {
        let mut base = white();
        base.set_pixel(7, 9, [1, 2, 3, 255]);
        let mut rig = rig!(base.clone());
        assert_eq!(rig.export(), base);
    }

    #[test]
    fn dragging_with_the_arrow_tool_draws_an_arrow() {
        let mut rig = rig!(white());
        rig.drag(screen(50.0, 150.0), screen(250.0, 150.0));
        let items = rig.editor.doc.items();
        assert_eq!(items.len(), 1);
        match &items[0].shape {
            Shape::Arrow { from, to } => {
                assert!((from.x - 50.0).abs() < 1.0 && (from.y - 150.0).abs() < 1.0, "from {from:?}");
                assert!((to.x - 250.0).abs() < 1.0 && (to.y - 150.0).abs() < 1.0, "to {to:?}");
            }
            other => panic!("expected an arrow, got {other:?}"),
        }
        let out = rig.export();
        assert_eq!((out.width(), out.height()), (400, 300));
        assert!(is_red(out.pixel(150, 150)), "shaft should be red, got {:?}", out.pixel(150, 150));
        assert!(is_red(out.pixel(240, 150)), "head should be red, got {:?}", out.pixel(240, 150));
        assert_eq!(out.pixel(150, 100), [255, 255, 255, 255], "away from the arrow nothing changes");
        rig.screenshot("editor-arrow.png");
    }

    #[test]
    fn tool_keys_switch_tools_and_shapes_export() {
        let mut rig = rig!(white());
        rig.key(Key::R);
        rig.drag(screen(40.0, 40.0), screen(140.0, 100.0));
        rig.key(Key::D);
        rig.drag(screen(200.0, 40.0), screen(300.0, 80.0));
        rig.key(Key::H);
        rig.drag(screen(40.0, 150.0), screen(200.0, 180.0));
        rig.key(Key::N);
        rig.click(screen(300.0, 200.0));
        rig.click(screen(340.0, 200.0));
        let kinds: Vec<&'static str> = rig
            .editor
            .doc
            .items()
            .iter()
            .map(|i| match i.shape {
                Shape::Rect { .. } => "rect",
                Shape::Redact { .. } => "redact",
                Shape::Highlight { .. } => "highlight",
                Shape::Step { .. } => "step",
                _ => "other",
            })
            .collect();
        assert_eq!(kinds, ["rect", "redact", "highlight", "step", "step"]);
        let numbers: Vec<u32> = rig.editor.doc.items().iter().filter_map(|i| if let Shape::Step { number, .. } = i.shape { Some(number) } else { None }).collect();
        assert_eq!(numbers, [1, 2]);

        let out = rig.export();
        assert!(is_red(out.pixel(40, 70)), "rectangle edge, got {:?}", out.pixel(40, 70));
        assert_eq!(out.pixel(90, 70), [255, 255, 255, 255], "rectangle is an outline");
        let redacted = out.pixel(250, 60);
        assert!(redacted[0] < 30 && redacted[1] < 30 && redacted[2] < 30, "redaction must be opaque dark, got {redacted:?}");
        let hl = out.pixel(120, 165);
        assert!(hl[0] < 120 && hl[1] > 150 && hl[2] > 200, "highlight over white should be yellow (BGRA), got {hl:?}");
        rig.screenshot("editor-shapes.png");
    }

    #[test]
    fn undo_and_redo_keys() {
        let mut rig = rig!(white());
        rig.drag(screen(50.0, 50.0), screen(150.0, 50.0));
        rig.drag(screen(50.0, 100.0), screen(150.0, 100.0));
        assert_eq!(rig.editor.doc.items().len(), 2);
        let ctrl = egui::Modifiers { ctrl: true, command: true, ..Default::default() };
        let z = |pressed| egui::Event::Key { key: Key::Z, physical_key: None, pressed, repeat: false, modifiers: ctrl };
        rig.frame(vec![egui::Event::ModifiersChanged(ctrl), z(true)]);
        rig.frame(vec![z(false), egui::Event::ModifiersChanged(egui::Modifiers::NONE)]);
        assert_eq!(rig.editor.doc.items().len(), 1);
    }

    #[test]
    fn a_stray_click_with_a_drawing_tool_adds_nothing() {
        let mut rig = rig!(white());
        rig.click(screen(100.0, 100.0));
        assert!(rig.editor.doc.items().is_empty());
        assert!(!rig.editor.doc.can_undo(), "a slip must not leave an undo step behind");
    }

    #[test]
    fn crop_changes_the_exported_size() {
        let mut rig = rig!(white());
        rig.key(Key::C);
        rig.drag(screen(100.0, 50.0), screen(300.0, 200.0));
        assert_eq!(rig.editor.doc.crop(), Some(Rect::new(100, 50, 200, 150)));
        let out = rig.export();
        assert_eq!((out.width(), out.height()), (200, 150));
    }

    #[test]
    fn enter_asks_to_copy_and_close() {
        let mut rig = rig!(white());
        rig.key(Key::Enter);
        assert_eq!(rig.editor.requests, vec![Request::Copy { close: true }]);
    }

    #[test]
    fn sensitive_text_is_suggested_and_redacted_on_click() {
        use lx_core::ocr::{OcrLine, OcrResult, OcrWord};
        let mut rig = rig!(white());
        let ctrl = egui::Modifiers { ctrl: true, command: true, ..Default::default() };
        let r = |pressed| egui::Event::Key { key: Key::R, physical_key: None, pressed, repeat: false, modifiers: ctrl };
        rig.frame(vec![egui::Event::ModifiersChanged(ctrl), r(true)]);
        rig.frame(vec![r(false), egui::Event::ModifiersChanged(egui::Modifiers::NONE)]);
        assert!(rig.editor.requests.contains(&Request::Recognize), "Ctrl+R must ask for text: {:?}", rig.editor.requests);
        rig.editor.requests.clear();

        let word = |text: &str, x: i32, y: i32, w: i32| OcrWord { text: text.into(), rect: Rect::new(x, y, w, 18) };
        let ocr = OcrResult {
            language: "en-US".into(),
            lines: vec![
                OcrLine { words: vec![word("Contact", 40, 60, 60), word("jane.doe@example.com", 110, 60, 170)] },
                OcrLine { words: vec![word("Card", 40, 120, 40), word("4111", 90, 120, 40), word("1111", 136, 120, 40), word("1111", 182, 120, 40), word("1111", 228, 120, 40)] },
                OcrLine { words: vec![word("Meeting", 40, 180, 60), word("at", 106, 180, 16), word("noon", 128, 180, 40)] },
            ],
        };
        rig.editor.set_text_result(Ok(ocr));
        rig.frame(vec![]);
        assert_eq!(rig.editor.findings.len(), 2, "an email and a card number, nothing else");
        rig.screenshot("editor-findings.png");

        // Clicking a suggestion redacts just that one.
        rig.click(screen(190.0, 69.0));
        assert_eq!(rig.editor.findings.len(), 1);
        let redactions: Vec<_> = rig.editor.doc.items().iter().filter(|i| matches!(i.shape, Shape::Redact { .. })).collect();
        assert_eq!(redactions.len(), 1);
        let out = rig.export();
        let px = out.pixel(190, 69);
        assert!(px[0] < 30 && px[1] < 30 && px[2] < 30, "the email must be covered, got {px:?}");
        assert_eq!(out.pixel(60, 69), [255, 255, 255, 255], "the word before it is untouched");
        assert_eq!(out.pixel(150, 129), [255, 255, 255, 255], "the card is not covered until asked");
    }
    #[test]
    fn blur_and_pixelate_hide_detail_in_export() {
        // Fine black/white stripes: any working blur or mosaic turns them grey.
        let mut base = Bitmap::new(400, 300);
        for y in 0..300 {
            for x in 0..400 {
                let v = if x % 2 == 0 { 0 } else { 255 };
                base.set_pixel(x, y, [v, v, v, 255]);
            }
        }
        let mut rig = rig!(base);
        rig.key(Key::B);
        rig.drag(screen(20.0, 20.0), screen(180.0, 120.0));
        rig.key(Key::X);
        rig.drag(screen(220.0, 20.0), screen(380.0, 120.0));
        let out = rig.export();
        for (x, y, what) in [(100, 70, "blur"), (300, 70, "pixelate")] {
            let v = out.pixel(x, y)[0];
            assert!((90..=165).contains(&v), "{what} should give mid grey, got {v}");
        }
        let untouched = out.pixel(100, 200)[0];
        assert!(untouched == 0 || untouched == 255, "outside the effects the stripes remain");
    }
}
