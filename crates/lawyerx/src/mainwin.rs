//! The main window: capture launcher, searchable history, settings.
//!
//! It is optional. LawyerX works entirely from hotkeys and the tray; this window is
//! where you go to find an old capture or change how things behave.

use crate::app::Action;
use crate::editor::Gpu;
use crate::services::LoadPurpose;
use crate::settings::{CaptureKind, Settings, ThemePref, Workflow};
use crate::theme::{self, Palette};
use crate::widgets::{self, ButtonKind};
use egui::{pos2, vec2, Align2, Color32, CornerRadius, Rect as ERect, Sense, Stroke, StrokeKind, TextureId};
use lucide_icons::Icon;
use lx_core::history::{Entry, Query};
use lx_core::Bitmap;
use std::collections::HashMap;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Page {
    History,
    /// What happens to every capture, as a checklist (ShareX's "After capture tasks").
    AfterCapture,
    /// Named captures with their own shortcut and steps.
    Workflows,
    /// Upload targets (ShareX's "Destinations").
    Destinations,
    Shortcuts,
    Settings,
}

pub enum Request {
    Search { query: Query, serial: u64 },
    Thumbnail(i64),
    Open(i64, LoadPurpose),
    Delete(i64),
    Reveal(String),
    /// Settings changed and should be written to disk.
    SaveSettings,
    /// Hotkeys changed and must be registered again.
    Rebind,
    Capture(Action),
    ClearHistory,
    OpenFolder,
    SetAutostart(bool),
    ThemeChanged,
    /// Ask the user for a ShareX uploader file and add it.
    ImportDestination,
    OpenWindowsKeyboardSettings,
    /// A workflow was deleted; anything referring to it by index must follow.
    WorkflowRemoved(usize),
    DismissWelcome,
}

struct Thumb {
    tex: Option<TextureId>,
    requested: bool,
}

const PAGE_SIZE: u32 = 60;

pub struct MainWin {
    pub page: Page,
    query: String,
    sent_query: Option<(String, Option<String>, u32)>,
    serial: u64,
    limit: u32,
    app_filter: Option<String>,
    entries: Vec<Entry>,
    total: u64,
    apps: Vec<(String, u64)>,
    loaded_once: bool,
    thumbs: HashMap<i64, Thumb>,
    pending_thumbs: Vec<(i64, Option<Bitmap>)>,
    selected: Option<i64>,
    focus_search: bool,
    /// The hotkey currently being re-recorded, if any.
    pub recording: Option<Action>,
    pub hotkey_errors: HashMap<Action, String>,
    pub autostart: bool,
    pub notice: Option<String>,
    /// First run: show the welcome panel at the top of History.
    pub welcome: bool,
    /// Windows owns the Print Screen key, so the default shortcut cannot work yet.
    pub print_screen_blocked: bool,
    confirm_clear: bool,
    pub requests: Vec<Request>,
}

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

impl MainWin {
    pub fn new(page: Page) -> Self {
        Self {
            page,
            query: String::new(),
            sent_query: None,
            serial: 0,
            limit: PAGE_SIZE,
            app_filter: None,
            entries: Vec::new(),
            total: 0,
            apps: Vec::new(),
            loaded_once: false,
            thumbs: HashMap::new(),
            pending_thumbs: Vec::new(),
            selected: None,
            focus_search: true,
            recording: None,
            hotkey_errors: HashMap::new(),
            autostart: false,
            notice: None,
            welcome: false,
            print_screen_blocked: false,
            confirm_clear: false,
            requests: Vec::new(),
        }
    }

    /// Forces the next frame to query again (history changed underneath us).
    pub fn refresh(&mut self) {
        self.sent_query = None;
    }

    pub fn set_results(&mut self, serial: u64, entries: Vec<Entry>, total: u64, apps: Vec<(String, u64)>) {
        // Results can arrive out of order while typing; only the newest matter.
        if serial != self.serial {
            return;
        }
        self.entries = entries;
        self.total = total;
        self.apps = apps;
        self.loaded_once = true;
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
        // Keep GPU memory bounded: drop thumbnails that are no longer listed.
        if self.thumbs.len() > 600 {
            let live: std::collections::HashSet<i64> = self.entries.iter().map(|e| e.id).collect();
            let stale: Vec<i64> = self.thumbs.keys().copied().filter(|id| !live.contains(id)).collect();
            for id in stale {
                if let Some(tex) = self.thumbs.remove(&id).and_then(|t| t.tex) {
                    gpu.free(tex);
                }
            }
        }
        let wanted = (self.query.trim().to_string(), self.app_filter.clone(), self.limit);
        if self.sent_query.as_ref() != Some(&wanted) {
            self.serial += 1;
            self.requests.push(Request::Search {
                query: Query { text: wanted.0.clone(), app: wanted.1.clone(), limit: wanted.2, ..Default::default() },
                serial: self.serial,
            });
            self.sent_query = Some(wanted);
        }
    }

    pub fn ui(&mut self, ui: &mut egui::Ui, gpu: &mut Gpu, settings: &mut Settings, dark: bool) {
        let p = Palette::of(dark);
        self.sync(gpu);
        let full = ui.max_rect();
        ui.painter().rect_filled(full, 0.0, p.bg0);
        let side_w = 208.0;
        let side = ERect::from_min_max(full.min, pos2(full.min.x + side_w, full.max.y));
        let content = ERect::from_min_max(pos2(side.max.x, full.min.y), full.max);
        ui.painter().rect_filled(side, 0.0, p.bg1);
        ui.painter().vline(side.max.x, side.y_range(), Stroke::new(1.0, p.line));
        self.sidebar(ui, side, settings, &p);
        let mut child = ui.new_child(egui::UiBuilder::new().max_rect(content.shrink2(vec2(24.0, 0.0))));
        child.set_clip_rect(content);
        match self.page {
            Page::History => self.history(&mut child, &p, settings),
            Page::Workflows => self.workflows(&mut child, settings, &p),
            Page::AfterCapture | Page::Destinations | Page::Shortcuts | Page::Settings => self.settings(&mut child, settings, &p),
        }
    }

