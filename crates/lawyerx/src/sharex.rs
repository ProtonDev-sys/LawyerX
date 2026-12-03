//! Bringing a ShareX setup over: its hotkey list (row for row, the same tasks), its
//! after-capture and file settings, its custom uploaders and its history. Everything is
//! read from ShareX's own files (Documents\ShareX) and nothing there is changed. Each item
//! is offered on its own, so any part can be left out.

use crate::jobs::Job;
use crate::settings::{ImageFormat, Settings, Tasks, TrayClick, Workflow};
use serde_json::Value;
use std::path::{Path, PathBuf};

#[derive(Clone, Debug)]
pub struct FoundHotkey {
    /// What it does, in ShareX's words (its description, or the task's name).
    pub label: String,
    /// The keys, as hotkey text (empty when ShareX has none set).
    pub keys: String,
    /// The row it becomes; `None` for a task this ShareX has that LawyerX does not know.
    pub row: Option<Workflow>,
    pub selected: bool,
}

impl FoundHotkey {
    /// LawyerX can run it.
    pub fn usable(&self) -> bool {
        self.row.as_ref().is_some_and(|w| w.job.supported())
    }
}

/// One setting: shown as "label: value", applied only if selected.
pub struct FoundSetting {
    pub label: &'static str,
    pub value: String,
    pub selected: bool,
    apply: Box<dyn Fn(&mut Settings) + Send>,
}

pub struct FoundUploader {
    pub destination: lx_core::upload::Destination,
    pub selected: bool,
}

pub struct FoundHistory {
    pub db: PathBuf,
    pub count: usize,
    pub selected: bool,
}

/// A ShareX setup found on this machine.
pub struct Found {
    pub dir: PathBuf,
    pub hotkeys: Vec<FoundHotkey>,
    pub settings: Vec<FoundSetting>,
    pub uploaders: Vec<FoundUploader>,
    pub history: Option<FoundHistory>,
}

/// What `apply` changed, for a summary.
#[derive(Debug, Default, PartialEq)]
pub struct Applied {
    pub hotkeys: usize,
    pub settings: usize,
    pub uploaders: usize,
}

/// ShareX's folder: Documents\ShareX (wherever Documents is), unless `LAWYERX_SHAREX_DIR`
/// points elsewhere (a portable ShareX, or tests).
pub fn default_dir() -> Option<PathBuf> {
    if let Some(d) = std::env::var_os("LAWYERX_SHAREX_DIR") {
        return Some(PathBuf::from(d));
    }
    dirs::document_dir().map(|d| d.join("ShareX")).filter(|d| d.join("HotkeysConfig.json").exists() || d.join("ApplicationConfig.json").exists())
}

fn read_json(path: &Path) -> Option<Value> {
    let text = std::fs::read_to_string(path).ok()?;
    serde_json::from_str(text.trim_start_matches('\u{feff}')).ok()
}

/// A ShareX task name as a `Job`, older names included.
fn job_named(name: &str) -> Option<Job> {
    let name = match name {
        "RectangleLight" => "RectangleRegion",
        "QRCodeScanScreen" => "QRCodeDecodeFromScreen",
        other => other,
    };
    serde_json::from_value(Value::String(name.to_string())).ok()
}

/// ShareX's after-capture steps ("CopyImageToClipboard, SaveImageToFile") as tasks.
fn tasks_from(after_capture: &str) -> Tasks {
    let has = |flag: &str| after_capture.split(',').any(|f| f.trim() == flag);
    Tasks {
        copy_image: has("CopyImageToClipboard"),
        save: has("SaveImageToFile") || has("SaveImageToFileWithDialog"),
        upload: None,
        open_editor: has("AnnotateImage"),
        pin: has("PinToScreen"),
        copy_text: has("DoOCR"),
        show_card: true,
        copy_file: has("CopyFileToClipboard"),
        copy_path: has("CopyFilePathToClipboard"),
        show_in_folder: has("ShowInExplorer"),
        beautify: false,
    }
}

