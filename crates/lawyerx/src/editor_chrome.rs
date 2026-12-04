//! The image editor's chrome as ShareX 22.5 draws it (EditorView, AnnotationToolbar,
//! EditorBuiltInToolbars): the top toolbar with the File menu and the tools, the tool options
//! row joined under it, the bottom toolbar with zoom, Continue/Cancel and the outputs, the
//! canvas menu, the keys and the notification toast. Spec: docs/port/image-editor-spec.md
//! sections 1.3-1.9 and 1.12. Tools LawyerX does not have yet are shown greyed in place.

use super::*;
use crate::menus::{self, Entry, Popup};
use crate::sx::Sx;

/// A top toolbar item (ToolbarCustomizationItemViewModel's 25 defaults, then LawyerX's own).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Item {
    File,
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
    Crop,
    CutOut,
    CanvasSize,
    Background,
    ImageEffects,
    /// LawyerX: a solid cover that cannot be undone by whoever receives the image.
    Redact,
}

pub(super) struct ItemInfo {
    pub item: Item,
    pub name: &'static str,
    pub icon: &'static str,
    /// ShareX's default hotkeys; digits stand for the number pad keys (egui cannot tell them
    /// apart). The ones in use are Customize toolbar's (`tbcustom`).
    #[cfg(test)]
    pub keys: &'static [Key],
    pub tool: Option<Tool>,
}

#[allow(unused_variables)]
const fn info(item: Item, name: &'static str, icon: &'static str, keys: &'static [Key], key_names: &'static str, group: bool, tool: Option<Tool>) -> ItemInfo {
    #[cfg(test)]
    return ItemInfo { item, name, icon, keys, tool };
    #[cfg(not(test))]
    ItemInfo { item, name, icon, tool }
}

pub(super) const ITEMS: &[ItemInfo] = &[
    info(Item::File, "File", "file", &[], "", false, None),
    info(Item::Select, "Select", "image-editor.select", &[Key::V], "V", true, Some(Tool::Select)),
    info(Item::Rectangle, "Rectangle", "image-editor.rectangle", &[Key::R, Key::Num1], "R, NumPad1", false, Some(Tool::Rect)),
    info(Item::Ellipse, "Ellipse", "image-editor.ellipse", &[Key::E, Key::Num2], "E, NumPad2", false, Some(Tool::Ellipse)),
    info(Item::Line, "Line", "image-editor.line", &[Key::L, Key::Num4], "L, NumPad4", false, Some(Tool::Line)),
    info(Item::Arrow, "Arrow", "image-editor.arrow", &[Key::A, Key::Num5], "A, NumPad5", false, Some(Tool::Arrow)),
    info(Item::Freehand, "Freehand", "image-editor.freehand", &[Key::F, Key::Num3], "F, NumPad3", false, Some(Tool::Pen)),
    info(Item::Text, "Text", "image-editor.text", &[Key::T, Key::Num6], "T, NumPad6", false, Some(Tool::Text)),
    info(Item::SpeechBalloon, "Speech Balloon", "image-editor.speech-balloon", &[Key::O], "O", false, Some(Tool::Balloon)),
    info(Item::Step, "Step", "image-editor.step", &[Key::N, Key::Num7], "N, NumPad7", false, Some(Tool::Step)),
    info(Item::Image, "Image", "image-editor.image", &[Key::I], "I", false, None),
    info(Item::Clone, "Clone", "image-editor.clone", &[Key::D], "D", false, Some(Tool::Clone)),
    info(Item::Emoji, "Emoji", "image-editor.emoji", &[Key::J], "J", false, None),
    info(Item::Cursor, "Cursor", "image-editor.cursor", &[Key::K], "K", false, Some(Tool::Cursor)),
    info(Item::Highlight, "Highlight", "image-editor.highlight", &[Key::H], "H", false, Some(Tool::Highlight)),
    info(Item::SmartEraser, "Smart Eraser", "image-editor.smart-eraser", &[Key::W], "W", false, Some(Tool::SmartEraser)),
    info(Item::Blur, "Blur", "image-editor.blur", &[Key::B, Key::Num8], "B, NumPad8", false, Some(Tool::Blur)),
    info(Item::Pixelate, "Pixelate", "image-editor.pixelate", &[Key::P, Key::Num9], "P, NumPad9", false, Some(Tool::Pixelate)),
    info(Item::Magnify, "Magnify", "image-editor.magnify", &[Key::M], "M", false, Some(Tool::Magnify)),
    info(Item::Spotlight, "Spotlight", "image-editor.spotlight", &[Key::S], "S", false, Some(Tool::Spotlight)),
    info(Item::Crop, "Crop", "image-editor.crop", &[Key::C], "C", true, Some(Tool::Crop)),
    info(Item::CutOut, "Cut Out", "image-editor.cut-out", &[Key::U], "U", false, Some(Tool::CutOut)),
    info(Item::CanvasSize, "Canvas size", "expand", &[Key::X], "X", false, None),
    info(Item::Background, "Background", "wallpaper", &[], "", false, None),
    info(Item::ImageEffects, "Image Effects", "sparkles", &[], "", false, None),
    info(Item::Redact, "Redact (LawyerX: a solid cover)", "image-editor.smart-eraser", &[], "", true, Some(Tool::Redact)),
];

/// The item of a Customize toolbar id.
pub(super) fn item_of(id: &str) -> Option<&'static ItemInfo> {
    let item = match id {
        "File" => Item::File,
        "Select" => Item::Select,
        "Rectangle" => Item::Rectangle,
        "Ellipse" => Item::Ellipse,
        "Line" => Item::Line,
        "Arrow" => Item::Arrow,
        "Freehand" => Item::Freehand,
        "Text" => Item::Text,
        "SpeechBalloon" => Item::SpeechBalloon,
        "Step" => Item::Step,
        "Image" => Item::Image,
        "Clone" => Item::Clone,
        "Emoji" => Item::Emoji,
        "Cursor" => Item::Cursor,
        "Highlight" => Item::Highlight,
        "SmartEraser" => Item::SmartEraser,
        "Blur" => Item::Blur,
        "Pixelate" => Item::Pixelate,
        "Magnify" => Item::Magnify,
        "Spotlight" => Item::Spotlight,
        "Crop" => Item::Crop,
        "CutOut" => Item::CutOut,
        "CanvasSize" => Item::CanvasSize,
        "Background" => Item::Background,
        "ImageEffects" => Item::ImageEffects,
        _ => return None,
    };
    ITEMS.iter().find(|i| i.item == item)
}

/// One button of the toolbar as it is laid out: the item, a group separator before it (its
/// extra width and whether it has a line), and its shortcuts for the tooltip.
pub(super) struct Shown {
    pub info: &'static ItemInfo,
    pub group: Option<(f32, bool)>,
    pub keys: String,
}

/// Items that work in LawyerX (the rest are greyed: "Not in LawyerX yet").
fn live(i: &ItemInfo) -> bool {
    i.tool.is_some() || matches!(i.item, Item::File | Item::ImageEffects | Item::Image | Item::Emoji | Item::CanvasSize | Item::Background)
}

// Menu actions.
const A_SAVE: u32 = 1;
const A_EXIT: u32 = 3;
const A_UNDO: u32 = 10;
const A_REDO: u32 = 11;
const A_DELETE: u32 = 12;
const A_DELETE_ALL: u32 = 13;
const A_TOOLBARS: u32 = 14;
const A_ROTATE_CW: u32 = 20;
const A_ROTATE_CCW: u32 = 21;
const A_ROTATE_180: u32 = 22;
const A_FLIP_H: u32 = 23;
const A_FLIP_V: u32 = 24;
const A_BEAUTIFY: u32 = 25;
const A_ZOOM: u32 = 100; // + percent
const A_ZOOM_FIT: u32 = 99;
const A_NEW: u32 = 30;
const A_OPEN: u32 = 31;
const A_SHOT_REGION: u32 = 32;
const A_SHOT_FULL: u32 = 33;
const A_SAVE_AS: u32 = 34;
const A_RESIZE: u32 = 35;
const A_CANVAS: u32 = 36;
const A_CROP: u32 = 37;
const A_AUTO_CROP: u32 = 38;

/// The chrome's state between frames.
#[derive(Default)]
pub(super) struct Chrome {
    file_menu: Option<Popup>,
    zoom_menu: Option<Popup>,
    canvas_menu: Option<Popup>,
    effects_menu: Option<Popup>,
    /// The tool options popup that is open (thickness, colour, font size), and where.
    option_popup: Option<(Opt, ERect)>,
    /// Ctrl+H hid both toolbars.
    pub hidden: bool,
    /// The top toolbar dragged away from the top centre, in points.
    offset: Vec2,
    drag_from: Option<(Pos2, Vec2)>,
    /// The toast: text, icon key, shown at.
    pub(super) toast: Option<(String, &'static str, f64)>,
    /// Rects the toolbars cover this frame, so the canvas leaves pointer input to them.
    pub covers: Vec<ERect>,
    /// The frame's time, for the toast.
    pub now: f64,
    /// The latest press was meant for a toolbar, menu or popup (or closed one): the canvas
    /// ignores it.
    pub press_blocked: bool,
    /// Escape's press was used to close something, so its release does not close the editor.
    pub(super) esc_used: bool,
    /// The menu last closed by a press, and where that press was, so the click on its own
    /// button does not open it again.
    dismissed: Option<(u8, Pos2)>,
    last_press: Option<Pos2>,
    /// The top toolbar scrolled sideways when the window is too narrow for it.
    scroll_x: f32,
}

/// A control of the tool options row.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Opt {
    Strength,
    BorderColor,
    FillColor,
    TextColor,
    Thickness,
    BorderStyle,
    CornerRadius,
    Font,
    Align,
    ArrowStyle,
    FontSize,
    Bold,
    Italic,
    StepType,
    StartNumber,
    Rounded,
    FreehandArrow,
    Tail,
    Shadow,
    /// Spotlight: the blur amount (indicator and slider).
    SpotBlur,
    /// Magnify and Spotlight: "Toggle ellipse shape".
    EllipseShape,
    CursorType,
    /// Speech balloon: "Auto size to text".
    AutoSize,
    /// Canvas size: the fill for added space.
    CanvasFill,
    /// Background panel: the gradient's two colours and the solid colour.
    BgGrad1,
    BgGrad2,
    BgColor,
}

impl Opt {
    fn tooltip(self) -> &'static str {
        match self {
            Opt::Strength => "Effect strength",
            Opt::BorderColor => "Border color",
            Opt::FillColor => "Fill color",
            Opt::TextColor => "Text color",
            Opt::Thickness => "Thickness",
            Opt::BorderStyle => "Border style",
            Opt::CornerRadius => "Corner radius",
            Opt::Font => "Font family",
            Opt::Align => "Horizontal alignment",
            Opt::ArrowStyle => "Arrow style",
            Opt::FontSize => "Font size",
            Opt::Bold => "Toggle bold",
            Opt::Italic => "Toggle italic",
            Opt::StepType => "Step type",
            Opt::StartNumber => "Starting number",
            Opt::Rounded => "Rounded corners",
            Opt::FreehandArrow => "Freehand arrow",
            Opt::Tail => "Toggle tail",
            Opt::Shadow => "Toggle shadow\nShadow options (Right click)",
            Opt::SpotBlur => "Blur amount",
            Opt::EllipseShape => "Toggle ellipse shape",
            Opt::CursorType => "Cursor type",
            Opt::AutoSize => "Auto size to text",
            Opt::CanvasFill => "Fill color for the added area",
            Opt::BgGrad1 => "Edit gradient color 1",
            Opt::BgGrad2 => "Edit gradient color 2",
            Opt::BgColor => "Edit background color",
        }
    }
}

/// The tool options row for a tool (MainViewModel.ToolOptions), each with whether LawyerX
/// carries it out yet.
fn options_of(tool: Tool) -> Vec<(Opt, bool)> {
    use Opt::*;
    match tool {
        Tool::Rect => vec![(BorderColor, true), (FillColor, true), (Thickness, true), (BorderStyle, true), (CornerRadius, true), (Shadow, true)],
        Tool::Ellipse => vec![(BorderColor, true), (FillColor, true), (Thickness, true), (BorderStyle, true), (Shadow, true)],
        Tool::Line => vec![(BorderColor, true), (Thickness, true), (BorderStyle, true), (Shadow, true)],
        Tool::Arrow => vec![(BorderColor, true), (Thickness, true), (ArrowStyle, true), (Rounded, true), (Shadow, true)],
        Tool::Pen => vec![(BorderColor, true), (Thickness, true), (BorderStyle, true), (FreehandArrow, true), (Shadow, true)],
        Tool::Text => vec![(BorderColor, true), (TextColor, true), (Thickness, true), (Font, false), (Align, false), (FontSize, true), (Bold, true), (Italic, false), (Shadow, true)],
        Tool::Step => vec![(BorderColor, true), (FillColor, true), (TextColor, true), (Thickness, true), (FontSize, true), (Bold, true), (StepType, false), (StartNumber, false), (Tail, false), (Shadow, true)],
        Tool::Highlight => vec![(FillColor, true)],
        Tool::Balloon => vec![(BorderColor, true), (FillColor, true), (TextColor, true), (Thickness, true), (CornerRadius, true), (Font, false), (Align, false), (FontSize, true), (Bold, true), (Italic, false), (Tail, true), (AutoSize, true), (Shadow, true)],
        Tool::Blur | Tool::Pixelate => vec![(Strength, true)],
        Tool::Magnify => vec![(Strength, true), (BorderColor, true), (Thickness, true), (BorderStyle, true), (EllipseShape, true)],
        Tool::Spotlight => vec![(Strength, true), (SpotBlur, true), (EllipseShape, true)],
        Tool::Cursor => vec![(CursorType, true)],
        Tool::Select | Tool::Crop | Tool::Redact | Tool::SmartEraser | Tool::CutOut | Tool::Clone => Vec::new(),
    }
}

const RADII: [f32; 10] = [0.0, 2.0, 4.0, 6.0, 8.0, 10.0, 15.0, 20.0, 25.0, 30.0];

/// A 36 x 14 preview of an arrow style.
fn arrow_preview(p: &egui::Painter, r: ERect, style: annotate::ArrowHead, ink: Color32) {
    let item = annotate::Item { id: 0, shape: Shape::Arrow { from: annotate::Pt::new(r.min.x, r.center().y), to: annotate::Pt::new(r.max.x, r.center().y) }, style: Style { width: 1.5, arrow: style, rgb: [ink.r(), ink.g(), ink.b()], alpha: ink.a(), ..Style::default() } };
    paint_item(p, &item, &Xf { origin: pos2(0.0, 0.0), scale: 1.0 }, None);
}

const THICKNESSES: [f32; 10] = [2.0, 4.0, 6.0, 8.0, 10.0, 12.0, 14.0, 16.0, 18.0, 20.0];
const FONT_SIZES: [f32; 12] = [10.0, 13.0, 16.0, 20.0, 24.0, 30.0, 48.0, 72.0, 96.0, 144.0, 216.0, 288.0];
const ZOOMS: [u32; 9] = [25, 50, 75, 100, 125, 150, 200, 300, 400];

fn dim(c: Color32) -> Color32 {
    c.gamma_multiply(0.4)
}

/// A toolbar button (ControlStyles toolbar-button): 40 x 40, radius 4, control background and
/// border; the active one filled with the accent gradient.
pub(crate) fn tool_button(ui: &mut egui::Ui, sx: &Sx, r: ERect, id: egui::Id, active: bool, enabled: bool) -> egui::Response {
    let resp = ui.interact(r, id, if enabled { Sense::click() } else { Sense::hover() });
    let p = ui.painter();
    if active {
        accent_fill(p, sx, r, 4);
    } else {
        p.rect_filled(r, CornerRadius::same(4), if enabled && resp.hovered() { sx.control_hover } else { sx.control });
        p.rect_stroke(r, CornerRadius::same(4), Stroke::new(1.0, sx.border), StrokeKind::Inside);
    }
    resp
}

