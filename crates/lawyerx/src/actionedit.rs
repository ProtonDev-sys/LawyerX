//! The Actions page's list and its action editor panel (TaskSettingsWindow: the Actions page
//! and the "Add action" / "Edit action" overlay), editing TaskSettings.ExternalPrograms.

use crate::settingsui::{self as sui, PageUi};
use crate::sx::{self, Sx};
use crate::tasksettings::TaskDoc;
use crate::theme;
use egui::{pos2, vec2, Align2, Color32, CornerRadius, Rect, Sense, Stroke, StrokeKind};
use serde_json::{json, Value};

/// The page's state between frames: the selected row and an open editor.
#[derive(Default)]
pub struct ActionsUi {
    pub selected: Option<usize>,
    pub edit: Option<ActionEdit>,
}

/// The action being added (index None) or edited.
pub struct ActionEdit {
    index: Option<usize>,
    name: String,
    pub path: String,
    args: String,
    output_ext: String,
    extensions: String,
    hidden: bool,
    delete_input: bool,
    error: Option<&'static str>,
    focus_name: bool,
}

impl ActionsUi {
    /// Opens the editor for a new action (Add...).
    #[cfg(test)]
    pub fn add(&mut self) {
        self.edit = Some(ActionEdit::new());
    }
}

fn programs(doc: &TaskDoc) -> Vec<Value> {
    doc.get("ExternalPrograms").and_then(Value::as_array).cloned().unwrap_or_default()
}

fn s(v: &Value, k: &str) -> String {
    v.get(k).and_then(Value::as_str).unwrap_or("").to_string()
}

fn b(v: &Value, k: &str) -> bool {
    v.get(k).and_then(Value::as_bool).unwrap_or(false)
}

impl ActionEdit {
    fn new() -> Self {
        // A new ExternalProgram's arguments are "$input" in quotes.
        Self { index: None, name: String::new(), path: String::new(), args: "\"$input\"".into(), output_ext: String::new(), extensions: String::new(), hidden: false, delete_input: false, error: None, focus_name: true }
    }

    fn of(index: usize, v: &Value) -> Self {
        Self { index: Some(index), name: s(v, "Name"), path: s(v, "Path"), args: s(v, "Args"), output_ext: s(v, "OutputExtension"), extensions: s(v, "Extensions"), hidden: b(v, "HiddenWindow"), delete_input: b(v, "DeleteInputFile"), error: None, focus_name: true }
    }
}

/// The Actions card's list and buttons; Add... and Edit... open the editor.
pub fn page(p: &mut PageUi, doc: &mut TaskDoc, live: bool, st: &mut ActionsUi) {
    let mut list = programs(doc);
    let words: Vec<String> = list.iter().flat_map(|v| [s(v, "Name"), s(v, "Path")]).collect();
    let words: Vec<&str> = words.iter().map(String::as_str).collect();
    let mut changed = false;
    p.enabled(live, |p| {
        p.custom(&words, |ui, sx, enabled| {
            let (r, _) = ui.allocate_exact_size(vec2(ui.available_width(), 230.0), Sense::hover());
            ui.painter().rect_filled(r, 0.0, sx.bg_main);
            ui.painter().rect_stroke(r, 0.0, Stroke::new(1.0, sx.border), StrokeKind::Inside);
            let font = sui::label_font();
            let dim = |c: Color32| if enabled { c } else { c.gamma_multiply(0.45) };
            // The rows scroll inside the box, so a list of any length can be reached.
            let mut outer = ui.new_child(egui::UiBuilder::new().max_rect(r.shrink(2.0)).layout(egui::Layout::top_down(egui::Align::Min)));
            let rows_h = list.len() as f32 * 34.0 + 4.0;
            egui::ScrollArea::vertical().id_salt("actions-list").max_height(r.height() - 4.0).auto_shrink([false, false]).show(&mut outer, |ui| {
            let (area, _) = ui.allocate_exact_size(vec2(ui.available_width(), rows_h), Sense::hover());
            let painter = ui.painter().clone();
            for (i, v) in list.iter_mut().enumerate() {
                let row = Rect::from_min_size(pos2(area.min.x + 2.0, area.min.y + 2.0 + i as f32 * 34.0), vec2(area.width() - 4.0, 30.0));
                let resp = ui.interact(row, egui::Id::NULL.with(("action-row", i)), if enabled { Sense::click() } else { Sense::hover() });
                if resp.clicked() {
                    st.selected = Some(i);
                }
                if st.selected == Some(i) {
                    painter.rect_filled(row, CornerRadius::same(4), sx.control_hover);
                } else if enabled && resp.hovered() {
                    painter.rect_filled(row, CornerRadius::same(4), sx.control_hover.gamma_multiply(0.5));
                }
                // The check box: Enable action.
                let mut on = b(v, "IsActive");
                let mut child = ui.new_child(egui::UiBuilder::new().max_rect(Rect::from_min_size(pos2(row.min.x + 6.0, row.min.y), vec2(24.0, row.height()))).layout(egui::Layout::left_to_right(egui::Align::Center)));
                let cr = sui::check_box_response(&mut child, sx, "", &mut on, enabled).on_hover_text("Enable action");
                if cr.clicked() {
                    v["IsActive"] = json!(on);
                    st.selected = Some(i);
                    changed = true;
                }
                let name = s(v, "Name");
                let x = row.min.x + 36.0;
                let g = painter.layout_no_wrap(name.clone(), font.clone(), dim(sx.text));
                let nw = g.size().x;
                painter.galley(pos2(x, row.center().y - g.size().y / 2.0), g, dim(sx.text));
                let rest = row.max.x - (x + nw + 8.0) - 6.0;
                if rest > 20.0 {
                    let path = crate::mainwin::truncate(&painter, &format!("\u{2014} {}", s(v, "Path")), font.clone(), rest);
                    painter.text(pos2(x + nw + 8.0, row.center().y), Align2::LEFT_CENTER, path, font.clone(), dim(sx.text_secondary));
                }
            }
            });
        });
        p.line(|p| {
            if p.button("Add...") {
                st.edit = Some(ActionEdit::new());
            }
            if p.button("Edit...") {
                if let Some(i) = st.selected.filter(|i| *i < list.len()) {
                    st.edit = Some(ActionEdit::of(i, &list[i]));
                }
            }
            if p.button("Duplicate") {
                if let Some(i) = st.selected.filter(|i| *i < list.len()) {
                    list.push(list[i].clone());
                    st.selected = Some(list.len() - 1);
                    changed = true;
                }
            }
            if p.button("Remove") {
                if let Some(i) = st.selected.filter(|i| *i < list.len()) {
                    list.remove(i);
                    st.selected = None;
                    changed = true;
                }
            }
        });
    });
    if changed {
        doc.set("ExternalPrograms", Value::Array(list));
    }
}

