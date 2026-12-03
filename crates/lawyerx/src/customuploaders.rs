//! ShareX's CustomUploaderSettingsWindow (ShareX/Presentation/CustomUploaderSettings): the
//! uploader library on the left, the selected uploader's Overview, Request, Body, Response and
//! Test sections on the right, the URL syntax test, and the model helpers (titles, the per-type
//! selections, .sxcu export). Spec: docs/port/upload-windows-spec.md section 1.

use crate::menus::Popup;
use crate::settings::Settings;
use crate::sx::Sx;
use crate::theme;
use crate::uploadui::{self, BUTTON_H};
use egui::{pos2, vec2, Align2, CornerRadius, Id, Rect, Sense, Stroke, StrokeKind};
use lx_core::upload::{Body, Destination};
use serde::{Deserialize, Serialize};

pub const SIZE: (f32, f32) = (1120.0, 760.0);
const LEFT_W: f32 = 260.0;
const DENSE_H: f32 = 30.0;
pub const GUIDE: &str = "https://getsharex.com/docs/custom-uploader";

/// The custom uploaders chosen for each kind of upload but images (`Settings::upload_to`).
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Selected {
    pub text: Option<String>,
    pub file: Option<String>,
    pub shortener: Option<String>,
    pub sharing: Option<String>,
}

/// CustomUploaderDestinationType.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Type {
    Image,
    Text,
    File,
    Shortener,
    Sharing,
}

impl Type {
    pub const ALL: [Type; 5] = [Type::Image, Type::Text, Type::File, Type::Shortener, Type::Sharing];

    /// The .sxcu name.
    pub fn sxcu(self) -> &'static str {
        match self {
            Type::Image => "ImageUploader",
            Type::Text => "TextUploader",
            Type::File => "FileUploader",
            Type::Shortener => "URLShortener",
            Type::Sharing => "URLSharingService",
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            Type::Image => "Image uploader",
            Type::Text => "Text uploader",
            Type::File => "File uploader",
            Type::Shortener => "URL shortener",
            Type::Sharing => "URL sharing service",
        }
    }

    fn icon(self) -> &'static str {
        match self {
            Type::Image => "image",
            Type::Text => "file-text",
            Type::File => "file-code",
            Type::Shortener => "link",
            Type::Sharing => "share",
        }
    }
}

/// URLHelpers.GetHostName: an absolute URL's host without "www.", else the text as it is.
pub fn host_name(url: &str) -> String {
    let lower = url.to_ascii_lowercase();
    let Some((scheme, rest)) = lower.split_once("://") else { return url.to_string() };
    if scheme.is_empty() || !scheme.chars().all(|c| c.is_ascii_alphanumeric() || "+-.".contains(c)) {
        return url.to_string();
    }
    let start = url.len() - rest.len();
    let rest = &url[start..];
    let authority = &rest[..rest.find(['/', '?', '#']).unwrap_or(rest.len())];
    let host = authority.rsplit('@').next().unwrap_or("");
    let host = if host.starts_with('[') { host.split(']').next().map(|h| format!("{h}]")).unwrap_or_default() } else { host.split(':').next().unwrap_or("").to_string() };
    if host.is_empty() {
        return url.to_string();
    }
    match host.get(..4) {
        Some(w) if w.eq_ignore_ascii_case("www.") => host[4..].to_string(),
        _ => host,
    }
}

/// CustomUploaderItem.ToString: the name, else the request URL's host, else "Name".
pub fn title_of(d: &Destination) -> String {
    if !d.name.is_empty() {
        return d.name.clone();
    }
    let h = host_name(&d.url);
    if h.is_empty() { "Name".into() } else { h }
}

pub fn has_type(d: &Destination, t: Type) -> bool {
    d.destination_types.iter().any(|x| x == t.sxcu())
}

fn set_type(d: &mut Destination, t: Type, on: bool) {
    d.destination_types.retain(|x| x != t.sxcu());
    if on {
        d.destination_types.push(t.sxcu().to_string());
        // Keep ShareX's flag order.
        d.destination_types.sort_by_key(|x| Type::ALL.iter().position(|t| t.sxcu() == x).unwrap_or(9));
    }
}

/// The name chosen for a kind of upload (`upload_to` for images and as the fallback).
pub fn selected_name(s: &Settings, t: Type) -> Option<&str> {
    let own = match t {
        Type::Image => None,
        Type::Text => s.custom_selected.text.as_deref(),
        Type::File => s.custom_selected.file.as_deref(),
        Type::Shortener => s.custom_selected.shortener.as_deref(),
        Type::Sharing => s.custom_selected.sharing.as_deref(),
    };
    own.or(s.upload_to.as_deref())
}

/// The destination uploads of this kind go to.
pub fn destination_for(s: &Settings, t: Type) -> Option<&Destination> {
    let name = selected_name(s, t)?;
    s.destinations.iter().find(|d| d.name == name)
}

pub fn set_selected(s: &mut Settings, t: Type, name: Option<String>) {
    match t {
        Type::Image => s.upload_to = name,
        Type::Text => s.custom_selected.text = name,
        Type::File => s.custom_selected.file = name,
        Type::Shortener => s.custom_selected.shortener = name,
        Type::Sharing => s.custom_selected.sharing = name,
    }
}

/// A renamed uploader keeps its selections, unless another uploader still has the old name (it
/// keeps them then).
fn rename_refs(s: &mut Settings, old: &str, new: &str) {
    if s.destinations.iter().any(|d| d.name == old) {
        return;
    }
    for t in Type::ALL {
        let own = match t {
            Type::Image => s.upload_to.as_deref(),
            Type::Text => s.custom_selected.text.as_deref(),
            Type::File => s.custom_selected.file.as_deref(),
            Type::Shortener => s.custom_selected.shortener.as_deref(),
            Type::Sharing => s.custom_selected.sharing.as_deref(),
        };
        if own == Some(old) {
            set_selected(s, t, Some(new.to_string()));
        }
    }
}

pub const METHODS: [&str; 5] = ["GET", "POST", "PUT", "PATCH", "DELETE"];
pub const BODIES: [&str; 6] = ["No body", "Form data (multipart/form-data)", "Form URL encoded (application/x-www-form-urlencoded)", "JSON (application/json)", "XML (application/xml)", "Binary"];
const BODY_NAMES: [&str; 6] = ["None", "MultipartFormData", "FormURLEncoded", "JSON", "XML", "Binary"];

/// The Body type combo's index (CustomUploaderBody).
pub fn body_index(d: &Destination) -> usize {
    match &d.body {
        Body::None => 0,
        Body::Multipart { .. } => 1,
        Body::FormUrlEncoded => 2,
        Body::Text { content_type, .. } if content_type.to_ascii_lowercase().contains("xml") => 4,
        Body::Text { .. } => 3,
        Body::Binary => 5,
    }
}

fn set_body(d: &mut Destination, i: usize) {
    if body_index(d) == i {
        return;
    }
    let data = match &d.body {
        Body::Text { data, .. } => data.clone(),
        _ => String::new(),
    };
    d.body = match i {
        0 => Body::None,
        1 => Body::Multipart { file_field: String::new() },
        2 => Body::FormUrlEncoded,
        3 => Body::Text { content_type: "application/json".into(), data },
        4 => Body::Text { content_type: "application/xml".into(), data },
        _ => Body::Binary,
    };
}

/// CustomUploaderItem.Init: POST with a multipart body.
pub fn new_uploader() -> Destination {
    Destination { body: Body::Multipart { file_field: String::new() }, ..Default::default() }
}

fn json_str(s: &str) -> String {
    serde_json::to_string(s).unwrap_or_else(|_| "\"\"".into())
}

fn json_dict(pairs: &[(String, String)], indent: &str) -> String {
    // A Dictionary keeps the first of duplicate names (CustomUploaderKeyValueCollection).
    let mut seen = std::collections::HashSet::new();
    let items: Vec<String> = pairs.iter().filter(|(k, _)| !k.is_empty() && seen.insert(k.clone())).map(|(k, v)| format!("{indent}    {}: {}", json_str(k), json_str(v))).collect();
    format!("{{\r\n{}\r\n{indent}}}", items.join(",\r\n"))
}