    fn sidebar(&mut self, ui: &mut egui::Ui, side: ERect, settings: &Settings, p: &Palette) {
        let x0 = side.min.x + 14.0;
        let mut y = side.min.y + 18.0;
        // The mark, drawn as vectors so it is crisp at any scale.
        let tile = ERect::from_min_size(pos2(x0, y), vec2(26.0, 26.0));
        ui.painter().rect_filled(tile, CornerRadius::same(6), if p.dark { p.bg3 } else { Color32::from_rgb(0x16, 0x18, 0x1B) });
        let u = |fx: f32, fy: f32| pos2(tile.min.x + fx * 26.0, tile.min.y + fy * 26.0);
        ui.painter().rect_filled(ERect::from_min_max(u(0.24, 0.22), u(0.38, 0.76)), 0.0, theme::ACCENT);
        ui.painter().rect_filled(ERect::from_min_max(u(0.24, 0.62), u(0.70, 0.76)), 0.0, theme::ACCENT);
        ui.painter().rect_filled(ERect::from_min_max(u(0.52, 0.24), u(0.76, 0.32)), 0.0, Color32::from_rgb(0xEC, 0xED, 0xEE));
        ui.painter().rect_filled(ERect::from_min_max(u(0.68, 0.24), u(0.76, 0.48)), 0.0, Color32::from_rgb(0xEC, 0xED, 0xEE));
        ui.painter().text(pos2(tile.max.x + 10.0, tile.center().y), Align2::LEFT_CENTER, "LawyerX", theme::semibold(15.0), p.text);
        y += 46.0;

        let captures: [(Action, Icon, &str, &str); 5] = [
            (Action::Region, Icon::SquareDashed, "Region", settings.hotkeys.region.as_str()),
            (Action::ActiveWindow, Icon::AppWindow, "Window", settings.hotkeys.window.as_str()),
            (Action::Fullscreen, Icon::Monitor, "All screens", settings.hotkeys.fullscreen.as_str()),
            (Action::Record, Icon::Video, "Record", settings.hotkeys.record.as_str()),
            (Action::RecordGif, Icon::Film, "GIF", settings.hotkeys.record_gif.as_str()),
        ];
        ui.painter().text(pos2(x0, y), Align2::LEFT_CENTER, "CAPTURE", theme::semibold(10.5), p.faint);
        y += 14.0;
        for (action, icon, label, keys) in captures {
            let row = ERect::from_min_size(pos2(side.min.x + 8.0, y), vec2(side.width() - 16.0, 32.0));
            let resp = ui.interact(row, ui.scope_id().with(("cap", label)), Sense::click());
            if resp.hovered() {
                ui.painter().rect_filled(row, CornerRadius::same(theme::RADIUS), p.bg2);
            }
            ui.painter().text(pos2(row.min.x + 8.0, row.center().y), Align2::LEFT_CENTER, theme::icon(icon), theme::ui(15.0), p.dim);
            ui.painter().text(pos2(row.min.x + 32.0, row.center().y), Align2::LEFT_CENTER, label, theme::ui(13.0), p.text);
            // Show the shortcut only when it fits beside the label.
            let label_end = row.min.x + 32.0 + ui.painter().layout_no_wrap(label.to_string(), theme::ui(13.0), p.text).size().x;
            if !keys.is_empty() && !self.hotkey_errors.contains_key(&action) && widgets::keycaps_width(ui, keys) + 14.0 <= row.max.x - 6.0 - label_end {
                widgets::keycaps(ui, p, pos2(row.max.x - 6.0, row.center().y), keys);
            }
            if resp.clicked() {
                self.requests.push(Request::Capture(action));
            }
            y += 34.0;
        }
        y += 10.0;
        ui.painter().hline((side.min.x + 14.0)..=(side.max.x - 14.0), y, Stroke::new(1.0, p.line));
        y += 12.0;

        let nav = [(Page::History, Icon::History, "History"), (Page::AfterCapture, Icon::ListChecks, "After capture"), (Page::Workflows, Icon::Zap, "Workflows"), (Page::Destinations, Icon::Upload, "Destinations"), (Page::Shortcuts, Icon::Keyboard, "Shortcuts"), (Page::Settings, Icon::Settings, "Settings")];
        for (page, icon, label) in nav {
            let row = ERect::from_min_size(pos2(side.min.x + 8.0, y), vec2(side.width() - 16.0, 32.0));
            let resp = ui.interact(row, ui.scope_id().with(("nav", label)), Sense::click());
            let on = self.page == page;
            if on {
                ui.painter().rect_filled(row, CornerRadius::same(theme::RADIUS), p.bg3);
                ui.painter().rect_filled(ERect::from_min_size(pos2(row.min.x, row.min.y + 8.0), vec2(2.5, 16.0)), CornerRadius::same(2), p.accent_ink);
            } else if resp.hovered() {
                ui.painter().rect_filled(row, CornerRadius::same(theme::RADIUS), p.bg2);
            }
            ui.painter().text(pos2(row.min.x + 8.0, row.center().y), Align2::LEFT_CENTER, theme::icon(icon), theme::ui(15.0), if on { p.text } else { p.dim });
            ui.painter().text(pos2(row.min.x + 32.0, row.center().y), Align2::LEFT_CENTER, label, theme::ui(13.0), if on { p.text } else { p.dim });
            if resp.clicked() {
                self.page = page;
                self.recording = None;
                if page == Page::History {
                    self.focus_search = true;
                }
            }
            y += 34.0;
        }
        ui.painter().text(pos2(x0, side.max.y - 16.0), Align2::LEFT_CENTER, format!("Version {}", env!("CARGO_PKG_VERSION")), theme::ui(11.0), p.faint);
    }

