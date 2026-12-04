//! Application settings > Clipboard formats: the list, Add / Edit / Remove, and the
//! "Add clipboard format" / "Edit clipboard format" overlay (ApplicationSettingsWindow's
//! ClipboardFormatEditorOverlay), editing ClipboardContentFormats.

use crate::appsettings::AppDoc;
use crate::codemenu::{self, VarMenu};
use crate::menus::{self, Outcome, Popup};
use crate::settingsui::{self as sui, PageUi};
use crate::sx::{self, Sx};
use crate::theme;
use egui::{pos2, vec2, Align2, CornerRadius, Rect, Sense, Stroke, StrokeKind};
use serde_json::{json, Value};

#[derive(Default)]
pub struct ClipUi {
    pub selected: Option<usize>,
    pub edit: Option<ClipEdit>,
}

/// The format being added (index None) or edited.
pub struct ClipEdit {
    index: Option<usize>,
    description: String,
    format: String,
    error: Option<String>,
    focus: Focus,
    /// The format box's selection (chars), for a variable from the menu.
    sel: (usize, usize),
    menu: Option<(Popup, VarMenu)>,
}

#[derive(Clone, Copy, PartialEq)]
enum Focus {
    None,
    Description,
    Format,
    /// The format box, with the caret here.
    FormatAt(usize),
}

pub fn formats(doc: &AppDoc) -> Vec<Value> {
    doc.get("ClipboardContentFormats").and_then(Value::as_array).cloned().unwrap_or_default()
}

fn s(v: &Value, k: &str) -> String {
    v.get(k).and_then(Value::as_str).unwrap_or("").to_string()
}

impl ClipEdit {
    fn new(index: Option<usize>, v: Option<&Value>) -> Self {
        Self { index, description: v.map(|v| s(v, "Description")).unwrap_or_default(), format: v.map(|v| s(v, "Format")).unwrap_or_default(), error: None, focus: Focus::Description, sel: (0, 0), menu: None }
    }

    /// OnSaveClipboardFormatClick's checks: the error, and the box it belongs to.
    fn check(&self) -> Result<(), (&'static str, Focus)> {
        if self.description.trim().is_empty() {
            return Err(("Description can't be empty.", Focus::Description));
        }
        if self.format.trim().is_empty() {
            return Err(("Format can't be empty.", Focus::Format));
        }
        Ok(())
    }
}

impl ClipUi {
    /// "Add...": an empty editor.
    pub fn add(&mut self) {
        self.edit = Some(ClipEdit::new(None, None));
    }
}

const ROW_H: f32 = 44.0;

