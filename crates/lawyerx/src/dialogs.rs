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
        Dialog::HotkeySettings => (760.0, 500.0),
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

/// What an item of a hotkey's right-click menu does.
#[derive(Clone, Copy)]
enum HotkeyMenu {
    Record,
    FindFree,
    Clear,
    Default,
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

fn built_in_rows() -> [(Action, &'static str, &'static str); 7] {
    [
        (Action::Region, "Capture region", "region"),
        (Action::Fullscreen, "Capture entire screen", "fullscreen"),
        (Action::ActiveWindow, "Capture active window", "window"),
        (Action::LastRegion, "Capture last region", "last-region"),
        (Action::Record, "Start/Stop screen recording", "screen-recording"),
        (Action::RecordGif, "Start/Stop screen recording (GIF)", "animated-gif-maker"),
        (Action::Palette, "Open command palette", "search"),
    ]
}

fn capture_label(k: CaptureKind) -> &'static str {
    match k {
        CaptureKind::Region => "Capture region",
        CaptureKind::Window => "Capture active window",
        CaptureKind::Fullscreen => "Capture entire screen",
        CaptureKind::LastRegion => "Capture last region",
        CaptureKind::ActiveMonitor => "Capture active monitor",
        CaptureKind::ScrollingCapture => "Scrolling capture",
        CaptureKind::Ocr => "OCR (copy text in a region)",
        CaptureKind::QrScan => "Scan QR code",
        CaptureKind::ColorPicker => "Screen color picker",
        CaptureKind::Ruler => "Ruler",
        CaptureKind::PinRegion => "Pin region to screen",
        CaptureKind::UploadClipboard => "Upload from clipboard",
    }
}

