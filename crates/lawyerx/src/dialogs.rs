//! The dialog windows, laid out like ShareX's: Hotkey settings, Application settings,
//! Task settings, Custom uploader settings, History, Image history and About.
//!
//! Improvements over ShareX: History and Image history search the text inside captures,
//! and a workflow's steps are edited inline under its hotkey row instead of in a further
//! window.

use crate::app::Action;
use crate::commands::Dialog;
use crate::editor::Gpu;
use crate::icons;
use crate::jobs::Job;
use crate::menus::{self, Entry as MenuEntry, Popup};
use crate::sx::{self, Sx};
use crate::mainwin::{relative_time, truncate, Request};
use crate::services::LoadPurpose;
use crate::settings::{CaptureKind, Settings, ThemePref, TrayClick, Workflow};
use crate::theme::{self, Palette};
use crate::widgets;
use egui::{pos2, vec2, Align2, Color32, CornerRadius, Id, Rect as ERect, RichText, Sense, Stroke, StrokeKind, TextureId};
use lx_core::history::{Entry, Query};
use lx_core::Bitmap;
use std::collections::HashMap;

pub fn title(d: Dialog) -> &'static str {
    match d {
        Dialog::HotkeySettings => "LawyerX - Hotkey settings",
        Dialog::ApplicationSettings => "LawyerX - Application settings",
        Dialog::TaskSettings => "LawyerX - Task settings",
        Dialog::CustomUploaders => "LawyerX - Custom uploader settings",
        Dialog::History => "LawyerX - History",
        Dialog::ImageHistory => "LawyerX - Image history",
        Dialog::About => "LawyerX - About",
        Dialog::ImportShareX => "LawyerX - Import from ShareX",
    }
}

/// Window size in points, close to ShareX's own.
pub fn size(d: Dialog) -> (f32, f32) {
    match d {
        Dialog::HotkeySettings => (680.0, 600.0),
        Dialog::ApplicationSettings => (760.0, 440.0),
        Dialog::TaskSettings => (820.0, 520.0),
        Dialog::CustomUploaders => (680.0, 420.0),
        Dialog::History => (900.0, 560.0),
        Dialog::ImageHistory => (960.0, 620.0),
        Dialog::About => (460.0, 340.0),
        Dialog::ImportShareX => (640.0, 600.0),
    }
}

struct Thumb {
    tex: Option<TextureId>,
    requested: bool,
}

/// Search state shared by History and Image history.
#[derive(Default)]
struct Search {
    query: String,
    sent: Option<String>,
    serial: u64,
    entries: Vec<Entry>,
    total: u64,
    loaded: bool,
    focus: bool,
}

pub struct Dialogs {
    pub requests: Vec<Request>,
    pub hotkey_errors: HashMap<Action, String>,
    pub recording: Option<Action>,
    /// Modifiers held while recording ("Ctrl + Shift"), shown on the button.
    pub recording_held: String,
    /// Why the last key pressed was not taken, or what "Find free keys" chose.
    pub recording_note: Option<String>,
    /// ShareX is running, so it likely holds keys LawyerX could not register.
    pub sharex_running: bool,
    /// The ShareX setup offered for import (read when that window opens).
    sharex: Option<crate::sharex::Found>,
    sharex_loaded: bool,
    /// What the last import did (or is doing).
    pub import_note: Option<String>,
    pub autostart: bool,
    /// Explorer's right-click entries are installed.
    pub explorer_menu: bool,
    pub notice: Option<String>,
    selected_row: Option<usize>,
    expanded: Option<usize>,
    /// The task menu of a hotkey row: the popup, the row, and the task each entry picks.
    task_menu: Option<(Popup, usize, Vec<Job>)>,
    /// The right-click menu of a hotkey button, and its row.
    keys_menu: Option<(Popup, usize)>,
    app_tab: usize,
    task_tab: usize,
    confirm_clear: bool,
    confirm_reset: bool,
    history: Search,
    image_history: Search,
    thumbs: HashMap<i64, Thumb>,
    pending_thumbs: Vec<(i64, Option<Bitmap>)>,
    selected_uploader: Option<usize>,
    /// The right-click menu of a History or Image history item, while open.
    history_menu: Option<(crate::menus::Popup, Vec<HistAct>)>,
}

/// What an item of the history menu does.
#[derive(Clone)]
enum HistAct {
    Open(String),
    Reveal(String),
    CopyImage(i64),
    CopyText(String),
    Edit(i64),
    Pin(i64),
    Delete(i64),
}

/// Search serials for History are offset so replies can be routed.
pub const HISTORY_SERIAL: u64 = 1 << 41;
pub const IMAGE_HISTORY_SERIAL: u64 = 1 << 42;

/// A ShareX button (ControlStyles.axaml): control fill, hover fill, 1 px border, 4 px corners;
/// an icon and label laid out as its compact toolbar buttons (9 px padding, 7 px gap).
#[allow(clippy::too_many_arguments)]
fn sx_button(ui: &mut egui::Ui, sx: &Sx, rect: ERect, id: Id, enabled: bool, icon: Option<&'static str>, label: &str, font: &egui::FontId) -> egui::Response {
    let r = ui.interact(rect, id, if enabled { Sense::click() } else { Sense::hover() });
    let painter = ui.painter();
    painter.rect_filled(rect, CornerRadius::same(4), if enabled && r.hovered() { sx.control_hover } else { sx.control });
    painter.rect_stroke(rect, CornerRadius::same(4), Stroke::new(1.0, sx.control_border), StrokeKind::Inside);
    let ink = if enabled { sx.text } else { sx.text.gamma_multiply(0.45) };
    match (icon, label.is_empty()) {
        (Some(i), true) => icons::modern(painter, i, rect, 16.0, ink),
        (Some(i), false) => {
            icons::modern(painter, i, ERect::from_min_size(pos2(rect.min.x + 9.0, rect.min.y), vec2(16.0, rect.height())), 16.0, ink);
            painter.text(pos2(rect.min.x + 9.0 + 16.0 + 7.0, rect.center().y), Align2::LEFT_CENTER, label, font.clone(), ink);
        }
        (None, false) => {
            painter.text(rect.center(), Align2::CENTER_CENTER, label, font.clone(), ink);
        }
        (None, true) => {}
    }
    r
}

/// A ShareX-style left tab list. Returns the selected index.
fn tab_list(ui: &mut egui::Ui, p: &Palette, rect: ERect, tabs: &[&str], selected: &mut usize) {
    ui.painter().rect_filled(rect, 0.0, p.bg1);
    ui.painter().vline(rect.max.x, rect.y_range(), Stroke::new(1.0, p.line));
    let mut y = rect.min.y + 6.0;
    for (i, t) in tabs.iter().enumerate() {
        let row = ERect::from_min_size(pos2(rect.min.x + 4.0, y), vec2(rect.width() - 8.0, 26.0));
        let r = ui.interact(row, Id::NULL.with(("tab", t)), Sense::click());
        if *selected == i {
            ui.painter().rect_filled(row, CornerRadius::ZERO, p.bg2);
            ui.painter().rect_stroke(row, CornerRadius::ZERO, Stroke::new(1.0, p.line_strong), StrokeKind::Inside);
        } else if r.hovered() {
            ui.painter().rect_filled(row, CornerRadius::ZERO, p.bg0);
        }
        ui.painter().text(pos2(row.min.x + 10.0, row.center().y), Align2::LEFT_CENTER, *t, theme::ui(13.0), p.text);
        if r.clicked() {
            *selected = i;
        }
        y += 28.0;
    }
}

fn group(ui: &mut egui::Ui, p: &Palette, title: &str, add: impl FnOnce(&mut egui::Ui)) {
    ui.add_space(4.0);
    ui.label(RichText::new(title).font(theme::semibold(13.0)).color(p.text));
    ui.add_space(4.0);
    egui::Frame::new().stroke(Stroke::new(1.0, p.line_strong)).inner_margin(egui::Margin::same(10)).show(ui, |ui| {
        ui.set_width(ui.available_width());
        add(ui);
    });
    ui.add_space(8.0);
}

/// A dark WinForms-like button.
fn button(ui: &mut egui::Ui, label: &str) -> egui::Response {
    ui.add(egui::Button::new(RichText::new(label).font(theme::ui(13.0))).min_size(vec2(90.0, 27.0)))
}

impl Dialogs {
    pub fn new() -> Self {
        Self {
            requests: Vec::new(),
            hotkey_errors: HashMap::new(),
            recording: None,
            recording_held: String::new(),
            recording_note: None,
            sharex_running: false,
            sharex: None,
            sharex_loaded: false,
            import_note: None,
            autostart: false,
            explorer_menu: false,
            notice: None,
            selected_row: None,
            expanded: None,
            task_menu: None,
            keys_menu: None,
            app_tab: 0,
            task_tab: 0,
            confirm_clear: false,
            confirm_reset: false,
            history: Search { focus: true, ..Default::default() },
            image_history: Search { focus: true, ..Default::default() },
            thumbs: HashMap::new(),
            pending_thumbs: Vec::new(),
            selected_uploader: None,
            history_menu: None,
        }
    }

    pub fn refresh(&mut self) {
        self.history.sent = None;
        self.image_history.sent = None;
    }

    /// Routes a search reply; returns false if it was not for a dialog.
    pub fn set_results(&mut self, serial: u64, entries: Vec<Entry>, total: u64) -> bool {
        let (s, base) = if serial >= IMAGE_HISTORY_SERIAL { (&mut self.image_history, IMAGE_HISTORY_SERIAL) } else if serial >= HISTORY_SERIAL { (&mut self.history, HISTORY_SERIAL) } else { return false };
        if serial - base == s.serial {
            s.entries = entries;
            s.total = total;
            s.loaded = true;
        }
        true
    }

    pub fn set_thumbnail(&mut self, id: i64, bitmap: Option<Bitmap>) {
        self.pending_thumbs.push((id, bitmap));
    }

