//! ShareX's quick task menu (ShareX/QuickTaskMenu.cs): after a capture whose tasks include "Show
//! quick task menu", a menu at the pointer picks what happens to it (Continue, one of the
//! presets in `QuickTaskPresets`, Edit this menu..., Cancel); and its editor
//! (QuickTaskMenuEditorWindow), which adds, edits, removes, orders and resets those presets.
//! Spec: docs/port/app-windows-spec.md sections 0, 3 and 4.

use crate::appsettings::AppDoc;
use crate::menus::{self, Entry as MenuEntry, Popup};
use crate::sx::Sx;
use crate::tasksettings::{AFTER_CAPTURE, AFTER_CAPTURE_DONE, AFTER_CAPTURE_INFO, AFTER_UPLOAD, AFTER_UPLOAD_DONE, AFTER_UPLOAD_INFO};
use crate::theme;
use egui::{pos2, vec2, Align2, Color32, CornerRadius, Id, Key, Rect as ERect, Sense, Stroke, StrokeKind};
use serde_json::{json, Value};

/// One preset (QuickTaskInfo): its menu text and the after capture and after upload tasks it
/// sets, as ShareX's flag names in enum order.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct QuickTask {
    pub name: String,
    pub capture: Vec<&'static str>,
    pub upload: Vec<&'static str>,
}

/// Flag names from Json.NET's "A, B" (or "None"), kept in enum order; unknown names are dropped.
fn flags(text: &str, all: &'static [&'static str]) -> Vec<&'static str> {
    let given: Vec<&str> = text.split(',').map(str::trim).collect();
    all.iter().copied().filter(|f| given.contains(f)).collect()
}

fn flags_text(flags: &[&str]) -> String {
    if flags.is_empty() {
        "None".into()
    } else {
        flags.join(", ")
    }
}

fn capture_label(flag: &str) -> &'static str {
    AFTER_CAPTURE_INFO.iter().find(|(f, _, _)| *f == flag).map(|(_, l, _)| *l).unwrap_or("")
}

fn upload_label(flag: &str) -> &'static str {
    AFTER_UPLOAD_INFO.iter().find(|(f, _, _)| *f == flag).map(|(_, l, _)| *l).unwrap_or("")
}

impl QuickTask {
    /// QuickTaskInfo.IsValid: a preset with no after capture tasks is a separator.
    pub fn is_valid(&self) -> bool {
        !self.capture.is_empty()
    }

    /// QuickTaskInfo.ToString (QTI:74-95).
    pub fn label(&self) -> String {
        if !self.name.is_empty() {
            return self.name.clone();
        }
        let mut out = self.capture.iter().map(|f| capture_label(f)).collect::<Vec<_>>().join(", ");
        if self.capture.contains(&"UploadImageToHost") && !self.upload.is_empty() {
            out.push_str(", ");
            out.push_str(&self.upload.iter().map(|f| upload_label(f)).collect::<Vec<_>>().join(", "));
        }
        out
    }

    /// The editor's second line (QuickTaskPresetItem.Summary).
    pub fn summary(&self) -> String {
        let capture = self.capture.iter().map(|f| capture_label(f)).collect::<Vec<_>>().join(", ");
        if self.upload.is_empty() {
            capture
        } else {
            format!("{capture}  \u{2022}  After upload: {}", self.upload.iter().map(|f| upload_label(f)).collect::<Vec<_>>().join(", "))
        }
    }

    /// The icon of its first after capture task (MainMenuBuilder.GetAfterCaptureTaskIcon).
    pub fn icon(&self) -> &'static str {
        self.capture.first().and_then(|f| AFTER_CAPTURE_INFO.iter().find(|(x, _, _)| x == f)).map(|(_, _, i)| *i).unwrap_or("circle")
    }

    fn of(v: &Value) -> Self {
        QuickTask {
            name: v.get("Name").and_then(Value::as_str).unwrap_or("").to_string(),
            capture: flags(v.get("AfterCaptureTasks").and_then(Value::as_str).unwrap_or("None"), AFTER_CAPTURE),
            upload: flags(v.get("AfterUploadTasks").and_then(Value::as_str).unwrap_or("None"), AFTER_UPLOAD),
        }
    }

    fn to_value(&self) -> Value {
        json!({
            "Name": if self.name.is_empty() { Value::Null } else { Value::String(self.name.clone()) },
            "AfterCaptureTasks": flags_text(&self.capture),
            "AfterUploadTasks": flags_text(&self.upload),
        })
    }
}

