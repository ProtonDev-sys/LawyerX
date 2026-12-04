//! The tool options ShareX keeps between sessions (ImageEditorOptions in the task settings):
//! each tool's colours, thickness, font size and styles, the shared shadow switch, and the last
//! tool used. Spec: docs/port/image-editor-spec.md 2.22.

use super::*;
use serde_json::{json, Value};

/// "#AARRGGBB" (ShareX writes transparent as "#00FFFFFF") as RGBA.
fn parse_hex(s: &str) -> Option<[u8; 4]> {
    let h = s.trim().trim_start_matches('#');
    let v = u32::from_str_radix(h, 16).ok()?;
    match h.len() {
        8 => Some([(v >> 16) as u8, (v >> 8) as u8, v as u8, (v >> 24) as u8]),
        6 => Some([(v >> 16) as u8, (v >> 8) as u8, v as u8, 255]),
        _ => None,
    }
}

pub(super) fn hex(c: [u8; 4]) -> String {
    format!("#{:02X}{:02X}{:02X}{:02X}", c[3], c[0], c[1], c[2])
}

/// The Background panel's settings (BackgroundSettingsPanel; the ratio is not saved).
#[derive(Clone, Debug, PartialEq)]
pub(super) struct BgOptions {
    pub margin: f32,
    pub padding: f32,
    pub smart: bool,
    pub radius: f32,
    pub shadow: f32,
    /// "Gradient", "Color", "Transparent", "Image" or "Wallpaper" (BackgroundType).
    pub kind: String,
    pub grad1: [u8; 4],
    pub grad2: [u8; 4],
    pub color: [u8; 4],
    pub image: String,
}

/// ImageEditorOptions' general switches (Task settings > Tools > Image editor > General).
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct General {
    pub zoom_to_fit: bool,
    pub exit_confirmation: bool,
    pub right_click_deletes: bool,
    pub auto_close_on_task: bool,
    pub auto_copy: bool,
    pub notifications: bool,
    /// QuickCrop: a crop is applied as soon as it is drawn (off: adjust it, then confirm).
    pub quick_crop: bool,
    /// AutoExpandCanvas: the canvas grows when a shape or text goes past its edge.
    pub auto_expand: bool,
    /// CompactToolbar.
    pub compact_toolbar: bool,
}

/// The styles the tools start with, as ImageEditorOptions keeps them.
#[derive(Clone, Debug, PartialEq)]
pub(super) struct ToolStyles {
    /// Rectangle, ellipse, line, arrow and freehand share one border colour, fill, thickness,
    /// border style and corner radius.
    pub shape: Style,
    pub text: Style,
    pub step: Style,
    pub highlight: [u8; 3],
    /// Magnify: zoom, border, thickness, border style, ellipse.
    pub magnify: Style,
    /// Spotlight: darkness, blur, ellipse.
    pub spotlight: Style,
    /// Speech balloon: its own colours, thickness, font, tail and auto size; the corner
    /// radius is the rectangle's.
    pub balloon: Style,
    /// The cursor type (CursorType), as `annotate::CURSOR_TYPES` lists them.
    pub cursor: u8,
    /// Blur's sigma (BlurStrength) and Pixelate's cell size (PixelateStrength).
    pub blur_strength: f32,
    pub pixelate_strength: f32,
    /// The Background panel.
    pub bg: BgOptions,
    /// What Canvas size fills added space with (CanvasFillColorHex, RGBA).
    pub canvas_fill: [u8; 4],
    /// Ask where an incoming image goes (ShowInsertImageDialog; read only here).
    pub show_insert_dialog: bool,
    /// The tool the editor opens with (LastUsedAnnotationTool).
    pub last_tool: Tool,
    pub general: General,
    /// Something changed that should be written back.
    pub changed: bool,
}

const TOOL_NAMES: [(Tool, &str); 15] = [
    (Tool::Rect, "Rectangle"),
    (Tool::Ellipse, "Ellipse"),
    (Tool::Line, "Line"),
    (Tool::Arrow, "Arrow"),
    (Tool::Pen, "Freehand"),
    (Tool::Text, "Text"),
    (Tool::Balloon, "SpeechBalloon"),
    (Tool::Step, "Step"),
    (Tool::Highlight, "Highlight"),
    (Tool::Blur, "Blur"),
    (Tool::Pixelate, "Pixelate"),
    (Tool::SmartEraser, "SmartEraser"),
    (Tool::Magnify, "Magnify"),
    (Tool::Spotlight, "Spotlight"),
    (Tool::Cursor, "Cursor"),
];