    /// Shown once, on first run: what the keys are, and whether they will work.
    fn welcome_panel(&mut self, ui: &mut egui::Ui, p: &Palette, s: &Settings) {
        let width = ui.available_width();
        let rows: [(Action, &str); 4] = [(Action::Region, "Capture a region or window"), (Action::Record, "Record the screen"), (Action::Palette, "Search captures and commands"), (Action::Fullscreen, "Capture every screen")];
        let blocked = self.print_screen_blocked && s.hotkeys.region.eq_ignore_ascii_case("PrintScreen");
        let height = 64.0 + rows.len() as f32 * 30.0 + if blocked { 82.0 } else { 0.0 } + 52.0;
        let (rect, _) = ui.allocate_exact_size(vec2(width, height), Sense::hover());
        ui.painter().rect_filled(rect, CornerRadius::same(10), p.bg1);
        ui.painter().rect_stroke(rect, CornerRadius::same(10), Stroke::new(1.0, p.line), StrokeKind::Inside);
        let x = rect.min.x + 20.0;
        let mut y = rect.min.y + 26.0;
        ui.painter().text(pos2(x, y), Align2::LEFT_CENTER, "LawyerX is ready", theme::semibold(16.0), p.text);
        y += 22.0;
        ui.painter().text(pos2(x, y), Align2::LEFT_CENTER, "It waits in the tray. These keys work from anywhere:", theme::ui(12.5), p.dim);
        y += 26.0;
        for (action, label) in rows {
            let keys = action.hotkey(s);
            ui.painter().text(pos2(x, y), Align2::LEFT_CENTER, label, theme::ui(13.0), p.text);
            if keys.is_empty() {
                ui.painter().text(pos2(rect.max.x - 20.0, y), Align2::RIGHT_CENTER, "Not set", theme::ui(12.0), p.faint);
            } else {
                widgets::keycaps(ui, p, pos2(rect.max.x - 20.0, y), keys);
            }
            y += 30.0;
        }
        if blocked {
            y += 4.0;
            let warn = ERect::from_min_size(pos2(x, y), vec2(rect.width() - 40.0, 66.0));
            ui.painter().rect_filled(warn, CornerRadius::same(8), p.accent.gamma_multiply(if p.dark { 0.12 } else { 0.22 }));
            ui.painter().text(pos2(warn.min.x + 14.0, warn.min.y + 18.0), Align2::LEFT_CENTER, "Windows is using the Print Screen key for Snipping Tool", theme::semibold(12.5), p.text);
            ui.painter().text(pos2(warn.min.x + 14.0, warn.min.y + 38.0), Align2::LEFT_CENTER, "Turn off “Use the Print screen key to open screen capture” to give it to LawyerX.", theme::ui(12.0), p.dim);
            let mut child = ui.new_child(egui::UiBuilder::new().max_rect(ERect::from_min_max(pos2(warn.max.x - 240.0, warn.min.y), pos2(warn.max.x - 10.0, warn.max.y))).layout(egui::Layout::right_to_left(egui::Align::Center)));
            if widgets::button(&mut child, p, ButtonKind::Quiet, Some(Icon::ExternalLink), "Open Windows setting").clicked() {
                self.requests.push(Request::OpenWindowsKeyboardSettings);
            }
            y += 82.0;
        }
        let mut child = ui.new_child(egui::UiBuilder::new().max_rect(ERect::from_min_max(pos2(x, y + 4.0), pos2(rect.max.x - 20.0, rect.max.y - 14.0))).layout(egui::Layout::left_to_right(egui::Align::Center)));
        if widgets::button(&mut child, p, ButtonKind::Primary, None, "Got it").clicked() {
            self.welcome = false;
            self.requests.push(Request::DismissWelcome);
        }
        if widgets::button(&mut child, p, ButtonKind::Quiet, Some(Icon::Keyboard), "Change shortcuts").clicked() {
            self.page = Page::Shortcuts;
        }
    }

