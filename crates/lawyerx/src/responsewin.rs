//! ShareX's ResponseWindow (ShareX.UploadersLib/Presentation/Response): an upload's links, the
//! response's status, URL and headers, and its text with JSON and XML formatting. Spec section 4.

use crate::sx::Sx;
use crate::theme;
use crate::uploadui::{self, BUTTON_H};
use crate::uploadwins::Record;
use egui::{pos2, vec2, Align2, Id, Rect, Stroke};

pub const SIZE: (f32, f32) = (820.0, 600.0);
pub const MIN: (f32, f32) = (620.0, 440.0);

#[derive(Clone, Debug, PartialEq)]
pub enum Action {
    Copy(String),
    Open(String),
}

pub struct ResponseWin {
    pub record: Record,
    section: usize,
    result_text: String,
    info_text: String,
    response_text: String,
    format_failed: bool,
}

/// RW.cs:177-193: "Name:" then the value, blocks a blank line apart; empty values left out.
fn append(text: &mut String, name: &str, value: &str) {
    if value.is_empty() {
        return;
    }
    if !text.is_empty() {
        text.push_str("\r\n\r\n");
    }
    text.push_str(name);
    text.push_str(":\r\n");
    text.push_str(value);
}

/// The Result section's text (RW.cs:142-158).
pub fn result_text(r: &Record) -> String {
    let mut t = String::new();
    append(&mut t, "Shortened URL", &r.shortened_url);
    append(&mut t, "URL", &r.url);
    append(&mut t, "Thumbnail URL", &r.thumbnail_url);
    append(&mut t, "Deletion URL", &r.deletion_url);
    if let Some(e) = &r.error {
        append(&mut t, "Error", e);
    }
    if t.is_empty() { "No result details are available.".into() } else { t }
}

/// HTTP reason phrases for the "(200) OK" line.
fn reason(status: u16) -> &'static str {
    match status {
        200 => "OK",
        201 => "Created",
        202 => "Accepted",
        204 => "No Content",
        301 => "Moved Permanently",
        302 => "Found",
        400 => "Bad Request",
        401 => "Unauthorized",
        403 => "Forbidden",
        404 => "Not Found",
        405 => "Method Not Allowed",
        413 => "Request Entity Too Large",
        429 => "Too Many Requests",
        500 => "Internal Server Error",
        502 => "Bad Gateway",
        503 => "Service Unavailable",
        _ => "",
    }
}

/// The Response info section's text (RW.cs:160-175), or `None` without a response.
pub fn info_text(r: &Record) -> Option<String> {
    let status = r.status?;
    let mut t = String::new();
    append(&mut t, "Status code", &format!("({status}) {}", reason(status)));
    append(&mut t, "Response URL", &r.response_url);
    if !r.headers.is_empty() {
        let h: Vec<String> = r.headers.iter().map(|(k, v)| format!("{k}: {v}")).collect();
        append(&mut t, "Headers", &h.join("\r\n"));
    }
    append(&mut t, "Response text", &r.body);
    Some(t)
}

/// Helpers.JSONFormat with Formatting.Indented: two spaces.
pub fn json_format(s: &str) -> Option<String> {
    let v: serde_json::Value = serde_json::from_str(s).ok()?;
    serde_json::to_string_pretty(&v).ok().map(|t| t.replace('\n', "\r\n"))
}

/// Helpers.XMLFormat (XDocument.ToString): elements two spaces deeper per level, text kept
/// inline. `None` when the tags do not match.
pub fn xml_format(s: &str) -> Option<String> {
    let mut out = String::new();
    let mut stack: Vec<String> = Vec::new();
    let mut rest = s.trim();
    if !rest.starts_with('<') {
        return None;
    }
    let mut first = true;
    let mut open_inline = false;
    while !rest.is_empty() {
        if let Some(stripped) = rest.strip_prefix('<') {
            let end = stripped.find('>')?;
            let tag = &stripped[..end];
            rest = stripped[end + 1..].trim_start();
            if tag.starts_with('?') || tag.starts_with('!') {
                if tag.starts_with("?xml") {
                    continue;
                }
                newline(&mut out, stack.len(), &mut first);
                out.push_str(&format!("<{tag}>"));
                continue;
            }
            if let Some(name) = tag.strip_prefix('/') {
                let open = stack.pop()?;
                if open != name.trim() {
                    return None;
                }
                if !open_inline {
                    newline(&mut out, stack.len(), &mut first);
                }
                open_inline = false;
                out.push_str(&format!("</{}>", name.trim()));
            } else {
                let name = tag.trim_end_matches('/').split_whitespace().next()?.to_string();
                newline(&mut out, stack.len(), &mut first);
                out.push_str(&format!("<{tag}>"));
                open_inline = false;
                if !tag.ends_with('/') {
                    stack.push(name);
                }
            }
        } else {
            let end = rest.find('<').unwrap_or(rest.len());
            out.push_str(rest[..end].trim());
            open_inline = true;
            rest = &rest[end..];
        }
    }
    stack.is_empty().then_some(out)
}