fn presets_of(v: Option<&Value>) -> Vec<QuickTask> {
    v.and_then(Value::as_array).map(|a| a.iter().map(QuickTask::of).collect()).unwrap_or_default()
}

/// ApplicationConfig.QuickTaskPresets (ShareX's defaults while unset).
pub fn presets(doc: &AppDoc) -> Vec<QuickTask> {
    presets_of(doc.get("QuickTaskPresets"))
}

pub fn set_presets(doc: &mut AppDoc, presets: &[QuickTask]) {
    doc.set("QuickTaskPresets", Value::Array(presets.iter().map(QuickTask::to_value).collect()));
}

/// QuickTaskInfo.GetDefaultPresets.
pub fn defaults() -> Vec<QuickTask> {
    presets_of(crate::appsettings::sharex_defaults().get("QuickTaskPresets"))
}

// ---- the menu ----

/// What the quick task menu was answered with.
#[derive(Clone, Debug, PartialEq)]
pub enum Choice {
    /// Run the capture's tasks as they are.
    Continue,
    /// Run it with this preset's tasks.
    Preset(QuickTask),
    /// Drop the capture and open the editor.
    Edit,
    /// Drop the capture (Cancel or Escape).
    Cancel,
}

/// The menu's rows (QTM:58-84) and what each one answers.
pub fn menu_entries(presets: &[QuickTask]) -> (Vec<MenuEntry>, Vec<Choice>) {
    let mut choices = vec![Choice::Continue];
    let mut entries = vec![MenuEntry::item("circle-play", "Continue", 0), MenuEntry::Sep];
    for p in presets {
        if p.is_valid() {
            choices.push(Choice::Preset(p.clone()));
            entries.push(MenuEntry::item(p.icon(), p.label(), (choices.len() - 1) as u32));
        } else {
            entries.push(MenuEntry::Sep);
        }
    }
    if !presets.is_empty() {
        entries.push(MenuEntry::Sep);
    }
    choices.push(Choice::Edit);
    entries.push(MenuEntry::item("edit", "Edit this menu...", (choices.len() - 1) as u32));
    entries.push(MenuEntry::Sep);
    choices.push(Choice::Cancel);
    entries.push(MenuEntry::item("close", "Cancel", (choices.len() - 1) as u32));
    (entries, choices)
}

/// The middle of "Continue" from the menu's top-left, in points: the menu opens with it under
/// the pointer (QTM:148-157).
pub fn continue_centre(size: egui::Vec2) -> egui::Vec2 {
    vec2(size.x / 2.0, 1.0 + crate::sx::MENU_PAD.1 + crate::sx::MENU_ITEM_H / 2.0)
}

/// The quick task menu while it is open, drawn into its own window.
pub struct QuickMenu {
    popup: Popup,
    choices: Vec<Choice>,
    pub result: Option<Choice>,
}

impl QuickMenu {
    pub fn new(presets: &[QuickTask]) -> Self {
        let (entries, choices) = menu_entries(presets);
        Self { popup: Popup::new(Id::NULL.with("quick-task-menu"), pos2(0.0, 0.0), entries), choices, result: None }
    }

    /// The size its window needs, in points.
    pub fn size(&self, ctx: &egui::Context) -> egui::Vec2 {
        menus::panel_size(ctx, &self.popup.entries)
    }

    pub fn ui(&mut self, ui: &mut egui::Ui, dark: bool) {
        let sx = Sx::of(dark);
        ui.painter().rect_filled(ui.max_rect(), 0.0, sx.bg_menu);
        // Continue has the focus: Enter picks it.
        if ui.input(|i| i.key_pressed(Key::Enter)) {
            self.result = Some(Choice::Continue);
            return;
        }
        match menus::show(ui.ctx(), &mut self.popup, dark) {
            menus::Outcome::Open => {}
            // The window only holds the menu, so this is Escape: only an item or Escape closes it.
            menus::Outcome::Dismissed => {
                if ui.input(|i| i.key_pressed(Key::Escape)) {
                    self.result = Some(Choice::Cancel);
                }
            }
            menus::Outcome::Chose(a) => self.result = self.choices.get(a as usize).cloned(),
        }
    }
}

// ---- the editor ----