/// What the editor asks of its host.
pub enum EditorRequest {
    /// Pick the program with the system's open dialog.
    Browse,
}

/// The action editor panel over the window (640 wide, padding 16, radius 8). Saves into
/// `doc` when Save is pressed.
pub fn editor(ui: &mut egui::Ui, full: Rect, sx: &Sx, st: &mut ActionsUi, doc: &mut TaskDoc) -> Option<EditorRequest> {
    let e = st.edit.as_mut()?;
    let mut request = None;
    let mut close = false;
    let mut save = false;
    // The dimmed window behind takes the clicks.
    ui.set_clip_rect(full);
    ui.allocate_rect(full, Sense::click());
    ui.painter().rect_filled(full, 0.0, sx.overlay_modal);
    let w = 640.0f32.min(full.width() - 32.0);
    let h = 560.0f32.min(full.height() - 32.0).min(590.0);
    let panel = Rect::from_center_size(full.center(), vec2(w, h));
    ui.painter().rect_filled(panel, CornerRadius::same(8), sx.bg_main);
    ui.painter().rect_stroke(panel, CornerRadius::same(8), Stroke::new(1.0, sx.border), StrokeKind::Inside);
    let inner = panel.shrink(16.0);
    let mut child = ui.new_child(egui::UiBuilder::new().max_rect(inner).layout(egui::Layout::top_down(egui::Align::Min)));
    let ui = &mut child;
    ui.spacing_mut().item_spacing = vec2(8.0, 6.0);
    let font = theme::ui(sx::FONT);
    // Header: the icon, the title and its hint, and a close button.
    let (head, _) = ui.allocate_exact_size(vec2(inner.width(), 44.0), Sense::hover());
    let painter = ui.painter().clone();
    crate::icons::modern(&painter, "zap", Rect::from_min_size(head.min, vec2(24.0, 24.0)), 21.0, sx.accent_icon);
    let title = if e.index.is_some() { "Edit action" } else { "Add action" };
    painter.text(pos2(head.min.x + 32.0, head.min.y), Align2::LEFT_TOP, title, theme::semibold(19.0), sx.text);
    painter.text(pos2(head.min.x + 32.0, head.min.y + 26.0), Align2::LEFT_TOP, "Run an external program as part of a capture workflow.", font.clone(), sx.text_secondary);
    let close_r = Rect::from_min_size(pos2(head.max.x - 28.0, head.min.y), vec2(28.0, 28.0));
    let cr = ui.interact(close_r, egui::Id::NULL.with("action-editor-close"), Sense::click()).on_hover_text("Close");
    if cr.hovered() {
        painter.rect_filled(close_r, CornerRadius::same(4), sx.control_hover);
    }
    crate::icons::modern(&painter, "close", close_r, 16.0, sx.text);
    if cr.clicked() {
        close = true;
    }
    ui.add_space(12.0);
    let label = |ui: &mut egui::Ui, t: &str| {
        ui.label(egui::RichText::new(t).font(font.clone()).color(sx.text));
    };
    let fw = inner.width();
    label(ui, "Name");
    let name_resp = sui::text_box_response(ui, sx, &mut e.name, fw, true);
    if std::mem::take(&mut e.focus_name) {
        name_resp.request_focus();
    }
    label(ui, "File path");
    ui.horizontal(|ui| {
        sui::text_box(ui, sx, &mut e.path, fw - 40.0, true);
        let (r, resp) = ui.allocate_exact_size(vec2(32.0, 32.0), Sense::click());
        ui.painter().rect_filled(r, CornerRadius::same(4), if resp.hovered() { sx.control_hover } else { sx.control });
        ui.painter().rect_stroke(r, CornerRadius::same(4), Stroke::new(1.0, sx.control_border), StrokeKind::Inside);
        crate::icons::modern(ui.painter(), "folder", r, 15.0, sx.text);
        if resp.on_hover_text("Browse...").clicked() {
            request = Some(EditorRequest::Browse);
        }
    });
    label(ui, "Arguments");
    let args_resp = sui::text_box_response(ui, sx, &mut e.args, fw, true);
    let args_id = args_resp.id;
    // Right-click inserts a token at the cursor, replacing the selection.
    args_resp.context_menu(|ui| {
        for (token, what) in [("$input", "File path"), ("$output", "File path with output file name extension")] {
            if ui.button(format!("{token} \u{2014} {what}")).clicked() {
                let state = egui::TextEdit::load_state(ui.ctx(), args_id);
                let range = state.and_then(|s| s.cursor.char_range()).map(|r| {
                    let (a, b) = (r.primary.index.0.min(r.secondary.index.0), r.primary.index.0.max(r.secondary.index.0));
                    (a, b)
                });
                let chars: Vec<char> = e.args.chars().collect();
                let (a, b) = range.unwrap_or((chars.len(), chars.len()));
                let (a, b) = (a.min(chars.len()), b.min(chars.len()));
                e.args = chars[..a].iter().chain(token.chars().collect::<Vec<_>>().iter()).chain(chars[b..].iter()).collect();
                ui.close();
            }
        }
    });
    ui.label(egui::RichText::new("Right-click to insert an input or output file token.").font(font.clone()).color(sx.text_secondary));
    label(ui, "Output file name extension (empty uses the same file name)");
    sui::text_box(ui, sx, &mut e.output_ext, fw, true);
    label(ui, "Extension filter (example: jpg png mp4)");
    sui::text_box(ui, sx, &mut e.extensions, fw, true);
    ui.add_space(4.0);
    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = 18.0;
        sui::check_box_response(ui, sx, "Hidden window", &mut e.hidden, true);
        let can_delete = !e.output_ext.is_empty();
        sui::check_box_response(ui, sx, "Delete input file", &mut e.delete_input, can_delete);
    });
    if let Some(err) = e.error {
        ui.add_space(4.0);
        ui.label(egui::RichText::new(err).font(font.clone()).color(sx.error));
    }
    // Footer, right-aligned.
    let footer = Rect::from_min_max(pos2(inner.min.x, inner.max.y - 32.0), inner.max);
    let mut f = ui.new_child(egui::UiBuilder::new().max_rect(footer).layout(egui::Layout::right_to_left(egui::Align::Center)));
    if sui::button_min(&mut f, sx, "Cancel", 84.0, true).clicked() {
        close = true;
    }
    if sui::button_min(&mut f, sx, "Save", 84.0, true).clicked() {
        save = true;
    }
    if save {
        if e.name.trim().is_empty() {
            e.error = Some("Name can't be empty.");
            e.focus_name = true;
        } else if e.path.trim().is_empty() {
            e.error = Some("File path can't be empty.");
        } else {
            let mut list = programs(doc);
            let mut v = match e.index {
                Some(i) if i < list.len() => list[i].clone(),
                _ => json!({ "IsActive": true }),
            };
            v["Name"] = json!(e.name);
            v["Path"] = json!(e.path);
            v["Args"] = json!(e.args);
            v["OutputExtension"] = json!(e.output_ext);
            v["Extensions"] = json!(e.extensions);
            v["HiddenWindow"] = json!(e.hidden);
            v["DeleteInputFile"] = json!(e.delete_input);
            match e.index {
                Some(i) if i < list.len() => list[i] = v,
                _ => {
                    list.push(v);
                    st.selected = Some(list.len() - 1);
                }
            }
            doc.set("ExternalPrograms", Value::Array(list));
            close = true;
        }
    }
    if close {
        st.edit = None;
    }
    request
}