fn capture_icon(k: CaptureKind) -> &'static str {
    match k {
        CaptureKind::Region => "region",
        CaptureKind::Window => "window",
        CaptureKind::Fullscreen => "fullscreen",
        CaptureKind::LastRegion => "last-region",
        CaptureKind::ActiveMonitor => "monitor",
        CaptureKind::ScrollingCapture => "scrolling-capture",
        CaptureKind::Ocr => "text-recognition",
        CaptureKind::QrScan => "qr-scan",
        CaptureKind::ColorPicker => "screen-color-picker",
        CaptureKind::Ruler => "ruler",
        CaptureKind::PinRegion => "pin",
        CaptureKind::UploadClipboard => "upload-clipboard",
    }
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

    // ---- Hotkey settings ----

    /// The hotkey cell: status icon and keys, or the keys being held while recording.
    /// Returns the cell's response (click to record, right-click for more) and whether its
    /// "Fix" button was clicked.
    #[allow(clippy::too_many_arguments)]
    fn hotkey_button(ui: &mut egui::Ui, p: &Palette, rect: ERect, current: &str, recording: bool, held: &str, error: Option<&String>, id: Id) -> (egui::Response, bool) {
        let fix_rect = ERect::from_min_max(pos2(rect.max.x - 44.0, rect.min.y + 3.0), pos2(rect.max.x - 4.0, rect.max.y - 3.0));
        let show_fix = error.is_some() && !recording;
        let r = ui.interact(rect, id, Sense::click());
        ui.painter().rect_filled(rect, CornerRadius::same(2), if r.hovered() || recording { p.bg3 } else { p.bg2 });
        ui.painter().rect_stroke(rect, CornerRadius::same(2), Stroke::new(1.0, if recording { theme::ACCENT } else if error.is_some() { p.danger } else { p.line_strong }), StrokeKind::Inside);
        let status = if recording {
            "circle-dot"
        } else if current.is_empty() {
            "circle-dashed"
        } else if error.is_some() {
            "circle-x"
        } else {
            "circle-check"
        };
        icons::paint(ui.painter(), status, ERect::from_min_size(rect.min, vec2(26.0, rect.height())), 16.0, false);
        let text = if recording {
            if held.is_empty() { "Press the new keys...".to_string() } else { format!("{held} + ...") }
        } else if current.is_empty() {
            "None".to_string()
        } else {
            widgets::pretty_keys(current).join(" + ")
        };
        let centre = if show_fix { pos2((rect.min.x + 26.0 + fix_rect.min.x) / 2.0, rect.center().y) } else { rect.center() + vec2(8.0, 0.0) };
        ui.painter().text(centre, Align2::CENTER_CENTER, text, theme::ui(13.0), if current.is_empty() && !recording { p.dim } else { p.text });
        let tip = match (recording, error) {
            (true, _) => "Hold Ctrl, Alt, Shift or Win and press a key. Esc cancels, Backspace clears.".to_string(),
            (false, Some(e)) => format!("{e}\n\nClick to choose other keys, or right-click for more."),
            (false, None) if current.is_empty() => "No keys. Click to set some.".into(),
            _ => "Working. Click to change, right-click for more.".into(),
        };
        let r = r.on_hover_text(tip);
        let mut fix = false;
        if show_fix {
            let fr = ui.interact(fix_rect, id.with("fix"), Sense::click());
            ui.painter().rect_filled(fix_rect, CornerRadius::same(2), if fr.hovered() { p.bg2 } else { p.bg1 });
            ui.painter().rect_stroke(fix_rect, CornerRadius::same(2), Stroke::new(1.0, p.line_strong), StrokeKind::Inside);
            ui.painter().text(fix_rect.center(), Align2::CENTER_CENTER, "Fix", theme::ui(12.0), p.text);
            fix = fr.on_hover_text("Choose keys no other program has taken").clicked();
        }
        (r, fix)
    }

    fn hotkeys(&mut self, ui: &mut egui::Ui, full: ERect, s: &mut Settings, p: &Palette) {
        let rows_builtin = built_in_rows();
        let n_builtin = rows_builtin.len();
        let total = n_builtin + s.workflows.len();
        let mut changed = false;
        let mut rebind = false;
        // Button bar, as ShareX: Add, Edit, Remove, Duplicate, up, down, Reset.
        let bar = ERect::from_min_size(full.min + vec2(8.0, 8.0), vec2(full.width() - 16.0, 27.0));
        let mut child = ui.new_child(egui::UiBuilder::new().max_rect(bar).layout(egui::Layout::left_to_right(egui::Align::Center)));
        child.spacing_mut().item_spacing.x = 8.0;
        let sel = self.selected_row;
        let sel_wf = sel.and_then(|i| i.checked_sub(n_builtin));
        if button(&mut child, "Add...").clicked() {
            s.workflows.push(Workflow { name: format!("Workflow {}", s.workflows.len() + 1), ..Default::default() });
            self.selected_row = Some(n_builtin + s.workflows.len() - 1);
            self.expanded = self.selected_row;
            changed = true;
        }
        if child.add_enabled(sel_wf.is_some(), egui::Button::new(RichText::new("Edit...").font(theme::ui(13.0))).min_size(vec2(90.0, 27.0))).clicked() {
            self.expanded = if self.expanded == sel { None } else { sel };
        }
        if child.add_enabled(sel.is_some(), egui::Button::new(RichText::new("Remove").font(theme::ui(13.0))).min_size(vec2(90.0, 27.0))).clicked() {
            match sel_wf {
                Some(i) => {
                    s.workflows.remove(i);
                    self.requests.push(Request::WorkflowRemoved(i));
                    self.selected_row = None;
                    self.expanded = None;
                }
                None => {
                    if let Some(h) = sel.and_then(|i| rows_builtin.get(i)).and_then(|(a, _, _)| a.hotkey_mut(s)) {
                        h.clear();
                    }
                }
            }
            changed = true;
            rebind = true;
        }
        if child.add_enabled(sel.is_some(), egui::Button::new(RichText::new("Duplicate").font(theme::ui(13.0))).min_size(vec2(90.0, 27.0))).clicked() {
            let copy = match sel_wf {
                Some(i) => Workflow { name: format!("{} (copy)", s.workflows[i].name), hotkey: String::new(), ..s.workflows[i].clone() },
                None => {
                    let capture = match sel.and_then(|i| rows_builtin.get(i)).map(|r| r.0) {
                        Some(Action::Fullscreen) => CaptureKind::Fullscreen,
                        Some(Action::ActiveWindow) => CaptureKind::Window,
                        Some(Action::LastRegion) => CaptureKind::LastRegion,
                        _ => CaptureKind::Region,
                    };
                    Workflow { name: capture_label(capture).to_string(), capture, ..Default::default() }
                }
            };
            s.workflows.push(copy);
            self.selected_row = Some(n_builtin + s.workflows.len() - 1);
            changed = true;
        }
        let can_move = sel_wf.is_some() && s.workflows.len() > 1;
        if child.add_enabled(can_move, egui::Button::new("↑").min_size(vec2(32.0, 27.0))).clicked() {
            let i = sel_wf.unwrap();
            let j = if i == 0 { s.workflows.len() - 1 } else { i - 1 };
            s.workflows.swap(i, j);
            self.selected_row = Some(n_builtin + j);
            changed = true;
            rebind = true;
        }
        if child.add_enabled(can_move, egui::Button::new("↓").min_size(vec2(32.0, 27.0))).clicked() {
            let i = sel_wf.unwrap();
            let j = (i + 1) % s.workflows.len();
            s.workflows.swap(i, j);
            self.selected_row = Some(n_builtin + j);
            changed = true;
            rebind = true;
        }
        if button(&mut child, "Import from ShareX...").on_hover_text("Bring your ShareX hotkeys (and more) over").clicked() {
            self.requests.push(Request::Cmd(crate::commands::Cmd::Dialog(Dialog::ImportShareX)));
        }
        if self.confirm_reset {
            if child.button(RichText::new("Really reset?").color(p.danger)).clicked() {
                s.hotkeys = Default::default();
                s.workflows.clear();
                self.confirm_reset = false;
                self.selected_row = None;
                changed = true;
                rebind = true;
            }
        } else if button(&mut child, "Reset...").clicked() {
            self.confirm_reset = true;
        }

        // Rows, then a line saying what is going on (recording, a refused key, a clash).
        let footer_h = 30.0;
        let list = ERect::from_min_max(pos2(full.min.x + 8.0, bar.max.y + 8.0), pos2(full.max.x - 8.0, full.max.y - footer_h - if s.hotkeys_enabled { 8.0 } else { 43.0 }));
        let mut menu: Option<(Action, HotkeyMenu)> = None;
        let mut lchild = ui.new_child(egui::UiBuilder::new().max_rect(list));
        lchild.set_clip_rect(list);
        egui::ScrollArea::vertical().auto_shrink([false, false]).show(&mut lchild, |ui| {
            #[allow(clippy::needless_range_loop)] // rows are built-in actions, then workflows
            for i in 0..total {
                let w = ui.available_width();
                let (row, resp) = ui.allocate_exact_size(vec2(w, 27.0), Sense::click());
                let selected = self.selected_row == Some(i);
                if resp.clicked() {
                    self.selected_row = Some(i);
                }
                if selected {
                    ui.painter().rect_filled(row.expand2(vec2(2.0, 2.0)), 0.0, theme::ACCENT.gamma_multiply(0.25));
                }
                let task_w = (w - 27.0 - 219.0 - 8.0).max(160.0);
                let task = ERect::from_min_size(row.min, vec2(task_w, 27.0));
                let gear = ERect::from_min_size(pos2(task.max.x + 4.0, row.min.y), vec2(27.0, 27.0));
                let hk = ERect::from_min_size(pos2(gear.max.x + 4.0, row.min.y), vec2(row.max.x - gear.max.x - 4.0, 27.0));
                let (action, label, icon, custom) = if i < n_builtin {
                    let (a, l, ic) = rows_builtin[i];
                    (a, l.to_string(), ic, false)
                } else {
                    let wf = &s.workflows[i - n_builtin];
                    (Action::Workflow(i - n_builtin), wf.name.clone(), capture_icon(wf.capture), true)
                };
                // Task button.
                let tr = ui.interact(task, Id::NULL.with(("hk-task", i)), Sense::click());
                ui.painter().rect_filled(task, CornerRadius::same(2), if tr.hovered() { p.bg3 } else { p.bg2 });
                ui.painter().rect_stroke(task, CornerRadius::same(2), Stroke::new(1.0, p.line_strong), StrokeKind::Inside);
                icons::paint(ui.painter(), icon, ERect::from_min_size(task.min, vec2(26.0, 27.0)), 16.0, false);
                let label = truncate(ui.painter(), &label, theme::ui(13.0), task.width() - 40.0);
                ui.painter().text(pos2(task.min.x + 28.0, task.center().y), Align2::LEFT_CENTER, label, theme::ui(13.0), p.text);
                if tr.clicked() {
                    self.selected_row = Some(i);
                    if custom {
                        self.expanded = if self.expanded == Some(i) { None } else { Some(i) };
                    }
                }
                // Gear: task settings for this hotkey.
                let gr = ui.interact(gear, Id::NULL.with(("hk-gear", i)), if custom { Sense::click() } else { Sense::hover() });
                ui.painter().rect_filled(gear, CornerRadius::same(2), if gr.hovered() && custom { p.bg3 } else { p.bg2 });
                ui.painter().rect_stroke(gear, CornerRadius::same(2), Stroke::new(1.0, p.line_strong), StrokeKind::Inside);
                icons::paint(ui.painter(), "sliders", gear, 16.0, !custom);
                if gr.clicked() {
                    self.selected_row = Some(i);
                    self.expanded = if self.expanded == Some(i) { None } else { Some(i) };
                }
                gr.on_hover_text(if custom { "Edit task settings..." } else { "Uses the task settings" });
                // Hotkey button.
                let current = action.hotkey(s).to_string();
                let recording = self.recording == Some(action);
                let (r, fix) = Self::hotkey_button(ui, p, hk, &current, recording, &self.recording_held, self.hotkey_errors.get(&action), Id::NULL.with(("hk", i)));
                if fix {
                    self.selected_row = Some(i);
                    self.recording = None;
                    self.requests.push(Request::FindFreeHotkey(action));
                } else if r.clicked() {
                    self.selected_row = Some(i);
                    self.recording = if recording { None } else { Some(action) };
                    self.recording_note = None;
                }
                r.context_menu(|ui| {
                    if ui.button("Record new keys").clicked() {
                        menu = Some((action, HotkeyMenu::Record));
                        ui.close();
                    }
                    if ui.button("Find free keys").on_hover_text("Choose keys no other program has taken").clicked() {
                        menu = Some((action, HotkeyMenu::FindFree));
                        ui.close();
                    }
                    if ui.add_enabled(!current.is_empty(), egui::Button::new("Clear")).clicked() {
                        menu = Some((action, HotkeyMenu::Clear));
                        ui.close();
                    }
                    let default = action.default_hotkey();
                    if !default.is_empty() && ui.add_enabled(default != current, egui::Button::new(format!("Restore default ({})", widgets::pretty_keys(&default).join(" + ")))).clicked() {
                        menu = Some((action, HotkeyMenu::Default));
                        ui.close();
                    }
                });
                ui.add_space(4.0);
                if custom && self.expanded == Some(i) {
                    let wi = i - n_builtin;
                    egui::Frame::new().fill(p.bg1).stroke(Stroke::new(1.0, p.line_strong)).inner_margin(egui::Margin::same(10)).show(ui, |ui| {
                        ui.set_width(ui.available_width());
                        changed |= workflow_editor(ui, p, s, wi);
                    });
                    ui.add_space(6.0);
                }
            }
        });
        if let Some((action, what)) = menu {
            self.recording_note = None;
            match what {
                HotkeyMenu::Record => self.recording = Some(action),
                HotkeyMenu::FindFree => {
                    self.recording = None;
                    self.requests.push(Request::FindFreeHotkey(action));
                }
                HotkeyMenu::Clear | HotkeyMenu::Default => {
                    self.recording = None;
                    if let Some(h) = action.hotkey_mut(s) {
                        *h = if matches!(what, HotkeyMenu::Default) { action.default_hotkey() } else { String::new() };
                    }
                    changed = true;
                    rebind = true;
                }
            }
        }
        // Status line.
        let footer = ERect::from_min_size(pos2(full.min.x + 10.0, list.max.y + 4.0), vec2(full.width() - 20.0, footer_h - 6.0));
        let any_error = !self.hotkey_errors.is_empty();
        let (text, colour) = if let Some(note) = &self.recording_note {
            (note.clone(), if self.recording.is_some() { p.danger } else { p.text })
        } else if self.recording.is_some() {
            ("Hold Ctrl, Alt, Shift or Win and press a key. Esc cancels, Backspace clears.".to_string(), p.text)
        } else if any_error && self.sharex_running {
            ("ShareX is running and may hold these keys: right-click its tray icon > Disable hotkeys, or exit it.".to_string(), p.danger)
        } else if any_error {
            ("Red keys are not working. Click Fix to choose keys nothing else uses.".to_string(), p.danger)
        } else {
            ("Click a hotkey to change it; right-click it for more.".to_string(), p.dim)
        };
        let shown = truncate(ui.painter(), &text, theme::ui(12.5), footer.width());
        let fr = ui.interact(footer, Id::NULL.with("hk-footer"), Sense::hover());
        ui.painter().text(pos2(footer.min.x, footer.center().y), Align2::LEFT_CENTER, shown, theme::ui(12.5), colour);
        if fr.hovered() {
            fr.on_hover_text(text);
        }
        if !s.hotkeys_enabled {
            let b = ERect::from_min_size(pos2(full.min.x + 8.0, full.max.y - 35.0), vec2(full.width() - 16.0, 27.0));
            if ui.put(b, egui::Button::new(RichText::new("Hotkeys are disabled. You can click here to enable them.").color(p.danger))).clicked() {
                s.hotkeys_enabled = true;
                changed = true;
                rebind = true;
            }
        }
        if changed {
            self.requests.push(Request::SaveSettings);
        }
        if rebind {
            self.requests.push(Request::Rebind);
        }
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
                for h in found.hotkeys.iter_mut() {
                    let keys = if h.keys.is_empty() { "no keys".to_string() } else { widgets::pretty_keys(&h.keys).join(" + ") };
                    let kind = match &h.target {
                        crate::sharex::Target::Builtin(_) => String::new(),
                        crate::sharex::Target::Workflow(_) => "  (as a workflow)".into(),
                        crate::sharex::Target::Unsupported => "  (not in LawyerX)".into(),
                    };
                    let usable = !matches!(h.target, crate::sharex::Target::Unsupported) && !h.keys.is_empty();
                    ui.add_enabled(usable, egui::Checkbox::new(&mut h.selected, text(format!("{}: {keys}{kind}", h.label))));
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
                h.selected = on && !matches!(h.target, crate::sharex::Target::Unsupported) && !h.keys.is_empty();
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
                for (n, what) in [(done.hotkeys, "hotkey"), (done.workflows, "workflow"), (done.settings, "setting"), (done.uploaders, "uploader")] {
                    if n > 0 {
                        parts.push(format!("{n} {what}{}", if n == 1 { "" } else { "s" }));
                    }
                }
                let mut note = if parts.is_empty() { "Nothing new to import.".to_string() } else { format!("Imported {}.", parts.join(", ")) };
                if let Some(h) = found.history.as_ref().filter(|h| h.selected) {
                    self.requests.push(Request::ImportShareXHistory(h.db.clone()));
                    note.push_str(&format!(" Adding {} history captures...", h.count));
                }
                if done.hotkeys + done.workflows > 0 && self.sharex_running {
                    note.push_str(" ShareX is still running: disable its hotkeys so these keys come here.");
                }
                self.import_note = Some(note);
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
                        egui::ComboBox::from_id_salt("auto-area").selected_text(capture_label(s.auto_capture_area)).show_ui(ui, |ui| {
                            for k in [CaptureKind::Fullscreen, CaptureKind::ActiveMonitor, CaptureKind::Window, CaptureKind::LastRegion] {
                                changed |= ui.selectable_value(&mut s.auto_capture_area, k, capture_label(k)).changed();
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
        ui.label("Name:");
        changed |= ui.add(egui::TextEdit::singleline(&mut w.name).desired_width(260.0)).changed();
        ui.end_row();
        ui.label("Task:");
        egui::ComboBox::from_id_salt(("wf-task", i)).selected_text(capture_label(w.capture)).show_ui(ui, |ui| {
            for k in CaptureKind::ALL {
                changed |= ui.selectable_value(&mut w.capture, k, capture_label(k)).changed();
            }
        });
        ui.end_row();
        ui.label("Delay:");
        changed |= ui.add(egui::DragValue::new(&mut w.delay_s).range(0..=10).suffix(" s")).changed();
        ui.end_row();
        if !w.capture.is_capture() {
            ui.label("Result:");
            ui.label(RichText::new(match w.capture {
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