/// The page: the hint, the list (description over the format), Add / Edit / Remove.
pub fn page(p: &mut PageUi, doc: &mut AppDoc, st: &mut ClipUi) {
    p.hint("These formats appear under the Copy submenu in the main window context menu.");
    let mut list = formats(doc);
    let rows: Vec<(String, String)> = list.iter().map(|v| (s(v, "Description"), s(v, "Format"))).collect();
    let mut words: Vec<&str> = Vec::new();
    for (d, f) in &rows {
        words.push(d);
        words.push(f);
    }
    let mut changed = false;
    p.card("", |p| {
        p.custom(&words, |ui, sx, enabled| {
            let (r, _) = ui.allocate_exact_size(vec2(ui.available_width(), 260.0f32.max(rows.len() as f32 * ROW_H + 8.0).min(420.0)), Sense::hover());
            ui.painter().rect_filled(r, 0.0, sx.bg_main);
            ui.painter().rect_stroke(r, 0.0, Stroke::new(1.0, sx.border), StrokeKind::Inside);
            let font = sui::label_font();
            let small = theme::ui(12.0);
            let mut outer = ui.new_child(egui::UiBuilder::new().max_rect(r.shrink(2.0)).layout(egui::Layout::top_down(egui::Align::Min)));
            let rows_h = rows.len() as f32 * ROW_H + 4.0;
            egui::ScrollArea::vertical().id_salt("clipboard-formats").max_height(r.height() - 4.0).auto_shrink([false, false]).show(&mut outer, |ui| {
                let (area, _) = ui.allocate_exact_size(vec2(ui.available_width(), rows_h), Sense::hover());
                let painter = ui.painter().clone();
                for (i, (d, f)) in rows.iter().enumerate() {
                    let row = Rect::from_min_size(pos2(area.min.x + 2.0, area.min.y + 2.0 + i as f32 * ROW_H), vec2(area.width() - 4.0, ROW_H - 4.0));
                    let resp = ui.interact(row, egui::Id::NULL.with(("clip-row", i)), if enabled { Sense::click() } else { Sense::hover() });
                    if resp.clicked() {
                        st.selected = Some(i);
                    }
                    if st.selected == Some(i) {
                        painter.rect_filled(row, CornerRadius::same(4), sx.control_hover);
                    } else if enabled && resp.hovered() {
                        painter.rect_filled(row, CornerRadius::same(4), sx.control_hover.gamma_multiply(0.5));
                    }
                    let w = row.width() - 16.0;
                    painter.text(pos2(row.min.x + 8.0, row.min.y + 4.0), Align2::LEFT_TOP, crate::mainwin::truncate(&painter, d, font.clone(), w), font.clone(), sx.text);
                    let one_line = f.replace(['\r', '\n'], " ");
                    painter.text(pos2(row.min.x + 8.0, row.min.y + 22.0), Align2::LEFT_TOP, crate::mainwin::truncate(&painter, &one_line, small.clone(), w), small.clone(), sx.text_secondary);
                }
            });
        });
        let has = st.selected.is_some_and(|i| i < list.len());
        p.line(|p| {
            if p.button("Add...") {
                st.add();
            }
            if p.enabled(has, |p| p.button("Edit...")) {
                if let Some(i) = st.selected {
                    st.edit = Some(ClipEdit::new(Some(i), list.get(i)));
                }
            }
            if p.enabled(has, |p| p.button("Remove")) {
                if let Some(i) = st.selected.filter(|i| *i < list.len()) {
                    list.remove(i);
                    st.selected = None;
                    changed = true;
                }
            }
        });
    });
    if changed {
        doc.set("ClipboardContentFormats", Value::Array(list));
    }
}

