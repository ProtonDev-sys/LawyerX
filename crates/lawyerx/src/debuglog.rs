//! ShareX's Debug log window (ShareX/Presentation/DebugLog/DebugLogWindow.axaml): a toolbar
//! (Loaded assemblies, Copy all, Open log file..., Upload log...), the log in a read-only
//! monospace box that follows new lines while it is scrolled to the end, the startup path, and
//! the upload warning. Spec: docs/port/small-windows-spec.md section 5.

use crate::sx::Sx;
use crate::theme;
use egui::{pos2, vec2, Align2, Color32, CornerRadius, Key, Rect as ERect, Sense, Stroke, StrokeKind};

#[derive(Clone, Debug, PartialEq)]
pub enum LogRequest {
    CopyText(String),
    OpenPath(String),
    Upload(String),
    Close,
}

#[derive(Default)]
pub struct DebugLogWin {
    pub requests: Vec<LogRequest>,
    text: String,
    generation: Option<u64>,
    confirm: bool,
    /// The laid-out log, kept until the log, the scale or the theme changes (laying out up
    /// to 1 MB every frame would be wasted work).
    galley: Option<((u64, u32, bool), std::sync::Arc<egui::Galley>)>,
}

/// DLW.cs:204-230: the run of non-whitespace around `at`, trimmed of quotes and brackets, if it
/// is an http(s) URL.
pub fn url_at(text: &str, at: usize) -> Option<String> {
    let chars: Vec<char> = text.chars().collect();
    let at = at.min(chars.len());
    let mut a = at;
    while a > 0 && !chars[a - 1].is_whitespace() {
        a -= 1;
    }
    let mut b = at;
    while b < chars.len() && !chars[b].is_whitespace() {
        b += 1;
    }
    let word: String = chars[a..b].iter().collect();
    let word = word.trim_matches(|c| "\"'()[]{},;".contains(c));
    let lower = word.to_ascii_lowercase();
    let rest = lower.strip_prefix("https://").or_else(|| lower.strip_prefix("http://"))?;
    (!rest.is_empty() && !rest.starts_with('/')).then(|| word.to_string())
}

/// A compact toolbar button (DLW.axaml:15-18: height 34, padding 10,4, icon and text 7 apart).
fn button(ui: &mut egui::Ui, sx: &Sx, at: egui::Pos2, icon: &str, label: &str, enabled: bool, id: &str) -> (ERect, bool) {
    let p = ui.painter().clone();
    let tw = p.layout_no_wrap(label.to_string(), theme::ui(13.0), Color32::WHITE).size().x;
    let r = ERect::from_min_size(at, vec2(10.0 + 16.0 + 7.0 + tw + 10.0, 34.0));
    let resp = ui.interact(r, ui.scope_id().with(("dl-btn", id)), if enabled { Sense::click() } else { Sense::hover() });
    p.rect_filled(r, CornerRadius::same(4), if enabled && resp.hovered() { sx.control_hover } else { sx.control });
    p.rect_stroke(r, CornerRadius::same(4), Stroke::new(1.0, sx.border), StrokeKind::Inside);
    let ink = if enabled { sx.text } else { sx.text.gamma_multiply(0.35) };
    crate::icons::modern(&p, icon, ERect::from_min_size(pos2(r.min.x + 10.0, r.center().y - 8.0), vec2(16.0, 16.0)), 16.0, ink);
    p.text(pos2(r.min.x + 10.0 + 16.0 + 7.0, r.center().y), Align2::LEFT_CENTER, label, theme::ui(13.0), ink);
    (r, resp.clicked())
}

