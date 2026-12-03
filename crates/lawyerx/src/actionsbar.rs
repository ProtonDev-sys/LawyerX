//! ShareX's Actions toolbar (ShareX/Presentation/ActionsToolbar/ActionsToolbarWindow): a
//! small floating strip with a title to drag it by and one button per task, a drop target
//! for uploads, and its editor (ActionsToolbarEditorWindow).
//! Spec: docs/port/capture-windows-spec.md sections 4 and 5.

use crate::jobs::Job;
use crate::sx::Sx;
use crate::theme;
use egui::{pos2, vec2, Align2, Color32, CornerRadius, Rect as ERect, Sense, Stroke, StrokeKind};

/// `ActionsToolbarList`: each entry a task, or a separator (None).
pub fn items(doc: &crate::appsettings::AppDoc) -> Vec<Option<Job>> {
    let Some(list) = doc.get("ActionsToolbarList").and_then(|v| v.as_array()) else { return Vec::new() };
    list.iter()
        .filter_map(|v| v.as_str())
        .filter_map(|name| if name == "None" { Some(None) } else { serde_json::from_value::<Job>(serde_json::Value::String(name.to_string())).ok().map(Some) })
        .collect()
}

pub fn write_items(doc: &mut crate::appsettings::AppDoc, items: &[Option<Job>]) {
    let list: Vec<serde_json::Value> = items.iter().map(|j| serde_json::to_value(j.unwrap_or(Job::None)).unwrap_or(serde_json::Value::String("None".into()))).collect();
    doc.set("ActionsToolbarList", serde_json::Value::Array(list));
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum BarAction {
    Run(Job),
    /// Left press on the title: move the window.
    Drag,
    /// Right click on the title.
    Menu,
    /// Middle press on the title.
    Close,
}

pub struct BarView<'a> {
    pub items: &'a [Option<Job>],
    pub locked: bool,
    pub dark: bool,
    /// Files are being dragged over it.
    pub drop_hover: bool,
}

/// Draws the toolbar; returns what was asked and the width it needs [dip].
pub fn ui(ui: &mut egui::Ui, v: &BarView) -> (Option<BarAction>, f32) {
    let sx = Sx::of(v.dark);
    let full = ui.max_rect();
    let p = ui.painter().clone();
    p.rect_filled(full, 0.0, sx.bg_toolbar);
    p.rect_stroke(full, CornerRadius::same(5), Stroke::new(1.0, sx.border), StrokeKind::Inside);
    let mut action = None;
    let top = full.min.y + 3.0;
    let mut x = full.min.x + 3.0;
    // The title.
    let tw = p.layout_no_wrap("LawyerX".into(), theme::semibold(13.0), Color32::WHITE).size().x;
    let title = ERect::from_min_size(pos2(x, top), vec2(8.0 + tw + 8.0, 34.0));
    let tr = ui.interact(title, ui.scope_id().with("atb-title"), Sense::click_and_drag());
    if tr.hovered() {
        p.rect_filled(title, CornerRadius::same(4), sx.control_hover);
        ui.ctx().set_cursor_icon(if v.locked { egui::CursorIcon::Default } else { egui::CursorIcon::Move });
    }
    p.text(pos2(title.min.x + 8.0, title.center().y), Align2::LEFT_CENTER, "LawyerX", theme::semibold(13.0), sx.text_secondary);
    let (pressed, middle) = ui.input(|i| (i.pointer.primary_pressed(), i.pointer.button_pressed(egui::PointerButton::Middle)));
    if tr.hovered() && pressed && !v.locked {
        action = Some(BarAction::Drag);
    }
    if tr.hovered() && middle {
        action = Some(BarAction::Close);
    }
    if tr.secondary_clicked() {
        action = Some(BarAction::Menu);
    }
    tr.on_hover_text("Drag to move; right-click for menu");
    x = title.max.x;
    for (k, item) in v.items.iter().enumerate() {
        x += 2.0;
        match item {
            None => {
                let s = ERect::from_min_size(pos2(x + 3.0, top + 6.0), vec2(1.0, 22.0));
                p.rect_filled(s, 0.0, sx.border);
                x += 7.0;
            }
            Some(job) => {
                let r = ERect::from_min_size(pos2(x, top), vec2(34.0, 34.0));
                let resp = ui.interact(r, ui.scope_id().with(("atb", k)), Sense::click());
                if resp.is_pointer_button_down_on() {
                    p.rect_filled(r, CornerRadius::same(4), sx.control);
                } else if resp.hovered() {
                    p.rect_filled(r, CornerRadius::same(4), sx.control_hover);
                }
                crate::icons::modern(&p, job.icon(), r, 17.0, sx.accent_icon);
                if resp.clicked() {
                    action = Some(BarAction::Run(*job));
                }
                resp.on_hover_text(job.name());
                x += 34.0;
            }
        }
    }
    let width = x + 3.0 - full.min.x;
    if v.drop_hover {
        let inner = full.shrink(3.0);
        p.rect_filled(inner, CornerRadius::same(4), sx.overlay_modal);
        let label = "Drop to upload";
        let lw = p.layout_no_wrap(label.into(), theme::ui(13.0), Color32::WHITE).size().x;
        let x0 = inner.center().x - (16.0 + 7.0 + lw) / 2.0;
        crate::icons::modern(&p, "upload", ERect::from_min_size(pos2(x0, inner.center().y - 8.0), vec2(16.0, 16.0)), 16.0, sx.accent_icon);
        p.text(pos2(x0 + 23.0, inner.center().y), Align2::LEFT_CENTER, label, theme::ui(13.0), sx.text);
    }
    (action, width)
}