    /// A dialog window closed. Its textures went with its surface.
    pub fn closed(&mut self, d: Dialog) {
        match d {
            Dialog::HotkeySettings => {
                self.recording = None;
                self.confirm_reset = false;
                self.task_menu = None;
                self.keys_menu = None;
                self.expanded = None;
            }
            Dialog::ImageHistory => {
                self.thumbs.clear();
                self.pending_thumbs.clear();
                self.image_history = Search { focus: true, ..Default::default() };
            }
            Dialog::History => self.history = Search { focus: true, ..Default::default() },
            Dialog::ApplicationSettings => self.confirm_clear = false,
            Dialog::CustomUploaders => self.notice = None,
            Dialog::ImportShareX => {
                self.sharex = None;
                self.sharex_loaded = false;
                self.import_note = None;
            }
            _ => {}
        }
    }

    pub fn ui(&mut self, d: Dialog, ui: &mut egui::Ui, gpu: &mut Gpu, s: &mut Settings, dark: bool) {
        let p = Palette::of(dark);
        // Thumbnails are textures of the Image history window's own surface.
        if d == Dialog::ImageHistory {
            for (id, bitmap) in self.pending_thumbs.drain(..) {
                let tex = bitmap.as_ref().and_then(|b| gpu.upload(b, false));
                if let Some(old) = self.thumbs.insert(id, Thumb { tex, requested: true }).and_then(|t| t.tex) {
                    gpu.free(old);
                }
            }
        }
        let full = ui.max_rect();
        ui.painter().rect_filled(full, 0.0, p.bg0);
        match d {
            Dialog::HotkeySettings => self.hotkeys(ui, full, s, &p),
            Dialog::ApplicationSettings => self.application(ui, full, s, &p),
            Dialog::TaskSettings => self.task(ui, full, s, &p),
            Dialog::CustomUploaders => self.uploaders(ui, full, s, &p),
            Dialog::History => self.history(ui, full, &p, false),
            Dialog::ImageHistory => self.history(ui, full, &p, true),
            Dialog::About => self.about(ui, full, &p),
            Dialog::ImportShareX => self.import_sharex(ui, full, s, &p),
        }
    }

    // ---- Hotkey settings (ShareX/Presentation/HotkeySettings/HotkeySettingsWindow.axaml) ----

