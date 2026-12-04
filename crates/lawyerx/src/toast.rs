//! ShareX's toast notification window (ShareX/Presentation/Notification/NotificationWindow):
//! the capture fitted into the task's toast size with a 1 px accent border, or a text card
//! for messages; on hover a caption along the top and the action buttons along the bottom;
//! left, right and middle click run the task's chosen actions; it fades out after its
//! duration unless the pointer rests on it. Spec: docs/port/small-windows-spec.md section 3.
//!
//! LawyerX differences: the window is the card itself with the system's shadow (the surface
//! has no see-through pixels for ShareX's drawn 14 px shadow), and the toast shows at once
//! and fills in the link or file when they are ready, rather than waiting for the upload.
//! It never takes keyboard focus and is hidden from screen capture.

use crate::editor::Gpu;
use crate::pipeline::Capture;
use crate::sx::Sx;
use crate::theme;
use egui::text::{LayoutJob, TextFormat, TextWrapping};
use egui::{pos2, vec2, Color32, CornerRadius, Rect as ERect, Sense, Stroke, StrokeKind, TextureId};
use std::path::PathBuf;
use std::time::{Duration, Instant};

/// ShareX's ToastClickAction.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ClickAction {
    CloseNotification,
    AnnotateImage,
    CopyImageToClipboard,
    CopyFile,
    CopyFilePath,
    CopyUrl,
    OpenFile,
    OpenFolder,
    OpenUrl,
    Upload,
    PinToScreen,
    DeleteFile,
}

impl ClickAction {
    pub fn parse(s: &str) -> Self {
        use ClickAction::*;
        match s {
            "AnnotateImage" => AnnotateImage,
            "CopyImageToClipboard" => CopyImageToClipboard,
            "CopyFile" => CopyFile,
            "CopyFilePath" => CopyFilePath,
            "CopyUrl" => CopyUrl,
            "OpenFile" => OpenFile,
            "OpenFolder" => OpenFolder,
            "OpenUrl" => OpenUrl,
            "Upload" => Upload,
            "PinToScreen" => PinToScreen,
            "DeleteFile" => DeleteFile,
            _ => CloseNotification,
        }
    }

    /// ToastClickAction_* names.
    pub fn name(self) -> &'static str {
        use ClickAction::*;
        match self {
            CloseNotification => "Close notification",
            AnnotateImage => "Edit image",
            CopyImageToClipboard => "Copy image",
            CopyFile => "Copy file",
            CopyFilePath => "Copy file path",
            CopyUrl => "Copy link",
            OpenFile => "Open file",
            OpenFolder => "Open folder",
            OpenUrl => "Open link",
            Upload => "Upload file",
            PinToScreen => "Pin to screen",
            DeleteFile => "Delete file locally",
        }
    }

    /// NotificationActionButton.GetDefaultIcon.
    pub fn icon(self) -> &'static str {
        use ClickAction::*;
        match self {
            AnnotateImage => "annotate",
            CopyImageToClipboard => "copy",
            CopyFile => "files",
            CopyFilePath => "clipboard",
            CopyUrl => "link",
            OpenFile | OpenUrl => "external-link",
            OpenFolder => "folder-open",
            Upload => "upload",
            PinToScreen => "pin",
            DeleteFile => "trash",
            CloseNotification => "close",
        }
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct Button {
    pub action: ClickAction,
    pub label: Option<String>,
    pub icon: Option<String>,
    pub dismiss: bool,
}

/// ImageContentAlignment.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Placement {
    TopLeft,
    TopCenter,
    TopRight,
    MiddleLeft,
    MiddleCenter,
    MiddleRight,
    BottomLeft,
    BottomCenter,
    BottomRight,
}