/// The .sxcu text of an uploader, as ShareX exports it (CUVM:326-344): defaults and empty values
/// left out. Errors are ShareX's messages.
pub fn export_sxcu(d: &Destination) -> Result<String, &'static str> {
    if d.url.trim().is_empty() {
        return Err("Request URL must be configured before exporting.");
    }
    if d.destination_types.is_empty() {
        return Err("At least one destination type must be selected before exporting.");
    }
    let mut f: Vec<String> = vec![format!("  \"Version\": {}", json_str("22.5.0"))];
    if !d.name.is_empty() && d.name != host_name(&d.url) {
        f.push(format!("  \"Name\": {}", json_str(&d.name)));
    }
    f.push(format!("  \"DestinationType\": {}", json_str(&d.destination_types.join(", "))));
    f.push(format!("  \"RequestMethod\": {}", json_str(&d.method)));
    f.push(format!("  \"RequestURL\": {}", json_str(&d.url)));
    if d.query.iter().any(|(k, _)| !k.is_empty()) {
        f.push(format!("  \"Parameters\": {}", json_dict(&d.query, "  ")));
    }
    if d.headers.iter().any(|(k, _)| !k.is_empty()) {
        f.push(format!("  \"Headers\": {}", json_dict(&d.headers, "  ")));
    }
    let bi = body_index(d);
    if bi != 0 {
        f.push(format!("  \"Body\": {}", json_str(BODY_NAMES[bi])));
    }
    if matches!(bi, 1 | 2) && d.arguments.iter().any(|(k, _)| !k.is_empty()) {
        f.push(format!("  \"Arguments\": {}", json_dict(&d.arguments, "  ")));
    }
    match &d.body {
        Body::Multipart { file_field } if !file_field.is_empty() => f.push(format!("  \"FileFormName\": {}", json_str(file_field))),
        Body::Text { data, .. } if !data.is_empty() => f.push(format!("  \"Data\": {}", json_str(data))),
        _ => {}
    }
    for (k, v) in [("URL", &d.result_url), ("ThumbnailURL", &d.thumbnail_url), ("DeletionURL", &d.deletion_url), ("ErrorMessage", &d.error_message)] {
        if !v.is_empty() {
            f.push(format!("  \"{k}\": {}", json_str(v)));
        }
    }
    Ok(format!("{{\r\n{}\r\n}}", f.join(",\r\n")))
}

/// CUVM:543-567: title, host or request URL contain the search, ignoring case.
pub fn matches_search(d: &Destination, query: &str) -> bool {
    let q = query.trim().to_lowercase();
    q.is_empty() || title_of(d).to_lowercase().contains(&q) || host_name(&d.url).to_lowercase().contains(&q) || d.url.to_lowercase().contains(&q)
}

/// What the window asks of the app.
#[derive(Clone, Debug, PartialEq)]
pub enum CuRequest {
    Import,
    Export(usize),
    ExportAll,
    /// Test this uploader (by index) as this type; text tests ask for their text first.
    Test(Type, usize),
    OpenUrl(String),
    SaveSettings,
}

/// The tokens of the syntax menus (CUS.cs:50-74).
const INPUT_TOKENS: [&str; 6] = ["{input}", "{filename}", "{random:input1|input2}", "{select:input1|input2}", "{inputbox:title|default_value}", "{base64:input}"];
const OUTPUT_TOKENS: [&str; 12] = ["{response}", "{responseurl}", "{header:header_name}", "{json:path}", "{xml:path}", "{regex:pattern|group}", "{filename}", "{random:input1|input2}", "{select:input1|input2}", "{inputbox:title|default_value}", "{outputbox:title|text}", "{base64:input}"];

/// A text field of the selected uploader, for the syntax menus.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Field {
    RequestUrl,
    FileForm,
    Data,
    ResultUrl,
    Thumbnail,
    Deletion,
    Error,
    SyntaxExpression,
    /// A value of Parameters (0), Headers (1) or Arguments (2).
    Value(u8, usize),
}

impl Field {
    fn output(self) -> bool {
        matches!(self, Field::ResultUrl | Field::Thumbnail | Field::Deletion | Field::Error | Field::SyntaxExpression)
    }

    fn id(self) -> Id {
        Id::NULL.with(("cu-field", format!("{self:?}")))
    }
}

#[derive(Clone, Debug, PartialEq)]
enum Menu {
    Method,
    Body,
    TestUploader(Type),
    Tokens(Field),
}

struct SyntaxTest {
    response: String,
    expression: String,
    result: String,
}

pub struct CustomUploadersWin {
    pub requests: Vec<CuRequest>,
    search: String,
    selected: Option<usize>,
    section: usize,
    pub status: String,
    syntax: Option<SyntaxTest>,
    menu: Option<(Popup, Menu)>,
    confirm_clear: bool,
    pub testing: bool,
    /// The last test's answer, for the syntax test.
    pub last_response: Option<lx_core::upload::ResponseView>,
    started: bool,
}

impl Default for CustomUploadersWin {
    fn default() -> Self {
        Self { requests: Vec::new(), search: String::new(), selected: None, section: 0, status: "Changes are applied immediately.".into(), syntax: None, menu: None, confirm_clear: false, testing: false, last_response: None, started: false }
    }
}

impl CustomUploadersWin {
    /// CUVM.Reload: the image uploader's selection (or the first), unless filtered out.
    fn reload(&mut self, s: &Settings) {
        self.selected = if s.destinations.is_empty() { None } else { Some(s.destinations.iter().position(|d| Some(d.name.as_str()) == s.upload_to.as_deref()).unwrap_or(0)) };
    }

    /// The window selects this uploader (after an import or a test).
    pub fn select(&mut self, i: Option<usize>) {
        self.search.clear();
        self.selected = i;
    }

    fn filtered(&self, s: &Settings) -> Vec<usize> {
        (0..s.destinations.len()).filter(|&i| matches_search(&s.destinations[i], &self.search)).collect()
    }

    fn changed(&mut self) {
        self.requests.push(CuRequest::SaveSettings);
    }

    pub fn show(&mut self, ui: &mut egui::Ui, s: &mut Settings, dark: bool) {
        let sx = Sx::of(dark);
        if !self.started {
            self.started = true;
            self.reload(s);
        }
        if self.selected.is_some_and(|i| i >= s.destinations.len()) {
            self.selected = s.destinations.len().checked_sub(1);
        }
        let full = ui.max_rect();
        let p = ui.painter().clone();
        p.rect_filled(full, 0.0, sx.bg_main);
        let modal = self.syntax.is_some() || self.confirm_clear;
        let left = Rect::from_min_size(full.min, vec2(LEFT_W, full.height()));
        ui.add_enabled_ui(!modal, |ui| {
            self.library(ui, &sx, left, s);
            let right = Rect::from_min_max(pos2(left.max.x + 16.0, full.min.y + 12.0), pos2(full.max.x - 16.0, full.max.y - 10.0));
            self.editor(ui, &sx, right, s);
        });
        let had_menu = self.menu.is_some();
        if let Some((tag, a)) = uploadui::popup(ui.ctx(), &mut self.menu, dark) {
            self.chose(tag, a as usize, ui.ctx(), s);
        }
        if self.syntax.is_some() {
            self.syntax_test(ui, &sx, full, had_menu);
        } else if self.confirm_clear {
            self.clear_card(ui, &sx, full, s);
        }
    }

    fn chose(&mut self, tag: Menu, i: usize, ctx: &egui::Context, s: &mut Settings) {
        let Some(sel) = self.selected else {
            if let Menu::TestUploader(t) = tag {
                if let Some(d) = s.destinations.get(i) {
                    let n = d.name.clone();
                    set_selected(s, t, Some(n));
                    self.changed();
                }
            }
            return;
        };
        match tag {
            Menu::Method => {
                if let Some(d) = s.destinations.get_mut(sel) {
                    d.method = METHODS.get(i).copied().unwrap_or("POST").to_string();
                    self.changed();
                }
            }
            Menu::Body => {
                if let Some(d) = s.destinations.get_mut(sel) {
                    set_body(d, i);
                    self.changed();
                }
            }
            Menu::TestUploader(t) => {
                if let Some(d) = s.destinations.get(i) {
                    let n = d.name.clone();
                    set_selected(s, t, Some(n));
                    self.changed();
                }
            }
            Menu::Tokens(f) => {
                let tokens: &[&str] = if f.output() { &OUTPUT_TOKENS } else { &INPUT_TOKENS };
                let Some(token) = tokens.get(i) else { return };
                if f == Field::SyntaxExpression {
                    if let Some(t) = self.syntax.as_mut() {
                        uploadui::insert_at_caret(ctx, f.id(), &mut t.expression, token);
                        t.result = evaluate(&t.response, &t.expression);
                    }
                    return;
                }
                if let Some(text) = s.destinations.get_mut(sel).and_then(|d| field_mut(d, f)) {
                    uploadui::insert_at_caret(ctx, f.id(), text, token);
                    self.changed();
                }
            }
        }
    }