    /// Hotkey settings, laid out as ShareX 22.5's window: a toolbar docked to the top, a
    /// banner while hotkeys are disabled, then the list (TASK, HOTKEY) of rows, each a task
    /// selector, an edit button, the hotkey button and its status icon. LawyerX adds, in
    /// place: held modifiers shown while recording, keys used twice refused, the reason a key
    /// failed in the status tip (click the red icon to pick free keys), a right-click menu on
    /// the hotkey, and tasks it cannot run yet greyed out.
    fn hotkeys(&mut self, ui: &mut egui::Ui, full: ERect, s: &mut Settings, p: &Palette) {
        let sx = Sx::of(p.dark);
        let painter = ui.painter().clone();
        let font = theme::ui(sx::FONT);
        let semi = theme::semibold(sx::FONT);
        painter.rect_filled(full, 0.0, sx.bg_main);
        let content = ERect::from_min_max(pos2(full.min.x + 10.0, full.min.y), pos2(full.max.x - 10.0, full.max.y - 10.0));
        if self.selected_row.is_some_and(|i| i >= s.workflows.len()) {
            self.selected_row = None;
        }
        let sel = self.selected_row;
        let modal = self.confirm_reset;
        let live = !modal;
        // A menu open when the frame starts takes Escape for itself.
        let menu_was_open = self.task_menu.is_some() || self.keys_menu.is_some();
        let mut changed = false;
        let mut rebind = false;
        let text_w = |t: &str, f: &egui::FontId| painter.layout_no_wrap(t.to_string(), f.clone(), Color32::WHITE).size().x;

        // Toolbar: Add, Remove, Edit task..., Duplicate, up, down ... Reset...
        let tb = ERect::from_min_size(content.min, vec2(content.width(), 1.0 + 8.0 + 34.0 + 8.0 + 1.0));
        painter.rect_filled(tb, CornerRadius { nw: 0, ne: 0, sw: 4, se: 4 }, sx.bg_panel);
        painter.rect_stroke(tb.with_min_y(tb.min.y - 6.0), CornerRadius { nw: 0, ne: 0, sw: 4, se: 4 }, Stroke::new(1.0, sx.border), StrokeKind::Inside);
        let compact_w = |label: &str| 9.0 + 16.0 + 7.0 + text_w(label, &semi) + 9.0;
        let y = tb.min.y + 1.0 + 8.0;
        let mut x = tb.min.x + 1.0 + 8.0;
        #[derive(Clone, Copy, PartialEq)]
        enum Tool {
            Add,
            Remove,
            Edit,
            Duplicate,
            Up,
            Down,
            Reset,
        }
        let mut tool = None;
        for (t, icon, label, enabled) in [(Tool::Add, "plus", "Add", true), (Tool::Remove, "trash", "Remove", sel.is_some()), (Tool::Edit, "settings", "Edit task...", sel.is_some()), (Tool::Duplicate, "duplicate", "Duplicate", sel.is_some())] {
            let r = ERect::from_min_size(pos2(x, y), vec2(compact_w(label), 34.0));
            if sx_button(ui, &sx, r, Id::NULL.with(("hk-tool", label)), enabled && live, Some(icon), label, &semi).clicked() {
                tool = Some(t);
            }
            x = r.max.x + 6.0;
        }
        let can_move = sel.is_some() && s.workflows.len() > 1;
        for (t, icon, tip) in [(Tool::Up, "chevron-up", "Move up"), (Tool::Down, "chevron-down", "Move down")] {
            let r = ERect::from_min_size(pos2(x, y), vec2(34.0, 34.0));
            let resp = sx_button(ui, &sx, r, Id::NULL.with(("hk-tool", tip)), can_move && live, Some(icon), "", &semi).on_hover_text(tip);
            if resp.clicked() {
                tool = Some(t);
            }
            x = r.max.x + 6.0;
        }
        let reset_w = compact_w("Reset...");
        let r = ERect::from_min_size(pos2(tb.max.x - 1.0 - 8.0 - reset_w, y), vec2(reset_w, 34.0));
        if sx_button(ui, &sx, r, Id::NULL.with("hk-reset"), live, Some("reset"), "Reset...", &semi).clicked() {
            tool = Some(Tool::Reset);
        }
        if tool.is_some() {
            // Row menus point at rows by number; the toolbar may be about to move them.
            self.task_menu = None;
            self.keys_menu = None;
        }
        if matches!(tool, Some(Tool::Up | Tool::Down)) {
            self.requests.push(Request::WorkflowsReplaced);
        }
        match tool {
            Some(Tool::Add) => {
                s.workflows.push(Workflow::default());
                self.selected_row = Some(s.workflows.len() - 1);
                changed = true;
            }
            Some(Tool::Remove) => {
                if let Some(i) = sel {
                    self.recording = None;
                    s.workflows.remove(i);
                    self.requests.push(Request::WorkflowRemoved(i));
                    self.selected_row = if s.workflows.is_empty() { None } else { Some(i.min(s.workflows.len() - 1)) };
                    self.expanded = None;
                    changed = true;
                    rebind = true;
                }
            }
            Some(Tool::Edit) => self.expanded = if self.expanded == sel { None } else { sel },
            Some(Tool::Duplicate) => {
                if let Some(i) = sel {
                    // ShareX copies the task settings; the copy has no keys yet.
                    s.workflows.push(Workflow { hotkey: String::new(), ..s.workflows[i].clone() });
                    self.selected_row = Some(s.workflows.len() - 1);
                    changed = true;
                }
            }
            Some(t @ (Tool::Up | Tool::Down)) => {
                if let Some(i) = sel {
                    let n = s.workflows.len();
                    let j = if t == Tool::Up { (i + n - 1) % n } else { (i + 1) % n };
                    let row = s.workflows.remove(i);
                    s.workflows.insert(j, row);
                    self.selected_row = Some(j);
                    if self.expanded == Some(i) {
                        self.expanded = Some(j);
                    }
                    self.recording = None;
                    changed = true;
                    rebind = true;
                }
            }
            Some(Tool::Reset) => self.confirm_reset = true,
            None => {}
        }

        // The banner while global hotkeys are disabled.
        let mut top = tb.max.y + 5.0;
        if !s.hotkeys_enabled {
            const CANCEL: Color32 = Color32::from_rgb(0xEF, 0x44, 0x44);
            let banner = ERect::from_min_size(pos2(content.min.x, top), vec2(content.width(), 1.0 + 6.0 + 34.0 + 6.0 + 1.0));
            painter.rect_filled(banner, CornerRadius::same(4), sx.control);
            painter.rect_stroke(banner, CornerRadius::same(4), Stroke::new(1.0, CANCEL), StrokeKind::Inside);
            let ix = banner.min.x + 1.0 + 8.0;
            icons::modern(&painter, "warning", ERect::from_min_size(pos2(ix, banner.min.y), vec2(18.0, banner.height())), 18.0, CANCEL);
            painter.text(pos2(ix + 18.0 + 9.0, banner.center().y), Align2::LEFT_CENTER, "Global hotkeys are currently disabled.", font.clone(), sx.text);
            let bw = 9.0 + text_w("Enable hotkeys", &semi) + 9.0;
            let b = ERect::from_min_size(pos2(banner.max.x - 1.0 - 8.0 - bw, banner.min.y + 1.0 + 6.0), vec2(bw, 34.0));
            if sx_button(ui, &sx, b, Id::NULL.with("hk-enable"), live, None, "Enable hotkeys", &semi).clicked() {
                s.hotkeys_enabled = true;
                changed = true;
                rebind = true;
            }
            top = banner.max.y + 5.0;
        }

        // The list panel.
        let panel = ERect::from_min_max(pos2(content.min.x, top), content.max);
        painter.rect_filled(panel, CornerRadius::same(4), sx.bg_panel);
        painter.rect_stroke(panel, CornerRadius::same(4), Stroke::new(1.0, sx.border), StrokeKind::Inside);
        let inner = panel.shrink(1.0 + 8.0);
        let shown_keys = |i: usize, w: &Workflow| -> String {
            if self.recording == Some(Action::Workflow(i)) {
                if self.recording_held.is_empty() { "Press a hotkey...".into() } else { format!("{} + ...", self.recording_held) }
            } else {
                crate::hotkeys::display(&w.hotkey)
            }
        };
        // The hotkey column is as wide as its widest button (a shared size group in ShareX).
        let normal = theme::ui(sx::FONT);
        let hk_w = s.workflows.iter().enumerate().map(|(i, w)| text_w(&shown_keys(i, w), &normal)).fold(0.0f32, f32::max) + 32.0;
        let group_w = hk_w + 4.0 + 32.0;
        let heading = theme::ui(12.0);
        let head_h = text_w("Ag", &heading).max(16.0);
        let head_y = inner.min.y + head_h / 2.0;
        painter.text(pos2(inner.min.x + 4.0, head_y), Align2::LEFT_CENTER, "TASK", heading.clone(), sx.text_secondary);
        painter.text(pos2(inner.max.x - 4.0 - group_w, head_y), Align2::LEFT_CENTER, "HOTKEY", heading, sx.text_secondary);
        let note = self.status_note(s, &sx);
        let note_h = if note.is_some() { 24.0 } else { 0.0 };
        let list = ERect::from_min_max(pos2(inner.min.x, inner.min.y + head_h + 2.0 + 4.0), pos2(inner.max.x, inner.max.y - note_h));
        if let Some((text, colour)) = &note {
            let at = pos2(inner.min.x + 4.0, inner.max.y - note_h / 2.0);
            let shown = truncate(&painter, text, theme::ui(12.0), inner.width() - 8.0);
            let r = ui.interact(ERect::from_min_max(pos2(inner.min.x, inner.max.y - note_h), inner.max), Id::NULL.with("hk-note"), Sense::hover());
            painter.text(at, Align2::LEFT_CENTER, shown, theme::ui(12.0), *colour);
            if r.hovered() {
                r.on_hover_text(text);
            }
        }

        if s.workflows.is_empty() {
            let c = list.center();
            icons::modern(&painter, "keyboard", ERect::from_center_size(pos2(c.x, c.y - 4.0 - 21.0), vec2(42.0, 42.0)), 42.0, sx.text_secondary);
            painter.text(pos2(c.x, c.y + 4.0 + 8.0), Align2::CENTER_CENTER, "Add a hotkey to create a workflow", font.clone(), sx.text);
        }

        enum RowAct {
            Select(usize),
            TaskMenu(usize, egui::Pos2),
            Edit(usize),
            Record(usize),
            KeysMenu(usize, egui::Pos2),
            FindFree(usize),
        }
        let mut acts: Vec<RowAct> = Vec::new();
        let mut lchild = ui.new_child(egui::UiBuilder::new().max_rect(list));
        lchild.set_clip_rect(list.intersect(ui.clip_rect()));
        egui::ScrollArea::vertical().auto_shrink([false, false]).show(&mut lchild, |ui| {
            ui.spacing_mut().item_spacing = vec2(0.0, 0.0);
            for i in 0..s.workflows.len() {
                let w = &s.workflows[i];
                let width = ui.available_width();
                let (row, resp) = ui.allocate_exact_size(vec2(width, 3.0 + 34.0 + 3.0), Sense::click());
                let painter = ui.painter();
                let selected = sel == Some(i);
                if selected || (resp.hovered() && live) {
                    painter.rect_filled(row, CornerRadius::same(4), sx.control_hover);
                }
                if resp.clicked() && live {
                    acts.push(RowAct::Select(i));
                }
                let cell = row.shrink2(vec2(4.0, 3.0));
                let status = ERect::from_min_size(pos2(cell.max.x - 32.0, cell.min.y), vec2(32.0, 34.0));
                let hk = ERect::from_min_size(pos2(status.min.x - 4.0 - hk_w, cell.min.y), vec2(hk_w, 34.0));
                let edit = ERect::from_min_size(pos2(hk.min.x - 4.0 - 34.0, cell.min.y), vec2(34.0, 34.0));
                let task = ERect::from_min_max(cell.min, pos2(edit.min.x - 4.0, cell.max.y));
                let supported = w.job.supported();

                // The task selector: icon, name, a pencil when it has its own settings, chevron.
                let tr = sx_button(ui, &sx, task, Id::NULL.with(("hk-task", i)), live, None, "", &semi);
                let painter = ui.painter();
                let mut tx = task.min.x + 8.0;
                if !w.job.icon().is_empty() {
                    icons::modern(painter, w.job.icon(), ERect::from_min_size(pos2(tx, task.min.y), vec2(18.0, 34.0)), 16.0, if supported { sx.accent_icon } else { sx.accent_icon.gamma_multiply(0.4) });
                }
                tx += 18.0 + 7.0;
                let mut right = task.max.x - 8.0 - 14.0;
                icons::modern(painter, "chevron-down", ERect::from_min_size(pos2(right, task.min.y), vec2(14.0, 34.0)), 14.0, sx.text);
                if w.custom {
                    right -= 7.0 + 14.0;
                    icons::modern(painter, "edit", ERect::from_min_size(pos2(right, task.min.y), vec2(14.0, 34.0)), 14.0, sx.accent_icon);
                }
                let name = truncate(painter, &w.title(), normal.clone(), right - 7.0 - tx);
                painter.text(pos2(tx, task.center().y), Align2::LEFT_CENTER, name, normal.clone(), if supported || w.job == Job::None { sx.text } else { sx.text.gamma_multiply(0.5) });
                let tip = if w.job != Job::None && !supported { "Not in LawyerX yet" } else if w.custom { "This task has custom settings" } else { "" };
                let tr = if tip.is_empty() { tr } else { tr.on_hover_text(tip) };
                if tr.clicked() {
                    acts.push(RowAct::TaskMenu(i, task.left_bottom()));
                }

                // Edit task settings.
                let er = sx_button(ui, &sx, edit, Id::NULL.with(("hk-edit", i)), live, None, "", &semi).on_hover_text("Edit task settings...");
                icons::modern(ui.painter(), "edit", edit, 17.0, sx.text);
                if er.clicked() {
                    acts.push(RowAct::Edit(i));
                }

                // The hotkey button: click to record, right-click for more.
                let recording = self.recording == Some(Action::Workflow(i));
                let kr = sx_button(ui, &sx, hk, Id::NULL.with(("hk-keys", i)), live, None, "", &semi);
                if recording {
                    ui.painter().rect_stroke(hk, CornerRadius::same(4), Stroke::new(1.0, sx.accent_border), StrokeKind::Inside);
                }
                let label = truncate(ui.painter(), &shown_keys(i, w), normal.clone(), hk.width() - 32.0);
                ui.painter().text(hk.center(), Align2::CENTER_CENTER, label, normal.clone(), sx.text);
                let kr = kr.on_hover_text(if recording { "Hold Ctrl, Alt, Shift or Win and press a key. Esc cancels, Backspace clears." } else { "Click to record new keys; right-click for more." });
                if kr.clicked() {
                    acts.push(RowAct::Record(i));
                }
                if kr.secondary_clicked() && live {
                    acts.push(RowAct::KeysMenu(i, ui.input(|x| x.pointer.interact_pos()).unwrap_or(hk.left_bottom())));
                }

                // Status: registered, registration failed, or not configured.
                let error = self.hotkey_errors.get(&Action::Workflow(i));
                let (icon, colour, tip) = if w.hotkey.is_empty() || recording {
                    ("circle-dashed", sx.text_secondary, "Not configured".to_string())
                } else if !supported {
                    ("circle-dashed", sx.text_secondary, "Not configured: this task is not in LawyerX yet, so its keys are left free.".to_string())
                } else if !s.hotkeys_enabled && w.job != Job::DisableHotkeys {
                    // Disabled hotkeys are released, except the one that switches them back on.
                    ("circle-dashed", sx.text_secondary, "Not configured: hotkeys are disabled.".to_string())
                } else if let Some(e) = error {
                    ("circle-x", Color32::from_rgb(0xEF, 0x44, 0x44), format!("Registration failed\n\n{e}\n\nClick to choose keys no other program has taken."))
                } else {
                    ("circle-check", Color32::from_rgb(0x13, 0xDD, 0x9A), "Registered".to_string())
                };
                icons::modern(ui.painter(), icon, status, 19.0, colour);
                let failed = icon == "circle-x";
                let sr = ui.interact(status, Id::NULL.with(("hk-status", i)), if failed && live { Sense::click() } else { Sense::hover() }).on_hover_text(tip);
                if sr.clicked() {
                    acts.push(RowAct::FindFree(i));
                }

                if self.expanded == Some(i) {
                    ui.add_space(4.0);
                    egui::Frame::new().fill(sx.bg_main).stroke(Stroke::new(1.0, sx.border)).corner_radius(CornerRadius::same(4)).inner_margin(egui::Margin::same(10)).show(ui, |ui| {
                        ui.set_width(ui.available_width());
                        // The rows above are packed edge to edge; the editor needs egui's spacing.
                        ui.spacing_mut().item_spacing = vec2(8.0, 4.0);
                        changed |= workflow_editor(ui, p, s, i);
                    });
                    ui.add_space(6.0);
                }
            }
        });
        for act in acts {
            match act {
                RowAct::Select(i) => self.selected_row = Some(i),
                RowAct::TaskMenu(i, at) => {
                    self.selected_row = Some(i);
                    let current = s.workflows[i].job;
                    let mut jobs = Vec::new();
                    let mut root = Vec::new();
                    for (cat, list) in Job::groups() {
                        let items: Vec<MenuEntry> = list
                            .into_iter()
                            .map(|job| {
                                jobs.push(job);
                                let icon = (!job.icon().is_empty()).then_some(job.icon());
                                let label = if job.supported() || job == Job::None { job.name().to_string() } else { format!("{}  (not in LawyerX yet)", job.name()) };
                                MenuEntry::Item { icon, label, shortcut: String::new(), checked: Some(job == current), enabled: job.supported() || job == Job::None, action: (jobs.len() - 1) as u32 }
                            })
                            .collect();
                        if cat.is_empty() {
                            root.extend(items);
                        } else {
                            root.push(MenuEntry::Sub { icon: None, label: cat.to_string(), entries: items });
                        }
                    }
                    self.task_menu = Some((Popup::new(Id::NULL.with("hk-task-menu"), at, root), i, jobs));
                }
                RowAct::Edit(i) => {
                    self.selected_row = Some(i);
                    self.expanded = if self.expanded == Some(i) { None } else { Some(i) };
                }
                RowAct::Record(i) => {
                    self.selected_row = Some(i);
                    let a = Action::Workflow(i);
                    self.recording = if self.recording == Some(a) { None } else { Some(a) };
                    self.recording_note = None;
                }
                RowAct::KeysMenu(i, at) => {
                    self.selected_row = Some(i);
                    let has = !s.workflows[i].hotkey.is_empty();
                    let entries = vec![
                        MenuEntry::item("keyboard", "Record new keys", 0),
                        MenuEntry::item("search", "Find free keys", 1),
                        MenuEntry::item("trash", "Clear", 2).enabled(has),
                    ];
                    self.keys_menu = Some((Popup::new(Id::NULL.with("hk-keys-menu"), at, entries), i));
                }
                RowAct::FindFree(i) => {
                    self.selected_row = Some(i);
                    self.recording = None;
                    self.requests.push(Request::FindFreeHotkey(Action::Workflow(i)));
                }
            }
        }

        // Menus opened from a row.
        if let Some((popup, row, jobs)) = self.task_menu.as_mut() {
            match menus::show(ui.ctx(), popup, p.dark) {
                menus::Outcome::Open => {}
                menus::Outcome::Dismissed => self.task_menu = None,
                menus::Outcome::Chose(a) => {
                    if let (Some(job), Some(w)) = (jobs.get(a as usize).copied(), s.workflows.get_mut(*row)) {
                        // As ShareX: only the task changes; its settings and description stay.
                        if w.job != job {
                            w.job = job;
                            changed = true;
                            rebind = true;
                        }
                    }
                    self.task_menu = None;
                }
            }
        }
        if let Some((popup, row)) = self.keys_menu.as_mut() {
            let row = *row;
            match menus::show(ui.ctx(), popup, p.dark) {
                menus::Outcome::Open => {}
                menus::Outcome::Dismissed => self.keys_menu = None,
                menus::Outcome::Chose(a) => {
                    self.keys_menu = None;
                    self.recording_note = None;
                    match a {
                        0 => self.recording = Some(Action::Workflow(row)),
                        1 => {
                            self.recording = None;
                            self.requests.push(Request::FindFreeHotkey(Action::Workflow(row)));
                        }
                        _ => {
                            self.recording = None;
                            if let Some(w) = s.workflows.get_mut(row) {
                                w.hotkey.clear();
                            }
                            changed = true;
                            rebind = true;
                        }
                    }
                }
            }
        }

        // Reset confirmation, over the whole window.
        if self.confirm_reset {
            let over = ui.ctx().layer_painter(egui::LayerId::new(egui::Order::Foreground, Id::NULL.with("hk-reset-layer")));
            egui::Area::new(Id::NULL.with("hk-reset-area")).order(egui::Order::Foreground).fixed_pos(full.min).show(ui.ctx(), |ui| {
                ui.allocate_rect(full, Sense::click());
            });
            over.rect_filled(full, 0.0, sx.overlay_modal);
            let desc = "All hotkeys and their custom task settings will be replaced with the ShareX defaults.";
            let galley = over.layout(desc.to_string(), font.clone(), sx.text, 390.0 - 2.0 - 36.0);
            let btn_h = 40.0;
            let h = 1.0 + 18.0 + 22.0 + 12.0 + galley.size().y + 12.0 + btn_h + 18.0 + 1.0;
            let card = ERect::from_center_size(full.center(), vec2(390.0, h));
            over.rect_filled(card, CornerRadius::same(4), sx.bg_panel);
            over.rect_stroke(card, CornerRadius::same(4), Stroke::new(1.0, sx.border), StrokeKind::Inside);
            let ci = card.shrink(1.0 + 18.0);
            icons::modern(&over, "reset", ERect::from_min_size(ci.min, vec2(20.0, 22.0)), 20.0, sx.accent_icon);
            over.text(pos2(ci.min.x + 20.0 + 10.0, ci.min.y + 11.0), Align2::LEFT_CENTER, "Reset hotkeys?", theme::semibold(15.0), sx.text);
            over.galley(pos2(ci.min.x, ci.min.y + 22.0 + 12.0), galley, sx.text);
            let reset_w = 10.0 + text_w("Reset", &semi) + 10.0;
            let cancel_w = 10.0 + text_w("Cancel", &semi) + 10.0;
            let reset = ERect::from_min_size(pos2(ci.max.x - reset_w, ci.max.y - btn_h), vec2(reset_w, btn_h));
            let cancel = ERect::from_min_size(pos2(reset.min.x - 8.0 - cancel_w, reset.min.y), vec2(cancel_w, btn_h));
            let mut cancelled = false;
            let mut confirmed = false;
            egui::Area::new(Id::NULL.with("hk-reset-buttons")).order(egui::Order::Tooltip).fixed_pos(full.min).show(ui.ctx(), |ui| {
                cancelled = sx_button(ui, &sx, cancel, Id::NULL.with("hk-reset-cancel"), true, None, "Cancel", &semi).clicked();
                // task-mode-button danger: TaskMode.Cancel fill and border, the border colour on hover.
                let (fill, border) = (Color32::from_rgb(0xDC, 0x26, 0x26), Color32::from_rgb(0xEF, 0x44, 0x44));
                let r = ui.interact(reset, Id::NULL.with("hk-reset-ok"), Sense::click());
                ui.painter().rect_filled(reset, CornerRadius::same(4), if r.hovered() { border } else { fill });
                ui.painter().rect_stroke(reset, CornerRadius::same(4), Stroke::new(1.0, border), StrokeKind::Inside);
                ui.painter().text(reset.center(), Align2::CENTER_CENTER, "Reset", semi.clone(), Color32::WHITE);
                confirmed = r.clicked();
            });
            if ui.input(|i| i.key_pressed(egui::Key::Escape)) {
                cancelled = true;
            }
            if confirmed {
                self.recording = None;
                self.requests.push(Request::WorkflowsReplaced);
                s.workflows = crate::settings::default_hotkeys();
                self.selected_row = None;
                self.expanded = None;
                self.confirm_reset = false;
                changed = true;
                rebind = true;
            } else if cancelled {
                self.confirm_reset = false;
            }
        }

        // Escape closes the window, unless it is cancelling something first. (While keys are
        // being recorded the keyboard hook has Escape, to cancel the recording.)
        if !modal && !menu_was_open && self.recording.is_none() && ui.input(|i| i.key_pressed(egui::Key::Escape)) {
            self.requests.push(Request::CloseDialog(Dialog::HotkeySettings));
        }
        if changed {
            self.requests.push(Request::SaveSettings);
        }
        if rebind {
            self.requests.push(Request::Rebind);
        }
    }