/// top corners; 50 high with its 8 px padding.
fn top_panel(p: &egui::Painter, sx: &Sx, r: ERect) {
    let radius = CornerRadius { nw: 0, ne: 0, sw: 4, se: 4 };
    p.rect_filled(r, radius, sx.bg_panel);
    p.rect_stroke(r, radius, Stroke::new(1.0, sx.border), StrokeKind::Inside);
}

/// A plain button with centred text (88 x 34 "Close").
fn text_button(ui: &mut egui::Ui, sx: &Sx, r: ERect, label: &str, id: &str) -> bool {
    let resp = ui.interact(r, Id::NULL.with(("text-btn", id)), Sense::click());
    let p = ui.painter();
    p.rect_filled(r, CornerRadius::same(4), if resp.hovered() { sx.control_hover } else { sx.control });
    p.rect_stroke(r, CornerRadius::same(4), Stroke::new(1.0, sx.control_border), StrokeKind::Inside);
    p.text(r.center(), Align2::CENTER_CENTER, label, theme::ui(13.0), sx.text);
    resp.clicked()
}

/// The separator row of the editors' lists: a line, "Separator" in hint text, a line, 10 apart.
fn separator_row(p: &egui::Painter, sx: &Sx, r: ERect) {
    let font = theme::ui(12.0);
    let tw = p.layout_no_wrap("Separator".into(), font.clone(), Color32::WHITE).size().x;
    let cx = r.center().x;
    let y = r.center().y.round() + 0.5;
    p.hline(r.min.x..=(cx - tw / 2.0 - 10.0), y, Stroke::new(1.0, sx.border));
    p.hline((cx + tw / 2.0 + 10.0)..=r.max.x, y, Stroke::new(1.0, sx.border));
    p.text(pos2(cx, r.center().y), Align2::CENTER_CENTER, "Separator", font, sx.text_secondary);
}


#[derive(Clone, Debug, PartialEq)]
pub enum EditorRequest {
    /// The presets changed: save.
    Changed,
    Close,
}

/// The item editor overlay while it is open.
struct ItemEditor {
    /// The preset being edited, or None for a new one.
    index: Option<usize>,
    name: String,
    capture: Vec<&'static str>,
    upload: Vec<&'static str>,
    focus: bool,
}

/// ShareX's quick task menu editor (QuickTaskMenuEditorWindow).
#[derive(Default)]
pub struct QuickTaskEditor {
    pub requests: Vec<EditorRequest>,
    selected: Option<usize>,
    opened: bool,
    editor: Option<ItemEditor>,
    confirm_reset: bool,
}

/// A compact toolbar button (Button.compact), or a 34 x 34 square one with no label.
fn tool_button(ui: &mut egui::Ui, sx: &Sx, at: egui::Pos2, icon: &str, label: &str, enabled: bool, id: &str) -> (ERect, egui::Response) {
    let p = ui.painter().clone();
    let w = if label.is_empty() { 34.0 } else { 9.0 + 16.0 + 7.0 + p.layout_no_wrap(label.to_string(), theme::ui(13.0), Color32::WHITE).size().x + 9.0 };
    let r = ERect::from_min_size(at, vec2(w, 34.0));
    let resp = ui.interact(r, Id::NULL.with(("qte-btn", id)), if enabled { Sense::click() } else { Sense::hover() });
    p.rect_filled(r, CornerRadius::same(4), if enabled && resp.hovered() { sx.control_hover } else { sx.control });
    p.rect_stroke(r, CornerRadius::same(4), Stroke::new(1.0, sx.control_border), StrokeKind::Inside);
    let ink = if enabled { sx.text } else { sx.text.gamma_multiply(0.35) };
    if label.is_empty() {
        crate::icons::modern(&p, icon, r, 16.0, ink);
    } else {
        crate::icons::modern(&p, icon, ERect::from_min_size(pos2(r.min.x + 9.0, r.center().y - 8.0), vec2(16.0, 16.0)), 16.0, ink);
        p.text(pos2(r.min.x + 9.0 + 16.0 + 7.0, r.center().y), Align2::LEFT_CENTER, label, theme::ui(13.0), ink);
    }
    (r, resp)
}

fn tool_button_width(p: &egui::Painter, label: &str) -> f32 {
    9.0 + 16.0 + 7.0 + p.layout_no_wrap(label.to_string(), theme::ui(13.0), Color32::WHITE).size().x + 9.0
}