    // ---- Library ----

    fn library(&mut self, ui: &mut egui::Ui, sx: &Sx, r: Rect, s: &mut Settings) {
        let p = ui.painter().clone();
        p.rect_filled(r, 0.0, sx.bg_toolbar);
        p.vline(r.max.x - 0.5, r.y_range(), Stroke::new(1.0, sx.border));
        let inner = r.shrink(10.0).with_max_x(r.max.x - 11.0);
        let filtered = self.filtered(s);
        let count = if self.search.trim().is_empty() {
            format!("{} {}", s.destinations.len(), if s.destinations.len() == 1 { "uploader" } else { "uploaders" })
        } else {
            format!("{} of {}", filtered.len(), s.destinations.len())
        };
        let mut y = inner.min.y;
        p.text(pos2(inner.min.x, y), Align2::LEFT_TOP, "Uploader library", theme::semibold(16.0), sx.text_secondary);
        p.text(pos2(inner.min.x, y + 22.0), Align2::LEFT_TOP, count, theme::semibold(12.0), sx.text_secondary);
        let help = Rect::from_min_size(pos2(inner.max.x - 32.0, y + 4.0), vec2(32.0, 30.0));
        if uploadui::button(ui, sx, help, Id::NULL.with("cu-help"), "", Some("help"), 16.0, false, true).on_hover_text("Custom uploader guide...").clicked() {
            self.requests.push(CuRequest::OpenUrl(GUIDE.into()));
        }
        y += 38.0 + 8.0;
        // Search.
        let sr = Rect::from_min_size(pos2(inner.min.x, y), vec2(inner.width(), DENSE_H));
        let before = self.search.clone();
        uploadui::line_box_from(ui, sx, sr, Id::NULL.with("cu-search"), &mut self.search, "Search uploaders", (29.0, 7.0, 4.0), theme::ui(13.0), true);
        // The box's left padding is 29: the text starts after the icon.
        crate::icons::modern(&p, "search", Rect::from_min_size(pos2(sr.min.x + 9.0, sr.center().y - 7.5), vec2(15.0, 15.0)), 15.0, sx.text_secondary);
        if before != self.search {
            let f = self.filtered(s);
            if self.selected.is_none_or(|i| !f.contains(&i)) {
                self.selected = f.first().copied();
            }
        }
        y += DENSE_H + 8.0;
        // New / Import.
        let half = (inner.width() - 5.0) / 2.0;
        if uploadui::button(ui, sx, Rect::from_min_size(pos2(inner.min.x, y), vec2(half, BUTTON_H)), Id::NULL.with("cu-new"), "New", Some("plus"), 15.0, true, true).clicked() {
            s.destinations.push(new_uploader());
            self.select(Some(s.destinations.len() - 1));
            self.status = "New custom uploader created.".into();
            self.changed();
        }
        if uploadui::button(ui, sx, Rect::from_min_size(pos2(inner.min.x + half + 5.0, y), vec2(half, BUTTON_H)), Id::NULL.with("cu-import"), "Import...", Some("download"), 15.0, false, true).clicked() {
            self.requests.push(CuRequest::Import);
        }
        y += BUTTON_H + 8.0;
        // Bottom buttons.
        let dev = s.app_doc().bool("DevMode");
        let bottom_h = BUTTON_H + 6.0 + BUTTON_H + if dev { 6.0 + BUTTON_H } else { 0.0 };
        let list = Rect::from_min_max(pos2(inner.min.x, y), pos2(inner.max.x, inner.max.y - bottom_h - 8.0));
        let by = list.max.y + 8.0;
        let third = (inner.width() - 8.0) / 3.0;
        let has = self.selected.is_some();
        let icons = [("copy", "Duplicate selected uploader"), ("upload", "Export selected uploader..."), ("trash", "Remove selected uploader")];
        for (i, (icon, tip)) in icons.iter().enumerate() {
            let br = Rect::from_min_size(pos2(inner.min.x + i as f32 * (third + 4.0), by), vec2(third, BUTTON_H));
            if uploadui::button(ui, sx, br, Id::NULL.with(("cu-act", i)), "", Some(icon), 15.0, false, has).on_hover_text(*tip).clicked() {
                if let Some(sel) = self.selected {
                    match i {
                        0 => {
                            let mut copy = s.destinations[sel].clone();
                            // Uploaders are chosen by name: the copy gets one of its own.
                            if !copy.name.is_empty() {
                                let base = copy.name.clone();
                                copy.name = (2..).map(|n| format!("{base} ({n})")).find(|n| !s.destinations.iter().any(|d| &d.name == n)).unwrap_or(base);
                            }
                            s.destinations.push(copy);
                            self.select(Some(s.destinations.len() - 1));
                            self.status = "Custom uploader duplicated.".into();
                            self.changed();
                        }
                        1 => self.requests.push(CuRequest::Export(sel)),
                        _ => {
                            let gone = s.destinations.remove(sel);
                            remove_refs(s, &gone.name);
                            let next = if s.destinations.is_empty() { None } else { Some(sel.min(s.destinations.len() - 1)) };
                            let f = self.filtered(s);
                            self.selected = next.filter(|n| f.contains(n)).or(f.first().copied());
                            self.status = "Custom uploader removed.".into();
                            self.changed();
                        }
                    }
                }
            }
        }
        let any = !s.destinations.is_empty();
        let half2 = (inner.width() - 4.0) / 2.0;
        let y2 = by + BUTTON_H + 6.0;
        if uploadui::button(ui, sx, Rect::from_min_size(pos2(inner.min.x, y2), vec2(half2, BUTTON_H)), Id::NULL.with("cu-expall"), "Export all...", None, 0.0, false, any).clicked() {
            self.requests.push(CuRequest::ExportAll);
        }
        if uploadui::button(ui, sx, Rect::from_min_size(pos2(inner.min.x + half2 + 4.0, y2), vec2(half2, BUTTON_H)), Id::NULL.with("cu-clear"), "Clear all...", None, 0.0, false, any).clicked() {
            self.confirm_clear = true;
        }
        if dev {
            uploadui::button(ui, sx, Rect::from_min_size(pos2(inner.min.x, y2 + BUTTON_H + 6.0), vec2(inner.width(), BUTTON_H)), Id::NULL.with("cu-update"), "Update folder...", None, 0.0, false, false).on_hover_text("Not in LawyerX yet");
        }

        // The list.
        let filtered = self.filtered(s);
        if filtered.is_empty() {
            let msg = if s.destinations.is_empty() { "Create a custom uploader or import an .sxcu file." } else { "No uploaders match this search." };
            let g = p.layout(msg.into(), theme::semibold(12.0), sx.text_secondary, list.width() - 32.0);
            let h = 24.0 + 8.0 + g.size().y;
            let top = list.center().y - h / 2.0;
            crate::icons::modern(&p, "search", Rect::from_min_size(pos2(list.center().x - 12.0, top), vec2(24.0, 24.0)), 24.0, sx.text_secondary);
            p.galley(pos2(list.center().x - g.size().x / 2.0, top + 32.0), g, sx.text_secondary);
            return;
        }
        let mut child = ui.new_child(egui::UiBuilder::new().max_rect(list).id_salt("cu-list"));
        child.set_clip_rect(list);
        egui::ScrollArea::vertical().id_salt("cu-list-scroll").auto_shrink([false, false]).show(&mut child, |ui| {
            for i in filtered {
                let (row, resp) = ui.allocate_exact_size(vec2(list.width(), 6.0 + 29.0 + 6.0 + 2.0), Sense::click());
                let r = row.shrink2(vec2(0.0, 1.0));
                let on = self.selected == Some(i);
                let p = ui.painter();
                if on {
                    uploadui::accent_fill(p, sx, r, 4, 1.0);
                } else if resp.hovered() {
                    p.rect_filled(r, CornerRadius::same(4), sx.control_hover);
                }
                let tile = Rect::from_min_size(pos2(r.min.x + 7.0, r.min.y + 6.0), vec2(29.0, 29.0));
                p.rect_filled(tile, CornerRadius::same(4), sx.bg_panel);
                crate::icons::modern(p, "braces", tile, 15.0, sx.accent_icon);
                let ink = if on { sx.on_accent } else { sx.text_secondary };
                let x = tile.max.x + 8.0;
                let d = &s.destinations[i];
                let w = r.max.x - 7.0 - x;
                p.text(pos2(x, tile.center().y - 1.0), Align2::LEFT_BOTTOM, crate::mainwin::truncate(p, &title_of(d), theme::semibold(13.0), w), theme::semibold(13.0), ink);
                p.text(pos2(x, tile.center().y + 1.0), Align2::LEFT_TOP, crate::mainwin::truncate(p, &host_name(&d.url), theme::semibold(12.0), w), theme::semibold(12.0), ink);
                if resp.clicked() {
                    self.selected = Some(i);
                }
            }
        });
    }