    // ---- history ----
    fn history(&mut self, ui: &mut egui::Ui, p: &Palette, s: &Settings) {
        ui.add_space(20.0);
        if self.welcome {
            self.welcome_panel(ui, p, s);
            ui.add_space(16.0);
        }
        let width = ui.available_width();
        ui.horizontal(|ui| {
            let count = if self.loaded_once {
                match self.total {
                    1 => "1 capture".to_string(),
                    n => format!("{n} captures"),
                }
            } else {
                String::new()
            };
            let cg = ui.painter().layout_no_wrap(count.clone(), theme::ui(12.0), p.dim);
            let field_w = (width - cg.size().x - 16.0).max(160.0);
            let resp = widgets::text_field(ui, p, &mut self.query, "Search text inside captures, window titles, apps", Some(Icon::Search), field_w);
            if self.focus_search {
                resp.request_focus();
                self.focus_search = false;
            }
            if resp.changed() {
                self.limit = PAGE_SIZE;
            }
            ui.add_space(4.0);
            ui.label(egui::RichText::new(count).font(theme::ui(12.0)).color(p.dim));
        });
        ui.add_space(10.0);

        if !self.apps.is_empty() {
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = 6.0;
                if widgets::chip(ui, p, "All", self.app_filter.is_none()).clicked() {
                    self.app_filter = None;
                    self.limit = PAGE_SIZE;
                }
                let mut budget = ui.available_width() - 40.0;
                for (app, n) in self.apps.clone().iter().take(8) {
                    let label = format!("{}  {n}", app.trim_end_matches(".exe"));
                    budget -= label.len() as f32 * 7.0 + 26.0;
                    if budget < 0.0 {
                        break;
                    }
                    let on = self.app_filter.as_deref() == Some(app.as_str());
                    if widgets::chip(ui, p, &label, on).clicked() {
                        self.app_filter = if on { None } else { Some(app.clone()) };
                        self.limit = PAGE_SIZE;
                    }
                }
            });
            ui.add_space(12.0);
        }

        if let Some(notice) = self.notice.clone() {
            ui.label(egui::RichText::new(notice).font(theme::ui(12.0)).color(p.danger));
            ui.add_space(6.0);
        }

        if self.loaded_once && self.entries.is_empty() && !self.welcome {
            let area = ui.available_rect_before_wrap();
            let c = pos2(area.center().x, area.min.y + area.height() * 0.38);
            let (icon, title, body) = if self.query.trim().is_empty() && self.app_filter.is_none() {
                (Icon::Image, "No captures yet".to_string(), "Captures you take appear here, searchable by the text inside them.".to_string())
            } else {
                (Icon::Search, "Nothing matches".to_string(), "Try fewer words, or part of a word.".to_string())
            };
            ui.painter().text(c - vec2(0.0, 34.0), Align2::CENTER_CENTER, theme::icon(icon), theme::ui(28.0), p.faint);
            ui.painter().text(c, Align2::CENTER_CENTER, title, theme::semibold(15.0), p.text);
            ui.painter().text(c + vec2(0.0, 22.0), Align2::CENTER_CENTER, body, theme::ui(12.5), p.dim);
            return;
        }

        let mut want_more = false;
        egui::ScrollArea::vertical().auto_shrink([false, false]).show(ui, |ui| {
            let width = ui.available_width() - 10.0;
            let gap = 14.0;
            let min_card = 220.0;
            let cols = (((width + gap) / (min_card + gap)).floor() as usize).max(1);
            let card_w = (width - gap * (cols as f32 - 1.0)) / cols as f32;
            let thumb_h = (card_w * 0.6).round();
            let card_h = thumb_h + 46.0;
            let rows = self.entries.len().div_ceil(cols);
            let total_h = rows as f32 * (card_h + gap);
            let (area, _) = ui.allocate_exact_size(vec2(width, total_h + 8.0), Sense::hover());
            let clip = ui.clip_rect();
            let entries = self.entries.clone();
            for (i, e) in entries.iter().enumerate() {
                let (row, col) = (i / cols, i % cols);
                let rect = ERect::from_min_size(pos2(area.min.x + col as f32 * (card_w + gap), area.min.y + row as f32 * (card_h + gap)), vec2(card_w, card_h));
                if !rect.intersects(clip) {
                    continue;
                }
                if row + 1 >= rows {
                    want_more = true;
                }
                self.card(ui, p, e, rect, thumb_h);
            }
        });
        if want_more && (self.entries.len() as u64) < self.total && self.entries.len() as u32 >= self.limit {
            self.limit += PAGE_SIZE;
        }
    }

    fn card(&mut self, ui: &mut egui::Ui, p: &Palette, e: &Entry, rect: ERect, thumb_h: f32) {
        let thumb = ERect::from_min_size(rect.min, vec2(rect.width(), thumb_h));
        let resp = ui.interact(rect, ui.scope_id().with(("card", e.id)), Sense::click());
        let hovered = ui.rect_contains_pointer(rect);
        let selected = self.selected == Some(e.id);
        ui.painter().rect_filled(thumb, CornerRadius::same(8), p.bg1);

        let state = self.thumbs.entry(e.id).or_insert(Thumb { tex: None, requested: false });
        if !state.requested {
            state.requested = true;
            self.requests.push(Request::Thumbnail(e.id));
        }
        if let Some(tex) = state.tex {
            let inner = thumb.shrink(6.0);
            let (w, h) = (e.width.max(1) as f32, e.height.max(1) as f32);
            let scale = (inner.width() / w).min(inner.height() / h).min(1.0);
            let img = ERect::from_center_size(inner.center(), vec2(w * scale, h * scale));
            ui.painter().image(tex, img, ERect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0)), Color32::WHITE);
        }
        let border = if selected { Stroke::new(1.5, p.accent_ink) } else if hovered { Stroke::new(1.0, p.line_strong) } else { Stroke::new(1.0, p.line) };
        ui.painter().rect_stroke(thumb, CornerRadius::same(8), border, StrokeKind::Inside);

        let title = if e.title.is_empty() { e.app.trim_end_matches(".exe").to_string() } else { e.title.clone() };
        let title = truncate(ui.painter(), &title, theme::ui(12.5), rect.width() - 4.0);
        ui.painter().text(pos2(rect.min.x + 2.0, thumb.max.y + 15.0), Align2::LEFT_CENTER, title, theme::ui(12.5), p.text);
        let meta = [e.app.trim_end_matches(".exe").to_string(), relative_time(e.created_ms), format!("{}×{}", e.width, e.height)].into_iter().filter(|s| !s.is_empty()).collect::<Vec<_>>().join("  ·  ");
        let meta = truncate(ui.painter(), &meta, theme::ui(11.0), rect.width() - 4.0);
        ui.painter().text(pos2(rect.min.x + 2.0, thumb.max.y + 33.0), Align2::LEFT_CENTER, meta, theme::ui(11.0), p.dim);

        if hovered {
            // Actions appear on the card under the pointer, nowhere else.
            let actions: [(Icon, &str, u8); 4] = [(Icon::Copy, "Copy", 0), (Icon::Pencil, "Edit", 1), (Icon::FolderOpen, "Show in folder", 2), (Icon::Trash2, "Remove from history", 3)];
            let size = 26.0;
            let strip = ERect::from_min_size(pos2(thumb.max.x - 8.0 - actions.len() as f32 * size - 4.0, thumb.min.y + 8.0), vec2(actions.len() as f32 * size + 4.0, size + 4.0));
            ui.painter().rect_filled(strip, CornerRadius::same(7), Color32::from_rgba_unmultiplied(14, 15, 17, 235));
            for (n, (icon, tip, code)) in actions.iter().enumerate() {
                let r = ERect::from_min_size(pos2(strip.min.x + 2.0 + n as f32 * size, strip.min.y + 2.0), vec2(size, size));
                let b = ui.interact(r, ui.scope_id().with(("card-act", e.id, n)), Sense::click());
                if b.hovered() {
                    ui.painter().rect_filled(r, CornerRadius::same(5), Color32::from_white_alpha(28));
                }
                ui.painter().text(r.center(), Align2::CENTER_CENTER, theme::icon(*icon), theme::ui(14.0), Color32::from_rgb(0xEC, 0xED, 0xEE));
                if b.clicked() {
                    match code {
                        0 => self.requests.push(Request::Open(e.id, LoadPurpose::Copy)),
                        1 => self.requests.push(Request::Open(e.id, LoadPurpose::Edit)),
                        2 => {
                            if let Some(path) = &e.path {
                                self.requests.push(Request::Reveal(path.clone()));
                            }
                        }
                        _ => self.requests.push(Request::Delete(e.id)),
                    }
                }
                b.on_hover_text(*tip);
            }
        }
        if resp.clicked() {
            self.selected = Some(e.id);
        }
        if resp.double_clicked() {
            self.requests.push(Request::Open(e.id, LoadPurpose::Edit));
        }
    }

    // ---- workflows ----

    /// A shortcut field: shows the keys, or records new ones when clicked.
    /// Returns (start or stop recording, clear).
    fn hotkey_button(ui: &mut egui::Ui, p: &Palette, current: &str, recording: bool, error: Option<&str>) -> (bool, bool) {
        let mut clear = false;
        if !current.is_empty() && !recording && widgets::icon_button(ui, p, Icon::X, "Remove shortcut").clicked() {
            clear = true;
        }
        let text = if recording { "Press keys…".to_string() } else if current.is_empty() { "Set shortcut".to_string() } else { widgets::pretty_keys(current).join(" + ") };
        let galley = ui.painter().layout_no_wrap(text, theme::mono(12.0), Color32::WHITE);
        let (rect, resp) = ui.allocate_exact_size(vec2((galley.size().x + 24.0).max(110.0), 28.0), Sense::click());
        ui.painter().rect_filled(rect, CornerRadius::same(theme::RADIUS), if resp.hovered() || recording { p.bg3 } else { p.bg2 });
        if recording {
            ui.painter().rect_stroke(rect, CornerRadius::same(theme::RADIUS), Stroke::new(1.5, p.accent_ink), StrokeKind::Inside);
        } else if error.is_some() {
            ui.painter().rect_stroke(rect, CornerRadius::same(theme::RADIUS), Stroke::new(1.0, p.danger), StrokeKind::Inside);
        }
        ui.painter().galley_with_override_text_color(pos2(rect.center().x - galley.size().x / 2.0, rect.center().y - galley.size().y / 2.0), galley, if current.is_empty() && !recording { p.dim } else { p.text });
        (resp.clicked(), clear)
    }

    fn workflows(&mut self, ui: &mut egui::Ui, s: &mut Settings, p: &Palette) {
        egui::ScrollArea::vertical().auto_shrink([false, false]).show(ui, |ui| {
            ui.set_max_width((ui.available_width() - 10.0).min(720.0));
            ui.add_space(22.0);
            ui.label(egui::RichText::new("Workflows").font(theme::semibold(18.0)).color(p.text));
            ui.add_space(4.0);
            ui.label(egui::RichText::new("A capture with its own shortcut and its own steps. Use them for jobs you repeat.").font(theme::ui(12.5)).color(p.dim));
            ui.add_space(14.0);

            let mut changed = false;
            let mut rebind = false;
            let mut remove = None;
            let destinations: Vec<String> = s.destinations.iter().map(|d| d.name.clone()).collect();
            for i in 0..s.workflows.len() {
                let action = Action::Workflow(i);
                let recording = self.recording == Some(action);
                let error = self.hotkey_errors.get(&action).cloned();
                let w = &mut s.workflows[i];
                egui::Frame::new().fill(p.bg1).stroke(Stroke::new(1.0, p.line)).corner_radius(CornerRadius::same(10)).inner_margin(egui::Margin::same(16)).show(ui, |ui| {
                    ui.set_width(ui.available_width());
                    ui.horizontal(|ui| {
                        ui.label(egui::RichText::new(theme::icon(Icon::Zap)).font(theme::ui(15.0)).color(p.accent_ink));
                        let before = w.name.clone();
                        widgets::text_field(ui, p, &mut w.name, "Name", None, 240.0);
                        if w.name != before {
                            changed = true;
                        }
                        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                            if widgets::icon_button(ui, p, Icon::Trash2, "Delete workflow").clicked() {
                                remove = Some(i);
                            }
                            let (start, clear) = Self::hotkey_button(ui, p, &w.hotkey, recording, error.as_deref());
                            if start {
                                self.recording = if recording { None } else { Some(action) };
                            }
                            if clear {
                                w.hotkey.clear();
                                changed = true;
                                rebind = true;
                            }
                        });
                    });
                    if let Some(e) = &error {
                        ui.label(egui::RichText::new(e).font(theme::ui(11.5)).color(p.danger));
                    }
                    ui.add_space(10.0);
                    let label = |ui: &mut egui::Ui, text: &str| {
                        ui.add_sized(vec2(70.0, 24.0), egui::Label::new(egui::RichText::new(text).font(theme::ui(12.0)).color(p.dim)));
                    };
                    ui.horizontal(|ui| {
                        ui.spacing_mut().item_spacing.x = 6.0;
                        label(ui, "Capture");
                        for (kind, text) in [(CaptureKind::Region, "Region"), (CaptureKind::Window, "Active window"), (CaptureKind::Fullscreen, "All screens"), (CaptureKind::LastRegion, "Last region")] {
                            if widgets::chip(ui, p, text, w.capture == kind).clicked() && w.capture != kind {
                                w.capture = kind;
                                changed = true;
                            }
                        }
                    });
                    ui.add_space(4.0);
                    ui.horizontal(|ui| {
                        ui.spacing_mut().item_spacing.x = 6.0;
                        label(ui, "Delay");
                        for (secs, text) in [(0, "None"), (3, "3 s"), (5, "5 s"), (10, "10 s")] {
                            if widgets::chip(ui, p, text, w.delay_s == secs).clicked() && w.delay_s != secs {
                                w.delay_s = secs;
                                changed = true;
                            }
                        }
                    });
                    ui.add_space(4.0);
                    ui.horizontal_wrapped(|ui| {
                        ui.spacing_mut().item_spacing.x = 6.0;
                        label(ui, "Then");
                        let t = &mut w.tasks;
                        for (on, text) in [(&mut t.copy_image, "Copy image"), (&mut t.save, "Save"), (&mut t.open_editor, "Open editor"), (&mut t.pin, "Pin"), (&mut t.copy_text, "Copy text"), (&mut t.show_card, "Show card")] {
                            if widgets::chip(ui, p, text, *on).clicked() {
                                *on = !*on;
                                changed = true;
                            }
                        }
                    });
                    if !destinations.is_empty() {
                        ui.add_space(4.0);
                        ui.horizontal_wrapped(|ui| {
                            ui.spacing_mut().item_spacing.x = 6.0;
                            label(ui, "Upload to");
                            if widgets::chip(ui, p, "Nowhere", w.tasks.upload.is_none()).clicked() && w.tasks.upload.is_some() {
                                w.tasks.upload = None;
                                changed = true;
                            }
                            for name in &destinations {
                                let on = w.tasks.upload.as_deref() == Some(name.as_str());
                                if widgets::chip(ui, p, name, on).clicked() && !on {
                                    w.tasks.upload = Some(name.clone());
                                    changed = true;
                                }
                            }
                        });
                    }
                });
                ui.add_space(10.0);
            }
            if let Some(i) = remove {
                s.workflows.remove(i);
                self.requests.push(Request::WorkflowRemoved(i));
                self.recording = None;
                changed = true;
                // Indices after this one moved, so every workflow shortcut is registered again.
                rebind = true;
            }

            if s.workflows.is_empty() {
                ui.label(egui::RichText::new("No workflows yet. Start from one of these:").font(theme::ui(12.5)).color(p.dim));
                ui.add_space(8.0);
            }
            ui.horizontal_wrapped(|ui| {
                ui.spacing_mut().item_spacing = vec2(6.0, 6.0);
                for t in Workflow::templates() {
                    if widgets::button(ui, p, ButtonKind::Normal, Some(Icon::Plus), &t.name).clicked() {
                        s.workflows.push(t);
                        changed = true;
                    }
                }
                if widgets::button(ui, p, ButtonKind::Quiet, Some(Icon::Plus), "Empty").clicked() {
                    s.workflows.push(Workflow::default());
                    changed = true;
                }
            });
            ui.add_space(28.0);
            if changed {
                self.requests.push(Request::SaveSettings);
            }
            if rebind {
                self.requests.push(Request::Rebind);
            }
        });
    }

    // ---- settings ----
    fn settings(&mut self, ui: &mut egui::Ui, s: &mut Settings, p: &Palette) {
        egui::ScrollArea::vertical().auto_shrink([false, false]).show(ui, |ui| {
            ui.set_max_width((ui.available_width() - 10.0).min(680.0));
            ui.add_space(22.0);
            let page = self.page;
            let heading = match page {
                Page::AfterCapture => "After capture",
                Page::Shortcuts => "Shortcuts",
                Page::Destinations => "Destinations",
                _ => "Settings",
            };
            ui.label(egui::RichText::new(heading).font(theme::semibold(18.0)).color(p.text));
            if page == Page::AfterCapture {
                ui.add_space(4.0);
                ui.label(egui::RichText::new("Every capture runs these steps, in this order.").font(theme::ui(12.5)).color(p.dim));
            }

            let mut changed = false;
            let mut rebind = false;

            if page == Page::Destinations {
                ui.add_space(4.0);
                ui.label(egui::RichText::new("Places a capture can be uploaded to. Nothing is uploaded until you choose one below.").font(theme::ui(12.5)).color(p.dim));
                ui.add_space(10.0);
                let names: Vec<String> = s.destinations.iter().map(|d| d.name.clone()).collect();
                let current = s.upload_to.clone();
                let mut pick: Option<Option<String>> = None;
                widgets::setting_row(ui, p, "Upload every capture to", "", |ui| {
                    ui.spacing_mut().item_spacing.x = 6.0;
                    for name in names.iter().rev() {
                        if widgets::chip(ui, p, name, current.as_deref() == Some(name.as_str())).clicked() {
                            pick = Some(Some(name.clone()));
                        }
                    }
                    if widgets::chip(ui, p, "Nowhere", current.is_none()).clicked() {
                        pick = Some(None);
                    }
                });
                if let Some(choice) = pick {
                    s.upload_to = choice;
                    changed = true;
                }
                widgets::setting_row(ui, p, "Copy the link when an upload finishes", "The link replaces the image on the clipboard", |ui| {
                    changed |= widgets::toggle(ui, p, &mut s.copy_link);
                });

                widgets::section(ui, p, "Your destinations");
                let mut remove = None;
                for (n, d) in s.destinations.iter().enumerate() {
                    let host = d.url.split("://").nth(1).unwrap_or(&d.url).split('/').next().unwrap_or("").to_string();
                    widgets::setting_row(ui, p, &d.name, &format!("{} {}", d.method, host), |ui| {
                        if widgets::icon_button(ui, p, Icon::Trash2, "Remove").clicked() {
                            remove = Some(n);
                        }
                    });
                }
                if let Some(n) = remove {
                    let gone = s.destinations.remove(n);
                    if s.upload_to.as_deref() == Some(gone.name.as_str()) {
                        s.upload_to = None;
                    }
                    changed = true;
                }
                if s.destinations.is_empty() {
                    ui.add_space(8.0);
                    ui.label(egui::RichText::new("None yet. LawyerX reads ShareX custom uploader files, so an uploader you already use can be brought over as it is.").font(theme::ui(12.5)).color(p.dim));
                }
                ui.add_space(12.0);
                if widgets::button(ui, p, ButtonKind::Normal, Some(Icon::Plus), "Import a ShareX uploader (.sxcu)…").clicked() {
                    self.requests.push(Request::ImportDestination);
                }
                if let Some(notice) = self.notice.clone() {
                    ui.add_space(10.0);
                    ui.label(egui::RichText::new(notice).font(theme::ui(12.0)).color(p.dim));
                }
            }
            if page == Page::Shortcuts {
            let rows: [(Action, &str, &str); 7] = [
                (Action::Palette, "Open command palette", "Search captures and run any command from the keyboard"),
                (Action::Region, "Capture region", "Drag an area, or click a window to take all of it"),
                (Action::ActiveWindow, "Capture active window", "The window you are working in, no overlay"),
                (Action::Fullscreen, "Capture all screens", "Every monitor in one image"),
                (Action::LastRegion, "Capture last region again", "The same area as last time, no overlay"),
                (Action::Record, "Record screen", "Press again to stop. Saves an MP4"),
                (Action::RecordGif, "Record GIF", "Press again to stop. Saves an animated GIF"),
            ];
            for (action, label, description) in rows {
                let current = action.hotkey(s).to_string();
                let error = self.hotkey_errors.get(&action).cloned();
                let description = error.clone().unwrap_or_else(|| description.to_string());
                let recording = self.recording == Some(action);
                let mut start = false;
                let mut clear = false;
                widgets::setting_row(ui, p, label, &description, |ui| {
                    if !current.is_empty() && !recording && widgets::icon_button(ui, p, Icon::X, "Remove shortcut").clicked() {
                        clear = true;
                    }
                    let text = if recording { "Press keys…".to_string() } else if current.is_empty() { "Set shortcut".to_string() } else { widgets::pretty_keys(&current).join(" + ") };
                    let galley = ui.painter().layout_no_wrap(text, theme::mono(12.0), Color32::WHITE);
                    let (rect, resp) = ui.allocate_exact_size(vec2((galley.size().x + 24.0).max(110.0), 28.0), Sense::click());
                    ui.painter().rect_filled(rect, CornerRadius::same(theme::RADIUS), if resp.hovered() || recording { p.bg3 } else { p.bg2 });
                    if recording {
                        ui.painter().rect_stroke(rect, CornerRadius::same(theme::RADIUS), Stroke::new(1.5, p.accent_ink), StrokeKind::Inside);
                    } else if error.is_some() {
                        ui.painter().rect_stroke(rect, CornerRadius::same(theme::RADIUS), Stroke::new(1.0, p.danger), StrokeKind::Inside);
                    }
                    ui.painter().galley_with_override_text_color(pos2(rect.center().x - galley.size().x / 2.0, rect.center().y - galley.size().y / 2.0), galley, if current.is_empty() && !recording { p.dim } else { p.text });
                    if resp.clicked() {
                        start = true;
                    }
                });
                if start {
                    self.recording = if recording { None } else { Some(action) };
                }
                if clear {
                    if let Some(h) = action.hotkey_mut(s) {
                        h.clear();
                    }
                    changed = true;
                    rebind = true;
                }
            }
            if !self.hotkey_errors.is_empty() {
                ui.add_space(6.0);
                ui.label(egui::RichText::new("A shortcut marked in red is taken by another app. On Windows 11, Print Screen opens Snipping Tool until you turn off “Use the Print screen key to open screen capture” in Settings › Accessibility › Keyboard.").font(theme::ui(11.5)).color(p.dim));
            }

            }
            if page == Page::AfterCapture {
            ui.add_space(10.0);
            widgets::setting_row(ui, p, "Copy to clipboard", "", |ui| {
                changed |= widgets::toggle(ui, p, &mut s.copy_to_clipboard);
            });
            widgets::setting_row(ui, p, "Save to a file", &s.save_dir().display().to_string(), |ui| {
                changed |= widgets::toggle(ui, p, &mut s.save_to_disk);
                if widgets::icon_button(ui, p, Icon::FolderOpen, "Open folder").clicked() {
                    self.requests.push(Request::OpenFolder);
                }
            });
            widgets::setting_row(ui, p, "Show the capture card", "A small thumbnail in the corner; click it to edit", |ui| {
                changed |= widgets::toggle(ui, p, &mut s.show_card);
            });

            widgets::section(ui, p, "History");
            widgets::setting_row(ui, p, "Keep history", "A local list of captures. Nothing leaves this computer", |ui| {
                changed |= widgets::toggle(ui, p, &mut s.history);
            });
            widgets::setting_row(ui, p, "Make text in captures searchable", "Text is read on this computer by the system's own recognition", |ui| {
                changed |= widgets::toggle(ui, p, &mut s.index_text);
            });
            }
            if page == Page::Settings {
            widgets::section(ui, p, "Privacy");
            let mut clear_now = false;
            let confirm = self.confirm_clear;
            widgets::setting_row(ui, p, "Clear history", "Removes the list and search index. Saved image files are kept", |ui| {
                if confirm {
                    if widgets::button(ui, p, ButtonKind::Danger, None, "Clear everything").clicked() {
                        clear_now = true;
                    }
                    if widgets::button(ui, p, ButtonKind::Quiet, None, "Cancel").clicked() {
                        self.confirm_clear = false;
                    }
                } else if widgets::button(ui, p, ButtonKind::Normal, None, "Clear…").clicked() {
                    self.confirm_clear = true;
                }
            });
            if clear_now {
                self.confirm_clear = false;
                self.requests.push(Request::ClearHistory);
            }

            widgets::section(ui, p, "General");
            let mut theme_changed = false;
            widgets::setting_row(ui, p, "Appearance", "", |ui| {
                ui.spacing_mut().item_spacing.x = 6.0;
                for (pref, label) in [(ThemePref::Light, "Light"), (ThemePref::Dark, "Dark"), (ThemePref::System, "System")] {
                    if widgets::chip(ui, p, label, s.theme == pref).clicked() && s.theme != pref {
                        s.theme = pref;
                        theme_changed = true;
                    }
                }
            });
            let mut autostart = self.autostart;
            let mut autostart_changed = false;
            widgets::setting_row(ui, p, "Start with Windows", "LawyerX waits in the tray, ready for the first key press", |ui| {
                autostart_changed = widgets::toggle(ui, p, &mut autostart);
            });
            if autostart_changed {
                self.autostart = autostart;
                self.requests.push(Request::SetAutostart(autostart));
            }
            if theme_changed {
                changed = true;
                self.requests.push(Request::ThemeChanged);
            }
            }
            ui.add_space(28.0);

            if changed {
                self.requests.push(Request::SaveSettings);
            }
            if rebind {
                self.requests.push(Request::Rebind);
            }
        });
    }
}

