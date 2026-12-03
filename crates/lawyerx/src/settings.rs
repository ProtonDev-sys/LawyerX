//! User settings, stored as readable JSON.
//!
//! Location, first match wins:
//! 1. `LAWYERX_HOME` environment variable (used by tests and benchmarks),
//! 2. a `data` folder next to the executable (portable mode),
//! 3. the per-user config directory (`%APPDATA%\LawyerX` on Windows).

use serde::{Deserialize, Serialize};
use std::path::PathBuf;

use crate::jobs::Job;

/// ShareX's default hotkey list (HotkeyManager.GetDefaultHotkeyList), then LawyerX's palette.
pub fn default_hotkeys() -> Vec<Workflow> {
    [
        (Job::RectangleRegion, "ctrl+PrintScreen"),
        (Job::PrintScreen, "PrintScreen"),
        (Job::ActiveWindow, "alt+PrintScreen"),
        (Job::ScreenRecorder, "shift+PrintScreen"),
        (Job::ScreenRecorderGIF, "ctrl+shift+PrintScreen"),
        (Job::CommandPalette, "alt+shift+Space"),
    ]
    .into_iter()
    .map(|(job, keys)| Workflow { job, hotkey: keys.into(), ..Default::default() })
    .collect()
}

/// Settings files written before the hotkey list had a fixed set of shortcuts (`hotkeys`, an
/// object) and workflows with a `capture` kind. Turns them into rows of the list, in place.
fn migrate(v: &mut serde_json::Value) {
    let Some(obj) = v.as_object_mut() else { return };
    let Some(old) = obj.get("hotkeys").and_then(|h| h.as_object()).cloned() else { return };
    let mut rows = Vec::new();
    for (key, job) in [("region", "RectangleRegion"), ("fullscreen", "PrintScreen"), ("window", "ActiveWindow"), ("record", "ScreenRecorder"), ("record_gif", "ScreenRecorderGIF"), ("last_region", "LastRegion"), ("palette", "CommandPalette")] {
        // Keys never saved were the defaults of that time.
        let default = match key {
            "region" => "PrintScreen",
            "fullscreen" => "ctrl+PrintScreen",
            "window" => "alt+PrintScreen",
            "record" => "shift+PrintScreen",
            "record_gif" => "ctrl+shift+PrintScreen",
            "palette" => "alt+shift+Space",
            _ => "",
        };
        let keys = old.get(key).and_then(|k| k.as_str()).unwrap_or(default);
        if !keys.is_empty() {
            rows.push(serde_json::json!({ "job": job, "hotkey": keys, "name": "" }));
        }
    }
    let workflows = obj.get("workflows").and_then(|w| w.as_array()).cloned().unwrap_or_default();
    for mut w in workflows {
        let Some(wo) = w.as_object_mut() else { continue };
        let capture = wo.remove("capture").and_then(|c| c.as_str().map(str::to_string)).unwrap_or_else(|| "region".into());
        let job = match capture.as_str() {
            "window" => "ActiveWindow",
            "fullscreen" => "PrintScreen",
            "last_region" => "LastRegion",
            "active_monitor" => "ActiveMonitor",
            "scrolling_capture" => "ScrollingCapture",
            "ocr" => "OCR",
            "qr_scan" => "QRCodeScanRegion",
            "color_picker" => "ScreenColorPicker",
            "ruler" => "Ruler",
            "pin_region" => "PinToScreenFromScreen",
            "upload_clipboard" => "ClipboardUpload",
            _ => "RectangleRegion",
        };
        wo.insert("job".into(), job.into());
        // A workflow always had its own steps.
        wo.insert("custom".into(), true.into());
        rows.push(w);
    }
    obj.remove("hotkeys");
    obj.insert("workflows".into(), serde_json::Value::Array(rows));
}

