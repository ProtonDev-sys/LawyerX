//! The command palette: one search box that runs any LawyerX command and finds any
//! past capture.
//!
//! The interaction model follows Raycast: type to filter, arrows to move, Enter runs
//! the highlighted row's primary action, Ctrl+K lists its other actions, and every
//! action shows its key. Commands and captures share one list, so "find the screenshot
//! with that error" and "start a region capture" are the same gesture.

use crate::app::Action;
use crate::commands::{Cmd, Dialog};
use crate::editor::Gpu;
use crate::services::LoadPurpose;
use crate::settings::Settings;
use crate::theme::{self, Palette as Colors};
use crate::widgets;
use egui::{pos2, vec2, Align2, Color32, CornerRadius, Key, Rect as ERect, Sense, Stroke, StrokeKind, TextureId};
use lx_core::history::{Entry, Query};
use lx_core::Bitmap;
use std::collections::HashMap;

pub const WIDTH: f32 = 780.0;
pub const HEIGHT: f32 = 500.0;
const SEARCH_H: f32 = 56.0;
const FOOT_H: f32 = 40.0;
const ROW_H: f32 = 40.0;
const SECTION_H: f32 = 28.0;

#[derive(Clone, Debug, PartialEq)]
pub enum Command {
    Capture(Action),
    EditLast,
    PinLast,
    DelayedRegion(u32),
    Workflow(usize),
    /// Anything the menus can do, run the same way.
    Cmd(Cmd),
}

#[derive(Clone, Debug, PartialEq)]
pub enum Request {
    Run(Command),
    Search { query: Query, serial: u64 },
    Thumbnail(i64),
    Open(i64, LoadPurpose),
    Reveal(String),
    CopyText(String),
    Delete(i64),
    Close,
}

struct CommandInfo {
    command: Command,
    /// A ShareX icon.
    icon: &'static str,
    title: &'static str,
    /// Extra words the search should match.
    keywords: &'static str,
}