/// A button in an overlay (Button.compact, at least 84 wide); returns its rect and whether it was clicked.
fn overlay_button(ui: &mut egui::Ui, sx: &Sx, right: f32, y: f32, label: &str, id: &str) -> (ERect, bool) {
    let w = (ui.painter().layout_no_wrap(label.to_string(), theme::ui(13.0), Color32::WHITE).size().x + 18.0).max(84.0);
    let r = ERect::from_min_size(pos2(right - w, y), vec2(w, 34.0));
    (r, text_button(ui, sx, r, label, id))
}

impl QuickTaskEditor {
    pub fn move_selected(&mut self, presets: &mut Vec<QuickTask>, offset: isize) -> bool {
        let Some(old) = self.selected else { return false };
        let new = old as isize + offset;
        if new < 0 || new as usize >= presets.len() {
            return false;
        }
        let p = presets.remove(old);
        presets.insert(new as usize, p);
        self.selected = Some(new as usize);
        true
    }

    pub fn remove_selected(&mut self, presets: &mut Vec<QuickTask>) -> bool {
        let Some(i) = self.selected.filter(|i| *i < presets.len()) else { return false };
        presets.remove(i);
        self.selected = if presets.is_empty() { None } else { Some(i.min(presets.len() - 1)) };
        true
    }

    fn edit(&mut self, presets: &[QuickTask], index: Option<usize>) {
        let p = index.and_then(|i| presets.get(i)).cloned().unwrap_or_default();
        self.editor = Some(ItemEditor { index, name: p.name, capture: p.capture, upload: p.upload, focus: true });
    }

    /// Save in the item editor (QTE.cs:517-544): a new preset is appended; either way it is selected.
    fn save_item(&mut self, presets: &mut Vec<QuickTask>) {
        let Some(e) = self.editor.take() else { return };
        let task = QuickTask { name: e.name, capture: e.capture, upload: e.upload };
        match e.index.filter(|i| *i < presets.len()) {
            Some(i) => {
                presets[i] = task;
                self.selected = Some(i);
            }
            None => {
                presets.push(task);
                self.selected = Some(presets.len() - 1);
            }
        }
    }

