//! Annotations in region capture (ShareX's RegionCaptureWindow with EnableAnnotations): the
//! toolbar at the top of the monitor under the pointer, and drawing on the frozen screen with
//! the image editor's tools. The shapes are kept in desktop pixels and drawn into the capture
//! when it completes. Spec: docs/port/region-capture-spec.md sections 3.9 and 5.

use super::*;
use crate::editor::Tool;
use egui::Vec2;
use lx_core::annotate::{self, Document, Pt, Shape};

/// A region capture toolbar item (RegionCaptureToolbar's defaults; Ellipse and Freehand region
/// are hidden by default, as in ShareX).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Item {
    RegionRectangle,
    Select,
    Rectangle,
    Ellipse,
    Line,
    Arrow,
    Freehand,
    Text,
    SpeechBalloon,
    Step,
    Image,
    Clone,
    Emoji,
    Cursor,
    Highlight,
    SmartEraser,
    Blur,
    Pixelate,
    Magnify,
    Spotlight,
}

struct Info {
    item: Item,
    name: &'static str,
    icon: &'static str,
    keys: &'static [egui::Key],
    key_names: &'static str,
    group: bool,
    tool: Option<Tool>,
}

use egui::Key as K;
const ITEMS: &[Info] = &[
    Info { item: Item::RegionRectangle, name: "Rectangle region", icon: "image-editor.region", keys: &[K::Tab, K::Num0], key_names: "Tab, NumPad0", group: false, tool: None },
    Info { item: Item::Select, name: "Select", icon: "image-editor.select", keys: &[K::V], key_names: "V", group: true, tool: Some(Tool::Select) },
    Info { item: Item::Rectangle, name: "Rectangle", icon: "image-editor.rectangle", keys: &[K::R, K::Num1], key_names: "R, NumPad1", group: false, tool: Some(Tool::Rect) },
    Info { item: Item::Ellipse, name: "Ellipse", icon: "image-editor.ellipse", keys: &[K::E, K::Num2], key_names: "E, NumPad2", group: false, tool: Some(Tool::Ellipse) },
    Info { item: Item::Line, name: "Line", icon: "image-editor.line", keys: &[K::L, K::Num4], key_names: "L, NumPad4", group: false, tool: Some(Tool::Line) },
    Info { item: Item::Arrow, name: "Arrow", icon: "image-editor.arrow", keys: &[K::A, K::Num5], key_names: "A, NumPad5", group: false, tool: Some(Tool::Arrow) },
    Info { item: Item::Freehand, name: "Freehand", icon: "image-editor.freehand", keys: &[K::F, K::Num3], key_names: "F, NumPad3", group: false, tool: Some(Tool::Pen) },
    Info { item: Item::Text, name: "Text", icon: "image-editor.text", keys: &[K::T, K::Num6], key_names: "T, NumPad6", group: false, tool: None },
    Info { item: Item::SpeechBalloon, name: "Speech Balloon", icon: "image-editor.speech-balloon", keys: &[K::O], key_names: "O", group: false, tool: None },
    Info { item: Item::Step, name: "Step", icon: "image-editor.step", keys: &[K::N, K::Num7], key_names: "N, NumPad7", group: false, tool: Some(Tool::Step) },
    Info { item: Item::Image, name: "Image", icon: "image-editor.image", keys: &[K::I], key_names: "I", group: false, tool: None },
    Info { item: Item::Clone, name: "Clone", icon: "image-editor.clone", keys: &[K::D], key_names: "D", group: false, tool: None },
    Info { item: Item::Emoji, name: "Emoji", icon: "image-editor.emoji", keys: &[K::J], key_names: "J", group: false, tool: None },
    Info { item: Item::Cursor, name: "Cursor", icon: "image-editor.cursor", keys: &[K::K], key_names: "K", group: false, tool: None },
    Info { item: Item::Highlight, name: "Highlight", icon: "image-editor.highlight", keys: &[K::H], key_names: "H", group: false, tool: None },
    Info { item: Item::SmartEraser, name: "Smart Eraser", icon: "image-editor.smart-eraser", keys: &[K::W], key_names: "W", group: false, tool: None },
    Info { item: Item::Blur, name: "Blur", icon: "image-editor.blur", keys: &[K::B, K::Num8], key_names: "B, NumPad8", group: false, tool: None },
    Info { item: Item::Pixelate, name: "Pixelate", icon: "image-editor.pixelate", keys: &[K::P, K::Num9], key_names: "P, NumPad9", group: false, tool: None },
    Info { item: Item::Magnify, name: "Magnify", icon: "image-editor.magnify", keys: &[K::M], key_names: "M", group: false, tool: None },
    Info { item: Item::Spotlight, name: "Spotlight", icon: "image-editor.spotlight", keys: &[K::S], key_names: "S", group: false, tool: None },
];