/// Every command, in ShareX's words and with its icons.
const COMMANDS: &[CommandInfo] = &[
    CommandInfo { command: Command::Capture(Action::Region), icon: "region", title: "Capture region", keywords: "screenshot area select snip" },
    CommandInfo { command: Command::Capture(Action::ActiveWindow), icon: "window", title: "Capture active window", keywords: "screenshot window" },
    CommandInfo { command: Command::Capture(Action::Fullscreen), icon: "fullscreen", title: "Capture entire screen", keywords: "screenshot fullscreen all monitors display" },
    CommandInfo { command: Command::Capture(Action::LastRegion), icon: "last-region", title: "Capture last region", keywords: "repeat same area previous again" },
    CommandInfo { command: Command::DelayedRegion(3), icon: "timer", title: "Capture region in 3 seconds", keywords: "delay timer menu hover wait" },
    CommandInfo { command: Command::DelayedRegion(10), icon: "timer", title: "Capture region in 10 seconds", keywords: "delay timer menu hover wait" },
    CommandInfo { command: Command::Capture(Action::Record), icon: "screen-recording", title: "Screen recording", keywords: "video mp4 screencast record" },
    CommandInfo { command: Command::Capture(Action::RecordGif), icon: "animated-gif-maker", title: "Screen recording (GIF)", keywords: "animation animated gif record" },
    CommandInfo { command: Command::Cmd(Cmd::ScrollingCapture), icon: "scrolling-capture", title: "Scrolling capture", keywords: "long page web stitch scroll" },
    CommandInfo { command: Command::Cmd(Cmd::ToggleAutoCapture), icon: "timer", title: "Auto capture (start or stop)", keywords: "repeat interval every minutes" },
    CommandInfo { command: Command::EditLast, icon: "image-editor", title: "Edit last capture", keywords: "annotate draw arrow blur redact" },
    CommandInfo { command: Command::PinLast, icon: "pin", title: "Pin last capture to screen", keywords: "float reference always on top" },
    CommandInfo { command: Command::Cmd(Cmd::PinRegion), icon: "pin", title: "Pin region to screen", keywords: "float reference always on top" },
    CommandInfo { command: Command::Cmd(Cmd::PinFile), icon: "pin", title: "Pin image file to screen", keywords: "float reference open picture" },
    CommandInfo { command: Command::Cmd(Cmd::OcrRegion), icon: "text-recognition", title: "OCR", keywords: "text recognition copy read words" },
    CommandInfo { command: Command::Cmd(Cmd::QrScan), icon: "qr-scan", title: "Scan QR code", keywords: "qr barcode read decode" },
    CommandInfo { command: Command::Cmd(Cmd::QrFromClipboard), icon: "qr-code", title: "QR code from clipboard text", keywords: "qr make generate encode" },
    CommandInfo { command: Command::Cmd(Cmd::ScreenColorPicker), icon: "screen-color-picker", title: "Screen color picker", keywords: "colour hex eyedropper pick" },
    CommandInfo { command: Command::Cmd(Cmd::Ruler), icon: "ruler", title: "Ruler", keywords: "measure distance pixels size" },
    CommandInfo { command: Command::Cmd(Cmd::UploadFile), icon: "file-upload", title: "Upload file", keywords: "share link host" },
    CommandInfo { command: Command::Cmd(Cmd::UploadClipboard), icon: "upload-clipboard", title: "Upload from clipboard", keywords: "share link host paste" },
    CommandInfo { command: Command::Cmd(Cmd::OpenImageEditor), icon: "image-editor", title: "Image editor", keywords: "open file annotate" },
    CommandInfo { command: Command::Cmd(Cmd::Dialog(Dialog::History)), icon: "history", title: "History", keywords: "library captures browse list" },
    CommandInfo { command: Command::Cmd(Cmd::Dialog(Dialog::ImageHistory)), icon: "image-history", title: "Image history", keywords: "library captures browse thumbnails" },
    CommandInfo { command: Command::Cmd(Cmd::Dialog(Dialog::HotkeySettings)), icon: "keyboard", title: "Hotkey settings", keywords: "shortcuts keys bindings workflows" },
    CommandInfo { command: Command::Cmd(Cmd::Dialog(Dialog::TaskSettings)), icon: "sliders", title: "Task settings", keywords: "after capture format jpeg naming beautify" },
    CommandInfo { command: Command::Cmd(Cmd::Dialog(Dialog::ApplicationSettings)), icon: "settings", title: "Application settings", keywords: "preferences options theme startup explorer" },
    CommandInfo { command: Command::Cmd(Cmd::Dialog(Dialog::CustomUploaders)), icon: "custom-uploader-settings", title: "Custom uploader settings", keywords: "sxcu destination upload" },
    CommandInfo { command: Command::Cmd(Cmd::Dialog(Dialog::ImportShareX)), icon: "download", title: "Import from ShareX", keywords: "sharex migrate move switch hotkeys settings history uploaders" },
    CommandInfo { command: Command::Cmd(Cmd::ScreenshotsFolder), icon: "screenshots-folder", title: "Screenshots folder", keywords: "files explorer directory open" },
    CommandInfo { command: Command::Cmd(Cmd::OpenMain), icon: "camera", title: "Open main window", keywords: "show window" },
    CommandInfo { command: Command::Cmd(Cmd::Exit), icon: "exit", title: "Exit", keywords: "quit close stop" },
];
#[derive(Clone)]
enum Row {
    Section(&'static str),
    Command(usize),
    /// A user workflow, by index into `Settings::workflows`.
    Workflow(usize),
    Capture(usize),
}

/// One entry in the action panel of the highlighted row.
struct ActionInfo {
    label: &'static str,
    keys: &'static str,
    icon: &'static str,
}

const CAPTURE_ACTIONS: &[ActionInfo] = &[
    ActionInfo { label: "Copy image", keys: "Enter", icon: "clipboard-copy" },
    ActionInfo { label: "Edit", keys: "ctrl+KeyE", icon: "image-editor" },
    ActionInfo { label: "Pin to screen", keys: "ctrl+KeyP", icon: "pin" },
    ActionInfo { label: "Copy text in image", keys: "ctrl+KeyT", icon: "text-recognition" },
    ActionInfo { label: "Show in folder", keys: "ctrl+KeyO", icon: "folder-open" },
    ActionInfo { label: "Remove from history", keys: "ctrl+Delete", icon: "trash" },
];

struct Thumb {
    tex: Option<TextureId>,
    requested: bool,
}

pub struct CommandPalette {
    query: String,
    sent: Option<String>,
    serial: u64,
    captures: Vec<Entry>,
    thumbs: HashMap<i64, Thumb>,
    pending_thumbs: Vec<(i64, Option<Bitmap>)>,
    /// Index into the selectable rows (sections are skipped).
    selected: usize,
    actions_open: bool,
    action_selected: usize,
    focus: bool,
    scroll_to_selected: bool,
    /// Names of the user's workflows, refreshed by the host before each show.
    pub workflows: Vec<String>,
    pub requests: Vec<Request>,
}

fn matches(query: &str, title: &str, keywords: &str) -> bool {
    let hay = format!("{} {}", title.to_lowercase(), keywords);
    query.split_whitespace().all(|word| hay.split_whitespace().any(|h| h.starts_with(&word.to_lowercase())))
}

impl CommandPalette {
    pub fn new() -> Self {
        Self {
            query: String::new(),
            sent: None,
            serial: 0,
            captures: Vec::new(),
            thumbs: HashMap::new(),
            pending_thumbs: Vec::new(),
            selected: 0,
            actions_open: false,
            action_selected: 0,
            focus: true,
            scroll_to_selected: false,
            workflows: Vec::new(),
            requests: Vec::new(),
        }
    }

    /// Clears the query for the next time the palette opens.
    pub fn reset(&mut self) {
        self.query.clear();
        self.selected = 0;
        self.actions_open = false;
        self.focus = true;
        self.sent = None;
    }

    pub fn refresh(&mut self) {
        self.sent = None;
    }

