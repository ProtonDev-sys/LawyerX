//! ShareX's AfterUploadWindow (ShareX/Presentation/AfterUpload): the finished upload's link in
//! ShareX's clipboard formats, a preview, and buttons to copy or open it. Spec section 10.

use crate::sx::Sx;
use crate::theme;
use crate::uploadui::{self, BUTTON_H, HEADER_H};
use crate::uploadwins::Record;
use egui::{pos2, vec2, Align2, Color32, CornerRadius, Id, Rect, Sense};
use lx_core::Bitmap;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::{Duration, Instant};

pub const SIZE: (f32, f32) = (940.0, 580.0);
pub const MIN: (f32, f32) = (760.0, 460.0);

#[derive(Clone, Debug, PartialEq)]
pub struct Format {
    pub group: String,
    pub description: String,
    pub text: String,
}

#[derive(Clone, Debug, PartialEq)]
pub enum Action {
    CopyText(String),
    CopyImage(Arc<Bitmap>),
    Open(String),
    ShowInFolder(PathBuf),
    Close,
}

/// FileHelpers.IsImageFile on the URL (its path's extension).
pub fn is_image_url(url: &str) -> bool {
    let path = url.split(['?', '#']).next().unwrap_or("");
    let ext = path.rsplit('/').next().and_then(|n| n.rsplit_once('.')).map(|(_, e)| e.to_ascii_lowercase()).unwrap_or_default();
    matches!(ext.as_str(), "jpg" | "jpeg" | "png" | "gif" | "bmp" | "ico" | "webp")
}

/// UploadInfoParser.Parse's `$` variables (the name pattern tokens it runs first are left as
/// written).
pub fn parse(pattern: &str, r: &Record) -> String {
    let file_path = r.file_path.as_ref().map(|p| p.to_string_lossy().into_owned()).unwrap_or_default();
    let result = if !r.shortened_url.is_empty() { r.shortened_url.clone() } else if !r.url.is_empty() { r.url.clone() } else { file_path.clone() };
    let folder = r.file_path.as_ref().and_then(|p| p.parent()).map(|d| d.to_string_lossy().into_owned()).unwrap_or_default();
    let folder_name = r.file_path.as_ref().and_then(|p| p.parent()).and_then(|d| d.file_name()).map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
    let stem = Path::new(&r.file_name).file_stem().map(|s| s.to_string_lossy().into_owned()).unwrap_or_default();
    pattern
        .replace("$result", &result)
        .replace("$url", &r.url)
        .replace("$shorturl", &r.shortened_url)
        .replace("$thumbnailurl", &r.thumbnail_url)
        .replace("$deletionurl", &r.deletion_url)
        .replace("$filenamenoext", &stem)
        .replace("$filename", &r.file_name)
        .replace("$filepath", &file_path)
        .replace("$folderpath", &folder)
        .replace("$foldername", &folder_name)
}

/// `file:///C:/a%20b.png` for a file that exists (AU.cs:149-164).
fn file_uri(p: &Path) -> String {
    if !p.exists() {
        return String::new();
    }
    let s = p.to_string_lossy().replace('\\', "/");
    let mut out = String::from("file:///");
    for c in s.chars() {
        match c {
            ' ' => out.push_str("%20"),
            '%' => out.push_str("%25"),
            '#' => out.push_str("%23"),
            c => out.push(c),
        }
    }
    out
}