/// Friendly names for ShareX's after-capture steps, for showing what will be imported.
fn describe_steps(after_capture: &str) -> String {
    let names: Vec<&str> = after_capture
        .split(',')
        .filter_map(|f| match f.trim() {
            "CopyImageToClipboard" => Some("copy image"),
            "SaveImageToFile" | "SaveImageToFileWithDialog" => Some("save to file"),
            "AnnotateImage" => Some("open in editor"),
            "PinToScreen" => Some("pin to screen"),
            "DoOCR" => Some("copy text (OCR)"),
            "CopyFileToClipboard" => Some("copy file"),
            "CopyFilePathToClipboard" => Some("copy file path"),
            "ShowInExplorer" => Some("show in Explorer"),
            _ => None,
        })
        .collect();
    if names.is_empty() { "nothing".into() } else { names.join(", ") }
}

fn str_of<'a>(v: &'a Value, path: &[&str]) -> Option<&'a str> {
    path.iter().try_fold(v, |v, k| v.get(*k))?.as_str()
}

fn num_of(v: &Value, path: &[&str]) -> Option<f64> {
    path.iter().try_fold(v, |v, k| v.get(*k))?.as_f64()
}

fn bool_of(v: &Value, path: &[&str]) -> Option<bool> {
    path.iter().try_fold(v, |v, k| v.get(*k))?.as_bool()
}