/// The accent gradient (FillStart to FillEnd, top-left to bottom-right) as a mesh.
fn accent_fill(p: &egui::Painter, sx: &Sx, r: ERect, radius: u8) {
    p.rect_filled(r, CornerRadius::same(radius), sx.accent);
    let mut mesh = egui::Mesh::default();
    let inner = r.shrink(radius as f32 * 0.3);
    let i = mesh.vertices.len() as u32;
    for (pos, c) in [(inner.left_top(), sx.accent), (inner.right_top(), sx.accent), (inner.right_bottom(), sx.accent_end), (inner.left_bottom(), sx.accent)] {
        mesh.vertices.push(egui::epaint::Vertex { pos, uv: egui::epaint::WHITE_UV, color: c });
    }
    mesh.indices.extend_from_slice(&[i, i + 1, i + 2, i, i + 2, i + 3]);
    p.add(EShape::mesh(mesh));
}

fn chevron(p: &egui::Painter, c: Pos2, color: Color32) {
    crate::icons::modern(p, "chevron-down", ERect::from_center_size(c, vec2(10.0, 10.0)), 10.0, color);
}

impl Chrome {
    fn any_open(&self) -> bool {
        self.file_menu.is_some() || self.zoom_menu.is_some() || self.canvas_menu.is_some() || self.effects_menu.is_some() || self.option_popup.is_some()
    }

    /// Runs first each frame: decides who a press or Escape belongs to.
    pub fn before_input(&mut self, ui: &egui::Ui, editing_text: bool) {
        // A held Escape repeats; only the first press counts.
        let (pressed, at, esc) = ui.input(|i| (i.pointer.any_pressed(), i.pointer.press_origin(), i.events.iter().any(|e| matches!(e, egui::Event::Key { key: Key::Escape, pressed: true, repeat: false, .. }))));
        if pressed {
            self.press_blocked = self.any_open() || at.is_some_and(|p| self.covers.iter().any(|r| r.contains(p)));
            self.last_press = at;
        }
        if esc {
            self.esc_used = self.any_open() || editing_text;
        }
    }
}

impl Editor {
    /// The top and bottom toolbars and their popups, over the canvas.
    pub(super) fn chrome_ui(&mut self, ui: &mut egui::Ui, full: ERect) {
        let sx = Sx::of(self.dark);
        self.chrome.covers.clear();
        // With the Background panel open the toolbars centre over the rest.
        let bars = if self.bg_open { ERect::from_min_max(pos2((full.min.x + 282.0).min(full.max.x), full.min.y), full.max) } else { full };
        if !self.chrome.hidden {
            self.top_toolbar(ui, bars, &sx);
            self.bottom_toolbar(ui, bars, &sx);
        }
        self.background_panel(ui, full, &sx);
        self.option_popups(ui, &sx);
        self.menus(ui);
        self.toast(ui, full, &sx);
    }

    /// Shows ShareX's toast (bottom centre, 68 above the bottom) for 2.4 s.
    pub(super) fn notify(&mut self, text: impl Into<String>, icon: &'static str) {
        // ShowNotifications.
        if !self.styles.general.notifications {
            return;
        }
        self.chrome.toast = Some((text.into(), icon, self.chrome.now));
    }

    /// The toolbar's buttons in Customize toolbar's order (hidden ones left out), then
    /// LawyerX's Redact after its own separator.
    pub(super) fn shown_items(&self) -> Vec<Shown> {
        let mut v: Vec<Shown> = self
            .toolbar
            .iter()
            .filter(|t| t.visible)
            .filter_map(|t| item_of(t.def.id).map(|info| Shown { info, group: t.begin_group.then_some((t.spacer as f32, t.line)), keys: t.hotkey_text() }))
            .collect();
        if let Some(info) = ITEMS.iter().find(|i| i.item == Item::Redact) {
            v.push(Shown { info, group: Some((0.0, true)), keys: String::new() });
        }
        v
    }

    fn top_toolbar(&mut self, ui: &mut egui::Ui, full: ERect, sx: &Sx) {
        // CompactToolbar (ShareX 21's density): 28 px buttons, 1 px apart, the tool options in
        // the same row when they fit.
        let compact = self.styles.general.compact_toolbar;
        let (btn, pad, gap): (f32, f32, f32) = if compact { (28.0, 2.0, 1.0) } else { (40.0, 4.0, 4.0) };
        let file_w = if compact { 40.0 } else { 54.0 };
        let icon = if compact { 16.0 } else { 20.0 };
        let shown = self.shown_items();
        let sep_w = |g: Option<(f32, bool)>| g.map_or(0.0, |(extra, _)| 1.0 + gap + extra);
        // Widths: drag handle, then the items (File is wider), group separators.
        let mut w = pad + 14.0 + gap;
        for (n, s) in shown.iter().enumerate() {
            w += sep_w(s.group);
            w += if s.info.item == Item::File { file_w } else { btn };
            if n + 1 < shown.len() {
                w += gap;
            }
        }
        w += pad;
        let h = btn + 2.0 * pad;
        // The tool options row, joined under the main row.
        let opts = if self.text.as_ref().is_some_and(|t| t.balloon) { options_of(Tool::Balloon) } else if self.text.is_some() || self.tool != Tool::Select { options_of(self.tool) } else { self.selected.and_then(|id| self.doc.get(id)).map(|i| options_of(tool_of(&i.shape))).unwrap_or_default() };
        // Compact: the options join the main row when the window has room for them.
        let inline_w = if compact && !opts.is_empty() { gap + 1.0 + gap + options_width(&opts, true) } else { 0.0 };
        let inline = inline_w > 0.0 && w + inline_w <= full.width();
        let items_w = w - pad;
        let w = if inline { w + inline_w } else { w };
        // Too narrow a window: the items scroll sideways (the wheel over the toolbar), as
        // ShareX's horizontal scroll viewer.
        let overflow = (w - full.width()).max(0.0);
        let w = w.min(full.width());
        let mut bar = ERect::from_min_size(pos2(full.center().x - w / 2.0, full.min.y), vec2(w, h)).translate(self.chrome.offset);
        // Kept inside the view.
        let dx = (full.min.x - bar.min.x).max(0.0) + (full.max.x - bar.max.x).min(0.0);
        let dy = (full.min.y - bar.min.y).max(0.0) + (full.max.y - bar.max.y).min(0.0);
        bar = bar.translate(vec2(dx, dy));
        let docked = bar.min.y <= full.min.y + 0.5;
        let radius = if docked { CornerRadius { nw: 0, ne: 0, sw: 4, se: 4 } } else { CornerRadius::same(4) };
        let painter = ui.painter().clone();
        let _ = ui.interact(bar, ui.scope_id().with("top-bar"), Sense::click());
        self.chrome.covers.push(bar);
        painter.rect_filled(bar, radius, sx.bg_toolbar);
        painter.rect_stroke(bar, radius, Stroke::new(1.0, sx.border), StrokeKind::Inside);
        let clip = painter.with_clip_rect(bar.shrink(1.0));
        let mut x = bar.min.x + pad;
        let y = bar.min.y + pad;
        // Drag handle: 8 squares of 2 x 2 in a 6 x 14 grip.
        let handle = ERect::from_min_size(pos2(x, y), vec2(14.0, btn));
        let hr = ui.interact(handle, ui.scope_id().with("bar-handle"), Sense::click_and_drag()).on_hover_text("Drag to move the toolbar, double-click to reset its position");
        let grip = if hr.hovered() || hr.dragged() { sx.text } else { sx.text_secondary };
        let g0 = handle.center() - vec2(3.0, 7.0);
        for gx in [0.0, 4.0] {
            for gy in [0.0, 4.0, 8.0, 12.0] {
                clip.rect_filled(ERect::from_min_size(g0 + vec2(gx, gy), vec2(2.0, 2.0)), 0.0, grip);
            }
        }
        if hr.hovered() || hr.dragged() {
            ui.ctx().set_cursor_icon(egui::CursorIcon::Move);
        }
        if hr.double_clicked() {
            self.chrome.offset = Vec2::ZERO;
        } else if hr.drag_started() {
            self.chrome.drag_from = hr.interact_pointer_pos().map(|p| (p, self.chrome.offset));
        } else if hr.dragged() {
            if let (Some((from, start)), Some(now)) = (self.chrome.drag_from, hr.interact_pointer_pos()) {
                self.chrome.offset = start + (now - from);
            }
        } else if hr.drag_stopped() {
            self.chrome.drag_from = None;
            self.chrome.offset += vec2(dx, dy);
        }
        x += 14.0 + gap;
        let items_from = x;
        if overflow > 0.0 {
            let (over, wheel) = ui.input(|i| {
                let notches: f32 = i.raw.events.iter().filter_map(|e| if let egui::Event::MouseWheel { delta, .. } = e { Some(delta.y + delta.x) } else { None }).sum();
                (i.pointer.hover_pos().is_some_and(|p| bar.contains(p)), notches)
            });
            if over && wheel != 0.0 {
                // One notch moves about one button.
                self.chrome.scroll_x = (self.chrome.scroll_x - wheel.signum() * (btn + gap)).clamp(0.0, overflow);
            }
        } else {
            self.chrome.scroll_x = 0.0;
        }
        x -= self.chrome.scroll_x;
        let mut chosen = None;
        let mut file_anchor = None;
        let mut effects_anchor = None;
        let mut file_button: Option<ERect> = None;
        let mut effects_button: Option<ERect> = None;
        for (n, sh) in shown.iter().enumerate() {
            let i = sh.info;
            if let Some((extra, line)) = sh.group {
                let lx = x + extra / 2.0;
                if line && lx >= items_from {
                    clip.vline(lx, (bar.min.y + pad)..=(bar.max.y - pad), Stroke::new(1.0, sx.separator));
                }
                x += 1.0 + gap + extra;
            }
            let bw = if i.item == Item::File { file_w } else { btn };
            let r = ERect::from_min_size(pos2(x, y), vec2(bw, btn));
            let enabled = live(i);
            let typing = self.text.as_ref().map(|x| if x.balloon { Tool::Balloon } else { Tool::Text });
            let active = i.tool.is_some_and(|t| t == self.tool && self.text.is_none() || Some(t) == typing)
                || (i.item == Item::ImageEffects && self.chrome.effects_menu.is_some())
                || (i.item == Item::CanvasSize && self.sizing.is_some())
                || (i.item == Item::Background && self.bg_open)
                || (i.item == Item::File && self.chrome.file_menu.is_some());
            if r.max.x <= bar.max.x - pad + 0.5 && r.min.x >= items_from - 0.5 {
                let resp = tool_button(ui, sx, r, ui.scope_id().with(("bar-item", n)), active && i.item != Item::File, enabled);
                let ink = if active && i.item != Item::File { sx.on_accent } else if enabled { sx.text } else { dim(sx.text) };
                if i.item == Item::File {
                    let s = if compact { 16.0 } else { 24.0 };
                    crate::icons::modern(&clip, i.icon, ERect::from_min_size(pos2(r.min.x + if compact { 4.0 } else { 6.0 }, r.center().y - s / 2.0), vec2(s, s)), s, ink);
                    chevron(&clip, pos2(r.max.x - 10.0, r.center().y), sx.text_secondary);
                } else {
                    crate::icons::modern(&clip, i.icon, r, icon, ink);
                }
                let tip = if !enabled {
                    format!("{}\n{NOT_YET}", i.name)
                } else if sh.keys.is_empty() {
                    if i.item == Item::ImageEffects { format!("{}\nFavorite image effects (Right click)", i.name) } else { i.name.to_string() }
                } else {
                    format!("{} ({})", i.name, sh.keys)
                };
                let clicked = resp.clicked();
                let right = resp.secondary_clicked();
                resp.on_hover_text(tip);
                if clicked || right {
                    match i.item {
                        Item::File => {
                            file_anchor = Some(pos2(r.min.x, r.max.y + 4.0));
                            file_button = Some(r);
                        }
                        Item::ImageEffects => {
                            effects_anchor = Some(pos2(r.min.x, r.max.y + 4.0));
                            effects_button = Some(r);
                        }
                        // Image is not a tool: it asks for a file (MVM:1142-1147).
                        Item::Image if clicked => self.ask_for_image(),
                        // Emoji opens the picker; the tool stays (MVM:1142-1147).
                        Item::Emoji if clicked => self.emoji = Some(EmojiPicker::default()),
                        // Opens the Canvas size tool; again applies it.
                        Item::CanvasSize if clicked => self.toggle_sizing(),
                        // The Background panel opens and closes; its effect shows only while open.
                        Item::Background if clicked => self.bg_open = !self.bg_open,
                        _ if clicked => chosen = i.tool,
                        _ => {}
                    }
                }
            }
            x += bw + gap;
        }
        if let Some(t) = chosen {
            self.set_tool(t);
        }
        // A press on the button closes its open menu (as a press outside it); the click that
        // follows must not open it again.
        let just_closed = |which: u8, button: Option<ERect>| self.chrome.dismissed.is_some_and(|(w, p)| w == which && button.is_some_and(|b| b.contains(p)));
        if let Some(a) = file_anchor {
            if !just_closed(0, file_button) {
                self.chrome.file_menu = if self.chrome.file_menu.is_some() { None } else { Some(self.file_menu(ui, a)) };
            }
        }
        if let Some(a) = effects_anchor {
            if !just_closed(3, effects_button) {
                self.chrome.effects_menu = if self.chrome.effects_menu.is_some() { None } else { Some(Self::effects_menu(ui, a)) };
            }
        }
        if inline {
            let sx_ = bar.min.x + items_w + gap;
            clip.vline(sx_, (bar.min.y + pad + 3.0)..=(bar.max.y - pad - 3.0), Stroke::new(1.0, sx.separator));
            self.options_row(ui, bar, &opts, sx, Some(pos2(sx_ + 1.0 + gap, bar.min.y + pad)));
        } else if !opts.is_empty() {
            self.options_row(ui, bar, &opts, sx, None);
        }
    }

    fn file_menu(&self, ui: &egui::Ui, anchor: Pos2) -> Popup {
        let item = |icon: &'static str, label: &str, shortcut: &str, action: u32| Entry::Item { icon: Some(icon), label: label.into(), shortcut: shortcut.into(), checked: None, enabled: true, action };
        let entries = vec![
            item("file-add", "New...", "Ctrl+N", A_NEW),
            item("folder-open", "Open...", "Ctrl+O", A_OPEN),
            item("region", "New from screenshot (region)...", "", A_SHOT_REGION),
            item("fullscreen", "New from screenshot (full screen)", "", A_SHOT_FULL),
            Entry::Sep,
            item("save", "Save", "Ctrl+S", A_SAVE),
            item("save-as", "Save as...", "Ctrl+Shift+S", A_SAVE_AS),
            Entry::Sep,
            item("exit", "Exit", "Escape", A_EXIT),
        ];
        Popup::new(ui.scope_id().with("file-menu"), anchor, entries)
    }

    /// The favourite image effects (the Image Effects item's right-click menu; LawyerX opens it
    /// on a left click too until the effects browser is ported), and LawyerX's Beautify.
    fn effects_menu(ui: &egui::Ui, anchor: Pos2) -> Popup {
        let item = |icon: &'static str, label: &str, action: u32| Entry::item(icon, label, action);
        let entries = vec![
            item("image-effect.resize", "Resize image", A_RESIZE),
            item("image-effect.resize-canvas", "Resize canvas", A_CANVAS),
            item("image-editor.crop", "Crop image", A_CROP),
            item("image-effect.auto-crop", "Auto crop image", A_AUTO_CROP),
            item("rotate-right", "Rotate 90° clockwise", A_ROTATE_CW),
            item("rotate-left", "Rotate 90° counter clockwise", A_ROTATE_CCW),
            item("image-effect.rotate-clockwise", "Rotate 180°", A_ROTATE_180),
            item("image-effect.flip-horizontal", "Flip horizontal", A_FLIP_H),
            item("image-effect.flip-vertical", "Flip vertical", A_FLIP_V),
            Entry::Sep,
            item("image-beautifier", "Beautify (LawyerX)", A_BEAUTIFY),
        ];
        Popup::new(ui.scope_id().with("effects-menu"), anchor, entries)
    }