impl Default for ToolStyles {
    /// ShareX's defaults (ImageEditorOptions).
    fn default() -> Self {
        Self::load(&Value::Null)
    }
}

impl ToolStyles {
    /// From TaskSettings.ToolsSettings.ImageEditorOptions; missing fields take ShareX's defaults.
    pub fn load(v: &Value) -> Self {
        let colour = |k: &str, d: [u8; 4]| v.get(k).and_then(Value::as_str).and_then(parse_hex).unwrap_or(d);
        let num = |k: &str, d: f64| v.get(k).and_then(Value::as_f64).unwrap_or(d) as f32;
        let flag = |k: &str, d: bool| v.get(k).and_then(Value::as_bool).unwrap_or(d);
        let text = |k: &str, d: &str| v.get(k).and_then(Value::as_str).unwrap_or(d).to_string();
        let shadow = flag("Shadow", false);
        let red = [0xF2, 0x3C, 0x3C, 0xFF];
        let white = [0xFA, 0xFA, 0xFA, 0xFF];
        let clear = [0xFF, 0xFF, 0xFF, 0x00];
        let border = colour("BorderColorHex", red);
        let dash = annotate::Dash::ALL.into_iter().find(|d| d.name() == text("BorderStyle", "Solid")).unwrap_or_default();
        let arrow = annotate::ArrowHead::ALL.into_iter().find(|a| a.name() == text("ArrowStyle", "Classic")).unwrap_or_default();
        let shape = Style {
            rgb: [border[0], border[1], border[2]],
            alpha: border[3],
            width: num("Thickness", 4.0),
            size: 48.0,
            fill: colour("FillColorHex", clear),
            text: white,
            radius: num("CornerRadius", 4.0),
            dash,
            arrow,
            rounded: flag("ArrowRoundedCorners", true),
            bold: true,
            italic: false,
            shadow,
            freehand_arrow: flag("FreehandArrow", false),
            strength: 0.0,
            blur: 0.0,
            ellipse: false,
            sample: None,
            tail: true,
            auto_size: false,
        };
        let tb = colour("TextBorderColorHex", red);
        let text_style = Style {
            rgb: [tb[0], tb[1], tb[2]],
            alpha: tb[3],
            width: num("TextThickness", 8.0),
            size: num("TextFontSize", 48.0),
            fill: clear,
            text: colour("TextTextColorHex", white),
            radius: 0.0,
            dash: annotate::Dash::Solid,
            arrow: annotate::ArrowHead::Classic,
            rounded: true,
            bold: flag("TextBold", true),
            italic: flag("TextItalic", false),
            shadow,
            freehand_arrow: false,
            strength: 0.0,
            blur: 0.0,
            ellipse: false,
            sample: None,
            tail: true,
            auto_size: false,
        };
        let sb = colour("StepBorderColorHex", clear);
        let step = Style {
            rgb: [sb[0], sb[1], sb[2]],
            alpha: sb[3],
            width: num("StepThickness", 4.0),
            size: num("StepFontSize", 30.0),
            fill: colour("StepFillColorHex", red),
            text: colour("StepTextColorHex", white),
            radius: 0.0,
            dash: annotate::Dash::Solid,
            arrow: annotate::ArrowHead::Classic,
            rounded: true,
            bold: flag("StepTextBold", true),
            italic: false,
            shadow,
            freehand_arrow: false,
            strength: 0.0,
            blur: 0.0,
            ellipse: false,
            sample: None,
            tail: true,
            auto_size: false,
        };
        let mb = colour("MagnifierBorderColorHex", clear);
        let magnify = Style {
            rgb: [mb[0], mb[1], mb[2]],
            alpha: mb[3],
            width: num("MagnifierThickness", 4.0),
            dash: annotate::Dash::ALL.into_iter().find(|d| d.name() == text("MagnifierBorderStyle", "Solid")).unwrap_or_default(),
            strength: num("MagnifierStrength", 2.0).clamp(1.0, 10.0),
            ellipse: flag("MagnifierEllipse", false),
            shadow: false,
            ..shape
        };
        let spotlight = Style { strength: num("SpotlightStrength", 30.0).clamp(1.0, 100.0), blur: num("SpotlightBlur", 0.0).clamp(0.0, 200.0), ellipse: flag("SpotlightEllipse", false), shadow: false, ..shape };
        let bb = colour("SpeechBalloonBorderColorHex", clear);
        let balloon = Style {
            rgb: [bb[0], bb[1], bb[2]],
            alpha: bb[3],
            width: num("SpeechBalloonThickness", 4.0),
            size: num("SpeechBalloonFontSize", 48.0),
            fill: colour("SpeechBalloonFillColorHex", red),
            text: colour("SpeechBalloonTextColorHex", white),
            bold: flag("SpeechBalloonTextBold", true),
            italic: flag("SpeechBalloonTextItalic", false),
            tail: flag("SpeechBalloonTail", true),
            auto_size: flag("SpeechBalloonAutoSize", false),
            dash: annotate::Dash::Solid,
            ..shape
        };
        let hl = colour("HighlightFillColorHex", [0xFF, 0xFF, 0x00, 0xFF]);
        let last = text("LastUsedAnnotationTool", "Rectangle");
        let last_tool = TOOL_NAMES.iter().find(|(_, n)| *n == last).map(|(t, _)| *t).unwrap_or(Tool::Rect);
        let cursor_name = text("CursorType", "Default");
        let cursor = annotate::CURSOR_TYPES.iter().position(|(n, _)| *n == cursor_name).map(|k| k as u8).unwrap_or(annotate::DEFAULT_CURSOR);
        let show_insert_dialog = flag("ShowInsertImageDialog", true);
        let canvas_fill = colour("CanvasFillColorHex", [0, 0, 0, 0]);
        let kind = text("BackgroundType", "Transparent");
        let bg = BgOptions {
            margin: num("BackgroundMargin", 80.0).clamp(0.0, 200.0),
            padding: num("BackgroundPadding", 40.0).clamp(0.0, 200.0),
            smart: flag("BackgroundSmartPadding", true),
            radius: num("BackgroundRoundedCorner", 20.0).clamp(0.0, 50.0),
            shadow: num("BackgroundShadowRadius", 30.0).clamp(0.0, 100.0),
            kind: if ["Gradient", "Color", "Transparent", "Image", "Wallpaper"].contains(&kind.as_str()) { kind } else { "Transparent".into() },
            grad1: colour("BackgroundGradientColor1Hex", [0xDD, 0x24, 0x76, 0xFF]),
            grad2: colour("BackgroundGradientColor2Hex", [0xFF, 0x51, 0x2F, 0xFF]),
            color: colour("BackgroundColorHex", [0x22, 0x22, 0x22, 0xFF]),
            image: text("BackgroundImagePath", ""),
        };
        let general = General {
            zoom_to_fit: flag("ZoomToFitOnOpen", false),
            exit_confirmation: flag("ShowExitConfirmation", true),
            right_click_deletes: flag("RightClickDeletesShape", false),
            auto_close_on_task: flag("AutoCloseEditorOnTask", false),
            auto_copy: flag("AutoCopyImageToClipboard", false),
            notifications: flag("ShowNotifications", true),
            quick_crop: flag("QuickCrop", true),
            auto_expand: flag("AutoExpandCanvas", true),
            compact_toolbar: flag("CompactToolbar", false),
        };
        let blur_strength = num("BlurStrength", 30.0).clamp(1.0, 200.0);
        let pixelate_strength = num("PixelateStrength", 20.0).clamp(1.0, 200.0);
        Self { shape, text: text_style, step, highlight: [hl[0], hl[1], hl[2]], magnify, spotlight, balloon, cursor, blur_strength, pixelate_strength, bg, canvas_fill, show_insert_dialog, last_tool, general, changed: false }
    }