#[cfg(test)]
mod tests {
    //! Renders every page offscreen with sample data. Set LAWYERX_TEST_OUT to a folder
    //! to get PNGs of each page, for checking the design by eye.
    use super::*;
    use crate::gfx::{Painter, Surface};
    use lx_core::history::MediaKind;
    use lx_platform::os::Gfx;

    struct Rig {
        painter: Painter,
        surface: Surface,
        ctx: egui::Context,
        win: MainWin,
        settings: Settings,
        time: f64,
    }

    const W: f32 = 1080.0;
    const H: f32 = 700.0;

    impl Rig {
        fn new(dark: bool) -> Option<Self> {
            let gfx = Gfx::new().ok()?;
            let d = gfx.device(0);
            let painter = Painter::new(&d.device, &d.ctx).ok()?;
            let surface = painter.create_offscreen(W as u32, H as u32).ok()?;
            let ctx = egui::Context::default();
            theme::install(&ctx, &theme::Fonts::load(), dark);
            let mut settings = Settings { welcomed: true, workflows: Workflow::templates(), ..Default::default() };
            settings.workflows[0].hotkey = "ctrl+shift+KeyA".into();
            settings.destinations.push(lx_core::upload::Destination { name: "Team server".into(), method: "POST".into(), url: "https://uploads.example.com/api".into(), ..Default::default() });
            Some(Self { painter, surface, ctx, win: MainWin::new(Page::History), settings, time: 0.0 })
        }

