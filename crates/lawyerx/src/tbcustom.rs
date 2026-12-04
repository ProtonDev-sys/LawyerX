//! "Customize toolbar..." (ShareX's ToolbarCustomizationDialog): which items the image
//! editor's and the region capture's toolbars show, in what order, where the groups split
//! (spacers, with or without a line, and their width) and each item's two shortcuts. Kept in
//! ImageEditorOptions.ToolbarItems and RegionCaptureOptions.ToolbarItems as ShareX's
//! ImageEditorToolbarItemOptions list.

use serde_json::{json, Value};

/// ToolbarItemDefinition.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Def {
    pub id: &'static str,
    pub name: &'static str,
    pub icon: &'static str,
    pub hotkey: &'static str,
    pub secondary: &'static str,
    /// File has no shortcut and always shows.
    pub hotkey_editable: bool,
    pub visibility_editable: bool,
    pub begin_group: bool,
    pub visible: bool,
}

const fn tool(id: &'static str, name: &'static str, icon: &'static str, hotkey: &'static str, secondary: &'static str, begin_group: bool) -> Def {
    Def { id, name, icon, hotkey, secondary, hotkey_editable: true, visibility_editable: true, begin_group, visible: true }
}

/// ToolbarCustomizationItemViewModel.ItemDefinitions (the secondary keys are ShareX 21's
/// number pad keys).
pub const EDITOR: [Def; 25] = [
    Def { id: "File", name: "File", icon: "file", hotkey: "", secondary: "", hotkey_editable: true, visibility_editable: false, begin_group: false, visible: true },
    tool("Select", "Select", "image-editor.select", "V", "", true),
    tool("Rectangle", "Rectangle", "image-editor.rectangle", "R", "NumPad1", false),
    tool("Ellipse", "Ellipse", "image-editor.ellipse", "E", "NumPad2", false),
    tool("Line", "Line", "image-editor.line", "L", "NumPad4", false),
    tool("Arrow", "Arrow", "image-editor.arrow", "A", "NumPad5", false),
    tool("Freehand", "Freehand", "image-editor.freehand", "F", "NumPad3", false),
    tool("Text", "Text", "image-editor.text", "T", "NumPad6", false),
    tool("SpeechBalloon", "Speech Balloon", "image-editor.speech-balloon", "O", "", false),
    tool("Step", "Step", "image-editor.step", "N", "NumPad7", false),
    tool("Image", "Image", "image-editor.image", "I", "", false),
    tool("Clone", "Clone", "image-editor.clone", "D", "", false),
    tool("Emoji", "Emoji", "image-editor.emoji", "J", "", false),
    tool("Cursor", "Cursor", "image-editor.cursor", "K", "", false),
    tool("Highlight", "Highlight", "image-editor.highlight", "H", "", false),
    tool("SmartEraser", "Smart Eraser", "image-editor.smart-eraser", "W", "", false),
    tool("Blur", "Blur", "image-editor.blur", "B", "NumPad8", false),
    tool("Pixelate", "Pixelate", "image-editor.pixelate", "P", "NumPad9", false),
    tool("Magnify", "Magnify", "image-editor.magnify", "M", "", false),
    tool("Spotlight", "Spotlight", "image-editor.spotlight", "S", "", false),
    tool("Crop", "Crop", "image-editor.crop", "C", "", true),
    tool("CutOut", "Cut Out", "image-editor.cut-out", "U", "", false),
    tool("CanvasSize", "Canvas size", "expand", "X", "", false),
    tool("Background", "Background", "wallpaper", "", "", false),
    tool("ImageEffects", "Image Effects", "sparkles", "", "", false),
];

/// RegionCaptureToolbar.CreateItems: the region shapes, then the editor's tools without
/// Crop and Cut out (File, Canvas size, Background and Image effects are not tools).
pub fn region() -> Vec<Def> {
    let mut v = vec![
        Def { id: "RegionRectangle", name: "Rectangle region", icon: "image-editor.region", hotkey: "Tab", secondary: "NumPad0", hotkey_editable: true, visibility_editable: true, begin_group: false, visible: true },
        Def { id: "RegionEllipse", name: "Ellipse region", icon: "image-editor.region-ellipse", hotkey: "", secondary: "", hotkey_editable: true, visibility_editable: true, begin_group: false, visible: false },
        Def { id: "RegionFreehand", name: "Freehand region", icon: "image-editor.region-freehand", hotkey: "", secondary: "", hotkey_editable: true, visibility_editable: true, begin_group: false, visible: false },
    ];
    v.extend(EDITOR.iter().filter(|d| !matches!(d.id, "File" | "Crop" | "CutOut" | "CanvasSize" | "Background" | "ImageEffects")).copied());
    v
}