fn newline(out: &mut String, depth: usize, first: &mut bool) {
    if !std::mem::take(first) {
        out.push_str("\r\n");
    }
    out.push_str(&"  ".repeat(depth));
}

impl ResponseWin {
    pub fn new(record: Record) -> Self {
        let mut w = Self { record: Record::default(), section: 0, result_text: String::new(), info_text: String::new(), response_text: String::new(), format_failed: false };
        w.update(record);
        w
    }

    /// RW.cs:107-140: a new result replaces the shown one.
    pub fn update(&mut self, r: Record) {
        self.result_text = result_text(&r);
        self.info_text = info_text(&r).unwrap_or_else(|| "No response information is available.".into());
        self.response_text = r.body.clone();
        self.format_failed = false;
        self.record = r;
    }

    pub fn show(&mut self, ui: &mut egui::Ui, sx: &Sx) -> Vec<Action> {
        let mut actions = Vec::new();
        let full = ui.max_rect();
        let p = ui.painter().clone();
        p.rect_filled(full, 0.0, sx.bg_main);
        // Header.
        let summary = if self.record.is_error() { "The upload completed with an error." } else { "Inspect the URLs and response returned by the destination." };
        let tg = p.layout_no_wrap("Upload response".into(), theme::semibold(24.0), sx.text);
        let text_x = full.min.x + 20.0 + 44.0 + 14.0;
        let sg = p.layout(summary.into(), theme::ui(13.0), sx.text_secondary, full.max.x - 20.0 - text_x);
        let stack_h = tg.size().y + 3.0 + sg.size().y;
        let header_h = 18.0 + stack_h.max(44.0) + 18.0;
        let band = Rect::from_min_size(full.min, vec2(full.width(), header_h));
        p.rect_filled(band, 0.0, sx.bg_toolbar);
        p.hline(band.x_range(), band.max.y - 0.5, Stroke::new(1.0, sx.border));
        let tile = Rect::from_min_size(pos2(full.min.x + 20.0, band.center().y - 22.0), vec2(44.0, 44.0));
        uploadui::accent_fill(&p, sx, tile, 10, 1.0);
        crate::icons::modern(&p, "server", tile, 22.0, sx.on_accent);
        let ty = band.center().y - stack_h / 2.0;
        p.galley(pos2(text_x, ty), tg.clone(), sx.text);
        p.galley(pos2(text_x, ty + tg.size().y + 3.0), sg, sx.text_secondary);

        // Sections.
        let body = Rect::from_min_max(pos2(full.min.x + 16.0, band.max.y + 16.0), pos2(full.max.x - 16.0, full.max.y - 16.0));
        let bar = uploadui::section_bar(ui, sx, body.min, Id::NULL.with("rw-sections"), &[("circle-check", "Result"), ("info", "Response info"), ("code", "Response text")], &mut self.section, true);
        let panel_top = bar.max.y + 8.0;
        let r = &self.record;
        let buttons: Vec<(&str, &str, Option<Action>)> = match self.section {
            0 => vec![
                ("copy", "Copy shortened URL", (!r.shortened_url.is_empty()).then(|| Action::Copy(r.shortened_url.clone()))),
                ("copy", "Copy URL", (!r.url.is_empty()).then(|| Action::Copy(r.url.clone()))),
                ("external-link", "Open URL", (!r.url.is_empty()).then(|| Action::Open(r.url.clone()))),
                ("copy", "Copy thumbnail URL", (!r.thumbnail_url.is_empty()).then(|| Action::Copy(r.thumbnail_url.clone()))),
                ("copy", "Copy deletion URL", (!r.deletion_url.is_empty()).then(|| Action::Copy(r.deletion_url.clone()))),
            ],
            1 => vec![
                ("copy", "Copy response info", Some(Action::Copy(self.info_text.clone()))),
                ("external-link", "Open response URL", (!r.response_url.is_empty()).then(|| Action::Open(r.response_url.clone()))),
            ],
            _ => vec![("file-json", "JSON format", None), ("code", "XML format", None), ("copy", "Copy response", Some(Action::Copy(self.response_text.clone())))],
        };
        // The button card (padding 8): only buttons with something to act on are shown, except
        // the formatting buttons.
        let shown: Vec<(usize, &str, &str)> = buttons.iter().enumerate().filter(|(_, b)| b.2.is_some() || self.section == 2).map(|(i, b)| (i, b.0, b.1)).collect();
        let mut x = body.min.x + 8.0;
        let mut y = panel_top + 8.0;
        let mut rects = Vec::new();
        for (i, icon, label) in &shown {
            let w = uploadui::button_w(&p, label, Some(icon), 10.0, 15.0, 0.0);
            if x + w > body.max.x - 8.0 && x > body.min.x + 8.0 {
                x = body.min.x + 8.0;
                y += BUTTON_H;
            }
            rects.push((*i, *icon, *label, Rect::from_min_size(pos2(x, y), vec2(w, BUTTON_H))));
            x += w + 6.0;
        }
        let card_bottom = y + BUTTON_H + 8.0;
        let bcard = Rect::from_min_max(pos2(body.min.x, panel_top), pos2(body.max.x, card_bottom));
        uploadui::card(&p, sx, bcard, 6);
        let mut clicked = None;
        for (i, icon, label, rect) in rects {
            if uploadui::button(ui, sx, rect, Id::NULL.with(("rw-b", self.section, i)), label, Some(icon), 15.0, false, true).clicked() {
                clicked = Some(i);
            }
        }
        let mut top = bcard.max.y + 8.0;
        if self.section == 2 && self.format_failed {
            p.text(pos2(body.min.x, top), Align2::LEFT_TOP, "Formatting failed.", theme::semibold(13.0), uploadui::CANCEL_RED);
            top += 17.0 + 8.0;
        }
        let tcard = Rect::from_min_max(pos2(body.min.x, top), body.max);
        uploadui::card(&p, sx, tcard, 6);
        let inner = tcard.shrink(1.0);
        match self.section {
            0 => {
                uploadui::text_area(ui, sx, inner, Id::NULL.with("rw-result"), &mut self.result_text, theme::mono(12.0), 11.0, false, true);
            }
            1 => {
                uploadui::text_area(ui, sx, inner, Id::NULL.with("rw-info"), &mut self.info_text, theme::mono(12.0), 11.0, false, true);
            }
            _ => {
                uploadui::text_area(ui, sx, inner, Id::NULL.with("rw-text"), &mut self.response_text, theme::mono(12.0), 11.0, false, false);
            }
        }
        if let Some(i) = clicked {
            match (self.section, i) {
                (2, 0) => self.format(json_format),
                (2, 1) => self.format(xml_format),
                _ => {
                    if let Some(a) = buttons.into_iter().nth(i).and_then(|b| b.2) {
                        actions.push(a);
                    }
                }
            }
        }
        // No Escape: the window has no cancel button or key handler (RW.axaml).
        actions
    }