        fn frame(&mut self, dark: bool) {
            self.time += 1.0 / 60.0;
            let input = egui::RawInput { screen_rect: Some(ERect::from_min_size(pos2(0.0, 0.0), vec2(W, H))), time: Some(self.time), ..Default::default() };
            let (painter, surface, win, settings) = (&self.painter, &mut self.surface, &mut self.win, &mut self.settings);
            let mut out = self.ctx.run_ui(input, |ui| {
                let mut gpu = Gpu { painter, surface: &mut *surface };
                win.ui(ui, &mut gpu, settings, dark);
            });
            let prims = self.ctx.tessellate(std::mem::take(&mut out.shapes), out.pixels_per_point);
            self.painter.paint(&mut self.surface, [0.0, 0.0, 0.0, 1.0], out.pixels_per_point, &prims, &mut out.textures_delta).unwrap();
        }

        fn save(&mut self, name: &str, dark: bool) {
            for _ in 0..3 {
                self.frame(dark);
            }
            if let Some(dir) = std::env::var_os("LAWYERX_TEST_OUT") {
                let bmp = self.painter.read_offscreen(&self.surface).unwrap();
                std::fs::write(std::path::Path::new(&dir).join(name), lx_core::encode::png_bytes(&bmp, lx_core::encode::PngEffort::Fast).unwrap()).unwrap();
            }
        }
    }