    /// The tool options row: centred under the main toolbar and joined to it, or (compact,
    /// `inline` set) in the main row from that point, without the tool indicator.
    fn options_row(&mut self, ui: &mut egui::Ui, bar: ERect, opts: &[(Opt, bool)], sx: &Sx, inline: Option<Pos2>) {
        let compact = self.styles.general.compact_toolbar;
        let (h, gap) = if compact { (28.0, 1.0) } else { (40.0, 4.0) };
        let width_of = |o: Opt| opt_width(o, compact);
        let painter = ui.painter().clone();
        let (y, mut x) = if let Some(at) = inline {
            (at.y, at.x)
        } else {
            // The active tool indicator comes first.
            let pad = if compact { 2.0 } else { 4.0 };
            let w = pad + h + opts.iter().map(|(o, _)| gap + width_of(*o)).sum::<f32>() + pad;
            let row = ERect::from_min_size(pos2(bar.center().x - w / 2.0, bar.max.y - 1.0), vec2(w, h + pad + 1.0));
            let radius = CornerRadius { nw: 0, ne: 0, sw: 4, se: 4 };
            let _ = ui.interact(row, ui.scope_id().with("options-row"), Sense::click());
            self.chrome.covers.push(row);
            painter.rect_filled(row, radius, sx.bg_toolbar);
            // Border on the left, right and bottom only.
            let b = Stroke::new(1.0, sx.border);
            painter.line_segment([row.left_top(), row.left_bottom() - vec2(0.0, 4.0)], b);
            painter.line_segment([row.right_top(), row.right_bottom() - vec2(0.0, 4.0)], b);
            painter.rect_stroke(row, radius, b, StrokeKind::Inside);
            painter.line_segment([row.left_top() + vec2(1.0, 0.0), row.right_top() - vec2(1.0, 0.0)], Stroke::new(1.0, sx.bg_toolbar));
            let y = row.min.y + 1.0;
            let x = row.min.x + pad;
            // Active tool indicator: the tool's icon in the accent colour.
            if let Some(i) = ITEMS.iter().find(|i| i.tool == Some(self.tool)) {
                let r = ERect::from_min_size(pos2(x, y), vec2(h, h));
                crate::icons::modern(&painter, i.icon, r, if compact { 18.0 } else { 24.0 }, sx.accent_icon);
                let _ = ui.interact(r, ui.scope_id().with("tool-indicator"), Sense::hover()).on_hover_text(i.name);
            }
            (y, x + h - gap)
        };
        let icon = if compact { 16.0 } else { 20.0 };
        let swatch = if compact { 18.0 } else { 24.0 };
        for (o, on) in opts {
            if inline.is_none() || x > inline.map_or(0.0, |a| a.x) {
                x += gap;
            }
            let r = ERect::from_min_size(pos2(x, y), vec2(width_of(*o), h));
            x += width_of(*o);
            let slider = matches!(o, Opt::Strength | Opt::SpotBlur);
            let resp = ui.interact(r, ui.scope_id().with(("opt", *o as u8)), if !*on { Sense::hover() } else if slider { Sense::click_and_drag() } else { Sense::click() });
            let hover = *on && resp.hovered();
            let open = self.chrome.option_popup.is_some_and(|(p, _)| p == *o);
            painter.rect_filled(r, CornerRadius::same(4), if hover || open { sx.control_hover } else { sx.control });
            painter.rect_stroke(r, CornerRadius::same(4), Stroke::new(1.0, sx.border), StrokeKind::Inside);
            let toggled = match o {
                Opt::Bold => self.style.bold,
                Opt::Rounded => self.style.rounded,
                Opt::FreehandArrow => self.style.freehand_arrow,
                Opt::Shadow => self.style.shadow,
                Opt::EllipseShape => self.style.ellipse,
                Opt::Tail => self.style.tail,
                Opt::AutoSize => self.style.auto_size,
                _ => false,
            } && *on;
            if toggled {
                accent_fill(&painter, sx, r, 4);
            }
            let ink = if toggled { sx.on_accent } else if *on { sx.text } else { dim(sx.text) };
            let content = ERect::from_min_max(r.min + vec2(8.0, 0.0), r.max - vec2(22.0, 0.0));
            let dropdown = matches!(o, Opt::BorderColor | Opt::FillColor | Opt::TextColor | Opt::Thickness | Opt::CornerRadius | Opt::FontSize | Opt::BorderStyle | Opt::ArrowStyle | Opt::StepType | Opt::Font | Opt::Align | Opt::StartNumber | Opt::CursorType);
            match o {
                Opt::CursorType => {
                    // CursorTypePickerDropdown: the name (12, secondary), then a 24 x 24 preview.
                    let kind = self.cursor_kind();
                    let pv = ERect::from_min_size(pos2(content.max.x - swatch, r.center().y - swatch / 2.0), vec2(swatch, swatch));
                    let name = annotate::CURSOR_TYPES.get(kind as usize).map_or("", |c| c.1);
                    painter.with_clip_rect(ERect::from_min_max(content.min, pos2(pv.min.x - 6.0, content.max.y))).text(pos2(content.min.x, r.center().y), Align2::LEFT_CENTER, name, theme::ui(12.0), sx.text_secondary);
                    self.cursor_preview(&painter, pv, kind);
                }
                Opt::BorderColor | Opt::FillColor | Opt::TextColor => {
                    let sw = ERect::from_min_size(pos2(content.min.x, r.center().y - swatch / 2.0), vec2(swatch, swatch));
                    checkerboard(&painter.with_clip_rect(sw), sw, self.dark);
                    let c = if *on { rgba(self.colour_of(*o)) } else { dim(sx.text_secondary) };
                    if *o == Opt::BorderColor {
                        // A "hole": a 5 px ring of the colour around the checker.
                        painter.rect_stroke(sw, CornerRadius::same(4), Stroke::new(5.0, c), StrokeKind::Inside);
                    } else {
                        painter.rect_filled(sw, CornerRadius::same(4), c);
                    }
                    if *o == Opt::TextColor {
                        let t = self.style.text;
                        let a = if luminance([t[0], t[1], t[2]]) > 0.6 { Color32::BLACK } else { Color32::WHITE };
                        painter.text(sw.center(), Align2::CENTER_CENTER, "A", theme::semibold(14.0), if *on { a } else { dim(a) });
                    }
                }
                Opt::Thickness => {
                    let d = if *on { self.style.width.clamp(1.0, 20.0) } else { 4.0 };
                    painter.circle_filled(pos2(content.min.x + 12.0, r.center().y), d / 2.0, ink);
                }
                Opt::FontSize => {
                    let v = if *on { format!("{:.0}", self.style.size) } else { "-".into() };
                    painter.text(pos2(content.min.x, r.center().y), Align2::LEFT_CENTER, v, theme::ui(13.0), ink);
                }
                Opt::Strength | Opt::SpotBlur => {
                    // (Blur amount: the indicator, then the slider.)
                    let s = if *o == Opt::SpotBlur {
                        let ind = ERect::from_min_size(r.min, vec2(h, h));
                        crate::icons::modern(&painter, "image-editor.blur", ind, icon, sx.text_secondary);
                        ERect::from_min_max(pos2(r.min.x + h + gap, r.min.y), r.max)
                    } else {
                        r
                    };
                    let (lo, hi) = self.strength_range(*o);
                    let v = if *o == Opt::SpotBlur { self.style.blur } else { self.style.strength };
                    painter.text(pos2(s.min.x + 8.0, s.center().y), Align2::LEFT_CENTER, if *on { format!("{v:.0}") } else { "-".into() }, theme::ui(12.0), ink);
                    let track = ERect::from_min_max(pos2(s.min.x + 36.0, s.center().y - 2.0), pos2(s.max.x - 10.0, s.center().y + 2.0));
                    painter.rect_filled(track, CornerRadius::same(2), dim(sx.text));
                    let t = if hi > lo { ((v - lo) / (hi - lo)).clamp(0.0, 1.0) } else { 0.0 };
                    painter.rect_filled(ERect::from_min_max(track.min, pos2(track.min.x + track.width() * t, track.max.y)), CornerRadius::same(2), if *on { sx.accent } else { ink });
                    painter.circle_filled(pos2(track.min.x + track.width() * t, track.center().y), 7.0, if *on { sx.accent } else { ink });
                    // Only the track takes the pointer (not the number or the blur icon); one undo
                    // step per drag.
                    let on_track = ui.input(|i| i.pointer.press_origin()).is_some_and(|p| p.x >= track.min.x - 8.0 && p.x <= track.max.x + 8.0);
                    if *on && on_track && (resp.dragged() || resp.clicked()) {
                        if let Some(p) = resp.interact_pointer_pos() {
                            let nv = (lo + (p.x - track.min.x) / track.width() * (hi - lo)).round().clamp(lo, hi);
                            let step = resp.drag_started() || resp.clicked();
                            if *o == Opt::SpotBlur {
                                self.apply_style_step(|st| st.blur = nv, step);
                            } else {
                                self.apply_style_step(|st| st.strength = nv, step);
                            }
                        }
                    }
                }
                Opt::EllipseShape => crate::icons::modern(&painter, "image-editor.ellipse", r, icon, ink),
                Opt::Bold => crate::icons::modern(&painter, "bold", r, icon, ink),
                Opt::Italic => crate::icons::modern(&painter, "italic", r, icon, ink),
                Opt::Align => crate::icons::modern(&painter, "align-left", content, icon, ink),
                Opt::Rounded => crate::icons::modern(&painter, "image-effect.rounded-corner", r, icon, ink),
                Opt::FreehandArrow => crate::icons::modern(&painter, "image-editor.arrow", r, icon, ink),
                Opt::Tail => crate::icons::modern(&painter, "message-check", r, icon, ink),
                Opt::AutoSize => crate::icons::modern(&painter, "shrink", r, icon, ink),
                // Shown on the Canvas size and Background panels, not in this row.
                Opt::CanvasFill | Opt::BgGrad1 | Opt::BgGrad2 | Opt::BgColor => {}
                Opt::Shadow => crate::icons::modern(&painter, "theme", r, icon, ink),
                Opt::BorderStyle => {
                    let a = pos2(content.min.x, r.center().y);
                    stroke_path(&painter, &[a, a + vec2(40.0, 0.0)], false, Stroke::new(2.0, ink), self.style.dash, false);
                }
                Opt::ArrowStyle => arrow_preview(&painter, ERect::from_min_size(pos2(content.min.x, r.center().y - 7.0), vec2(40.0, 14.0)), self.style.arrow, ink),
                Opt::StepType => {
                    painter.text(pos2(content.min.x, r.center().y), Align2::LEFT_CENTER, "1, 2, 3 ...", theme::ui(13.0), ink);
                }
                Opt::StartNumber => {
                    painter.text(pos2(content.min.x, r.center().y), Align2::LEFT_CENTER, "1", theme::ui(13.0), ink);
                }
                Opt::Font => {
                    painter.text(pos2(content.min.x, r.center().y), Align2::LEFT_CENTER, "Segoe UI", theme::ui(13.0), ink);
                }
                Opt::CornerRadius => {
                    let v = if *on { format!("{:.0}", self.style.radius) } else { "0".into() };
                    painter.text(pos2(content.min.x, r.center().y), Align2::LEFT_CENTER, v, theme::ui(13.0), ink);
                }
            }
            if dropdown {
                chevron(&painter, pos2(r.max.x - 11.0, r.center().y), if *on { sx.text_secondary } else { dim(sx.text_secondary) });
            }
            let clicked = resp.clicked();
            resp.on_hover_text(if *on { o.tooltip().to_string() } else { format!("{}\n{NOT_YET}", o.tooltip()) });
            if clicked {
                match o {
                    // Toggles act at once.
                    Opt::Bold => self.apply_style(|s| s.bold = !s.bold),
                    Opt::Rounded => self.apply_style(|s| s.rounded = !s.rounded),
                    Opt::FreehandArrow => self.apply_style(|s| s.freehand_arrow = !s.freehand_arrow),
                    Opt::Shadow => self.apply_style(|s| s.shadow = !s.shadow),
                    Opt::EllipseShape => self.apply_style(|s| s.ellipse = !s.ellipse),
                    Opt::Tail => self.apply_style(|s| s.tail = !s.tail),
                    // Turning it on fits a selected balloon at once.
                    Opt::AutoSize => {
                        self.apply_style(|s| s.auto_size = !s.auto_size);
                        self.fit_selected_balloon(ui);
                    }
                    Opt::Strength | Opt::SpotBlur => {}
                    _ => self.chrome.option_popup = if open { None } else { Some((*o, r)) },
                }
            }
        }
    }

    /// The colour an option edits: the border, the fill (a highlight's colour), or the text.
    fn colour_of(&self, o: Opt) -> [u8; 4] {
        let st = &self.style;
        match o {
            Opt::FillColor if self.current_tool() == Tool::Highlight => [st.rgb[0], st.rgb[1], st.rgb[2], 255],
            Opt::FillColor => st.fill,
            Opt::CanvasFill => self.styles.canvas_fill,
            Opt::BgGrad1 => self.styles.bg.grad1,
            Opt::BgGrad2 => self.styles.bg.grad2,
            Opt::BgColor => self.styles.bg.color,
            Opt::TextColor => st.text,
            _ => [st.rgb[0], st.rgb[1], st.rgb[2], st.alpha],
        }
    }

    fn set_colour(&mut self, o: Opt, c: [u8; 4]) {
        let highlight = self.current_tool() == Tool::Highlight;
        match o {
            Opt::FillColor if highlight => self.apply_style(|s| s.rgb = [c[0], c[1], c[2]]),
            Opt::FillColor => self.apply_style(|s| s.fill = c),
            // Saved at once (EV.CR).
            Opt::CanvasFill => {
                self.styles.canvas_fill = c;
                self.styles.changed = true;
            }
            Opt::BgGrad1 | Opt::BgGrad2 | Opt::BgColor => {
                let bg = &mut self.styles.bg;
                match o {
                    Opt::BgGrad1 => bg.grad1 = c,
                    Opt::BgGrad2 => bg.grad2 = c,
                    _ => bg.color = c,
                }
                self.styles.changed = true;
            }
            Opt::TextColor => self.apply_style(|s| s.text = c),
            _ => self.apply_style(|s| {
                s.rgb = [c[0], c[1], c[2]];
                s.alpha = c[3];
            }),
        }
    }

    /// The effect strength slider's range (MVM.TO:506-519), or the spotlight blur's.
    fn strength_range(&self, o: Opt) -> (f32, f32) {
        if o == Opt::SpotBlur {
            return (0.0, 200.0);
        }
        match self.current_tool() {
            Tool::Magnify => (1.0, 10.0),
            Tool::Spotlight => (1.0, 100.0),
            _ => (1.0, 200.0),
        }
    }

    /// The tool whose options the row shows: the selected shape's with Select.
    pub(super) fn current_tool(&self) -> Tool {
        if self.tool == Tool::Select {
            if let Some(i) = self.selected.and_then(|id| self.doc.get(id)) {
                return tool_of(&i.shape);
            }
        }
        self.tool
    }

    /// Asks the host for an image file. Escape closing the file dialog lets go of the key in
    /// the editor, which must not close it.
    fn ask_for_image(&mut self) {
        self.requests.push(Request::PickImage);
        self.chrome.esc_used = true;
    }

