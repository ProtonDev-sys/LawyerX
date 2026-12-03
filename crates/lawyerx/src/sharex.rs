//! Bringing a ShareX setup over: its hotkey list (row for row, the same tasks), its
//! after-capture and file settings, its custom uploaders and its history. Everything is
//! read from ShareX's own files (Documents\ShareX) and nothing there is changed. Each item
//! is offered on its own, so any part can be left out.

use crate::jobs::Job;
use crate::settings::{Settings, Workflow};
use crate::tasksettings::TaskDoc;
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

/// ShareX's after capture tasks in its words ("Copy image to clipboard, Save image to file").
fn describe_steps(after_capture: &str) -> String {
    let set: Vec<&str> = after_capture.split(',').map(str::trim).collect();
    let names: Vec<&str> = crate::tasksettings::AFTER_CAPTURE_INFO.iter().filter(|(f, _, _)| set.contains(f)).map(|(_, l, _)| *l).collect();
    if names.is_empty() { "None".into() } else { names.join(", ") }
}

/// A TaskSettings object from ShareX's files as LawyerX's task document: the same fields,
/// without the task and description (LawyerX keeps those on the hotkey row).
fn task_doc(task: &Value) -> TaskDoc {
    let mut t = task.clone();
    if let Some(o) = t.as_object_mut() {
        o.remove("Job");
        o.remove("Description");
    }
    TaskDoc(t)
}