    // ---- Editor ----

    fn editor(&mut self, ui: &mut egui::Ui, sx: &Sx, r: Rect, s: &mut Settings) {
        let p = ui.painter().clone();
        let status_top = r.max.y - 8.0 - 17.0;
        // Status line.
        p.hline(r.x_range(), status_top - 0.5, Stroke::new(1.0, sx.border));
        crate::icons::modern(&p, "circle-check", Rect::from_min_size(pos2(r.min.x + 2.0, status_top + 8.0 + 1.5), vec2(14.0, 14.0)), 14.0, sx.accent_icon);
        p.text(pos2(r.min.x + 2.0 + 14.0 + 7.0, status_top + 8.0 + 8.5), Align2::LEFT_CENTER, &self.status, theme::semibold(12.0), sx.text_secondary);
        let area = Rect::from_min_max(r.min, pos2(r.max.x, status_top - 10.0));
        let Some(sel) = self.selected.filter(|&i| i < s.destinations.len()) else {
            uploadui::card(&p, sx, area, 6);
            let top = area.center().y - (34.0 + 10.0 + 23.0) / 2.0;
            crate::icons::modern(&p, "braces", Rect::from_min_size(pos2(area.center().x - 17.0, top), vec2(34.0, 34.0)), 34.0, sx.text_secondary);
            p.text(pos2(area.center().x, top + 44.0), Align2::CENTER_TOP, "Select an uploader to edit", theme::semibold(17.0), sx.text_secondary);
            return;
        };
        // Title.
        let tile = Rect::from_min_size(area.min, vec2(42.0, 42.0));
        p.rect_filled(tile, CornerRadius::same(6), sx.bg_panel);
        crate::icons::modern(&p, "braces", tile, 21.0, sx.accent_icon);
        let d = &s.destinations[sel];
        let tx = tile.max.x + 10.0;
        p.text(pos2(tx, tile.center().y + 4.0), Align2::LEFT_BOTTOM, crate::mainwin::truncate(&p, &title_of(d), theme::semibold(20.0), area.max.x - tx), theme::semibold(20.0), sx.text_secondary);
        p.text(pos2(tx, tile.center().y + 5.0), Align2::LEFT_TOP, crate::mainwin::truncate(&p, &host_name(&d.url), theme::semibold(12.0), area.max.x - tx), theme::semibold(12.0), sx.text_secondary);
        let sections = [("dashboard", "Overview"), ("send", "Request"), ("braces", "Body"), ("reply", "Response"), ("flask", "Test")];
        let bar = uploadui::section_bar(ui, sx, pos2(area.min.x, tile.max.y + 10.0), Id::NULL.with("cu-sections"), &sections, &mut self.section, true);
        let content = Rect::from_min_max(pos2(area.min.x, bar.max.y + 10.0), area.max);
        let mut child = ui.new_child(egui::UiBuilder::new().max_rect(content).id_salt(("cu-section", self.section)));
        child.set_clip_rect(content.intersect(ui.clip_rect()));
        let w = content.width() - 4.0 - 12.0;
        egui::ScrollArea::vertical().id_salt(("cu-scroll", self.section)).auto_shrink([false, false]).show(&mut child, |ui| {
            ui.spacing_mut().item_spacing = vec2(0.0, 10.0);
            let (t, _) = ui.allocate_exact_size(vec2(w, 27.0), Sense::hover());
            ui.painter().text(t.left_center(), Align2::LEFT_CENTER, sections[self.section].1, theme::semibold(20.0), sx.accent_text);
            match self.section {
                0 => self.overview(ui, sx, w, sel, s),
                1 => self.request(ui, sx, w, sel, s),
                2 => self.body(ui, sx, w, sel, s),
                3 => self.response(ui, sx, w, sel, s),
                _ => self.test(ui, sx, w, s),
            }
        });
    }

    fn card(ui: &mut egui::Ui, sx: &Sx, w: f32, h: f32) -> Rect {
        let (r, _) = ui.allocate_exact_size(vec2(w, h), Sense::hover());
        uploadui::card(ui.painter(), sx, r, 6);
        r
    }

    fn label(p: &egui::Painter, sx: &Sx, at: egui::Pos2, text: &str, size: f32) {
        p.text(at, Align2::LEFT_TOP, text, theme::semibold(size), sx.text_secondary);
    }

    /// A dense one-line box with a syntax menu on right click.
    #[allow(clippy::too_many_arguments)]
    fn field(&mut self, ui: &mut egui::Ui, sx: &Sx, r: Rect, f: Option<Field>, id: Id, value: &mut String, placeholder: &str, mono: bool) -> bool {
        let font = if mono { theme::mono(13.0) } else { theme::ui(13.0) };
        let resp = uploadui::line_box(ui, sx, r, id, value, placeholder, (7.0, 4.0), font, true);
        if let Some(f) = f {
            if resp.secondary_clicked() {
                let tokens: &[&str] = if f.output() { &OUTPUT_TOKENS } else { &INPUT_TOKENS };
                let at = ui.input(|i| i.pointer.interact_pos()).unwrap_or(r.left_bottom());
                let entries = tokens.iter().enumerate().map(|(i, t)| crate::menus::Entry::plain(*t, i as u32)).collect();
                self.menu = Some((Popup::new(Id::NULL.with("cu-tokens"), at, entries), Menu::Tokens(f)));
            }
        }
        resp.changed()
    }

