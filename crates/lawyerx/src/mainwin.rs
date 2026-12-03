//! The main window, laid out like ShareX's: the menu on the left, the captures on the right
//! as thumbnails (or a list), and ShareX's task menu on right-click. Settings live in
//! separate dialog windows (see `dialogs.rs`), as in ShareX.

use crate::app::Action;
use crate::commands::{Builder, Cmd, Dialog};
use crate::editor::Gpu;
use crate::icons;
use crate::menus::{self, Entry as MenuEntry, Popup};
use crate::services::LoadPurpose;
use crate::settings::Settings;
use crate::theme::{self, Palette};
use crate::widgets;
use egui::{pos2, vec2, Align2, Color32, CornerRadius, Id, Rect as ERect, Sense, Stroke, StrokeKind, TextureId};
use lx_core::history::{Entry, Query};
use lx_core::Bitmap;
use lx_platform::MonitorInfo;
use std::collections::{HashMap, HashSet};

/// Requests from the main window and the dialogs to the app.
pub enum Request {
    Cmd(Cmd),
    Search { query: Query, serial: u64 },
    Thumbnail(i64),
    Open(i64, LoadPurpose),
    Delete(i64),
    Reveal(String),
    OpenPath(String),
    CopyText(String),
    CopyFiles(Vec<String>),
    SaveSettings,
    Rebind,
    ClearHistory,
    OpenFolder,
    SetAutostart(bool),
    /// Join these captures into one image (vertically if true) and open it in the editor.
    Combine(Vec<i64>, bool),
    /// Choose the screenshots folder (false) or the recordings folder (true).
    PickFolder(bool),
    /// Add or remove Explorer's right-click entries.
    SetExplorerMenu(bool),
    ThemeChanged,
    ImportDestination,
    OpenWindowsKeyboardSettings,
    WorkflowRemoved(usize),
    DragOut(String),
    /// Give this hotkey a shortcut no program has taken.
    FindFreeHotkey(crate::app::Action),
    /// List a ShareX history (its History.db) in LawyerX's.
    ImportShareXHistory(std::path::PathBuf),
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum View {
    Thumbnails,
    List,
}

struct Thumb {
    tex: Option<TextureId>,
    requested: bool,
}

const SIDEBAR_W: f32 = 200.0;
const ROW_H: f32 = 30.0;
const THUMB_W: f32 = 200.0;
const THUMB_H: f32 = 150.0;
const TITLE_H: f32 = 20.0;

pub struct MainWin {
    pub requests: Vec<Request>,
    pub hotkey_errors: HashMap<Action, String>,
    pub print_screen_blocked: bool,
    serial: u64,
    sent: bool,
    entries: Vec<Entry>,
    hidden: HashSet<i64>,
    thumbs: HashMap<i64, Thumb>,
    pending_thumbs: Vec<(i64, Option<Bitmap>)>,
    selected: HashSet<i64>,
    last_clicked: Option<i64>,
    view: View,
    menu: Option<(Popup, MenuKind)>,
    /// Which left-menu item has its dropdown open, by index.
    open_item: Option<usize>,
    loaded: bool,
}

/// Formats a capture time the way a person would say it.
pub fn relative_time(created_ms: i64) -> String {
    let now = chrono::Local::now();
    let Some(then) = chrono::DateTime::from_timestamp_millis(created_ms).map(|t| t.with_timezone(&chrono::Local)) else {
        return String::new();
    };
    let secs = (now - then).num_seconds().max(0);
    match secs {
        0..=59 => "just now".to_string(),
        60..=3599 => format!("{} min ago", secs / 60),
        3600..=86_399 if now.date_naive() == then.date_naive() => format!("{} h ago", secs / 3600),
        _ if (now.date_naive() - then.date_naive()).num_days() == 1 => format!("yesterday {}", then.format("%H:%M")),
        _ if (now.date_naive() - then.date_naive()).num_days() < 7 => then.format("%a %H:%M").to_string(),
        _ => then.format("%-d %b %Y").to_string(),
    }
}

/// Shortens text with an ellipsis to fit `max_width`.
pub fn truncate(painter: &egui::Painter, text: &str, font: egui::FontId, max_width: f32) -> String {
    if painter.layout_no_wrap(text.to_string(), font.clone(), Color32::WHITE).size().x <= max_width {
        return text.to_string();
    }
    let chars: Vec<char> = text.chars().collect();
    let (mut lo, mut hi) = (0, chars.len());
    while lo < hi {
        let mid = (lo + hi).div_ceil(2);
        let candidate: String = chars[..mid].iter().collect::<String>() + "…";
        if painter.layout_no_wrap(candidate, font.clone(), Color32::WHITE).size().x <= max_width {
            lo = mid;
        } else {
            hi = mid - 1;
        }
    }
    chars[..lo].iter().collect::<String>() + "…"
}

fn file_name(path: &str) -> String {
    std::path::Path::new(path).file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default()
}

/// One item of the left menu.
enum Side {
    Drop(&'static str, &'static str),
    Button(&'static str, &'static str, Cmd),
    Sep,
}

fn side_items() -> Vec<Side> {
    vec![
        Side::Drop("camera", "Capture"),
        Side::Drop("upload", "Upload"),
        Side::Drop("workflows", "Workflows"),
        Side::Drop("wrench", "Tools"),
        Side::Sep,
        Side::Drop("after-capture-tasks", "After capture tasks"),
        Side::Drop("after-upload-tasks", "After upload tasks"),
        Side::Drop("destinations", "Destinations"),
        Side::Sep,
        Side::Button("settings", "Application settings...", Cmd::Dialog(Dialog::ApplicationSettings)),
        Side::Button("sliders", "Task settings...", Cmd::Dialog(Dialog::TaskSettings)),
        Side::Button("keyboard", "Hotkey settings...", Cmd::Dialog(Dialog::HotkeySettings)),
        Side::Button("custom-uploader-settings", "Custom uploader settings...", Cmd::Dialog(Dialog::CustomUploaders)),
        Side::Sep,
        Side::Button("screenshots-folder", "Screenshots folder...", Cmd::ScreenshotsFolder),
        Side::Button("history", "History...", Cmd::Dialog(Dialog::History)),
        Side::Button("image-history", "Image history...", Cmd::Dialog(Dialog::ImageHistory)),
        Side::Sep,
        Side::Drop("bug", "Debug"),
        Side::Button("crown", "About...", Cmd::Dialog(Dialog::About)),
    ]
}

impl MainWin {
    pub fn new() -> Self {
        Self {
            requests: Vec::new(),
            hotkey_errors: HashMap::new(),
            print_screen_blocked: false,
            serial: 0,
            sent: false,
            entries: Vec::new(),
            hidden: HashSet::new(),
            thumbs: HashMap::new(),
            pending_thumbs: Vec::new(),
            selected: HashSet::new(),
            last_clicked: None,
            view: View::Thumbnails,
            menu: None,
            open_item: None,
            loaded: false,
        }
    }