    /// Writes the fields back into ImageEditorOptions (other fields are kept).
    pub fn write(&self, v: &mut Value) {
        if !v.is_object() {
            *v = json!({});
        }
        let o = v.as_object_mut().expect("an object");
        let s = &self.shape;
        let border = |st: &Style| hex([st.rgb[0], st.rgb[1], st.rgb[2], st.alpha]);
        o.insert("BorderColorHex".into(), json!(border(s)));
        o.insert("FillColorHex".into(), json!(hex(s.fill)));
        o.insert("Thickness".into(), json!(s.width.round() as i64));
        o.insert("CornerRadius".into(), json!(s.radius.round() as i64));
        o.insert("BorderStyle".into(), json!(s.dash.name()));
        o.insert("ArrowStyle".into(), json!(s.arrow.name()));
        o.insert("ArrowRoundedCorners".into(), json!(s.rounded));
        o.insert("FreehandArrow".into(), json!(s.freehand_arrow));
        o.insert("Shadow".into(), json!(s.shadow));
        let t = &self.text;
        o.insert("TextBorderColorHex".into(), json!(border(t)));
        o.insert("TextTextColorHex".into(), json!(hex(t.text)));
        o.insert("TextThickness".into(), json!(t.width.round() as i64));
        o.insert("TextFontSize".into(), json!(t.size as f64));
        o.insert("TextBold".into(), json!(t.bold));
        let st = &self.step;
        o.insert("StepBorderColorHex".into(), json!(border(st)));
        o.insert("StepFillColorHex".into(), json!(hex(st.fill)));
        o.insert("StepTextColorHex".into(), json!(hex(st.text)));
        o.insert("StepThickness".into(), json!(st.width.round() as i64));
        o.insert("StepFontSize".into(), json!(st.size as f64));
        o.insert("StepTextBold".into(), json!(st.bold));
        let h = self.highlight;
        o.insert("HighlightFillColorHex".into(), json!(hex([h[0], h[1], h[2], 255])));
        let m = &self.magnify;
        o.insert("MagnifierStrength".into(), json!(m.strength.round() as i64));
        o.insert("MagnifierEllipse".into(), json!(m.ellipse));
        o.insert("MagnifierBorderColorHex".into(), json!(border(m)));
        o.insert("MagnifierThickness".into(), json!(m.width.round() as i64));
        o.insert("MagnifierBorderStyle".into(), json!(m.dash.name()));
        let bl = &self.balloon;
        o.insert("SpeechBalloonBorderColorHex".into(), json!(border(bl)));
        o.insert("SpeechBalloonFillColorHex".into(), json!(hex(bl.fill)));
        o.insert("SpeechBalloonTextColorHex".into(), json!(hex(bl.text)));
        o.insert("SpeechBalloonThickness".into(), json!(bl.width.round() as i64));
        o.insert("SpeechBalloonFontSize".into(), json!(bl.size as f64));
        o.insert("SpeechBalloonTextBold".into(), json!(bl.bold));
        o.insert("SpeechBalloonTail".into(), json!(bl.tail));
        o.insert("SpeechBalloonAutoSize".into(), json!(bl.auto_size));
        let sp = &self.spotlight;
        o.insert("SpotlightStrength".into(), json!(sp.strength.round() as i64));
        o.insert("SpotlightBlur".into(), json!(sp.blur.round() as i64));
        o.insert("SpotlightEllipse".into(), json!(sp.ellipse));
        o.insert("CanvasFillColorHex".into(), json!(hex(self.canvas_fill)));
        let bg = &self.bg;
        o.insert("BackgroundMargin".into(), json!(bg.margin.round() as f64));
        o.insert("BackgroundPadding".into(), json!(bg.padding.round() as f64));
        o.insert("BackgroundSmartPadding".into(), json!(bg.smart));
        o.insert("BackgroundRoundedCorner".into(), json!(bg.radius.round() as f64));
        o.insert("BackgroundShadowRadius".into(), json!(bg.shadow.round() as f64));
        o.insert("BackgroundType".into(), json!(bg.kind));
        o.insert("BackgroundGradientColor1Hex".into(), json!(hex(bg.grad1)));
        o.insert("BackgroundGradientColor2Hex".into(), json!(hex(bg.grad2)));
        o.insert("BackgroundColorHex".into(), json!(hex(bg.color)));
        o.insert("BackgroundImagePath".into(), json!(bg.image));
        o.insert("BlurStrength".into(), json!(self.blur_strength.round() as i64));
        o.insert("PixelateStrength".into(), json!(self.pixelate_strength.round() as i64));
        if let Some((n, _)) = annotate::CURSOR_TYPES.get(self.cursor as usize) {
            o.insert("CursorType".into(), json!(n));
        }
        if let Some((_, n)) = TOOL_NAMES.iter().find(|(t, _)| *t == self.last_tool) {
            o.insert("LastUsedAnnotationTool".into(), json!(n));
        }
    }