    fn overview(&mut self, ui: &mut egui::Ui, sx: &Sx, w: f32, sel: usize, s: &mut Settings) {
        // Identity.
        let r = Self::card(ui, sx, w, 12.0 + 19.0 + 7.0 + 16.0 + 7.0 + DENSE_H + 12.0);
        let p = ui.painter().clone();
        Self::label(&p, sx, r.min + vec2(12.0, 12.0), "Identity", 14.0);
        Self::label(&p, sx, r.min + vec2(12.0, 12.0 + 19.0 + 7.0), "Name", 12.0);
        let br = Rect::from_min_size(r.min + vec2(12.0, 12.0 + 19.0 + 7.0 + 16.0 + 7.0), vec2(w - 24.0, DENSE_H));
        let old = s.destinations[sel].name.clone();
        let mut name = old.clone();
        if self.field(ui, sx, br, None, Id::NULL.with("cu-name"), &mut name, "Uses the request host when left empty", false) {
            s.destinations[sel].name = name.clone();
            rename_refs(s, &old, &name);
            self.changed();
        }
        // Capabilities.
        let rows = 3.0;
        let r = Self::card(ui, sx, w, 12.0 + 19.0 + 8.0 + rows * 38.0 + (rows - 1.0) * 7.0 + 12.0);
        Self::label(&p, sx, r.min + vec2(12.0, 12.0), "Capabilities", 14.0);
        let cw = (w - 24.0 - 7.0) / 2.0;
        for (i, t) in Type::ALL.iter().enumerate() {
            let (col, row) = (i % 2, i / 2);
            let c = Rect::from_min_size(r.min + vec2(12.0 + col as f32 * (cw + 7.0), 12.0 + 19.0 + 8.0 + row as f32 * 45.0), vec2(cw, 38.0));
            p.rect_filled(c, CornerRadius::same(4), sx.bg_main);
            p.rect_stroke(c, CornerRadius::same(4), Stroke::new(1.0, sx.border), StrokeKind::Inside);
            let mut on = has_type(&s.destinations[sel], *t);
            let mut child = ui.new_child(egui::UiBuilder::new().max_rect(c.shrink2(vec2(9.0, 3.0))).layout(egui::Layout::left_to_right(egui::Align::Center)).id_salt(("cu-type", i)));
            if crate::settingsui::check_box_response(&mut child, sx, t.label(), &mut on, true).clicked() {
                set_type(&mut s.destinations[sel], *t, on);
                self.changed();
            }
        }
        // Endpoint.
        let r = Self::card(ui, sx, w, 12.0 + 19.0 + 2.0 + 16.0 + 12.0);
        crate::icons::modern(&p, "file-path", Rect::from_min_size(pos2(r.min.x + 12.0, r.center().y - 10.0), vec2(20.0, 20.0)), 20.0, sx.accent_icon);
        Self::label(&p, sx, r.min + vec2(12.0 + 20.0 + 10.0, 12.0), "Endpoint", 14.0);
        let url = crate::mainwin::truncate(&p, &s.destinations[sel].url, theme::semibold(12.0), w - 24.0 - 30.0);
        Self::label(&p, sx, r.min + vec2(12.0 + 20.0 + 10.0, 12.0 + 19.0 + 2.0), &url, 12.0);
    }

    fn request(&mut self, ui: &mut egui::Ui, sx: &Sx, w: f32, sel: usize, s: &mut Settings) {
        let r = Self::card(ui, sx, w, 12.0 + 19.0 + 7.0 + 16.0 + 3.0 + DENSE_H + 12.0);
        let p = ui.painter().clone();
        Self::label(&p, sx, r.min + vec2(12.0, 12.0), "Endpoint", 14.0);
        let y = r.min.y + 12.0 + 19.0 + 7.0;
        Self::label(&p, sx, pos2(r.min.x + 12.0, y), "Method", 12.0);
        Self::label(&p, sx, pos2(r.min.x + 12.0 + 120.0 + 7.0, y), "Request URL", 12.0);
        let cr = Rect::from_min_size(pos2(r.min.x + 12.0, y + 19.0), vec2(120.0, DENSE_H));
        let method = s.destinations[sel].method.clone();
        if uploadui::combo_box(ui, sx, cr, Id::NULL.with("cu-method"), &method, true).clicked() {
            let opts: Vec<String> = METHODS.iter().map(|m| m.to_string()).collect();
            self.menu = Some((uploadui::combo_menu(Id::NULL.with("cu-method-menu"), cr, &opts, METHODS.iter().position(|m| *m == method)), Menu::Method));
        }
        let ur = Rect::from_min_max(pos2(cr.max.x + 7.0, cr.min.y), pos2(r.max.x - 12.0, cr.max.y));
        let mut url = s.destinations[sel].url.clone();
        if self.field(ui, sx, ur, Some(Field::RequestUrl), Field::RequestUrl.id(), &mut url, "", true) {
            s.destinations[sel].url = url;
            self.changed();
        }
        let (row, _) = ui.allocate_exact_size(vec2(w, 300.0), Sense::hover());
        let half = (w - 8.0) / 2.0;
        let d = &mut s.destinations[sel];
        let mut changed = self.kv_editor(ui, sx, Rect::from_min_size(row.min, vec2(half, 300.0)), 0, "Parameters", &mut d.query);
        changed |= self.kv_editor(ui, sx, Rect::from_min_size(row.min + vec2(half + 8.0, 0.0), vec2(half, 300.0)), 1, "Headers", &mut d.headers);
        if changed {
            self.changed();
        }
    }

    fn body(&mut self, ui: &mut egui::Ui, sx: &Sx, w: f32, sel: usize, s: &mut Settings) {
        let r = Self::card(ui, sx, w, 12.0 + 16.0 + 5.0 + DENSE_H + 12.0);
        let p = ui.painter().clone();
        Self::label(&p, sx, r.min + vec2(12.0, 12.0), "Body type", 12.0);
        let bi = body_index(&s.destinations[sel]);
        let cr = Rect::from_min_size(r.min + vec2(12.0, 12.0 + 16.0 + 5.0), vec2((w - 24.0).min(360.0), DENSE_H));
        if uploadui::combo_box(ui, sx, cr, Id::NULL.with("cu-body"), BODIES[bi], true).clicked() {
            let opts: Vec<String> = BODIES.iter().map(|b| b.to_string()).collect();
            self.menu = Some((uploadui::combo_menu(Id::NULL.with("cu-body-menu"), cr, &opts, Some(bi)), Menu::Body));
        }
        match bi {
            1 | 2 => {
                let (row, _) = ui.allocate_exact_size(vec2(w, 330.0), Sense::hover());
                let kv_w = if bi == 1 { w - 250.0 - 8.0 } else { w };
                let changed = self.kv_editor(ui, sx, Rect::from_min_size(row.min, vec2(kv_w, 330.0)), 2, "Arguments", &mut s.destinations[sel].arguments);
                if changed {
                    self.changed();
                }
                if bi == 1 {
                    let c = Rect::from_min_size(pos2(row.max.x - 250.0, row.min.y), vec2(250.0, 12.0 + 19.0 + 7.0 + 16.0 + 7.0 + DENSE_H + 7.0 + 48.0 + 12.0));
                    uploadui::card(&p, sx, c, 6);
                    Self::label(&p, sx, c.min + vec2(12.0, 12.0), "Uploaded file", 14.0);
                    Self::label(&p, sx, c.min + vec2(12.0, 12.0 + 19.0 + 7.0), "File form name", 12.0);
                    let fr = Rect::from_min_size(c.min + vec2(12.0, 12.0 + 19.0 + 7.0 + 16.0 + 7.0), vec2(226.0, DENSE_H));
                    let mut ff = match &s.destinations[sel].body {
                        Body::Multipart { file_field } => file_field.clone(),
                        _ => String::new(),
                    };
                    if self.field(ui, sx, fr, Some(Field::FileForm), Field::FileForm.id(), &mut ff, "", true) {
                        s.destinations[sel].body = Body::Multipart { file_field: ff };
                        self.changed();
                    }
                    let g = p.layout("The multipart field name used to send the uploaded file.".into(), theme::ui(12.0), sx.text_secondary, 226.0);
                    p.galley(pos2(fr.min.x, fr.max.y + 7.0), g, sx.text_secondary);
                }
            }
            3 | 4 => {
                let r = Self::card(ui, sx, w, 12.0 + BUTTON_H + 7.0 + 300.0 + 12.0);
                Self::label(&p, sx, pos2(r.min.x + 12.0, r.min.y + 12.0 + (BUTTON_H - 19.0) / 2.0), "Request data", 14.0);
                let mut bx = r.max.x - 12.0;
                let json = bi == 3;
                let mut minify = false;
                if json {
                    let mw = uploadui::button_w(&p, "Minify", None, 10.0, 0.0, 0.0);
                    minify = uploadui::button(ui, sx, Rect::from_min_size(pos2(bx - mw, r.min.y + 12.0), vec2(mw, BUTTON_H)), Id::NULL.with("cu-minify"), "Minify", None, 0.0, false, true).clicked();
                    bx -= mw + 5.0;
                }
                let bw = uploadui::button_w(&p, "Beautify", None, 10.0, 0.0, 0.0);
                let beautify = uploadui::button(ui, sx, Rect::from_min_size(pos2(bx - bw, r.min.y + 12.0), vec2(bw, BUTTON_H)), Id::NULL.with("cu-beautify"), "Beautify", None, 0.0, false, true).clicked();
                let box_r = Rect::from_min_max(pos2(r.min.x + 12.0, r.min.y + 12.0 + BUTTON_H + 7.0), pos2(r.max.x - 12.0, r.max.y - 12.0));
                p.rect_filled(box_r, CornerRadius::same(4), sx.control);
                p.rect_stroke(box_r, CornerRadius::same(4), Stroke::new(1.0, sx.border), StrokeKind::Inside);
                let Body::Text { data, .. } = &mut s.destinations[sel].body else { return };
                let before = data.clone();
                let resp = uploadui::text_area(ui, sx, box_r.shrink(1.0), Field::Data.id(), data, theme::mono(13.0), 7.0, false, false);
                if resp.secondary_clicked() {
                    let at = ui.input(|i| i.pointer.interact_pos()).unwrap_or(box_r.left_top());
                    let entries = INPUT_TOKENS.iter().enumerate().map(|(i, t)| crate::menus::Entry::plain(*t, i as u32)).collect();
                    self.menu = Some((Popup::new(Id::NULL.with("cu-tokens"), at, entries), Menu::Tokens(Field::Data)));
                }
                if beautify || minify {
                    // FormatData: JSON indented or minified, XML indented; a failure goes to the status line.
                    let out = if json {
                        serde_json::from_str::<serde_json::Value>(data).map_err(|e| e.to_string()).and_then(|v| if minify { serde_json::to_string(&v) } else { serde_json::to_string_pretty(&v) }.map_err(|e| e.to_string()))
                    } else {
                        crate::responsewin::xml_format(data).ok_or_else(|| "The XML could not be read.".to_string())
                    };
                    match out {
                        Ok(t) if !data.trim().is_empty() => *data = t,
                        Ok(_) => {}
                        Err(e) => self.status = e,
                    }
                }
                if *data != before {
                    self.changed();
                }
            }
            _ => {
                let r = Self::card(ui, sx, w, 20.0 + 28.0 + 8.0 + 16.0 + 20.0 + 24.0);
                crate::icons::modern(&p, "file-code", Rect::from_min_size(pos2(r.center().x - 14.0, r.min.y + 32.0), vec2(28.0, 28.0)), 28.0, sx.text_secondary);
                p.text(pos2(r.center().x, r.min.y + 32.0 + 28.0 + 8.0), Align2::CENTER_TOP, "This body type has no additional fields.", theme::semibold(12.0), sx.text_secondary);
            }
        }
    }