    pub fn show(&mut self, ui: &mut egui::Ui, doc: &mut AppDoc, dark: bool) {
        let sx = Sx::of(dark);
        let mut presets = presets(doc);
        if !self.opened {
            self.opened = true;
            self.selected = (!presets.is_empty()).then_some(0);
        }
        if self.selected.is_some_and(|i| i >= presets.len()) {
            self.selected = presets.len().checked_sub(1);
        }
        let full = ui.max_rect();
        let p = ui.painter().clone();
        p.rect_filled(full, 0.0, sx.bg_main);
        let inner = ERect::from_min_max(pos2(full.min.x + 12.0, full.min.y), pos2(full.max.x - 12.0, full.max.y - 12.0));
        let modal = self.editor.is_some() || self.confirm_reset;
        let mut changed = false;
        let sel = self.selected;

        // Row 0: Add..., Edit..., Remove, Move up, Move down; Reset... at the far right.
        let bar = ERect::from_min_size(inner.min, vec2(inner.width(), 50.0));
        top_panel(&p, &sx, bar);
        let y = bar.min.y + 8.0;
        let (r, add) = tool_button(ui, &sx, pos2(bar.min.x + 8.0, y), "plus", "Add...", !modal, "add");
        let (r, edit) = tool_button(ui, &sx, pos2(r.max.x + 6.0, y), "settings", "Edit...", !modal && sel.is_some(), "edit");
        let (r, remove) = tool_button(ui, &sx, pos2(r.max.x + 6.0, y), "trash", "Remove", !modal && sel.is_some(), "remove");
        let (r, up) = tool_button(ui, &sx, pos2(r.max.x + 6.0, y), "chevron-up", "", !modal && sel.is_some_and(|i| i > 0), "up");
        let up = up.on_hover_text("Move up");
        let (_, down) = tool_button(ui, &sx, pos2(r.max.x + 6.0, y), "chevron-down", "", !modal && sel.is_some_and(|i| i + 1 < presets.len()), "down");
        let down = down.on_hover_text("Move down");
        let reset_w = tool_button_width(&p, "Reset...");
        let (_, reset) = tool_button(ui, &sx, pos2(bar.max.x - 8.0 - reset_w, y), "reset", "Reset...", !modal, "reset");
        if add.clicked() {
            self.edit(&presets, None);
        }
        if edit.clicked() {
            self.edit(&presets, sel);
        }
        if remove.clicked() {
            changed |= self.remove_selected(&mut presets);
        }
        if up.clicked() {
            changed |= self.move_selected(&mut presets, -1);
        }
        if down.clicked() {
            changed |= self.move_selected(&mut presets, 1);
        }
        if reset.clicked() {
            self.confirm_reset = true;
        }

        // Row 2: the hint and Close.
        let close = ERect::from_min_size(pos2(inner.max.x - 88.0, inner.max.y - 34.0), vec2(88.0, 34.0));
        if text_button(ui, &sx, close, "Close", "qte-close") && !modal {
            self.requests.push(EditorRequest::Close);
        }
        let hint = "A task with no after-capture actions appears as a separator in the Quick Task menu.";
        let g = p.layout(hint.into(), theme::ui(12.0), sx.text_secondary, close.min.x - 10.0 - inner.min.x);
        p.galley(pos2(inner.min.x, close.center().y - g.size().y / 2.0), g, sx.text_secondary);

        // Row 1: the presets.
        let list_rect = ERect::from_min_max(pos2(inner.min.x, bar.max.y + 8.0), pos2(inner.max.x, close.min.y - 8.0));
        p.rect_stroke(list_rect, 0.0, Stroke::new(1.0, sx.border), StrokeKind::Inside);
        let mut child = ui.new_child(egui::UiBuilder::new().max_rect(list_rect.shrink(1.0)));
        let mut open_editor = None;
        egui::ScrollArea::vertical().id_salt("qte-list").auto_shrink([false, false]).show(&mut child, |ui| {
            ui.spacing_mut().item_spacing = vec2(0.0, 0.0);
            let w = ui.available_width();
            for (i, preset) in presets.iter().enumerate() {
                let (slot, resp) = ui.allocate_exact_size(vec2(w, 2.0 + 42.0 + 2.0), if modal { Sense::hover() } else { Sense::click() });
                let row = slot.shrink(2.0);
                let p = ui.painter();
                if self.selected == Some(i) || (resp.hovered() && !modal) {
                    p.rect_filled(row, CornerRadius::same(4), sx.control_hover);
                }
                let body = row.shrink2(vec2(8.0, 5.0));
                if !preset.is_valid() {
                    separator_row(p, &sx, body);
                } else {
                    let title = crate::mainwin::truncate(p, &preset.label(), theme::ui(13.0), body.width());
                    let summary = crate::mainwin::truncate(p, &preset.summary(), theme::ui(12.0), body.width());
                    let th = 17.0;
                    let sh = 16.0;
                    let top = body.center().y - (th + 1.0 + sh) / 2.0;
                    p.text(pos2(body.min.x, top + th / 2.0), Align2::LEFT_CENTER, title, theme::ui(13.0), sx.text);
                    p.text(pos2(body.min.x, top + th + 1.0 + sh / 2.0), Align2::LEFT_CENTER, summary, theme::ui(12.0), sx.text_secondary);
                }
                if resp.clicked() {
                    self.selected = Some(i);
                }
                if resp.double_clicked() {
                    open_editor = Some(i);
                }
            }
        });
        if let Some(i) = open_editor {
            self.selected = Some(i);
            self.edit(&presets, Some(i));
        }

        // Keys (QTE.cs:558-582).
        let (escape, delete, arrow_up, arrow_down) = ui.input(|i| (i.key_pressed(Key::Escape), i.key_pressed(Key::Delete), i.key_pressed(Key::ArrowUp), i.key_pressed(Key::ArrowDown)));
        let typing = ui.ctx().text_edit_focused();
        if escape {
            if self.confirm_reset {
                self.confirm_reset = false;
            } else if self.editor.is_some() {
                self.editor = None;
            } else {
                self.requests.push(EditorRequest::Close);
            }
        } else if delete && !modal && !typing {
            changed |= self.remove_selected(&mut presets);
        } else if !modal && !typing && !presets.is_empty() {
            if arrow_up {
                self.selected = Some(self.selected.map_or(0, |i| i.saturating_sub(1)));
            }
            if arrow_down {
                self.selected = Some(self.selected.map_or(0, |i| (i + 1).min(presets.len() - 1)));
            }
        }

        if self.editor.is_some() {
            changed |= self.item_editor(ui, &sx, full, &mut presets);
        }
        if self.confirm_reset {
            p.rect_filled(full, 0.0, sx.overlay_modal);
            let panel = ERect::from_center_size(full.center(), vec2(420.0, 18.0 + 24.0 + 12.0 + 36.0 + 12.0 + 34.0 + 18.0));
            ui.interact(full, Id::NULL.with("qte-reset-block"), Sense::click());
            p.rect_filled(panel, CornerRadius::same(8), sx.bg_panel);
            p.rect_stroke(panel, CornerRadius::same(8), Stroke::new(1.0, sx.border), StrokeKind::Inside);
            let inner = panel.shrink(18.0);
            crate::icons::modern(&p, "reset", ERect::from_min_size(inner.min, vec2(20.0, 24.0)), 20.0, sx.accent_icon);
            p.text(pos2(inner.min.x + 20.0 + 9.0, inner.min.y + 12.0), Align2::LEFT_CENTER, "Reset Quick Tasks?", theme::semibold(18.0), sx.text);
            let g = p.layout("Reset all Quick Tasks to their defaults? This cannot be undone.".into(), theme::ui(13.0), sx.text, inner.width());
            p.galley(pos2(inner.min.x, inner.min.y + 24.0 + 12.0), g, sx.text);
            let by = inner.max.y - 34.0;
            let (r, cancel) = overlay_button(ui, &sx, inner.max.x, by, "Cancel", "qte-reset-cancel");
            let (_, ok) = overlay_button(ui, &sx, r.min.x - 8.0, by, "Reset", "qte-reset-ok");
            if ok {
                presets = defaults();
                self.selected = (!presets.is_empty()).then_some(0);
                self.confirm_reset = false;
                changed = true;
            } else if cancel {
                self.confirm_reset = false;
            }
        }
        if changed {
            set_presets(doc, &presets);
            self.requests.push(EditorRequest::Changed);
        }
    }

