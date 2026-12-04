//! The Watch folders page's list and its editor overlay (TaskSettingsWindow: the Watch folders
//! page and "Add watch folder" / "Edit watch folder"), editing TaskSettings.WatchFolderList.

use crate::settingsui::{self as sui, PageUi};
use crate::sx::{self, Sx};
use crate::tasksettings::TaskDoc;
use crate::theme;
use egui::{pos2, vec2, Align2, CornerRadius, Rect, Sense, Stroke, StrokeKind};
use serde_json::{json, Value};

#[derive(Default)]
pub struct WatchUi {
    pub selected: Option<usize>,
    pub edit: Option<WatchEdit>,
}

/// The folder being added (index None) or edited.
pub struct WatchEdit {
    index: Option<usize>,
    pub path: String,
    filter: String,
    subfolders: bool,
    move_files: bool,
    focus: bool,
}

pub fn folders(doc: &TaskDoc) -> Vec<Value> {
    doc.get("WatchFolderList").and_then(Value::as_array).cloned().unwrap_or_default()
}

fn s(v: &Value, k: &str) -> String {
    v.get(k).and_then(Value::as_str).unwrap_or("").to_string()
}

fn b(v: &Value, k: &str) -> bool {
    v.get(k).and_then(Value::as_bool).unwrap_or(false)
}

/// TaskSettingsWindow_WatchFolderSummary.
pub fn title(v: &Value) -> String {
    format!("{} \u{2014} {} \u{2014} Include subfolders: {}", s(v, "FolderPath"), s(v, "Filter"), if b(v, "IncludeSubdirectories") { "Yes" } else { "No" })
}

impl WatchEdit {
    fn new() -> Self {
        Self { index: None, path: String::new(), filter: String::new(), subfolders: false, move_files: false, focus: true }
    }

    fn of(index: usize, v: &Value) -> Self {
        Self { index: Some(index), path: s(v, "FolderPath"), filter: s(v, "Filter"), subfolders: b(v, "IncludeSubdirectories"), move_files: b(v, "MoveFilesToScreenshotsFolder"), focus: true }
    }
}