    pub fn set_results(&mut self, serial: u64, entries: Vec<Entry>) {
        if serial == self.serial {
            self.captures = entries;
        }
    }

    pub fn set_thumbnail(&mut self, id: i64, bitmap: Option<Bitmap>) {
        self.pending_thumbs.push((id, bitmap));
    }

    fn rows(&self) -> Vec<Row> {
        let q = self.query.trim();
        let mut rows = Vec::new();
        let commands: Vec<usize> = COMMANDS.iter().enumerate().filter(|(_, c)| q.is_empty() || matches(q, c.title, c.keywords)).map(|(i, _)| i).collect();
        // With a query, captures matter more than commands that happen to match.
        let captures_first = !q.is_empty() && !self.captures.is_empty() && commands.len() > 2;
        let workflows: Vec<usize> = self.workflows.iter().enumerate().filter(|(_, w)| q.is_empty() || matches(q, w, "workflow")).map(|(i, _)| i).collect();
        let push_commands = |rows: &mut Vec<Row>| {
            if !workflows.is_empty() {
                rows.push(Row::Section("Workflows"));
                rows.extend(workflows.iter().map(|i| Row::Workflow(*i)));
            }
            if !commands.is_empty() {
                rows.push(Row::Section("Commands"));
                rows.extend(commands.iter().map(|i| Row::Command(*i)));
            }
        };
        let push_captures = |rows: &mut Vec<Row>| {
            if !self.captures.is_empty() {
                rows.push(Row::Section(if q.is_empty() { "Recent captures" } else { "Captures" }));
                rows.extend((0..self.captures.len()).map(Row::Capture));
            }
        };
        if captures_first {
            push_captures(&mut rows);
            push_commands(&mut rows);
        } else {
            push_commands(&mut rows);
            push_captures(&mut rows);
        }
        rows
    }

    fn sync(&mut self, gpu: &mut Gpu) {
        for (id, bitmap) in self.pending_thumbs.drain(..) {
            let tex = bitmap.as_ref().and_then(|b| gpu.upload(b, false));
            if let Some(old) = self.thumbs.insert(id, Thumb { tex, requested: true }).and_then(|t| t.tex) {
                gpu.free(old);
            }
        }
        let q = self.query.trim().to_string();
        if self.sent.as_ref() != Some(&q) {
            self.serial += 1;
            self.requests.push(Request::Search { query: Query { text: q.clone(), limit: 30, ..Default::default() }, serial: self.serial });
            self.sent = Some(q);
        }
    }

    fn run_capture_action(&mut self, entry: &Entry, n: usize) {
        match n {
            0 => self.requests.push(Request::Open(entry.id, LoadPurpose::Copy)),
            1 => self.requests.push(Request::Open(entry.id, LoadPurpose::Edit)),
            2 => self.requests.push(Request::Open(entry.id, LoadPurpose::Pin)),
            3 => {
                if !entry.text.is_empty() {
                    self.requests.push(Request::CopyText(entry.text.clone()));
                }
            }
            4 => {
                if let Some(p) = &entry.path {
                    self.requests.push(Request::Reveal(p.clone()));
                }
            }
            _ => {
                self.requests.push(Request::Delete(entry.id));
                return;
            }
        }
        self.requests.push(Request::Close);
    }