    fn response(&mut self, ui: &mut egui::Ui, sx: &Sx, w: f32, sel: usize, s: &mut Settings) {
        let p = ui.painter().clone();
        let fields = [(Field::ResultUrl, "Result URL"), (Field::Thumbnail, "Thumbnail URL"), (Field::Deletion, "Deletion URL"), (Field::Error, "Error message")];
        for (f, title) in fields {
            let extra = if f == Field::ResultUrl { 5.0 + BUTTON_H } else { 0.0 };
            let r = Self::card(ui, sx, w, 12.0 + 19.0 + 5.0 + DENSE_H + extra + 12.0);
            Self::label(&p, sx, r.min + vec2(12.0, 12.0), title, 14.0);
            let br = Rect::from_min_size(r.min + vec2(12.0, 12.0 + 19.0 + 5.0), vec2(w - 24.0, DENSE_H));
            let mut v = field_mut(&mut s.destinations[sel], f).cloned().unwrap_or_default();
            if self.field(ui, sx, br, Some(f), f.id(), &mut v, "", true) {
                if let Some(t) = field_mut(&mut s.destinations[sel], f) {
                    *t = v;
                }
                self.changed();
            }
            if f == Field::ResultUrl {
                let label = "Test URL syntax...";
                let bw = uploadui::button_w(&p, label, Some("flask"), 10.0, 15.0, 0.0);
                if uploadui::button(ui, sx, Rect::from_min_size(pos2(r.max.x - 12.0 - bw, br.max.y + 5.0), vec2(bw, BUTTON_H)), Id::NULL.with("cu-syntax"), label, Some("flask"), 15.0, false, true).clicked() {
                    self.open_syntax_test(&s.destinations[sel].result_url.clone());
                    ui.memory_mut(|m| m.request_focus(Field::SyntaxExpression.id()));
                }
            }
        }
    }

    fn test(&mut self, ui: &mut egui::Ui, sx: &Sx, w: f32, s: &mut Settings) {
        let p = ui.painter().clone();
        let cw = (w - 8.0) / 2.0;
        let ch = 12.0 + 19.0 + 7.0 + BUTTON_H + 12.0;
        let (grid, _) = ui.allocate_exact_size(vec2(w, 3.0 * ch + 16.0), Sense::hover());
        let titles: Vec<String> = s.destinations.iter().map(title_of).collect();
        for (i, t) in Type::ALL.iter().enumerate() {
            let (col, row) = (i % 2, i / 2);
            let r = Rect::from_min_size(grid.min + vec2(col as f32 * (cw + 8.0), row as f32 * (ch + 8.0)), vec2(cw, ch));
            uploadui::card(&p, sx, r, 6);
            crate::icons::modern(&p, t.icon(), Rect::from_min_size(r.min + vec2(12.0, 12.0), vec2(18.0, 18.0)), 18.0, sx.accent_icon);
            Self::label(&p, sx, r.min + vec2(12.0 + 18.0 + 8.0, 12.0), t.label(), 14.0);
            let idx = selected_name(s, *t).and_then(|n| s.destinations.iter().position(|d| d.name == n));
            let shown = idx.and_then(|i| titles.get(i)).cloned().unwrap_or_default();
            let tw = uploadui::button_w(&p, "Test", None, 10.0, 0.0, 0.0);
            let y = r.min.y + 12.0 + 19.0 + 7.0;
            let cr = Rect::from_min_max(pos2(r.min.x + 12.0, y + (BUTTON_H - DENSE_H) / 2.0), pos2(r.max.x - 12.0 - tw - 5.0, y + (BUTTON_H + DENSE_H) / 2.0));
            let enabled = !self.testing;
            if uploadui::combo_box(ui, sx, cr, Id::NULL.with(("cu-test-combo", i)), &shown, enabled).clicked() {
                self.menu = Some((uploadui::combo_menu(Id::NULL.with(("cu-test-menu", i)), cr, &titles, idx), Menu::TestUploader(*t)));
            }
            if uploadui::button(ui, sx, Rect::from_min_size(pos2(r.max.x - 12.0 - tw, y), vec2(tw, BUTTON_H)), Id::NULL.with(("cu-test", i)), "Test", None, 0.0, true, enabled && idx.is_some()).clicked() {
                if let Some(i) = idx {
                    self.requests.push(CuRequest::Test(*t, i));
                }
            }
        }
    }