impl Placement {
    pub fn parse(s: &str) -> Self {
        use Placement::*;
        match s {
            "TopLeft" => TopLeft,
            "TopCenter" => TopCenter,
            "TopRight" => TopRight,
            "MiddleLeft" => MiddleLeft,
            "MiddleCenter" => MiddleCenter,
            "MiddleRight" => MiddleRight,
            "BottomLeft" => BottomLeft,
            "BottomCenter" => BottomCenter,
            _ => BottomRight,
        }
    }
}

#[derive(Clone, Debug, PartialEq)]
pub enum MonitorChoice {
    Active,
    Primary,
    Specific(String),
}

/// A task's toast settings (TaskSettings.GeneralSettings, TaskSettings.cs:312-325), taken
/// when the toast is made.
#[derive(Clone, Debug, PartialEq)]
pub struct ToastConfig {
    pub duration: f32,
    pub fade: f32,
    pub placement: Placement,
    pub monitor: MonitorChoice,
    pub size: (f32, f32),
    pub left: ClickAction,
    pub right: ClickAction,
    pub middle: ClickAction,
    pub button_size: f32,
    pub buttons: Vec<Button>,
    pub auto_hide: bool,
    pub off_on_fullscreen: bool,
}

impl Default for ToastConfig {
    fn default() -> Self {
        let b = |action| Button { action, label: None, icon: None, dismiss: true };
        Self {
            duration: 3.0,
            fade: 1.0,
            placement: Placement::BottomRight,
            monitor: MonitorChoice::Active,
            size: (400.0, 300.0),
            left: ClickAction::OpenUrl,
            right: ClickAction::CloseNotification,
            middle: ClickAction::AnnotateImage,
            button_size: 40.0,
            buttons: vec![b(ClickAction::CopyImageToClipboard), b(ClickAction::AnnotateImage), b(ClickAction::PinToScreen), b(ClickAction::Upload)],
            auto_hide: true,
            off_on_fullscreen: false,
        }
    }
}

impl ToastConfig {
    pub fn of(doc: &crate::tasksettings::TaskDoc) -> Self {
        let g = |k: &str| format!("GeneralSettings.{k}");
        let size = doc.get(&g("ToastWindowSize")).and_then(|v| {
            if let Some(s) = v.as_str() {
                let mut it = s.split(',').map(|x| x.trim().parse::<f32>().ok());
                Some((it.next()??, it.next()??))
            } else {
                Some((v.get("Width")?.as_f64()? as f32, v.get("Height")?.as_f64()? as f32))
            }
        });
        let monitor = match doc.str(&g("ToastWindowMonitor")) {
            "PrimaryMonitor" => MonitorChoice::Primary,
            "SpecificMonitor" if !doc.str(&g("ToastWindowMonitorDeviceName")).is_empty() => MonitorChoice::Specific(doc.str(&g("ToastWindowMonitorDeviceName")).to_string()),
            "SpecificMonitor" => MonitorChoice::Primary,
            _ => MonitorChoice::Active,
        };
        let buttons = match doc.get(&g("ToastWindowButtons")).and_then(|v| v.as_array()) {
            Some(list) => list
                .iter()
                .filter(|b| b.is_object())
                .map(|b| Button {
                    action: ClickAction::parse(b.get("Action").and_then(|a| a.as_str()).unwrap_or("")),
                    label: b.get("Label").and_then(|l| l.as_str()).filter(|l| !l.trim().is_empty()).map(String::from),
                    icon: b.get("Icon").and_then(|l| l.as_str()).filter(|l| !l.trim().is_empty()).map(String::from),
                    dismiss: b.get("DismissNotification").and_then(|d| d.as_bool()).unwrap_or(true),
                })
                .collect(),
            None => ToastConfig::default().buttons,
        };
        Self {
            duration: doc.num(&g("ToastWindowDuration")).clamp(0.0, 3600.0) as f32,
            fade: doc.num(&g("ToastWindowFadeDuration")).clamp(0.0, 3600.0) as f32,
            placement: Placement::parse(doc.str(&g("ToastWindowPlacement"))),
            monitor,
            size: size.unwrap_or((0.0, 0.0)),
            left: ClickAction::parse(doc.str(&g("ToastWindowLeftClickAction"))),
            right: ClickAction::parse(doc.str(&g("ToastWindowRightClickAction"))),
            middle: ClickAction::parse(doc.str(&g("ToastWindowMiddleClickAction"))),
            button_size: doc.num(&g("ToastWindowButtonSize")) as f32,
            buttons,
            auto_hide: doc.bool(&g("ToastWindowAutoHide")),
            off_on_fullscreen: doc.bool("GeneralSettings.DisableNotificationsOnFullscreen"),
        }
    }