#[derive(Clone, Copy, Debug, Serialize, Deserialize, PartialEq, Eq, Default)]
#[serde(rename_all = "lowercase")]
pub enum ThemePref {
    #[default]
    System,
    Dark,
    Light,
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
#[serde(default)]
pub struct Settings {
    pub theme: ThemePref,
    /// Where captures are saved. `None` means Pictures/LawyerX.
    pub save_dir: Option<PathBuf>,
    pub copy_to_clipboard: bool,
    pub save_to_disk: bool,
    /// Show the thumbnail card after a capture.
    pub show_card: bool,
    /// How long the card stays, in seconds.
    pub card_seconds: f32,
    /// Keep a local, searchable list of captures.
    pub history: bool,
    /// Read the text in captures (on this machine) so history can be searched by it.
    pub index_text: bool,
    /// Upload destinations the user has added. Nothing is uploaded unless one is
    /// chosen in `upload_to`.
    pub destinations: Vec<lx_core::upload::Destination>,
    /// Name of the destination every capture is uploaded to, if any.
    pub upload_to: Option<String>,
    /// After an upload, put the link on the clipboard (replacing the image).
    pub copy_link: bool,
    pub recording: RecordingSettings,
    /// The first-run welcome has been dismissed.
    pub welcomed: bool,
    /// The hotkey list (ShareX's HotkeysConfig.Hotkeys): each row is a task with its keys and,
    /// when `custom`, its own after-capture steps. Also listed in the Workflows menu.
    pub workflows: Vec<Workflow>,
    /// Seconds to wait before a capture starts (ShareX's "Screenshot delay").
    pub capture_delay_s: u32,
    /// After capture tasks beyond copy and save.
    pub after_open_editor: bool,
    pub after_pin: bool,
    pub after_copy_file: bool,
    pub after_copy_path: bool,
    pub after_show_in_folder: bool,
    pub after_ocr: bool,
    /// After upload: open the link in the browser.
    pub open_link: bool,
    /// Global hotkeys are switched on (`Disable hotkeys` in the tray turns them off).
    pub hotkeys_enabled: bool,
    /// What a left click on the tray icon does (ShareX: capture region).
    pub tray_left_click: TrayClick,
    /// Show the tray icon (hotkeys, the palette and the command line work without it).
    pub show_tray: bool,
    /// File name pattern for saved captures (ShareX tokens, see `pipeline::name_from_pattern`).
    pub name_pattern: String,
    pub image_format: ImageFormat,
    pub jpeg_quality: u8,
    /// With `ImageFormat::Auto`: PNG, unless the PNG would be larger than this many KB.
    pub auto_jpeg_kb: u32,
    /// After capture: put the image on a background with padding, rounded corners and a shadow.
    pub after_beautify: bool,
    pub beautify_padding: u32,
    pub beautify_radius: u32,
    pub beautify_shadow: bool,
    /// Index into `lx_core::beautify::BACKGROUNDS`.
    pub beautify_background: usize,
    /// Draw the pointer into screenshots, where it was when the capture started (ShareX's
    /// `Show cursor`).
    pub show_cursor: bool,
    /// Auto capture: what and how often. Auto captures are only saved (no clipboard, no toast).
    pub auto_capture_area: CaptureKind,
    pub auto_capture_interval_s: u32,
    /// Tools hidden from the Tools grid with its Edit button (ShareX's HiddenTools), by name.
    pub hidden_tools: Vec<String>,
    /// Auto capture is running (not saved: it never starts on its own after a restart).
    #[serde(skip)]
    pub auto_capture_running: bool,
}

#[derive(Clone, Copy, Debug, Serialize, Deserialize, PartialEq, Eq, Default)]
#[serde(rename_all = "snake_case")]
pub enum ImageFormat {
    #[default]
    Png,
    Jpeg,
    /// PNG for screenshots of text and UI, JPEG when the PNG would be large (photos).
    Auto,
}

#[derive(Clone, Copy, Debug, Serialize, Deserialize, PartialEq, Eq, Default)]
#[serde(rename_all = "snake_case")]
pub enum TrayClick {
    #[default]
    Region,
    MainWindow,
    Palette,
}

#[derive(Clone, Copy, Debug, Serialize, Deserialize, PartialEq, Eq, Default)]
#[serde(rename_all = "snake_case")]
pub enum CaptureKind {
    #[default]
    Region,
    Window,
    Fullscreen,
    LastRegion,
    /// The monitor the pointer is on.
    ActiveMonitor,
    // Tools a hotkey can start, as in ShareX's hotkey task list. Their after-capture steps
    // are their own (copy the text, copy the colour, ...).
    ScrollingCapture,
    Ocr,
    QrScan,
    ColorPicker,
    Ruler,
    PinRegion,
    UploadClipboard,
}

impl CaptureKind {
    /// A capture whose after-capture steps apply (the others are tools with their own result).
    pub fn is_capture(self) -> bool {
        matches!(self, CaptureKind::Region | CaptureKind::Window | CaptureKind::Fullscreen | CaptureKind::LastRegion | CaptureKind::ActiveMonitor | CaptureKind::ScrollingCapture)
    }
}

/// What happens after a workflow's capture. Each step is independent.
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
#[serde(default)]
pub struct Tasks {
    pub copy_image: bool,
    pub save: bool,
    /// Name of the destination to upload to.
    pub upload: Option<String>,
    pub open_editor: bool,
    pub pin: bool,
    /// Read the text in the capture and put it on the clipboard.
    pub copy_text: bool,
    pub show_card: bool,
    /// Put the saved file itself on the clipboard.
    pub copy_file: bool,
    /// Put the saved file's path on the clipboard.
    pub copy_path: bool,
    /// Open the folder with the saved file selected.
    pub show_in_folder: bool,
    /// Put the image on a background first (see `Settings::beautify_options`).
    pub beautify: bool,
}

impl Default for Tasks {
    fn default() -> Self {
        Self { copy_image: true, save: true, upload: None, open_editor: false, pin: false, copy_text: false, show_card: true, copy_file: false, copy_path: false, show_in_folder: false, beautify: false }
    }
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
#[serde(default)]
pub struct Workflow {
    /// ShareX's task description; empty shows the task's own name.
    pub name: String,
    pub hotkey: String,
    /// What the hotkey runs (ShareX's HotkeyType).
    pub job: Job,
    /// Uses its own task settings (`delay_s`, `tasks`) instead of the defaults (ShareX's
    /// `UseDefaultSettings` turned off).
    pub custom: bool,
    /// Seconds to wait before capturing, for menus and hover states.
    pub delay_s: u32,
    pub tasks: Tasks,
}

impl Default for Workflow {
    fn default() -> Self {
        Self { name: String::new(), hotkey: String::new(), job: Job::None, custom: false, delay_s: 0, tasks: Tasks::default() }
    }
}

impl Workflow {
    /// The name shown for the row: its description, or the task's name.
    pub fn title(&self) -> String {
        if self.name.trim().is_empty() { self.job.name().to_string() } else { self.name.clone() }
    }