    /// The Insert image dialog (InsertImageDialogView): the modal scrim, a 380-wide panel with
    /// a header ("Insert image" and a close button) and three 58-high choices.
    pub(super) fn insert_dialog(&mut self, ui: &mut egui::Ui, full: ERect) {
        if self.insert_pending.is_none() {
            return;
        }
        let sx = Sx::of(self.dark);
        let mut choice = None;
        let mut cancel = false;
        egui::Area::new(ui.scope_id().with("insert-image")).order(egui::Order::Foreground).fixed_pos(full.min).fade_in(false).constrain(false).show(ui.ctx(), |ui| {
            let p = ui.painter().clone();
            // The scrim takes every press outside the panel.
            let _ = ui.interact(full, ui.scope_id().with("scrim"), Sense::click_and_drag());
            p.rect_filled(full, 0.0, Color32::from_black_alpha(0x80));
            let (w, header) = (380.0, 48.0);
            let body = 20.0 + 3.0 * 58.0 + 2.0 * 12.0 + 20.0;
            let panel = ERect::from_center_size(full.center(), vec2(w, header + body));
            let shadow = egui::epaint::Shadow { offset: [0, 8], blur: 24, spread: 0, color: Color32::from_black_alpha(0x50) };
            p.add(shadow.as_shape(panel, CornerRadius::same(4)));
            p.rect_filled(panel, CornerRadius::same(4), sx.bg_panel);
            let _ = ui.interact(panel, ui.scope_id().with("panel"), Sense::click());
            let head = ERect::from_min_size(panel.min, vec2(w, header));
            p.rect_filled(head, CornerRadius { nw: 4, ne: 4, sw: 0, se: 0 }, sx.bg_toolbar);
            p.line_segment([head.left_bottom(), head.right_bottom()], Stroke::new(1.0, sx.border));
            p.text(pos2(head.min.x + 14.0, head.center().y), Align2::LEFT_CENTER, "Insert image", theme::ui(15.0), sx.text);
            let close = ERect::from_min_size(pos2(head.max.x - 14.0 - 32.0, head.center().y - 16.0), vec2(32.0, 32.0));
            let resp = ui.interact(close, ui.scope_id().with("close"), Sense::click());
            if resp.hovered() {
                p.rect_filled(close, CornerRadius::same(4), sx.control_hover);
            }
            crate::icons::modern(&p, "app.close", close, 16.0, sx.text);
            cancel |= resp.clicked();
            let items = [
                (InsertAt::Centre, "app.locate", "Insert image in the center", "Keeps the current canvas size."),
                (InsertAt::Below, "app.arrow-down-to-line", "Insert image below", "Expands the canvas downward before adding the image."),
                (InsertAt::Right, "app.arrow-right-to-line", "Insert image on right side", "Expands the canvas to the right before adding the image."),
            ];
            let mut y = head.max.y + 20.0;
            for (how, icon, title, desc) in items {
                let r = ERect::from_min_size(pos2(panel.min.x + 20.0, y), vec2(w - 40.0, 58.0));
                let resp = ui.interact(r, ui.scope_id().with(("choice", how as u8)), Sense::click());
                p.rect_filled(r, CornerRadius::same(4), if resp.hovered() { sx.control_hover } else { sx.control });
                p.rect_stroke(r, CornerRadius::same(4), Stroke::new(1.0, sx.border), StrokeKind::Inside);
                crate::icons::modern(&p, icon, ERect::from_min_size(pos2(r.min.x + 14.0, r.center().y - 9.0), vec2(18.0, 18.0)), 18.0, sx.text);
                let tx = r.min.x + 14.0 + 18.0 + 12.0;
                p.text(pos2(tx, r.center().y - 1.0), Align2::LEFT_BOTTOM, title, theme::ui(13.0), sx.text);
                p.text(pos2(tx, r.center().y + 1.0), Align2::LEFT_TOP, desc, theme::ui(11.0), sx.text_secondary);
                if resp.clicked() {
                    choice = Some(how);
                }
                y = r.max.y + 12.0;
            }
            p.rect_stroke(panel, CornerRadius::same(4), Stroke::new(1.0, sx.border), StrokeKind::Inside);
        });
        if ui.input(|i| i.key_pressed(Key::Escape)) {
            cancel = true;
            self.chrome.esc_used = true;
        }
        if let Some(how) = choice {
            if let Some((img, centre)) = self.insert_pending.take() {
                self.place_image(img, how, centre);
            }
        } else if cancel {
            self.insert_pending = None;
        }
    }