    fn sample_entries() -> Vec<Entry> {
        let now = chrono::Local::now().timestamp_millis();
        let e = |id: i64, title: &str, app: &str, mins: i64| Entry { id, created_ms: now - mins * 60_000, kind: MediaKind::Image, path: Some(format!("C:\\shots\\{id}.png")), width: 1280, height: 720, bytes: 1, app: app.into(), title: title.into(), text: String::new(), url: None, tags: vec![], pinned: false };
        vec![e(1, "Build failed - Visual Studio Code", "Code.exe", 2), e(2, "Invoice March.pdf - Edge", "msedge.exe", 40), e(3, "Pull request #812 - GitHub", "chrome.exe", 300), e(4, "Design review - Figma", "Figma.exe", 1500), e(5, "general - Discord", "Discord.exe", 3000)]
    }

    fn thumb(seed: u8) -> Bitmap {
        let mut b = Bitmap::filled(520, 292, [0x26, 0x22, 0x1E, 255]);
        for y in 30..60 {
            for x in 30..(200 + seed as u32 * 40) {
                b.set_pixel(x, y, [0x30, 0xC2, 0xF2, 255]);
            }
        }
        for y in 90..250 {
            for x in 30..490 {
                if (y / 14) % 2 == 0 {
                    b.set_pixel(x, y, [0x55, 0x50, 0x4A, 255]);
                }
            }
        }
        b
    }