/// AU.cs:85-147: LinkFormatEnum in order, empty ones and (for non-image URLs) the six image
/// formats left out; then the custom ClipboardContentFormats for image URLs.
pub fn formats(r: &Record, custom: &[(String, String)]) -> Vec<Format> {
    let image = is_image_url(&r.url);
    let path = r.file_path.clone().unwrap_or_default();
    let local = r.file_path.as_ref().map(|p| p.to_string_lossy().into_owned()).unwrap_or_default();
    let rows: [(&str, &str, bool, String); 11] = [
        ("Links", "Full URL", false, r.url.clone()),
        ("Forums", "Full Image for Forums", true, parse("[img]$url[/img]", r)),
        ("HTML", "Full Image as HTML", true, parse("<img src=\"$url\">", r)),
        ("Wiki", "Full Image for Wiki", true, parse("[$url]", r)),
        ("Links", "Shortened URL", false, r.shortened_url.clone()),
        ("Forums", "Linked Thumbnail for Forums", true, parse("[url=$url][img]$thumbnailurl[/img][/url]", r)),
        ("HTML", "Linked Thumbnail as HTML", true, parse("<a href=\"$url\"><img src=\"$thumbnailurl\"></a>", r)),
        ("Wiki", "Linked Thumbnail for Wiki", true, parse("[$url $thumbnailurl]", r)),
        ("Links", "Thumbnail", false, r.thumbnail_url.clone()),
        ("Local", "Local File path", false, local),
        ("Local", "Local File path as URI", false, if r.file_path.is_some() { file_uri(&path) } else { String::new() }),
    ];
    let mut out: Vec<Format> = rows
        .into_iter()
        .filter(|(_, _, img, text)| (image || !img) && !text.is_empty())
        .map(|(g, d, _, text)| Format { group: g.into(), description: d.into(), text })
        .collect();
    if image {
        for (description, pattern) in custom {
            let text = parse(pattern, r);
            if !text.is_empty() {
                out.push(Format { group: "Custom".into(), description: description.clone(), text });
            }
        }
    }
    out
}

pub struct AfterUploadWin {
    pub record: Record,
    pub formats: Vec<Format>,
    pub preview: Option<Arc<Bitmap>>,
    selected: usize,
    tex: Option<egui::TextureHandle>,
    /// AutoCloseAfterUploadForm: closed 60 s after it opened.
    close_at: Option<Instant>,
}

impl AfterUploadWin {
    pub fn new(record: Record, custom: &[(String, String)], preview: Option<Arc<Bitmap>>, auto_close: bool) -> Self {
        let formats = formats(&record, custom);
        Self { record, formats, preview, selected: 0, tex: None, close_at: auto_close.then(|| Instant::now() + Duration::from_secs(60)) }
    }

    /// The title: "ShareX - After upload - {file path or name}".
    pub fn title(&self) -> String {
        let shown = match &self.record.file_path {
            Some(p) if p.exists() => p.to_string_lossy().into_owned(),
            _ => self.record.file_name.clone(),
        };
        format!("LawyerX - After upload - {shown}")
    }

    fn file(&self) -> Option<&PathBuf> {
        self.record.file_path.as_ref().filter(|p| p.exists())
    }