    /// The emoji picker (EmojiPickerDialogView): 760 x 640 within the window, the search box
    /// and the group list on top, then the group's emoji (or the matches) as 52 x 52 tiles.
    pub(super) fn emoji_dialog(&mut self, ui: &mut egui::Ui, full: ERect) {
        let Some(mut picker) = self.emoji.take() else { return };
        let sx = Sx::of(self.dark);
        let (catalog, groups) = emoji_catalog();
        let group = groups.get(picker.group).cloned().unwrap_or_default();
        let list = lx_core::emoji::query(catalog, &group, &picker.search);
        let in_group = catalog.iter().filter(|e| e.group == group).count();
        let mut chosen: Option<String> = None;
        let mut close = false;
        let mut wanted = Vec::new();
        // Escape with the group list open closes only the list.
        let popup_was_open = ui.ctx().any_popup_open();
        egui::Area::new(ui.scope_id().with("emoji-picker")).order(egui::Order::Foreground).fixed_pos(full.min).fade_in(false).constrain(false).show(ui.ctx(), |ui| {
            let p = ui.painter().clone();
            let scrim = ui.interact(full, ui.scope_id().with("scrim"), Sense::click());
            p.rect_filled(full, 0.0, Color32::from_black_alpha(0x80));
            let size = vec2(760.0f32.min(full.width()), 640.0f32.min(full.height()));
            let panel = ERect::from_center_size(full.center(), size);
            let shadow = egui::epaint::Shadow { offset: [0, 6], blur: 18, spread: 0, color: Color32::from_black_alpha(0x40) };
            p.add(shadow.as_shape(panel, CornerRadius::same(4)));
            p.rect_filled(panel, CornerRadius::same(4), sx.bg_panel);
            let _ = ui.interact(panel, ui.scope_id().with("panel"), Sense::click());
            close |= scrim.clicked() && !scrim.interact_pointer_pos().is_some_and(|q| panel.contains(q));
            // The search box and the group list (220 wide, 12 apart).
            let top = ERect::from_min_size(panel.min + vec2(12.0, 12.0), vec2(panel.width() - 24.0, 32.0));
            let combo = ERect::from_min_max(pos2(top.max.x - 220.0, top.min.y), top.max);
            let search = ERect::from_min_max(top.min, pos2(combo.min.x - 12.0, top.max.y));
            ui.scope_builder(egui::UiBuilder::new().max_rect(search), |ui| {
                let hint = format!("Search emojis... ({in_group})");
                let resp = ui.add_sized(search.size(), egui::TextEdit::singleline(&mut picker.search).hint_text(hint).margin(vec2(10.0, 8.0)));
                if !picker.focused_once {
                    resp.request_focus();
                    picker.focused_once = true;
                }
            });
            ui.scope_builder(egui::UiBuilder::new().max_rect(combo), |ui| {
                egui::ComboBox::from_id_salt("emoji-group").width(combo.width()).height(400.0).selected_text(group.as_str()).show_ui(ui, |ui| {
                    for (k, g) in groups.iter().enumerate() {
                        ui.selectable_value(&mut picker.group, k, g.as_str());
                    }
                });
            });
            // The tiles.
            let body = ERect::from_min_max(pos2(panel.min.x + 12.0, top.max.y + 8.0), panel.max - vec2(12.0, 12.0));
            if list.is_empty() {
                let c = body.center();
                p.text(pos2(c.x, c.y - 30.0), Align2::CENTER_CENTER, "No emojis match this search.", theme::ui(13.0), sx.text);
                p.text(pos2(c.x, c.y - 10.0), Align2::CENTER_CENTER, "Try a different keyword.", theme::ui(11.0), sx.text_secondary);
                let tw = p.layout_no_wrap("Cancel".into(), theme::ui(13.0), sx.text).size().x;
                let b = ERect::from_center_size(pos2(c.x, c.y + 26.0), vec2(tw + 40.0, 32.0));
                let resp = ui.interact(b, ui.scope_id().with("cancel"), Sense::click());
                p.rect_filled(b, CornerRadius::same(4), if resp.hovered() { sx.control_hover } else { sx.control });
                p.rect_stroke(b, CornerRadius::same(4), Stroke::new(1.0, sx.border), StrokeKind::Inside);
                p.text(b.center(), Align2::CENTER_CENTER, "Cancel", theme::ui(13.0), sx.text);
                close |= resp.clicked();
            } else {
                let cell = 56.0;
                let cols = ((body.width() / cell).floor() as usize).max(1);
                let rows = list.len().div_ceil(cols);
                ui.scope_builder(egui::UiBuilder::new().max_rect(body), |ui| {
                    egui::ScrollArea::vertical().id_salt(("emoji-tiles", picker.group)).auto_shrink([false, false]).show_rows(ui, cell, rows, |ui, range| {
                        for row in range {
                            ui.horizontal(|ui| {
                                ui.spacing_mut().item_spacing = vec2(0.0, 0.0);
                                for e in list.iter().skip(row * cols).take(cols) {
                                    let (r, resp) = ui.allocate_exact_size(vec2(cell, cell), Sense::click());
                                    let tile = r.shrink(2.0);
                                    if resp.hovered() {
                                        ui.painter().rect_filled(tile, CornerRadius::same(6), sx.control_hover);
                                    }
                                    match self.emoji_previews.get(&e.unicode) {
                                        Some(Some(tex)) => {
                                            ui.painter().image(*tex, ERect::from_center_size(tile.center(), vec2(48.0, 48.0)), ERect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0)), Color32::WHITE);
                                        }
                                        Some(None) => {}
                                        None => wanted.push(e.unicode.clone()),
                                    }
                                    if resp.clicked() {
                                        chosen = Some(e.unicode.clone());
                                    }
                                    resp.on_hover_text(e.name.as_str());
                                }
                            });
                        }
                    });
                });
            }
            p.rect_stroke(panel, CornerRadius::same(4), Stroke::new(1.0, sx.border), StrokeKind::Inside);
        });
        self.emoji_wanted = wanted;
        if ui.input(|i| i.key_pressed(Key::Escape)) {
            close |= !popup_was_open;
            self.chrome.esc_used = true;
        }
        if let Some(code) = chosen {
            let centre = self.monitor_centre(ui.ctx().pixels_per_point());
            self.insert_emoji(&code, centre);
        } else if !close {
            self.emoji = Some(picker);
        }
    }

    /// Auto size switched on: the selected balloon fits its text now.
    fn fit_selected_balloon(&mut self, ui: &egui::Ui) {
        let Some(id) = self.selected else { return };
        let text = match self.doc.get(id).map(|i| &i.shape) {
            Some(Shape::Balloon { text, .. }) => text.clone(),
            _ => return,
        };
        let text = self.text.as_ref().filter(|t| t.balloon && t.id == Some(id)).map(|t| t.buf.clone()).unwrap_or(text);
        let painter = ui.painter().clone();
        self.fit_balloon(id, &text, |st, text| {
            let g = painter.layout_no_wrap(if text.is_empty() { " ".into() } else { text.to_string() }, text_font_of(st, 1.0), Color32::WHITE);
            (if text.is_empty() { 0.0 } else { g.size().x }, g.size().y)
        });
    }

    /// The Background panel (BackgroundSettingsPanel): 282 wide on the left; a 250-wide column
    /// with margin 16.
    fn background_panel(&mut self, ui: &mut egui::Ui, full: ERect, sx: &Sx) {
        use lx_core::background::{rgb, GRADIENTS, RATIOS};
        if !self.bg_open {
            return;
        }
        let panel = ERect::from_min_size(full.min, vec2(282.0, full.height()));
        let p = ui.painter().clone();
        p.rect_filled(panel, 0.0, sx.bg_panel);
        p.line_segment([panel.right_top(), panel.right_bottom()], Stroke::new(1.0, sx.border));
        let _ = ui.interact(panel, ui.scope_id().with("bg-panel"), Sense::click_and_drag());
        self.chrome.covers.push(panel);
        // Disabled only when the current image was searched and had no uniform border.
        let detected = self.bg_insets.as_ref().is_none_or(|(b, r)| !Arc::ptr_eq(b, &self.base) || r.is_some());
        let mut o = self.styles.bg.clone();
        let mut ratio = self.bg_ratio;
        let mut popup: Option<(Opt, ERect)> = None;
        let mut browse = false;
        let inner = panel.shrink(16.0);
        ui.scope_builder(egui::UiBuilder::new().max_rect(inner), |ui| {
            egui::ScrollArea::vertical().auto_shrink([false, false]).show(ui, |ui| {
                ui.set_width(250.0);
                ui.spacing_mut().item_spacing.y = 8.0;
                ui.label(egui::RichText::new("Background").size(20.0).color(sx.accent));
                ui.add_space(8.0);
                let slider = |ui: &mut egui::Ui, label: &str, v: &mut f32, max: f32| {
                    ui.horizontal(|ui| {
                        ui.label(egui::RichText::new(label).size(13.0).color(sx.text));
                        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                            ui.label(egui::RichText::new(format!("{v:.0} px")).size(12.0).color(sx.text_secondary));
                        });
                    });
                    ui.spacing_mut().slider_width = 250.0;
                    ui.add(egui::Slider::new(v, 0.0..=max).show_value(false));
                };
                slider(ui, "Margin", &mut o.margin, 200.0);
                slider(ui, "Padding", &mut o.padding, 200.0);
                ui.add_enabled(detected, egui::Checkbox::new(&mut o.smart, "Smart padding"));
                slider(ui, "Rounded Corner", &mut o.radius, 50.0);
                slider(ui, "Shadow Radius", &mut o.shadow, 100.0);
                ui.label(egui::RichText::new("Ratio").size(13.0).color(sx.text));
                egui::Grid::new("bg-ratio").spacing(vec2(4.0, 4.0)).show(ui, |ui| {
                    for (k, (name, _)) in RATIOS.iter().enumerate() {
                        let (r, resp) = ui.allocate_exact_size(vec2(80.0, 30.0), Sense::click());
                        let on = ratio == k;
                        ui.painter().rect_filled(r, CornerRadius::same(4), if on { sx.accent } else if resp.hovered() { sx.control_hover } else { sx.control });
                        ui.painter().rect_stroke(r, CornerRadius::same(4), Stroke::new(1.0, sx.border), StrokeKind::Inside);
                        ui.painter().text(r.center(), Align2::CENTER_CENTER, *name, theme::ui(13.0), if on { sx.on_accent } else { sx.text });
                        if resp.clicked() {
                            ratio = k;
                        }
                        if k % 3 == 2 {
                            ui.end_row();
                        }
                    }
                });
                ui.label(egui::RichText::new("Background").size(13.0).color(sx.text));
                egui::ComboBox::from_id_salt("bg-kind").width(250.0).selected_text(o.kind.clone()).show_ui(ui, |ui| {
                    for k in ["Gradient", "Color", "Transparent", "Image", "Wallpaper"] {
                        ui.selectable_value(&mut o.kind, k.to_string(), k);
                    }
                });
                match o.kind.as_str() {
                    "Gradient" => {
                        // The preview with its two colour buttons.
                        let (r, _) = ui.allocate_exact_size(vec2(250.0, 44.0), Sense::hover());
                        let mut mesh = egui::Mesh::default();
                        let c = |v: [u8; 4]| Color32::from_rgba_unmultiplied(v[0], v[1], v[2], v[3]);
                        mesh.colored_vertex(r.left_top(), c(o.grad1));
                        mesh.colored_vertex(r.right_top(), c(o.grad2));
                        mesh.colored_vertex(r.right_bottom(), c(o.grad2));
                        mesh.colored_vertex(r.left_bottom(), c(o.grad1));
                        mesh.add_triangle(0, 1, 2);
                        mesh.add_triangle(0, 2, 3);
                        ui.painter().add(mesh);
                        for (opt, at) in [(Opt::BgGrad1, r.left_center() + vec2(22.0, 0.0)), (Opt::BgGrad2, r.right_center() - vec2(22.0, 0.0))] {
                            let b = ERect::from_center_size(at, vec2(28.0, 28.0));
                            let resp = ui.interact(b, ui.scope_id().with(("bg-colour", opt as u8)), Sense::click());
                            ui.painter().rect_filled(b, CornerRadius::same(4), c(if opt == Opt::BgGrad1 { o.grad1 } else { o.grad2 }));
                            ui.painter().rect_stroke(b, CornerRadius::same(4), Stroke::new(2.0, Color32::WHITE), StrokeKind::Inside);
                            if resp.clicked() {
                                popup = Some((opt, b));
                            }
                            resp.on_hover_text(opt.tooltip());
                        }
                        // The 60 presets, 46 wide.
                        egui::Grid::new("bg-presets").spacing(vec2(5.0, 5.0)).show(ui, |ui| {
                            for (k, (name, a, b)) in GRADIENTS.iter().enumerate() {
                                let (r, resp) = ui.allocate_exact_size(vec2(46.0, 30.0), Sense::click());
                                let mut mesh = egui::Mesh::default();
                                mesh.colored_vertex(r.left_top(), c(rgb(*a)));
                                mesh.colored_vertex(r.right_top(), c(rgb(*b)));
                                mesh.colored_vertex(r.right_bottom(), c(rgb(*b)));
                                mesh.colored_vertex(r.left_bottom(), c(rgb(*a)));
                                mesh.add_triangle(0, 1, 2);
                                mesh.add_triangle(0, 2, 3);
                                ui.painter().add(mesh);
                                if resp.hovered() {
                                    ui.painter().rect_stroke(r, CornerRadius::same(2), Stroke::new(2.0, Color32::WHITE), StrokeKind::Inside);
                                }
                                if resp.clicked() {
                                    o.grad1 = rgb(*a);
                                    o.grad2 = rgb(*b);
                                    o.kind = "Gradient".into();
                                }
                                resp.on_hover_text(*name);
                                if k % 5 == 4 {
                                    ui.end_row();
                                }
                            }
                        });
                    }
                    "Color" => {
                        ui.horizontal(|ui| {
                            let (b, resp) = ui.allocate_exact_size(vec2(36.0, 28.0), Sense::click());
                            ui.painter().rect_filled(b, CornerRadius::same(4), Color32::from_rgba_unmultiplied(o.color[0], o.color[1], o.color[2], o.color[3]));
                            ui.painter().rect_stroke(b, CornerRadius::same(4), Stroke::new(1.0, sx.border), StrokeKind::Inside);
                            if resp.clicked() {
                                popup = Some((Opt::BgColor, b));
                            }
                            ui.label(egui::RichText::new("Edit background color").size(13.0).color(sx.text));
                        });
                    }
                    "Image" => {
                        if ui.button("Browse background image...").clicked() {
                            browse = true;
                        }
                        ui.label(egui::RichText::new("Background image").size(13.0).color(sx.text));
                        ui.label(egui::RichText::new(if o.image.is_empty() { "-" } else { o.image.as_str() }).size(11.0).color(sx.text_secondary));
                    }
                    _ => {}
                }
            });
        });
        if o != self.styles.bg {
            self.styles.bg = o;
            self.styles.changed = true;
        }
        self.bg_ratio = ratio;
        if let Some((opt, r)) = popup {
            self.chrome.option_popup = if self.chrome.option_popup.is_some_and(|(x, _)| x == opt) { None } else { Some((opt, r)) };
        }
        if browse {
            self.requests.push(Request::PickBackground);
            self.chrome.esc_used = true;
        }
    }

    /// The Canvas size item or X: opens the tool, or applies it when open.
    fn toggle_sizing(&mut self) {
        if self.sizing.is_some() {
            self.pending_sizing_apply = true;
            return;
        }
        self.commit_text();
        self.drag = None;
        self.selected = None;
        let frame = self.doc.output_rect();
        // A big image is zoomed out so every edge and handle shows (fit to 70% of the view).
        let mut saved_zoom = None;
        if let Some((xf, area)) = self.view {
            let fit = (area.width() * 0.7 / frame.w as f32).min(area.height() * 0.7 / frame.h as f32);
            if fit < xf.scale * 0.99 {
                let zoom = (((self.zoom * fit / xf.scale) * 100.0).floor() / 100.0).max(0.25);
                if zoom < self.zoom {
                    saved_zoom = Some((self.zoom, self.fit, self.pan));
                    self.zoom = zoom;
                    self.fit = false;
                    self.pan = Vec2::ZERO;
                }
            }
        }
        self.sizing = Some(Sizing { frame, drag: None, saved_zoom });
    }

    /// Closes the Canvas size tool without a change, putting the zoom back.
    pub(super) fn close_sizing(&mut self) {
        self.pending_sizing_apply = false;
        if let Some(s) = self.sizing.take() {
            if let Some((zoom, fit, pan)) = s.saved_zoom {
                self.zoom = zoom;
                self.fit = fit;
                self.pan = pan;
            }
        }
        if self.chrome.option_popup.is_some_and(|(o, _)| o == Opt::CanvasFill) {
            self.chrome.option_popup = None;
        }
    }

    /// Apply: the frame becomes the canvas (added space filled with the fill colour, the rest
    /// cut); the new top-left stays where it was on screen. Nothing changed: just closes.
    fn apply_sizing(&mut self, ui: &egui::Ui) {
        let Some(s) = self.sizing.as_ref() else { return };
        let frame = s.frame;
        let saved = s.saved_zoom;
        let before = self.doc.output_rect();
        let anchor = self.view.map(|(xf, _)| xf.p(Pt::new(frame.x as f32, frame.y as f32)));
        self.sizing = None;
        if self.chrome.option_popup.is_some_and(|(o, _)| o == Opt::CanvasFill) {
            self.chrome.option_popup = None;
        }
        if frame == before {
            if let Some((zoom, fit, pan)) = saved {
                self.zoom = zoom;
                self.fit = fit;
                self.pan = pan;
            }
            return;
        }
        let fill = self.styles.canvas_fill;
        let all = Rect::new(0, 0, self.base.width() as i32, self.base.height() as i32);
        self.set_canvas(frame, fill, all);
        self.reset_view();
        self.fit = false;
        if let Some((zoom, fit, _)) = saved {
            // Back to the zoom the user had (refitted if it was fitted).
            self.zoom = zoom;
            self.fit = fit;
            self.pan = Vec2::ZERO;
        } else if let (Some(anchor), Some((_, area))) = (anchor, self.view) {
            // origin = centre - size / 2 + pan, so the new top-left lands on the anchor.
            let ppp = ui.ctx().pixels_per_point();
            let size = vec2(self.base.width() as f32, self.base.height() as f32) * (self.zoom / ppp);
            self.pan = anchor - (area.center() - size / 2.0);
        }
    }

    /// The Canvas size tool on the canvas: added space shown filled, what will be cut
    /// darkened, the frame and its 8 handles, the size panel; edge drags, Apply and Cancel.
    pub(super) fn sizing_ui(&mut self, ui: &mut egui::Ui, resp: &egui::Response, canvas: ERect, xf: Xf) {
        if self.pending_sizing_apply {
            self.pending_sizing_apply = false;
            self.apply_sizing(ui);
            return;
        }
        let sx = Sx::of(self.dark);
        let painter = ui.painter().with_clip_rect(canvas);
        let Some(s) = self.sizing.as_ref() else { return };
        let f = s.frame;
        let screen = |r: Rect| ERect::from_min_max(xf.p(Pt::new(r.x as f32, r.y as f32)), xf.p(Pt::new(r.right() as f32, r.bottom() as f32)));
        let image = screen(Rect::new(0, 0, self.base.width() as i32, self.base.height() as i32));
        let frame = screen(f);
        // Added space: the fill (transparent shows the checkerboard); cut: darkened.
        let fill = self.styles.canvas_fill;
        for r in subtract(frame, image) {
            if fill[3] == 0 {
                checkerboard(&painter.with_clip_rect(r.intersect(canvas)), r, self.dark);
            } else {
                painter.rect_filled(r, 0.0, rgba(fill));
            }
        }
        for r in subtract(image, frame) {
            painter.rect_filled(r, 0.0, Color32::from_black_alpha(140));
        }
        // The frame: 2 px accent over a 4 px halo that stands out from it.
        let lum = |c: Color32| (0.299 * c.r() as f32 + 0.587 * c.g() as f32 + 0.114 * c.b() as f32) / 255.0;
        let halo = if lum(sx.accent) > 0.5 { Color32::BLACK } else { Color32::WHITE };
        painter.rect_stroke(frame.expand(1.0), 0.0, Stroke::new(4.0, halo), StrokeKind::Middle);
        painter.rect_stroke(frame, 0.0, Stroke::new(2.0, sx.accent), StrokeKind::Middle);
        let node_fill = if (lum(sx.accent) - 1.0).abs() < 0.3 { halo } else { Color32::WHITE };
        let c = frame.center();
        let nodes = [frame.left_top(), pos2(c.x, frame.min.y), frame.right_top(), pos2(frame.max.x, c.y), frame.right_bottom(), pos2(c.x, frame.max.y), frame.left_bottom(), pos2(frame.min.x, c.y)];
        for n in nodes {
            let r = ERect::from_center_size(n, vec2(12.0, 12.0));
            painter.rect_filled(r, CornerRadius::same(2), node_fill);
            painter.rect_stroke(r, CornerRadius::same(2), Stroke::new(2.0, sx.accent), StrokeKind::Inside);
        }

        // The panel: the size, the fill colour, Apply and Cancel.
        let size_text = format!("{} \u{d7} {}", f.w, f.h);
        let size_w = painter.layout_no_wrap(size_text.clone(), theme::semibold(13.0), sx.text).size().x.max(96.0);
        let bw = |t: &str| painter.layout_no_wrap(t.to_string(), theme::ui(13.0), sx.text).size().x + 28.0;
        let (apply_w, cancel_w) = (bw("Apply"), bw("Cancel"));
        let (h, gap) = (30.0, 8.0);
        let pw = 10.0 + size_w + gap + 60.0 + gap + apply_w + gap + cancel_w + 10.0;
        let ph = h + 12.0;
        // Kept clear of the top toolbar (and its options row) and the bottom toolbar.
        let window = ui.max_rect();
        let full = ERect::from_min_max(pos2(window.min.x, window.min.y + 92.0), pos2(window.max.x, window.max.y - 56.0));
        let mut y = frame.max.y + 14.0;
        if y + ph > full.max.y - 8.0 {
            y = frame.min.y - 14.0 - ph;
        }
        if y < full.min.y + 8.0 {
            y = full.max.y - ph - 8.0;
        }
        let x = (frame.center().x - pw / 2.0).clamp(full.min.x + 8.0, (full.max.x - pw - 8.0).max(full.min.x + 8.0));
        let y = y.clamp(full.min.y + 8.0, (full.max.y - ph - 8.0).max(full.min.y + 8.0));
        let panel = ERect::from_min_size(pos2(x, y), vec2(pw, ph));
        let p = ui.painter().clone();
        p.rect_filled(panel, CornerRadius::same(6), sx.bg_toolbar);
        p.rect_stroke(panel, CornerRadius::same(6), Stroke::new(1.0, sx.border), StrokeKind::Inside);
        let _ = ui.interact(panel, ui.scope_id().with("sizing-panel"), Sense::click());
        let mut bx = panel.min.x + 10.0;
        let by = panel.min.y + 6.0;
        p.text(pos2(bx, panel.center().y), Align2::LEFT_CENTER, size_text, theme::semibold(13.0), sx.text);
        bx += size_w + gap;
        // The colour dropdown.
        let cr = ERect::from_min_size(pos2(bx, by), vec2(60.0, h));
        let cresp = ui.interact(cr, ui.scope_id().with("sizing-fill"), Sense::click());
        let open = self.chrome.option_popup.is_some_and(|(o, _)| o == Opt::CanvasFill);
        p.rect_filled(cr, CornerRadius::same(4), if cresp.hovered() || open { sx.control_hover } else { sx.control });
        p.rect_stroke(cr, CornerRadius::same(4), Stroke::new(1.0, sx.border), StrokeKind::Inside);
        let sw = ERect::from_min_size(pos2(cr.min.x + 8.0, cr.center().y - 10.0), vec2(20.0, 20.0));
        checkerboard(&p.with_clip_rect(sw), sw, self.dark);
        p.rect_filled(sw, CornerRadius::same(4), rgba(fill));
        chevron(&p, pos2(cr.max.x - 11.0, cr.center().y), sx.text_secondary);
        if cresp.clicked() {
            self.chrome.option_popup = if open { None } else { Some((Opt::CanvasFill, cr)) };
        }
        cresp.on_hover_text(Opt::CanvasFill.tooltip());
        bx += 60.0 + gap;
        let ar = ERect::from_min_size(pos2(bx, by), vec2(apply_w, h));
        let aresp = ui.interact(ar, ui.scope_id().with("sizing-apply"), Sense::click());
        p.rect_filled(ar, CornerRadius::same(4), if aresp.hovered() { sx.control_hover } else { sx.bg_popup });
        p.rect_stroke(ar, CornerRadius::same(4), Stroke::new(1.0, sx.border), StrokeKind::Inside);
        p.text(ar.center(), Align2::CENTER_CENTER, "Apply", theme::ui(13.0), sx.text);
        bx += apply_w + gap;
        let kr = ERect::from_min_size(pos2(bx, by), vec2(cancel_w, h));
        let kresp = ui.interact(kr, ui.scope_id().with("sizing-cancel"), Sense::click());
        p.rect_filled(kr, CornerRadius::same(4), if kresp.hovered() { sx.control_hover } else { sx.control });
        p.rect_stroke(kr, CornerRadius::same(4), Stroke::new(1.0, sx.border), StrokeKind::Inside);
        p.text(kr.center(), Align2::CENTER_CENTER, "Cancel", theme::ui(13.0), sx.text);
        if aresp.clicked() {
            return self.apply_sizing(ui);
        }
        if kresp.clicked() {
            return self.close_sizing();
        }

        // Edge drags: a press within 10 of an edge or corner moves those edges, rounded to whole
        // image pixels, 1..30000 per side.
        let edges_at = |q: Pos2| -> u8 {
            let near = 10.0;
            let (inx, iny) = (q.x >= frame.min.x - near && q.x <= frame.max.x + near, q.y >= frame.min.y - near && q.y <= frame.max.y + near);
            let mut e = 0;
            if iny && (q.x - frame.min.x).abs() <= near {
                e |= 1;
            } else if iny && (q.x - frame.max.x).abs() <= near {
                e |= 4;
            }
            if inx && (q.y - frame.min.y).abs() <= near {
                e |= 2;
            } else if inx && (q.y - frame.max.y).abs() <= near {
                e |= 8;
            }
            e
        };
        let hover_edges = resp.hover_pos().filter(|q| !panel.contains(*q)).map(edges_at).unwrap_or(0);
        let drag_edges = self.sizing.as_ref().and_then(|s| s.drag.map(|d| d.0));
        let shown = drag_edges.unwrap_or(hover_edges);
        if shown != 0 {
            ui.ctx().set_cursor_icon(match shown {
                1 | 4 => egui::CursorIcon::ResizeHorizontal,
                2 | 8 => egui::CursorIcon::ResizeVertical,
                3 | 12 => egui::CursorIcon::ResizeNwSe,
                _ => egui::CursorIcon::ResizeNeSw,
            });
        }
        let middle = ui.input(|i| i.pointer.middle_down());
        if middle && resp.dragged() {
            self.pan += resp.drag_delta();
            self.fit = false;
            return;
        }
        // A press meant for a toolbar, menu or popup does not move the frame.
        if resp.drag_started_by(egui::PointerButton::Primary) && !self.chrome.press_blocked {
            if let Some(q) = ui.input(|i| i.pointer.press_origin()).filter(|q| !panel.contains(*q)) {
                let e = edges_at(q);
                if let Some(s) = self.sizing.as_mut() {
                    s.drag = (e != 0).then_some((e, f, q));
                }
            }
        }
        if resp.dragged_by(egui::PointerButton::Primary) {
            if let (Some(cur), Some(s)) = (resp.interact_pointer_pos(), self.sizing.as_mut()) {
                if let Some((e, start, press)) = s.drag {
                    let d = (cur - press) / xf.scale;
                    s.frame = resize_frame(start, e, d);
                }
            }
        }
        if resp.drag_stopped() {
            if let Some(s) = self.sizing.as_mut() {
                s.drag = None;
            }
        }
        // Right click cancels; a double-click away from the frame's edges applies.
        if resp.secondary_clicked() {
            return self.close_sizing();
        }
        if resp.double_clicked() && resp.interact_pointer_pos().is_some_and(|q| edges_at(q) == 0 && !panel.contains(q)) {
            self.apply_sizing(ui);
        }
    }

    /// The cursor type the picker shows: a selected cursor's, else the remembered one.
    fn cursor_kind(&self) -> u8 {
        match self.selected.and_then(|id| self.doc.get(id)).map(|i| &i.shape) {
            Some(Shape::Picture { kind: annotate::PictureKind::Cursor(k), .. }) => *k,
            _ => self.styles.cursor,
        }
    }

    /// A cursor type's preview fitted into `r` less 2 on each side, centred (CursorTypePreviewBitmap).
    fn cursor_preview(&self, painter: &egui::Painter, r: ERect, kind: u8) {
        if let Some((tex, size)) = self.cursor_previews.get(&kind) {
            let s = ((r.width() - 4.0) / size.x).min((r.height() - 4.0) / size.y);
            painter.image(*tex, ERect::from_center_size(r.center(), *size * s), ERect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0)), Color32::WHITE);
        }
    }

    /// The cursor type list: rows of 32 (the name in 14, the preview on the right), scrolling
    /// when it does not fit below the button.
    fn cursor_type_popup(&mut self, ui: &mut egui::Ui, sx: &Sx, anchor: ERect) {
        let (w, row) = (180.0, 32.0);
        let n = annotate::CURSOR_TYPES.len();
        let room = (ui.ctx().content_rect().max.y - anchor.max.y - 12.0).max(4.0 * row);
        let h = (n as f32 * row + 12.0).min(room);
        let panel = ERect::from_min_size(pos2(anchor.min.x, anchor.max.y + 4.0), vec2(w, h));
        let current = self.cursor_kind();
        let mut chosen = None;
        egui::Area::new(ui.scope_id().with("cursor-popup")).order(egui::Order::Foreground).fixed_pos(panel.min).fade_in(false).constrain(false).show(ui.ctx(), |ui| {
            let painter = ui.painter().clone();
            let shadow = egui::epaint::Shadow { offset: [0, 4], blur: 16, spread: 0, color: Color32::from_black_alpha(0x40) };
            painter.add(shadow.as_shape(panel, CornerRadius::same(4)));
            painter.rect_filled(panel, CornerRadius::same(4), sx.control);
            painter.rect_stroke(panel, CornerRadius::same(4), Stroke::new(1.0, sx.border), StrokeKind::Inside);
            ui.set_clip_rect(panel.shrink(1.0));
            ui.set_min_size(panel.size());
            let inner = panel.shrink(6.0);
            ui.scope_builder(egui::UiBuilder::new().max_rect(inner), |ui| {
                egui::ScrollArea::vertical().max_height(inner.height()).auto_shrink([false, false]).show(ui, |ui| {
                    for k in 0..n {
                        let (r, resp) = ui.allocate_exact_size(vec2(inner.width(), row), Sense::click());
                        let p = ui.painter();
                        if resp.hovered() {
                            p.rect_filled(r, CornerRadius::same(4), sx.control_hover);
                        }
                        if k as u8 == current {
                            p.rect_stroke(r, CornerRadius::same(4), Stroke::new(1.0, sx.accent), StrokeKind::Inside);
                        }
                        let name = annotate::CURSOR_TYPES[k].1;
                        p.text(pos2(r.min.x + 8.0, r.center().y), Align2::LEFT_CENTER, name, theme::ui(14.0), sx.text);
                        self.cursor_preview(p, ERect::from_min_size(pos2(r.max.x - 8.0 - 24.0, r.center().y - 12.0), vec2(24.0, 24.0)), k as u8);
                        if resp.clicked() {
                            chosen = Some(k as u8);
                        }
                        resp.on_hover_text(name);
                    }
                });
            });
        });
        if let Some(k) = chosen {
            self.set_cursor_type(k);
            self.chrome.option_popup = None;
        }
        let (escape, outside) = ui.input(|i| (i.key_pressed(Key::Escape), i.pointer.any_pressed() && i.pointer.interact_pos().is_some_and(|p| !panel.contains(p) && !anchor.contains(p))));
        if escape || outside {
            self.chrome.option_popup = None;
        }
    }

    /// The open tool option popup: colours, thickness or font size (popup-border, below, 4 apart).
    fn option_popups(&mut self, ui: &mut egui::Ui, sx: &Sx) {
        let Some((opt, anchor)) = self.chrome.option_popup else { return };
        if opt == Opt::CursorType {
            return self.cursor_type_popup(ui, sx, anchor);
        }
        let (cols, cell, n) = match opt {
            Opt::Thickness => (5, 32.0, THICKNESSES.len()),
            Opt::CornerRadius => (5, 36.0, RADII.len()),
            Opt::FontSize => (1, 32.0, FONT_SIZES.len()),
            Opt::BorderStyle => (1, 32.0, annotate::Dash::ALL.len()),
            Opt::ArrowStyle => (1, 32.0, annotate::ArrowHead::ALL.len()),
            // The palette, then transparent.
            _ => (6, 28.0, COLORS.len() + 1),
        };
        let rows = n.div_ceil(cols);
        let list = matches!(opt, Opt::FontSize | Opt::BorderStyle | Opt::ArrowStyle);
        let w = match opt {
            Opt::FontSize => 90.0,
            Opt::BorderStyle | Opt::ArrowStyle => 168.0,
            _ => cols as f32 * (cell + 4.0) + 12.0,
        };
        let h = rows as f32 * (cell + 4.0) + 12.0;
        let panel = ERect::from_min_size(pos2(anchor.min.x, anchor.max.y + 4.0), vec2(w, h));
        let mut chosen = None;
        egui::Area::new(ui.scope_id().with("opt-popup")).order(egui::Order::Foreground).fixed_pos(panel.min).fade_in(false).constrain(false).show(ui.ctx(), |ui| {
            let painter = ui.painter().clone();
            let shadow = egui::epaint::Shadow { offset: [0, 4], blur: 16, spread: 0, color: Color32::from_black_alpha(0x40) };
            painter.add(shadow.as_shape(panel, CornerRadius::same(4)));
            painter.rect_filled(panel, CornerRadius::same(4), sx.control);
            painter.rect_stroke(panel, CornerRadius::same(4), Stroke::new(1.0, sx.border), StrokeKind::Inside);
            ui.allocate_rect(panel, Sense::click());
            for k in 0..n {
                let (c, rw) = (k % cols, k / cols);
                let cw = if list { w - 12.0 } else { cell };
                let r = ERect::from_min_size(pos2(panel.min.x + 6.0 + c as f32 * (cell + 4.0), panel.min.y + 6.0 + rw as f32 * (cell + 4.0)), vec2(cw, cell));
                let resp = ui.interact(r, ui.scope_id().with(("opt-cell", k)), Sense::click());
                if resp.hovered() {
                    painter.rect_filled(r, CornerRadius::same(4), sx.control_hover);
                }
                match opt {
                    Opt::Thickness => {
                        painter.circle_filled(r.center(), THICKNESSES[k] / 2.0, sx.text);
                        if (self.style.width - THICKNESSES[k]).abs() < 0.5 {
                            painter.rect_stroke(r, CornerRadius::same(4), Stroke::new(1.0, sx.accent), StrokeKind::Inside);
                        }
                        if resp.clicked() {
                            chosen = Some(k);
                        }
                        resp.on_hover_text(format!("{:.0} px", THICKNESSES[k]));
                    }
                    Opt::FontSize => {
                        painter.text(pos2(r.min.x + 8.0, r.center().y), Align2::LEFT_CENTER, format!("{:.0}", FONT_SIZES[k]), theme::ui(13.0), sx.text);
                        if resp.clicked() {
                            chosen = Some(k);
                        }
                    }
                    Opt::CornerRadius => {
                        painter.text(r.center(), Align2::CENTER_CENTER, format!("{:.0}", RADII[k]), theme::ui(13.0), sx.text);
                        if (self.style.radius - RADII[k]).abs() < 0.5 {
                            painter.rect_stroke(r, CornerRadius::same(4), Stroke::new(1.0, sx.accent), StrokeKind::Inside);
                        }
                        if resp.clicked() {
                            chosen = Some(k);
                        }
                    }
                    Opt::BorderStyle => {
                        let d = annotate::Dash::ALL[k];
                        let a = pos2(r.min.x + 8.0, r.center().y);
                        stroke_path(&painter, &[a, a + vec2(36.0, 0.0)], false, Stroke::new(2.0, sx.text), d, false);
                        let name = match d { annotate::Dash::DashDot => "Dash Dot", annotate::Dash::DashDotDot => "Dash Dot Dot", other => other.name() };
                        painter.text(pos2(r.min.x + 54.0, r.center().y), Align2::LEFT_CENTER, name, theme::ui(13.0), sx.text);
                        if resp.clicked() {
                            chosen = Some(k);
                        }
                    }
                    Opt::ArrowStyle => {
                        let style = annotate::ArrowHead::ALL[k];
                        arrow_preview(&painter, ERect::from_min_size(pos2(r.min.x + 8.0, r.center().y - 7.0), vec2(36.0, 14.0)), style, sx.text);
                        painter.text(pos2(r.min.x + 54.0, r.center().y), Align2::LEFT_CENTER, style.name(), theme::ui(13.0), sx.text);
                        if resp.clicked() {
                            chosen = Some(k);
                        }
                    }
                    _ => {
                        let sw = r.shrink(2.0);
                        let current = self.colour_of(opt);
                        let c = if k < COLORS.len() { [COLORS[k][0], COLORS[k][1], COLORS[k][2], 255] } else { [0xFF, 0xFF, 0xFF, 0] };
                        checkerboard(&painter.with_clip_rect(sw), sw, self.dark);
                        painter.rect_filled(sw, CornerRadius::same(4), rgba(c));
                        let on = current == c || (c[3] == 0 && current[3] == 0);
                        painter.rect_stroke(sw, CornerRadius::same(4), Stroke::new(if on { 2.0 } else { 1.0 }, if on { sx.text } else { sx.border }), StrokeKind::Outside);
                        if resp.clicked() {
                            chosen = Some(k);
                        }
                        resp.on_hover_text(if c[3] == 0 { "Transparent".to_string() } else { format!("#{:02X}{:02X}{:02X}", c[0], c[1], c[2]) });
                    }
                }
            }
        });
        if let Some(k) = chosen {
            match opt {
                Opt::Thickness => self.apply_style(|s| s.width = THICKNESSES[k]),
                Opt::FontSize => self.apply_style(|s| s.size = FONT_SIZES[k]),
                Opt::CornerRadius => self.apply_style(|s| s.radius = RADII[k]),
                Opt::BorderStyle => self.apply_style(|s| s.dash = annotate::Dash::ALL[k]),
                Opt::ArrowStyle => self.apply_style(|s| s.arrow = annotate::ArrowHead::ALL[k]),
                _ => {
                    let c = if k < COLORS.len() { [COLORS[k][0], COLORS[k][1], COLORS[k][2], 255] } else { [0xFF, 0xFF, 0xFF, 0] };
                    self.set_colour(opt, c);
                }
            }
            self.chrome.option_popup = None;
        }
        let (escape, outside) = ui.input(|i| (i.key_pressed(Key::Escape), i.pointer.any_pressed() && i.pointer.interact_pos().is_some_and(|p| !panel.contains(p) && !anchor.contains(p))));
        if escape || outside {
            self.chrome.option_popup = None;
        }
    }

    /// The bottom toolbar: zoom, Continue and Cancel, Copy, Save, Save as, Pin, Print, Upload,
    /// then LawyerX's text recognition and sensitive-information finder.
    fn bottom_toolbar(&mut self, ui: &mut egui::Ui, full: ERect, sx: &Sx) {
        #[derive(Clone, Copy)]
        enum B {
            Zoom,
            Sep,
            Task,
            Out(&'static str, &'static str, Option<Request>),
            Ocr,
            Sensitive,
        }
        let items = [
            B::Zoom,
            B::Sep,
            B::Task,
            B::Out("clipboard", "Copy image to clipboard (Ctrl+C)", Some(Request::Copy { close: false })),
            B::Out("save", "Save image (Ctrl+S)", Some(Request::Save)),
            B::Out("save-as", "Save image as... (Ctrl+Shift+S)", Some(Request::SaveAs)),
            B::Out("pin", "Pin image to screen (Ctrl+P)", Some(Request::Pin)),
            B::Out("printer", "Print image... (Ctrl+Shift+P)", None),
            B::Out("cloud-upload", "Upload image (Ctrl+U)", Some(Request::Upload)),
            B::Sep,
            B::Ocr,
            B::Sensitive,
        ];
        // CompactToolbar: the smaller bottom bar (28 px buttons, 1 px apart).
        let compact = self.styles.general.compact_toolbar;
        let (btn, pad, gap, icon) = if compact { (28.0, 2.0, 1.0, 16.0) } else { (40.0, 4.0, 4.0, 20.0) };
        let width_of = |b: &B| match b {
            B::Zoom => if compact { 74.0 } else { 80.0 },
            B::Sep => 1.0 + 2.0 * gap,
            B::Task => if compact { 66.0 + 8.0 } else { 90.0 + 14.0 },
            _ => btn,
        };
        let w = 2.0 * pad + items.iter().map(|b| width_of(b) + gap).sum::<f32>() - gap;
        let bh = btn + 2.0 * pad;
        let bar = ERect::from_min_size(pos2(full.center().x - w / 2.0, full.max.y - bh), vec2(w, bh));
        let radius = CornerRadius { nw: 4, ne: 4, sw: 0, se: 0 };
        let painter = ui.painter().clone();
        let _ = ui.interact(bar, ui.scope_id().with("bottom-bar"), Sense::click());
        self.chrome.covers.push(bar.expand2(vec2(0.0, 8.0)));
        painter.rect_filled(bar, radius, sx.bg_toolbar);
        painter.rect_stroke(bar, radius, Stroke::new(1.0, sx.border), StrokeKind::Inside);
        let mut x = bar.min.x + pad;
        let y = bar.min.y + pad;
        let mut request = None;
        let mut zoom_anchor = None;
        let mut ask = None;
        for (n, b) in items.iter().enumerate() {
            let bw = width_of(b);
            let r = ERect::from_min_size(pos2(x, y), vec2(bw, btn));
            match b {
                B::Zoom => {
                    let resp = tool_button(ui, sx, r, ui.scope_id().with("zoom"), false, true);
                    crate::icons::modern(&painter, "zoom-in", ERect::from_min_size(pos2(r.min.x + 6.0, r.center().y - icon / 2.0), vec2(icon, icon)), icon, sx.text_secondary);
                    painter.text(pos2(r.min.x + 12.0 + icon, r.center().y), Align2::LEFT_CENTER, format!("{:.0}%", self.zoom * 100.0), theme::semibold(12.0), sx.text);
                    chevron(&painter, pos2(r.max.x - 10.0, r.center().y), sx.text_secondary);
                    if resp.clicked() {
                        zoom_anchor = Some((pos2(r.min.x, r.min.y - 4.0), r));
                    }
                    resp.on_hover_text("Zoom (Ctrl + Wheel)");
                }
                B::Sep => {
                    painter.vline(x + gap, (bar.min.y + 5.0)..=(bar.max.y - 5.0), Stroke::new(1.0, sx.separator));
                }
                B::Task => {
                    // Cancel: 55 wide on the right, red; Continue: a 56 px green circle overlapping it.
                    // Compact: the same group, smaller (a 40 px circle over a 40 px Cancel).
                    let (gw, cw, d, below) = if compact { (66.0, 40.0, 40.0, 4.0) } else { (90.0, 55.0, 56.0, 8.0) };
                    let group = ERect::from_min_size(pos2(x + gap, y), vec2(gw, btn));
                    let cancel = ERect::from_min_max(pos2(group.max.x - cw, group.min.y), group.max);
                    let cr = ui.interact(cancel, ui.scope_id().with("task-cancel"), Sense::click());
                    let (red, red_border) = (Color32::from_rgb(0xDC, 0x26, 0x26), Color32::from_rgb(0xEF, 0x44, 0x44));
                    let cradius = CornerRadius { nw: 0, ne: 4, sw: 0, se: 4 };
                    painter.rect_filled(cancel, cradius, if cr.hovered() { red_border } else { red });
                    painter.rect_stroke(cancel, cradius, Stroke::new(1.0, red_border), StrokeKind::Inside);
                    crate::icons::modern(&painter, "close", ERect::from_min_max(pos2(cancel.max.x - 10.0 - icon, cancel.min.y), pos2(cancel.max.x - 10.0, cancel.max.y)), icon, Color32::WHITE);
                    let circle = ERect::from_min_size(pos2(group.min.x, group.max.y + below - d), vec2(d, d));
                    let go = ui.interact(circle, ui.scope_id().with("task-continue"), Sense::click());
                    let (green, green_border) = (Color32::from_rgb(0x10, 0xB9, 0x81), Color32::from_rgb(0x13, 0xDD, 0x9A));
                    painter.circle_filled(circle.center(), d / 2.0, if go.hovered() { green_border } else { green });
                    painter.circle_stroke(circle.center(), d / 2.0 - 0.5, Stroke::new(1.0, green_border));
                    crate::icons::modern(&painter, "play", circle.translate(vec2(2.0, 0.0)), icon, Color32::WHITE);
                    if go.clicked() {
                        request = Some(Request::Copy { close: true });
                    }
                    go.on_hover_text("Run after capture tasks (Enter)");
                    if cr.clicked() {
                        request = Some(Request::Close);
                    }
                    cr.on_hover_text("Cancel (Esc)");
                }
                B::Out(icon_name, tip, req) => {
                    let enabled = req.is_some();
                    let resp = tool_button(ui, sx, r, ui.scope_id().with(("out", n)), false, enabled);
                    crate::icons::modern(&painter, icon_name, r, icon, if enabled { sx.text } else { dim(sx.text) });
                    if resp.clicked() {
                        request = *req;
                    }
                    resp.on_hover_text(if enabled { tip.to_string() } else { format!("{tip}\n{NOT_YET}") });
                }
                B::Ocr => {
                    let resp = tool_button(ui, sx, r, ui.scope_id().with("ocr"), false, true);
                    crate::icons::modern(&painter, "text-recognition", r, icon, sx.text);
                    if resp.clicked() {
                        ask = Some(TextPurpose::Copy);
                    }
                    resp.on_hover_text("Copy the text in this image (LawyerX, Ctrl+T)");
                }
                B::Sensitive => {
                    let lit = !self.findings.is_empty();
                    let resp = tool_button(ui, sx, r, ui.scope_id().with("sensitive"), lit, true);
                    crate::icons::modern(&painter, "shield", r, icon, if lit { sx.on_accent } else { sx.text });
                    if resp.clicked() {
                        ask = Some(TextPurpose::FindSensitive);
                    }
                    resp.on_hover_text("Find sensitive information (LawyerX, Ctrl+R)");
                }
            }
            x += bw + gap;
        }
        if let Some(r) = request {
            self.output(r);
        }
        if let Some(p) = ask {
            self.ask_text(p);
        }
        if let Some((a, _)) = zoom_anchor.filter(|(_, b)| !self.chrome.dismissed.is_some_and(|(w, p)| w == 1 && b.contains(p))) {
            let mut entries: Vec<Entry> = ZOOMS.iter().map(|z| Entry::plain(format!("{z}%"), A_ZOOM + z)).collect();
            entries.push(Entry::Sep);
            entries.push(Entry::plain("Zoom to Fit", A_ZOOM_FIT));
            // Opens upwards: anchored above the button by its height.
            let h = entries.len() as f32 * 32.0;
            self.chrome.zoom_menu = Some(Popup::new(ui.scope_id().with("zoom-menu"), pos2(a.x, a.y - h), entries));
        }
    }

    /// Sends an output request, with ShareX's toast for it.
    pub(super) fn output(&mut self, r: Request) {
        self.commit_text();
        // AutoCloseEditorOnTask: the task actions close the editor (and show no toast).
        let auto_close = self.styles.general.auto_close_on_task && matches!(r, Request::Copy { close: false } | Request::Pin | Request::Upload | Request::Save);
        if !auto_close {
            match r {
                Request::Copy { close: false } => self.notify("Image copied to clipboard.", "clipboard"),
                Request::Pin => self.notify("Image pinned to screen.", "pin"),
                Request::Upload => self.notify("Image is uploading.", "cloud-upload"),
                _ => {}
            }
        }
        if r == Request::Save {
            self.mark_saved();
        }
        self.requests.push(r);
        if auto_close {
            self.requests.push(Request::CloseAfterTask);
        }
    }

    /// The canvas menu (right click on the canvas), at `at`.
    pub(super) fn open_canvas_menu(&mut self, ui: &egui::Ui, at: Pos2) {
        let e = |icon: &'static str, label: &str, shortcut: &str, enabled: bool, action: u32| Entry::Item { icon: Some(icon), label: label.into(), shortcut: shortcut.into(), checked: None, enabled, action };
        let sel = self.selected.is_some();
        let any = !self.doc.items().is_empty();
        let entries = vec![
            e("undo", "Undo", "Ctrl+Z", self.can_undo(), A_UNDO),
            e("redo", "Redo", "Ctrl+Y", self.can_redo(), A_REDO),
            Entry::Sep,
            e("trash", "Delete", "Delete", sel, A_DELETE),
            e("clear-all", "Delete all", "Shift+Delete", any, A_DELETE_ALL),
            e("layers", "Flatten", "Ctrl+Shift+F", false, 0),
            Entry::Sep,
            e("scissors", "Cut", "Ctrl+X", false, 0),
            e("clipboard", "Copy", "Ctrl+Shift+C", false, 0),
            e("clipboard-paste", "Paste", "Ctrl+V", false, 0),
            e("duplicate", "Duplicate", "Ctrl+D", false, 0),
            Entry::Sep,
            e("bring-to-front", "Bring to front", "Home", false, 0),
            e("bring-forward", "Bring forward", "PageUp", false, 0),
            e("send-backward", "Send backward", "PageDown", false, 0),
            e("send-to-back", "Send to back", "End", false, 0),
            Entry::Sep,
            e("chevrons-up-down", if self.chrome.hidden { "Show toolbars" } else { "Hide toolbars" }, "Ctrl+H", true, A_TOOLBARS),
        ];
        self.chrome.canvas_menu = Some(Popup::new(ui.scope_id().with("canvas-menu"), at, entries));
    }

    fn menus(&mut self, ui: &mut egui::Ui) {
        let mut chosen = Vec::new();
        let press = self.chrome.last_press;
        let mut dismissed = None;
        for (which, slot) in [&mut self.chrome.file_menu, &mut self.chrome.zoom_menu, &mut self.chrome.canvas_menu, &mut self.chrome.effects_menu].into_iter().enumerate() {
            if let Some(menu) = slot.as_mut() {
                match menus::show(ui.ctx(), menu, self.dark) {
                    menus::Outcome::Open => {}
                    menus::Outcome::Dismissed => {
                        *slot = None;
                        dismissed = press.map(|p| (which as u8, p));
                    }
                    menus::Outcome::Chose(a) => {
                        *slot = None;
                        chosen.push(a);
                    }
                }
            }
        }
        if dismissed.is_some() {
            self.chrome.dismissed = dismissed;
        }
        for a in chosen {
            self.menu_action(a);
        }
    }

    fn menu_action(&mut self, a: u32) {
        match a {
            A_SAVE => self.output(Request::Save),
            A_NEW => self.open_dialog(self.dialog_for(0)),
            A_OPEN => self.requests.push(Request::Open),
            A_SHOT_REGION => self.requests.push(Request::NewFromScreenshot { region: true }),
            A_SHOT_FULL => self.requests.push(Request::NewFromScreenshot { region: false }),
            A_SAVE_AS => self.output(Request::SaveAs),
            A_RESIZE => self.open_dialog(self.dialog_for(1)),
            A_CANVAS => self.open_dialog(self.dialog_for(2)),
            A_CROP => self.open_dialog(self.dialog_for(3)),
            A_AUTO_CROP => self.auto_crop(),
            A_EXIT => self.requests.push(Request::Close),
            A_UNDO => self.undo(),
            A_REDO => self.redo(),
            A_DELETE => self.delete_selected(),
            A_DELETE_ALL => self.delete_all(),
            A_TOOLBARS => self.chrome.hidden = !self.chrome.hidden,
            A_ZOOM_FIT => self.fit = true,
            A_ROTATE_CW | A_ROTATE_CCW | A_ROTATE_180 | A_FLIP_H | A_FLIP_V | A_BEAUTIFY => {
                let t = match a {
                    A_ROTATE_CW => Transform::RotateCw,
                    A_ROTATE_CCW => Transform::RotateCcw,
                    A_ROTATE_180 => Transform::Rotate180,
                    A_FLIP_H => Transform::FlipHorizontal,
                    A_FLIP_V => Transform::FlipVertical,
                    _ => Transform::Beautify(self.beautify),
                };
                self.commit_text();
                self.requests.push(Request::Transform(t));
            }
            z if z > A_ZOOM => {
                self.zoom = (z - A_ZOOM) as f32 / 100.0;
                self.pan = Vec2::ZERO;
                self.fit = false;
            }
            _ => {}
        }
    }

    pub(super) fn delete_selected(&mut self) {
        if let Some(id) = self.selected.take() {
            self.doc.checkpoint();
            self.doc.remove(id);
        }
    }

    pub(super) fn delete_all(&mut self) {
        let ids: Vec<u64> = self.doc.items().iter().map(|i| i.id).collect();
        if ids.is_empty() {
            return;
        }
        self.doc.checkpoint();
        for id in ids {
            self.doc.remove(id);
        }
        self.selected = None;
    }

    /// The crop drawn with Quick crop off (EditorInputController's crop chrome): the rest of
    /// the image dimmed, the frame with its eight nodes, Apply and Cancel. Edges and corners
    /// resize it, a press inside moves it, a press outside draws a new one; Enter or a
    /// double-click inside applies it, Escape or a right click cancels.
    pub(super) fn crop_ui(&mut self, ui: &mut egui::Ui, resp: &egui::Response, canvas: ERect, xf: Xf) {
        let sx = Sx::of(self.dark);
        let painter = ui.painter().with_clip_rect(canvas);
        let Some(pc) = self.pending_crop.as_ref() else { return };
        let f = pc.frame;
        let (iw, ih) = (self.base.width() as i32, self.base.height() as i32);
        let screen = |r: Rect| ERect::from_min_max(xf.p(Pt::new(r.x as f32, r.y as f32)), xf.p(Pt::new(r.right() as f32, r.bottom() as f32)));
        let image = screen(Rect::new(0, 0, iw, ih));
        let frame = screen(f);
        for r in subtract(image, frame) {
            painter.rect_filled(r, 0.0, Color32::from_black_alpha(140));
        }
        let lum = |c: Color32| (0.299 * c.r() as f32 + 0.587 * c.g() as f32 + 0.114 * c.b() as f32) / 255.0;
        let halo = if lum(sx.accent) > 0.5 { Color32::BLACK } else { Color32::WHITE };
        painter.rect_stroke(frame.expand(1.0), 0.0, Stroke::new(4.0, halo), StrokeKind::Middle);
        painter.rect_stroke(frame, 0.0, Stroke::new(2.0, sx.accent), StrokeKind::Middle);
        let node_fill = if (lum(sx.accent) - 1.0).abs() < 0.3 { halo } else { Color32::WHITE };
        let c = frame.center();
        for n in [frame.left_top(), pos2(c.x, frame.min.y), frame.right_top(), pos2(frame.max.x, c.y), frame.right_bottom(), pos2(c.x, frame.max.y), frame.left_bottom(), pos2(frame.min.x, c.y)] {
            let r = ERect::from_center_size(n, vec2(12.0, 12.0));
            painter.rect_filled(r, CornerRadius::same(2), node_fill);
            painter.rect_stroke(r, CornerRadius::same(2), Stroke::new(2.0, sx.accent), StrokeKind::Inside);
        }
        // The panel under the frame: the size, Apply and Cancel.
        let size_text = format!("{} \u{d7} {}", f.w, f.h);
        let size_w = painter.layout_no_wrap(size_text.clone(), theme::semibold(13.0), sx.text).size().x.max(80.0);
        let bw = |t: &str| painter.layout_no_wrap(t.to_string(), theme::ui(13.0), sx.text).size().x + 28.0;
        let (apply_w, cancel_w, h, gap) = (bw("Apply"), bw("Cancel"), 30.0, 8.0);
        let (pw, ph) = (10.0 + size_w + gap + apply_w + gap + cancel_w + 10.0, h + 12.0);
        let window = ui.max_rect();
        let full = ERect::from_min_max(pos2(window.min.x, window.min.y + 92.0), pos2(window.max.x, window.max.y - 56.0));
        let mut y = frame.max.y + 14.0;
        if y + ph > full.max.y - 8.0 {
            y = frame.min.y - 14.0 - ph;
        }
        if y < full.min.y + 8.0 {
            y = full.max.y - ph - 8.0;
        }
        let x = (frame.center().x - pw / 2.0).clamp(full.min.x + 8.0, (full.max.x - pw - 8.0).max(full.min.x + 8.0));
        let panel = ERect::from_min_size(pos2(x, y.clamp(full.min.y + 8.0, (full.max.y - ph - 8.0).max(full.min.y + 8.0))), vec2(pw, ph));
        let p = ui.painter().clone();
        p.rect_filled(panel, CornerRadius::same(6), sx.bg_toolbar);
        p.rect_stroke(panel, CornerRadius::same(6), Stroke::new(1.0, sx.border), StrokeKind::Inside);
        let _ = ui.interact(panel, ui.scope_id().with("crop-panel"), Sense::click());
        let by = panel.min.y + 6.0;
        p.text(pos2(panel.min.x + 10.0, panel.center().y), Align2::LEFT_CENTER, size_text, theme::semibold(13.0), sx.text);
        let ar = ERect::from_min_size(pos2(panel.min.x + 10.0 + size_w + gap, by), vec2(apply_w, h));
        let kr = ERect::from_min_size(pos2(ar.max.x + gap, by), vec2(cancel_w, h));
        let aresp = ui.interact(ar, ui.scope_id().with("crop-apply"), Sense::click());
        let kresp = ui.interact(kr, ui.scope_id().with("crop-cancel"), Sense::click());
        for (r, rs, t) in [(ar, &aresp, "Apply"), (kr, &kresp, "Cancel")] {
            p.rect_filled(r, CornerRadius::same(4), if rs.hovered() { sx.control_hover } else { sx.control });
            p.rect_stroke(r, CornerRadius::same(4), Stroke::new(1.0, sx.border), StrokeKind::Inside);
            p.text(r.center(), Align2::CENTER_CENTER, t, theme::ui(13.0), sx.text);
        }
        if aresp.clicked() {
            return self.apply_crop(f);
        }
        if kresp.clicked() || resp.secondary_clicked() {
            self.pending_crop = None;
            return;
        }
        let edges_at = |q: Pos2| -> u8 {
            let near = 10.0;
            let (inx, iny) = (q.x >= frame.min.x - near && q.x <= frame.max.x + near, q.y >= frame.min.y - near && q.y <= frame.max.y + near);
            let mut e = 0;
            if iny && (q.x - frame.min.x).abs() <= near {
                e |= 1;
            } else if iny && (q.x - frame.max.x).abs() <= near {
                e |= 4;
            }
            if inx && (q.y - frame.min.y).abs() <= near {
                e |= 2;
            } else if inx && (q.y - frame.max.y).abs() <= near {
                e |= 8;
            }
            if e == 0 && frame.contains(q) {
                e = 16;
            }
            e
        };
        let hover = resp.hover_pos().filter(|q| !panel.contains(*q)).map(edges_at).unwrap_or(0);
        let shown = self.pending_crop.as_ref().and_then(|c| c.drag.map(|d| d.0)).unwrap_or(hover);
        ui.ctx().set_cursor_icon(match shown {
            1 | 4 => egui::CursorIcon::ResizeHorizontal,
            2 | 8 => egui::CursorIcon::ResizeVertical,
            3 | 12 => egui::CursorIcon::ResizeNwSe,
            6 | 9 => egui::CursorIcon::ResizeNeSw,
            16 => egui::CursorIcon::Move,
            _ => egui::CursorIcon::Crosshair,
        });
        if resp.double_clicked() && resp.interact_pointer_pos().is_some_and(|q| edges_at(q) == 16) {
            return self.apply_crop(f);
        }
        if resp.drag_started_by(egui::PointerButton::Primary) && !self.chrome.press_blocked {
            if let Some(q) = ui.input(|i| i.pointer.press_origin()).filter(|q| !panel.contains(*q)) {
                let e = match edges_at(q) {
                    0 => 32,
                    e => e,
                };
                if let Some(c) = self.pending_crop.as_mut() {
                    c.drag = Some((e, f, xf.inv(q)));
                }
            }
        }
        if resp.dragged_by(egui::PointerButton::Primary) {
            if let (Some(cur), Some(c)) = (resp.interact_pointer_pos(), self.pending_crop.as_mut()) {
                if let Some((e, start, press)) = c.drag {
                    let at = xf.inv(cur);
                    c.frame = crop_frame(start, e, press, at, iw, ih);
                }
            }
        }
        if resp.drag_stopped() {
            if let Some(c) = self.pending_crop.as_mut() {
                c.drag = None;
                // A new frame too small to use is no crop at all.
                if c.frame.w < 4 || c.frame.h < 4 {
                    self.pending_crop = None;
                }
            }
        }
    }

    /// The keys (EditorView's KeyDown and KeyUp handlers), in ShareX's order.
    pub(super) fn keys(&mut self, ui: &mut egui::Ui) {
        // A crop waiting for confirmation: Enter applies, Escape cancels.
        if self.pending_crop.is_some() && !ui.ctx().text_edit_focused() {
            let (enter, escape) = ui.input(|i| (i.key_pressed(Key::Enter), i.key_pressed(Key::Escape)));
            if enter {
                self.swallow_enter = true;
                if let Some(c) = self.pending_crop.take() {
                    self.apply_crop(c.frame);
                }
            } else if escape {
                self.chrome.esc_used = true;
                self.pending_crop = None;
            }
            if enter || escape {
                return;
            }
        }
        // The Canvas size tool: Enter applies, Escape cancels.
        if self.sizing.is_some() && !ui.ctx().text_edit_focused() {
            let (enter, escape) = ui.input(|i| (i.key_pressed(Key::Enter), i.key_pressed(Key::Escape)));
            if enter {
                self.swallow_enter = true;
                self.apply_sizing(ui);
            } else if escape && self.chrome.option_popup.is_none() {
                self.chrome.esc_used = true;
                self.close_sizing();
            }
            if enter || escape {
                return;
            }
        }
        // An Enter that applied the Canvas size tool, still held.
        if self.swallow_enter {
            if ui.input(|i| i.key_released(Key::Enter) || !i.key_down(Key::Enter)) {
                self.swallow_enter = false;
            }
            if ui.input(|i| i.key_pressed(Key::Enter)) {
                return;
            }
        }
        if self.text.is_some() {
            // Enter or Escape commit the text; Shift/Ctrl+Enter make a new line.
            let commit = ui.input(|i| i.key_released(Key::Escape) || (i.key_pressed(Key::Enter) && !i.modifiers.shift && !i.modifiers.command));
            if commit {
                self.commit_text();
            }
            return;
        }
        // Only a text box keeps the keys (Tab may focus a button; that must not).
        if ui.ctx().text_edit_focused() {
            return;
        }
        let mut tool = None;
        let mut requests = Vec::new();
        let mut text_purpose = None;
        let mut toggle_bars = false;
        let mut open_emoji = false;
        let mut toggle_sizing = false;
        let mut menu_new = false;
        let mut esc_used = self.chrome.esc_used;
        let focused_widget = ui.ctx().memory(|m| m.focused().is_some());
        let (undo, redo, delete, delete_all, nudge, width_step, escape, enter) = ui.input(|i| {
            let (cmd, shift) = (i.modifiers.command, i.modifiers.shift);
            // Customize toolbar's shortcuts; hidden items keep theirs.
            let hit = crate::tbcustom::pressed(&self.toolbar, i).and_then(|it| item_of(it.def.id));
            if let Some(t) = hit.filter(|t| live(t)) {
                {
                    {
                        if t.item == Item::Image {
                            requests.push(Request::PickImage);
                        } else if t.item == Item::Emoji {
                            open_emoji = true;
                        } else if t.item == Item::CanvasSize {
                            toggle_sizing = true;
                        } else {
                            tool = t.tool;
                        }
                    }
                }
            }
            if !shift && crate::widgets::copy_pressed(i) {
                requests.push(Request::Copy { close: false });
            }
            if cmd && i.key_pressed(Key::U) {
                requests.push(Request::Upload);
            }
            if cmd && !shift && i.key_pressed(Key::S) {
                requests.push(Request::Save);
            }
            if cmd && shift && i.key_pressed(Key::S) {
                requests.push(Request::SaveAs);
            }
            if cmd && !shift && i.key_pressed(Key::N) {
                menu_new = true;
            }
            if cmd && !shift && i.key_pressed(Key::O) {
                requests.push(Request::Open);
            }
            if cmd && !shift && i.key_pressed(Key::P) {
                requests.push(Request::Pin);
            }
            if cmd && i.key_pressed(Key::H) {
                toggle_bars = true;
            }
            if cmd && i.key_pressed(Key::T) {
                text_purpose = Some(TextPurpose::Copy);
            }
            if cmd && i.key_pressed(Key::R) {
                text_purpose = Some(TextPurpose::FindSensitive);
            }
            let mut nudge = (0.0, 0.0);
            let step = if shift { 10.0 } else { 1.0 };
            for (k, dx, dy) in [(Key::ArrowLeft, -1.0, 0.0), (Key::ArrowRight, 1.0, 0.0), (Key::ArrowUp, 0.0, -1.0), (Key::ArrowDown, 0.0, 1.0)] {
                if i.key_pressed(k) {
                    nudge = (nudge.0 + dx * step, nudge.1 + dy * step);
                }
            }
            (
                cmd && !shift && i.key_pressed(Key::Z),
                (cmd && i.key_pressed(Key::Y)) || (cmd && shift && i.key_pressed(Key::Z)),
                !shift && (i.key_pressed(Key::Delete) || i.key_pressed(Key::Backspace)),
                crate::widgets::shift_delete_pressed(i),
                nudge,
                // LawyerX: [ and ] change the thickness.
                i.key_pressed(Key::CloseBracket) as i32 - i.key_pressed(Key::OpenBracket) as i32,
                // ShareX closes on Escape's key up, with no modifiers, unless its press closed
                // something.
                i.key_released(Key::Escape) && i.modifiers.is_none() && !std::mem::replace(&mut esc_used, false),
                // Enter on a focused button presses that button, not Continue.
                !cmd && i.key_pressed(Key::Enter) && !focused_widget,
            )
        });
        if ui.input(|i| i.key_released(Key::Escape)) {
            self.chrome.esc_used = false;
        }
        let _ = esc_used;
        if open_emoji {
            self.emoji = Some(EmojiPicker::default());
        }
        if menu_new {
            self.open_dialog(self.dialog_for(0));
        }
        if toggle_sizing {
            self.toggle_sizing();
        }
        if requests.contains(&Request::PickImage) {
            requests.retain(|r| *r != Request::PickImage);
            self.ask_for_image();
        }
        if toggle_bars {
            self.chrome.hidden = !self.chrome.hidden;
        }
        for r in requests {
            self.output(r);
        }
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
            self.delete_selected();
        }
        if delete_all {
            self.delete_all();
        }
        if nudge != (0.0, 0.0) {
            if let Some(id) = self.selected {
                // ShareX's nudge is not an undo step; LawyerX keeps it undoable.
                self.doc.checkpoint();
                self.doc.edit(id, |i| i.shape.translate(nudge.0, nudge.1));
            }
        }
        if width_step != 0 {
            self.apply_style(|s| s.width = (s.width + width_step as f32 * if s.width >= 8.0 { 2.0 } else { 1.0 }).clamp(1.0, 40.0));
        }
        if enter {
            // Confirms a pending crop first, else Continue.
            self.output(Request::Copy { close: true });
        }
        if escape {
            if self.chrome.option_popup.is_some() {
                self.chrome.option_popup = None;
            } else if self.drag.is_some() {
                self.drag = None;
            } else if self.selected.is_some() {
                self.selected = None;
            } else {
                self.requests.push(Request::Close);
            }
        }
    }

    /// ShareX's toast: bottom centre, 68 above the bottom; 2.4 s, then a 0.22 s fade.
    fn toast(&mut self, ui: &mut egui::Ui, full: ERect, sx: &Sx) {
        let now = ui.input(|i| i.time);
        // LawyerX's own notices (text recognition, findings) show the same way.
        if let Some(n) = self.notice.take() {
            self.chrome.toast = Some((n, "info", now));
        }
        let Some((text, icon, at)) = self.chrome.toast.clone() else { return };
        let age = now - at;
        if age > 2.62 {
            self.chrome.toast = None;
            return;
        }
        let alpha = if age > 2.4 { (1.0 - (age - 2.4) / 0.22) as f32 } else { 1.0 };
        let galley = ui.painter().layout(text, theme::ui(13.0), sx.text.gamma_multiply(alpha), (full.width() - 80.0).max(100.0));
        let size = vec2(18.0 + 10.0 + galley.size().x + 28.0, galley.size().y.max(18.0) + 20.0);
        let r = ERect::from_min_size(pos2(full.center().x - size.x / 2.0, full.max.y - 68.0 - size.y), size);
        let p = ui.painter();
        let shadow = egui::epaint::Shadow { offset: [0, 14], blur: 28, spread: 0, color: Color32::from_black_alpha((0x70 as f32 * alpha) as u8) };
        p.add(shadow.as_shape(r, CornerRadius::same(8)));
        p.rect_filled(r, CornerRadius::same(8), sx.bg_popup.gamma_multiply(alpha));
        p.rect_stroke(r, CornerRadius::same(8), Stroke::new(1.0, sx.border.gamma_multiply(alpha)), StrokeKind::Inside);
        crate::icons::modern(p, icon, ERect::from_min_size(pos2(r.min.x + 14.0, r.center().y - 9.0), vec2(18.0, 18.0)), 18.0, sx.accent_icon.gamma_multiply(alpha));
        p.galley(pos2(r.min.x + 14.0 + 18.0 + 10.0, r.center().y - galley.size().y / 2.0), galley, sx.text);
        if ui.interact(r, ui.scope_id().with("toast"), Sense::click()).clicked() {
            self.chrome.toast = None;
        }
        ui.ctx().request_repaint_after(std::time::Duration::from_millis(50));
    }
}

