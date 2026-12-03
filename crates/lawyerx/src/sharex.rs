//! Bringing a ShareX setup over: its hotkeys (as built-in hotkeys or workflows), its
//! after-capture and file settings, its custom uploaders and its history. Everything is
//! read from ShareX's own files (Documents\ShareX) and nothing there is changed. Each item
//! is offered on its own, so any part can be left out.

use crate::app::Action;
use crate::settings::{CaptureKind, ImageFormat, Settings, Tasks, TrayClick, Workflow};
use serde_json::Value;
use std::path::{Path, PathBuf};

/// What a ShareX hotkey becomes here.
#[derive(Clone, Debug, PartialEq)]
pub enum Target {
    Builtin(Action),
    Workflow(Workflow),
    /// A ShareX task LawyerX does not have; shown, but cannot be imported.
    Unsupported,
}

#[derive(Clone, Debug)]
pub struct FoundHotkey {
    /// What it does, in ShareX's words (its description, or the task's name).
    pub label: String,
    /// The keys, as hotkey text (empty when ShareX has none set).
    pub keys: String,
    pub target: Target,
    pub selected: bool,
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
    pub workflows: usize,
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

/// The LawyerX target for a ShareX task (its `Job` name).
fn target_for(job: &str) -> (Option<Action>, Option<CaptureKind>, &'static str) {
    match job {
        "RectangleRegion" | "RectangleLight" | "RectangleTransparent" | "CustomRegion" => (Some(Action::Region), Some(CaptureKind::Region), "Capture region"),
        "PrintScreen" => (Some(Action::Fullscreen), Some(CaptureKind::Fullscreen), "Capture entire screen"),
        "ActiveWindow" => (Some(Action::ActiveWindow), Some(CaptureKind::Window), "Capture active window"),
        "LastRegion" => (Some(Action::LastRegion), Some(CaptureKind::LastRegion), "Capture last region"),
        "ScreenRecorder" | "ScreenRecorderActiveWindow" | "ScreenRecorderCustomRegion" => (Some(Action::Record), None, "Screen recording"),
        "ScreenRecorderGIF" | "ScreenRecorderGIFActiveWindow" | "ScreenRecorderGIFCustomRegion" => (Some(Action::RecordGif), None, "Screen recording (GIF)"),
        "ActiveMonitor" => (None, Some(CaptureKind::ActiveMonitor), "Capture active monitor"),
        "ScrollingCapture" => (None, Some(CaptureKind::ScrollingCapture), "Scrolling capture"),
        "OCR" => (None, Some(CaptureKind::Ocr), "OCR"),
        "ScreenColorPicker" | "ColorPicker" => (None, Some(CaptureKind::ColorPicker), "Screen color picker"),
        "Ruler" => (None, Some(CaptureKind::Ruler), "Ruler"),
        "QRCodeScanScreen" | "QRCodeDecodeFromScreen" | "QRCodeScanRegion" => (None, Some(CaptureKind::QrScan), "Scan QR code"),
        "PinToScreen" | "PinToScreenFromScreen" => (None, Some(CaptureKind::PinRegion), "Pin to screen"),
        "ClipboardUpload" | "ClipboardUploadWithContentViewer" => (None, Some(CaptureKind::UploadClipboard), "Upload from clipboard"),
        _ => (None, None, ""),
    }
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

    // Hotkeys: the first hotkey for each built-in task becomes that hotkey; more of the
    // same, and the other tools, become workflows.
    let mut hotkeys = Vec::new();
    let mut used_builtin: Vec<Action> = Vec::new();
    if let Some(list) = read_json(&dir.join("HotkeysConfig.json")).and_then(|h| h.get("Hotkeys").and_then(|l| l.as_array()).cloned()) {
        for item in &list {
            let task = item.get("TaskSettings").cloned().unwrap_or(Value::Null);
            let job = str_of(&task, &["Job"]).unwrap_or("");
            let keys = str_of(item, &["HotkeyInfo", "Hotkey"]).and_then(|k| crate::hotkeys::from_sharex(k, bool_of(item, &["HotkeyInfo", "Win"]).unwrap_or(false))).unwrap_or_default();
            let description = str_of(&task, &["Description"]).filter(|d| !d.trim().is_empty());
            let (builtin, capture, name) = target_for(job);
            let label = description.map(str::to_string).unwrap_or_else(|| if name.is_empty() { format!("{job} (ShareX)") } else { name.to_string() });
            let target = match (builtin, capture) {
                (Some(a), _) if !used_builtin.contains(&a) => {
                    used_builtin.push(a);
                    Target::Builtin(a)
                }
                (_, Some(kind)) => {
                    let own_steps = !bool_of(&task, &["UseDefaultAfterCaptureJob"]).unwrap_or(true);
                    let steps = if own_steps { str_of(&task, &["AfterCaptureJob"]).unwrap_or(&default_steps) } else { &default_steps };
                    let delay = if !bool_of(&task, &["UseDefaultCaptureSettings"]).unwrap_or(true) { num_of(&task, &["CaptureSettings", "ScreenshotDelay"]).unwrap_or(0.0) } else { 0.0 };
                    Target::Workflow(Workflow { name: label.clone(), hotkey: keys.clone(), capture: kind, delay_s: delay.round().max(0.0) as u32, tasks: tasks_from(steps) })
                }
                _ => Target::Unsupported,
            };
            let selected = !matches!(target, Target::Unsupported) && !keys.is_empty();
            hotkeys.push(FoundHotkey { label, keys, target, selected });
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
/// services thread). A built-in hotkey's keys are replaced; workflows are added, unless
/// one with the same name and keys exists already.
pub fn apply(found: &Found, s: &mut Settings) -> Applied {
    let mut done = Applied::default();
    for h in found.hotkeys.iter().filter(|h| h.selected) {
        match &h.target {
            Target::Builtin(a) => {
                if let Some(slot) = a.hotkey_mut(s) {
                    *slot = h.keys.clone();
                    done.hotkeys += 1;
                }
            }
            Target::Workflow(w) => {
                if !s.workflows.iter().any(|x| x.name == w.name && x.hotkey == w.hotkey) {
                    s.workflows.push(w.clone());
                    done.workflows += 1;
                }
            }
            Target::Unsupported => {}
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
        assert_eq!(by_label("Capture region").keys, "shift+super+KeyD");
        assert_eq!(by_label("Capture region").target, Target::Builtin(Action::Region));
        assert_eq!(by_label("Capture entire screen").keys, "PrintScreen");
        assert_eq!(by_label("Screen recording (GIF)").keys, "ctrl+shift+PrintScreen");
        // A tool becomes a workflow with ShareX's description as its name.
        match &by_label("Grab text").target {
            Target::Workflow(w) => assert_eq!((w.capture, w.hotkey.as_str()), (CaptureKind::Ocr, "ctrl+alt+KeyT")),
            t => panic!("{t:?}"),
        }
        // A second region hotkey with its own steps becomes a workflow with those steps.
        match &by_label("Region, pin it").target {
            Target::Workflow(w) => assert!(w.tasks.pin && !w.tasks.copy_image),
            t => panic!("{t:?}"),
        }
        assert!(found.hotkeys.iter().any(|h| h.target == Target::Unsupported && !h.selected), "ShareX-only tasks are shown, not imported");
        assert!(!found.hotkeys.iter().find(|h| h.label == "Scrolling capture").unwrap().selected, "no keys: nothing to import");
        assert_eq!(found.uploaders.len(), 1);

        let mut s = Settings::default();
        let done = apply(&found, &mut s);
        assert_eq!(s.hotkeys.region, "shift+super+KeyD");
        assert_eq!(s.hotkeys.window, "alt+PrintScreen");
        assert_eq!(s.hotkeys.record, "shift+PrintScreen");
        assert!(s.after_open_editor && s.copy_to_clipboard && s.save_to_disk);
        assert_eq!(s.name_pattern, "%ra{10}");
        assert_eq!((s.image_format, s.auto_jpeg_kb, s.jpeg_quality), (ImageFormat::Auto, 1500, 85));
        assert!(s.show_cursor);
        assert_eq!((s.recording.gif_fps, s.recording.fps), (20, 60));
        assert_eq!(s.tray_left_click, TrayClick::MainWindow);
        assert_eq!(s.save_dir, None, "the folder is offered but not chosen by default");
        assert_eq!(s.destinations.len(), 1);
        assert_eq!(done.workflows, 2);
        // Importing twice adds nothing new.
        let again = apply(&found, &mut s);
        assert_eq!((again.workflows, again.uploaders, s.workflows.len()), (0, 0, 2));
        // Every imported hotkey is one LawyerX can register and that does not block typing.
        for h in found.hotkeys.iter().filter(|h| h.selected) {
            assert!(crate::hotkeys::blocks_typing(&h.keys).is_none(), "{}", h.keys);
        }
        let _ = std::fs::remove_dir_all(&dir);
    }
}