    #[cfg(test)]
    pub fn task_menu_close(&mut self) {
        self.task_menu = None;
    }

    #[cfg(test)]
    pub fn expand(&mut self, row: Option<usize>) {
        self.expanded = row;
    }

    #[cfg(test)]
    pub fn ask_reset(&mut self) {
        self.confirm_reset = true;
    }

    /// The line under the list: why a key was refused, what "Find free keys" chose, or that
    /// ShareX is running and holds keys LawyerX could not register.
    fn status_note(&self, s: &Settings, sx: &Sx) -> Option<(String, Color32)> {
        let red = Color32::from_rgb(0xEF, 0x44, 0x44);
        if let Some(note) = &self.recording_note {
            return Some((note.clone(), if self.recording.is_some() { red } else { sx.text_secondary }));
        }
        let failed = (0..s.workflows.len()).any(|i| self.hotkey_errors.contains_key(&Action::Workflow(i)) && s.workflows[i].job.supported() && !s.workflows[i].hotkey.is_empty());
        (failed && self.sharex_running && s.hotkeys_enabled).then(|| ("ShareX is running and may hold these keys: right-click its tray icon > Disable hotkeys, or exit it.".to_string(), red))
    }

    // ---- Import from ShareX ----

    fn import_sharex(&mut self, ui: &mut egui::Ui, full: ERect, s: &mut Settings, p: &Palette) {
        if !self.sharex_loaded {
            self.sharex = crate::sharex::default_dir().map(|d| crate::sharex::load(&d));
            self.sharex_loaded = true;
        }
        let inner = full.shrink(14.0);
        let footer_h = 74.0;
        let body = ERect::from_min_max(inner.min, pos2(inner.max.x, inner.max.y - footer_h));
        let mut c = ui.new_child(egui::UiBuilder::new().max_rect(body).layout(egui::Layout::top_down(egui::Align::Min)));
        let Some(found) = self.sharex.as_mut() else {
            c.label(RichText::new("No ShareX setup found").font(theme::semibold(15.0)).color(p.text));
            c.add_space(6.0);
            c.label(RichText::new("LawyerX looks for ShareX's settings in Documents\\ShareX. If ShareX keeps them somewhere else (a portable copy), start LawyerX with LAWYERX_SHAREX_DIR set to that folder.").font(theme::ui(13.0)).color(p.dim));
            return;
        };
        c.label(RichText::new("Bring your ShareX setup over").font(theme::semibold(15.0)).color(p.text));
        c.add_space(2.0);
        c.label(RichText::new(format!("From {}. Nothing in ShareX is changed. Untick anything you want to leave behind.", found.dir.display())).font(theme::ui(12.5)).color(p.dim));
        c.add_space(8.0);
        egui::ScrollArea::vertical().auto_shrink([false, false]).show(&mut c, |ui| {
            let text = |t: String| RichText::new(t).font(theme::ui(13.0));
            group(ui, p, &format!("Hotkeys ({})", found.hotkeys.len()), |ui| {
                if found.hotkeys.is_empty() {
                    ui.label(text("None set in ShareX.".into()).color(p.dim));
                }
                if !found.hotkeys.is_empty() {
                    ui.label(RichText::new("The ticked rows replace LawyerX's hotkey list, in ShareX's order. Your own workflows (rows with their own settings) and the command palette stay, after them.").font(theme::ui(12.0)).color(p.dim));
                }
                for h in found.hotkeys.iter_mut() {
                    let keys = if h.keys.is_empty() { "no keys".to_string() } else { widgets::pretty_keys(&h.keys).join(" + ") };
                    let usable = h.usable();
                    let kind = match &h.row {
                        None => "  (unknown task)",
                        Some(_) if !usable => "  (not in LawyerX yet: kept, greyed out)",
                        Some(w) if w.custom => "  (its own settings)",
                        Some(_) => "",
                    };
                    ui.add_enabled(h.row.is_some(), egui::Checkbox::new(&mut h.selected, text(format!("{}: {keys}{kind}", h.label))));
                }
            });
            group(ui, p, "Settings", |ui| {
                if found.settings.is_empty() {
                    ui.label(text("ShareX's application settings were not found.".into()).color(p.dim));
                }
                for st in found.settings.iter_mut() {
                    ui.checkbox(&mut st.selected, text(format!("{}: {}", st.label, st.value)));
                }
            });
            group(ui, p, "Custom uploaders", |ui| {
                if found.uploaders.is_empty() {
                    ui.label(text("None in ShareX.".into()).color(p.dim));
                }
                for u in found.uploaders.iter_mut() {
                    ui.checkbox(&mut u.selected, text(u.destination.name.clone()));
                }
            });
            group(ui, p, "History", |ui| match found.history.as_mut() {
                Some(h) => {
                    ui.checkbox(&mut h.selected, text(format!("{} captures", h.count)));
                    ui.label(RichText::new("The files stay where ShareX saved them. LawyerX lists them in its history, searchable by window title, with their upload links. Thumbnails are made as you scroll.").font(theme::ui(12.0)).color(p.dim));
                }
                None => {
                    ui.label(text("No history found.".into()).color(p.dim));
                }
            });
        });

        // Footer: what happens, then the buttons.
        let note_rect = ERect::from_min_size(pos2(inner.min.x, inner.max.y - footer_h + 6.0), vec2(inner.width(), 30.0));
        let hotkeys_chosen = found.hotkeys.iter().any(|h| h.selected);
        let (note, colour) = match &self.import_note {
            Some(n) => (n.clone(), p.text),
            None if hotkeys_chosen && self.sharex_running => ("ShareX is running. After importing, right-click its tray icon > Disable hotkeys (or exit it) so these keys come to LawyerX.".to_string(), p.danger),
            None => ("Import copies the ticked items into LawyerX. You can change any of them afterwards.".to_string(), p.dim),
        };
        let mut nc = ui.new_child(egui::UiBuilder::new().max_rect(note_rect).layout(egui::Layout::top_down(egui::Align::Min)));
        nc.add(egui::Label::new(RichText::new(note).font(theme::ui(12.5)).color(colour)).wrap());
        let bar = ERect::from_min_size(pos2(inner.min.x, inner.max.y - 28.0), vec2(inner.width(), 28.0));
        let mut b = ui.new_child(egui::UiBuilder::new().max_rect(bar).layout(egui::Layout::left_to_right(egui::Align::Center)));
        b.spacing_mut().item_spacing.x = 8.0;
        let mut set_all = None;
        if button(&mut b, "Select all").clicked() {
            set_all = Some(true);
        }
        if button(&mut b, "Select none").clicked() {
            set_all = Some(false);
        }
        if let Some(on) = set_all {
            for h in found.hotkeys.iter_mut() {
                h.selected = on && h.row.is_some();
            }
            found.settings.iter_mut().for_each(|x| x.selected = on);
            found.uploaders.iter_mut().for_each(|x| x.selected = on);
            if let Some(h) = found.history.as_mut() {
                h.selected = on;
            }
        }
        b.with_layout(egui::Layout::right_to_left(egui::Align::Center), |b| {
            let import = egui::Button::new(RichText::new("Import").font(theme::semibold(13.0)).color(egui::Color32::WHITE)).fill(theme::ACCENT).min_size(vec2(110.0, 27.0));
            if b.add(import).clicked() {
                let done = crate::sharex::apply(found, s);
                let mut parts = Vec::new();
                for (n, what) in [(done.hotkeys, "hotkey"), (done.settings, "setting"), (done.uploaders, "uploader")] {
                    if n > 0 {
                        parts.push(format!("{n} {what}{}", if n == 1 { "" } else { "s" }));
                    }
                }
                let mut note = if parts.is_empty() { "Nothing new to import.".to_string() } else { format!("Imported {}.", parts.join(", ")) };
                if let Some(h) = found.history.as_ref().filter(|h| h.selected) {
                    self.requests.push(Request::ImportShareXHistory(h.db.clone()));
                    note.push_str(&format!(" Adding {} history captures...", h.count));
                }
                if done.hotkeys > 0 && self.sharex_running {
                    note.push_str(" ShareX is still running: disable its hotkeys so these keys come here.");
                }
                self.import_note = Some(note);
                if done.hotkeys > 0 {
                    self.recording = None;
                    self.requests.push(Request::WorkflowsReplaced);
                }
                self.requests.push(Request::SaveSettings);
                self.requests.push(Request::Rebind);
            }
        });
    }