/// The tool that draws a shape (for the options row of a selected shape).
pub(super) fn tool_of(shape: &Shape) -> Tool {
    match shape {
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
        Shape::Magnify { .. } => Tool::Magnify,
        Shape::SmartEraser { .. } => Tool::SmartEraser,
        Shape::Spotlight { .. } => Tool::Spotlight,
        Shape::Picture { kind: annotate::PictureKind::Clone, .. } => Tool::Clone,
        Shape::Balloon { .. } => Tool::Balloon,
        Shape::Picture { kind: annotate::PictureKind::Cursor(_), .. } => Tool::Cursor,
        // Images and emoji are picked up with Select (they have no tool of their own).
        Shape::Picture { .. } => Tool::Select,
    }
}

const NOT_YET: &str = "Not in LawyerX yet";

/// The parts of `a` outside `b` (up to four rectangles).
fn subtract(a: ERect, b: ERect) -> Vec<ERect> {
    let i = a.intersect(b);
    if !i.is_positive() {
        return vec![a];
    }
    let mut out = Vec::new();
    if i.min.y > a.min.y {
        out.push(ERect::from_min_max(a.min, pos2(a.max.x, i.min.y)));
    }
    if i.max.y < a.max.y {
        out.push(ERect::from_min_max(pos2(a.min.x, i.max.y), a.max));
    }
    if i.min.x > a.min.x {
        out.push(ERect::from_min_max(pos2(a.min.x, i.min.y), pos2(i.min.x, i.max.y)));
    }
    if i.max.x < a.max.x {
        out.push(ERect::from_min_max(pos2(i.max.x, i.min.y), pos2(a.max.x, i.max.y)));
    }
    out
}