impl DebugLogWin {
    pub fn show(&mut self, ui: &mut egui::Ui, dark: bool) {
        let sx = Sx::of(dark);
        let generation = crate::logger::generation();
        if self.generation != Some(generation) {
            let (text, g) = crate::logger::text();
            self.text = text;
            self.generation = Some(g);
        }
        // New lines arrive from any thread; look again shortly.
        ui.ctx().request_repaint_after(std::time::Duration::from_millis(250));
        let full = ui.max_rect();
        let p = ui.painter().clone();
        p.rect_filled(full, 0.0, sx.bg_main);
        let inner = ERect::from_min_max(pos2(full.min.x + 12.0, full.min.y), pos2(full.max.x - 12.0, full.max.y - 12.0));

        // Toolbar (docked to the top: square top corners).
        let bar = ERect::from_min_size(inner.min, vec2(inner.width(), 50.0));
        let radius = CornerRadius { nw: 0, ne: 0, sw: 4, se: 4 };
        p.rect_filled(bar, radius, sx.bg_panel);
        p.rect_stroke(bar, radius, Stroke::new(1.0, sx.border), StrokeKind::Inside);
        let y = bar.min.y + 8.0;
        let modal = self.confirm;
        let (r, assemblies) = button(ui, &sx, pos2(bar.min.x + 8.0, y), "blocks", "Loaded assemblies", !modal, "asm");
        let (r, copy) = button(ui, &sx, pos2(r.max.x + 6.0, y), "copy", "Copy all", !modal, "copy");
        let log_file = crate::logger::file();
        let (_, open) = button(ui, &sx, pos2(r.max.x + 6.0, y), "file-text", "Open log file...", !modal && log_file.is_some(), "open");
        let tw = p.layout_no_wrap("Upload log...".into(), theme::ui(13.0), Color32::WHITE).size().x;
        let (_, upload) = button(ui, &sx, pos2(bar.max.x - 8.0 - (10.0 + 16.0 + 7.0 + tw + 10.0), y), "upload", "Upload log...", !modal, "upload");
        if assemblies {
            let dir = std::env::current_exe().ok().and_then(|e| e.parent().map(|d| d.to_path_buf())).unwrap_or_default();
            let names = lx_platform::os::wins::loaded_modules_in(&dir);
            crate::logger::write(&format!("Loaded assemblies:\n{}", names.join("\n")));
        }
        if copy && !self.text.trim().is_empty() {
            self.requests.push(LogRequest::CopyText(self.text.trim().to_string()));
        }
        if open {
            if let Some(f) = log_file {
                self.requests.push(LogRequest::OpenPath(f.to_string_lossy().into_owned()));
            }
        }
        if upload && !self.text.trim().is_empty() {
            self.confirm = true;
        }

        // Footer: the startup path as a link.
        let footer = ERect::from_min_max(pos2(inner.min.x, inner.max.y - 24.0), inner.max);
        let label_w = p.layout_no_wrap("Startup path:".into(), theme::ui(13.0), Color32::WHITE).size().x;
        p.text(pos2(footer.min.x, footer.center().y), Align2::LEFT_CENTER, "Startup path:", theme::ui(13.0), sx.text_secondary);
        let dir = std::env::current_exe().ok().and_then(|e| e.parent().map(|d| d.to_string_lossy().into_owned())).unwrap_or_default();
        let lw = p.layout_no_wrap(dir.clone(), theme::ui(13.0), Color32::WHITE).size().x;
        let link = ERect::from_min_size(pos2(footer.min.x + label_w + 7.0, footer.min.y), vec2(lw.min(footer.width() - label_w - 7.0), footer.height()));
        let lr = ui.interact(link, ui.scope_id().with("dl-path"), if modal { Sense::hover() } else { Sense::click() });
        if lr.hovered() && !modal {
            ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
            p.hline(link.x_range(), link.center().y + 8.0, Stroke::new(1.0, sx.accent_text));
        }
        p.text(pos2(link.min.x, link.center().y), Align2::LEFT_CENTER, crate::mainwin::truncate(&p, &dir, theme::ui(13.0), link.width()), theme::ui(13.0), sx.accent_text);
        if lr.clicked() {
            self.requests.push(LogRequest::OpenPath(dir));
        }

        // The log.
        let panel = ERect::from_min_max(pos2(inner.min.x, bar.max.y + 8.0), pos2(inner.max.x, footer.min.y - 8.0));
        p.rect_filled(panel, CornerRadius::same(4), sx.bg_panel);
        p.rect_stroke(panel, CornerRadius::same(4), Stroke::new(1.0, sx.border), StrokeKind::Inside);
        let body = panel.shrink(1.0);
        let mut child = ui.new_child(egui::UiBuilder::new().max_rect(body));
        child.set_clip_rect(body);
        let font = theme::mono(12.0);
        let colour = sx.text;
        let key = (self.generation.unwrap_or(0), ui.ctx().pixels_per_point().to_bits(), dark);
        let cache = &mut self.galley;
        let mut layouter = |ui: &egui::Ui, text: &dyn egui::TextBuffer, _wrap: f32| {
            if let Some((k, g)) = cache.as_ref() {
                if *k == key {
                    return g.clone();
                }
            }
            let job = egui::text::LayoutJob::simple(text.as_str().to_owned(), font.clone(), colour, f32::INFINITY);
            let g = ui.ctx().fonts_mut(|f| f.layout_job(job));
            *cache = Some((key, g.clone()));
            g
        };
        let mut shown: &str = self.text.as_str();
        let mut double: Option<usize> = None;
        egui::ScrollArea::both().id_salt("dl-log").auto_shrink([false, false]).stick_to_bottom(true).show(&mut child, |ui| {
            let out = egui::TextEdit::multiline(&mut shown)
                .frame(egui::Frame::NONE)
                .margin(egui::Margin::same(9))
                .min_size(body.size())
                .desired_width(f32::INFINITY)
                .layouter(&mut layouter)
                .show(ui);
            // Read-only: keep no undo copies of the whole log.
            let mut st = out.state.clone();
            st.clear_undoer();
            st.store(ui.ctx(), out.response.id);
            if out.response.double_clicked() {
                double = out.cursor_range.map(|c| c.primary.index.0);
            }
        });
        if let Some(at) = double {
            if let Some(url) = url_at(&self.text, at) {
                self.requests.push(LogRequest::OpenPath(url));
            }
        }

        // Escape: the upload warning, else the window.
        if ui.input(|i| i.key_pressed(Key::Escape)) {
            if self.confirm {
                self.confirm = false;
            } else {
                self.requests.push(LogRequest::Close);
            }
            return;
        }
        if self.confirm {
            self.confirm_card(ui, full, &sx);
        }
    }