    /// One key/value list (CustomUploaderKeyValueEditor): `which` 0 Parameters, 1 Headers,
    /// 2 Arguments.
    fn kv_editor(&mut self, ui: &mut egui::Ui, sx: &Sx, r: Rect, which: u8, title: &str, rows: &mut Vec<(String, String)>) -> bool {
        let p = ui.painter().clone();
        p.rect_filled(r, CornerRadius::same(4), sx.bg_panel);
        p.rect_stroke(r, CornerRadius::same(4), Stroke::new(1.0, sx.border), StrokeKind::Inside);
        let inner = r.shrink(12.0);
        p.text(pos2(inner.min.x, inner.min.y + 15.0), Align2::LEFT_CENTER, title, theme::semibold(13.0), sx.text_secondary);
        let mut changed = false;
        let add = Rect::from_min_size(pos2(inner.max.x - 30.0, inner.min.y), vec2(30.0, 30.0));
        if uploadui::button(ui, sx, add, Id::NULL.with(("kv-add", which)), "", Some("plus"), 15.0, false, true).on_hover_text("Add").clicked() {
            rows.push((String::new(), String::new()));
            changed = true;
        }
        let list = Rect::from_min_max(pos2(inner.min.x, inner.min.y + 30.0 + 7.0), inner.max);
        let mut child = ui.new_child(egui::UiBuilder::new().max_rect(list).id_salt(("kv-list", which)));
        child.set_clip_rect(list.intersect(ui.clip_rect()));
        let dupes: Vec<bool> = rows.iter().map(|(k, _)| !k.is_empty() && rows.iter().filter(|(x, _)| x == k).count() > 1).collect();
        let mut remove = None;
        egui::ScrollArea::vertical().id_salt(("kv-scroll", which)).auto_shrink([false, false]).show(&mut child, |ui| {
            for (i, (k, v)) in rows.iter_mut().enumerate() {
                let (row, _) = ui.allocate_exact_size(vec2(list.width(), 30.0 + 3.0), Sense::hover());
                let avail = row.width() - 30.0 - 8.0;
                let kr = Rect::from_min_size(row.min, vec2(avail * 0.38, 30.0));
                let vr = Rect::from_min_size(pos2(kr.max.x + 4.0, row.min.y), vec2(avail * 0.62, 30.0));
                let resp = uploadui::line_box(ui, sx, kr, Id::NULL.with(("kv-k", which, i)), k, "Name", (7.0, 4.0), theme::ui(13.0), true);
                if dupes[i] {
                    ui.painter().rect_stroke(kr, CornerRadius::same(4), Stroke::new(1.0, uploadui::CANCEL_RED), StrokeKind::Inside);
                    resp.clone().on_hover_text("Duplicate names are not allowed.");
                }
                changed |= resp.changed();
                let f = Field::Value(which, i);
                let resp = uploadui::line_box(ui, sx, vr, f.id(), v, "Value", (7.0, 4.0), theme::mono(13.0), true);
                changed |= resp.changed();
                if resp.secondary_clicked() {
                    let at = ui.input(|x| x.pointer.interact_pos()).unwrap_or(vr.left_bottom());
                    let entries = INPUT_TOKENS.iter().enumerate().map(|(n, t)| crate::menus::Entry::plain(*t, n as u32)).collect();
                    self.menu = Some((Popup::new(Id::NULL.with("cu-tokens"), at, entries), Menu::Tokens(f)));
                }
                let dr = Rect::from_min_size(pos2(row.max.x - 30.0, row.min.y), vec2(30.0, 30.0));
                if uploadui::button(ui, sx, dr, Id::NULL.with(("kv-del", which, i)), "", Some("trash"), 14.0, false, true).on_hover_text("Remove").clicked() {
                    remove = Some(i);
                }
            }
        });
        if let Some(i) = remove {
            rows.remove(i);
            changed = true;
        }
        changed
    }

    // ---- Syntax test ----

    fn open_syntax_test(&mut self, result_url: &str) {
        let response = match &self.last_response {
            Some(r) => r.body.clone(),
            None => "{\r\n    \"status\": 200,\r\n    \"data\": {\r\n        \"link\": \"https:\\/\\/example.com\\/image.png\"\r\n    }\r\n}".into(),
        };
        let expression = if result_url.is_empty() { "{json:data.link}".to_string() } else { result_url.to_string() };
        let result = evaluate(&response, &expression);
        self.syntax = Some(SyntaxTest { response, expression, result });
    }

    /// `had_menu`: a popup was open this frame (an Escape closed that, not the test).
    fn syntax_test(&mut self, ui: &mut egui::Ui, sx: &Sx, full: Rect, had_menu: bool) {
        let mut close = false;
        let mut menu_at = None;
        let last_url = self.last_response.as_ref().map(|r| r.url.clone());
        egui::Area::new(Id::NULL.with("cu-syntax-test")).order(egui::Order::Foreground).fixed_pos(full.min).fade_in(false).constrain(false).show(ui.ctx(), |ui| {
            ui.set_clip_rect(full);
            ui.allocate_rect(full, Sense::click());
            let p = ui.painter().clone();
            p.rect_filled(full, 0.0, sx.overlay_modal);
            let h = (16.0 + 32.0 + 12.0 + (19.0 + 4.0 + 230.0) + 10.0 + (19.0 + 4.0 + DENSE_H) + 10.0 + (19.0 + 4.0 + 90.0) + 12.0 + BUTTON_H + 16.0).min(600.0).min(full.height() - 20.0);
            let card = Rect::from_center_size(full.center(), vec2(720.0f32.min(full.width() - 20.0), h));
            uploadui::card(&p, sx, card, 6);
            let x = card.min.x + 16.0;
            let w = card.width() - 32.0;
            let mut y = card.min.y + 16.0;
            crate::icons::modern(&p, "flask", Rect::from_min_size(pos2(x, y + 5.5), vec2(21.0, 21.0)), 21.0, sx.accent_icon);
            p.text(pos2(x + 21.0 + 9.0, y + 16.0), Align2::LEFT_CENTER, "Test URL syntax", theme::semibold(19.0), sx.text_secondary);
            if uploadui::button(ui, sx, Rect::from_min_size(pos2(card.max.x - 16.0 - 32.0, y + 1.0), vec2(32.0, 30.0)), Id::NULL.with("cu-st-x"), "", Some("close"), 16.0, false, true).on_hover_text("Close").clicked() {
                close = true;
            }
            y += 32.0 + 12.0;
            let Some(t) = self.syntax.as_mut() else { return };
            p.text(pos2(x, y), Align2::LEFT_TOP, "Response text", theme::semibold(14.0), sx.text_secondary);
            y += 19.0 + 4.0;
            let rr = Rect::from_min_size(pos2(x, y), vec2(w, 230.0));
            p.rect_filled(rr, CornerRadius::same(4), sx.control);
            p.rect_stroke(rr, CornerRadius::same(4), Stroke::new(1.0, sx.border), StrokeKind::Inside);
            let before = (t.response.clone(), t.expression.clone());
            uploadui::text_area(ui, sx, rr.shrink(1.0), Id::NULL.with("cu-st-response"), &mut t.response, theme::mono(13.0), 7.0, false, false);
            y += 230.0 + 10.0;
            p.text(pos2(x, y), Align2::LEFT_TOP, "URL syntax", theme::semibold(14.0), sx.text_secondary);
            y += 19.0 + 4.0;
            let er = Rect::from_min_size(pos2(x, y), vec2(w, DENSE_H));
            let resp = uploadui::line_box(ui, sx, er, Field::SyntaxExpression.id(), &mut t.expression, "", (7.0, 4.0), theme::mono(13.0), true);
            if resp.secondary_clicked() {
                menu_at = Some(ui.input(|i| i.pointer.interact_pos()).unwrap_or(er.left_bottom()));
            }
            y += DENSE_H + 10.0;
            if (t.response.clone(), t.expression.clone()) != before {
                t.result = evaluate_with(&t.response, &t.expression, last_url.as_deref());
            }
            p.text(pos2(x, y), Align2::LEFT_TOP, "Result", theme::semibold(14.0), sx.text_secondary);
            y += 19.0 + 4.0;
            let res = Rect::from_min_size(pos2(x, y), vec2(w, 90.0));
            p.rect_filled(res, CornerRadius::same(4), sx.control);
            p.rect_stroke(res, CornerRadius::same(4), Stroke::new(1.0, sx.border), StrokeKind::Inside);
            uploadui::text_area(ui, sx, res.shrink(1.0), Id::NULL.with("cu-st-result"), &mut t.result, theme::mono(13.0), 7.0, true, true);
            let clicked = uploadui::button_row_right(ui, sx, pos2(card.max.x - 16.0, card.max.y - 16.0 - BUTTON_H), BUTTON_H, 0.0, 84.0, 10.0, "cu-st-close", &[("Close", false, true)]);
            if clicked[0] {
                close = true;
            }
        });
        if let Some(at) = menu_at {
            let entries = OUTPUT_TOKENS.iter().enumerate().map(|(i, t)| crate::menus::Entry::plain(*t, i as u32)).collect();
            self.menu = Some((Popup::new(Id::NULL.with("cu-tokens"), at, entries), Menu::Tokens(Field::SyntaxExpression)));
        }
        if close || (!had_menu && self.menu.is_none() && ui.input(|i| i.key_pressed(egui::Key::Escape))) {
            self.syntax = None;
        }
    }