    #[cfg(test)]
    pub fn show_list(&mut self) {
        self.view = View::List;
    }

    /// History changed underneath us; ask again on the next frame.
    pub fn refresh(&mut self) {
        self.sent = false;
    }

    pub fn set_results(&mut self, serial: u64, entries: Vec<Entry>) {
        if serial == self.serial {
            self.entries = entries;
            self.loaded = true;
        }
    }

    pub fn set_thumbnail(&mut self, id: i64, bitmap: Option<Bitmap>) {
        self.pending_thumbs.push((id, bitmap));
    }

    fn sync(&mut self, gpu: &mut Gpu) {
        for (id, bitmap) in self.pending_thumbs.drain(..) {
            let tex = bitmap.as_ref().and_then(|b| gpu.upload(b, false));
            if let Some(old) = self.thumbs.insert(id, Thumb { tex, requested: true }).and_then(|t| t.tex) {
                gpu.free(old);
            }
        }
        if !self.sent {
            self.serial += 1;
            self.requests.push(Request::Search { query: Query { limit: 200, ..Default::default() }, serial: self.serial });
            self.sent = true;
        }
    }

    fn visible(&self) -> Vec<&Entry> {
        self.entries.iter().filter(|e| !self.hidden.contains(&e.id)).collect()
    }

    pub fn ui(&mut self, ui: &mut egui::Ui, gpu: &mut Gpu, settings: &Settings, monitors: &[MonitorInfo], dark: bool) {
        let p = Palette::of(dark);
        self.sync(gpu);
        let full = ui.max_rect();
        ui.painter().rect_filled(full, 0.0, p.bg0);
        let side = ERect::from_min_max(full.min, pos2(full.min.x + SIDEBAR_W, full.max.y));
        let content = ERect::from_min_max(pos2(side.max.x + 1.0, full.min.y), full.max);
        self.sidebar(ui, side, settings, monitors, &p);
        // ShareX draws a 1 px border on the toolbar's right edge.
        ui.painter().vline(side.max.x, side.y_range(), Stroke::new(1.0, p.line));
        let visible: Vec<Entry> = self.visible().into_iter().cloned().collect();
        if self.loaded && visible.is_empty() {
            self.empty_state(ui, content, settings, &p);
        } else {
            match self.view {
                View::Thumbnails => self.thumbnails(ui, content, &visible, &p),
                View::List => self.list(ui, content, &visible, &p),
            }
        }
        self.popups(ui, dark);
    }

