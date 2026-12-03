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
        Self { hotkeys: Hotkeys::default(), theme: ThemePref::System, save_dir: None, copy_to_clipboard: true, save_to_disk: true, show_card: true, card_seconds: 5.0, history: true, index_text: true, destinations: Vec::new(), upload_to: None, copy_link: true, recording: RecordingSettings::default(), welcomed: false }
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
    fn round_trips() {
        let s = Settings { theme: ThemePref::Light, save_to_disk: false, ..Default::default() };
        let back: Settings = serde_json::from_str(&serde_json::to_string(&s).unwrap()).unwrap();
        assert_eq!(s, back);
    }
}
