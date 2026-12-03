//! ShareX's ShortenURLWindow (ShareX/Presentation/ShortenURL), whose layout URLUploadWindow
//! shares (crate::urlupload): the header, a "URL" box that checks the text is an http, https or
//! ftp URL, and Cancel / Shorten. Spec: docs/port/upload-windows-spec.md section 6.

use crate::sx::Sx;
use crate::theme;
use crate::uploadui::{self, BUTTON_H, HEADER_H};
use egui::{pos2, vec2, Id, Rect};

pub const WIDTH: f32 = 620.0;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    Shorten,
    Upload,
}

impl Kind {
    pub fn title(self) -> &'static str {
        match self {
            Kind::Shorten => "LawyerX - Shorten URL",
            Kind::Upload => "LawyerX - URL upload",
        }
    }
}

pub struct UrlWin {
    pub kind: Kind,
    pub text: String,
    /// Focus the box (and select a given URL) on the first frame (SU.cs:82-91).
    first: bool,
    select_all: bool,
}

/// The card: padding 12, "URL" (17), 6, the 32 tall box, and when shown 6 and the 16 tall line.
fn card_h(invalid: bool) -> f32 {
    12.0 + 17.0 + 6.0 + 32.0 + if invalid { 6.0 + 16.0 } else { 0.0 } + 12.0
}

/// Client height (SizeToContent="Height").
pub fn height(invalid: bool) -> f32 {
    HEADER_H + 14.0 + card_h(invalid) + 14.0 + BUTTON_H + 18.0
}

/// ShareX's URLInputValidation.IsSupported: an absolute http, https or ftp URI.
pub fn is_supported(url: &str) -> bool {
    let lower = url.to_ascii_lowercase();
    let Some(rest) = ["http://", "https://", "ftp://"].iter().find_map(|s| lower.strip_prefix(s)) else { return false };
    let host_end = rest.find(['/', '?', '#']).unwrap_or(rest.len());
    let authority = &rest[..host_end];
    let host = authority.rsplit('@').next().unwrap_or("");
    let host = host.split(':').next().unwrap_or("");
    !host.is_empty() && !authority.chars().any(|c| c.is_whitespace() || c == '\\')
}

/// The clipboard text used to fill the box (URLHelpers.IsValidURL): an http, https or ftp URL
/// to a named host with a top level domain, or a public IP address, with no spaces.
pub fn is_valid_url(text: &str) -> bool {
    let t = text.trim();
    if t.is_empty() || t.chars().any(char::is_whitespace) || !is_supported(t) {
        return false;
    }
    let lower = t.to_ascii_lowercase();
    let rest = lower.split_once("://").map(|(_, r)| r).unwrap_or("");
    let authority = &rest[..rest.find(['/', '?', '#']).unwrap_or(rest.len())];
    let host = authority.rsplit('@').next().unwrap_or("").split(':').next().unwrap_or("");
    if host == "localhost" {
        return true;
    }
    let parts: Vec<&str> = host.split('.').collect();
    if parts.len() == 4 && parts.iter().all(|p| p.parse::<u8>().is_ok()) {
        let o: Vec<u8> = parts.iter().map(|p| p.parse().unwrap()).collect();
        let private = o[0] == 10 || o[0] == 127 || (o[0] == 169 && o[1] == 254) || (o[0] == 192 && o[1] == 168) || (o[0] == 172 && (16..=31).contains(&o[1]));
        return !private && (1..=223).contains(&o[0]);
    }
    let tld = parts.last().copied().unwrap_or("");
    parts.len() >= 2 && parts.iter().all(|p| !p.is_empty()) && tld.len() >= 2 && tld.chars().all(|c| c.is_ascii_alphabetic())
}

impl UrlWin {
    /// `initial`: the clipboard's text when it is a URL.
    pub fn new(kind: Kind, initial: Option<String>) -> Self {
        let select_all = initial.is_some();
        Self { kind, text: initial.unwrap_or_default(), first: true, select_all }
    }

    pub fn invalid(&self) -> bool {
        let t = self.text.trim();
        !t.is_empty() && !is_supported(t)
    }

