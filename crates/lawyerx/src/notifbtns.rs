//! Task settings > Notifications > Notification buttons: "Configure..." opens ShareX's
//! NotificationButtonsEditorOverlay, which edits GeneralSettings.ToastWindowButtons (the
//! actions shown on an after-capture notification, in order).

use crate::menus::{self, Entry, Outcome, Popup};
use crate::settingsui as sui;
use crate::sx::{self, Sx};
use crate::tasksettings::TaskDoc;
use crate::theme;
use crate::toast::ClickAction;
use egui::{pos2, vec2, Align2, CornerRadius, Rect, Sense, Stroke, StrokeKind};
use serde_json::{json, Value};

pub const PATH: &str = "GeneralSettings.ToastWindowButtons";

/// ToastClickAction, in its order.
const ACTIONS: [&str; 12] = ["CloseNotification", "AnnotateImage", "CopyImageToClipboard", "CopyFile", "CopyFilePath", "CopyUrl", "OpenFile", "OpenFolder", "OpenUrl", "Upload", "PinToScreen", "DeleteFile"];

#[derive(Default)]
pub struct NotifUi {
    /// The buttons being edited (each a NotificationActionButton) while the editor is open.
    pub edit: Option<Vec<Value>>,
    selected: Option<usize>,
    menu: Option<Popup>,
}

fn action_of(v: &Value) -> &str {
    v.get("Action").and_then(Value::as_str).unwrap_or("")
}

impl NotifUi {
    /// ShowNotificationButtonsEditor: the task's buttons, each action once, the first selected.
    pub fn open(&mut self, doc: &TaskDoc) {
        let mut seen = Vec::new();
        let list: Vec<Value> = doc
            .get(PATH)
            .and_then(Value::as_array)
            .into_iter()
            .flatten()
            .filter(|v| {
                let a = action_of(v).to_string();
                let ok = ACTIONS.contains(&a.as_str()) && !seen.contains(&a);
                seen.push(a);
                ok
            })
            .cloned()
            .collect();
        self.selected = (!list.is_empty()).then_some(0);
        self.edit = Some(list);
        self.menu = None;
    }

    fn add(&mut self, action: &str) {
        if let Some(list) = self.edit.as_mut() {
            list.push(json!({ "Action": action, "Label": null, "Icon": null, "DismissNotification": true }));
            self.selected = Some(list.len() - 1);
        }
    }

    fn remove(&mut self) {
        if let (Some(list), Some(i)) = (self.edit.as_mut(), self.selected) {
            if i < list.len() {
                list.remove(i);
                self.selected = (!list.is_empty()).then(|| i.min(list.len() - 1));
            }
        }
    }

    fn shift(&mut self, by: isize) {
        if let (Some(list), Some(i)) = (self.edit.as_mut(), self.selected) {
            let j = i as isize + by;
            if j >= 0 && (j as usize) < list.len() {
                list.swap(i, j as usize);
                self.selected = Some(j as usize);
            }
        }
    }
}

const ROW_H: f32 = 40.0;