fn str_of<'a>(v: &'a Value, path: &[&str]) -> Option<&'a str> {
    path.iter().try_fold(v, |v, k| v.get(*k))?.as_str()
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
            // Its task settings come over as they are: ShareX's and LawyerX's are the same.
            let row = job.map(|job| Workflow { name: description.clone(), hotkey: keys.clone(), job, task: crate::tasksettings::cleaned(&task_doc(&task)) });
            let mut found = FoundHotkey { label, keys, row, selected: false };
            found.selected = found.row.is_some();
            hotkeys.push(found);
        }
    }

    // Settings.
    let mut settings: Vec<FoundSetting> = Vec::new();
    if app.is_some() {
        // The default task settings, whole: after capture and upload tasks, image, capture,
        // recording, naming and every other option, in ShareX's own shape.
        if defaults.is_object() {
            let doc = task_doc(&defaults);
            let format = doc.str("ImageSettings.ImageFormat").to_string();
            let value = format!("after capture: {}; {format} images; file names {}", describe_steps(&default_steps), doc.str("UploadSettings.NameFormatPattern"));
            settings.push(FoundSetting { label: "Task settings", value, selected: true, apply: Box::new(move |s: &mut Settings| *s.task_mut() = doc.clone()) });
        }
        // The application settings, whole (tray actions, theme, history, main window and every
        // other option), in ShareX's own shape. The screenshots folder is offered on its own
        // below, since it moves where new captures go.
        if let Some(a) = app.as_ref().filter(|a| a.is_object()) {
            let mut doc = a.clone();
            if let Some(o) = doc.as_object_mut() {
                for k in ["DefaultTaskSettings", "UseCustomScreenshotsPath", "CustomScreenshotsPath", "FirstTimeRunDate", "ApplicationVersion"] {
                    o.remove(k);
                }
            }
            let doc = crate::appsettings::AppDoc(doc);
            let view = crate::appsettings::AppView::of(&doc);
            let value = format!("tray click: {}; {} theme; history {}", view.tray_click.name(), match view.theme { crate::settings::ThemePref::Light => "light", crate::settings::ThemePref::Dark => "dark", _ => "system" }, if view.history { "on" } else { "off" });
            settings.push(FoundSetting {
                label: "Application settings",
                value,
                selected: true,
                apply: Box::new(move |s: &mut Settings| {
                    // These stay LawyerX's: where captures go (offered on its own), whether hotkeys
                    // are on (ShareX's are often switched off so LawyerX can have the keys), the
                    // tools hidden from the grid (ShareX names them differently) and searchable
                    // text (ShareX leaves it off by default).
                    let mut d = doc.clone();
                    for k in ["UseCustomScreenshotsPath", "CustomScreenshotsPath", "DisableHotkeys", "HiddenTools", "HistorySaveOCRText"] {
                        if let Some(v) = s.app_doc().get(k).cloned() {
                            d.set(k, v);
                        }
                    }
                    *s.app_mut() = d;
                }),
            });
        }
        // Where ShareX saves: offered, not selected, since it moves where new captures go.
        let custom = app.as_ref().filter(|a| bool_of(a, &["UseCustomScreenshotsPath"]).unwrap_or(false)).and_then(|a| str_of(a, &["CustomScreenshotsPath"])).filter(|p| !p.trim().is_empty()).map(PathBuf::from);
        let folder = custom.unwrap_or_else(|| dir.join("Screenshots"));
        let shown = folder.display().to_string();
        settings.push(FoundSetting { label: "Save new captures in ShareX's folder", value: shown, selected: false, apply: Box::new(move |s: &mut Settings| {
            let a = s.app_mut();
            a.set("UseCustomScreenshotsPath", true);
            a.set("CustomScreenshotsPath", folder.display().to_string());
        }) });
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
            .filter(|w| (w.custom() || (w.job == Job::CommandPalette && !rows.iter().any(|r| r.job == Job::CommandPalette))) && !rows.iter().any(|r| r.job == w.job && r.task == w.task && r.name == w.name))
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
                {"HotkeyInfo":{"Hotkey":"H, Control, Shift","Win":false},"TaskSettings":{"Job":"ToggleActionsToolbar"}},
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
        assert_eq!((row("Capture region").job, row("Capture region").custom()), (Job::RectangleRegion, false));
        assert_eq!(by_label("Capture entire screen").keys, "PrintScreen");
        assert_eq!(by_label("Start/Stop screen recording (GIF)").keys, "ctrl+shift+PrintScreen");
        // ShareX's description is the row's name.
        let text = row("Grab text");
        assert_eq!((text.job, text.hotkey.as_str(), text.title()), (Job::OCR, "ctrl+alt+KeyT", "Grab text".to_string()));
        // A second region hotkey with its own steps keeps them.
        let pin = row("Region, pin it");
        let steps = crate::tasksettings::TaskView::of(&crate::tasksettings::effective(&pin.task, &TaskDoc::default()));
        assert!(pin.custom() && steps.pin && !steps.copy_image);
        assert!(!row("Grab text").custom(), "a row on the defaults stays on them");
        // A ShareX task LawyerX cannot run yet comes over too, greyed out.
        assert!(!by_label("Toggle actions toolbar").usable() && by_label("Toggle actions toolbar").selected);
        assert_eq!(by_label("Start/Stop scrolling capture").keys, "", "no keys set in ShareX");
        assert_eq!(found.uploaders.len(), 1);

        let mut s = Settings::default();
        // A workflow made in LawyerX, on keys ShareX's list does not use.
        let mut own = TaskDoc::default();
        own.set("UseDefaultAfterCaptureJob", false);
        let mine = Workflow { name: "Mine".into(), hotkey: "ctrl+alt+KeyM".into(), job: Job::RectangleRegion, task: own };
        s.workflows.push(mine.clone());
        let done = apply(&found, &mut s);
        assert_eq!(s.workflows.last(), Some(&mine), "the user's own workflow stays, after ShareX's rows");
        s.workflows.pop();
        let jobs: Vec<Job> = s.workflows.iter().map(|w| w.job).collect();
        assert_eq!(jobs, [Job::RectangleRegion, Job::PrintScreen, Job::ActiveWindow, Job::ScreenRecorder, Job::ScreenRecorderGIF, Job::OCR, Job::RectangleRegion, Job::ToggleActionsToolbar, Job::ScrollingCapture, Job::CommandPalette]);
        assert_eq!(s.workflows[0].hotkey, "shift+super+KeyD");
        assert_eq!(Action::Region.hotkey(&s), "shift+super+KeyD");
        assert_eq!(Action::ActiveWindow.hotkey(&s), "alt+PrintScreen");
        // ShareX's default task settings came over whole.
        let t = s.task();
        assert!(t.open_editor && t.copy_image && t.save);
        assert_eq!(t.name_pattern, "%ra{10}");
        assert_eq!((t.jpeg, t.auto_jpeg, t.auto_jpeg_kb, t.jpeg_quality), (false, true, 1500, 85));
        assert!(t.show_cursor);
        assert_eq!((t.gif_fps, t.fps), (20, 60));
        assert_eq!(s.app().tray_click, Job::OpenMainWindow, "the application settings came over");
        assert_eq!(s.app().save_dir, None, "the folder is offered but not chosen by default");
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
