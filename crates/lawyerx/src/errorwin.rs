//! ShareX's ErrorWindow (ShareX.HelpersLib/Presentation/Error): a header band ("An error
//! occurred"), the error's title in a card, its details in a monospace box, and Send bug
//! report / Open log file on the left, Continue + Quit (an unexpected error) or OK on the right.
//! Spec: docs/port/common-dialogs-spec.md section 4.

use crate::dlgui::{self, Style};
use crate::sx::{self, Sx};
use crate::theme;
use egui::{pos2, vec2, CornerRadius, Id, Key, Rect, Stroke, StrokeKind};

pub const SIZE: (f32, f32) = (760.0, 560.0);
pub const MIN: (f32, f32) = (620.0, 440.0);

#[derive(Clone, Debug, PartialEq)]
pub enum ErrorAction {
    OpenPath(String),
    /// Quit was pressed (an unexpected error).
    Quit,
}

pub struct ErrorWin {
    pub title: String,
    pub message: String,
    pub log_file: Option<String>,
    pub bug_report: Option<String>,
    /// An unexpected error: Continue and Quit instead of OK (EW.cs:57-79).
    pub unhandled: bool,
    pub closed: bool,
    pub actions: Vec<ErrorAction>,
    opened: bool,
}

impl ErrorWin {
    pub fn new(title: impl Into<String>, message: impl Into<String>, log_file: Option<String>, bug_report: Option<String>, unhandled: bool) -> Self {
        let message = message.into();
        if unhandled {
            // EW.cs:62-65.
            log::error!("Unhandled exception: {message}");
        }
        Self { title: title.into(), message, log_file, bug_report, unhandled, closed: false, actions: Vec::new(), opened: false }
    }

    /// Which buttons show: bug report, open log, continue, quit, ok (EW.cs:72-76). The log
    /// button needs the file to exist.
    pub fn visible(&self) -> [bool; 5] {
        let log = self.log_file.as_deref().is_some_and(|f| !f.is_empty() && std::path::Path::new(f).is_file());
        [self.bug_report.as_deref().is_some_and(|b| !b.is_empty()), log, self.unhandled, self.unhandled, !self.unhandled]
    }

    pub fn ui(&mut self, ui: &mut egui::Ui, dark: bool) {
        let sx = Sx::of(dark);
        let full = ui.max_rect();
        let p = ui.painter().clone();
        p.rect_filled(full, 0.0, sx.bg_main);
        let band = dlgui::header(ui, &sx, full, "warning", "An error occurred", "Review the details below or use the available support options.", 2.0);
        let body = Rect::from_min_max(pos2(full.min.x + 18.0, band.max.y + 14.0), pos2(full.max.x - 18.0, full.max.y - 18.0));
        let ctx = ui.ctx().clone();

        // The title card (padding 11,9, 6 px corners).
        let font = theme::ui(14.0);
        let title_h = dlgui::wrapped_h(&ctx, &self.title, &font, body.width() - 22.0 - 2.0);
        let card = Rect::from_min_size(body.min, vec2(body.width(), title_h + 18.0 + 2.0));
        p.rect_filled(card, CornerRadius::same(6), sx.bg_panel);
        p.rect_stroke(card, CornerRadius::same(6), Stroke::new(1.0, sx.border), StrokeKind::Inside);
        let galley = p.layout(self.title.clone(), font, sx.text, body.width() - 24.0);
        p.galley(pos2(card.min.x + 12.0, card.min.y + 10.0), galley, sx.text);

        // The details, caret at the end (EW.cs:82-87).
        let row_y = body.max.y - 36.0;
        let details = Rect::from_min_max(pos2(body.min.x, card.max.y + 10.0), pos2(body.max.x, row_y - 10.0));
        let first = !self.opened;
        self.opened = true;
        dlgui::mono_box(ui, &sx, details, Id::NULL.with("ew-text"), &self.message, (9, 7), true, first);

        // Buttons (compact: 36 high, at least 104 wide, padding 12,5), 7 apart.
        let [bug, log, cont, quit, ok] = self.visible();
        let w = |l: &str| dlgui::button_w(&ctx, l, 12.0, 104.0);
        let mut x = body.min.x;
        let mut left = |label: &str, show: bool, id: &str, ui: &mut egui::Ui| -> bool {
            if !show {
                return false;
            }
            let r = Rect::from_min_size(pos2(x, row_y), vec2(w(label), 36.0));
            x = r.max.x + 7.0;
            dlgui::button(ui, &sx, r, Id::NULL.with(id), label, Style::Normal, true).clicked()
        };
        let bug_c = left("Send bug report", bug, "ew-bug", ui);
        let log_c = left("Open log file", log, "ew-log", ui);
        let mut right = [("Continue", cont, Style::Primary, "ew-cont"), ("Quit", quit, Style::Normal, "ew-quit"), ("OK", ok, Style::Primary, "ew-ok")];
        right.reverse();
        let mut x = body.max.x;
        let mut hit = [false; 3];
        for (i, (label, show, style, id)) in right.iter().enumerate() {
            if !show {
                continue;
            }
            let r = Rect::from_min_size(pos2(x - w(label), row_y), vec2(w(label), 36.0));
            x = r.min.x - 7.0;
            hit[2 - i] = dlgui::button(ui, &sx, r, Id::NULL.with(*id), label, *style, true).clicked();
        }
        let [cont_c, quit_c, ok_c] = hit;
        if bug_c {
            if let Some(b) = &self.bug_report {
                self.actions.push(ErrorAction::OpenPath(b.clone()));
            }
        }
        if log_c {
            if let Some(f) = &self.log_file {
                self.actions.push(ErrorAction::OpenPath(f.clone()));
            }
        }
        // Enter is the default button (Continue or OK); this window has no cancel button.
        let enter = ui.input(|i| i.key_pressed(Key::Enter)) && !ctx.text_edit_focused();
        if cont_c || ok_c || enter {
            if self.unhandled {
                log::info!("LawyerX continue.");
            }
            self.closed = true;
        }
        if quit_c {
            log::info!("LawyerX closing. Reason: Unhandled exception.");
            self.closed = true;
            self.actions.push(ErrorAction::Quit);
        }
        let _ = sx::FONT;
    }
}