/// The editor panel over the window (640 wide, at most 560 high). Saves into `doc` on Save;
/// true when something was saved.
pub fn editor(ui: &mut egui::Ui, full: Rect, sx: &Sx, dark: bool, st: &mut ClipUi, doc: &mut AppDoc) -> bool {
    let Some(e) = st.edit.as_mut() else { return false };
    let (mut close, mut save) = (false, false);
    ui.set_clip_rect(full);
    ui.allocate_rect(full, Sense::click());
    ui.painter().rect_filled(full, 0.0, sx.overlay_modal);
    let w = 640.0f32.min(full.width() - 32.0);
    let h = 560.0f32.min(full.height() - 32.0);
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
    crate::icons::modern(&painter, "clipboard-list", Rect::from_min_size(head.min, vec2(24.0, 24.0)), 21.0, sx.accent_icon);
    painter.text(pos2(head.min.x + 33.0, head.min.y), Align2::LEFT_TOP, if e.index.is_some() { "Edit clipboard format" } else { "Add clipboard format" }, theme::semibold(19.0), sx.text);
    painter.text(pos2(head.min.x + 33.0, head.min.y + 26.0), Align2::LEFT_TOP, "Customize the text copied from completed uploads.", font.clone(), sx.text_secondary);
    ui.add_space(12.0);
    let fw = inner.width();
    let label = |ui: &mut egui::Ui, t: &str| {
        ui.label(egui::RichText::new(t).font(font.clone()).color(sx.text));
    };
    label(ui, "Description");
    let r = sui::text_box_response(ui, sx, &mut e.description, fw, true);
    if e.focus == Focus::Description {
        r.request_focus();
        e.focus = Focus::None;
    }
    ui.add_space(5.0);
    label(ui, "Format");
    // The format box: 150 high, several lines, wrapping.
    let (bx, _) = ui.allocate_exact_size(vec2(fw, 150.0), Sense::hover());
    let id = egui::Id::NULL.with("clipboard-format-text");
    {
        let p = ui.painter();
        p.rect_filled(bx, CornerRadius::same(4), sx.control);
        p.rect_stroke(bx, CornerRadius::same(4), Stroke::new(1.0, sx.control_border), StrokeKind::Inside);
    }
    let mut boxui = ui.new_child(egui::UiBuilder::new().max_rect(bx.shrink(1.0)).id_salt("clip-format-box"));
    boxui.visuals_mut().extreme_bg_color = egui::Color32::TRANSPARENT;
    boxui.visuals_mut().selection.bg_fill = sx.accent;
    let out = egui::ScrollArea::vertical()
        .id_salt("clip-format-scroll")
        .auto_shrink([false, false])
        .show(&mut boxui, |ui| {
            egui::TextEdit::multiline(&mut e.format).id(id).font(theme::ui(sx::FONT)).text_color(sx.text).frame(egui::Frame::NONE.inner_margin(egui::Margin::symmetric(8, 6))).desired_width(f32::INFINITY).min_size(bx.shrink(1.0).size()).show(ui)
        })
        .inner;
    if let Some(c) = out.cursor_range {
        let (a, b) = (c.primary.index, c.secondary.index);
        let (a, b): (usize, usize) = (a.into(), b.into());
        e.sel = (a.min(b), a.max(b));
    }
    match e.focus {
        Focus::Format => {
            out.response.request_focus();
            e.focus = Focus::None;
        }
        Focus::FormatAt(at) => {
            out.response.request_focus();
            let mut state = out.state.clone();
            state.cursor.set_char_range(Some(egui::text::CCursorRange::one(egui::text::CCursor::new(at))));
            state.store(ui.ctx(), id);
            e.focus = Focus::None;
        }
        _ => {}
    }
    // Right-click: the variable menu.
    if out.response.secondary_clicked() {
        let at = ui.ctx().pointer_latest_pos().unwrap_or(bx.center());
        e.menu = Some((Popup::new(egui::Id::NULL.with("clip-var-menu"), at, Vec::new()), VarMenu::clipboard()));
        if let Some((p, m)) = e.menu.as_mut() {
            p.entries = std::mem::take(&mut m.entries);
        }
    }
    if let Some((popup, vars)) = e.menu.as_mut() {
        match menus::show(ui.ctx(), popup, dark) {
            Outcome::Open => {}
            Outcome::Chose(a) => {
                if let Some(t) = vars.tokens.get(a as usize) {
                    let caret = codemenu::insert(&mut e.format, e.sel.0, e.sel.1, t);
                    e.focus = Focus::FormatAt(caret);
                }
                e.menu = None;
            }
            Outcome::Dismissed => e.menu = None,
        }
    }
    ui.label(egui::RichText::new("Right-click to insert a variable.").font(theme::ui(12.0)).color(sx.text_secondary));
    ui.add_space(5.0);
    ui.add(egui::Label::new(egui::RichText::new(codemenu::clipboard_supported_text()).font(theme::ui(12.0)).color(sx.text_secondary)).wrap());
    if let Some(err) = &e.error {
        ui.add_space(5.0);
        ui.add(egui::Label::new(egui::RichText::new(err).font(font.clone()).color(sx.error)).wrap());
    }
    let footer = Rect::from_min_max(pos2(inner.min.x, inner.max.y - 32.0), inner.max);
    let mut f = ui.new_child(egui::UiBuilder::new().max_rect(footer).layout(egui::Layout::right_to_left(egui::Align::Center)));
    if sui::button_min(&mut f, sx, "Cancel", 84.0, true).clicked() {
        close = true;
    }
    if sui::button_min(&mut f, sx, "Save", 84.0, true).clicked() {
        save = true;
    }
    if e.menu.is_none() && f.input(|i| i.key_pressed(egui::Key::Escape)) {
        close = true;
    }
    let mut saved = false;
    if save {
        match e.check() {
            Err((msg, focus)) => {
                e.error = Some(msg.into());
                e.focus = focus;
            }
            Ok(()) => {
                let mut list = formats(doc);
                let v = json!({ "Description": e.description, "Format": e.format });
                match e.index {
                    Some(i) if i < list.len() => list[i] = v,
                    _ => {
                        list.push(v);
                        st.selected = Some(list.len() - 1);
                    }
                }
                doc.set("ClipboardContentFormats", Value::Array(list));
                close = true;
                saved = true;
            }
        }
    }
    if close {
        st.edit = None;
    }
    saved
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn empty_fields_are_refused_in_sharexs_order() {
        let mut e = ClipEdit::new(None, None);
        assert_eq!(e.check().unwrap_err().0, "Description can't be empty.");
        e.description = "Markdown".into();
        assert_eq!(e.check().unwrap_err().0, "Format can't be empty.");
        e.format = "![]($url)".into();
        assert!(e.check().is_ok());
    }
}