/// The panel over the window (600 x 520). Save writes the list into `doc`; true then.
pub fn editor(ui: &mut egui::Ui, full: Rect, sx: &Sx, dark: bool, st: &mut NotifUi, doc: &mut TaskDoc) -> bool {
    let Some(list) = st.edit.clone() else { return false };
    ui.set_clip_rect(full);
    ui.allocate_rect(full, Sense::click());
    ui.painter().rect_filled(full, 0.0, sx.overlay_modal);
    let panel = Rect::from_center_size(full.center(), vec2(600.0f32.min(full.width() - 32.0), 520.0f32.min(full.height() - 32.0)));
    ui.painter().rect_filled(panel, CornerRadius::same(8), sx.bg_panel);
    ui.painter().rect_stroke(panel, CornerRadius::same(8), Stroke::new(1.0, sx.border), StrokeKind::Inside);
    let inner = panel.shrink(16.0);
    let painter = ui.painter().clone();
    let font = theme::ui(sx::FONT);
    // Header: the bell, the title and the hint.
    crate::icons::modern(&painter, "bell", Rect::from_min_size(inner.min + vec2(0.0, 8.0), vec2(24.0, 24.0)), 21.0, sx.accent_icon);
    painter.text(pos2(inner.min.x + 33.0, inner.min.y), Align2::LEFT_TOP, "Notification buttons", theme::semibold(19.0), sx.text);
    painter.text(pos2(inner.min.x + 33.0, inner.min.y + 26.0), Align2::LEFT_TOP, "Choose the actions shown at the bottom of after capture notifications.", font.clone(), sx.text_secondary);
    // Add..., Remove, up, down.
    let y = inner.min.y + 44.0 + 12.0;
    let index = st.selected.filter(|i| *i < list.len());
    let mut bar = ui.new_child(egui::UiBuilder::new().max_rect(Rect::from_min_size(pos2(inner.min.x, y), vec2(inner.width(), 32.0))).layout(egui::Layout::left_to_right(egui::Align::Center)));
    bar.spacing_mut().item_spacing = vec2(6.0, 0.0);
    let add = sui::button_min(&mut bar, sx, "+  Add...", 84.0, list.len() < ACTIONS.len());
    let remove = sui::button_min(&mut bar, sx, "Remove", 84.0, index.is_some());
    let up = sui::button_min(&mut bar, sx, "\u{2191}", 32.0, index.is_some_and(|i| i > 0)).on_hover_text("Move up");
    let down = sui::button_min(&mut bar, sx, "\u{2193}", 32.0, index.is_some_and(|i| i + 1 < list.len())).on_hover_text("Move down");
    if add.clicked() {
        let entries = ACTIONS
            .iter()
            .enumerate()
            .filter(|(_, a)| !list.iter().any(|v| action_of(v) == **a))
            .map(|(n, a)| {
                let c = ClickAction::parse(a);
                Entry::item(c.icon(), c.name(), n as u32)
            })
            .collect();
        st.menu = Some(Popup::new(egui::Id::NULL.with("notif-add-menu"), add.rect.left_bottom() + vec2(0.0, 4.0), entries));
    }
    if remove.clicked() {
        st.remove();
    }
    if up.clicked() {
        st.shift(-1);
    }
    if down.clicked() {
        st.shift(1);
    }
    // The list.
    let list_r = Rect::from_min_max(pos2(inner.min.x, y + 32.0 + 12.0), pos2(inner.max.x, inner.max.y - 32.0 - 12.0));
    painter.rect_filled(list_r, CornerRadius::same(4), sx.bg_main);
    painter.rect_stroke(list_r, CornerRadius::same(4), Stroke::new(1.0, sx.border), StrokeKind::Inside);
    let list = st.edit.clone().unwrap_or_default();
    if list.is_empty() {
        painter.text(list_r.center(), Align2::CENTER_CENTER, "No buttons. Add an action to show it on notifications.", font.clone(), sx.text_secondary);
    }
    for (i, v) in list.iter().enumerate() {
        let row = Rect::from_min_size(pos2(list_r.min.x + 4.0, list_r.min.y + 4.0 + i as f32 * ROW_H), vec2(list_r.width() - 8.0, ROW_H - 4.0));
        if row.max.y > list_r.max.y {
            break;
        }
        let resp = ui.interact(row, egui::Id::NULL.with(("notif-row", i)), Sense::click());
        if resp.clicked() {
            st.selected = Some(i);
        }
        if st.selected == Some(i) {
            painter.rect_filled(row, CornerRadius::same(4), sx.control_hover);
        } else if resp.hovered() {
            painter.rect_filled(row, CornerRadius::same(4), sx.control_hover.gamma_multiply(0.5));
        }
        let c = ClickAction::parse(action_of(v));
        crate::icons::modern(&painter, c.icon(), Rect::from_min_size(pos2(row.min.x + 6.0, row.center().y - 13.0), vec2(26.0, 26.0)), 16.0, sx.accent_icon);
        painter.text(pos2(row.min.x + 39.0, row.center().y), Align2::LEFT_CENTER, c.name(), font.clone(), sx.text);
    }
    if let Some(popup) = st.menu.as_mut() {
        match menus::show(ui.ctx(), popup, dark) {
            Outcome::Open => {}
            Outcome::Chose(a) => {
                st.menu = None;
                if let Some(action) = ACTIONS.get(a as usize) {
                    st.add(action);
                }
            }
            Outcome::Dismissed => st.menu = None,
        }
    }
    // Save and Cancel.
    let footer = Rect::from_min_max(pos2(inner.min.x, inner.max.y - 32.0), inner.max);
    let mut f = ui.new_child(egui::UiBuilder::new().max_rect(footer).layout(egui::Layout::right_to_left(egui::Align::Center)));
    let cancel = sui::button_min(&mut f, sx, "Cancel", 84.0, true).clicked() || (st.menu.is_none() && f.input(|i| i.key_pressed(egui::Key::Escape)));
    let save = sui::button_min(&mut f, sx, "Save", 84.0, true).clicked();
    if save {
        doc.set(PATH, Value::Array(st.edit.take().unwrap_or_default()));
        st.menu = None;
        return true;
    }
    if cancel {
        st.edit = None;
        st.menu = None;
    }
    false
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn buttons_are_added_moved_removed_and_saved_in_order() {
        let mut doc = TaskDoc::default();
        let mut st = NotifUi::default();
        st.open(&doc);
        assert_eq!(st.edit.as_ref().unwrap().iter().map(action_of).collect::<Vec<_>>(), ["CopyImageToClipboard", "AnnotateImage", "PinToScreen", "Upload"]);
        st.add("OpenFolder");
        st.shift(-1);
        st.selected = Some(0);
        st.remove();
        let list = st.edit.take().unwrap();
        assert_eq!(list.iter().map(action_of).collect::<Vec<_>>(), ["AnnotateImage", "PinToScreen", "OpenFolder", "Upload"]);
        doc.set(PATH, Value::Array(list));
        // A repeated or unknown action is dropped on opening.
        let mut l = doc.get(PATH).and_then(Value::as_array).cloned().unwrap();
        l.push(json!({ "Action": "Upload" }));
        l.push(json!({ "Action": "Nope" }));
        doc.set(PATH, Value::Array(l));
        st.open(&doc);
        assert_eq!(st.edit.as_ref().unwrap().len(), 4);
    }
}