/// ShareX's toolbar height: 34 + 2 x 2 padding + 2 x 1 border.
pub const HEIGHT: f32 = 40.0;

/// The editor (ActionsToolbarEditorWindow): Add..., Remove, Move up, Move down and the list.
#[derive(Default)]
pub struct EditorWin {
    pub selected: Option<usize>,
    menu: Option<crate::menus::Popup>,
    pub close: bool,
    /// The list changed: rebuild the toolbar and save.
    pub changed: bool,
}

impl EditorWin {
    pub fn show(&mut self, ui: &mut egui::Ui, items: &mut Vec<Option<Job>>, dark: bool) {
        use crate::menus::Entry as M;
        let sx = Sx::of(dark);
        let full = ui.max_rect();
        let p = ui.painter().clone();
        p.rect_filled(full, 0.0, sx.bg_main);
        if self.selected.is_none() && !items.is_empty() && !self.changed {
            self.selected = Some(0);
        }
        let inner = ERect::from_min_max(pos2(full.min.x + 12.0, full.min.y), full.max - vec2(12.0, 12.0));
        // Toolbar, docked to the top.
        let bar = ERect::from_min_size(inner.min, vec2(inner.width(), 8.0 + 34.0 + 8.0));
        let radius = CornerRadius { nw: 0, ne: 0, sw: 4, se: 4 };
        p.rect_filled(bar, radius, sx.bg_panel);
        p.rect_stroke(bar, radius, Stroke::new(1.0, sx.border), StrokeKind::Inside);
        let mut x = bar.min.x + 8.0;
        let y = bar.min.y + 8.0;
        let mut button = |ui: &mut egui::Ui, icon: &str, label: &str, tip: &str, enabled: bool, id: &str, square: bool| -> (bool, ERect) {
            let tw = if label.is_empty() { 0.0 } else { p.layout_no_wrap(label.to_string(), theme::ui(13.0), Color32::WHITE).size().x };
            let w = if square { 34.0 } else { 9.0 + 16.0 + 7.0 + tw + 9.0 };
            let r = ERect::from_min_size(pos2(x, y), vec2(w, 34.0));
            x = r.max.x + 6.0;
            let resp = ui.interact(r, ui.scope_id().with(("ate", id)), if enabled { Sense::click() } else { Sense::hover() });
            let a = if enabled { 1.0 } else { 0.35 };
            p.rect_filled(r, CornerRadius::same(4), (if enabled && resp.hovered() { sx.control_hover } else { sx.control }).gamma_multiply(a));
            p.rect_stroke(r, CornerRadius::same(4), Stroke::new(1.0, sx.control_border), StrokeKind::Inside);
            let ix = if square { r.center().x - 8.0 } else { r.min.x + 9.0 };
            crate::icons::modern(&p, icon, ERect::from_min_size(pos2(ix, r.center().y - 8.0), vec2(16.0, 16.0)), 16.0, sx.text.gamma_multiply(a));
            if !label.is_empty() {
                p.text(pos2(ix + 16.0 + 7.0, r.center().y), Align2::LEFT_CENTER, label, theme::ui(13.0), sx.text.gamma_multiply(a));
            }
            let clicked = resp.clicked();
            if !tip.is_empty() {
                resp.on_hover_text(tip);
            }
            (clicked, r)
        };
        let (add, add_r) = button(ui, "plus", "Add...", "", true, "add", false);
        let sel = self.selected.filter(|&i| i < items.len());
        let (remove, _) = button(ui, "trash", "Remove", "", sel.is_some(), "remove", false);
        let (up, _) = button(ui, "chevron-up", "", "Move up", sel.is_some_and(|i| i > 0), "up", true);
        let (down, _) = button(ui, "chevron-down", "", "Move down", sel.is_some_and(|i| i + 1 < items.len()), "down", true);
        if add {
            // Every task in ShareX's order, by category; the separator at the top.
            let mut entries = vec![M::item("circle-dashed", "Separator", 0)];
            for (cat, jobs) in Job::groups() {
                let sub: Vec<M> = jobs.iter().filter(|j| **j != Job::None).map(|j| M::item(j.icon(), j.name(), Job::ALL.iter().position(|x| x == j).unwrap_or(0) as u32 + 1)).collect();
                if !sub.is_empty() {
                    entries.push(M::Sub { icon: None, label: cat.to_string(), entries: sub });
                }
            }
            self.menu = Some(crate::menus::Popup::new(ui.scope_id().with("ate-add"), pos2(add_r.min.x, add_r.max.y), entries));
        }
        let delete = ui.input(|i| i.key_pressed(egui::Key::Delete));
        if let Some(i) = sel {
            if remove || delete {
                items.remove(i);
                self.selected = if items.is_empty() { None } else { Some(i.min(items.len() - 1)) };
                self.changed = true;
            } else if up && i > 0 {
                items.swap(i, i - 1);
                self.selected = Some(i - 1);
                self.changed = true;
            } else if down && i + 1 < items.len() {
                items.swap(i, i + 1);
                self.selected = Some(i + 1);
                self.changed = true;
            }
        }
        if let Some(menu) = self.menu.as_mut() {
            match crate::menus::show(ui.ctx(), menu, dark) {
                crate::menus::Outcome::Open => {}
                crate::menus::Outcome::Dismissed => self.menu = None,
                crate::menus::Outcome::Chose(a) => {
                    self.menu = None;
                    let job = if a == 0 { None } else { Job::ALL.get(a as usize - 1).copied() };
                    // Added at the end, and selected.
                    items.push(job);
                    self.selected = Some(items.len() - 1);
                    self.changed = true;
                }
            }
        }
        // The list.
        let foot = ERect::from_min_max(pos2(inner.min.x, inner.max.y - 34.0), inner.max);
        let list = ERect::from_min_max(pos2(inner.min.x, bar.max.y + 8.0), pos2(inner.max.x, foot.min.y - 8.0));
        p.rect_stroke(list, CornerRadius::same(4), Stroke::new(1.0, sx.border), StrokeKind::Inside);
        let mut c = ui.new_child(egui::UiBuilder::new().max_rect(list.shrink(1.0)));
        c.set_clip_rect(list.shrink(1.0));
        egui::ScrollArea::vertical().id_salt("ate-list").auto_shrink([false, false]).show(&mut c, |ui| {
            ui.spacing_mut().item_spacing.y = 0.0;
            for (i, item) in items.iter().enumerate() {
                let (cell, resp) = ui.allocate_exact_size(vec2(ui.available_width(), 40.0), Sense::click());
                let row = cell.shrink(2.0);
                if self.selected == Some(i) || resp.hovered() {
                    ui.painter().rect_filled(row, CornerRadius::same(4), sx.control_hover);
                }
                match item {
                    Some(job) => {
                        crate::icons::modern(ui.painter(), job.icon(), ERect::from_min_size(pos2(row.min.x + 8.0 + 4.0, row.center().y - 8.0), vec2(16.0, 16.0)), 16.0, sx.accent_icon);
                        let name = crate::mainwin::truncate(ui.painter(), job.name(), theme::ui(13.0), row.width() - 8.0 - 24.0 - 7.0 - 8.0);
                        ui.painter().text(pos2(row.min.x + 8.0 + 24.0 + 7.0, row.center().y), Align2::LEFT_CENTER, name, theme::ui(13.0), sx.text);
                    }
                    None => {
                        let tw = ui.painter().layout_no_wrap("Separator".into(), theme::ui(12.0), Color32::WHITE).size().x;
                        let mid = row.center();
                        ui.painter().hline((row.min.x + 8.0)..=(mid.x - tw / 2.0 - 10.0), mid.y, Stroke::new(1.0, sx.border));
                        ui.painter().hline((mid.x + tw / 2.0 + 10.0)..=(row.max.x - 8.0), mid.y, Stroke::new(1.0, sx.border));
                        ui.painter().text(mid, Align2::CENTER_CENTER, "Separator", theme::ui(12.0), sx.text_secondary);
                    }
                }
                if resp.clicked() {
                    self.selected = Some(i);
                }
            }
        });
        // Close.
        let close = ERect::from_min_size(pos2(foot.max.x - 88.0, foot.min.y), vec2(88.0, 34.0));
        let cr = ui.interact(close, ui.scope_id().with("ate-close"), Sense::click());
        p.rect_filled(close, CornerRadius::same(4), if cr.hovered() { sx.control_hover } else { sx.control });
        p.rect_stroke(close, CornerRadius::same(4), Stroke::new(1.0, sx.control_border), StrokeKind::Inside);
        p.text(close.center(), Align2::CENTER_CENTER, "Close", theme::semibold(13.0), sx.text);
        if cr.clicked() || (self.menu.is_none() && ui.input(|i| i.key_pressed(egui::Key::Escape))) {
            self.close = true;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_default_list_reads_as_sharex() {
        let mut doc = crate::appsettings::AppDoc::default();
        doc.set("ActionsToolbarList", serde_json::json!(["RectangleRegion", "PrintScreen", "ScreenRecorder", "None", "FileUpload", "ClipboardUploadWithContentViewer"]));
        let it = items(&doc);
        assert_eq!(it, vec![Some(Job::RectangleRegion), Some(Job::PrintScreen), Some(Job::ScreenRecorder), None, Some(Job::FileUpload), Some(Job::ClipboardUploadWithContentViewer)]);
        let mut back = crate::appsettings::AppDoc::default();
        write_items(&mut back, &it);
        assert_eq!(items(&back), it);
    }

    #[test]
    fn every_toolbar_icon_exists() {
        for k in ["plus", "trash", "chevron-up", "chevron-down", "circle-dashed", "upload"] {
            assert!(crate::icons::modern_exists(k), "{k}");
        }
        for j in Job::ALL.iter().filter(|j| **j != Job::None) {
            assert!(crate::icons::modern_exists(j.icon()), "{:?}: {}", j, j.icon());
        }
    }
}