/// One item as the toolbar uses it.
#[derive(Clone, Debug, PartialEq)]
pub struct Item {
    pub def: Def,
    pub visible: bool,
    pub begin_group: bool,
    /// Extra space around the group separator before it (0..=96).
    pub spacer: i32,
    pub line: bool,
    pub hotkey: String,
    pub secondary: String,
}

impl Item {
    fn of(def: Def) -> Item {
        Item { def, visible: def.visible, begin_group: def.begin_group, spacer: 0, line: true, hotkey: def.hotkey.into(), secondary: def.secondary.into() }
    }

    /// The shortcuts in use (none when they can't be edited).
    pub fn hotkeys(&self) -> impl Iterator<Item = &str> {
        [self.hotkey.as_str(), self.secondary.as_str()].into_iter().map(str::trim).filter(move |h| self.def.hotkey_editable && !h.is_empty())
    }

    /// "R, NumPad1" for tooltips.
    pub fn hotkey_text(&self) -> String {
        let mut seen: Vec<String> = Vec::new();
        for h in self.hotkeys() {
            if !seen.iter().any(|s| s.eq_ignore_ascii_case(h)) {
                seen.push(h.to_string());
            }
        }
        seen.join(", ")
    }
}

pub const MAX_SPACER: i32 = 96;

/// CreateFromOptions: the saved items in their order (unknown ids dropped), then each item
/// that was not saved after the one before it in the defaults; nothing saved is the defaults.
pub fn items(saved: Option<&Value>, defs: &[Def]) -> Vec<Item> {
    let saved = saved.and_then(Value::as_array).filter(|a| !a.is_empty());
    let Some(saved) = saved else { return defs.iter().copied().map(Item::of).collect() };
    let mut out: Vec<Item> = Vec::new();
    for o in saved {
        let id = o.get("Id").and_then(Value::as_str).unwrap_or("");
        let Some(def) = defs.iter().find(|d| d.id.eq_ignore_ascii_case(id)).copied() else { continue };
        if out.iter().any(|i| i.def.id == def.id) {
            continue;
        }
        let s = |k: &str| o.get(k).and_then(Value::as_str).map(str::to_string);
        out.push(Item {
            def,
            visible: if def.visibility_editable { o.get("IsVisible").and_then(Value::as_bool).unwrap_or(def.visible) } else { true },
            begin_group: o.get("BeginGroup").and_then(Value::as_bool).unwrap_or(def.begin_group),
            spacer: o.get("SpacerWidth").and_then(Value::as_i64).unwrap_or(0).clamp(0, MAX_SPACER as i64) as i32,
            line: !o.get("HideSpacerLine").and_then(Value::as_bool).unwrap_or(false),
            hotkey: if def.hotkey_editable { s("Hotkey").unwrap_or_else(|| def.hotkey.into()) } else { String::new() },
            secondary: if def.hotkey_editable { s("SecondaryHotkey").unwrap_or_else(|| def.secondary.into()) } else { String::new() },
        });
    }
    for (i, def) in defs.iter().enumerate() {
        if out.iter().any(|x| x.def.id == def.id) {
            continue;
        }
        let at = if i > 0 { out.iter().position(|x| x.def.id == defs[i - 1].id).map(|p| p + 1).unwrap_or(0) } else { 0 };
        out.insert(at, Item::of(*def));
    }
    out
}

/// ToOptions, for each item.
pub fn to_value(items: &[Item]) -> Value {
    Value::Array(
        items
            .iter()
            .map(|i| json!({ "Id": i.def.id, "BeginGroup": i.begin_group, "SpacerWidth": i.spacer, "HideSpacerLine": !i.line, "IsVisible": i.visible, "Hotkey": i.hotkey, "SecondaryHotkey": i.secondary }))
            .collect(),
    )
}

/// A shortcut: the modifiers (ctrl, shift, alt) and the key.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Hotkey {
    pub ctrl: bool,
    pub shift: bool,
    pub alt: bool,
    pub key: egui::Key,
}

/// The key names ShareX keeps (Avalonia's Key), for the keys egui knows. The number pad and
/// the top row are one key to egui.
fn key_of(name: &str) -> Option<egui::Key> {
    use egui::Key as K;
    let n = name.trim();
    let up = n.to_ascii_uppercase();
    if up.len() == 1 {
        let c = up.chars().next()?;
        if c.is_ascii_alphabetic() {
            return K::from_name(&up);
        }
        if c.is_ascii_digit() {
            return K::from_name(&up);
        }
    }
    if let Some(d) = up.strip_prefix("NUMPAD").or_else(|| up.strip_prefix('D')).filter(|d| d.len() == 1 && d.chars().all(|c| c.is_ascii_digit())) {
        return K::from_name(d);
    }
    if let Some(f) = up.strip_prefix('F').and_then(|f| f.parse::<u8>().ok()).filter(|f| (1..=24).contains(f)) {
        return K::from_name(&format!("F{f}"));
    }
    Some(match up.as_str() {
        "TAB" => K::Tab,
        "SPACE" => K::Space,
        "ENTER" | "RETURN" => K::Enter,
        "INSERT" => K::Insert,
        "DELETE" => K::Delete,
        "BACK" | "BACKSPACE" => K::Backspace,
        "HOME" => K::Home,
        "END" => K::End,
        "PAGEUP" | "PRIOR" => K::PageUp,
        "PAGEDOWN" | "NEXT" => K::PageDown,
        "LEFT" => K::ArrowLeft,
        "RIGHT" => K::ArrowRight,
        "UP" => K::ArrowUp,
        "DOWN" => K::ArrowDown,
        "OEMMINUS" | "SUBTRACT" => K::Minus,
        "OEMPLUS" | "ADD" => K::Plus,
        "OEMCOMMA" => K::Comma,
        "OEMPERIOD" | "DECIMAL" => K::Period,
        _ => return None,
    })
}