    // ---- left menu ----

    fn sidebar(&mut self, ui: &mut egui::Ui, side: ERect, s: &Settings, monitors: &[MonitorInfo], p: &Palette) {
        let mut y = side.min.y + 6.0;
        let x0 = side.min.x + 8.0;
        let w = side.width() - 16.0;
        for (i, item) in side_items().into_iter().enumerate() {
            match item {
                Side::Sep => {
                    let sy = (y + 4.0).round();
                    ui.painter().hline((x0 + 2.0)..=(x0 + w - 2.0), sy, Stroke::new(1.0, p.line));
                    ui.painter().hline((x0 + 2.0)..=(x0 + w - 2.0), sy + 1.0, Stroke::new(1.0, if p.dark { Color32::from_rgb(44, 44, 44) } else { Color32::from_rgb(253, 253, 253) }));
                    y += 9.0;
                }
                Side::Drop(icon, label) => {
                    let row = ERect::from_min_size(pos2(x0, y), vec2(w, ROW_H));
                    let resp = ui.interact(row, Id::NULL.with(("side", i)), Sense::click());
                    let open = self.open_item == Some(i);
                    if resp.hovered() || open {
                        ui.painter().rect_filled(row, CornerRadius::ZERO, p.bg2);
                        ui.painter().rect_stroke(row, CornerRadius::ZERO, Stroke::new(1.0, p.line_strong), StrokeKind::Inside);
                    }
                    icons::paint(ui.painter(), icon, ERect::from_min_size(row.min, vec2(28.0, ROW_H)), 16.0, false);
                    ui.painter().text(pos2(row.min.x + 30.0, row.center().y), Align2::LEFT_CENTER, label, theme::ui(13.0), p.text);
                    // WinForms dropdown arrow.
                    let c = pos2(row.max.x - 10.0, row.center().y + 1.0);
                    ui.painter().add(egui::Shape::convex_polygon(vec![c + vec2(-3.5, -2.0), c + vec2(3.5, -2.0), c + vec2(0.0, 2.0)], p.text, Stroke::NONE));
                    if resp.clicked() {
                        let mut b = Builder::default();
                        let entries = match label {
                            "Capture" => {
                                let windows = lx_platform::os::wins::list_windows();
                                b.capture(s, monitors, &windows)
                            }
                            "Upload" => b.upload(),
                            "Workflows" => b.workflows(s),
                            "Tools" => b.tools(s),
                            "After capture tasks" => b.after_capture(s),
                            "After upload tasks" => b.after_upload(s),
                            "Destinations" => b.destinations(s),
                            _ => b.debug(),
                        };
                        self.menu = Some((Popup::new(Id::NULL.with("side-menu"), pos2(row.max.x + 1.0, row.min.y), entries), MenuKind::Commands(b)));
                        self.open_item = Some(i);
                    }
                    y += ROW_H;
                }
                Side::Button(icon, label, cmd) => {
                    let row = ERect::from_min_size(pos2(x0, y), vec2(w, ROW_H));
                    let resp = ui.interact(row, Id::NULL.with(("side", i)), Sense::click());
                    if resp.hovered() {
                        ui.painter().rect_filled(row, CornerRadius::ZERO, p.bg2);
                        ui.painter().rect_stroke(row, CornerRadius::ZERO, Stroke::new(1.0, p.line_strong), StrokeKind::Inside);
                    }
                    icons::paint(ui.painter(), icon, ERect::from_min_size(row.min, vec2(28.0, ROW_H)), 16.0, false);
                    ui.painter().text(pos2(row.min.x + 30.0, row.center().y), Align2::LEFT_CENTER, label, theme::ui(13.0), p.text);
                    if resp.clicked() {
                        self.requests.push(Request::Cmd(cmd));
                    }
                    y += ROW_H;
                }
            }
        }
    }

    // ---- captures ----

    fn select(&mut self, id: i64, ctrl: bool, shift: bool, order: &[i64]) {
        if shift {
            if let (Some(a), Some(b)) = (self.last_clicked.and_then(|l| order.iter().position(|x| *x == l)), order.iter().position(|x| *x == id)) {
                let (lo, hi) = (a.min(b), a.max(b));
                self.selected = order[lo..=hi].iter().copied().collect();
                return;
            }
        }
        if ctrl {
            if !self.selected.remove(&id) {
                self.selected.insert(id);
            }
        } else {
            self.selected.clear();
            self.selected.insert(id);
        }
        self.last_clicked = Some(id);
    }