    /// NW.cs:113-130: nothing shows without a duration or fade, or with no size.
    pub fn shows(&self) -> bool {
        (self.duration > 0.0 || self.fade > 0.0) && self.size.0 > 0.0 && self.size.1 > 0.0
    }

    pub fn button_px(&self) -> f32 {
        self.button_size.clamp(16.0, 128.0)
    }
}

pub struct Toast {
    /// The image (absent for a message).
    pub capture: Option<Capture>,
    pub tex: Option<TextureId>,
    pub title: String,
    /// A message, or what an error said.
    pub message: Option<String>,
    pub copied: bool,
    pub saved: Option<PathBuf>,
    pub error: Option<String>,
    /// An upload of this capture is in progress (the toast waits for it).
    pub uploading: bool,
    /// Link from a finished upload, or text read from the area.
    pub link: Option<String>,
    pub link_copied: bool,
    /// The text shown instead of the link (BalloonTipContentFormat).
    pub text_override: Option<String>,
    /// Which capture this card is for.
    pub seq: u64,
    /// Set for a recording: its file, length, and whether it is a GIF.
    pub video: Option<(PathBuf, Duration, bool)>,
    pub config: ToastConfig,
    /// When the duration started (again after an upload finishes).
    pub shown_at: Instant,
    pub fade_from: Option<Instant>,
    pub hovered: bool,
    /// The card size the content needs, in points (text cards measure their text).
    pub want: Option<(f32, f32)>,
    /// A file drag already started from this press.
    pub drag_sent: bool,
}

impl Toast {
    pub fn new(capture: Option<Capture>, config: ToastConfig, seq: u64) -> Self {
        Self {
            capture,
            tex: None,
            title: "LawyerX - Task completed".into(),
            message: None,
            copied: false,
            saved: None,
            error: None,
            uploading: false,
            link: None,
            text_override: None,
            link_copied: false,
            seq,
            video: None,
            config,
            shown_at: Instant::now(),
            fade_from: None,
            hovered: false,
            want: None,
            drag_sent: false,
        }
    }

    /// The file this toast is about (`FilePath`).
    pub fn file(&self) -> Option<&PathBuf> {
        self.video.as_ref().map(|v| &v.0).or(self.saved.as_ref())
    }

    /// The URL (`URL`): a link from an upload, not text read from an area.
    pub fn url(&self) -> Option<&str> {
        self.link.as_deref().filter(|l| l.starts_with("http://") || l.starts_with("https://"))
    }

    /// The text under the title: the result (link, else file), else what is going on.
    pub fn text(&self) -> String {
        if let Some(e) = &self.error {
            return e.clone();
        }
        if let Some(m) = &self.message {
            return m.clone();
        }
        if let Some(t) = self.text_override.as_ref().filter(|_| self.link.is_some()) {
            return t.clone();
        }
        if let Some(link) = &self.link {
            return if self.link_copied { format!("{link} (copied)") } else { link.clone() };
        }
        if self.uploading {
            return "Uploading...".into();
        }
        if let Some(p) = self.file() {
            return p.display().to_string();
        }
        match &self.capture {
            Some(c) if self.copied => format!("{} x {} copied to clipboard", c.bitmap.width(), c.bitmap.height()),
            Some(c) => format!("{} x {}", c.bitmap.width(), c.bitmap.height()),
            None => String::new(),
        }
    }