    // ---- Application settings ----

    fn application(&mut self, ui: &mut egui::Ui, full: ERect, s: &mut Settings, p: &Palette) {
        let tabs = ["General", "Theme", "Integration", "Paths", "History", "Advanced"];
        let side = ERect::from_min_size(full.min, vec2(160.0, full.height()));
        tab_list(ui, p, side, &tabs, &mut self.app_tab);
        let area = ERect::from_min_max(pos2(side.max.x + 14.0, full.min.y + 10.0), pos2(full.max.x - 14.0, full.max.y - 10.0));
        let mut child = ui.new_child(egui::UiBuilder::new().max_rect(area));
        let mut changed = false;
        egui::ScrollArea::vertical().auto_shrink([false, false]).show(&mut child, |ui| match self.app_tab {
            0 => {
                let mut auto = self.autostart;
                if ui.checkbox(&mut auto, "Run LawyerX when Windows starts").changed() {
                    self.autostart = auto;
                    self.requests.push(Request::SetAutostart(auto));
                }
                changed |= ui.checkbox(&mut s.show_tray, "Show the tray icon").changed();
                ui.add_space(10.0);
                ui.horizontal(|ui| {
                    ui.label("On tray icon left click:");
                    egui::ComboBox::from_id_salt("tray-left").selected_text(tray_label(s.tray_left_click)).show_ui(ui, |ui| {
                        for t in [TrayClick::Region, TrayClick::MainWindow, TrayClick::Palette] {
                            changed |= ui.selectable_value(&mut s.tray_left_click, t, tray_label(t)).changed();
                        }
                    });
                });
                ui.add_space(6.0);
                ui.label(RichText::new("Double-clicking the tray icon opens the main window.").color(p.dim));
            }
            1 => {
                ui.horizontal(|ui| {
                    ui.label("Theme:");
                    let before = s.theme;
                    egui::ComboBox::from_id_salt("theme").selected_text(theme_label(s.theme)).show_ui(ui, |ui| {
                        for t in [ThemePref::Dark, ThemePref::Light, ThemePref::System] {
                            ui.selectable_value(&mut s.theme, t, theme_label(t));
                        }
                    });
                    if s.theme != before {
                        changed = true;
                        self.requests.push(Request::ThemeChanged);
                    }
                });
            }
            2 => {
                group(ui, p, "Windows Explorer", |ui| {
                    let mut on = self.explorer_menu;
                    if ui.checkbox(&mut on, "Show \"Edit with LawyerX\", \"Upload with LawyerX\" and \"Pin with LawyerX\" when right-clicking an image").changed() {
                        self.explorer_menu = on;
                        self.requests.push(Request::SetExplorerMenu(on));
                    }
                    ui.label(RichText::new("Added for your Windows account only. On Windows 11 they are under \"Show more options\".").color(p.dim));
                });
                group(ui, p, "ShareX", |ui| {
                    ui.label(RichText::new("Bring your ShareX hotkeys, after-capture settings, custom uploaders and history over. Nothing in ShareX is changed.").color(p.dim));
                    if button(ui, "Import from ShareX...").clicked() {
                        self.requests.push(Request::Cmd(crate::commands::Cmd::Dialog(Dialog::ImportShareX)));
                    }
                });
                group(ui, p, "Command line", |ui| {
                    ui.label(RichText::new("lawyerx region | window | fullscreen | palette | record | gif | pin | edit | show | settings | quit").font(theme::mono(12.0)));
                    ui.label(RichText::new("lawyerx --edit-file <image> | --upload-file <file> | --pin-file <image>").font(theme::mono(12.0)));
                });
            }
            3 => {
                group(ui, p, "Screenshots folder", |ui| {
                    ui.label(RichText::new(s.save_dir().display().to_string()).color(p.dim));
                    ui.horizontal(|ui| {
                        if button(ui, "Browse...").clicked() {
                            self.requests.push(Request::PickFolder(false));
                        }
                        if button(ui, "Open").clicked() {
                            self.requests.push(Request::OpenFolder);
                        }
                        if s.save_dir.is_some() && button(ui, "Default").clicked() {
                            s.save_dir = None;
                            changed = true;
                        }
                    });
                });
                group(ui, p, "Recordings folder", |ui| {
                    ui.label(RichText::new(s.video_dir().display().to_string()).color(p.dim));
                    ui.horizontal(|ui| {
                        if button(ui, "Browse...").clicked() {
                            self.requests.push(Request::PickFolder(true));
                        }
                        if s.recording.dir.is_some() && button(ui, "Default").clicked() {
                            s.recording.dir = None;
                            changed = true;
                        }
                    });
                });
                ui.label(RichText::new("Files are sorted into one folder per month.").color(p.dim));
            }
            4 => {
                changed |= ui.checkbox(&mut s.history, "Keep history of captures (on this computer only)").changed();
                changed |= ui.checkbox(&mut s.index_text, "Make the text inside captures searchable (read locally by Windows)").changed();
                ui.add_space(12.0);
                if self.confirm_clear {
                    ui.horizontal(|ui| {
                        if ui.button(RichText::new("Clear everything").color(p.danger)).clicked() {
                            self.requests.push(Request::ClearHistory);
                            self.confirm_clear = false;
                        }
                        if ui.button("Cancel").clicked() {
                            self.confirm_clear = false;
                        }
                    });
                } else if button(ui, "Clear history...").clicked() {
                    self.confirm_clear = true;
                }
                ui.label(RichText::new("Clearing removes the list and search index. Saved image files are kept.").color(p.dim));
            }
            _ => {
                ui.label(RichText::new("Settings file").font(theme::semibold(13.0)));
                ui.label(RichText::new(crate::settings::Settings::path().display().to_string()).color(p.dim));
                ui.add_space(8.0);
                ui.label(RichText::new("Windows").font(theme::semibold(13.0)));
                if ui.link("Print Screen key setting...").clicked() {
                    self.requests.push(Request::OpenWindowsKeyboardSettings);
                }
            }
        });
        if changed {
            self.requests.push(Request::SaveSettings);
        }
    }