/// Where a crash is kept until the next start (beside the log).
const CRASH_FILE: &str = "lawyerx.crash.txt";

/// The panic hook's part (ApplicationDiagnostics.cs:104-115). LawyerX stops at once on a panic
/// (release builds abort), so instead of showing the window now it keeps the error, and the next
/// start shows it: the message as the title, the details with the backtrace and the version.
pub fn save_crash(dir: &std::path::Path, message: &str, details: &str) {
    let details = format!("{details}\r\n\r\nLawyerX {}", env!("CARGO_PKG_VERSION"));
    let text = serde_json::json!({ "title": message, "details": details }).to_string();
    let _ = std::fs::write(dir.join(CRASH_FILE), text);
}

/// The crash the last run ended with, as (title, details), once.
pub fn take_crash(dir: &std::path::Path) -> Option<(String, String)> {
    let path = dir.join(CRASH_FILE);
    let text = std::fs::read_to_string(&path).ok()?;
    let _ = std::fs::remove_file(&path);
    let v: serde_json::Value = serde_json::from_str(&text).ok()?;
    Some((v["title"].as_str()?.to_string(), v["details"].as_str()?.to_string()))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_crash_is_shown_once_at_the_next_start() {
        let dir = std::env::temp_dir().join(format!("lx-crash-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        assert_eq!(take_crash(&dir), None);
        save_crash(&dir, "assertion failed\n left: 1\n right: 2", "panicked at src/editor.rs:1:1:\nindex out of bounds\nstack backtrace: ...");
        let (title, details) = take_crash(&dir).unwrap();
        assert_eq!(title, "assertion failed\n left: 1\n right: 2", "a message over several lines stays whole");
        assert!(details.starts_with("panicked at src/editor.rs:1:1:") && details.ends_with(&format!("LawyerX {}", env!("CARGO_PKG_VERSION"))), "{details}");
        assert_eq!(take_crash(&dir), None);
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn buttons_follow_the_kind_of_error() {
        let e = ErrorWin::new("Upload errors", "403 Forbidden", None, None, false);
        assert_eq!(e.visible(), [false, false, false, false, true]);
        let log = std::env::temp_dir().join(format!("lx-errorwin-{}.log", std::process::id()));
        std::fs::write(&log, "x").unwrap();
        let e = ErrorWin::new("boom", "trace", Some(log.to_string_lossy().into_owned()), Some("https://example.com/issues".into()), true);
        assert_eq!(e.visible(), [true, true, true, true, false]);
        let _ = std::fs::remove_file(&log);
        let e = ErrorWin::new("boom", "trace", Some(r"C:\nowhere\lawyerx.log".into()), Some(String::new()), true);
        assert_eq!(e.visible()[..2], [false, false], "a missing log file and an empty link hide their buttons");
    }

    #[test]
    fn quit_asks_the_app_to_exit() {
        let ctx = egui::Context::default();
        let mut e = ErrorWin::new("boom", "trace", None, None, true);
        let screen = Some(Rect::from_min_size(pos2(0.0, 0.0), vec2(SIZE.0, SIZE.1)));
        crate::dlgui::frame(&ctx, egui::RawInput { screen_rect: screen, ..Default::default() }, |ui| e.ui(ui, true));
        // Quit is the rightmost button (no OK).
        let at = pos2(SIZE.0 - 18.0 - 20.0, SIZE.1 - 18.0 - 18.0);
        for events in [vec![egui::Event::PointerMoved(at)], vec![egui::Event::PointerButton { pos: at, button: egui::PointerButton::Primary, pressed: true, modifiers: Default::default() }], vec![egui::Event::PointerButton { pos: at, button: egui::PointerButton::Primary, pressed: false, modifiers: Default::default() }]] {
            crate::dlgui::frame(&ctx, egui::RawInput { screen_rect: screen, events, ..Default::default() }, |ui| e.ui(ui, true));
        }
        assert!(e.closed);
        assert_eq!(e.actions, vec![ErrorAction::Quit]);
    }
}