    pub fn show(&mut self, ui: &mut egui::Ui, sx: &Sx) -> Vec<Action> {
        let mut actions = Vec::new();
        if let Some(at) = self.close_at {
            let now = Instant::now();
            if now >= at {
                return vec![Action::Close];
            }
            ui.ctx().request_repaint_after(at - now);
        }
        let full = ui.max_rect();
        let p = ui.painter().clone();
        p.rect_filled(full, 0.0, sx.bg_main);
        let result = if self.record.url.is_empty() { self.record.file_name.clone() } else { self.record.url.clone() };
        uploadui::header(&p, sx, full, "circle-check", "Upload complete", Some(&result));
        let body = Rect::from_min_max(pos2(full.min.x + 18.0, full.min.y + HEADER_H + 14.0), pos2(full.max.x - 18.0, full.max.y - 18.0));
        let row_top = body.max.y - BUTTON_H;
        let right = Rect::from_min_max(pos2(body.max.x - 380.0, body.min.y), pos2(body.max.x, row_top - 10.0));
        let left = Rect::from_min_max(body.min, pos2(right.min.x - 14.0, row_top - 10.0));

        // Formats.
        uploadui::card(&p, sx, left, 6);
        let band = Rect::from_min_size(left.min + vec2(8.0, 8.0), vec2(left.width() - 16.0, 31.0));
        p.rect_filled(band, CornerRadius::same(6), sx.bg_toolbar);
        crate::icons::modern(&p, "link", Rect::from_min_size(pos2(band.min.x + 10.0, band.center().y - 8.0), vec2(16.0, 16.0)), 16.0, sx.accent_icon);
        p.text(pos2(band.min.x + 10.0 + 16.0 + 7.0, band.center().y), Align2::LEFT_CENTER, "Clipboard formats", theme::semibold(13.0), sx.text_secondary);
        let list = Rect::from_min_max(pos2(left.min.x + 8.0, band.max.y + 6.0), pos2(left.max.x - 8.0, left.max.y - 8.0));
        let row_h = 6.0 + 14.0 + 1.0 + 17.0 + 6.0;
        let mut double = false;
        // A ListBox: it scrolls when the formats do not fit.
        let mut child = ui.new_child(egui::UiBuilder::new().max_rect(list).id_salt("au-list"));
        child.set_clip_rect(list.intersect(ui.clip_rect()));
        let selected = &mut self.selected;
        egui::ScrollArea::vertical().id_salt("au-list-scroll").auto_shrink([false, false]).show(&mut child, |ui| {
        ui.spacing_mut().item_spacing = vec2(0.0, 0.0);
        let clip = ui.painter().clone();
        for (i, f) in self.formats.iter().enumerate() {
            let (slot, resp) = ui.allocate_exact_size(vec2(list.width(), row_h + 2.0), Sense::click());
            let r = Rect::from_min_size(pos2(slot.min.x, slot.min.y + 1.0), vec2(slot.width(), row_h));
            if resp.clicked() {
                *selected = i;
            }
            if resp.double_clicked() {
                *selected = i;
                double = true;
            }
            let on = *selected == i;
            if on {
                uploadui::accent_fill(&clip, sx, r, 4, 1.0);
            } else if resp.hovered() {
                clip.rect_filled(r, CornerRadius::same(4), sx.control_hover);
            }
            let ink = if on { sx.on_accent } else { sx.text_secondary };
            let x = r.min.x + 8.0;
            clip.text(pos2(x, r.min.y + 6.0), Align2::LEFT_TOP, &f.group, theme::semibold(11.0), ink.gamma_multiply(0.8));
            let d = crate::mainwin::truncate(&clip, &f.description, theme::semibold(13.0), 130.0);
            clip.text(pos2(x, r.min.y + 6.0 + 14.0 + 1.0), Align2::LEFT_TOP, d, theme::semibold(13.0), ink);
            let tx = x + 130.0 + 10.0;
            let t = crate::mainwin::truncate(&clip, &f.text, theme::mono(12.0), r.max.x - 8.0 - tx);
            clip.text(pos2(tx, r.center().y), Align2::LEFT_CENTER, t, theme::mono(12.0), ink);
            if resp.hovered() {
                resp.on_hover_text(&f.text);
            }
        }
        });

        // Preview.
        uploadui::card(&p, sx, right, 6);
        let inside = right.shrink(1.0);
        match &self.preview {
            Some(b) => {
                uploadui::checker(&p, sx, inside, 6);
                let tex = self.tex.get_or_insert_with(|| uploadui::texture(ui.ctx(), "after-upload-preview", b, 2048));
                let img = uploadui::fit(inside.shrink(10.0), tex.resolution_vec2());
                p.image(tex.id(), img, Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0)), Color32::WHITE);
                uploadui::size_badge(&p, inside, &format!("{} \u{d7} {}", b.width(), b.height()));
                ui.interact(inside, Id::NULL.with("au-preview"), Sense::hover()).on_hover_text("Image viewer: Not in LawyerX yet");
            }
            None => {
                let g = p.layout_no_wrap("No image preview available".into(), theme::semibold(13.0), sx.text_secondary);
                let top = inside.center().y - (48.0 + 8.0 + g.size().y) / 2.0;
                crate::icons::modern(&p, "link", Rect::from_min_size(pos2(inside.center().x - 24.0, top), vec2(48.0, 48.0)), 48.0, sx.text.gamma_multiply(0.45));
                p.galley(pos2(inside.center().x - g.size().x / 2.0, top + 56.0), g, sx.text_secondary);
            }
        }

        // Buttons.
        let file = self.file().cloned();
        let icons: [(&str, &str, bool); 5] = [
            ("image", "Copy image", self.preview.is_some()),
            ("copy", "Copy selected format", !self.formats.is_empty()),
            ("external-link", "Open link", !self.record.url.is_empty()),
            ("file", "Open file", file.is_some()),
            ("folder", "Open containing folder", file.is_some()),
        ];
        for (i, (icon, tip, enabled)) in icons.iter().enumerate() {
            let r = Rect::from_min_size(pos2(body.min.x + i as f32 * (40.0 + 6.0), row_top), vec2(40.0, BUTTON_H));
            let resp = uploadui::button(ui, sx, r, Id::NULL.with(("au-b", i)), "", Some(icon), 15.0, false, *enabled).on_hover_text(*tip);
            if resp.clicked() {
                match i {
                    0 => actions.extend(self.preview.clone().map(Action::CopyImage)),
                    1 => actions.extend(self.copy_selected()),
                    2 => actions.push(Action::Open(self.record.url.clone())),
                    3 => actions.extend(file.clone().map(|f| Action::Open(f.to_string_lossy().into_owned()))),
                    _ => actions.extend(file.clone().map(Action::ShowInFolder)),
                }
            }
        }
        if double {
            actions.extend(self.copy_selected());
        }
        let close = uploadui::button_row_right(ui, sx, pos2(body.max.x, row_top), BUTTON_H, 0.0, 96.0, 12.0, "au-close", &[("Close", false, true)]);
        let (esc, _) = uploadui::keys(ui);
        if close[0] || esc {
            actions.push(Action::Close);
        }
        actions
    }

    /// AU.cs:265-274: the selected format, else the first.
    fn copy_selected(&self) -> Option<Action> {
        self.formats.get(self.selected).or(self.formats.first()).map(|f| Action::CopyText(f.text.clone())).filter(|a| !matches!(a, Action::CopyText(t) if t.is_empty()))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn rec(url: &str) -> Record {
        Record { url: url.into(), thumbnail_url: "https://i.x.org/t.png".into(), file_name: "Shot.png".into(), ..Default::default() }
    }

    #[test]
    fn image_links_get_every_format() {
        let f = formats(&rec("https://i.x.org/a.png"), &[("Markdown".into(), "![]($url)".into())]);
        let names: Vec<&str> = f.iter().map(|f| f.description.as_str()).collect();
        assert_eq!(names, ["Full URL", "Full Image for Forums", "Full Image as HTML", "Full Image for Wiki", "Linked Thumbnail for Forums", "Linked Thumbnail as HTML", "Linked Thumbnail for Wiki", "Thumbnail", "Markdown"]);
        assert_eq!(f[1].text, "[img]https://i.x.org/a.png[/img]");
        assert_eq!(f[4].text, "[url=https://i.x.org/a.png][img]https://i.x.org/t.png[/img][/url]");
        assert_eq!(f[8].group, "Custom");
    }

    #[test]
    fn other_links_skip_the_image_formats() {
        let f = formats(&rec("https://x.org/file.zip?dl=1"), &[("Markdown".into(), "![]($url)".into())]);
        let names: Vec<&str> = f.iter().map(|f| f.description.as_str()).collect();
        assert_eq!(names, ["Full URL", "Thumbnail"]);
        assert!(is_image_url("https://x.org/a.JPG?w=2"));
    }

    #[test]
    fn copying_takes_the_selected_row() {
        let w = AfterUploadWin::new(rec("https://i.x.org/a.png"), &[], None, false);
        assert_eq!(w.copy_selected(), Some(Action::CopyText("https://i.x.org/a.png".into())));
        assert_eq!(w.title(), "LawyerX - After upload - Shot.png");
    }
}