/// The frame with `edges` moved by `d` image pixels (EV.CR ResizeCanvasFrame): rounded, each
/// side 1..30000.
/// The width of a tool option's control (compact: ShareX 21's smaller ones).
fn opt_width(o: Opt, compact: bool) -> f32 {
    let w: f32 = match o {
        Opt::BorderColor | Opt::FillColor | Opt::TextColor | Opt::Thickness | Opt::CornerRadius | Opt::StartNumber => 60.0,
        Opt::FontSize => 70.0,
        Opt::BorderStyle | Opt::ArrowStyle | Opt::StepType => 92.0,
        Opt::Font => 180.0,
        Opt::Align => 58.0,
        Opt::Strength => 150.0,
        Opt::SpotBlur => 40.0 + 4.0 + 150.0,
        Opt::CursorType => 150.0,
        _ => 40.0,
    };
    if !compact {
        return w;
    }
    match o {
        Opt::SpotBlur => 28.0 + 1.0 + 120.0,
        Opt::Strength | Opt::CursorType => 120.0,
        _ if w == 40.0 => 28.0,
        _ => w - 12.0,
    }
}

/// Every option control and the gaps between them, compact or not.
fn options_width(opts: &[(Opt, bool)], compact: bool) -> f32 {
    let gap = if compact { 1.0 } else { 4.0 };
    opts.iter().map(|(o, _)| opt_width(*o, compact)).sum::<f32>() + gap * opts.len().saturating_sub(1) as f32
}