const BTN: f32 = 40.0;
const GAP: f32 = 4.0;
const PAD: f32 = 4.0;

/// The toolbar's size in points: handle, items, the one group separator.
fn bar_size() -> Vec2 {
    let n = ITEMS.len() as f32;
    let seps = ITEMS.iter().filter(|i| i.group).count() as f32;
    vec2(PAD + 14.0 + GAP + n * BTN + (n - 1.0) * GAP + seps * (1.0 + GAP) + PAD + 2.0, BTN + 2.0 * PAD + 2.0)
}

/// A shape being drawn or moved.
#[derive(Clone, Copy, Debug)]
enum Drag {
    Create { id: u64, start: Pt },
    Move { id: u64, last: Pt },
}

/// Annotations of one region capture.
pub struct Annot {
    /// Annotations are offered (Capture region only, unless disabled in the settings).
    pub enabled: bool,
    /// The annotation tool in use; None is the region tool.
    pub tool: Option<Tool>,
    last_tool: Tool,
    /// ImageEditorOptions, for each tool's style.
    pub options: serde_json::Value,
    /// The shapes, in desktop pixels.
    pub doc: Document,
    drag: Option<Drag>,
    selected: Option<u64>,
    /// The toolbar's top centre in desktop pixels, and whether it still follows the pointer
    /// to other monitors (until the first press or key).
    anchor: Option<Point>,
    following: bool,
    /// Ctrl+H hid the toolbar.
    pub hidden: bool,
    /// A drag of the toolbar's handle: where it started and the anchor then.
    bar_drag: Option<(Point, Point)>,
}

impl Default for Annot {
    fn default() -> Self {
        Self { enabled: false, tool: None, last_tool: Tool::Rect, options: serde_json::Value::Null, doc: Document::new(1, 1), drag: None, selected: None, anchor: None, following: true, hidden: false, bar_drag: None }
    }
}

impl Annot {
    pub fn has_shapes(&self) -> bool {
        !self.doc.items().is_empty()
    }

    fn pick(&self, p: Pt, tool: Tool) -> Option<u64> {
        let none = |_: &annotate::Item| None;
        match tool {
            Tool::Select => self.doc.hit(p, 10.0, &none),
            Tool::Pen => None,
            t => self.doc.hit_where(p, 10.0, &none, |i| tool_of(&i.shape) == t),
        }
    }
}

fn tool_of(s: &Shape) -> Tool {
    match s {
        Shape::Arrow { .. } => Tool::Arrow,
        Shape::Line { .. } => Tool::Line,
        Shape::Rect { .. } => Tool::Rect,
        Shape::Ellipse { .. } => Tool::Ellipse,
        Shape::Pen { .. } => Tool::Pen,
        Shape::Text { .. } => Tool::Text,
        Shape::Step { .. } => Tool::Step,
        Shape::Highlight { .. } => Tool::Highlight,
        Shape::Blur { .. } => Tool::Blur,
        Shape::Pixelate { .. } => Tool::Pixelate,
        Shape::Redact { .. } => Tool::Redact,
    }
}

impl Session {
    /// The annotation tool is active (not the region tool).
    pub fn annotating(&self) -> bool {
        self.annot.enabled && self.annot.tool.is_some()
    }

    /// Region tool <-> the last annotation tool (SwapToolType, the middle button).
    pub(super) fn swap_tool(&mut self) {
        if !self.annot.enabled {
            return;
        }
        let next = match self.annot.tool {
            Some(_) => None,
            None => Some(self.annot.last_tool),
        };
        self.set_tool(next);
    }

    fn set_tool(&mut self, tool: Option<Tool>) {
        self.annot.tool = tool;
        self.annot.drag = None;
        if let Some(t) = tool {
            self.annot.last_tool = t;
            // Leaving the region tool: the area being drawn goes, the hover too.
            if matches!(self.interaction, Interaction::Creating | Interaction::PendingHover) {
                self.interaction = Interaction::None;
                self.set_selection(None);
            }
        } else {
            self.annot.selected = None;
        }
        self.update_hover();
        self.revision += 1;
    }