    pub fn ui(&mut self, ui: &mut egui::Ui, gpu: &mut Gpu, settings: &Settings, dark: bool) {
        let p = Colors::of(dark);
        self.sync(gpu);
        let full = ui.max_rect();
        ui.painter().rect_filled(full, 0.0, p.bg1);
        ui.painter().rect_stroke(full, 0.0, Stroke::new(1.0, p.line_strong), StrokeKind::Inside);

        let rows = self.rows();
        let selectable: Vec<usize> = rows.iter().enumerate().filter(|(_, r)| !matches!(r, Row::Section(_))).map(|(i, _)| i).collect();
        if self.selected >= selectable.len() {
            self.selected = selectable.len().saturating_sub(1);
        }
        let current = selectable.get(self.selected).map(|i| rows[*i].clone());
        let current_capture = match &current {
            Some(Row::Capture(i)) => self.captures.get(*i).cloned(),
            _ => None,
        };

        // ---- keys ----
        let pin = ui.input(|i| i.modifiers.command && i.key_pressed(Key::P));
        let (up, down, enter, escape, toggle_actions, edit, copy_text, reveal, delete, page) = ui.input(|i| {
            let cmd = i.modifiers.command;
            (
                i.key_pressed(Key::ArrowUp),
                i.key_pressed(Key::ArrowDown),
                i.key_pressed(Key::Enter),
                i.key_pressed(Key::Escape),
                cmd && i.key_pressed(Key::K),
                cmd && i.key_pressed(Key::E),
                cmd && i.key_pressed(Key::T),
                cmd && i.key_pressed(Key::O),
                cmd && i.key_pressed(Key::Delete),
                i.key_pressed(Key::PageDown) as i32 - i.key_pressed(Key::PageUp) as i32,
            )
        });
        if self.actions_open {
            let count = CAPTURE_ACTIONS.len();
            if up {
                self.action_selected = (self.action_selected + count - 1) % count;
            }
            if down {
                self.action_selected = (self.action_selected + 1) % count;
            }
            if escape || toggle_actions {
                self.actions_open = false;
            }
            if enter {
                if let Some(e) = &current_capture {
                    let n = self.action_selected;
                    self.run_capture_action(e, n);
                }
                self.actions_open = false;
            }
        } else {
            let before = self.selected;
            if up && self.selected > 0 {
                self.selected -= 1;
            }
            if down && self.selected + 1 < selectable.len() {
                self.selected += 1;
            }
            if page != 0 {
                self.selected = (self.selected as i32 + page * 8).clamp(0, selectable.len().saturating_sub(1) as i32) as usize;
            }
            if self.selected != before {
                self.scroll_to_selected = true;
            }
            if escape {
                // Escape clears the query first; a second press closes.
                if self.query.is_empty() {
                    self.requests.push(Request::Close);
                } else {
                    self.query.clear();
                    self.selected = 0;
                }
            }
            if toggle_actions && current_capture.is_some() {
                self.actions_open = true;
                self.action_selected = 0;
            }
            if let Some(e) = &current_capture {
                let chosen = if enter { Some(0) } else if edit { Some(1) } else if pin { Some(2) } else if copy_text { Some(3) } else if reveal { Some(4) } else if delete { Some(5) } else { None };
                if let Some(n) = chosen {
                    self.run_capture_action(e, n);
                }
            } else if enter {
                match &current {
                    Some(Row::Command(i)) => {
                        self.requests.push(Request::Run(COMMANDS[*i].command.clone()));
                        self.requests.push(Request::Close);
                    }
                    Some(Row::Workflow(i)) => {
                        self.requests.push(Request::Run(Command::Workflow(*i)));
                        self.requests.push(Request::Close);
                    }
                    _ => {}
                }
            }
        }

        // ---- search ----
        let search = ERect::from_min_max(full.min, pos2(full.max.x, full.min.y + SEARCH_H));
        crate::icons::paint(ui.painter(), "search", ERect::from_center_size(pos2(search.min.x + 28.0, search.center().y), vec2(20.0, 20.0)), 16.0, false);
        let field = ERect::from_min_max(pos2(search.min.x + 50.0, search.min.y), pos2(search.max.x - 16.0, search.max.y));
        let id = ui.scope_id().with("palette-search");
        let before = self.query.clone();
        let edit_widget = egui::TextEdit::singleline(&mut self.query)
            .id(id)
            .frame(egui::Frame::NONE)
            .margin(egui::Margin::ZERO)
            .hint_text(egui::RichText::new("Search captures and commands").color(p.faint))
            .text_color(p.text)
            .font(theme::ui(17.0))
            .desired_width(field.width())
            .align(egui::Align2::LEFT_CENTER);
        let resp = ui.put(field, edit_widget);
        // The search box always has the keyboard: arrows and Enter act on the list.
        if self.focus || !resp.has_focus() {
            resp.request_focus();
            self.focus = false;
        }
        // Compare the text itself: the field also reports "changed" for editing keys
        // (such as Ctrl+K) that left the text as it was.
        if self.query != before {
            self.selected = 0;
            self.scroll_to_selected = true;
        }
        ui.painter().hline(full.x_range(), search.max.y, Stroke::new(1.0, p.line));

        // ---- body ----
        let foot = ERect::from_min_max(pos2(full.min.x, full.max.y - FOOT_H), full.max);
        let body = ERect::from_min_max(pos2(full.min.x, search.max.y + 1.0), pos2(full.max.x, foot.min.y));
        let show_detail = current_capture.is_some();
        let list_w = if show_detail { (body.width() * 0.46).round() } else { body.width() };
        let list = ERect::from_min_size(body.min, vec2(list_w, body.height()));
        let detail = ERect::from_min_max(pos2(list.max.x, body.min.y), body.max);

        let mut clicked_row: Option<(usize, bool)> = None;
        let mut child = ui.new_child(egui::UiBuilder::new().max_rect(list.shrink2(vec2(8.0, 0.0))));
        child.set_clip_rect(list);
        egui::ScrollArea::vertical().auto_shrink([false, false]).show(&mut child, |ui| {
            ui.add_space(6.0);
            ui.spacing_mut().item_spacing.y = 0.0;
            let mut sel_index = 0usize;
            for row in &rows {
                match row {
                    Row::Section(title) => {
                        let (r, _) = ui.allocate_exact_size(vec2(ui.available_width(), SECTION_H), Sense::hover());
                        ui.painter().text(pos2(r.min.x + 10.0, r.center().y + 2.0), Align2::LEFT_CENTER, *title, theme::semibold(11.5), p.faint);
                    }
                    Row::Command(i) | Row::Capture(i) | Row::Workflow(i) => {
                        let (r, resp) = ui.allocate_exact_size(vec2(ui.available_width(), ROW_H), Sense::click());
                        let selected = sel_index == self.selected;
                        if selected {
                            ui.painter().rect_filled(r, CornerRadius::same(8), p.bg3);
                            if self.scroll_to_selected {
                                ui.scroll_to_rect(r.expand2(vec2(0.0, SECTION_H)), None);
                            }
                        } else if resp.hovered() {
                            ui.painter().rect_filled(r, CornerRadius::same(8), p.bg2);
                        }
                        let text_x = r.min.x + 46.0;
                        match row {
                            Row::Command(_) => {
                                let c = &COMMANDS[*i];
                                let tile = ERect::from_center_size(pos2(r.min.x + 23.0, r.center().y), vec2(24.0, 24.0));
                                crate::icons::paint(ui.painter(), c.icon, tile, 16.0, false);
                                ui.painter().text(pos2(text_x, r.center().y), Align2::LEFT_CENTER, c.title, theme::ui(13.5), p.text);
                                let keys = match &c.command {
                                    Command::Capture(action) => action.hotkey(settings),
                                    Command::Workflow(i) => Action::Workflow(*i).hotkey(settings),
                                    _ => "",
                                };
                                if !keys.is_empty() && widgets::keycaps_width(ui, keys) < r.width() - 260.0 {
                                    widgets::keycaps(ui, &p, pos2(r.max.x - 10.0, r.center().y), keys);
                                } else if keys.is_empty() {
                                    ui.painter().text(pos2(r.max.x - 12.0, r.center().y), Align2::RIGHT_CENTER, "Command", theme::ui(12.0), p.faint);
                                }
                            }
                            Row::Workflow(_) => {
                                let tile = ERect::from_center_size(pos2(r.min.x + 23.0, r.center().y), vec2(24.0, 24.0));
                                crate::icons::paint(ui.painter(), "workflows", tile, 16.0, false);
                                let name = self.workflows.get(*i).cloned().unwrap_or_default();
                                ui.painter().text(pos2(text_x, r.center().y), Align2::LEFT_CENTER, name, theme::ui(13.5), p.text);
                                let keys = Action::Workflow(*i).hotkey(settings);
                                if !keys.is_empty() && widgets::keycaps_width(ui, keys) < r.width() - 260.0 {
                                    widgets::keycaps(ui, &p, pos2(r.max.x - 10.0, r.center().y), keys);
                                } else {
                                    ui.painter().text(pos2(r.max.x - 12.0, r.center().y), Align2::RIGHT_CENTER, "Workflow", theme::ui(12.0), p.faint);
                                }
                            }
                            Row::Capture(_) => {
                                if let Some(e) = self.captures.get(*i) {
                                    let tile = ERect::from_center_size(pos2(r.min.x + 23.0, r.center().y), vec2(34.0, 24.0));
                                    ui.painter().rect_filled(tile, CornerRadius::same(4), p.bg0);
                                    let state = self.thumbs.entry(e.id).or_insert(Thumb { tex: None, requested: false });
                                    if !state.requested {
                                        state.requested = true;
                                        self.requests.push(Request::Thumbnail(e.id));
                                    }
                                    if let Some(tex) = state.tex {
                                        let (w, h) = (e.width.max(1) as f32, e.height.max(1) as f32);
                                        let s = (tile.width() / w).min(tile.height() / h);
                                        ui.painter().image(tex, ERect::from_center_size(tile.center(), vec2(w * s, h * s)), ERect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0)), Color32::WHITE);
                                    }
                                    let when = crate::mainwin::relative_time(e.created_ms);
                                    let wg = ui.painter().layout_no_wrap(when, theme::ui(12.0), p.faint);
                                    let title_w = r.max.x - 12.0 - wg.size().x - 12.0 - text_x;
                                    let title = if e.title.is_empty() { e.app.trim_end_matches(".exe").to_string() } else { e.title.clone() };
                                    let title = crate::mainwin::truncate(ui.painter(), &title, theme::ui(13.5), title_w);
                                    ui.painter().text(pos2(text_x, r.center().y), Align2::LEFT_CENTER, title, theme::ui(13.5), p.text);
                                    ui.painter().galley(pos2(r.max.x - 12.0 - wg.size().x, r.center().y - wg.size().y / 2.0), wg, p.faint);
                                }
                            }
                            Row::Section(_) => {}
                        }
                        if resp.clicked() {
                            clicked_row = Some((sel_index, false));
                        }
                        if resp.double_clicked() {
                            clicked_row = Some((sel_index, true));
                        }
                        sel_index += 1;
                    }
                }
            }
            ui.add_space(6.0);
            if rows.is_empty() {
                let r = ui.available_rect_before_wrap();
                ui.painter().text(pos2(r.center().x, r.min.y + 70.0), Align2::CENTER_CENTER, "Nothing matches", theme::semibold(14.0), p.text);
                ui.painter().text(pos2(r.center().x, r.min.y + 92.0), Align2::CENTER_CENTER, "Try fewer words, or part of a word.", theme::ui(12.5), p.dim);
            }
        });
        self.scroll_to_selected = false;
        if let Some((index, run)) = clicked_row {
            self.selected = index;
            if run {
                match selectable.get(index).map(|i| rows[*i].clone()) {
                    Some(Row::Command(i)) => {
                        self.requests.push(Request::Run(COMMANDS[i].command.clone()));
                        self.requests.push(Request::Close);
                    }
                    Some(Row::Capture(i)) => {
                        if let Some(e) = self.captures.get(i).cloned() {
                            self.run_capture_action(&e, 0);
                        }
                    }
                    Some(Row::Workflow(i)) => {
                        self.requests.push(Request::Run(Command::Workflow(i)));
                        self.requests.push(Request::Close);
                    }
                    _ => {}
                }
            }
        }