/// A crop frame after a drag from `press` to `at` (image pixels), kept on the image: edges
/// (1, 2, 4, 8) move, 16 moves the whole frame, 32 draws a new one from the press.
pub(super) fn crop_frame(start: Rect, what: u8, press: Pt, at: Pt, iw: i32, ih: i32) -> Rect {
    let (dx, dy) = ((at.x - press.x).round() as i32, (at.y - press.y).round() as i32);
    match what {
        16 => {
            let x = (start.x + dx).clamp(0, (iw - start.w).max(0));
            let y = (start.y + dy).clamp(0, (ih - start.h).max(0));
            Rect::new(x, y, start.w, start.h)
        }
        32 => {
            let cl = |p: Pt| ((p.x.round() as i32).clamp(0, iw), (p.y.round() as i32).clamp(0, ih));
            let ((x0, y0), (x1, y1)) = (cl(press), cl(at));
            Rect::new(x0.min(x1), y0.min(y1), (x1 - x0).abs(), (y1 - y0).abs())
        }
        e => {
            let (mut l, mut t, mut r, mut b) = (start.x, start.y, start.right(), start.bottom());
            if e & 1 != 0 {
                l = (l + dx).clamp(0, r - 1);
            } else if e & 4 != 0 {
                r = (r + dx).clamp(l + 1, iw);
            }
            if e & 2 != 0 {
                t = (t + dy).clamp(0, b - 1);
            } else if e & 8 != 0 {
                b = (b + dy).clamp(t + 1, ih);
            }
            Rect::new(l, t, r - l, b - t)
        }
    }
}

fn resize_frame(start: Rect, edges: u8, d: Vec2) -> Rect {
    let (mut l, mut t, mut r, mut b) = (start.x, start.y, start.right(), start.bottom());
    let (min, max) = (1, 30000);
    if edges & 1 != 0 {
        l = ((start.x as f32 + d.x).round() as i32).clamp(r - max, r - min);
    } else if edges & 4 != 0 {
        r = ((start.right() as f32 + d.x).round() as i32).clamp(l + min, l + max);
    }
    if edges & 2 != 0 {
        t = ((start.y as f32 + d.y).round() as i32).clamp(b - max, b - min);
    } else if edges & 8 != 0 {
        b = ((start.bottom() as f32 + d.y).round() as i32).clamp(t + min, t + max);
    }
    Rect::new(l, t, r - l, b - t)
}


#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_toolbar_icon_exists_and_tool_keys_are_unique() {
        for i in ITEMS {
            assert!(crate::icons::modern_exists(i.icon), "missing icon {}", i.icon);
        }
        let mut keys: Vec<Key> = ITEMS.iter().flat_map(|i| i.keys.iter().copied()).collect();
        let n = keys.len();
        keys.sort_by_key(|k| format!("{k:?}"));
        keys.dedup();
        assert_eq!(keys.len(), n, "a key is used twice");
        // Every tool LawyerX has is on the toolbar.
        for t in [Tool::Select, Tool::Rect, Tool::Ellipse, Tool::Pen, Tool::Line, Tool::Arrow, Tool::Text, Tool::Step, Tool::Blur, Tool::Pixelate, Tool::Redact, Tool::Highlight, Tool::Crop] {
            assert!(ITEMS.iter().any(|i| i.tool == Some(t)), "{t:?} has no toolbar item");
        }
    }
}