    /// Where the toolbar sits: the top centre of the monitor under the pointer (or where it was
    /// dragged to).
    fn bar_anchor(&mut self) -> Point {
        if self.annot.following || self.annot.anchor.is_none() {
            if let Some(m) = self.monitor_at(self.cursor).map(|m| m.rect) {
                let a = Point::new(m.x + m.w / 2, m.y);
                if self.annot.anchor != Some(a) {
                    self.annot.anchor = Some(a);
                    self.revision += 1;
                }
            }
        }
        self.annot.anchor.unwrap_or(self.cursor)
    }

    fn annot_press(&mut self) {
        self.annot.following = false;
        let Some(tool) = self.annot.tool else { return };
        let p = Pt::new(self.cursor.x as f32, self.cursor.y as f32);
        if let Some(id) = self.annot.pick(p, tool).filter(|_| !(self.ctrl && tool != Tool::Select)) {
            self.annot.selected = Some(id);
            self.annot.doc.checkpoint();
            self.annot.drag = Some(Drag::Move { id, last: p });
            return;
        }
        self.annot.selected = None;
        let style = crate::editor::tool_style(&self.annot.options, tool);
        let shape = match tool {
            Tool::Rect => Shape::Rect { a: p, b: p },
            Tool::Ellipse => Shape::Ellipse { a: p, b: p },
            Tool::Line => Shape::Line { from: p, to: p },
            Tool::Arrow => Shape::Arrow { from: p, to: p },
            Tool::Pen => Shape::Pen { points: vec![p] },
            Tool::Step => {
                self.annot.doc.checkpoint();
                let number = self.annot.doc.next_step();
                let id = self.annot.doc.add(Shape::Step { at: p, number }, style);
                self.annot.selected = Some(id);
                self.annot.drag = Some(Drag::Move { id, last: p });
                self.revision += 1;
                return;
            }
            _ => return,
        };
        self.annot.doc.checkpoint();
        let id = self.annot.doc.add(shape, style);
        self.annot.drag = Some(Drag::Create { id, start: p });
        self.revision += 1;
    }

    fn annot_move(&mut self) {
        let p = Pt::new(self.cursor.x as f32, self.cursor.y as f32);
        let shift = self.shift;
        match self.annot.drag {
            Some(Drag::Create { id, start: a }) => {
                self.annot.doc.edit(id, |item| match &mut item.shape {
                    Shape::Pen { points } => {
                        if points.last().is_none_or(|l| l.dist(p) >= 0.5) {
                            points.push(p);
                        }
                    }
                    Shape::Arrow { .. } | Shape::Line { .. } if shift => {
                        let (dx, dy) = (p.x - a.x, p.y - a.y);
                        let len = (dx * dx + dy * dy).sqrt();
                        let angle = (dy.atan2(dx) / std::f32::consts::FRAC_PI_4).round() * std::f32::consts::FRAC_PI_4;
                        item.shape.set_ends(a, Pt::new(a.x + len * angle.cos(), a.y + len * angle.sin()));
                    }
                    shape if shift => {
                        let (dx, dy) = (p.x - a.x, p.y - a.y);
                        let side = dx.abs().max(dy.abs());
                        shape.set_ends(a, Pt::new(a.x + side * dx.signum(), a.y + side * dy.signum()));
                    }
                    shape => shape.set_ends(a, p),
                });
                self.revision += 1;
            }
            Some(Drag::Move { id, last }) => {
                let (dx, dy) = (p.x - last.x, p.y - last.y);
                if dx != 0.0 || dy != 0.0 {
                    self.annot.doc.edit(id, |i| i.shape.translate(dx, dy));
                    self.annot.drag = Some(Drag::Move { id, last: p });
                    self.revision += 1;
                }
            }
            None => {}
        }
    }

    fn annot_release(&mut self) {
        if let Some(Drag::Create { id, .. }) = self.annot.drag.take() {
            // Under 5 px both ways is not a shape (freehand keeps even a dot).
            let tiny = self.annot.doc.get(id).is_some_and(|i| match &i.shape {
                Shape::Pen { .. } => false,
                s => s.ends().is_some_and(|(a, b)| (a.x - b.x).abs() < 5.0 && (a.y - b.y).abs() < 5.0),
            });
            if tiny {
                self.annot.doc.remove(id);
                self.annot.doc.undo();
            } else if self.annot.tool != Some(Tool::Pen) {
                self.annot.selected = Some(id);
            }
            self.revision += 1;
        }
    }