    /// Sample workflows for tests.
    #[cfg(test)]
    pub fn templates() -> Vec<Workflow> {
        vec![
            Workflow { name: "Annotate".into(), job: Job::RectangleRegion, custom: true, tasks: Tasks { copy_image: false, open_editor: true, show_card: false, ..Tasks::default() }, ..Default::default() },
            Workflow { name: "Reference pin".into(), custom: true, tasks: Tasks { copy_image: false, save: false, pin: true, show_card: false, ..Tasks::default() }, ..Default::default() },
            Workflow { name: "Grab text".into(), custom: true, tasks: Tasks { copy_image: false, save: false, copy_text: true, show_card: false, ..Tasks::default() }, ..Default::default() },
            Workflow { name: "Menu in 3 seconds".into(), custom: true, delay_s: 3, ..Default::default() },
        ]
    }
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
#[serde(default)]
pub struct RecordingSettings {
    pub fps: u32,
    pub gif_fps: u32,
    /// GIFs wider than this are scaled down; GIF files grow fast with size.
    pub gif_max_width: u32,
    pub cursor: bool,
    pub system_audio: bool,
    /// Where recordings are saved. `None` means Videos/LawyerX.
    pub dir: Option<PathBuf>,
}

impl Default for RecordingSettings {
    fn default() -> Self {
        Self { fps: 30, gif_fps: 15, gif_max_width: 960, cursor: true, system_audio: false, dir: None }
    }
}

impl Default for Settings {
    fn default() -> Self {
        Self { theme: ThemePref::System, save_dir: None, copy_to_clipboard: true, save_to_disk: true, show_card: true, card_seconds: 5.0, history: true, index_text: true, destinations: Vec::new(), upload_to: None, copy_link: true, recording: RecordingSettings::default(), welcomed: false, workflows: default_hotkeys(), capture_delay_s: 0, after_open_editor: false, after_pin: false, after_copy_file: false, after_copy_path: false, after_show_in_folder: false, after_ocr: false, open_link: false, hotkeys_enabled: true, tray_left_click: TrayClick::Region, show_tray: true, name_pattern: crate::pipeline::DEFAULT_PATTERN.into(), image_format: ImageFormat::Png, jpeg_quality: 90, auto_jpeg_kb: 2048, after_beautify: false, beautify_padding: 64, beautify_radius: 12, beautify_shadow: true, beautify_background: 0, show_cursor: false, auto_capture_area: CaptureKind::Fullscreen, auto_capture_interval_s: 60, hidden_tools: Vec::new(), auto_capture_running: false }
    }
}

pub fn home() -> PathBuf {
    if let Some(p) = std::env::var_os("LAWYERX_HOME") {
        return PathBuf::from(p);
    }
    if let Ok(exe) = std::env::current_exe() {
        if let Some(dir) = exe.parent() {
            let portable = dir.join("data");
            if portable.is_dir() {
                return portable;
            }
        }
    }
    dirs::config_dir().unwrap_or_else(|| PathBuf::from(".")).join("LawyerX")
}

impl Settings {
    pub fn path() -> PathBuf {
        home().join("settings.json")
    }