/// Avalonia's name for an egui key (digits as the number pad, as ShareX 21's defaults).
fn name_of(k: egui::Key) -> String {
    use egui::Key as K;
    match k {
        K::Num0 | K::Num1 | K::Num2 | K::Num3 | K::Num4 | K::Num5 | K::Num6 | K::Num7 | K::Num8 | K::Num9 => format!("NumPad{}", k.name()),
        K::Tab => "Tab".into(),
        K::Space => "Space".into(),
        K::Enter => "Enter".into(),
        K::Insert => "Insert".into(),
        K::Home => "Home".into(),
        K::End => "End".into(),
        K::PageUp => "PageUp".into(),
        K::PageDown => "PageDown".into(),
        K::ArrowLeft => "Left".into(),
        K::ArrowRight => "Right".into(),
        K::ArrowUp => "Up".into(),
        K::ArrowDown => "Down".into(),
        K::Minus => "OemMinus".into(),
        K::Plus => "OemPlus".into(),
        K::Comma => "OemComma".into(),
        K::Period => "OemPeriod".into(),
        k => k.name().to_string(),
    }
}

/// ToolbarHotkeyHelper.TryParse: "R", "Ctrl+R", "Ctrl+Shift+R".
pub fn parse(s: &str) -> Option<Hotkey> {
    let parts: Vec<&str> = s.split('+').map(str::trim).filter(|p| !p.is_empty()).collect();
    let (last, mods) = parts.split_last()?;
    let mut h = Hotkey { ctrl: false, shift: false, alt: false, key: key_of(last)? };
    for m in mods {
        match m.to_ascii_uppercase().as_str() {
            "CTRL" | "CONTROL" => h.ctrl = true,
            "SHIFT" => h.shift = true,
            "ALT" => h.alt = true,
            _ => return None,
        }
    }
    Some(h)
}

/// ToolbarHotkeyHelper.Format.
pub fn format(h: Hotkey) -> String {
    let mut s = String::new();
    for (on, n) in [(h.ctrl, "Ctrl+"), (h.shift, "Shift+"), (h.alt, "Alt+")] {
        if on {
            s.push_str(n);
        }
    }
    s + &name_of(h.key)
}

/// RefreshValidation: the first bad or shared shortcut, as ShareX words it.
pub fn validate(items: &[Item]) -> Option<String> {
    let mut used: Vec<(String, &str)> = Vec::new();
    for i in items {
        for h in i.hotkeys() {
            let Some(p) = parse(h) else { return Some(format!("Invalid hotkey for {}. Use formats like R, Ctrl+R, or Ctrl+Shift+R.", i.def.name)) };
            let norm = format(p);
            if let Some((_, other)) = used.iter().find(|(n, o)| n.eq_ignore_ascii_case(&norm) && *o != i.def.name) {
                return Some(format!("{} and {} use the same hotkey ({}).", i.def.name, other, norm));
            }
            used.push((norm, i.def.name));
        }
    }
    None
}