    /// Text mode: no image (messages and errors).
    pub fn text_mode(&self) -> bool {
        self.capture.is_none()
    }

    pub fn can_run(&self, action: ClickAction) -> bool {
        can_run(action, self.file().map(|p| p.to_string_lossy().into_owned()).as_deref(), self.capture.is_some(), self.url())
    }
}

const IMAGE_EXTS: [&str; 7] = ["jpg", "jpeg", "png", "gif", "bmp", "ico", "webp"];

fn image_path(p: &str) -> bool {
    let l = p.to_ascii_lowercase();
    IMAGE_EXTS.iter().any(|e| l.ends_with(&format!(".{e}")))
}

/// NW.cs:725-743. The file is not checked for existence, as in ShareX.
pub fn can_run(action: ClickAction, file: Option<&str>, image: bool, url: Option<&str>) -> bool {
    use ClickAction::*;
    let has_file = file.is_some_and(|f| !f.trim().is_empty());
    let image_in_memory = !has_file && image;
    let image_file = file.is_some_and(image_path);
    match action {
        CloseNotification => true,
        AnnotateImage | CopyImageToClipboard | PinToScreen => image_file || image_in_memory,
        Upload => has_file || image_in_memory,
        CopyFile | CopyFilePath | OpenFile | OpenFolder | DeleteFile => has_file,
        CopyUrl | OpenUrl => has_file || url.is_some_and(|u| !u.trim().is_empty()),
    }
}

/// The card size in points: the image fitted into the toast size (never enlarged) plus the
/// border; a text card is 240 to 520 wide and as tall as its text (measured when drawn).
pub fn card_size(image: Option<(u32, u32)>, config: &ToastConfig, text_h: Option<f32>) -> (f32, f32) {
    match image {
        Some(px) => {
            let (w, h) = image_size(px, config);
            // The action bar takes part in the layout, so a small image's card grows to hold
            // its buttons (they wrap to the card's width).
            let n = config.buttons.len();
            let bar_h = if n == 0 {
                0.0
            } else {
                let slot = config.button_px() + 6.0;
                let per_row = ((w - 12.0) / slot).floor().max(1.0) as usize;
                n.div_ceil(per_row) as f32 * slot + 12.0
            };
            (w + 2.0, h.max(bar_h) + 2.0)
        }
        None => (config.size.0.clamp(240.0, 520.0), text_h.unwrap_or(16.0 + 42.0 + 16.0) + 2.0),
    }
}

/// The image fitted into the toast size, never enlarged, in whole points.
pub fn image_size((w, h): (u32, u32), config: &ToastConfig) -> (f32, f32) {
    let (w, h) = (w.max(1) as f32, h.max(1) as f32);
    let s = (config.size.0 / w).min(config.size.1 / h).min(1.0);
    ((w * s).round().max(1.0), (h * s).round().max(1.0))
}

/// NW.cs:332-390, in pixels on the work area. The card is the window here (no shadow
/// margin), so its edge sits `offset` from the work area's edge; centre placements ignore it.
pub fn place(work: lx_core::Rect, size: (i32, i32), placement: Placement) -> (i32, i32) {
    use Placement::*;
    let offset = 5;
    let (w, h) = size;
    let x = match placement {
        TopLeft | MiddleLeft | BottomLeft => work.x + offset,
        TopCenter | MiddleCenter | BottomCenter => work.x + (work.w - w) / 2,
        _ => work.right() - w - offset,
    };
    let y = match placement {
        TopLeft | TopCenter | TopRight => work.y + offset,
        MiddleLeft | MiddleCenter | MiddleRight => work.y + (work.h - h) / 2,
        _ => work.bottom() - h - offset,
    };
    (x, y)
}