    /// Loads settings. A missing file gives defaults; a broken file gives defaults too
    /// and is kept aside as `settings.broken.json` rather than being overwritten.
    pub fn load() -> Self {
        let path = Self::path();
        let Ok(text) = std::fs::read_to_string(&path) else {
            return Self::default();
        };
        match Self::parse(&text) {
            Ok(s) => s,
            Err(e) => {
                log::error!("settings.json is not valid ({e}); using defaults");
                let _ = std::fs::rename(&path, path.with_file_name("settings.broken.json"));
                Self::default()
            }
        }
    }

    /// Reads settings JSON, older layouts included.
    pub fn parse(text: &str) -> serde_json::Result<Self> {
        let mut v: serde_json::Value = serde_json::from_str(text)?;
        migrate(&mut v);
        serde_json::from_value(v)
    }

    pub fn save(&self) -> std::io::Result<()> {
        let path = Self::path();
        if let Some(dir) = path.parent() {
            std::fs::create_dir_all(dir)?;
        }
        // Write to a temp file and rename, so a crash mid-write cannot corrupt settings.
        let tmp = path.with_extension("json.tmp");
        std::fs::write(&tmp, serde_json::to_vec_pretty(self).map_err(std::io::Error::other)?)?;
        std::fs::rename(tmp, path)
    }

    /// The steps that follow a capture: the workflow's own, or the After capture defaults.
    pub fn tasks_for(&self, workflow: Option<&Workflow>) -> Tasks {
        match workflow {
            Some(w) if w.custom => w.tasks.clone(),
            _ => Tasks {
                copy_image: self.copy_to_clipboard,
                save: self.save_to_disk,
                upload: self.upload_to.clone(),
                open_editor: self.after_open_editor,
                pin: self.after_pin,
                copy_text: self.after_ocr,
                show_card: self.show_card,
                copy_file: self.after_copy_file,
                copy_path: self.after_copy_path,
                show_in_folder: self.after_show_in_folder,
                beautify: self.after_beautify,
            },
        }
    }

    pub fn beautify_options(&self) -> lx_core::beautify::Beautify {
        let (_, from, to) = lx_core::beautify::BACKGROUNDS[self.beautify_background.min(lx_core::beautify::BACKGROUNDS.len() - 1)];
        lx_core::beautify::Beautify { padding: self.beautify_padding.min(400), radius: self.beautify_radius.min(200), shadow: if self.beautify_shadow { 24 } else { 0 }, from, to }
    }

    /// How saved and uploaded captures are named and encoded.
    pub fn save_format(&self) -> crate::services::SaveFormat {
        crate::services::SaveFormat { pattern: self.name_pattern.clone(), format: self.image_format, jpeg_quality: self.jpeg_quality.clamp(1, 100), auto_jpeg_kb: self.auto_jpeg_kb.max(1) }
    }

    /// The destination captures are uploaded to, when uploading is switched on.
    pub fn upload_destination(&self) -> Option<&lx_core::upload::Destination> {
        let name = self.upload_to.as_ref()?;
        self.destinations.iter().find(|d| &d.name == name)
    }