    /// The right button in the annotation tool: Remove shape (or cancel) deletes the shape under
    /// the pointer, of the active tool (any with Select); other actions as in region capture.
    fn annot_right(&mut self) {
        if let Some(Drag::Create { id, .. }) = self.annot.drag.take() {
            self.annot.doc.remove(id);
            self.annot.doc.undo();
            self.revision += 1;
            return;
        }
        let p = Pt::new(self.cursor.x as f32, self.cursor.y as f32);
        let tool = self.annot.tool.unwrap_or(Tool::Select);
        match self.opts.right {
            RegionAction::RemoveShapeCancelCapture | RegionAction::RemoveShape => {
                if let Some(id) = self.annot.pick(p, if tool == Tool::Pen { Tool::Select } else { tool }) {
                    self.annot.doc.checkpoint();
                    self.annot.doc.remove(id);
                    self.annot.selected = None;
                    self.revision += 1;
                } else if self.opts.right == RegionAction::RemoveShapeCancelCapture {
                    self.outcome = Some(Outcome::Cancelled);
                }
            }
            other => self.run(other),
        }
    }
}

/// What the toolbar did this frame.
pub(super) struct BarInput {
    /// The pointer is over the toolbar (presses there are its own).
    pub over: bool,
}

/// The toolbar (on the monitor that holds its anchor) and the annotation keys. Runs before the
/// region tool sees the pointer.
pub(super) fn toolbar(ui: &mut egui::Ui, s: &mut Session, monitor: &MonitorInfo, ppp: f32) -> BarInput {
    if !s.annot.enabled {
        return BarInput { over: false };
    }
    // Keys: Ctrl+H hides the toolbar; the tool hotkeys switch tools; Tab the region tool.
    let (hide, key_tool, any_key) = ui.input(|i| {
        let mut tool: Option<Option<Tool>> = None;
        if !i.modifiers.ctrl && !i.modifiers.alt && !i.modifiers.shift {
            for it in ITEMS {
                if it.keys.iter().any(|k| i.key_pressed(*k)) {
                    if it.item == Item::RegionRectangle {
                        tool = Some(None);
                    } else if let Some(t) = it.tool {
                        tool = Some(Some(t));
                    }
                }
            }
        }
        let any = i.events.iter().any(|e| matches!(e, egui::Event::Key { pressed: true, key, .. } if !matches!(key, K::Escape)));
        (i.modifiers.ctrl && i.key_pressed(K::H), tool, any)
    });
    if any_key {
        s.annot.following = false;
    }
    if hide {
        s.annot.hidden = !s.annot.hidden;
        s.revision += 1;
    }
    if let Some(t) = key_tool {
        if t != s.annot.tool {
            s.set_tool(t);
        }
    }
    if s.annot.hidden {
        return BarInput { over: false };
    }
    let anchor = s.bar_anchor();
    let origin = monitor.rect;
    if !origin.contains(Point::new(anchor.x, anchor.y.max(origin.y))) {
        return BarInput { over: false };
    }
    let full = ui.max_rect();
    let size = bar_size();
    let top_centre = pos2((anchor.x - origin.x) as f32 / ppp, (anchor.y - origin.y) as f32 / ppp);
    let left = (top_centre.x - size.x / 2.0).clamp(full.min.x, (full.max.x - size.x).max(full.min.x));
    let top = top_centre.y.clamp(full.min.y, (full.max.y - size.y).max(full.min.y));
    let bar = ERect::from_min_size(pos2(left, top), size);
    let sx = crate::sx::Sx::of(s.dark);
    let painter = ui.painter().clone();
    let docked = top <= full.min.y + 0.5;
    let radius = if docked { CornerRadius { nw: 0, ne: 0, sw: 4, se: 4 } } else { CornerRadius::same(4) };
    painter.rect_filled(bar, radius, sx.bg_toolbar);
    painter.rect_stroke(bar, radius, Stroke::new(1.0, sx.border), StrokeKind::Inside);
    let over = ui.input(|i| i.pointer.hover_pos()).is_some_and(|p| bar.contains(p)) || s.annot.bar_drag.is_some();
    let mut x = bar.min.x + 1.0 + PAD;
    let y = bar.min.y + 1.0 + PAD;
    // The drag handle: 8 squares of 2 x 2.
    let handle = ERect::from_min_size(pos2(x, y), vec2(14.0, BTN));
    let hr = ui.interact(handle, ui.scope_id().with("rc-bar-handle"), egui::Sense::click_and_drag()).on_hover_text("Drag to move the toolbar, double-click to reset its position");
    let grip = if hr.hovered() || hr.dragged() { sx.text } else { sx.text_secondary };
    let g0 = handle.center() - vec2(3.0, 7.0);
    for gx in [0.0, 4.0] {
        for gy in [0.0, 4.0, 8.0, 12.0] {
            painter.rect_filled(ERect::from_min_size(g0 + vec2(gx, gy), vec2(2.0, 2.0)), 0.0, grip);
        }
    }
    if hr.double_clicked() {
        s.annot.anchor = None;
        s.annot.following = true;
    } else if hr.drag_started() {
        s.annot.following = false;
        s.annot.bar_drag = Some((s.cursor, anchor));
    } else if hr.dragged() {
        if let Some((from, start)) = s.annot.bar_drag {
            s.annot.anchor = Some(Point::new(start.x + s.cursor.x - from.x, start.y + s.cursor.y - from.y));
            s.revision += 1;
        }
    } else if hr.drag_stopped() {
        s.annot.bar_drag = None;
    }
    x += 14.0 + GAP;
    let mut chosen: Option<Option<Tool>> = None;
    for (n, it) in ITEMS.iter().enumerate() {
        if it.group {
            painter.vline(x, (bar.min.y + PAD + 1.0)..=(bar.max.y - PAD - 1.0), Stroke::new(1.0, sx.separator));
            x += 1.0 + GAP;
        }
        let r = ERect::from_min_size(pos2(x, y), vec2(BTN, BTN));
        x += BTN + GAP;
        let live = it.item == Item::RegionRectangle || it.tool.is_some();
        let active = match it.item {
            Item::RegionRectangle => s.annot.tool.is_none(),
            _ => it.tool.is_some() && it.tool == s.annot.tool,
        };
        let resp = crate::editor::tool_button(ui, &sx, r, ui.scope_id().with(("rc-bar", n)), active, live);
        let ink = if active { sx.on_accent } else if live { sx.text } else { sx.text.gamma_multiply(0.4) };
        crate::icons::modern(&painter, it.icon, r, 20.0, ink);
        let tip = if !live { format!("{}\nNot in LawyerX yet", it.name) } else { format!("{} ({})", it.name, it.key_names) };
        let clicked = resp.clicked();
        resp.on_hover_text(tip);
        if clicked {
            chosen = Some(if it.item == Item::RegionRectangle { None } else { it.tool });
        }
    }
    if let Some(t) = chosen {
        s.annot.following = false;
        s.set_tool(t);
    }
    BarInput { over }
}