    // ---- Task settings ----

    fn task(&mut self, ui: &mut egui::Ui, full: ERect, s: &mut Settings, p: &Palette) {
        let tabs = ["General", "After capture", "After upload", "Capture", "Screen recorder", "Upload"];
        let side = ERect::from_min_size(full.min, vec2(160.0, full.height()));
        tab_list(ui, p, side, &tabs, &mut self.task_tab);
        let area = ERect::from_min_max(pos2(side.max.x + 14.0, full.min.y + 10.0), pos2(full.max.x - 14.0, full.max.y - 10.0));
        let mut child = ui.new_child(egui::UiBuilder::new().max_rect(area));
        let mut changed = false;
        egui::ScrollArea::vertical().auto_shrink([false, false]).show(&mut child, |ui| match self.task_tab {
            0 => {
                group(ui, p, "Notifications", |ui| {
                    changed |= ui.checkbox(&mut s.show_card, "Show after capture notification").changed();
                    ui.horizontal(|ui| {
                        ui.label("Duration:");
                        changed |= ui.add(egui::DragValue::new(&mut s.card_seconds).range(1.0..=30.0).speed(0.1).suffix(" seconds")).changed();
                    });
                    ui.label(RichText::new("Left click edits, right click closes, middle click opens the folder. Drag it to drop the file into another app.").color(p.dim));
                });
            }
            1 => {
                ui.label(RichText::new("What happens after every capture (workflows can choose their own):").color(p.dim));
                ui.add_space(6.0);
                changed |= ui.checkbox(&mut s.after_beautify, "Beautify image (background, padding, rounded corners, shadow)").changed();
                changed |= ui.checkbox(&mut s.after_open_editor, "Open in image editor").changed();
                changed |= ui.checkbox(&mut s.copy_to_clipboard, "Copy image to clipboard").changed();
                changed |= ui.checkbox(&mut s.after_pin, "Pin to screen").changed();
                changed |= ui.checkbox(&mut s.save_to_disk, "Save image to file").changed();
                changed |= ui.checkbox(&mut s.after_copy_file, "Copy file to clipboard").changed();
                changed |= ui.checkbox(&mut s.after_copy_path, "Copy file path to clipboard").changed();
                changed |= ui.checkbox(&mut s.after_show_in_folder, "Show file in explorer").changed();
                changed |= ui.checkbox(&mut s.after_ocr, "Recognize text (OCR)").changed();
                let mut upload = s.upload_to.is_some();
                if ui.add_enabled(!s.destinations.is_empty() || upload, egui::Checkbox::new(&mut upload, "Upload image to host")).changed() {
                    s.upload_to = if upload { s.destinations.first().map(|d| d.name.clone()) } else { None };
                    changed = true;
                }
                ui.add_space(8.0);
                group(ui, p, "Beautify", |ui| {
                    ui.horizontal(|ui| {
                        ui.label("Background:");
                        let names: Vec<&str> = lx_core::beautify::BACKGROUNDS.iter().map(|b| b.0).collect();
                        egui::ComboBox::from_id_salt("beautify-bg").selected_text(names[s.beautify_background.min(names.len() - 1)]).show_ui(ui, |ui| {
                            for (i, n) in names.iter().enumerate() {
                                changed |= ui.selectable_value(&mut s.beautify_background, i, *n).changed();
                            }
                        });
                    });
                    ui.horizontal(|ui| {
                        ui.label("Padding:");
                        changed |= ui.add(egui::DragValue::new(&mut s.beautify_padding).range(0..=400).suffix(" px")).changed();
                        ui.label("Corner radius:");
                        changed |= ui.add(egui::DragValue::new(&mut s.beautify_radius).range(0..=200).suffix(" px")).changed();
                        changed |= ui.checkbox(&mut s.beautify_shadow, "Shadow").changed();
                    });
                    ui.label(RichText::new("Also in the image editor: Image > Beautify.").color(p.dim));
                });
            }
            2 => {
                changed |= ui.checkbox(&mut s.copy_link, "Copy URL to clipboard").changed();
                changed |= ui.checkbox(&mut s.open_link, "Open URL").changed();
            }
            3 => {
                ui.horizontal(|ui| {
                    ui.label("Screenshot delay:");
                    changed |= ui.add(egui::DragValue::new(&mut s.capture_delay_s).range(0..=10).suffix(" s")).changed();
                });
                changed |= ui.checkbox(&mut s.show_cursor, "Show cursor in screenshots").changed();
                ui.add_space(6.0);
                group(ui, p, "Image", |ui| {
                    use crate::settings::ImageFormat;
                    let label = |f: ImageFormat| match f {
                        ImageFormat::Png => "PNG (lossless)",
                        ImageFormat::Jpeg => "JPEG",
                        ImageFormat::Auto => "PNG, or JPEG when the PNG is large",
                    };
                    ui.horizontal(|ui| {
                        ui.label("Format:");
                        egui::ComboBox::from_id_salt("image-format").selected_text(label(s.image_format)).show_ui(ui, |ui| {
                            for f in [ImageFormat::Png, ImageFormat::Jpeg, ImageFormat::Auto] {
                                changed |= ui.selectable_value(&mut s.image_format, f, label(f)).changed();
                            }
                        });
                    });
                    if s.image_format != ImageFormat::Png {
                        ui.horizontal(|ui| {
                            ui.label("JPEG quality:");
                            changed |= ui.add(egui::Slider::new(&mut s.jpeg_quality, 50..=100)).changed();
                        });
                    }
                    if s.image_format == ImageFormat::Auto {
                        ui.horizontal(|ui| {
                            ui.label("Use JPEG when the PNG is larger than");
                            changed |= ui.add(egui::DragValue::new(&mut s.auto_jpeg_kb).range(100..=50_000).speed(50).suffix(" KB")).changed();
                        });
                    }
                    ui.label(RichText::new("Screenshots of text and windows are smallest and sharpest as PNG; photos and video frames as JPEG.").color(p.dim));
                });
                group(ui, p, "Auto capture", |ui| {
                    ui.horizontal(|ui| {
                        ui.label("Capture");
                        egui::ComboBox::from_id_salt("auto-area").selected_text(area_label(s.auto_capture_area)).show_ui(ui, |ui| {
                            for k in [CaptureKind::Fullscreen, CaptureKind::ActiveMonitor, CaptureKind::Window, CaptureKind::LastRegion] {
                                changed |= ui.selectable_value(&mut s.auto_capture_area, k, area_label(k)).changed();
                            }
                        });
                        ui.label("every");
                        changed |= ui.add(egui::DragValue::new(&mut s.auto_capture_interval_s).range(1..=86_400).suffix(" s")).changed();
                    });
                    ui.label(RichText::new("Start and stop it from Capture > Auto capture. Auto captures are saved to the screenshots folder only.").color(p.dim));
                });
                group(ui, p, "File naming", |ui| {
                    ui.horizontal(|ui| {
                        ui.label("Pattern:");
                        changed |= ui.add(egui::TextEdit::singleline(&mut s.name_pattern).desired_width(320.0)).changed();
                        if ui.button("Default").clicked() {
                            s.name_pattern = crate::pipeline::DEFAULT_PATTERN.into();
                            changed = true;
                        }
                    });
                    let ext = if s.image_format == crate::settings::ImageFormat::Jpeg { "jpg" } else { "png" };
                    let example = crate::pipeline::name_from_pattern(&s.name_pattern, chrono::Local::now(), "Code.exe", "Build failed - Visual Studio Code", ext);
                    ui.label(RichText::new(format!("Example: {example}")).color(p.dim));
                    ui.label(RichText::new("%y year  %yy  %mo month  %d day  %h hour  %mi minute  %s second  %ms  %pn process  %t window title  %rn random").font(theme::mono(11.5)).color(p.dim));
                });
            }
            4 => {
                let r = &mut s.recording;
                ui.horizontal(|ui| {
                    ui.label("Video FPS:");
                    egui::ComboBox::from_id_salt("fps").selected_text(r.fps.to_string()).show_ui(ui, |ui| {
                        for f in [30, 60] {
                            changed |= ui.selectable_value(&mut r.fps, f, f.to_string()).changed();
                        }
                    });
                });
                ui.horizontal(|ui| {
                    ui.label("GIF FPS:");
                    changed |= ui.add(egui::DragValue::new(&mut r.gif_fps).range(5..=30)).changed();
                    ui.label("Maximum GIF width:");
                    changed |= ui.add(egui::DragValue::new(&mut r.gif_max_width).range(160..=3840).suffix(" px")).changed();
                });
                changed |= ui.checkbox(&mut r.cursor, "Show cursor").changed();
                changed |= ui.checkbox(&mut r.system_audio, "Record system audio (videos)").changed();
            }
            _ => {
                ui.label("Image uploader:");
                let current = s.upload_to.clone();
                if ui.radio(current.is_none(), "None (keep files local)").clicked() {
                    s.upload_to = None;
                    changed = true;
                }
                for d in s.destinations.clone() {
                    if ui.radio(current.as_deref() == Some(d.name.as_str()), &d.name).clicked() {
                        s.upload_to = Some(d.name.clone());
                        changed = true;
                    }
                }
                if s.destinations.is_empty() {
                    ui.label(RichText::new("Add one under Custom uploader settings.").color(p.dim));
                }
            }
        });
        if changed {
            self.requests.push(Request::SaveSettings);
        }
    }

    // ---- Custom uploaders ----