    fn thumbnails(&mut self, ui: &mut egui::Ui, area: ERect, entries: &[Entry], p: &Palette) {
        let order: Vec<i64> = entries.iter().map(|e| e.id).collect();
        let mut child = ui.new_child(egui::UiBuilder::new().max_rect(area));
        child.set_clip_rect(area);
        let mut clicked_empty = true;
        let mut context: Option<i64> = None;
        egui::ScrollArea::vertical().auto_shrink([false, false]).show(&mut child, |ui| {
            let gap = 6.0;
            let width = ui.available_width() - 12.0;
            let tile = vec2(THUMB_W, THUMB_H + TITLE_H + 2.0);
            let cols = (((width + gap) / (tile.x + gap)).floor() as usize).max(1);
            let rows = entries.len().div_ceil(cols);
            let (rect, bg) = ui.allocate_exact_size(vec2(width + 12.0, rows as f32 * (tile.y + gap) + 16.0), Sense::click());
            let (mods, double) = ui.input(|i| (i.modifiers, i.pointer.button_double_clicked(egui::PointerButton::Primary)));
            for (n, e) in entries.iter().enumerate() {
                let (r, c) = (n / cols, n % cols);
                let tr = ERect::from_min_size(pos2(rect.min.x + 8.0 + c as f32 * (tile.x + gap), rect.min.y + 8.0 + r as f32 * (tile.y + gap)), tile);
                if !tr.intersects(ui.clip_rect()) {
                    continue;
                }
                let resp = ui.interact(tr, Id::NULL.with(("tile", e.id)), Sense::click_and_drag());
                let selected = self.selected.contains(&e.id);
                // Title above the thumbnail, white with a shadow, as ShareX draws it.
                let title = e.path.as_deref().map(file_name).filter(|n| !n.is_empty()).unwrap_or_else(|| e.title.clone());
                let title = truncate(ui.painter(), &title, theme::ui(12.0), tr.width() - 6.0);
                let tp = pos2(tr.center().x, tr.min.y + TITLE_H / 2.0);
                ui.painter().text(tp + vec2(1.0, 1.0), Align2::CENTER_CENTER, &title, theme::ui(12.0), Color32::from_black_alpha(200));
                ui.painter().text(tp, Align2::CENTER_CENTER, &title, theme::ui(12.0), if p.dark { Color32::WHITE } else { p.text });
                let panel = ERect::from_min_size(pos2(tr.min.x, tr.min.y + TITLE_H + 2.0), vec2(THUMB_W, THUMB_H));
                ui.painter().rect_filled(panel, CornerRadius::same(5), if p.dark { Color32::from_rgb(28, 32, 38) } else { p.bg1 });
                let state = self.thumbs.entry(e.id).or_insert(Thumb { tex: None, requested: false });
                if !state.requested {
                    state.requested = true;
                    self.requests.push(Request::Thumbnail(e.id));
                }
                if let Some(tex) = state.tex {
                    let inner = panel.shrink(4.0);
                    let (w, h) = (e.width.max(1) as f32, e.height.max(1) as f32);
                    let s = (inner.width() / w).min(inner.height() / h).min(1.0);
                    ui.painter().image(tex, ERect::from_center_size(inner.center(), vec2(w * s, h * s)), ERect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0)), Color32::WHITE);
                }
                if matches!(e.kind, lx_core::history::MediaKind::Video) && panel.height() > 64.0 {
                    icons::paint(ui.painter(), "play", panel, 32.0, false);
                }
                if selected {
                    ui.painter().rect_stroke(panel, CornerRadius::same(5), Stroke::new(2.0, theme::ACCENT), StrokeKind::Outside);
                } else if resp.hovered() {
                    ui.painter().rect_stroke(panel, CornerRadius::same(5), Stroke::new(1.0, p.line_strong), StrokeKind::Outside);
                }
                if resp.clicked() || resp.secondary_clicked() {
                    clicked_empty = false;
                    if resp.secondary_clicked() && selected {
                        // Right-click on a selected tile keeps the selection.
                    } else {
                        self.select(e.id, mods.ctrl, mods.shift, &order);
                    }
                }
                if resp.secondary_clicked() {
                    context = Some(e.id);
                }
                if resp.hovered() && double {
                    if let Some(path) = &e.path {
                        self.requests.push(Request::OpenPath(path.clone()));
                    }
                }
                if resp.drag_started() {
                    clicked_empty = false;
                    if let Some(path) = &e.path {
                        self.requests.push(Request::DragOut(path.clone()));
                    }
                }
            }
            if bg.clicked() && clicked_empty {
                self.selected.clear();
            }
            if bg.secondary_clicked() && context.is_none() && !self.selected.is_empty() {
                context = self.selected.iter().next().copied();
            }
        });
        if let Some(id) = context {
            self.open_task_menu(ui, id);
        }
        let _ = p;
    }

    fn list(&mut self, ui: &mut egui::Ui, full: ERect, entries: &[Entry], p: &Palette) {
        // As ShareX's list view: a preview of the selected task beside the list, when there is room.
        let preview_w = if full.width() >= 640.0 { (full.width() * 0.32).clamp(220.0, 360.0) } else { 0.0 };
        let area = ERect::from_min_max(full.min, pos2(full.max.x - preview_w, full.max.y));
        if preview_w > 0.0 {
            self.preview(ui, ERect::from_min_max(pos2(area.max.x, full.min.y), full.max), entries, p);
        }
        let order: Vec<i64> = entries.iter().map(|e| e.id).collect();
        // Short columns get the width their contents need; file name and URL share the rest.
        let cols: [(&str, f32); 5] = [("Filename", 0.6), ("Status", -70.0), ("Dimensions", -96.0), ("Captured", -104.0), ("URL", 0.4)];
        let header = ERect::from_min_size(area.min, vec2(area.width(), 24.0));
        ui.painter().rect_filled(header, 0.0, p.bg2);
        ui.painter().hline(header.x_range(), header.max.y, Stroke::new(1.0, p.line));
        let mut x = header.min.x;
        let fixed: f32 = cols.iter().filter(|(_, f)| *f < 0.0).map(|(_, f)| -f).sum();
        let flexible = (area.width() - fixed).max(120.0);
        let widths: Vec<f32> = cols.iter().map(|(_, f)| if *f < 0.0 { -f } else { f * flexible }).collect();
        for ((name, _), w) in cols.iter().zip(&widths) {
            ui.painter().text(pos2(x + 6.0, header.center().y), Align2::LEFT_CENTER, *name, theme::ui(12.5), p.text);
            ui.painter().vline(x + w - 1.0, header.y_range(), Stroke::new(1.0, p.line));
            x += w;
        }
        let body = ERect::from_min_max(pos2(area.min.x, header.max.y + 1.0), area.max);
        let mut child = ui.new_child(egui::UiBuilder::new().max_rect(body));
        child.set_clip_rect(body);
        let mut context = None;
        egui::ScrollArea::vertical().auto_shrink([false, false]).show(&mut child, |ui| {
            let mods = ui.input(|i| i.modifiers);
            for e in entries {
                let (row, resp) = ui.allocate_exact_size(vec2(body.width(), 22.0), Sense::click_and_drag());
                let selected = self.selected.contains(&e.id);
                if selected {
                    ui.painter().rect_filled(row, 0.0, theme::ACCENT.gamma_multiply(0.35));
                } else if resp.hovered() {
                    ui.painter().rect_filled(row, 0.0, p.bg2);
                }
                let values = [
                    e.path.as_deref().map(file_name).unwrap_or_else(|| e.title.clone()),
                    if e.url.is_some() { "Uploaded".into() } else if e.path.is_some() { "Done".into() } else { "Not saved".into() },
                    crate::widgets::dims(e.width, e.height, " × "),
                    relative_time(e.created_ms),
                    e.url.clone().unwrap_or_default(),
                ];
                let mut x = row.min.x;
                for (v, w) in values.iter().zip(&widths) {
                    let t = truncate(ui.painter(), v, theme::ui(12.5), w - 10.0);
                    ui.painter().text(pos2(x + 6.0, row.center().y), Align2::LEFT_CENTER, t, theme::ui(12.5), p.text);
                    x += w;
                }
                if resp.clicked() || (resp.secondary_clicked() && !selected) {
                    self.select(e.id, mods.ctrl, mods.shift, &order);
                }
                if resp.secondary_clicked() {
                    context = Some(e.id);
                }
                if resp.double_clicked() {
                    if let Some(path) = &e.path {
                        self.requests.push(Request::OpenPath(path.clone()));
                    }
                }
                if resp.drag_started() {
                    if let Some(path) = &e.path {
                        self.requests.push(Request::DragOut(path.clone()));
                    }
                }
            }
        });
        if let Some(id) = context {
            self.open_task_menu(ui, id);
        }
    }

    /// The selected capture (or the newest), large, with its details.
    fn preview(&mut self, ui: &mut egui::Ui, pane: ERect, entries: &[Entry], p: &Palette) {
        ui.painter().rect_filled(pane, 0.0, p.bg1);
        ui.painter().vline(pane.min.x, pane.y_range(), Stroke::new(1.0, p.line));
        let Some(e) = self.last_clicked.and_then(|id| entries.iter().find(|e| e.id == id)).or(entries.first()) else { return };
        let state = self.thumbs.entry(e.id).or_insert(Thumb { tex: None, requested: false });
        if !state.requested {
            state.requested = true;
            self.requests.push(Request::Thumbnail(e.id));
        }
        let pad = 12.0;
        let img_area = ERect::from_min_size(pane.min + vec2(pad, pad), vec2(pane.width() - 2.0 * pad, (pane.width() - 2.0 * pad) * 0.75));
        ui.painter().rect_filled(img_area, CornerRadius::same(3), Color32::from_rgb(28, 32, 38));
        if let Some(tex) = state.tex {
            let (w, h) = (e.width.max(1) as f32, e.height.max(1) as f32);
            let s = (img_area.width() / w).min(img_area.height() / h);
            ui.painter().image(tex, ERect::from_center_size(img_area.center(), vec2(w * s, h * s)), ERect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0)), Color32::WHITE);
        }
        let name = e.path.as_deref().map(file_name).unwrap_or_else(|| e.title.clone());
        let mut y = img_area.max.y + 12.0;
        let width = pane.width() - 2.0 * pad;
        let mut line = |ui: &egui::Ui, text: &str, font: egui::FontId, color: Color32| {
            let t = truncate(ui.painter(), text, font.clone(), width);
            ui.painter().text(pos2(pane.min.x + pad, y), Align2::LEFT_TOP, t, font, color);
            y += 20.0;
        };
        line(ui, &name, theme::semibold(13.5), p.text);
        let size = crate::widgets::dims(e.width, e.height, " × ");
            line(ui, &if size.is_empty() { relative_time(e.created_ms) } else { format!("{size}   ·   {}", relative_time(e.created_ms)) }, theme::ui(12.5), p.dim);
        if !e.title.is_empty() {
            line(ui, &e.title, theme::ui(12.5), p.dim);
        }
        if let Some(path) = &e.path {
            line(ui, path, theme::ui(12.0), p.faint);
        }
        if let Some(url) = &e.url {
            line(ui, url, theme::ui(12.5), p.accent_ink);
        }
    }

    /// ShareX's empty state: the configured hotkeys, so you know what to press.
    fn empty_state(&mut self, ui: &mut egui::Ui, area: ERect, s: &Settings, p: &Palette) {
        let rows: Vec<(Action, &str)> = vec![
            (Action::Region, "Capture region"),
            (Action::Fullscreen, "Capture entire screen"),
            (Action::ActiveWindow, "Capture active window"),
            (Action::Record, "Start/Stop screen recording"),
            (Action::RecordGif, "Start/Stop screen recording (GIF)"),
            (Action::Palette, "Open command palette"),
        ];
        let rows: Vec<(Action, &str)> = rows.into_iter().filter(|(a, _)| !a.hotkey(s).is_empty()).collect();
        let row_h = 34.0;
        let table_w = 560.0f32.min(area.width() - 40.0);
        let table_h = rows.len() as f32 * row_h;
        let hint_h = 40.0;
        let warn_h = if self.print_screen_blocked && s.hotkeys.region.eq_ignore_ascii_case("PrintScreen") { 64.0 } else { 0.0 };
        let top = area.center().y - (table_h + hint_h + warn_h) / 2.0;
        ui.painter().text(pos2(area.center().x, top + 14.0), Align2::CENTER_CENTER, "Use a hotkey to capture or upload. Your results will appear here as thumbnails.", theme::ui(13.0), p.dim);
        let mut y = top + hint_h;
        let x0 = area.center().x - table_w / 2.0;
        for (action, desc) in rows {
            let keys = action.hotkey(s);
            let row = ERect::from_min_size(pos2(x0, y), vec2(table_w, row_h));
            ui.painter().hline(row.x_range(), row.max.y, Stroke::new(1.0, p.line));
            let ok = !self.hotkey_errors.contains_key(&action);
            icons::paint(ui.painter(), if ok { "circle-check" } else { "circle-x" }, ERect::from_min_size(row.min, vec2(30.0, row_h)), 16.0, false);
            let pretty = widgets::pretty_keys(keys).join(" + ");
            ui.painter().text(pos2(row.min.x + 150.0, row.center().y), Align2::CENTER_CENTER, pretty, theme::ui(16.0), p.text);
            ui.painter().text(pos2(row.min.x + 280.0, row.center().y), Align2::LEFT_CENTER, desc, theme::ui(16.0), if ok { p.text } else { p.danger });
            y += row_h;
        }
        if warn_h > 0.0 {
            let warn = ERect::from_min_size(pos2(x0, y + 14.0), vec2(table_w, warn_h - 14.0));
            ui.painter().rect_filled(warn, CornerRadius::same(3), if p.dark { Color32::from_rgb(58, 48, 26) } else { Color32::from_rgb(255, 244, 206) });
            ui.painter().text(pos2(warn.min.x + 12.0, warn.min.y + 14.0), Align2::LEFT_CENTER, "Windows is using the Print Screen key for Snipping Tool.", theme::ui(13.0), p.text);
            let link = ui.interact(ERect::from_min_size(pos2(warn.min.x + 12.0, warn.min.y + 26.0), vec2(320.0, 18.0)), Id::NULL.with("ps-link"), Sense::click());
            ui.painter().text(pos2(warn.min.x + 12.0, warn.min.y + 34.0), Align2::LEFT_CENTER, "Open the Windows setting to give it to LawyerX", theme::ui(13.0), p.accent_ink);
            if link.clicked() {
                self.requests.push(Request::OpenWindowsKeyboardSettings);
            }
        }
    }

    // ---- menus ----

    /// ShareX's task right-click menu, for the selected captures.
    fn open_task_menu(&mut self, ui: &egui::Ui, id: i64) {
        let Some(e) = self.entries.iter().find(|e| e.id == id).cloned() else { return };
        let at = ui.input(|i| i.pointer.interact_pos()).unwrap_or(pos2(0.0, 0.0));
        let mut b = TaskMenu::default();
        let act = |a: TaskAction, b: &mut TaskMenu| -> u32 {
            b.0.push(a);
            (b.0.len() - 1) as u32
        };
        let path = e.path.clone().unwrap_or_default();
        let has_file = e.path.is_some();
        let mut open = Vec::new();
        if let Some(url) = &e.url {
            open.push(MenuEntry::plain("URL", act(TaskAction::OpenUrl(url.clone()), &mut b)));
            open.push(MenuEntry::Sep);
        }
        open.push(MenuEntry::plain("File", act(TaskAction::OpenFile(path.clone()), &mut b)).enabled(has_file));
        open.push(MenuEntry::plain("Folder", act(TaskAction::Reveal(path.clone()), &mut b)).enabled(has_file));
        let mut copy = Vec::new();
        if let Some(url) = &e.url {
            copy.push(MenuEntry::plain("URL", act(TaskAction::CopyText(url.clone()), &mut b)));
            copy.push(MenuEntry::plain("Markdown image", act(TaskAction::CopyText(format!("![]({url})")), &mut b)));
            copy.push(MenuEntry::plain("HTML image", act(TaskAction::CopyText(format!("<img src=\"{url}\"/>")), &mut b)));
            copy.push(MenuEntry::Sep);
        }
        copy.push(MenuEntry::plain("File", act(TaskAction::CopyFile, &mut b)).enabled(has_file));
        copy.push(MenuEntry::plain("Image", act(TaskAction::CopyImage(e.id), &mut b)).enabled(has_file));
        copy.push(MenuEntry::plain("Image dimensions", act(TaskAction::CopyText(format!("{} x {}", e.width, e.height)), &mut b)));
        copy.push(MenuEntry::plain("Text", act(TaskAction::CopyText(e.text.clone()), &mut b)).enabled(!e.text.is_empty()));
        copy.push(MenuEntry::Sep);
        copy.push(MenuEntry::plain("File path", act(TaskAction::CopyText(path.clone()), &mut b)).enabled(has_file));
        let name = file_name(&path);
        let stem = std::path::Path::new(&name).file_stem().map(|s| s.to_string_lossy().into_owned()).unwrap_or_default();
        copy.push(MenuEntry::plain("File name", act(TaskAction::CopyText(stem), &mut b)).enabled(has_file));
        copy.push(MenuEntry::plain("File name with extension", act(TaskAction::CopyText(name), &mut b)).enabled(has_file));
        let folder = std::path::Path::new(&path).parent().map(|p| p.display().to_string()).unwrap_or_default();
        copy.push(MenuEntry::plain("Folder", act(TaskAction::CopyText(folder), &mut b)).enabled(has_file));
        let is_image = matches!(e.kind, lx_core::history::MediaKind::Image);
        // Image combiner: with two or more images selected.
        let combinable = self.entries.iter().filter(|x| self.selected.contains(&x.id) && x.path.is_some() && matches!(x.kind, lx_core::history::MediaKind::Image)).count() >= 2;
        let combine = vec![
            MenuEntry::item("arrow-down", "Vertically", act(TaskAction::Combine(true), &mut b)),
            MenuEntry::item("arrow-right", "Horizontally", act(TaskAction::Combine(false), &mut b)),
        ];
        let mut entries = vec![
            MenuEntry::sub("folder-open", "Open", open),
            MenuEntry::sub("copy", "Copy", copy),
            MenuEntry::Item { icon: Some("image-editor"), label: "Edit image...".into(), shortcut: String::new(), checked: None, enabled: is_image && has_file, action: act(TaskAction::Edit(e.id), &mut b) },
            MenuEntry::Item { icon: Some("pin"), label: "Pin to screen".into(), shortcut: String::new(), checked: None, enabled: is_image && has_file, action: act(TaskAction::Pin(e.id), &mut b) },
            MenuEntry::Item { icon: Some("text-recognition"), label: "OCR image...".into(), shortcut: String::new(), checked: None, enabled: !e.text.is_empty(), action: act(TaskAction::CopyText(e.text.clone()), &mut b) },
            MenuEntry::Sep,
            MenuEntry::item("remove", "Remove task from list", act(TaskAction::Hide, &mut b)),
            MenuEntry::Item { icon: Some("trash"), label: "Delete from history".into(), shortcut: String::new(), checked: None, enabled: true, action: act(TaskAction::Delete, &mut b) },
            MenuEntry::item("clear-list", "Clear task list", act(TaskAction::ClearList, &mut b)),
            MenuEntry::Sep,
            MenuEntry::plain(if self.view == View::Thumbnails { "Switch to list view" } else { "Switch to thumbnail view" }, act(TaskAction::SwitchView, &mut b)),
        ];
        if combinable {
            entries.insert(5, MenuEntry::sub("image-comparer", "Combine images", combine));
        }
        self.menu = Some((Popup::new(Id::NULL.with("task-menu"), at, entries), MenuKind::Task(b.0)));
        self.open_item = None;
    }

    fn popups(&mut self, ui: &mut egui::Ui, dark: bool) {
        let Some((popup, _)) = self.menu.as_mut() else { return };
        match menus::show(ui.ctx(), popup, dark) {
            menus::Outcome::Open => {}
            menus::Outcome::Dismissed => {
                self.menu = None;
                self.open_item = None;
            }
            menus::Outcome::Chose(a) => {
                let (_, kind) = self.menu.take().unwrap();
                self.open_item = None;
                match kind {
                    MenuKind::Commands(b) => {
                        if let Some(cmd) = b.get(a) {
                            self.requests.push(Request::Cmd(cmd));
                        }
                    }
                    MenuKind::Task(actions) => {
                        if let Some(t) = actions.get(a as usize).cloned() {
                            self.run_task_action(t);
                        }
                    }
                }
            }
        }
    }

    fn run_task_action(&mut self, a: TaskAction) {
        let selected: Vec<i64> = self.selected.iter().copied().collect();
        let paths: Vec<String> = self.entries.iter().filter(|e| self.selected.contains(&e.id)).filter_map(|e| e.path.clone()).collect();
        match a {
            TaskAction::OpenUrl(u) | TaskAction::OpenFile(u) => self.requests.push(Request::OpenPath(u)),
            TaskAction::Reveal(p) => self.requests.push(Request::Reveal(p)),
            TaskAction::CopyText(t) => self.requests.push(Request::CopyText(t)),
            TaskAction::CopyFile => self.requests.push(Request::CopyFiles(paths)),
            TaskAction::CopyImage(id) => self.requests.push(Request::Open(id, LoadPurpose::Copy)),
            TaskAction::Edit(id) => self.requests.push(Request::Open(id, LoadPurpose::Edit)),
            TaskAction::Pin(id) => self.requests.push(Request::Open(id, LoadPurpose::Pin)),
            TaskAction::Hide => {
                self.hidden.extend(selected.iter().copied());
                self.selected.clear();
            }
            TaskAction::Delete => {
                for id in selected {
                    self.requests.push(Request::Delete(id));
                }
                self.selected.clear();
            }
            TaskAction::ClearList => {
                self.hidden.extend(self.entries.iter().map(|e| e.id));
                self.selected.clear();
            }
            TaskAction::SwitchView => self.view = if self.view == View::Thumbnails { View::List } else { View::Thumbnails },
            TaskAction::Combine(vertical) => {
                // In the order shown (newest first, as in the list).
                let ids: Vec<i64> = self.entries.iter().filter(|e| self.selected.contains(&e.id)).map(|e| e.id).collect();
                self.requests.push(Request::Combine(ids, vertical));
            }
        }
    }
}

enum MenuKind {
    Commands(Builder),
    Task(Vec<TaskAction>),
}

#[derive(Default)]
struct TaskMenu(Vec<TaskAction>);

#[derive(Clone, Debug)]
enum TaskAction {
    OpenUrl(String),
    OpenFile(String),
    Reveal(String),
    CopyText(String),
    CopyFile,
    CopyImage(i64),
    Edit(i64),
    Pin(i64),
    Hide,
    Delete,
    ClearList,
    SwitchView,
    /// Image combiner: the selected images, vertically (true) or side by side.
    Combine(bool),
}