    #[test]
    fn every_page_renders_in_both_themes() {
        for dark in [true, false] {
            let Some(mut rig) = Rig::new(dark) else {
                eprintln!("skipped: no Direct3D device");
                return;
            };
            let theme = if dark { "dark" } else { "light" };
            rig.frame(dark);
            // Answer the search the page asked for, as the store thread would.
            let serial = rig.win.serial;
            rig.win.set_results(serial, sample_entries(), 5, vec![("Code.exe".into(), 2), ("chrome.exe".into(), 2), ("Discord.exe".into(), 1)]);
            for id in 1..=5 {
                rig.win.set_thumbnail(id, Some(thumb(id as u8)));
            }
            rig.save(&format!("main-history-{theme}.png"), dark);
            for (page, name) in [(Page::AfterCapture, "after"), (Page::Workflows, "workflows"), (Page::Destinations, "destinations"), (Page::Shortcuts, "shortcuts"), (Page::Settings, "settings")] {
                rig.win.page = page;
                rig.save(&format!("main-{name}-{theme}.png"), dark);
            }
            assert!(rig.win.requests.iter().any(|r| matches!(r, Request::Search { .. })), "history asks for results");
        }
    }

    #[test]
    fn welcome_shows_on_first_run_and_warns_about_print_screen() {
        let Some(mut rig) = Rig::new(true) else { return };
        rig.settings.hotkeys.region = "PrintScreen".into();
        rig.win.welcome = true;
        rig.win.print_screen_blocked = true;
        rig.frame(true);
        let serial = rig.win.serial;
        rig.win.set_results(serial, Vec::new(), 0, Vec::new());
        rig.save("main-welcome.png", true);
    }
}