    pub fn video_dir(&self) -> PathBuf {
        self.recording.dir.clone().unwrap_or_else(|| dirs::video_dir().unwrap_or_else(home).join("LawyerX"))
    }

    pub fn save_dir(&self) -> PathBuf {
        self.save_dir.clone().unwrap_or_else(|| dirs::picture_dir().unwrap_or_else(home).join("LawyerX"))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn unknown_and_missing_fields_are_tolerated() {
        let s = Settings::parse(r#"{ "future_field": 1, "copy_link": false }"#).unwrap();
        assert!(s.copy_to_clipboard && !s.copy_link);
        assert_eq!(s.workflows, default_hotkeys(), "a file without a hotkey list gets ShareX's defaults");
    }

    #[test]
    fn old_hotkeys_and_workflows_become_rows_of_the_list() {
        let s = Settings::parse(
            r#"{ "hotkeys": { "region": "ctrl+shift+KeyD", "fullscreen": "", "last_region": "ctrl+KeyL" },
                 "workflows": [ { "name": "Text", "hotkey": "ctrl+alt+KeyT", "capture": "ocr", "tasks": { "pin": true } } ] }"#,
        )
        .unwrap();
        let rows: Vec<(Job, &str, bool)> = s.workflows.iter().map(|w| (w.job, w.hotkey.as_str(), w.custom)).collect();
        assert_eq!(
            rows,
            [
                (Job::RectangleRegion, "ctrl+shift+KeyD", false),
                // Never saved: the default of that time.
                (Job::ActiveWindow, "alt+PrintScreen", false),
                (Job::ScreenRecorder, "shift+PrintScreen", false),
                (Job::ScreenRecorderGIF, "ctrl+shift+PrintScreen", false),
                (Job::LastRegion, "ctrl+KeyL", false),
                (Job::CommandPalette, "alt+shift+Space", false),
                (Job::OCR, "ctrl+alt+KeyT", true),
            ]
        );
        let text = s.workflows.last().unwrap();
        assert_eq!(text.title(), "Text");
        assert!(text.tasks.pin && text.tasks.copy_image, "missing steps keep their defaults");
        assert_eq!(s.workflows[0].title(), "Capture region");
        // Saved again, it reads back the same and is not migrated twice.
        assert_eq!(Settings::parse(&serde_json::to_string(&s).unwrap()).unwrap(), s);
    }

    #[test]
    fn workflows_round_trip() {
        let s = Settings { workflows: Workflow::templates(), ..Default::default() };
        let back = Settings::parse(&serde_json::to_string(&s).unwrap()).unwrap();
        assert_eq!(s, back);
    }

    #[test]
    fn jobs_are_stored_by_sharex_names() {
        for &job in Job::ALL {
            let w = Workflow { job, ..Default::default() };
            let text = serde_json::to_string(&w).unwrap();
            assert!(text.contains(&format!("\"job\":\"{job:?}\"")), "{text}");
            let back: Workflow = serde_json::from_str(&text).unwrap();
            assert_eq!(back.job, job);
        }
        assert!(!CaptureKind::Ocr.is_capture() && CaptureKind::ActiveMonitor.is_capture());
    }

    #[test]
    fn workflow_steps_replace_the_defaults_only_for_that_workflow() {
        let s = Settings { copy_to_clipboard: false, upload_to: Some("x".into()), ..Default::default() };
        let defaults = s.tasks_for(None);
        assert!(!defaults.copy_image && defaults.save && defaults.upload.as_deref() == Some("x") && !defaults.pin);
        let pin = Workflow::templates().into_iter().find(|w| w.tasks.pin).unwrap();
        let t = s.tasks_for(Some(&pin));
        assert!(t.pin && !t.save && !t.copy_image && t.upload.is_none(), "a workflow does not inherit the global upload");
        let plain = Workflow { custom: false, ..pin };
        assert_eq!(s.tasks_for(Some(&plain)), defaults, "a row without its own settings uses the defaults");
    }

    #[test]
    fn round_trips() {
        let s = Settings { theme: ThemePref::Light, save_to_disk: false, ..Default::default() };
        let back: Settings = serde_json::from_str(&serde_json::to_string(&s).unwrap()).unwrap();
        assert_eq!(s, back);
    }
}