    /// Draws the window. Returns the URL when Shorten / Upload (or Enter) accepts it, and
    /// `Some(None)` for Cancel or Escape.
    pub fn show(&mut self, ui: &mut egui::Ui, sx: &Sx) -> Option<Option<String>> {
        let full = ui.max_rect();
        let p = ui.painter().clone();
        p.rect_filled(full, 0.0, sx.bg_main);
        let (icon, heading, sub, placeholder, ok) = match self.kind {
            Kind::Shorten => ("short-link", "Shorten URL", None, "https://example.com/long-url", "Shorten"),
            Kind::Upload => ("link", "URL upload", Some("URL to download and upload"), "https://example.com/file", "Upload"),
        };
        uploadui::header(&p, sx, full, icon, heading, sub);
        let invalid = self.invalid();
        let card = Rect::from_min_size(pos2(full.min.x + 18.0, full.min.y + HEADER_H + 14.0), vec2(full.width() - 36.0, card_h(invalid)));
        uploadui::card(&p, sx, card, 6);
        let x = card.min.x + 12.0;
        let mut y = card.min.y + 12.0;
        p.text(pos2(x, y), egui::Align2::LEFT_TOP, "URL", theme::semibold(13.0), sx.text_secondary);
        y += 17.0 + 6.0;
        let box_r = Rect::from_min_size(pos2(x, y), vec2(card.width() - 24.0, 32.0));
        let id = Id::NULL.with(("url-box", self.kind as u8));
        uploadui::line_box(ui, sx, box_r, id, &mut self.text, placeholder, (8.0, 5.0), theme::ui(13.0), true);
        if std::mem::take(&mut self.first) {
            ui.memory_mut(|m| m.request_focus(id));
            if self.select_all {
                let mut state = egui::text_edit::TextEditState::load(ui.ctx(), id).unwrap_or_default();
                let n = self.text.chars().count();
                state.cursor.set_char_range(Some(egui::text::CCursorRange::two(egui::text::CCursor::new(0), egui::text::CCursor::new(n))));
                state.store(ui.ctx(), id);
            }
        }
        if invalid {
            p.text(pos2(x, box_r.max.y + 6.0), egui::Align2::LEFT_TOP, "Enter a valid HTTP, HTTPS, or FTP URL.", theme::semibold(12.0), uploadui::CANCEL_RED);
        }
        let valid = is_supported(self.text.trim());
        let clicked = uploadui::button_row_right(ui, sx, pos2(full.max.x - 18.0, card.max.y + 14.0), BUTTON_H, 7.0, 96.0, 14.0, "url-btn", &[("Cancel", false, true), (ok, true, valid)]);
        let (esc, enter) = uploadui::keys(ui);
        if clicked[0] || esc {
            return Some(None);
        }
        if (clicked[1] || enter) && valid {
            return Some(Some(self.text.trim().to_string()));
        }
        None
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn supported_urls_are_absolute_http_https_or_ftp() {
        assert!(is_supported("https://example.com/a?b"));
        assert!(is_supported("ftp://files.example.org/x.zip"));
        assert!(is_supported("http://localhost:8080"));
        assert!(!is_supported("example.com"));
        assert!(!is_supported("mailto:a@b.c"));
        assert!(!is_supported("https://"));
        assert!(!is_supported("file:///C:/x.png"));
    }

    #[test]
    fn the_clipboard_fills_the_box_only_with_a_url() {
        assert!(is_valid_url(" https://getsharex.com/docs "));
        assert!(!is_valid_url("see https://getsharex.com"));
        assert!(!is_valid_url("https://192.168.1.4/a"), "private addresses are left out, as ShareX's pattern does");
        assert!(is_valid_url("http://8.8.8.8/"));
        assert!(!is_valid_url("https://intranet/"));
    }

    #[test]
    fn the_window_grows_for_the_validation_line() {
        assert_eq!(height(true) - height(false), 22.0);
        let mut w = UrlWin::new(Kind::Shorten, None);
        assert!(!w.invalid(), "empty is not shown as invalid");
        w.text = "nope".into();
        assert!(w.invalid());
    }
}