/// Where the toast is in its life (NW.cs:325-487).
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Phase {
    /// Fully shown; look again at this time.
    Shown(Instant),
    /// Fading: window opacity.
    Fading(f32),
    Close,
}

/// One step of the timers: the duration runs, then the fade, unless the pointer rests on the
/// card (or an upload is still running), which holds it at full opacity.
pub fn step(t: &mut Toast, now: Instant, hovered: bool) -> Phase {
    let end = t.shown_at + Duration::from_secs_f32(t.config.duration.max(0.0));
    if hovered || t.uploading || now < end {
        t.fade_from = None;
        return Phase::Shown(if now < end && !hovered { end } else { now + Duration::from_millis(40) });
    }
    if t.config.fade <= 0.0 {
        return Phase::Close;
    }
    let from = *t.fade_from.get_or_insert(now);
    let a = 1.0 - now.duration_since(from).as_secs_f32() / t.config.fade;
    if a <= 0.0 {
        Phase::Close
    } else {
        Phase::Fading(a)
    }
}

/// What a click on the toast asks for.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Action {
    /// Close, then run this (when it can run).
    Run(ClickAction),
    /// A button: run it, closing first when `dismiss`.
    Button(ClickAction, bool),
    /// Drag the file into another application.
    DragOut,
}

fn grey(a: u8, v: u8) -> Color32 {
    Color32::from_rgba_unmultiplied(v, v, v, a)
}

/// Text clipped to `rows` lines with an ellipsis.
fn clipped(text: &str, size: f32, semibold: bool, colour: Color32, width: f32, rows: usize, line_h: Option<f32>) -> LayoutJob {
    let mut job = LayoutJob::default();
    let font = if semibold { theme::semibold(size) } else { theme::ui(size) };
    job.append(text, 0.0, TextFormat { font_id: font, color: colour, line_height: line_h, ..Default::default() });
    job.wrap = TextWrapping { max_width: width, max_rows: rows, break_anywhere: false, overflow_character: Some('…') };
    job
}