/// The Watch folders card: the check box, the list, Add / Edit / Remove.
pub fn page(p: &mut PageUi, doc: &mut TaskDoc, st: &mut WatchUi) {
    let mut list = folders(doc);
    let rows: Vec<String> = list.iter().map(title).collect();
    let words: Vec<&str> = rows.iter().map(String::as_str).collect();
    let mut changed = false;
    p.custom(&words, |ui, sx, enabled| {
        let (r, _) = ui.allocate_exact_size(vec2(ui.available_width(), 230.0), Sense::hover());
        ui.painter().rect_filled(r, 0.0, sx.bg_main);
        ui.painter().rect_stroke(r, 0.0, Stroke::new(1.0, sx.border), StrokeKind::Inside);
        let font = sui::label_font();
        let mut outer = ui.new_child(egui::UiBuilder::new().max_rect(r.shrink(2.0)).layout(egui::Layout::top_down(egui::Align::Min)));
        let rows_h = rows.len() as f32 * 34.0 + 4.0;
        egui::ScrollArea::vertical().id_salt("watch-list").max_height(r.height() - 4.0).auto_shrink([false, false]).show(&mut outer, |ui| {
            let (area, _) = ui.allocate_exact_size(vec2(ui.available_width(), rows_h), Sense::hover());
            let painter = ui.painter().clone();
            for (i, text) in rows.iter().enumerate() {
                let row = Rect::from_min_size(pos2(area.min.x + 2.0, area.min.y + 2.0 + i as f32 * 34.0), vec2(area.width() - 4.0, 30.0));
                let resp = ui.interact(row, egui::Id::NULL.with(("watch-row", i)), if enabled { Sense::click() } else { Sense::hover() });
                if resp.clicked() {
                    st.selected = Some(i);
                }
                if resp.double_clicked() {
                    st.edit = Some(WatchEdit::of(i, &list[i]));
                }
                if st.selected == Some(i) {
                    painter.rect_filled(row, CornerRadius::same(4), sx.control_hover);
                } else if enabled && resp.hovered() {
                    painter.rect_filled(row, CornerRadius::same(4), sx.control_hover.gamma_multiply(0.5));
                }
                let shown = crate::mainwin::truncate(&painter, text, font.clone(), row.width() - 16.0);
                painter.text(pos2(row.min.x + 8.0, row.center().y), Align2::LEFT_CENTER, shown, font.clone(), sx.text);
            }
        });
    });
    p.line(|p| {
        if p.button("Add...") {
            st.edit = Some(WatchEdit::new());
        }
        if p.button("Edit...") {
            if let Some(i) = st.selected.filter(|i| *i < list.len()) {
                st.edit = Some(WatchEdit::of(i, &list[i]));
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
    if changed {
        doc.set("WatchFolderList", Value::Array(list));
    }
}

/// What the editor asks of its host.
pub enum EditorRequest {
    /// Choose the folder with the system's folder dialog.
    Browse,
}

/// The editor panel over the window (600 wide, padding 16, radius 8). Saves into `doc` on Save.
pub fn editor(ui: &mut egui::Ui, full: Rect, sx: &Sx, st: &mut WatchUi, doc: &mut TaskDoc) -> Option<EditorRequest> {
    let e = st.edit.as_mut()?;
    let mut request = None;
    let (mut close, mut save) = (false, false);
    ui.set_clip_rect(full);
    ui.allocate_rect(full, Sense::click());
    ui.painter().rect_filled(full, 0.0, sx.overlay_modal);
    let w = 600.0f32.min(full.width() - 32.0);
    let h = 360.0f32.min(full.height() - 32.0);
    let panel = Rect::from_center_size(full.center(), vec2(w, h));
    ui.painter().rect_filled(panel, CornerRadius::same(8), sx.bg_panel);
    ui.painter().rect_stroke(panel, CornerRadius::same(8), Stroke::new(1.0, sx.border), StrokeKind::Inside);
    let inner = panel.shrink(16.0);
    let mut child = ui.new_child(egui::UiBuilder::new().max_rect(inner).layout(egui::Layout::top_down(egui::Align::Min)));
    let ui = &mut child;
    ui.spacing_mut().item_spacing = vec2(8.0, 3.0);
    let font = theme::ui(sx::FONT);
    let (head, _) = ui.allocate_exact_size(vec2(inner.width(), 44.0), Sense::hover());
    let painter = ui.painter().clone();
    crate::icons::modern(&painter, "folder-search", Rect::from_min_size(head.min, vec2(24.0, 24.0)), 21.0, sx.accent_icon);
    painter.text(pos2(head.min.x + 33.0, head.min.y), Align2::LEFT_TOP, if e.index.is_some() { "Edit watch folder" } else { "Add watch folder" }, theme::semibold(19.0), sx.text);
    painter.text(pos2(head.min.x + 33.0, head.min.y + 26.0), Align2::LEFT_TOP, "Upload files when they are created in this folder.", font.clone(), sx.text_secondary);
    ui.add_space(12.0);
    let label = |ui: &mut egui::Ui, t: &str| {
        ui.label(egui::RichText::new(t).font(font.clone()).color(sx.text));
    };
    let fw = inner.width();
    label(ui, "Folder path");
    ui.horizontal(|ui| {
        let r = sui::text_box_response(ui, sx, &mut e.path, fw - 38.0, true);
        if std::mem::take(&mut e.focus) {
            r.request_focus();
        }
        let (b, resp) = ui.allocate_exact_size(vec2(32.0, 32.0), Sense::click());
        ui.painter().rect_filled(b, CornerRadius::same(4), if resp.hovered() { sx.control_hover } else { sx.control });
        ui.painter().rect_stroke(b, CornerRadius::same(4), Stroke::new(1.0, sx.control_border), StrokeKind::Inside);
        crate::icons::modern(ui.painter(), "folder", b, 15.0, sx.text);
        if resp.on_hover_text("Browse...").clicked() {
            request = Some(EditorRequest::Browse);
        }
    });
    ui.add_space(5.0);
    label(ui, "Filter");
    sui::text_box(ui, sx, &mut e.filter, fw, true);
    ui.label(egui::RichText::new("Example: *.png").font(theme::ui(12.0)).color(sx.text_secondary));
    ui.add_space(5.0);
    sui::check_box_response(ui, sx, "Include subdirectories", &mut e.subfolders, true);
    sui::check_box_response(ui, sx, "Move file to screenshots folder", &mut e.move_files, true);
    let footer = Rect::from_min_max(pos2(inner.min.x, inner.max.y - 32.0), inner.max);
    let mut f = ui.new_child(egui::UiBuilder::new().max_rect(footer).layout(egui::Layout::right_to_left(egui::Align::Center)));
    if sui::button_min(&mut f, sx, "Cancel", 84.0, true).clicked() {
        close = true;
    }
    if sui::button_min(&mut f, sx, "Save", 84.0, true).clicked() {
        save = true;
    }
    if f.input(|i| i.key_pressed(egui::Key::Escape)) {
        close = true;
    }
    if save {
        let mut list = folders(doc);
        let v = json!({ "FolderPath": e.path, "Filter": e.filter, "IncludeSubdirectories": e.subfolders, "MoveFilesToScreenshotsFolder": e.move_files });
        match e.index {
            Some(i) if i < list.len() => list[i] = v,
            _ => {
                list.push(v);
                st.selected = Some(list.len() - 1);
            }
        }
        doc.set("WatchFolderList", Value::Array(list));
        close = true;
    }
    if close {
        st.edit = None;
    }
    request
}