    /// The style a new shape of this tool gets.
    pub fn style_for(&self, tool: Tool) -> Style {
        match tool {
            Tool::Text => self.text,
            Tool::Step => self.step,
            Tool::Highlight => Style { rgb: self.highlight, ..self.shape },
            Tool::Magnify => self.magnify,
            Tool::Spotlight => self.spotlight,
            Tool::Blur => Style { strength: self.blur_strength, shadow: false, ..self.shape },
            Tool::Pixelate => Style { strength: self.pixelate_strength, shadow: false, ..self.shape },
            Tool::Balloon => Style { radius: self.shape.radius, shadow: self.shape.shadow, ..self.balloon },
            _ => self.shape,
        }
    }

    /// Keeps `st` as this tool's style.
    pub fn store(&mut self, tool: Tool, st: &Style) {
        let before = self.clone();
        match tool {
            Tool::Text => self.text = *st,
            Tool::Step => self.step = *st,
            Tool::Blur => self.blur_strength = st.strength,
            Tool::Pixelate => self.pixelate_strength = st.strength,
            // The corner radius is shared with the rectangle.
            Tool::Balloon => {
                self.balloon = *st;
                self.shape.radius = st.radius;
            }
            Tool::Highlight => self.highlight = st.rgb,
            Tool::Magnify => self.magnify = Style { shadow: false, ..*st },
            Tool::Spotlight => self.spotlight = Style { shadow: false, ..*st },
            Tool::Rect | Tool::Ellipse | Tool::Line | Tool::Arrow | Tool::Pen => self.shape = *st,
            _ => {}
        }
        // The shadow switch is one for all tools that have it (Magnify, Spotlight and the
        // effects have none, so they leave it alone).
        if matches!(tool, Tool::Rect | Tool::Ellipse | Tool::Line | Tool::Arrow | Tool::Pen | Tool::Text | Tool::Step | Tool::Balloon) {
            for s in [&mut self.shape, &mut self.text, &mut self.step, &mut self.balloon] {
                s.shadow = st.shadow;
            }
        }
        if *self != before {
            self.changed = true;
        }
    }

