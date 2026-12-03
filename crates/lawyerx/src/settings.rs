//! User settings, stored as readable JSON.
//!
//! Location, first match wins:
//! 1. `LAWYERX_HOME` environment variable (used by tests and benchmarks),
//! 2. a `data` folder next to the executable (portable mode),
//! 3. the per-user config directory (`%APPDATA%\LawyerX` on Windows).

use serde::{Deserialize, Serialize};
use std::path::PathBuf;

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
#[serde(default)]
pub struct Hotkeys {
    pub region: String,
    pub fullscreen: String,
    pub window: String,
    /// Opens the command palette.
    pub palette: String,
    /// Starts (and stops) a video recording of a region.
    pub record: String,
    /// Starts (and stops) a GIF recording of a region.
    pub record_gif: String,
    /// Captures the same area as the previous region capture, without the overlay.
    pub last_region: String,
}

impl Default for Hotkeys {
    fn default() -> Self {
        Self { region: "PrintScreen".into(), fullscreen: "ctrl+PrintScreen".into(), window: "alt+PrintScreen".into(), palette: "alt+shift+Space".into(), record: "shift+PrintScreen".into(), record_gif: "ctrl+shift+PrintScreen".into(), last_region: String::new() }
    }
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
    pub hotkeys: Hotkeys,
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
    /// Named captures with their own shortcut and after-capture steps.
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
    pub const ALL: [CaptureKind; 12] = [
        CaptureKind::Region,
        CaptureKind::Window,
        CaptureKind::Fullscreen,
        CaptureKind::LastRegion,
        CaptureKind::ActiveMonitor,
        CaptureKind::ScrollingCapture,
        CaptureKind::Ocr,
        CaptureKind::QrScan,
        CaptureKind::ColorPicker,
        CaptureKind::Ruler,
        CaptureKind::PinRegion,
        CaptureKind::UploadClipboard,
    ];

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
    pub name: String,
    pub hotkey: String,
    pub capture: CaptureKind,
    /// Seconds to wait before capturing, for menus and hover states.
    pub delay_s: u32,
    pub tasks: Tasks,
}

impl Default for Workflow {
    fn default() -> Self {
        Self { name: "New workflow".into(), hotkey: String::new(), capture: CaptureKind::Region, delay_s: 0, tasks: Tasks::default() }
    }
}

impl Workflow {
    /// Sample workflows for tests.
    #[cfg(test)]
    pub fn templates() -> Vec<Workflow> {
        vec![
            Workflow { name: "Annotate".into(), tasks: Tasks { copy_image: false, open_editor: true, show_card: false, ..Tasks::default() }, ..Default::default() },
            Workflow { name: "Reference pin".into(), tasks: Tasks { copy_image: false, save: false, pin: true, show_card: false, ..Tasks::default() }, ..Default::default() },
            Workflow { name: "Grab text".into(), tasks: Tasks { copy_image: false, save: false, copy_text: true, show_card: false, ..Tasks::default() }, ..Default::default() },
            Workflow { name: "Menu in 3 seconds".into(), delay_s: 3, ..Default::default() },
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
        Self { hotkeys: Hotkeys::default(), theme: ThemePref::System, save_dir: None, copy_to_clipboard: true, save_to_disk: true, show_card: true, card_seconds: 5.0, history: true, index_text: true, destinations: Vec::new(), upload_to: None, copy_link: true, recording: RecordingSettings::default(), welcomed: false, workflows: Vec::new(), capture_delay_s: 0, after_open_editor: false, after_pin: false, after_copy_file: false, after_copy_path: false, after_show_in_folder: false, after_ocr: false, open_link: false, hotkeys_enabled: true, tray_left_click: TrayClick::Region, show_tray: true, name_pattern: crate::pipeline::DEFAULT_PATTERN.into(), image_format: ImageFormat::Png, jpeg_quality: 90, auto_jpeg_kb: 2048, after_beautify: false, beautify_padding: 64, beautify_radius: 12, beautify_shadow: true, beautify_background: 0, show_cursor: false, auto_capture_area: CaptureKind::Fullscreen, auto_capture_interval_s: 60, hidden_tools: Vec::new(), auto_capture_running: false }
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
        match serde_json::from_str(&text) {
            Ok(s) => s,
            Err(e) => {
                log::error!("settings.json is not valid ({e}); using defaults");
                let _ = std::fs::rename(&path, path.with_file_name("settings.broken.json"));
                Self::default()
            }
        }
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
            Some(w) => w.tasks.clone(),
            None => Tasks {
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
        let s: Settings = serde_json::from_str(r#"{ "hotkeys": { "region": "ctrl+shift+KeyS" }, "future_field": 1 }"#).unwrap();
        assert_eq!(s.hotkeys.region, "ctrl+shift+KeyS");
        assert_eq!(s.hotkeys.window, Hotkeys::default().window);
        assert!(s.copy_to_clipboard);
    }

    #[test]
    fn workflows_round_trip_and_tolerate_missing_fields() {
        let s = Settings { workflows: Workflow::templates(), ..Default::default() };
        let back: Settings = serde_json::from_str(&serde_json::to_string(&s).unwrap()).unwrap();
        assert_eq!(s, back);
        let w: Workflow = serde_json::from_str(r#"{ "name": "x", "capture": "last_region", "tasks": { "pin": true } }"#).unwrap();
        assert_eq!(w.capture, CaptureKind::LastRegion);
        assert!(w.tasks.pin && w.tasks.copy_image && w.tasks.save);
    }

    #[test]
    fn every_hotkey_task_kind_round_trips() {
        for k in CaptureKind::ALL {
            let w = Workflow { capture: k, ..Default::default() };
            let back: Workflow = serde_json::from_str(&serde_json::to_string(&w).unwrap()).unwrap();
            assert_eq!(back.capture, k);
        }
        let w: Workflow = serde_json::from_str(r#"{ "capture": "color_picker" }"#).unwrap();
        assert_eq!(w.capture, CaptureKind::ColorPicker);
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
    }

    #[test]
    fn round_trips() {
        let s = Settings { theme: ThemePref::Light, save_to_disk: false, ..Default::default() };
        let back: Settings = serde_json::from_str(&serde_json::to_string(&s).unwrap()).unwrap();
        assert_eq!(s, back);
    }
}