    /// DLW.axaml:89-120.
    fn confirm_card(&mut self, ui: &mut egui::Ui, full: ERect, sx: &Sx) {
        egui::Area::new(ui.scope_id().with("dl-confirm")).order(egui::Order::Foreground).fixed_pos(full.min).fade_in(false).constrain(false).show(ui.ctx(), |ui| {
            ui.set_clip_rect(full);
            ui.allocate_rect(full, Sense::click());
            let p = ui.painter().clone();
            p.rect_filled(full, 0.0, sx.overlay_modal);
            let msg = "The debug log can contain sensitive information. Are you sure you want to proceed?";
            let galley = p.layout(msg.to_string(), theme::ui(13.0), sx.text, 440.0 - 36.0);
            let h = 18.0 + 28.0 + 12.0 + galley.size().y + 12.0 + 34.0 + 18.0;
            let card = ERect::from_center_size(full.center(), vec2(440.0, h));
            p.rect_filled(card, CornerRadius::same(4), sx.bg_panel);
            p.rect_stroke(card, CornerRadius::same(4), Stroke::new(1.0, sx.border), StrokeKind::Inside);
            let x = card.min.x + 18.0;
            let mut y = card.min.y + 18.0;
            crate::icons::modern(&p, "warning", ERect::from_min_size(pos2(x, y + 4.0), vec2(20.0, 20.0)), 20.0, Color32::from_rgb(0xEF, 0x44, 0x44));
            p.text(pos2(x + 30.0, y + 14.0), Align2::LEFT_CENTER, "Upload debug log?", theme::semibold(15.0), sx.text);
            y += 28.0 + 12.0;
            p.galley(pos2(x, y), galley.clone(), sx.text);
            y += galley.size().y + 12.0;
            let mut row = ui.new_child(egui::UiBuilder::new().max_rect(ERect::from_min_max(pos2(x, y), pos2(card.max.x - 18.0, y + 34.0))).layout(egui::Layout::right_to_left(egui::Align::Center)));
            row.spacing_mut().item_spacing.x = 8.0;
            let upload = crate::settingsui::button_min(&mut row, sx, "Upload", 84.0, true).clicked();
            let cancel = crate::settingsui::button_min(&mut row, sx, "Cancel", 84.0, true).clicked();
            if upload {
                self.confirm = false;
                self.requests.push(LogRequest::Upload(self.text.clone()));
            } else if cancel {
                self.confirm = false;
            }
        });
    }

    #[cfg(test)]
    pub fn ask_upload(&mut self) {
        self.confirm = true;
    }
}

#[cfg(test)]
mod tests {
    use super::url_at;

    #[test]
    fn double_click_finds_urls() {
        let t = "2026-12-03 10:00:00.000 - Upload done: (https://i.example.com/a.png), next";
        let at = t.find("example").unwrap();
        assert_eq!(url_at(t, at).as_deref(), Some("https://i.example.com/a.png"));
        assert_eq!(url_at(t, 3), None);
        assert_eq!(url_at("see \"http://x.org\";", 7).as_deref(), Some("http://x.org"));
        assert_eq!(url_at("ftp://x.org", 3), None);
    }
}