pub fn ui(ui: &mut egui::Ui, toast: &mut Toast, gpu: &mut Gpu) -> Option<Action> {
    // ShareX forces the Dark theme on this window.
    let sx = Sx::of(true);
    let full = ui.max_rect();
    let p = ui.painter().clone();
    let resp = ui.interact(full, ui.scope_id().with("toast"), Sense::click_and_drag());
    let hovered = toast.hovered || resp.hovered();
    let inner = full.shrink(1.0);
    if toast.text_mode() {
        p.rect_filled(full, CornerRadius::same(4), Color32::from_rgb(50, 50, 50));
        // Badge, then title and body (NW.axaml text content).
        let x0 = inner.min.x + 18.0;
        let text_x = x0 + 34.0 + 12.0;
        let width = (inner.max.x - 18.0 - text_x).max(40.0);
        let title = toast.title.trim().to_string();
        let body = toast.text();
        let tg = (!title.is_empty()).then(|| p.layout_job(clipped(&title, 14.0, true, Color32::from_rgb(240, 240, 240), width, 1, None)));
        let bg = (!body.trim().is_empty()).then(|| p.layout_job(clipped(&body, 13.0, false, Color32::from_rgb(210, 210, 210), width, 6, Some(19.0))));
        let th = tg.as_ref().map(|g| g.size().y).unwrap_or(0.0) + bg.as_ref().map(|g| g.size().y).unwrap_or(0.0) + if tg.is_some() && bg.is_some() { 3.0 } else { 0.0 };
        let content_h = th.max(34.0).min(96f32.max(toast.config.size.1));
        toast.want = Some(card_size(None, &toast.config, Some(16.0 + content_h + 16.0)));
        let top = inner.min.y + 16.0;
        let badge = ERect::from_min_size(pos2(x0, top + (content_h - 34.0) / 2.0), vec2(34.0, 34.0));
        p.rect_filled(badge, CornerRadius::same(9), sx.accent);
        crate::icons::modern(&p, "image", badge, 17.0, sx.on_accent);
        let mut y = top + (content_h - th) / 2.0;
        if let Some(g) = tg {
            let h = g.size().y;
            p.galley(pos2(text_x, y), g, Color32::WHITE);
            y += h + 3.0;
        }
        if let Some(g) = bg {
            p.galley(pos2(text_x, y), g, Color32::WHITE);
        }
    } else if let Some(capture) = &toast.capture {
        let (iw, ih) = image_size((capture.bitmap.width(), capture.bitmap.height()), &toast.config);
        if toast.tex.is_none() {
            // Twice the display size, so the image stays sharp on high-density screens.
            let thumb = capture.bitmap.thumbnail((iw * 2.0) as u32, (ih * 2.0) as u32);
            toast.tex = gpu.upload(&thumb, false);
        }
        p.rect_filled(full, CornerRadius::same(4), Color32::BLACK);
        if let Some(tex) = toast.tex {
            p.image(tex, ERect::from_center_size(inner.center(), vec2(iw, ih)), ERect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0)), Color32::WHITE);
        }
        // The caption along the top, on hover (only with a title or text).
        let text = toast.text();
        if hovered && (!toast.title.is_empty() || !text.is_empty()) {
            let w = inner.width() - 20.0;
            let tg = (!toast.title.is_empty()).then(|| p.layout_job(clipped(&toast.title, 13.0, true, Color32::WHITE, w, 2, None)));
            let bg = (!text.is_empty()).then(|| p.layout_job(clipped(&text, 12.0, false, grey(0xD9, 0xFF), w, 2, None)));
            let h = 7.0 + tg.as_ref().map(|g| g.size().y).unwrap_or(0.0) + bg.as_ref().map(|g| g.size().y).unwrap_or(0.0) + if tg.is_some() && bg.is_some() { 2.0 } else { 0.0 } + 7.0;
            let cap = ERect::from_min_size(inner.min, vec2(inner.width(), h.min(inner.height())));
            p.rect_filled(cap, CornerRadius { nw: 3, ne: 3, sw: 0, se: 0 }, Color32::from_rgba_unmultiplied(0x1B, 0x1B, 0x1B, 0xC0));
            let mut y = cap.min.y + 7.0;
            if let Some(g) = tg {
                let gh = g.size().y;
                p.with_clip_rect(cap).galley(pos2(cap.min.x + 10.0, y), g, Color32::WHITE);
                y += gh + 2.0;
            }
            if let Some(g) = bg {
                p.with_clip_rect(cap).galley(pos2(cap.min.x + 10.0, y), g, Color32::WHITE);
            }
        }
        toast.want = Some(card_size(Some((capture.bitmap.width(), capture.bitmap.height())), &toast.config, None));
    }
    p.rect_stroke(full, CornerRadius::same(4), Stroke::new(1.0, sx.accent_border), StrokeKind::Inside);

    // The action bar, on hover: one button per entry that can run.
    let mut action = None;
    let mut on_button = false;
    let mut button_rects = Vec::new();
    let buttons: Vec<Button> = toast.config.buttons.iter().filter(|b| toast.can_run(b.action)).cloned().collect();
    if hovered && !buttons.is_empty() {
        let s = toast.config.button_px();
        let slot = s + 6.0;
        let per_row = (((inner.width() - 12.0) / slot).floor() as usize).max(1);
        let rows = buttons.len().div_ceil(per_row);
        let bar_h = rows as f32 * slot + 12.0;
        let bar = ERect::from_min_max(pos2(inner.min.x, inner.max.y - bar_h), inner.max);
        p.rect_filled(bar, CornerRadius { nw: 0, ne: 0, sw: 3, se: 3 }, Color32::from_rgba_unmultiplied(0x1B, 0x1B, 0x1B, 0xC0));
        let radius = (s / 4.0).clamp(4.0, 16.0) as u8;
        for (i, b) in buttons.iter().enumerate() {
            let row = i / per_row;
            let in_row = if row + 1 == rows { buttons.len() - row * per_row } else { per_row };
            let row_w = in_row as f32 * slot;
            let x = bar.center().x - row_w / 2.0 + (i % per_row) as f32 * slot + 3.0;
            let y = bar.min.y + 6.0 + row as f32 * slot + 3.0;
            let r = ERect::from_min_size(pos2(x, y), vec2(s, s));
            button_rects.push(r);
            let br = ui.interact(r, ui.scope_id().with(("toast-btn", i)), Sense::click());
            let tip = b.label.clone().unwrap_or_else(|| b.action.name().to_string());
            let hot = br.hovered();
            on_button |= hot;
            let shown = if br.is_pointer_button_down_on() { ERect::from_center_size(r.center(), r.size() * 0.97) } else { r };
            if hot {
                p.rect_filled(shown, CornerRadius::same(radius), sx.accent);
                p.rect_stroke(shown, CornerRadius::same(radius), Stroke::new(1.0, sx.accent_border), StrokeKind::Inside);
            } else {
                p.rect_filled(shown, CornerRadius::same(radius), Color32::from_rgba_unmultiplied(0x38, 0x38, 0x38, 0xCC));
                p.rect_stroke(shown, CornerRadius::same(radius), Stroke::new(1.0, grey(0x33, 0xFF)), StrokeKind::Inside);
            }
            let icon = b.icon.as_deref().filter(|i| crate::icons::modern_known(i)).unwrap_or(b.action.icon());
            crate::icons::modern(&p, icon, shown, s / 2.0, if hot { sx.on_accent } else { grey(0xF2, 0xFF) });
            if br.clicked() {
                action = Some(Action::Button(b.action, b.dismiss));
            }
            br.on_hover_text(tip);
        }
    }

    if action.is_none() && !on_button {
        // A click is a press and release on the card without a file drag; the released
        // button picks the action.
        let (left, right, middle) = ui.input(|i| (i.pointer.button_clicked(egui::PointerButton::Primary), i.pointer.button_clicked(egui::PointerButton::Secondary), i.pointer.button_clicked(egui::PointerButton::Middle)));
        let over = resp.hovered();
        // A press on a button is the button's, never a file drag.
        let far = ui.input(|i| i.pointer.press_origin().zip(i.pointer.latest_pos()).is_some_and(|(a, b)| !button_rects.iter().any(|r: &ERect| r.contains(a)) && ((a.x - b.x).abs() >= 20.0 || (a.y - b.y).abs() >= 20.0)));
        let other = ui.input(|i| i.pointer.button_clicked(egui::PointerButton::Extra1) || i.pointer.button_clicked(egui::PointerButton::Extra2));
        if !resp.dragged() {
            toast.drag_sent = false;
        }
        if resp.dragged_by(egui::PointerButton::Primary) && far && !toast.drag_sent {
            toast.drag_sent = true;
            action = Some(Action::DragOut);
        } else if over && left && resp.clicked() {
            action = Some(Action::Run(toast.config.left));
        } else if over && right {
            action = Some(Action::Run(toast.config.right));
        } else if over && middle {
            action = Some(Action::Run(toast.config.middle));
        } else if over && other {
            // Any other button closes it.
            action = Some(Action::Run(ClickAction::CloseNotification));
        }
    }
    if resp.hovered() {
        ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
    }
    action
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::Arc;

    fn capture(w: u32, h: u32) -> Capture {
        Capture { bitmap: Arc::new(lx_core::Bitmap::new(w, h)), rect: lx_core::Rect::new(0, 0, w as i32, h as i32), app: String::new(), title: String::new() }
    }

    #[test]
    fn cards_fit_the_toast_size() {
        let c = ToastConfig::default();
        assert_eq!(card_size(Some((1920, 1080)), &c, None), (402.0, 227.0));
        assert_eq!(card_size(Some((600, 1200)), &c, None), (152.0, 302.0));
        // Never enlarged; a small image's card grows to hold its buttons.
        assert_eq!(card_size(Some((50, 40)), &ToastConfig { buttons: Vec::new(), ..c.clone() }, None), (52.0, 42.0));
        assert_eq!(card_size(Some((50, 40)), &c, None), (52.0, 4.0 * 46.0 + 12.0 + 2.0));
        assert_eq!(card_size(None, &ToastConfig { size: (100.0, 50.0), ..c.clone() }, Some(80.0)).0, 240.0);
        assert_eq!(card_size(None, &ToastConfig { size: (900.0, 50.0), ..c }, Some(80.0)), (520.0, 82.0));
    }

    #[test]
    fn placement_is_five_pixels_in() {
        let work = lx_core::Rect::new(0, 0, 1920, 1040);
        assert_eq!(place(work, (402, 227), Placement::BottomRight), (1920 - 402 - 5, 1040 - 227 - 5));
        assert_eq!(place(work, (402, 227), Placement::TopLeft), (5, 5));
        assert_eq!(place(work, (400, 200), Placement::MiddleCenter), (760, 420));
    }

    #[test]
    fn actions_run_only_when_they_can() {
        use ClickAction::*;
        assert!(can_run(CopyImageToClipboard, None, true, None));
        assert!(!can_run(CopyFile, None, true, None));
        assert!(can_run(OpenUrl, None, false, Some("https://x.y/a.png")));
        assert!(!can_run(OpenUrl, None, true, None));
        assert!(can_run(Upload, Some(r"C:\a.mp4"), false, None));
        assert!(!can_run(PinToScreen, Some(r"C:\a.mp4"), false, None));
        assert!(can_run(DeleteFile, Some(r"C:\a.png"), true, None));
        // A recording's still frame is not an image file.
        assert!(!can_run(CopyImageToClipboard, Some(r"C:\a.mp4"), true, None));
        assert!(can_run(CloseNotification, None, false, None));
    }

    #[test]
    fn duration_then_fade_unless_hovered() {
        let mut t = Toast::new(Some(capture(10, 10)), ToastConfig { duration: 1.0, fade: 1.0, ..Default::default() }, 1);
        let t0 = t.shown_at;
        assert!(matches!(step(&mut t, t0 + Duration::from_millis(500), false), Phase::Shown(_)));
        assert!(matches!(step(&mut t, t0 + Duration::from_millis(1000), false), Phase::Fading(a) if a > 0.99));
        assert!(matches!(step(&mut t, t0 + Duration::from_millis(1500), false), Phase::Fading(a) if (a - 0.5).abs() < 0.01));
        // Hover holds it and the fade starts over afterwards.
        assert!(matches!(step(&mut t, t0 + Duration::from_millis(1600), true), Phase::Shown(_)));
        assert!(matches!(step(&mut t, t0 + Duration::from_millis(1700), false), Phase::Fading(a) if a > 0.99));
        assert_eq!(step(&mut t, t0 + Duration::from_millis(2800), false), Phase::Close);
        let mut z = Toast::new(None, ToastConfig { duration: 0.0, fade: 0.0, ..Default::default() }, 1);
        assert_eq!(step(&mut z, Instant::now(), false), Phase::Close);
    }

    #[test]
    fn every_toast_icon_exists() {
        for a in [ClickAction::CloseNotification, ClickAction::AnnotateImage, ClickAction::CopyImageToClipboard, ClickAction::CopyFile, ClickAction::CopyFilePath, ClickAction::CopyUrl, ClickAction::OpenFile, ClickAction::OpenFolder, ClickAction::OpenUrl, ClickAction::Upload, ClickAction::PinToScreen, ClickAction::DeleteFile] {
            assert!(crate::icons::modern_exists(a.icon()), "{}", a.icon());
        }
    }
}