    /// The item editor overlay (QTE.axaml:175-274). Returns whether a preset was saved.
    fn item_editor(&mut self, ui: &mut egui::Ui, sx: &Sx, full: ERect, presets: &mut Vec<QuickTask>) -> bool {
        let p = ui.painter().clone();
        p.rect_filled(full, 0.0, sx.overlay_modal);
        ui.interact(full, Id::NULL.with("qte-editor-block"), Sense::click());
        let w = 700.0f32.min(full.width() - 24.0);
        let h = 600.0f32.min(full.height() - 24.0);
        let panel = ERect::from_center_size(full.center(), vec2(w, h));
        p.rect_filled(panel, CornerRadius::same(8), sx.bg_panel);
        p.rect_stroke(panel, CornerRadius::same(8), Stroke::new(1.0, sx.border), StrokeKind::Inside);
        let inner = panel.shrink(16.0);
        let Some(e) = self.editor.as_mut() else { return false };

        // Heading: Workflows icon 21, then the title over the hint.
        crate::icons::modern(&p, "workflows", ERect::from_min_size(inner.min, vec2(21.0, 42.0)), 21.0, sx.accent_icon);
        let title = if e.index.is_some() { "Edit quick task" } else { "Add quick task" };
        p.text(pos2(inner.min.x + 21.0 + 9.0, inner.min.y), Align2::LEFT_TOP, title, theme::semibold(19.0), sx.text);
        p.text(pos2(inner.min.x + 21.0 + 9.0, inner.min.y + 26.0), Align2::LEFT_TOP, "Choose the actions that this Quick Task menu item should run.", theme::ui(12.0), sx.text_secondary);

        // Save and Cancel, right-aligned at the bottom.
        let by = inner.max.y - 34.0;
        let (r, cancel) = overlay_button(ui, sx, inner.max.x, by, "Cancel", "qte-item-cancel");
        let (_, save) = overlay_button(ui, sx, r.min.x - 8.0, by, "Save", "qte-item-save");

        let body = ERect::from_min_max(pos2(inner.min.x, inner.min.y + 42.0 + 12.0), pos2(inner.max.x, by - 12.0));
        let mut child = ui.new_child(egui::UiBuilder::new().max_rect(body).layout(egui::Layout::top_down(egui::Align::Min)));
        let generated = QuickTask { name: String::new(), capture: e.capture.clone(), upload: e.upload.clone() }.label();
        let placeholder = if generated.is_empty() { "Separator".to_string() } else { generated };
        egui::ScrollArea::vertical().id_salt("qte-item-scroll").auto_shrink([false, false]).show(&mut child, |ui| {
            let w = ui.available_width() - 4.0;
            ui.spacing_mut().item_spacing = vec2(0.0, 3.0);
            ui.label(egui::RichText::new("Menu text").font(theme::ui(13.0)).color(sx.text));
            let (r, _) = ui.allocate_exact_size(vec2(w, 32.0), Sense::hover());
            ui.painter().rect_filled(r, CornerRadius::same(4), sx.control);
            let mut tb = ui.new_child(egui::UiBuilder::new().max_rect(r));
            let edit = egui::TextEdit::singleline(&mut e.name)
                .font(theme::ui(13.0))
                .text_color(sx.text)
                .hint_text(egui::RichText::new(&placeholder).color(sx.text_secondary.gamma_multiply(0.7)))
                .frame(egui::Frame::NONE.inner_margin(egui::Margin::symmetric(8, 4)))
                .align(Align2::LEFT_CENTER)
                .desired_width(w)
                .min_size(r.size());
            let resp = tb.add(edit);
            ui.painter().rect_stroke(r, CornerRadius::same(4), Stroke::new(1.0, if resp.has_focus() { sx.accent_border } else { sx.control_border }), StrokeKind::Inside);
            if std::mem::take(&mut e.focus) {
                resp.request_focus();
            }
            ui.label(egui::RichText::new("Leave empty to generate the menu text from the selected actions.").font(theme::ui(12.0)).color(sx.text_secondary));
            ui.add_space(10.0 - 3.0);
            // Two equal columns, 8 apart.
            let col_w = (w - 8.0) / 2.0;
            let top = ui.cursor().min;
            let rows_c = AFTER_CAPTURE.len() as f32;
            let rows_u = AFTER_UPLOAD.len() as f32;
            let col_h = |rows: f32| 10.0 + 19.0 + 5.0 + rows * 34.0 + 10.0;
            let h = col_h(rows_c.max(rows_u));
            let (_, _) = ui.allocate_exact_size(vec2(w, h), Sense::hover());
            for (k, (heading, all, done, chosen, info)) in [
                ("After capture tasks", AFTER_CAPTURE, AFTER_CAPTURE_DONE, &mut e.capture, AFTER_CAPTURE_INFO),
                ("After upload tasks", AFTER_UPLOAD, AFTER_UPLOAD_DONE, &mut e.upload, AFTER_UPLOAD_INFO),
            ]
            .into_iter()
            .enumerate()
            {
                let col = ERect::from_min_size(pos2(top.x + k as f32 * (col_w + 8.0), top.y), vec2(col_w, h));
                let pt = ui.painter();
                pt.rect_filled(col, CornerRadius::same(5), sx.control);
                pt.rect_stroke(col, CornerRadius::same(5), Stroke::new(1.0, sx.border), StrokeKind::Inside);
                pt.text(pos2(col.min.x + 10.0, col.min.y + 10.0), Align2::LEFT_TOP, heading, theme::semibold(14.0), sx.text);
                let mut y = col.min.y + 10.0 + 19.0 + 5.0;
                for flag in all.iter().copied() {
                    let label = info.iter().find(|(f, _, _)| *f == flag).map(|(_, l, _)| *l).unwrap_or(flag);
                    let can = done.contains(&flag);
                    let mut on = chosen.contains(&flag);
                    let r = ERect::from_min_size(pos2(col.min.x + 10.0, y + 1.0), vec2(col.width() - 20.0, 32.0));
                    let mut c = ui.new_child(egui::UiBuilder::new().max_rect(r).layout(egui::Layout::left_to_right(egui::Align::Center)));
                    let resp = crate::settingsui::check_box_response(&mut c, sx, label, &mut on, can);
                    if !can {
                        resp.on_hover_text("Not in LawyerX yet");
                    }
                    if on != chosen.contains(&flag) {
                        if on {
                            chosen.push(flag);
                        } else {
                            chosen.retain(|f| *f != flag);
                        }
                        // Enum order, as ShareX stores flags.
                        chosen.sort_by_key(|f| all.iter().position(|x| x == f));
                    }
                    y += 34.0;
                }
            }
        });
        if save {
            self.save_item(presets);
            return true;
        }
        if cancel {
            self.editor = None;
        }
        false
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_defaults_are_sharex_s() {
        let d = defaults();
        let labels: Vec<String> = d.iter().map(QuickTask::label).collect();
        assert_eq!(labels, ["Save, Upload, Copy URL", "Save, Copy image", "Save, Copy image file", "Annotate, Save, Upload, Copy URL", "", "Upload, Copy URL", "Save", "Copy image", "Annotate"]);
        assert!(!d[4].is_valid(), "the fifth is a separator");
        // Enum order, whatever order the file has them in.
        assert_eq!(d[1].capture, ["CopyImageToClipboard", "SaveImageToFile"]);
        assert_eq!(d[0].upload, ["CopyURLToClipboard"]);
        assert_eq!(presets(&AppDoc::default()), d);
    }

    #[test]
    fn unnamed_presets_are_named_from_their_tasks() {
        let p = QuickTask { name: String::new(), capture: vec!["SaveImageToFile", "UploadImageToHost"], upload: vec!["CopyURLToClipboard"] };
        assert_eq!(p.label(), "Save image to file, Upload image to host, Copy URL to clipboard");
        assert_eq!(p.summary(), "Save image to file, Upload image to host  \u{2022}  After upload: Copy URL to clipboard");
        // Without uploading, after upload tasks are not part of the name.
        let q = QuickTask { name: String::new(), capture: vec!["CopyImageToClipboard"], upload: vec!["OpenURL"] };
        assert_eq!(q.label(), "Copy image to clipboard");
        assert_eq!(q.icon(), "clipboard-image");
    }

    #[test]
    fn presets_round_trip_through_the_document() {
        let mut doc = AppDoc::default();
        let list = vec![QuickTask { name: "Pin".into(), capture: vec!["PinToScreen"], upload: vec![] }, QuickTask::default()];
        set_presets(&mut doc, &list);
        assert_eq!(presets(&doc), list);
        let v = doc.get("QuickTaskPresets").unwrap();
        assert_eq!(v[0]["AfterUploadTasks"], "None");
        assert!(v[1]["Name"].is_null());
    }

    #[test]
    fn the_menu_has_continue_presets_edit_and_cancel() {
        let (entries, choices) = menu_entries(&defaults());
        let labels: Vec<&str> = entries.iter().map(|e| if let MenuEntry::Item { label, .. } = e { label.as_str() } else { "-" }).collect();
        assert_eq!(labels, ["Continue", "-", "Save, Upload, Copy URL", "Save, Copy image", "Save, Copy image file", "Annotate, Save, Upload, Copy URL", "-", "Upload, Copy URL", "Save", "Copy image", "Annotate", "-", "Edit this menu...", "-", "Cancel"]);
        assert_eq!(choices.first(), Some(&Choice::Continue));
        assert_eq!(choices.last(), Some(&Choice::Cancel));
        // Every item answers with its own choice.
        for e in &entries {
            if let MenuEntry::Item { action, label, .. } = e {
                match &choices[*action as usize] {
                    Choice::Preset(p) => assert_eq!(&p.label(), label),
                    _ => {}
                }
            }
        }
        // No presets: no separator before Edit this menu...
        let (entries, _) = menu_entries(&[]);
        assert_eq!(entries.len(), 5);
    }

    #[test]
    fn editing_saves_moves_and_removes() {
        let mut e = QuickTaskEditor::default();
        let mut list = defaults();
        e.selected = Some(0);
        e.edit(&list, None);
        e.editor.as_mut().unwrap().capture = vec!["PinToScreen"];
        e.save_item(&mut list);
        assert_eq!(list.len(), 10);
        assert_eq!(e.selected, Some(9));
        assert_eq!(list[9].label(), "Pin to screen");
        e.edit(&list, Some(9));
        e.editor.as_mut().unwrap().name = "Pin it".into();
        e.save_item(&mut list);
        assert_eq!(list[9].name, "Pin it");
        assert!(e.move_selected(&mut list, -1));
        assert_eq!(list[8].name, "Pin it");
        assert!(e.remove_selected(&mut list));
        assert_eq!(list.len(), 9);
        assert_eq!(e.selected, Some(8));
    }
}