/// The item whose shortcut was pressed this frame (hidden items keep theirs).
pub fn pressed<'a>(items: &'a [Item], i: &egui::InputState) -> Option<&'a Item> {
    items.iter().find(|it| {
        it.hotkeys().filter_map(parse).any(|h| i.key_pressed(h.key) && i.modifiers.ctrl == h.ctrl && i.modifiers.shift == h.shift && i.modifiers.alt == h.alt)
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn saved_items_keep_their_order_and_new_ones_fall_in_place() {
        let d = items(None, &EDITOR);
        assert_eq!(d.len(), 25);
        assert!(d[1].begin_group && d[20].begin_group);
        // Two saved, in their order.
        let saved = json!([{ "Id": "Blur", "IsVisible": false, "Hotkey": "Ctrl+B" }, { "Id": "File" }, { "Id": "Nope" }]);
        let v = items(Some(&saved), &EDITOR);
        assert_eq!(v.len(), 25);
        assert_eq!((v[0].def.id, v[0].visible, v[0].hotkey.as_str(), v[0].secondary.as_str()), ("Blur", false, "Ctrl+B", "NumPad8"));
        // Each missing item goes after the one before it in the defaults: Pixelate after Blur,
        // Select after File.
        assert_eq!(v[1].def.id, "Pixelate");
        let f = v.iter().position(|i| i.def.id == "File").unwrap();
        assert_eq!(v[f + 1].def.id, "Select");
        let back = items(Some(&to_value(&v)), &EDITOR);
        assert_eq!(back, v);
        let r = region();
        assert_eq!(r.iter().map(|d| d.id).take(4).collect::<Vec<_>>(), ["RegionRectangle", "RegionEllipse", "RegionFreehand", "Select"]);
        assert!(!items(None, &r)[1].visible);
    }

    #[test]
    fn shortcuts_parse_format_and_clash_as_sharex_says() {
        assert_eq!(format(parse("ctrl + shift + r").unwrap()), "Ctrl+Shift+R");
        assert_eq!(parse("NumPad1").unwrap().key, egui::Key::Num1);
        assert_eq!(parse("D1").unwrap().key, egui::Key::Num1);
        assert_eq!(format(parse("Tab").unwrap()), "Tab");
        assert!(parse("Hyper+R").is_none());
        let mut v = items(None, &EDITOR);
        assert_eq!(validate(&v), None);
        v[2].hotkey = "E".into();
        assert_eq!(validate(&v).unwrap(), "Ellipse and Rectangle use the same hotkey (E).");
        v[2].hotkey = "Ctrl+".into();
        assert_eq!(validate(&v).unwrap(), "Invalid hotkey for Rectangle. Use formats like R, Ctrl+R, or Ctrl+Shift+R.");
        for d in EDITOR.iter().chain(region().iter()) {
            assert!(crate::icons::modern_exists(d.icon), "{}", d.icon);
        }
    }
}

// ---- the dialog ----

use crate::settingsui as sui;
use crate::sx::{self, Sx};
use crate::theme;
use egui::{pos2, vec2, Align2, CornerRadius, Pos2, Rect, Sense, Stroke, StrokeKind};

/// A place on the toolbar: a spacer (kept by the item after it) or an item.
#[derive(Clone, Copy, Debug, PartialEq)]
enum Slot {
    Spacer(usize),
    Item(usize),
}

#[derive(Clone, Copy, Debug, PartialEq)]
enum Sel {
    None,
    Item(usize),
    Spacer(usize),
}

/// What is being dragged.
#[derive(Clone, Copy, Debug, PartialEq)]
enum Src {
    Item(usize),
    Spacer(usize),
    NewSpacer { line: bool },
}

pub struct Dialog {
    /// The settings field it edits.
    pub path: String,
    defs: Vec<Def>,
    pub items: Vec<Item>,
    sel: Sel,
    drag: Option<Src>,
    /// The shortcut box taking keys: true for the primary one.
    capturing: Option<bool>,
}

impl Dialog {
    /// The editor's toolbar (`region` false) or the region capture's, from its saved items.
    pub fn open(doc: &crate::tasksettings::TaskDoc, region: bool) -> Dialog {
        let path = if region { "CaptureSettings.RegionCaptureOptions.ToolbarItems" } else { "ToolsSettings.ImageEditorOptions.ToolbarItems" };
        let defs = if region { self::region() } else { EDITOR.to_vec() };
        let items = items(doc.get(path), &defs);
        let sel = items.iter().position(|i| i.visible).map(Sel::Item).unwrap_or(Sel::None);
        Dialog { path: path.into(), defs, items, sel, drag: None, capturing: None }
    }

    fn slots(&self) -> Vec<Slot> {
        let mut v = Vec::new();
        for (i, it) in self.items.iter().enumerate().filter(|(_, it)| it.visible) {
            if it.begin_group && !v.is_empty() {
                v.push(Slot::Spacer(i));
            }
            v.push(Slot::Item(i));
        }
        v
    }

    /// The item at or after slot `at` (None past the end).
    fn item_from(&self, slots: &[Slot], at: usize) -> Option<usize> {
        slots[at.min(slots.len())..].iter().find_map(|s| if let Slot::Item(i) = s { Some(*i) } else { None })
    }

    /// PlaceItem: `idx` onto the toolbar before slot `at`. Dropped between a spacer and its
    /// item, it takes the spacer.
    fn place_item(&mut self, idx: usize, at: usize) {
        let slots = self.slots();
        let before = self.item_from(&slots, at).filter(|b| *b != idx);
        let takes_group = at > 0 && matches!(slots.get(at - 1), Some(Slot::Spacer(o)) if Some(*o) == before);
        let mut it = self.items.remove(idx);
        it.visible = true;
        let fix = |i: usize| if i > idx { i - 1 } else { i };
        let pos = match before.map(fix) {
            Some(b) => {
                if takes_group {
                    let (g, w, l) = (self.items[b].begin_group, self.items[b].spacer, self.items[b].line);
                    self.items[b].begin_group = false;
                    (it.begin_group, it.spacer, it.line) = (g, w, l);
                }
                b
            }
            // At the end: after the last item shown.
            None => self.items.iter().rposition(|i| i.visible).map(|p| p + 1).unwrap_or(0),
        };
        self.items.insert(pos, it);
        self.sel = Sel::Item(pos);
    }

    /// PlaceSpacer: a group split before the item at or after slot `at`.
    fn place_spacer(&mut self, at: usize, line: bool, width: i32) {
        let slots = self.slots();
        if let Some(i) = self.item_from(&slots, at) {
            let it = &mut self.items[i];
            (it.begin_group, it.line, it.spacer) = (true, line, width);
            self.sel = Sel::Spacer(i);
        }
    }

    /// RemoveSlot: an item is hidden (it goes after the shown ones), a spacer removed.
    fn remove(&mut self, src: Src) {
        match src {
            Src::Item(i) if self.items[i].def.visibility_editable => {
                let mut it = self.items.remove(i);
                it.visible = false;
                self.items.push(it);
                self.sel = Sel::None;
            }
            Src::Spacer(i) => {
                self.items[i].begin_group = false;
                self.sel = Sel::None;
            }
            _ => {}
        }
    }

    fn drop_on_toolbar(&mut self, src: Src, at: usize) {
        match src {
            Src::Item(i) => self.place_item(i, at),
            Src::NewSpacer { line } => self.place_spacer(at, line, 0),
            Src::Spacer(i) => {
                let (line, w) = (self.items[i].line, self.items[i].spacer);
                let slots = self.slots();
                let target = self.item_from(&slots, at);
                if target != Some(i) {
                    self.items[i].begin_group = false;
                    self.place_spacer(at, line, w);
                }
            }
        }
    }

    fn reset(&mut self) {
        self.items = self.defs.iter().copied().map(Item::of).collect();
        self.sel = Sel::Item(0);
        self.capturing = None;
    }
}

const ICON_BTN: f32 = 40.0;

/// The dialog over the window. Returns true when it closed (OK writes the items into `doc`).
pub fn dialog(ui: &mut egui::Ui, full: Rect, sx: &Sx, d: &mut Dialog, doc: &mut crate::tasksettings::TaskDoc) -> bool {
    ui.set_clip_rect(full);
    ui.allocate_rect(full, Sense::click());
    let painter = ui.painter().clone();
    painter.rect_filled(full, 0.0, sx.overlay_modal);
    let panel = Rect::from_center_size(full.center(), vec2(720.0f32.min(full.width() - 32.0), 560.0f32.min(full.height() - 32.0)));
    painter.rect_filled(panel, CornerRadius::same(8), sx.bg_panel);
    painter.rect_stroke(panel, CornerRadius::same(8), Stroke::new(1.0, sx.border), StrokeKind::Inside);
    let inner = panel.shrink(16.0);
    let font = theme::ui(sx::FONT);
    let small = theme::ui(12.0);
    // Header: the title and "Reset toolbar to default".
    painter.text(pos2(inner.min.x, inner.min.y + 16.0), Align2::LEFT_CENTER, "Customize Toolbar", theme::ui(15.0), sx.text);
    let mut head = ui.new_child(egui::UiBuilder::new().max_rect(Rect::from_min_size(inner.min, vec2(inner.width(), 32.0))).layout(egui::Layout::right_to_left(egui::Align::Center)));
    if sui::button_min(&mut head, sx, "Reset toolbar to default", 84.0, true).clicked() {
        d.reset();
    }
    let mut y = inner.min.y + 32.0 + 12.0;
    painter.text(pos2(inner.min.x, y), Align2::LEFT_TOP, "Drag items onto the toolbar to show them, or off it to hide them. Drag a spacer between items to split them into groups.", small.clone(), sx.text_secondary);
    y += 22.0;
    // The toolbar as it will look.
    let strip = Rect::from_min_size(pos2(inner.min.x, y), vec2(inner.width(), 56.0));
    painter.rect_filled(strip, CornerRadius::same(6), sx.bg_toolbar);
    painter.rect_stroke(strip, CornerRadius::same(6), Stroke::new(1.0, sx.border), StrokeKind::Inside);
    let slots = d.slots();
    let total: f32 = slots.iter().map(|s| match s {
        Slot::Item(_) => ICON_BTN + 2.0,
        Slot::Spacer(i) => 9.0 + d.items[*i].spacer as f32,
    }).sum();
    // Too many to fit: the buttons shrink.
    let k = ((strip.width() - 16.0) / total).min(1.0);
    let mut x = strip.min.x + 8.0;
    let cy = strip.center().y;
    let mut rects: Vec<(Slot, Rect)> = Vec::new();
    for s in &slots {
        let w = match s {
            Slot::Item(_) => (ICON_BTN + 2.0) * k,
            Slot::Spacer(i) => (9.0 + d.items[*i].spacer as f32) * k,
        };
        rects.push((*s, Rect::from_min_size(pos2(x, cy - ICON_BTN * k / 2.0), vec2(w, ICON_BTN * k))));
        x += w;
    }
    let pointer = ui.ctx().pointer_latest_pos();
    let released = ui.input(|i| i.pointer.primary_released());
    for (n, (s, r)) in rects.iter().enumerate() {
        let resp = ui.interact(*r, egui::Id::NULL.with(("tb-slot", n)), Sense::click_and_drag());
        let selected = match (s, d.sel) {
            (Slot::Item(i), Sel::Item(j)) | (Slot::Spacer(i), Sel::Spacer(j)) => *i == j,
            _ => false,
        };
        if selected {
            painter.rect_filled(*r, CornerRadius::same(4), sx.accent);
        } else if resp.hovered() {
            painter.rect_filled(*r, CornerRadius::same(4), sx.control_hover);
        }
        match s {
            Slot::Item(i) => {
                let it = &d.items[*i];
                crate::icons::modern(&painter, it.def.icon, *r, 20.0 * k.max(0.6), if selected { sx.on_accent } else { sx.text });
                let tip = if it.hotkey_text().is_empty() { it.def.name.to_string() } else { format!("{} ({})", it.def.name, it.hotkey_text()) };
                if resp.drag_started() && d.drag.is_none() {
                    d.drag = Some(Src::Item(*i));
                }
                if resp.clicked() {
                    d.sel = Sel::Item(*i);
                    d.capturing = None;
                }
                resp.on_hover_text(tip);
            }
            Slot::Spacer(i) => {
                if d.items[*i].line {
                    painter.vline(r.center().x, (r.min.y + 6.0)..=(r.max.y - 6.0), Stroke::new(1.0, if selected { sx.on_accent } else { sx.separator }));
                }
                if resp.drag_started() && d.drag.is_none() {
                    d.drag = Some(Src::Spacer(*i));
                }
                if resp.clicked() {
                    d.sel = Sel::Spacer(*i);
                    d.capturing = None;
                }
                resp.on_hover_text("Spacer");
            }
        }
    }
    // Where a drop would land: before the slot whose middle is right of the pointer.
    let drop_at = |p: Pos2| -> usize { rects.iter().position(|(_, r)| p.x < r.center().x).unwrap_or(rects.len()) };
    y = strip.max.y + 14.0;
    // Available items: the two spacers and the hidden items.
    painter.text(pos2(inner.min.x, y), Align2::LEFT_TOP, "Available items", small.clone(), sx.text_secondary);
    y += 20.0;
    let pal = Rect::from_min_size(pos2(inner.min.x, y), vec2(inner.width(), 96.0));
    painter.rect_filled(pal, CornerRadius::same(6), sx.bg_main);
    painter.rect_stroke(pal, CornerRadius::same(6), Stroke::new(1.0, sx.border), StrokeKind::Inside);
    let hidden: Vec<usize> = d.items.iter().enumerate().filter(|(_, it)| !it.visible).map(|(i, _)| i).collect();
    let mut px = pal.min.x + 8.0;
    let mut py = pal.min.y + 8.0;
    let cell = vec2(76.0, 76.0);
    let entries: Vec<(Src, &str, Option<&str>)> = [(Src::NewSpacer { line: true }, "Spacer", None), (Src::NewSpacer { line: false }, "Blank spacer", None)]
        .into_iter()
        .chain(hidden.iter().map(|i| (Src::Item(*i), d.items[*i].def.name, Some(d.items[*i].def.icon))))
        .collect();
    for (n, (src, name, icon)) in entries.iter().enumerate() {
        if px + cell.x > pal.max.x - 8.0 {
            px = pal.min.x + 8.0;
            py += cell.y + 4.0;
        }
        let r = Rect::from_min_size(pos2(px, py), cell);
        px += cell.x + 4.0;
        if r.max.y > pal.max.y {
            continue;
        }
        let resp = ui.interact(r, egui::Id::NULL.with(("tb-pal", n)), Sense::click_and_drag());
        if resp.hovered() {
            painter.rect_filled(r, CornerRadius::same(4), sx.control_hover);
        }
        let top = Rect::from_min_size(r.min + vec2(0.0, 6.0), vec2(r.width(), 30.0));
        match (src, icon) {
            (_, Some(ic)) => crate::icons::modern(&painter, ic, top, 20.0, sx.text),
            (Src::NewSpacer { line: true }, None) => {
                painter.vline(top.center().x, (top.min.y + 3.0)..=(top.max.y - 3.0), Stroke::new(1.0, sx.text_secondary));
            }
            _ => {
                painter.rect_stroke(Rect::from_center_size(top.center(), vec2(10.0, 24.0)), CornerRadius::same(2), Stroke::new(1.0, sx.border), StrokeKind::Inside);
            }
        }
        painter.text(pos2(r.center().x, r.min.y + 46.0), Align2::CENTER_TOP, *name, small.clone(), sx.text_secondary);
        if resp.drag_started() && d.drag.is_none() {
            d.drag = Some(*src);
        }
        // A double-click puts it at the end of the toolbar.
        if resp.double_clicked() {
            d.drop_on_toolbar(*src, d.slots().len());
        }
    }
    if hidden.is_empty() && entries.len() <= 2 {
        painter.text(pos2(pal.max.x - 12.0, pal.center().y), Align2::RIGHT_CENTER, "Every item is on the toolbar.", small.clone(), sx.text_secondary);
    }
    // The drag: a ghost under the pointer, a line where it would land; the release drops it.
    if let (Some(src), Some(p)) = (d.drag, pointer) {
        let on_bar = strip.expand2(vec2(0.0, 16.0)).contains(p);
        if on_bar {
            let at = drop_at(p);
            let lx = rects.get(at).map(|(_, r)| r.min.x).or_else(|| rects.last().map(|(_, r)| r.max.x)).unwrap_or(strip.min.x + 8.0);
            painter.rect_filled(Rect::from_min_size(pos2(lx - 1.5, strip.min.y + 6.0), vec2(3.0, strip.height() - 12.0)), CornerRadius::same(1), sx.accent);
        }
        let ghost = Rect::from_center_size(p, vec2(ICON_BTN, ICON_BTN));
        let fg = ui.ctx().layer_painter(egui::LayerId::new(egui::Order::Tooltip, egui::Id::NULL.with("tb-ghost")));
        fg.rect_filled(ghost, CornerRadius::same(4), sx.bg_popup.gamma_multiply(0.9));
        match src {
            Src::Item(i) => crate::icons::modern(&fg, d.items[i].def.icon, ghost, 20.0, sx.text),
            _ => {
                fg.vline(ghost.center().x, (ghost.min.y + 8.0)..=(ghost.max.y - 8.0), Stroke::new(1.0, sx.text_secondary));
            }
        }
        if released {
            if on_bar {
                d.drop_on_toolbar(src, drop_at(p));
            } else if matches!(src, Src::Item(_) | Src::Spacer(_)) {
                d.remove(src);
            }
            d.drag = None;
        }
    } else if released {
        d.drag = None;
    }
    y = pal.max.y + 14.0;
    // The selected item's shortcuts, or the selected spacer's width.
    let sel_r = Rect::from_min_size(pos2(inner.min.x, y), vec2(inner.width(), 64.0));
    painter.rect_filled(sel_r, CornerRadius::same(6), sx.bg_toolbar);
    painter.rect_stroke(sel_r, CornerRadius::same(6), Stroke::new(1.0, sx.border), StrokeKind::Inside);
    match d.sel {
        Sel::Item(i) if i < d.items.len() => {
            let it = d.items[i].clone();
            crate::icons::modern(&painter, it.def.icon, Rect::from_min_size(pos2(sel_r.min.x + 12.0, sel_r.center().y - 12.0), vec2(24.0, 24.0)), 20.0, sx.accent_icon);
            painter.text(pos2(sel_r.min.x + 44.0, sel_r.center().y), Align2::LEFT_CENTER, it.def.name, font.clone(), sx.text);
            if it.def.hotkey_editable {
                for (n, (label, primary)) in [("Primary", true), ("Secondary", false)].into_iter().enumerate() {
                    let bx = Rect::from_min_size(pos2(sel_r.max.x - 12.0 - 100.0 - (1 - n) as f32 * 112.0, sel_r.min.y + 26.0), vec2(100.0, 30.0));
                    painter.text(pos2(bx.min.x, sel_r.min.y + 8.0), Align2::LEFT_TOP, label, small.clone(), sx.text_secondary);
                    let resp = ui.interact(bx, egui::Id::NULL.with(("tb-key", n)), Sense::click());
                    let active = d.capturing == Some(primary);
                    painter.rect_filled(bx, CornerRadius::same(4), sx.control);
                    painter.rect_stroke(bx, CornerRadius::same(4), Stroke::new(if active { 2.0 } else { 1.0 }, if active { sx.accent } else { sx.control_border }), StrokeKind::Inside);
                    let text = if primary { &it.hotkey } else { &it.secondary };
                    painter.text(pos2(bx.min.x + 8.0, bx.center().y), Align2::LEFT_CENTER, text, font.clone(), sx.text);
                    if resp.clicked() {
                        d.capturing = Some(primary);
                    }
                    resp.on_hover_text("Click and press a shortcut. Backspace or Delete clears it.");
                }
            }
        }
        Sel::Spacer(i) if i < d.items.len() => {
            let it = d.items[i].clone();
            painter.text(pos2(sel_r.min.x + 12.0, sel_r.center().y), Align2::LEFT_CENTER, if it.line { "Spacer" } else { "Blank spacer" }, font.clone(), sx.text);
            painter.text(pos2(sel_r.max.x - 12.0 - 116.0, sel_r.min.y + 8.0), Align2::LEFT_TOP, "Spacer width", small.clone(), sx.text_secondary);
            let nb = Rect::from_min_size(pos2(sel_r.max.x - 12.0 - 116.0, sel_r.min.y + 26.0), vec2(116.0, 30.0));
            let mut v = it.spacer as f64;
            if crate::vtkit::number(ui, sx, nb, "tb-spacer-width", &mut v, 0.0, MAX_SPACER as f64, 1.0, true) {
                d.items[i].spacer = v.round() as i32;
            }
        }
        _ => {}
    }
    // A shortcut box takes the next key.
    if let (Some(primary), Sel::Item(i)) = (d.capturing, d.sel) {
        let key = ui.input(|inp| {
            inp.events.iter().find_map(|e| match e {
                egui::Event::Key { key, pressed: true, modifiers, .. } => Some((*key, *modifiers)),
                _ => None,
            })
        });
        if let Some((key, m)) = key {
            let value = match key {
                egui::Key::Backspace | egui::Key::Delete => Some(String::new()),
                egui::Key::Escape => None,
                k => Some(format(Hotkey { ctrl: m.ctrl, shift: m.shift, alt: m.alt, key: k })),
            };
            if let (Some(v), Some(it)) = (value, d.items.get_mut(i)) {
                if primary {
                    it.hotkey = v;
                } else {
                    it.secondary = v;
                }
            }
            d.capturing = None;
            ui.input_mut(|inp| inp.events.retain(|e| !matches!(e, egui::Event::Key { .. })));
        }
    }
    // Footer: the problem with the shortcuts, OK and Cancel.
    let problem = validate(&d.items);
    let footer = Rect::from_min_max(pos2(inner.min.x, inner.max.y - 32.0), inner.max);
    if let Some(p) = &problem {
        painter.text(pos2(footer.min.x, footer.center().y), Align2::LEFT_CENTER, p, small.clone(), sx.error);
    }
    let mut f = ui.new_child(egui::UiBuilder::new().max_rect(footer).layout(egui::Layout::right_to_left(egui::Align::Center)));
    let cancel = sui::button_min(&mut f, sx, "Cancel", 84.0, true).clicked() || (d.capturing.is_none() && d.drag.is_none() && f.input(|i| i.key_pressed(egui::Key::Escape)));
    let ok = sui::button_min(&mut f, sx, "OK", 84.0, problem.is_none()).clicked();
    if ok && problem.is_none() {
        doc.set(&d.path, to_value(&d.items));
        return true;
    }
    cancel
}

#[cfg(test)]
mod dialog_tests {
    use super::*;

    fn ids(d: &Dialog) -> Vec<&str> {
        d.slots().iter().map(|s| match s {
            Slot::Item(i) => d.items[*i].def.id,
            Slot::Spacer(_) => "|",
        }).collect()
    }

    #[test]
    fn items_and_spacers_move_on_and_off_the_toolbar() {
        let mut d = Dialog::open(&crate::tasksettings::TaskDoc::default(), true);
        assert_eq!(&ids(&d)[..4], ["RegionRectangle", "|", "Select", "Rectangle"]);
        // Ellipse region is hidden; dropped between the spacer and Select it takes the spacer.
        let e = d.items.iter().position(|i| i.def.id == "RegionEllipse").unwrap();
        d.drop_on_toolbar(Src::Item(e), 2);
        assert_eq!(&ids(&d)[..5], ["RegionRectangle", "|", "RegionEllipse", "Select", "Rectangle"]);
        // A blank spacer before Rectangle, then Select taken off the toolbar.
        d.drop_on_toolbar(Src::NewSpacer { line: false }, 4);
        assert_eq!(&ids(&d)[..6], ["RegionRectangle", "|", "RegionEllipse", "Select", "|", "Rectangle"]);
        let s = d.items.iter().position(|i| i.def.id == "Select").unwrap();
        d.remove(Src::Item(s));
        assert!(!d.items.last().unwrap().visible);
        assert_eq!(d.items.last().unwrap().def.id, "Select");
        // The spacer is moved to the end.
        let r = d.items.iter().position(|i| i.def.id == "Rectangle").unwrap();
        let n = d.slots().len();
        d.drop_on_toolbar(Src::Spacer(r), n);
        assert!(!d.items[d.items.iter().position(|i| i.def.id == "Rectangle").unwrap()].begin_group);
        // Saved and read back the same.
        let mut doc = crate::tasksettings::TaskDoc::default();
        doc.set(&d.path, to_value(&d.items));
        assert_eq!(Dialog::open(&doc, true).items, d.items);
        d.reset();
        assert_eq!(d.items, items(None, &region()));
    }
}