/// Reads the ShareX setup in `dir`. Missing or unreadable files are simply left out.
pub fn load(dir: &Path) -> Found {
    let app = read_json(&dir.join("ApplicationConfig.json"));
    let defaults = app.as_ref().and_then(|a| a.get("DefaultTaskSettings")).cloned().unwrap_or(Value::Null);
    let default_steps = str_of(&defaults, &["AfterCaptureJob"]).unwrap_or("CopyImageToClipboard, SaveImageToFile").to_string();

    // Hotkeys: ShareX's list, row for row. A row with its own after-capture steps or capture
    // settings keeps them (a custom row); the rest use the defaults, as in ShareX.
    let mut hotkeys = Vec::new();
    if let Some(list) = read_json(&dir.join("HotkeysConfig.json")).and_then(|h| h.get("Hotkeys").and_then(|l| l.as_array()).cloned()) {
        for item in &list {
            let task = item.get("TaskSettings").cloned().unwrap_or(Value::Null);
            let job_name = str_of(&task, &["Job"]).unwrap_or("");
            let keys = str_of(item, &["HotkeyInfo", "Hotkey"]).and_then(|k| crate::hotkeys::from_sharex(k, bool_of(item, &["HotkeyInfo", "Win"]).unwrap_or(false))).unwrap_or_default();
            let description = str_of(&task, &["Description"]).map(str::trim).unwrap_or("").to_string();
            let job = job_named(job_name);
            let label = if !description.is_empty() {
                description.clone()
            } else {
                job.map(|j| j.name().to_string()).unwrap_or_else(|| format!("{job_name} (ShareX)"))
            };
            let row = job.map(|job| {
                let own_steps = !bool_of(&task, &["UseDefaultAfterCaptureJob"]).unwrap_or(true);
                let own_capture = !bool_of(&task, &["UseDefaultCaptureSettings"]).unwrap_or(true);
                let steps = if own_steps { str_of(&task, &["AfterCaptureJob"]).unwrap_or(&default_steps) } else { &default_steps };
                let delay = if own_capture { num_of(&task, &["CaptureSettings", "ScreenshotDelay"]).unwrap_or(0.0) } else { 0.0 };
                Workflow { name: description.clone(), hotkey: keys.clone(), job, custom: own_steps || own_capture, delay_s: delay.round().max(0.0) as u32, tasks: tasks_from(steps) }
            });
            let mut found = FoundHotkey { label, keys, row, selected: false };
            found.selected = found.row.is_some();
            hotkeys.push(found);
        }
    }

    // Settings.
    let mut settings: Vec<FoundSetting> = Vec::new();
    if app.is_some() {
        let steps = default_steps.clone();
        settings.push(FoundSetting {
            label: "After capture",
            value: describe_steps(&steps),
            selected: true,
            apply: Box::new(move |s: &mut Settings| {
                let t = tasks_from(&steps);
                s.copy_to_clipboard = t.copy_image;
                s.save_to_disk = t.save;
                s.after_open_editor = t.open_editor;
                s.after_pin = t.pin;
                s.after_ocr = t.copy_text;
                s.after_copy_file = t.copy_file;
                s.after_copy_path = t.copy_path;
                s.after_show_in_folder = t.show_in_folder;
            }),
        });
        if let Some(after_upload) = str_of(&defaults, &["AfterUploadJob"]).map(str::to_string) {
            let copy = after_upload.split(',').any(|f| f.trim() == "CopyURLToClipboard");
            let open = after_upload.split(',').any(|f| f.trim() == "OpenURL");
            let value = match (copy, open) {
                (true, true) => "copy link, open link",
                (true, false) => "copy link",
                (false, true) => "open link",
                _ => "nothing",
            };
            settings.push(FoundSetting {
                label: "After upload",
                value: value.into(),
                selected: true,
                apply: Box::new(move |s: &mut Settings| {
                    s.copy_link = copy;
                    s.open_link = open;
                }),
            });
        }
        if let Some(pattern) = str_of(&defaults, &["UploadSettings", "NameFormatPattern"]).filter(|p| !p.trim().is_empty()).map(str::to_string) {
            settings.push(FoundSetting { label: "File name pattern", value: pattern.clone(), selected: true, apply: Box::new(move |s: &mut Settings| s.name_pattern = pattern.clone()) });
        }
        let format = str_of(&defaults, &["ImageSettings", "ImageFormat"]).unwrap_or("PNG").to_ascii_uppercase();
        let auto = bool_of(&defaults, &["ImageSettings", "ImageAutoUseJPEG"]).unwrap_or(false);
        let auto_kb = num_of(&defaults, &["ImageSettings", "ImageAutoUseJPEGSize"]).unwrap_or(2048.0).max(1.0) as u32;
        let quality = num_of(&defaults, &["ImageSettings", "ImageJPEGQuality"]).unwrap_or(90.0).clamp(1.0, 100.0) as u8;
        let (image_format, value) = match (format.as_str(), auto) {
            ("JPEG" | "JPG", _) => (Some(ImageFormat::Jpeg), format!("JPEG, quality {quality}")),
            ("PNG", true) => (Some(ImageFormat::Auto), format!("PNG, JPEG when over {auto_kb} KB")),
            ("PNG", false) => (Some(ImageFormat::Png), "PNG".to_string()),
            (other, _) => (None, format!("{other} (LawyerX saves PNG or JPEG)")),
        };
        if let Some(f) = image_format {
            settings.push(FoundSetting {
                label: "Image format",
                value,
                selected: true,
                apply: Box::new(move |s: &mut Settings| {
                    s.image_format = f;
                    s.jpeg_quality = quality;
                    s.auto_jpeg_kb = auto_kb;
                }),
            });
        }
        if let Some(cursor) = bool_of(&defaults, &["CaptureSettings", "ShowCursor"]) {
            settings.push(FoundSetting { label: "Show cursor in screenshots", value: if cursor { "yes" } else { "no" }.into(), selected: true, apply: Box::new(move |s: &mut Settings| s.show_cursor = cursor) });
        }
        if let Some(delay) = num_of(&defaults, &["CaptureSettings", "ScreenshotDelay"]).filter(|d| *d > 0.0) {
            let secs = delay.round() as u32;
            settings.push(FoundSetting { label: "Screenshot delay", value: format!("{secs} s"), selected: true, apply: Box::new(move |s: &mut Settings| s.capture_delay_s = secs) });
        }
        if let Some(fps) = num_of(&defaults, &["CaptureSettings", "GIFFPS"]) {
            let fps = (fps as u32).clamp(5, 50);
            settings.push(FoundSetting { label: "GIF frame rate", value: format!("{fps} fps"), selected: true, apply: Box::new(move |s: &mut Settings| s.recording.gif_fps = fps) });
        }
        if let Some(fps) = num_of(&defaults, &["CaptureSettings", "ScreenRecordFPS"]) {
            let fps = (fps as u32).clamp(5, 120);
            settings.push(FoundSetting { label: "Recording frame rate", value: format!("{fps} fps"), selected: true, apply: Box::new(move |s: &mut Settings| s.recording.fps = fps) });
        }
        let tray = app.as_ref().and_then(|a| str_of(a, &["TrayLeftClickAction"])).and_then(|t| match t {
            "RectangleRegion" => Some((TrayClick::Region, "capture region")),
            "OpenMainWindow" => Some((TrayClick::MainWindow, "open the main window")),
            _ => None,
        });
        if let Some((click, name)) = tray {
            settings.push(FoundSetting { label: "Tray icon click", value: name.into(), selected: true, apply: Box::new(move |s: &mut Settings| s.tray_left_click = click) });
        }
        // Where ShareX saves: offered, not selected, since it moves where new captures go.
        let custom = app.as_ref().filter(|a| bool_of(a, &["UseCustomScreenshotsPath"]).unwrap_or(false)).and_then(|a| str_of(a, &["CustomScreenshotsPath"])).filter(|p| !p.trim().is_empty()).map(PathBuf::from);
        let folder = custom.unwrap_or_else(|| dir.join("Screenshots"));
        let shown = folder.display().to_string();
        settings.push(FoundSetting { label: "Save new captures in ShareX's folder", value: shown, selected: false, apply: Box::new(move |s: &mut Settings| s.save_dir = Some(folder.clone())) });
    }

    // Custom uploaders: each is an .sxcu object.
    let mut uploaders = Vec::new();
    if let Some(list) = read_json(&dir.join("UploadersConfig.json")).and_then(|u| u.get("CustomUploadersList").and_then(|l| l.as_array()).cloned()) {
        for item in list {
            if let Ok((destination, _warnings)) = lx_core::upload::import_sxcu(&item.to_string()) {
                uploaders.push(FoundUploader { destination, selected: true });
            }
        }
    }

    let db = dir.join("History.db");
    let history = lx_core::sharex::count_history(&db).filter(|n| *n > 0).map(|count| FoundHistory { db, count, selected: true });
    Found { dir: dir.to_path_buf(), hotkeys, settings, uploaders, history }
}