    fn clear_card(&mut self, ui: &mut egui::Ui, sx: &Sx, full: Rect, s: &mut Settings) {
        let mut answer = None;
        egui::Area::new(Id::NULL.with("cu-clear-confirm")).order(egui::Order::Foreground).fixed_pos(full.min).fade_in(false).constrain(false).show(ui.ctx(), |ui| {
            ui.set_clip_rect(full);
            ui.allocate_rect(full, Sense::click());
            let p = ui.painter().clone();
            p.rect_filled(full, 0.0, sx.overlay_modal);
            let card = Rect::from_center_size(full.center(), vec2(400.0, 18.0 + 28.0 + 12.0 + 20.0 + 18.0 + BUTTON_H + 18.0));
            uploadui::card(&p, sx, card, 6);
            let x = card.min.x + 18.0;
            crate::icons::modern(&p, "help", Rect::from_min_size(pos2(x, card.min.y + 22.0), vec2(20.0, 20.0)), 20.0, sx.accent_icon);
            p.text(pos2(x + 30.0, card.min.y + 32.0), Align2::LEFT_CENTER, "ShareX - Confirmation", theme::semibold(15.0), sx.text_secondary);
            p.text(pos2(x, card.min.y + 18.0 + 28.0 + 12.0), Align2::LEFT_TOP, "Remove all custom uploaders?", theme::ui(13.0), sx.text);
            let c = uploadui::button_row_right(ui, sx, pos2(card.max.x - 18.0, card.max.y - 18.0 - BUTTON_H), BUTTON_H, 8.0, 84.0, 10.0, "cu-clear-btn", &[("Yes", true, true), ("No", false, true)]);
            if c[0] {
                answer = Some(true);
            } else if c[1] || ui.input(|i| i.key_pressed(egui::Key::Escape)) {
                answer = Some(false);
            }
        });
        if let Some(yes) = answer {
            self.confirm_clear = false;
            if yes {
                s.destinations.clear();
                s.upload_to = None;
                s.custom_selected = Selected::default();
                self.selected = None;
                self.status = "All custom uploaders removed.".into();
                self.changed();
            }
        }
    }
}

/// Selections pointing at a removed uploader point at none (the fallback takes over).
fn remove_refs(s: &mut Settings, name: &str) {
    if s.destinations.iter().any(|d| d.name == name) {
        return;
    }
    for t in Type::ALL {
        let own = match t {
            Type::Image => s.upload_to.as_deref(),
            Type::Text => s.custom_selected.text.as_deref(),
            Type::File => s.custom_selected.file.as_deref(),
            Type::Shortener => s.custom_selected.shortener.as_deref(),
            Type::Sharing => s.custom_selected.sharing.as_deref(),
        };
        if own == Some(name) {
            set_selected(s, t, None);
        }
    }
}

fn field_mut(d: &mut Destination, f: Field) -> Option<&mut String> {
    Some(match f {
        Field::RequestUrl => &mut d.url,
        Field::FileForm => match &mut d.body {
            Body::Multipart { file_field } => file_field,
            _ => return None,
        },
        Field::Data => match &mut d.body {
            Body::Text { data, .. } => data,
            _ => return None,
        },
        Field::ResultUrl => &mut d.result_url,
        Field::Thumbnail => &mut d.thumbnail_url,
        Field::Deletion => &mut d.deletion_url,
        Field::Error => &mut d.error_message,
        Field::SyntaxExpression => return None,
        Field::Value(0, i) => &mut d.query.get_mut(i)?.1,
        Field::Value(1, i) => &mut d.headers.get_mut(i)?.1,
        Field::Value(_, i) => &mut d.arguments.get_mut(i)?.1,
    })
}

/// The syntax test's result (CUVM:478-501): "Error" and the message on a failure.
pub fn evaluate(response: &str, expression: &str) -> String {
    evaluate_with(response, expression, None)
}

fn evaluate_with(response: &str, expression: &str, url: Option<&str>) -> String {
    if expression.is_empty() {
        return String::new();
    }
    let view = lx_core::upload::ResponseView { status: 200, headers: Vec::new(), body: response.to_string(), url: url.unwrap_or("https://example.com/upload").to_string() };
    match lx_core::upload::evaluate(expression, &view) {
        Ok(v) => v,
        Err(e) => format!("Error\r\n{e}"),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn dest(name: &str, url: &str) -> Destination {
        Destination { name: name.into(), url: url.into(), ..Default::default() }
    }

    #[test]
    fn titles_fall_back_to_the_host() {
        assert_eq!(title_of(&dest("Mine", "https://x.org")), "Mine");
        assert_eq!(title_of(&dest("", "https://www.i.example.com:8080/upload?x")), "i.example.com");
        assert_eq!(title_of(&dest("", "")), "Name");
        assert_eq!(host_name("not a url"), "not a url");
    }

    #[test]
    fn selections_fall_back_to_the_image_uploader() {
        let mut s = Settings::default();
        s.destinations = vec![dest("A", "https://a.org"), dest("B", "https://b.org")];
        s.upload_to = Some("A".into());
        assert_eq!(destination_for(&s, Type::Text).map(|d| d.name.as_str()), Some("A"));
        set_selected(&mut s, Type::Text, Some("B".into()));
        assert_eq!(destination_for(&s, Type::Text).map(|d| d.name.as_str()), Some("B"));
        s.destinations[1].name = "Bee".into();
        rename_refs(&mut s, "B", "Bee");
        assert_eq!(s.custom_selected.text.as_deref(), Some("Bee"));
        // Typing through another uploader's name does not take its selection.
        s.destinations[1].name = "A".into();
        rename_refs(&mut s, "Bee", "A");
        s.destinations[1].name = "Ax".into();
        rename_refs(&mut s, "A", "Ax");
        assert_eq!(s.upload_to.as_deref(), Some("A"), "A's selection stays with A");
        s.destinations[1].name = "Bee".into();
        set_selected(&mut s, Type::Text, Some("Bee".into()));
        s.destinations.remove(1);
        remove_refs(&mut s, "Bee");
        assert_eq!(s.custom_selected.text, None);
    }

    #[test]
    fn body_types_map_both_ways() {
        let mut d = new_uploader();
        assert_eq!(body_index(&d), 1);
        set_body(&mut d, 3);
        assert_eq!(d.body, Body::Text { content_type: "application/json".into(), data: String::new() });
        if let Body::Text { data, .. } = &mut d.body {
            *data = "{}".into();
        }
        set_body(&mut d, 4);
        assert_eq!(body_index(&d), 4);
        assert!(matches!(&d.body, Body::Text { data, .. } if data == "{}"), "the data survives a switch to XML");
        set_body(&mut d, 5);
        assert_eq!(body_index(&d), 5);
    }

    #[test]
    fn export_leaves_out_defaults_and_keeps_the_first_duplicate() {
        let mut d = dest("", "https://i.example.com/upload");
        assert_eq!(export_sxcu(&d), Err("At least one destination type must be selected before exporting."));
        set_type(&mut d, Type::File, true);
        set_type(&mut d, Type::Image, true);
        d.method = "POST".into();
        d.body = Body::Multipart { file_field: "file".into() };
        d.arguments = vec![("a".into(), "1".into()), ("a".into(), "2".into()), ("".into(), "x".into())];
        d.result_url = "{json:url}".into();
        let text = export_sxcu(&d).unwrap();
        let v: serde_json::Value = serde_json::from_str(&text).unwrap();
        assert_eq!(v["DestinationType"], "ImageUploader, FileUploader");
        assert_eq!(v["Body"], "MultipartFormData");
        assert_eq!(v["Arguments"], serde_json::json!({ "a": "1" }));
        assert_eq!(v["FileFormName"], "file");
        assert!(v.get("Name").is_none() && v.get("Headers").is_none() && v.get("ThumbnailURL").is_none());
        // And LawyerX reads it back.
        let (back, _) = lx_core::upload::import_sxcu(&text).unwrap();
        assert_eq!(back.url, d.url);
        assert_eq!(back.result_url, "{json:url}");
        assert_eq!(export_sxcu(&dest("x", "")), Err("Request URL must be configured before exporting."));
    }

    #[test]
    fn search_and_syntax_test() {
        let d = dest("", "https://Catbox.moe/user/api.php");
        assert!(matches_search(&d, "CATBOX") && matches_search(&d, "api.php") && !matches_search(&d, "imgur"));
        assert_eq!(evaluate("{\"data\":{\"link\":\"https://x.org/a.png\"}}", "{json:data.link}"), "https://x.org/a.png");
        assert!(evaluate("{}", "{json:data.link}").starts_with("Error\r\n"));
    }
}