    /// RW.cs:254-273.
    fn format(&mut self, f: fn(&str) -> Option<String>) {
        if self.response_text.is_empty() {
            return;
        }
        match f(&self.response_text) {
            Some(t) => {
                self.response_text = t;
                self.format_failed = false;
            }
            None => self.format_failed = true,
        }
    }

    #[cfg(test)]
    pub fn select(&mut self, section: usize) {
        self.section = section;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn record() -> Record {
        Record { url: "https://i.example.com/a.png".into(), deletion_url: "https://example.com/d/1".into(), status: Some(200), response_url: "https://example.com/upload".into(), headers: vec![("Content-Type".into(), "application/json".into())], body: "{\"ok\":true}".into(), ..Default::default() }
    }

    #[test]
    fn result_and_info_texts() {
        let r = record();
        assert_eq!(result_text(&r), "URL:\r\nhttps://i.example.com/a.png\r\n\r\nDeletion URL:\r\nhttps://example.com/d/1");
        assert_eq!(result_text(&Record::default()), "No result details are available.");
        let info = info_text(&r).unwrap();
        assert!(info.starts_with("Status code:\r\n(200) OK\r\n\r\nResponse URL:\r\nhttps://example.com/upload"));
        assert!(info.contains("Headers:\r\nContent-Type: application/json"));
        assert!(info.ends_with("Response text:\r\n{\"ok\":true}"));
        assert_eq!(info_text(&Record::default()), None);
        let e = Record { error: Some("server returned HTTP 500".into()), ..Default::default() };
        assert_eq!(result_text(&e), "Error:\r\nserver returned HTTP 500");
    }

    #[test]
    fn formatting() {
        assert_eq!(json_format("{\"a\":[1,2]}").unwrap(), "{\r\n  \"a\": [\r\n    1,\r\n    2\r\n  ]\r\n}");
        assert_eq!(json_format("not json"), None);
        assert_eq!(xml_format("<?xml version=\"1.0\"?><r><url>x</url><empty/></r>").unwrap(), "<r>\r\n  <url>x</url>\r\n  <empty/>\r\n</r>");
        assert_eq!(xml_format("<r><a></b></r>"), None);
        assert_eq!(xml_format("plain text"), None, "not XML: Formatting failed.");
        let mut w = ResponseWin::new(Record { body: "nope".into(), ..Default::default() });
        w.format(json_format);
        assert!(w.format_failed);
    }
}