/// Applies the selected hotkeys, settings and uploaders (history is imported by the
/// services thread). The selected ShareX rows replace LawyerX's hotkey list, as ShareX's
/// own list. Rows made in LawyerX stay, after them: those with their own settings, and the
/// command palette (unless ShareX's rows already have those); keys an imported row now uses
/// are taken off them.
pub fn apply(found: &Found, s: &mut Settings) -> Applied {
    let mut done = Applied::default();
    let rows: Vec<Workflow> = found.hotkeys.iter().filter(|h| h.selected).filter_map(|h| h.row.clone()).collect();
    if !rows.is_empty() {
        done.hotkeys = rows.len();
        let own: Vec<Workflow> = s
            .workflows
            .drain(..)
            .filter(|w| (w.custom || (w.job == Job::CommandPalette && !rows.iter().any(|r| r.job == Job::CommandPalette))) && !rows.iter().any(|r| r.job == w.job && r.custom == w.custom && r.tasks == w.tasks && r.name == w.name))
            .collect();
        s.workflows = rows;
        // A kept row loses keys an imported row now uses.
        for mut w in own {
            if s.workflows.iter().any(|r| !w.hotkey.is_empty() && r.hotkey.eq_ignore_ascii_case(&w.hotkey)) {
                w.hotkey.clear();
            }
            s.workflows.push(w);
        }
    }
    for setting in found.settings.iter().filter(|x| x.selected) {
        (setting.apply)(s);
        done.settings += 1;
    }
    for u in found.uploaders.iter().filter(|u| u.selected) {
        if !s.destinations.iter().any(|d| d.name == u.destination.name) {
            s.destinations.push(u.destination.clone());
            done.uploaders += 1;
        }
    }
    done
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;
    use crate::app::Action;

    pub(crate) fn sample_dir() -> PathBuf {
        let dir = std::env::temp_dir().join(format!("lx-sharex-import-{}-{}", std::process::id(), std::thread::current().name().unwrap_or("t").replace(':', "_")));
        std::fs::create_dir_all(&dir).unwrap();
        // Shaped like a real ShareX 17 setup.
        std::fs::write(
            dir.join("HotkeysConfig.json"),
            r#"{"Hotkeys":[
                {"HotkeyInfo":{"Hotkey":"D, Shift","Win":true},"TaskSettings":{"Description":"","Job":"RectangleRegion","UseDefaultAfterCaptureJob":true}},
                {"HotkeyInfo":{"Hotkey":"PrintScreen","Win":false},"TaskSettings":{"Description":"","Job":"PrintScreen"}},
                {"HotkeyInfo":{"Hotkey":"PrintScreen, Alt","Win":false},"TaskSettings":{"Job":"ActiveWindow"}},
                {"HotkeyInfo":{"Hotkey":"PrintScreen, Shift","Win":false},"TaskSettings":{"Job":"ScreenRecorder"}},
                {"HotkeyInfo":{"Hotkey":"PrintScreen, Shift, Control","Win":false},"TaskSettings":{"Job":"ScreenRecorderGIF"}},
                {"HotkeyInfo":{"Hotkey":"T, Control, Alt","Win":false},"TaskSettings":{"Description":"Grab text","Job":"OCR"}},
                {"HotkeyInfo":{"Hotkey":"R, Control, Shift","Win":false},"TaskSettings":{"Description":"Region, pin it","Job":"RectangleRegion","UseDefaultAfterCaptureJob":false,"AfterCaptureJob":"PinToScreen"}},
                {"HotkeyInfo":{"Hotkey":"H, Control, Shift","Win":false},"TaskSettings":{"Job":"HashCheck"}},
                {"HotkeyInfo":{"Hotkey":"None","Win":false},"TaskSettings":{"Job":"ScrollingCapture"}}
            ],"ApplicationVersion":"17.0.0"}"#,
        )
        .unwrap();
        std::fs::write(
            dir.join("ApplicationConfig.json"),
            "\u{feff}".to_string()
                + r#"{"DefaultTaskSettings":{"AfterCaptureJob":"CopyImageToClipboard, SaveImageToFile, AnnotateImage","AfterUploadJob":"CopyURLToClipboard",
                "UploadSettings":{"NameFormatPattern":"%ra{10}"},"ImageSettings":{"ImageFormat":"PNG","ImageAutoUseJPEG":true,"ImageAutoUseJPEGSize":1500,"ImageJPEGQuality":85},
                "CaptureSettings":{"ShowCursor":true,"ScreenshotDelay":0,"GIFFPS":20,"ScreenRecordFPS":60}},
                "TrayLeftClickAction":"OpenMainWindow","UseCustomScreenshotsPath":false}"#,
        )
        .unwrap();
        std::fs::write(
            dir.join("UploadersConfig.json"),
            r#"{"CustomUploadersList":[{"Version":"17.0.0","Name":"My host","DestinationType":"ImageUploader","RequestMethod":"POST","RequestURL":"https://example.com/upload","Body":"MultipartFormData","FileFormName":"file","URL":"{json:url}"}]}"#,
        )
        .unwrap();
        dir
    }

    #[test]
    fn a_sharex_setup_maps_onto_lawyerx() {
        let dir = sample_dir();
        let found = load(&dir);
        let by_label = |l: &str| found.hotkeys.iter().find(|h| h.label == l).unwrap();
        let row = |l: &str| by_label(l).row.clone().unwrap();
        assert_eq!(by_label("Capture region").keys, "shift+super+KeyD");
        assert_eq!((row("Capture region").job, row("Capture region").custom), (Job::RectangleRegion, false));
        assert_eq!(by_label("Capture entire screen").keys, "PrintScreen");
        assert_eq!(by_label("Start/Stop screen recording (GIF)").keys, "ctrl+shift+PrintScreen");
        // ShareX's description is the row's name.
        let text = row("Grab text");
        assert_eq!((text.job, text.hotkey.as_str(), text.title()), (Job::OCR, "ctrl+alt+KeyT", "Grab text".to_string()));
        // A second region hotkey with its own steps keeps them.
        let pin = row("Region, pin it");
        assert!(pin.custom && pin.tasks.pin && !pin.tasks.copy_image);
        // A ShareX task LawyerX cannot run yet comes over too, greyed out.
        assert!(!by_label("Hash checker").usable() && by_label("Hash checker").selected);
        assert_eq!(by_label("Start/Stop scrolling capture").keys, "", "no keys set in ShareX");
        assert_eq!(found.uploaders.len(), 1);

        let mut s = Settings::default();
        // A workflow made in LawyerX, on keys ShareX's list does not use.
        let mine = Workflow { name: "Mine".into(), hotkey: "ctrl+alt+KeyM".into(), job: Job::RectangleRegion, custom: true, ..Default::default() };
        s.workflows.push(mine.clone());
        let done = apply(&found, &mut s);
        assert_eq!(s.workflows.last(), Some(&mine), "the user's own workflow stays, after ShareX's rows");
        s.workflows.pop();
        let jobs: Vec<Job> = s.workflows.iter().map(|w| w.job).collect();
        assert_eq!(jobs, [Job::RectangleRegion, Job::PrintScreen, Job::ActiveWindow, Job::ScreenRecorder, Job::ScreenRecorderGIF, Job::OCR, Job::RectangleRegion, Job::HashCheck, Job::ScrollingCapture, Job::CommandPalette]);
        assert_eq!(s.workflows[0].hotkey, "shift+super+KeyD");
        assert_eq!(Action::Region.hotkey(&s), "shift+super+KeyD");
        assert_eq!(Action::ActiveWindow.hotkey(&s), "alt+PrintScreen");
        assert!(s.after_open_editor && s.copy_to_clipboard && s.save_to_disk);
        assert_eq!(s.name_pattern, "%ra{10}");
        assert_eq!((s.image_format, s.auto_jpeg_kb, s.jpeg_quality), (ImageFormat::Auto, 1500, 85));
        assert!(s.show_cursor);
        assert_eq!((s.recording.gif_fps, s.recording.fps), (20, 60));
        assert_eq!(s.tray_left_click, TrayClick::MainWindow);
        assert_eq!(s.save_dir, None, "the folder is offered but not chosen by default");
        assert_eq!(s.destinations.len(), 1);
        assert_eq!(done.hotkeys, 9);
        // Importing twice gives the same list.
        let before = s.workflows.clone();
        let again = apply(&found, &mut s);
        assert_eq!((again.uploaders, &s.workflows), (0, &before));
        // A ShareX row identical to one already kept is not added twice.
        assert_eq!(s.workflows.iter().filter(|w| w.name == "Region, pin it").count(), 1);
        // Every imported hotkey is one LawyerX can register and that does not block typing.
        for h in found.hotkeys.iter().filter(|h| h.selected) {
            assert!(crate::hotkeys::blocks_typing(&h.keys).is_none(), "{}", h.keys);
        }
        let _ = std::fs::remove_dir_all(&dir);
    }
}