    pub fn set_cursor(&mut self, kind: u8) {
        if self.cursor != kind {
            self.cursor = kind;
            self.changed = true;
        }
    }

    /// Remembers the tool for next time, if it is one ShareX remembers.
    pub fn used(&mut self, tool: Tool) {
        if TOOL_NAMES.iter().any(|(t, _)| *t == tool) && self.last_tool != tool {
            self.last_tool = tool;
            self.changed = true;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn options_round_trip_in_sharex_form() {
        let d = ToolStyles::default();
        assert_eq!(d.shape.rgb, [0xF2, 0x3C, 0x3C]);
        assert_eq!((d.text.width, d.text.size, d.step.size), (8.0, 48.0, 30.0));
        assert_eq!(d.step.alpha, 0, "steps have no border by default");
        assert_eq!(d.last_tool, Tool::Rect);
        let mut t = d.clone();
        t.store(Tool::Arrow, &Style { width: 6.0, arrow: annotate::ArrowHead::Modern, shadow: true, ..d.shape });
        t.used(Tool::Text);
        let mut v = json!({ "RememberWindowState": true });
        t.write(&mut v);
        assert_eq!(v["Thickness"], json!(6));
        assert_eq!(v["ArrowStyle"], json!("Modern"));
        assert_eq!(v["BorderColorHex"], json!("#FFF23C3C"));
        assert_eq!(v["StepBorderColorHex"], json!("#00FFFFFF"));
        assert_eq!(v["RememberWindowState"], json!(true), "other fields are kept");
        let back = ToolStyles::load(&v);
        assert_eq!(back.shape.width, 6.0);
        assert!(back.text.shadow, "the shadow switch is shared");
        assert_eq!(back.last_tool, Tool::Text);
    }
}