        // ---- detail ----
        if let Some(e) = &current_capture {
            ui.painter().vline(detail.min.x, detail.y_range(), Stroke::new(1.0, p.line));
            let pad = 16.0;
            let preview = ERect::from_min_max(detail.min + vec2(pad, pad), pos2(detail.max.x - pad, detail.min.y + detail.height() * 0.56));
            ui.painter().rect_filled(preview, CornerRadius::same(8), p.bg0);
            if let Some(tex) = self.thumbs.get(&e.id).and_then(|t| t.tex) {
                let inner = preview.shrink(8.0);
                let (w, h) = (e.width.max(1) as f32, e.height.max(1) as f32);
                let s = (inner.width() / w).min(inner.height() / h).min(1.0);
                ui.painter().image(tex, ERect::from_center_size(inner.center(), vec2(w * s, h * s)), ERect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0)), Color32::WHITE);
            }
            let mut y = preview.max.y + 14.0;
            let facts: Vec<(&str, String)> = [
                ("Application", e.app.trim_end_matches(".exe").to_string()),
                ("Size", crate::widgets::dims(e.width, e.height, " × ")),
                ("Captured", crate::mainwin::relative_time(e.created_ms)),
                ("File", e.path.as_deref().and_then(|p| std::path::Path::new(p).file_name()).map(|n| n.to_string_lossy().into_owned()).unwrap_or_else(|| "Not saved".into())),
                ("Text", if e.text.is_empty() { "None found".into() } else { e.text.split_whitespace().take(14).collect::<Vec<_>>().join(" ") }),
            ]
            .into_iter()
            .filter(|(_, v)| !v.is_empty())
            .collect();
            for (label, value) in facts {
                if y + 22.0 > detail.max.y {
                    break;
                }
                ui.painter().text(pos2(detail.min.x + pad, y + 9.0), Align2::LEFT_CENTER, label, theme::ui(12.0), p.faint);
                let value = crate::mainwin::truncate(ui.painter(), &value, theme::ui(12.0), detail.width() - pad * 2.0 - 96.0);
                ui.painter().text(pos2(detail.max.x - pad, y + 9.0), Align2::RIGHT_CENTER, value, theme::ui(12.0), p.text);
                y += 22.0;
                ui.painter().hline((detail.min.x + pad)..=(detail.max.x - pad), y - 2.0, Stroke::new(1.0, p.line));
            }
        }

        // ---- footer ----
        ui.painter().rect_filled(foot, 0.0, p.bg0);
        ui.painter().hline(full.x_range(), foot.min.y, Stroke::new(1.0, p.line));
        ui.painter().text(pos2(foot.min.x + 16.0, foot.center().y), Align2::LEFT_CENTER, "LawyerX", theme::semibold(12.0), p.dim);
        let mut x = foot.max.x - 12.0;
        if current_capture.is_some() {
            x -= widgets::keycaps(ui, &p, pos2(x, foot.center().y), "ctrl+KeyK") + 8.0;
            let g = ui.painter().layout_no_wrap("Actions".into(), theme::ui(12.0), p.dim);
            x -= g.size().x;
            ui.painter().galley(pos2(x, foot.center().y - g.size().y / 2.0), g, p.dim);
            x -= 12.0;
            ui.painter().vline(x, (foot.min.y + 12.0)..=(foot.max.y - 12.0), Stroke::new(1.0, p.line_strong));
            x -= 12.0;
        }
        let primary = match &current {
            Some(Row::Capture(_)) => "Copy image",
            Some(Row::Command(_)) => "Run command",
            Some(Row::Workflow(_)) => "Run workflow",
            _ => "",
        };
        if !primary.is_empty() {
            x -= widgets::keycaps(ui, &p, pos2(x, foot.center().y), "Enter") + 8.0;
            let g = ui.painter().layout_no_wrap(primary.into(), theme::semibold(12.0), p.text);
            x -= g.size().x;
            ui.painter().galley(pos2(x, foot.center().y - g.size().y / 2.0), g, p.text);
        }

        // ---- action panel ----
        if self.actions_open {
            let w = 280.0;
            let h = CAPTURE_ACTIONS.len() as f32 * 36.0 + 12.0;
            let panel = ERect::from_min_size(pos2(full.max.x - w - 12.0, foot.min.y - h - 8.0), vec2(w, h));
            ui.painter().rect_filled(panel.expand(1.0), CornerRadius::same(11), Color32::from_black_alpha(90));
            ui.painter().rect_filled(panel, CornerRadius::same(10), p.bg2);
            ui.painter().rect_stroke(panel, CornerRadius::same(10), Stroke::new(1.0, p.line_strong), StrokeKind::Inside);
            for (n, a) in CAPTURE_ACTIONS.iter().enumerate() {
                let r = ERect::from_min_size(pos2(panel.min.x + 6.0, panel.min.y + 6.0 + n as f32 * 36.0), vec2(w - 12.0, 36.0));
                let resp = ui.interact(r, ui.scope_id().with(("palette-action", n)), Sense::click());
                if n == self.action_selected || resp.hovered() {
                    ui.painter().rect_filled(r, CornerRadius::same(7), p.bg3);
                }
                let ink = if n == CAPTURE_ACTIONS.len() - 1 { p.danger } else { p.text };
                crate::icons::paint(ui.painter(), a.icon, ERect::from_center_size(pos2(r.min.x + 20.0, r.center().y), vec2(20.0, 20.0)), 16.0, false);
                ui.painter().text(pos2(r.min.x + 36.0, r.center().y), Align2::LEFT_CENTER, a.label, theme::ui(13.0), ink);
                widgets::keycaps(ui, &p, pos2(r.max.x - 8.0, r.center().y), a.keys);
                if resp.clicked() {
                    if let Some(e) = &current_capture {
                        self.run_capture_action(e, n);
                    }
                    self.actions_open = false;
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn command_search_matches_word_prefixes_in_title_or_keywords() {
        assert!(matches("reg", "Capture region", "screenshot area"));
        assert!(matches("cap reg", "Capture region", "screenshot area"));
        assert!(matches("snip", "Capture region", "screenshot area select snip"));
        assert!(!matches("window", "Capture region", "screenshot area"));
        assert!(matches("HOT", "Shortcuts", "hotkeys keys"));
    }

    use crate::gfx::{Painter, Surface};
    use lx_core::history::MediaKind;
    use lx_platform::os::Gfx;

    struct Rig {
        painter: Painter,
        surface: Surface,
        ctx: egui::Context,
        palette: CommandPalette,
        settings: Settings,
        time: f64,
    }

    impl Rig {
        fn new() -> Option<Self> {
            let gfx = Gfx::new().ok()?;
            let d = gfx.device(0);
            let painter = Painter::new(&d.device, &d.ctx).ok()?;
            let surface = painter.create_offscreen(WIDTH as u32, HEIGHT as u32).ok()?;
            let ctx = egui::Context::default();
            theme::install(&ctx, &theme::Fonts::load(), true);
            let mut rig = Self { painter, surface, ctx, palette: CommandPalette::new(), settings: Settings::default(), time: 0.0 };
            rig.frame(vec![]);
            Some(rig)
        }

        fn frame(&mut self, events: Vec<egui::Event>) {
            self.time += 1.0 / 60.0;
            let input = egui::RawInput { screen_rect: Some(ERect::from_min_size(pos2(0.0, 0.0), vec2(WIDTH, HEIGHT))), time: Some(self.time), events, focused: true, ..Default::default() };
            let (painter, surface, palette, settings) = (&self.painter, &mut self.surface, &mut self.palette, &self.settings);
            let mut out = self.ctx.run_ui(input, |ui| {
                let mut gpu = Gpu { painter, surface: &mut *surface };
                palette.ui(ui, &mut gpu, settings, true);
            });
            let prims = self.ctx.tessellate(std::mem::take(&mut out.shapes), out.pixels_per_point);
            self.painter.paint(&mut self.surface, [0.0, 0.0, 0.0, 1.0], out.pixels_per_point, &prims, &mut out.textures_delta).unwrap();
        }

        fn key(&mut self, key: Key) {
            let ev = |pressed| egui::Event::Key { key, physical_key: None, pressed, repeat: false, modifiers: egui::Modifiers::NONE };
            self.frame(vec![ev(true)]);
            self.frame(vec![ev(false)]);
        }

        fn typed(&mut self, text: &str) {
            self.frame(vec![egui::Event::Text(text.to_string())]);
            self.frame(vec![]);
        }

        fn save(&mut self, name: &str) {
            self.frame(vec![]);
            if let Some(dir) = std::env::var_os("LAWYERX_TEST_OUT") {
                let bmp = self.painter.read_offscreen(&self.surface).unwrap();
                std::fs::write(std::path::Path::new(&dir).join(name), lx_core::encode::png_bytes(&bmp, lx_core::encode::PngEffort::Fast).unwrap()).unwrap();
            }
        }
    }

    fn entry(id: i64, title: &str, app: &str, text: &str) -> Entry {
        Entry { id, created_ms: 1_800_000_000_000 - id * 90_000, kind: MediaKind::Image, path: Some(format!("C:\\shots\\capture {id}.png")), width: 1280, height: 720, bytes: 100_000, app: app.into(), title: title.into(), text: text.into(), url: None, tags: vec![], pinned: false }
    }

    fn fill(rig: &mut Rig) {
        let serial = rig.palette.serial;
        rig.palette.set_results(serial, vec![entry(1, "Build failed - Visual Studio Code", "Code.exe", "error[E0308]: mismatched types expected u32 found String"), entry(2, "Invoice March.pdf - Edge", "msedge.exe", "Invoice total 1,240.00 due 30 days"), entry(3, "general - Discord", "Discord.exe", "")]);
        let mut thumb = Bitmap::filled(260, 146, [0x33, 0x2B, 0x26, 255]);
        for y in 20..40 {
            for x in 20..200 {
                thumb.set_pixel(x, y, [0x30, 0xC2, 0xF2, 255]);
            }
        }
        for id in 1..=3 {
            rig.palette.set_thumbnail(id, Some(thumb.clone()));
        }
        rig.frame(vec![]);
    }

    #[test]
    fn enter_runs_the_highlighted_command() {
        let Some(mut rig) = Rig::new() else { return };
        rig.palette.requests.clear();
        rig.key(Key::ArrowDown);
        rig.key(Key::Enter);
        assert!(rig.palette.requests.contains(&Request::Run(Command::Capture(Action::ActiveWindow))), "{:?}", rig.palette.requests);
        assert!(rig.palette.requests.contains(&Request::Close));
    }

    #[test]
    fn typing_filters_commands_and_searches_history() {
        let Some(mut rig) = Rig::new() else { return };
        rig.palette.requests.clear();
        rig.typed("applic");
        let searched = rig.palette.requests.iter().any(|r| matches!(r, Request::Search { query, .. } if query.text == "applic"));
        assert!(searched, "typing must query history: {:?}", rig.palette.requests);
        rig.palette.requests.clear();
        rig.key(Key::Enter);
        assert!(rig.palette.requests.contains(&Request::Run(Command::Cmd(Cmd::Dialog(Dialog::ApplicationSettings)))), "{:?}", rig.palette.requests);
    }

    #[test]
    fn capture_rows_copy_on_enter_and_edit_on_ctrl_e() {
        let Some(mut rig) = Rig::new() else { return };
        fill(&mut rig);
        // Move past the commands to the first capture.
        for _ in 0..COMMANDS.len() {
            rig.key(Key::ArrowDown);
        }
        rig.save("palette-capture.png");
        rig.palette.requests.clear();
        rig.key(Key::Enter);
        assert!(rig.palette.requests.contains(&Request::Open(1, LoadPurpose::Copy)), "{:?}", rig.palette.requests);

        rig.palette.requests.clear();
        let ctrl = egui::Modifiers { ctrl: true, command: true, ..Default::default() };
        let e = |pressed| egui::Event::Key { key: Key::E, physical_key: None, pressed, repeat: false, modifiers: ctrl };
        rig.frame(vec![egui::Event::ModifiersChanged(ctrl), e(true)]);
        rig.frame(vec![e(false), egui::Event::ModifiersChanged(egui::Modifiers::NONE)]);
        assert!(rig.palette.requests.contains(&Request::Open(1, LoadPurpose::Edit)), "{:?}", rig.palette.requests);
    }

    #[test]
    fn escape_clears_the_query_before_closing() {
        let Some(mut rig) = Rig::new() else { return };
        rig.typed("abc");
        rig.palette.requests.clear();
        rig.key(Key::Escape);
        assert!(!rig.palette.requests.contains(&Request::Close));
        rig.key(Key::Escape);
        assert!(rig.palette.requests.contains(&Request::Close));
    }

    #[test]
    fn action_panel_opens_with_ctrl_k() {
        let Some(mut rig) = Rig::new() else { return };
        fill(&mut rig);
        for _ in 0..COMMANDS.len() {
            rig.key(Key::ArrowDown);
        }
        let ctrl = egui::Modifiers { ctrl: true, command: true, ..Default::default() };
        let k = |pressed| egui::Event::Key { key: Key::K, physical_key: None, pressed, repeat: false, modifiers: ctrl };
        rig.frame(vec![egui::Event::ModifiersChanged(ctrl), k(true)]);
        rig.frame(vec![k(false), egui::Event::ModifiersChanged(egui::Modifiers::NONE)]);
        assert!(rig.palette.actions_open);
        rig.save("palette-actions.png");
        rig.palette.requests.clear();
        rig.key(Key::ArrowDown);
        rig.key(Key::Enter);
        assert!(rig.palette.requests.contains(&Request::Open(1, LoadPurpose::Edit)), "{:?}", rig.palette.requests);
    }
    #[test]
    fn empty_query_lists_commands_then_recent_captures() {
        let p = CommandPalette::new();
        let rows = p.rows();
        assert!(matches!(rows.first(), Some(Row::Section("Commands"))));
        assert_eq!(rows.iter().filter(|r| matches!(r, Row::Command(_))).count(), COMMANDS.len());
    }
}