/// The pointer in the annotation tool (instead of the region tool's press and release).
pub(super) fn pointer(s: &mut Session, down: bool, up: bool, right_down: bool) {
    if down {
        s.annot_press();
    }
    if s.annot.drag.is_some() {
        s.annot_move();
    }
    if up {
        s.annot_release();
    }
    if right_down {
        s.annot_right();
    }
}

/// Draws the annotations over the frozen frame of one monitor.
pub(super) fn paint(painter: &egui::Painter, s: &Session, origin: Rect, ppp: f32) {
    if !s.annot.has_shapes() {
        return;
    }
    let xf = crate::editor::Xf { origin: pos2(-origin.x as f32 / ppp, -origin.y as f32 / ppp), scale: 1.0 / ppp };
    for item in s.annot.doc.items() {
        crate::editor::paint_item(painter, item, &xf, None);
    }
    if let Some(item) = s.annot.selected.and_then(|id| s.annot.doc.get(id)) {
        if s.annotating() {
            crate::editor::outline(painter, item, &xf, None);
        }
    }
}

/// The annotation shapes to draw into a capture of `area`, moved into its pixels.
pub fn shapes_in(annot: &Annot, area: Rect) -> Vec<(Shape, annotate::Style)> {
    annot
        .doc
        .items()
        .iter()
        .map(|i| {
            let mut shape = i.shape.clone();
            shape.translate(-area.x as f32, -area.y as f32);
            (shape, i.style)
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_toolbar_is_sharex_size_and_its_icons_exist() {
        let s = bar_size();
        assert_eq!((s.x, s.y), (909.0, 50.0), "region capture spec 5.3: 909 x 50");
        for it in ITEMS {
            assert!(crate::icons::modern_exists(it.icon), "missing {}", it.icon);
        }
    }
}
