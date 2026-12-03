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
use lucide_icons::Icon;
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
    icon: Icon,
    name: &'static str,
    key: Key,
    letter: &'static str,
}

const TOOLS: &[ToolInfo] = &[
    ToolInfo { tool: Tool::Select, icon: Icon::MousePointer2, name: "Select and move", key: Key::V, letter: "V" },
    ToolInfo { tool: Tool::Arrow, icon: Icon::MoveUpRight, name: "Arrow", key: Key::A, letter: "A" },
    ToolInfo { tool: Tool::Line, icon: Icon::Minus, name: "Line", key: Key::L, letter: "L" },
    ToolInfo { tool: Tool::Rect, icon: Icon::Square, name: "Rectangle", key: Key::R, letter: "R" },
    ToolInfo { tool: Tool::Ellipse, icon: Icon::Circle, name: "Ellipse", key: Key::E, letter: "E" },
    ToolInfo { tool: Tool::Pen, icon: Icon::Pencil, name: "Pen", key: Key::P, letter: "P" },
    ToolInfo { tool: Tool::Highlight, icon: Icon::Highlighter, name: "Highlighter", key: Key::H, letter: "H" },
    ToolInfo { tool: Tool::Text, icon: Icon::Type, name: "Text", key: Key::T, letter: "T" },
    ToolInfo { tool: Tool::Step, icon: Icon::ListOrdered, name: "Step number", key: Key::N, letter: "N" },
    ToolInfo { tool: Tool::Blur, icon: Icon::Droplet, name: "Blur", key: Key::B, letter: "B" },
    ToolInfo { tool: Tool::Pixelate, icon: Icon::Grid3x3, name: "Pixelate", key: Key::X, letter: "X" },
    ToolInfo { tool: Tool::Redact, icon: Icon::EyeOff, name: "Redact (solid, cannot be undone by a viewer)", key: Key::D, letter: "D" },
    ToolInfo { tool: Tool::Crop, icon: Icon::Crop, name: "Crop", key: Key::C, letter: "C" },
];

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
        }
    }

    /// A good first window size (in physical pixels) for this image on a monitor of
    /// the given size and scale: the image at 100% if it fits, never tiny.
    pub fn preferred_window(&self, monitor_w: u32, monitor_h: u32, scale: f32) -> (u32, u32) {
        let chrome_w = (48.0 * scale) as u32;
        let chrome_h = ((46.0 + 32.0 + 48.0) * scale) as u32;
        let w = (self.base.width() + chrome_w).clamp((780.0 * scale) as u32, (monitor_w as f32 * 0.86) as u32);
        let h = (self.base.height() + chrome_h).clamp((480.0 * scale) as u32, (monitor_h as f32 * 0.84) as u32);
        (w, h)
    }

    fn sync_textures(&mut self, gpu: &mut Gpu) {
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
        let bar_h = 46.0;
        let status_h = 32.0;
        let bar = ERect::from_min_max(full.min, pos2(full.max.x, full.min.y + bar_h));
        let status = ERect::from_min_max(pos2(full.min.x, full.max.y - status_h), full.max);
        let canvas = ERect::from_min_max(pos2(full.min.x, bar.max.y), pos2(full.max.x, status.min.y));

        ui.painter().rect_filled(full, 0.0, p.bg0);
        self.keys(ui);
        self.canvas(ui, canvas, &p);
        // Bars are drawn after the canvas so zoomed content never covers them.
        ui.painter().rect_filled(bar, 0.0, p.bg1);
        ui.painter().hline(bar.x_range(), bar.max.y, Stroke::new(1.0, p.line));
        self.toolbar(ui, bar, &p);
        ui.painter().rect_filled(status, 0.0, p.bg1);
        ui.painter().hline(status.x_range(), status.min.y, Stroke::new(1.0, p.line));
        self.status(ui, status, &p);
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
            self.doc.undo();
            self.selected = None;
        }
        if redo {
            self.doc.redo();
            self.selected = None;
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

    fn icon_button(&self, ui: &mut egui::Ui, rect: ERect, icon: Icon, tip: &str, active: bool, enabled: bool, p: &Palette) -> bool {
        let resp = ui.interact(rect, ui.scope_id().with(("ib", rect.min.x as i32, rect.min.y as i32)), if enabled { Sense::click() } else { Sense::hover() });
        let bg = if active {
            Some(p.bg3)
        } else if resp.hovered() && enabled {
            Some(p.bg2)
        } else {
            None
        };
        if let Some(bg) = bg {
            ui.painter().rect_filled(rect, CornerRadius::same(theme::RADIUS), bg);
        }
        if active {
            // A short accent underline marks the current tool.
            let y = rect.max.y - 2.0;
            ui.painter().line_segment([pos2(rect.center().x - 6.0, y), pos2(rect.center().x + 6.0, y)], Stroke::new(2.0, p.accent_ink));
        }
        let ink = if !enabled { p.faint } else if active { p.text } else { p.dim };
        ui.painter().text(rect.center(), Align2::CENTER_CENTER, theme::icon(icon), theme::ui(16.0), ink);
        let clicked = resp.clicked();
        resp.on_hover_text(tip);
        clicked
    }

    fn divider(ui: &egui::Ui, x: f32, bar: ERect, p: &Palette) {
        ui.painter().vline(x, (bar.min.y + 11.0)..=(bar.max.y - 11.0), Stroke::new(1.0, p.line));
    }

    /// Top bar: tools on the left, history and the two ways out on the right.
    fn toolbar(&mut self, ui: &mut egui::Ui, bar: ERect, p: &Palette) {
        let size = 32.0;
        let y = bar.center().y - size / 2.0;
        let mut x = bar.min.x + 8.0;
        let mut pick = None;
        for t in TOOLS {
            let r = ERect::from_min_size(pos2(x, y), vec2(size, size));
            if self.icon_button(ui, r, t.icon, &format!("{}   {}", t.name, t.letter), self.tool == t.tool, true, p) {
                pick = Some(t.tool);
            }
            x += size + 2.0;
            if matches!(t.tool, Tool::Select | Tool::Step | Tool::Redact) {
                x += 4.0;
                Self::divider(ui, x, bar, p);
                x += 6.0;
            }
        }
        if let Some(t) = pick {
            self.set_tool(t);
        }

        let mut rx = bar.max.x - 8.0;
        let copy_w = 86.0;
        let copy = ERect::from_min_size(pos2(rx - copy_w, y), vec2(copy_w, size));
        let resp = ui.interact(copy, ui.scope_id().with("copy"), Sense::click());
        ui.painter().rect_filled(copy, CornerRadius::same(theme::RADIUS), if resp.hovered() { p.accent.gamma_multiply(0.92) } else { p.accent });
        ui.painter().text(pos2(copy.min.x + 12.0, copy.center().y), Align2::LEFT_CENTER, theme::icon(Icon::Copy), theme::ui(15.0), p.on_accent);
        ui.painter().text(pos2(copy.min.x + 34.0, copy.center().y), Align2::LEFT_CENTER, "Copy", theme::semibold(13.0), p.on_accent);
        if resp.clicked() {
            self.requests.push(Request::Copy { close: true });
        }
        resp.on_hover_text("Copy and close   Enter\nCopy and keep editing   Ctrl+C");
        rx -= copy_w + 6.0;
        let save = ERect::from_min_size(pos2(rx - size, y), vec2(size, size));
        if self.icon_button(ui, save, Icon::Save, "Save   Ctrl+S", false, true, p) {
            self.requests.push(Request::Save);
        }
        rx -= size + 7.0;
        Self::divider(ui, rx, bar, p);
        rx -= 7.0;
        let pin = ERect::from_min_size(pos2(rx - size, y), vec2(size, size));
        if self.icon_button(ui, pin, Icon::Pin, "Pin to screen", false, true, p) {
            self.requests.push(Request::Pin);
        }
        rx -= size + 2.0;
        let shield = ERect::from_min_size(pos2(rx - size, y), vec2(size, size));
        if self.icon_button(ui, shield, Icon::ShieldCheck, "Find sensitive information   Ctrl+R", !self.findings.is_empty(), true, p) {
            self.ask_text(TextPurpose::FindSensitive);
        }
        rx -= size + 2.0;
        let scan = ERect::from_min_size(pos2(rx - size, y), vec2(size, size));
        if self.icon_button(ui, scan, Icon::ScanText, "Copy the text in this image   Ctrl+T", false, true, p) {
            self.ask_text(TextPurpose::Copy);
        }
        rx -= size + 7.0;
        Self::divider(ui, rx, bar, p);
        rx -= 7.0;
        let redo = ERect::from_min_size(pos2(rx - size, y), vec2(size, size));
        if self.icon_button(ui, redo, Icon::Redo2, "Redo   Ctrl+Y", false, self.doc.can_redo(), p) {
            self.doc.redo();
            self.selected = None;
        }
        rx -= size + 2.0;
        let undo = ERect::from_min_size(pos2(rx - size, y), vec2(size, size));
        if self.icon_button(ui, undo, Icon::Undo2, "Undo   Ctrl+Z", false, self.doc.can_undo(), p) {
            self.doc.undo();
            self.selected = None;
        }
    }

    /// Bottom bar: colour and thickness for the current tool or selection, a hint for
    /// the current tool, then image size and zoom.
    fn status(&mut self, ui: &mut egui::Ui, bar: ERect, p: &Palette) {
        let y = bar.center().y;
        let mut x = bar.min.x + 12.0;

        let mut color = None;
        for (n, c) in COLORS.iter().enumerate() {
            let centre = pos2(x + 7.0, y);
            let r = ERect::from_center_size(centre, vec2(20.0, bar.height() - 6.0));
            let resp = ui.interact(r, ui.scope_id().with(("col", n)), Sense::click());
            if self.style.rgb == *c {
                ui.painter().circle_stroke(centre, 9.0, Stroke::new(1.5, p.text));
            }
            ui.painter().circle_filled(centre, 6.0, rgb(*c));
            if luminance(*c) < 0.12 || luminance(*c) > 0.9 {
                // Near-black and white need an outline to be visible on the bar.
                ui.painter().circle_stroke(centre, 6.0, Stroke::new(1.0, p.line_strong));
            }
            if resp.clicked() {
                color = Some(*c);
            }
            resp.on_hover_text(format!("Colour   {}", n + 1));
            x += 21.0;
        }
        if let Some(c) = color {
            self.apply_style(|s| s.rgb = c);
        }
        x += 5.0;
        Self::divider(ui, x, bar.expand2(vec2(0.0, 3.0)), p);
        x += 7.0;

        let mut width = None;
        for (n, w) in WIDTHS.iter().enumerate() {
            let r = ERect::from_min_size(pos2(x, bar.min.y + 4.0), vec2(24.0, bar.height() - 8.0));
            let resp = ui.interact(r, ui.scope_id().with(("wd", n)), Sense::click());
            let on = (self.style.width - w).abs() < 0.5;
            if on {
                ui.painter().rect_filled(r, CornerRadius::same(5), p.bg3);
            } else if resp.hovered() {
                ui.painter().rect_filled(r, CornerRadius::same(5), p.bg2);
            }
            ui.painter().circle_filled(r.center(), 1.5 + *w * 0.6, if on { p.text } else { p.dim });
            if resp.clicked() {
                width = Some(*w);
            }
            resp.on_hover_text("Thickness   [  ]");
            x += 26.0;
        }
        if let Some(w) = width {
            self.apply_style(|s| {
                s.width = w;
                s.size = 14.0 + w * 2.0;
            });
        }
        let left_end = x + 10.0;

        let out = self.doc.output_rect();
        let right = format!("{} × {}    {:.0}%", out.w, out.h, self.zoom * 100.0);
        let rg = ui.painter().layout_no_wrap(right, theme::mono(11.5), p.dim);
        let right_start = bar.max.x - 12.0 - rg.size().x;
        ui.painter().galley(pos2(right_start, y - rg.size().y / 2.0), rg, p.dim);

        let notice = self.notice.clone();
        let hint = match self.tool {
            _ if notice.is_some() => notice.as_deref().unwrap_or_default(),
            _ if self.text.is_some() => "Type, then click away or press Esc",
            Tool::Select => "Click to select · drag to move · Delete removes",
            Tool::Text => "Click where the text should start",
            Tool::Step => "Click to place the next number",
            Tool::Crop => "Drag the area to keep",
            Tool::Redact => "Drag over what must not be readable",
            _ => "Drag to draw · Enter copies and closes",
        };
        // The hint is the first thing to go when the window is narrow.
        let hg = ui.painter().layout_no_wrap(hint.to_string(), theme::ui(11.5), p.faint);
        if hg.size().x + 24.0 <= right_start - left_end {
            let hx = (bar.center().x - hg.size().x / 2.0).clamp(left_end + 12.0, right_start - 12.0 - hg.size().x);
            ui.painter().galley(pos2(hx, y - hg.size().y / 2.0), hg, p.faint);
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
    /// the canvas is the area between the 46-point toolbar and the 32-point status bar.
    fn screen(x: f32, y: f32) -> Pos2 {
        pos2(200.0 + x, 46.0 + (522.0 - 300.0) / 2.0 + y)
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