    fn uploaders(&mut self, ui: &mut egui::Ui, full: ERect, s: &mut Settings, p: &Palette) {
        let list = ERect::from_min_size(full.min + vec2(8.0, 8.0), vec2(220.0, full.height() - 52.0));
        ui.painter().rect_filled(list, 0.0, p.bg1);
        ui.painter().rect_stroke(list, 0.0, Stroke::new(1.0, p.line_strong), StrokeKind::Inside);
        let mut y = list.min.y + 2.0;
        for (i, d) in s.destinations.iter().enumerate() {
            let row = ERect::from_min_size(pos2(list.min.x + 2.0, y), vec2(list.width() - 4.0, 22.0));
            let r = ui.interact(row, Id::NULL.with(("up", i)), Sense::click());
            if self.selected_uploader == Some(i) {
                ui.painter().rect_filled(row, 0.0, theme::ACCENT.gamma_multiply(0.35));
            } else if r.hovered() {
                ui.painter().rect_filled(row, 0.0, p.bg2);
            }
            ui.painter().text(pos2(row.min.x + 6.0, row.center().y), Align2::LEFT_CENTER, &d.name, theme::ui(13.0), p.text);
            if r.clicked() {
                self.selected_uploader = Some(i);
            }
            y += 22.0;
        }
        let bar = ERect::from_min_size(pos2(full.min.x + 8.0, list.max.y + 8.0), vec2(full.width() - 16.0, 27.0));
        let mut b = ui.new_child(egui::UiBuilder::new().max_rect(bar).layout(egui::Layout::left_to_right(egui::Align::Center)));
        if button(&mut b, "Import...").clicked() {
            self.requests.push(Request::ImportDestination);
        }
        let mut changed = false;
        // Hosts that need no account (presets); added once each, chosen like any other.
        egui::ComboBox::from_id_salt("uploader-preset").selected_text("Add a host...").width(170.0).show_ui(&mut b, |ui| {
            for d in lx_core::upload::presets() {
                let have = s.destinations.iter().any(|x| x.name == d.name);
                if ui.add_enabled(!have, egui::Button::selectable(false, &d.name)).clicked() {
                    self.notice = Some(format!("Added \"{}\". Choose it with \"Use for uploads\". Uploads there are public to anyone with the link.", d.name));
                    s.destinations.push(d);
                    self.selected_uploader = Some(s.destinations.len() - 1);
                    changed = true;
                }
            }
        });
        if b.add_enabled(self.selected_uploader.is_some(), egui::Button::new("Remove").min_size(vec2(90.0, 27.0))).clicked() {
            if let Some(i) = self.selected_uploader.take() {
                let gone = s.destinations.remove(i);
                if s.upload_to.as_deref() == Some(gone.name.as_str()) {
                    s.upload_to = None;
                }
                changed = true;
            }
        }
        if b.add_enabled(self.selected_uploader.is_some(), egui::Button::new("Use for uploads").min_size(vec2(110.0, 27.0))).clicked() {
            if let Some(d) = self.selected_uploader.and_then(|i| s.destinations.get(i)) {
                s.upload_to = Some(d.name.clone());
                changed = true;
            }
        }
        let detail = ERect::from_min_max(pos2(list.max.x + 14.0, list.min.y), pos2(full.max.x - 10.0, list.max.y));
        let mut c = ui.new_child(egui::UiBuilder::new().max_rect(detail));
        match self.selected_uploader.and_then(|i| s.destinations.get(i)) {
            Some(d) => {
                c.label(RichText::new(&d.name).font(theme::semibold(15.0)));
                c.add_space(6.0);
                egui::Grid::new("up-detail").num_columns(2).spacing(vec2(12.0, 6.0)).show(&mut c, |ui| {
                    ui.label("Request:");
                    ui.label(format!("{} {}", d.method, d.url));
                    ui.end_row();
                    ui.label("Body:");
                    ui.label(format!("{:?}", d.body));
                    ui.end_row();
                    ui.label("URL:");
                    ui.label(if d.result_url.is_empty() { "(response body)".to_string() } else { d.result_url.clone() });
                    ui.end_row();
                    ui.label("In use:");
                    ui.label(if s.upload_to.as_deref() == Some(d.name.as_str()) { "Yes" } else { "No" });
                    ui.end_row();
                });
            }
            None => {
                c.label(RichText::new("Custom uploaders upload your captures to a server you choose. Import a ShareX custom uploader (.sxcu) file, or add one of the hosts that need no account from Add a host.").color(p.dim));
            }
        }
        if let Some(n) = &self.notice {
            c.add_space(10.0);
            c.label(RichText::new(n).color(p.dim));
        }
        if changed {
            self.requests.push(Request::SaveSettings);
        }
    }

    // ---- History and Image history ----

    fn history(&mut self, ui: &mut egui::Ui, full: ERect, p: &Palette, images: bool) {
        let (search, base) = if images { (&mut self.image_history, IMAGE_HISTORY_SERIAL) } else { (&mut self.history, HISTORY_SERIAL) };
        let wanted = search.query.trim().to_string();
        if search.sent.as_ref() != Some(&wanted) {
            search.serial += 1;
            self.requests.push(Request::Search { query: Query { text: wanted.clone(), limit: 300, ..Default::default() }, serial: base + search.serial });
            search.sent = Some(wanted);
        }
        let bar = ERect::from_min_size(full.min + vec2(8.0, 8.0), vec2(full.width() - 16.0, 30.0));
        let mut b = ui.new_child(egui::UiBuilder::new().max_rect(bar).layout(egui::Layout::left_to_right(egui::Align::Center)));
        b.label("Search:");
        let r = widgets::text_field(&mut b, p, &mut search.query, "Text inside captures, window titles, apps, file names", Some("search"), (bar.width() - 270.0).max(200.0));
        if search.focus {
            r.request_focus();
            search.focus = false;
        }
        b.label(RichText::new(format!("{} items", search.total)).color(p.dim));
        let area = ERect::from_min_max(pos2(full.min.x + 8.0, bar.max.y + 8.0), pos2(full.max.x - 8.0, full.max.y - 8.0));
        let entries = search.entries.clone();
        let mut child = ui.new_child(egui::UiBuilder::new().max_rect(area));
        child.set_clip_rect(area);
        if images {
            self.image_grid(&mut child, area, &entries, p);
        } else {
            self.history_list(&mut child, area, &entries, p);
        }
        self.show_history_menu(ui.ctx(), p.dark);
    }

    /// ShareX's menu for a history item, at the pointer.
    fn open_history_menu(&mut self, ui: &egui::Ui, e: &Entry) {
        use crate::menus::Entry as M;
        let mut acts = Vec::new();
        let add = |acts: &mut Vec<HistAct>, a: HistAct| {
            acts.push(a);
            (acts.len() - 1) as u32
        };
        let mut open = Vec::new();
        let mut copy = Vec::new();
        if let Some(path) = &e.path {
            open.push(M::item("file-image", "File", add(&mut acts, HistAct::Open(path.clone()))));
            open.push(M::item("folder-open", "Folder", add(&mut acts, HistAct::Reveal(path.clone()))));
            copy.push(M::item("clipboard-image", "Image", add(&mut acts, HistAct::CopyImage(e.id))));
            copy.push(M::item("clipboard-list", "File path", add(&mut acts, HistAct::CopyText(path.clone()))));
        }
        if let Some(url) = &e.url {
            open.push(M::item("external-link", "URL", add(&mut acts, HistAct::Open(url.clone()))));
            copy.push(M::item("clipboard-link", "URL", add(&mut acts, HistAct::CopyText(url.clone()))));
        }
        if !e.text.is_empty() {
            copy.push(M::item("text-recognition", "Text", add(&mut acts, HistAct::CopyText(e.text.clone()))));
        }
        let mut entries = Vec::new();
        if !open.is_empty() {
            entries.push(M::sub("folder-open", "Open", open));
        }
        if !copy.is_empty() {
            entries.push(M::sub("copy", "Copy", copy));
        }
        if e.path.is_some() {
            entries.push(M::item("image-editor", "Edit image...", add(&mut acts, HistAct::Edit(e.id))));
            entries.push(M::item("pin", "Pin to screen", add(&mut acts, HistAct::Pin(e.id))));
        }
        entries.push(M::Sep);
        entries.push(M::item("trash", "Delete from history", add(&mut acts, HistAct::Delete(e.id))));
        let at = ui.ctx().pointer_latest_pos().unwrap_or(ui.max_rect().center());
        self.history_menu = Some((crate::menus::Popup::new(Id::NULL.with(("history-menu", e.id)), at, entries), acts));
    }

    fn show_history_menu(&mut self, ctx: &egui::Context, dark: bool) {
        let Some((menu, acts)) = self.history_menu.as_mut() else { return };
        match crate::menus::show(ctx, menu, dark) {
            crate::menus::Outcome::Open => {}
            crate::menus::Outcome::Dismissed => self.history_menu = None,
            crate::menus::Outcome::Chose(a) => {
                let act = acts.get(a as usize).cloned();
                self.history_menu = None;
                self.requests.push(match act {
                    Some(HistAct::Open(p)) => Request::OpenPath(p),
                    Some(HistAct::Reveal(p)) => Request::Reveal(p),
                    Some(HistAct::CopyImage(id)) => Request::Open(id, LoadPurpose::Copy),
                    Some(HistAct::CopyText(t)) => Request::CopyText(t),
                    Some(HistAct::Edit(id)) => Request::Open(id, LoadPurpose::Edit),
                    Some(HistAct::Pin(id)) => Request::Open(id, LoadPurpose::Pin),
                    Some(HistAct::Delete(id)) => Request::Delete(id),
                    None => return,
                });
            }
        }
    }

    fn history_list(&mut self, ui: &mut egui::Ui, area: ERect, entries: &[Entry], p: &Palette) {
        let cols = [("Date", 0.16), ("File name", 0.30), ("Window", 0.30), ("Size", 0.10), ("URL", 0.14)];
        let widths: Vec<f32> = cols.iter().map(|(_, f)| f * area.width()).collect();
        let header = ERect::from_min_size(area.min, vec2(area.width(), 24.0));
        ui.painter().rect_filled(header, 0.0, p.bg2);
        let mut x = header.min.x;
        for ((n, _), w) in cols.iter().zip(&widths) {
            ui.painter().text(pos2(x + 6.0, header.center().y), Align2::LEFT_CENTER, *n, theme::ui(12.5), p.text);
            x += w;
        }
        ui.allocate_exact_size(vec2(area.width(), 25.0), Sense::hover());
        egui::ScrollArea::vertical().auto_shrink([false, false]).show(ui, |ui| {
            for e in entries {
                let (row, resp) = ui.allocate_exact_size(vec2(area.width(), 22.0), Sense::click());
                if resp.hovered() {
                    ui.painter().rect_filled(row, 0.0, p.bg2);
                }
                let when = chrono::DateTime::from_timestamp_millis(e.created_ms).map(|t| t.with_timezone(&chrono::Local).format("%Y-%m-%d %H:%M:%S").to_string()).unwrap_or_default();
                let name = e.path.as_deref().and_then(|p| std::path::Path::new(p).file_name()).map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
                let values = [when, name, e.title.clone(), widgets::dims(e.width, e.height, "×"), e.url.clone().unwrap_or_default()];
                let mut x = row.min.x;
                for (v, w) in values.iter().zip(&widths) {
                    ui.painter().text(pos2(x + 6.0, row.center().y), Align2::LEFT_CENTER, truncate(ui.painter(), v, theme::ui(12.5), w - 10.0), theme::ui(12.5), p.text);
                    x += w;
                }
                if resp.double_clicked() {
                    if let Some(path) = &e.path {
                        self.requests.push(Request::OpenPath(path.clone()));
                    }
                }
                if resp.secondary_clicked() {
                    self.open_history_menu(ui, e);
                }
            }
        });
    }

    fn image_grid(&mut self, ui: &mut egui::Ui, area: ERect, entries: &[Entry], p: &Palette) {
        egui::ScrollArea::vertical().auto_shrink([false, false]).show(ui, |ui| {
            let size = 180.0;
            let gap = 8.0;
            let width = ui.available_width() - 8.0;
            let cols = (((width + gap) / (size + gap)).floor() as usize).max(1);
            let rows = entries.len().div_ceil(cols);
            let (rect, _) = ui.allocate_exact_size(vec2(width, rows as f32 * (size + gap)), Sense::hover());
            for (n, e) in entries.iter().enumerate() {
                let tile = ERect::from_min_size(pos2(rect.min.x + (n % cols) as f32 * (size + gap), rect.min.y + (n / cols) as f32 * (size + gap)), vec2(size, size));
                if !tile.intersects(ui.clip_rect()) {
                    continue;
                }
                let r = ui.interact(tile, Id::NULL.with(("ih", e.id)), Sense::click());
                ui.painter().rect_filled(tile, CornerRadius::same(3), p.bg1);
                let state = self.thumbs.entry(e.id).or_insert(Thumb { tex: None, requested: false });
                if !state.requested {
                    state.requested = true;
                    self.requests.push(Request::Thumbnail(e.id));
                }
                if let Some(tex) = state.tex {
                    let inner = tile.shrink(4.0);
                    let (w, h) = (e.width.max(1) as f32, e.height.max(1) as f32);
                    let s = (inner.width() / w).min(inner.height() / h).min(1.0);
                    ui.painter().image(tex, ERect::from_center_size(inner.center(), vec2(w * s, h * s)), ERect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0)), Color32::WHITE);
                }
                if r.hovered() {
                    ui.painter().rect_stroke(tile, CornerRadius::same(3), Stroke::new(1.0, theme::ACCENT), StrokeKind::Inside);
                }
                if r.double_clicked() {
                    self.requests.push(Request::Open(e.id, LoadPurpose::Edit));
                }
                if r.secondary_clicked() {
                    self.open_history_menu(ui, e);
                }
                let size = widgets::dims(e.width, e.height, "×");
                    let tip = if size.is_empty() { format!("{}\n{}", e.title, relative_time(e.created_ms)) } else { format!("{}\n{} · {size}", e.title, relative_time(e.created_ms)) };
                r.on_hover_text(tip);
            }
        });
        let _ = area;
    }

    // ---- About ----

    fn about(&mut self, ui: &mut egui::Ui, full: ERect, p: &Palette) {
        let c = pos2(full.center().x, full.min.y + 60.0);
        let tile = ERect::from_center_size(c, vec2(56.0, 56.0));
        ui.painter().rect_filled(tile, CornerRadius::same(12), Color32::from_rgb(0x16, 0x18, 0x1B));
        let u = |fx: f32, fy: f32| pos2(tile.min.x + fx * 56.0, tile.min.y + fy * 56.0);
        ui.painter().rect_filled(ERect::from_min_max(u(0.24, 0.22), u(0.38, 0.76)), 0.0, Color32::from_rgb(0xF2, 0xC2, 0x30));
        ui.painter().rect_filled(ERect::from_min_max(u(0.24, 0.62), u(0.70, 0.76)), 0.0, Color32::from_rgb(0xF2, 0xC2, 0x30));
        ui.painter().rect_filled(ERect::from_min_max(u(0.52, 0.24), u(0.76, 0.32)), 0.0, Color32::from_rgb(0xEC, 0xED, 0xEE));
        ui.painter().rect_filled(ERect::from_min_max(u(0.68, 0.24), u(0.76, 0.48)), 0.0, Color32::from_rgb(0xEC, 0xED, 0xEE));
        ui.painter().text(pos2(c.x, tile.max.y + 22.0), Align2::CENTER_CENTER, format!("LawyerX {}", env!("CARGO_PKG_VERSION")), theme::semibold(18.0), p.text);
        let lines = [
            "Fast, local-first screen capture. MIT licence.",
            "",
            "Icons: ShareX icon set (CC BY 3.0), in the style of Fugue Icons",
            "by Yusuke Kamiyamane. Interface modelled on ShareX.",
            "Not affiliated with or endorsed by the ShareX project.",
            "",
            "Built with Rust, egui, windows-rs, resvg and SQLite.",
        ];
        let mut y = tile.max.y + 52.0;
        for l in lines {
            ui.painter().text(pos2(c.x, y), Align2::CENTER_CENTER, l, theme::ui(12.5), p.dim);
            y += 18.0;
        }
    }
}

/// What auto capture captures, in ShareX's words.
fn area_label(k: CaptureKind) -> &'static str {
    match k {
        CaptureKind::Fullscreen => "Capture entire screen",
        CaptureKind::ActiveMonitor => "Capture active monitor",
        CaptureKind::Window => "Capture active window",
        _ => "Capture last region",
    }
}

fn tray_label(t: TrayClick) -> &'static str {
    match t {
        TrayClick::Region => "Capture region",
        TrayClick::MainWindow => "Open main window",
        TrayClick::Palette => "Open command palette",
    }
}

fn theme_label(t: ThemePref) -> &'static str {
    match t {
        ThemePref::Dark => "Dark",
        ThemePref::Light => "Light",
        ThemePref::System => "Follow Windows",
    }
}

/// The steps editor for one workflow, shown under its hotkey row. Returns true on change.
fn workflow_editor(ui: &mut egui::Ui, p: &Palette, s: &mut Settings, i: usize) -> bool {
    let destinations: Vec<String> = s.destinations.iter().map(|d| d.name.clone()).collect();
    let w = &mut s.workflows[i];
    let mut changed = false;
    egui::Grid::new(("wf", i)).num_columns(2).spacing(vec2(12.0, 8.0)).show(ui, |ui| {
        ui.label("Description:");
        changed |= ui.add(egui::TextEdit::singleline(&mut w.name).hint_text(w.job.name()).desired_width(260.0)).changed();
        ui.end_row();
        let Some(kind) = w.job.capture_kind() else {
            ui.label("Settings:");
            ui.label(RichText::new(if w.job.supported() { "This task has no settings of its own." } else { "This task is not in LawyerX yet." }).color(p.dim));
            ui.end_row();
            return;
        };
        ui.label("Settings:");
        changed |= ui.checkbox(&mut w.custom, "Use its own settings instead of Task settings").changed();
        ui.end_row();
        if !w.custom {
            return;
        }
        ui.label("Screenshot delay:");
        changed |= ui.add(egui::DragValue::new(&mut w.delay_s).range(0..=10).suffix(" s")).changed();
        ui.end_row();
        if !kind.is_capture() {
            ui.label("Result:");
            ui.label(RichText::new(match kind {
                CaptureKind::Ocr | CaptureKind::QrScan => "The text is copied and shown in the corner.",
                CaptureKind::ColorPicker => "The colour's hex value is copied.",
                CaptureKind::Ruler => "Enter or C copies the measurement.",
                CaptureKind::PinRegion => "The area is pinned to the screen.",
                _ => "The clipboard's image or file is uploaded.",
            }).color(p.dim));
            ui.end_row();
            return;
        }
        ui.label("After capture:");
        ui.vertical(|ui| {
            let t = &mut w.tasks;
            changed |= ui.checkbox(&mut t.beautify, "Beautify image").changed();
            changed |= ui.checkbox(&mut t.open_editor, "Open in image editor").changed();
            changed |= ui.checkbox(&mut t.copy_image, "Copy image to clipboard").changed();
            changed |= ui.checkbox(&mut t.pin, "Pin to screen").changed();
            changed |= ui.checkbox(&mut t.save, "Save image to file").changed();
            changed |= ui.checkbox(&mut t.copy_file, "Copy file to clipboard").changed();
            changed |= ui.checkbox(&mut t.copy_path, "Copy file path to clipboard").changed();
            changed |= ui.checkbox(&mut t.show_in_folder, "Show file in explorer").changed();
            changed |= ui.checkbox(&mut t.copy_text, "Recognize text (OCR)").changed();
            changed |= ui.checkbox(&mut t.show_card, "Show after capture notification").changed();
        });
        ui.end_row();
        ui.label("Upload to:");
        egui::ComboBox::from_id_salt(("wf-up", i)).selected_text(w.tasks.upload.clone().unwrap_or_else(|| "None".into())).show_ui(ui, |ui| {
            changed |= ui.selectable_value(&mut w.tasks.upload, None, "None").changed();
            for d in &destinations {
                changed |= ui.selectable_value(&mut w.tasks.upload, Some(d.clone()), d).changed();
            }
        });
        ui.end_row();
    });
    changed
}
