//! Task settings, ported from ShareX 22.5's TaskSettingsWindow and TaskSettingsPageBuilder
//! (docs/port/task-settings-spec.md lists every page and control). The same window edits the
//! default task settings or one hotkey's: for a hotkey, the Task page comes first and each
//! section has its "Override ..." card; sections it does not override show the defaults,
//! greyed out.
//!
//! Every control is bound to its field in the task document (tasksettings.rs). Fields LawyerX
//! does not act on yet (`tasksettings::honoured`) are shown in place, greyed out, so nothing
//! of ShareX's window is missing and nothing pretends to work.

use crate::jobs::Job;
use crate::menus::Entry as MenuEntry;
use crate::settings::{Settings, Workflow};
use crate::settingsui::{NavItem, PageUi, SettingsUi};
use crate::sx::Sx;
use crate::tasksettings::{self as ts, TaskDoc};
use serde_json::Value;

pub const SIZE: (f32, f32) = (950.0, 720.0);

/// What the window asks of the app.
#[derive(Clone, Debug, PartialEq)]
pub enum TaskRequest {
    /// Settings changed: save them (and re-read what depends on them).
    Save,
    /// Pick the screenshots folder for this hotkey.
    PickScreenshotsFolder,
}

pub struct TaskWin {
    pub ui: SettingsUi,
    /// The hotkey row whose settings are edited, or `None` for the default task settings.
    pub row: Option<usize>,
    pub requests: Vec<TaskRequest>,
}

fn nav(row: bool) -> Vec<NavItem> {
    let mut v = Vec::new();
    if row {
        v.push(NavItem::new("task", "Task", "keyboard"));
    }
    v.extend([
        NavItem::new("general", "General", "settings").with(vec![NavItem::new("general-notifications", "Notifications", "bell")]),
        NavItem::new("image", "Image", "image").with(vec![NavItem::new("image-effects", "Effects", "magic-wand"), NavItem::new("image-thumbnail", "Thumbnail", "images")]),
        NavItem::new("capture", "Capture", "camera").with(vec![NavItem::new("capture-region", "Region capture", "crop"), NavItem::new("capture-screen-recorder", "Screen recorder", "video"), NavItem::new("capture-ocr", "OCR", "text-recognition")]),
        NavItem::new("upload", "Upload", "upload").with(vec![NavItem::new("upload-file-naming", "File naming", "file-edit"), NavItem::new("upload-clipboard", "Clipboard upload", "clipboard"), NavItem::new("upload-filters", "Uploader filters", "filter")]),
        NavItem::new("tools", "Tools", "wrench").with(vec![NavItem::new("tools-image-editor", "Image editor", "image"), NavItem::new("tools-mouse-highlighter", "Mouse highlighter", "pointer-click")]),
        NavItem::new("actions", "Actions", "zap"),
        NavItem::new("watch-folders", "Watch folders", "folder-search"),
        NavItem::new("advanced", "Advanced", "sliders"),
    ]);
    v
}

/// The window title (ShareX: "ShareX - Task settings" / "... for {task}").
pub fn title(s: &Settings, row: Option<usize>) -> String {
    match row.and_then(|i| s.workflows.get(i)) {
        Some(w) => format!("LawyerX - Task settings for {}", w.title()),
        None => "LawyerX - Task settings".into(),
    }
}

impl TaskWin {
    pub fn new(row: Option<usize>) -> Self {
        Self { ui: SettingsUi::new(if row.is_some() { "task" } else { "general-notifications" }), row, requests: Vec::new() }
    }

    pub fn show(&mut self, ui: &mut egui::Ui, s: &mut Settings, dark: bool) {
        let sx = Sx::of(dark);
        let row = self.row.filter(|i| *i < s.workflows.len());
        // In the default settings, General and Upload open their first page (they hold only
        // the override card, which the defaults do not have).
        if row.is_none() {
            match self.ui.selected {
                "general" => self.ui.selected = "general-notifications",
                "upload" => self.ui.selected = "upload-file-naming",
                "task" => self.ui.selected = "general-notifications",
                _ => {}
            }
        }
        let mut doc = match row {
            Some(i) => s.row_doc(&s.workflows[i]),
            None => s.task_doc().clone(),
        };
        let before = doc.clone();
        let mut wf = row.map(|i| s.workflows[i].clone());
        let destinations: Vec<String> = s.destinations.iter().map(|d| d.name.clone()).collect();
        let mut pick_folder = false;
        let mut goto: Option<&'static str> = None;
        let items = nav(row.is_some());
        let is_row = row.is_some();
        self.ui.show(ui, &sx, &items, |id, p| {
            let mut c = Ctx { doc: &mut doc, row: is_row, #[cfg(test)] seen: Vec::new() };
            match id {
                "task" => {
                    if let Some(w) = wf.as_mut() {
                        task_page(p, &mut c, w, &destinations, &mut pick_folder);
                    }
                }
                "general" => {
                    c.override_card(p, "UseDefaultGeneralSettings", "Override general settings");
                }
                "general-notifications" => notifications_page(p, &mut c),
                "image" => image_page(p, &mut c),
                "image-effects" => effects_page(p, &mut c),
                "image-thumbnail" => thumbnail_page(p, &mut c),
                "capture" => capture_page(p, &mut c),
                "capture-region" => region_page(p, &mut c),
                "capture-screen-recorder" => {
                    if recorder_page(p, &mut c) {
                        goto = Some("tools-mouse-highlighter");
                    }
                }
                "capture-ocr" => ocr_page(p, &mut c),
                "upload" => {
                    c.override_card(p, "UseDefaultUploadSettings", "Override upload settings");
                }
                "upload-file-naming" => naming_page(p, &mut c),
                "upload-clipboard" => clipboard_page(p, &mut c),
                "upload-filters" => filters_page(p, &mut c),
                "tools" => tools_page(p, &mut c),
                "tools-image-editor" => image_editor_page(p, &mut c),
                "tools-mouse-highlighter" => highlighter_page(p, &mut c),
                "actions" => actions_page(p, &mut c),
                "watch-folders" => watch_page(p, &mut c),
                "advanced" => advanced_page(p, &mut c),
                _ => {}
            }
        });
        if let Some(g) = goto {
            self.ui.selected = g;
        }
        if pick_folder {
            self.requests.push(TaskRequest::PickScreenshotsFolder);
        }
        let mut changed = false;
        if let (Some(i), Some(w)) = (row, wf) {
            if w.job != s.workflows[i].job || w.name != s.workflows[i].name {
                s.workflows[i].job = w.job;
                s.workflows[i].name = w.name;
                changed = true;
            }
        }
        if doc != before {
            match row {
                Some(i) => s.workflows[i].task = ts::cleaned(&doc),
                None => *s.task_mut() = doc,
            }
            changed = true;
        }
        if changed {
            self.requests.push(TaskRequest::Save);
        }
    }
}

/// The document a page edits, and whether it is a hotkey's.
struct Ctx<'a> {
    doc: &'a mut TaskDoc,
    row: bool,
    /// Every field the page read (tests check they are ShareX's).
    #[cfg(test)]
    seen: Vec<String>,
}

const NOT_YET: &str = "Not in LawyerX yet";

impl Ctx<'_> {
    /// The "Override ..." card at the top of a hotkey's page; for the defaults, nothing.
    /// Returns whether the page's cards are live.
    fn override_card(&mut self, p: &mut PageUi, flag: &str, text: &str) -> bool {
        self.saw(flag);
        if !self.row {
            return true;
        }
        let mut own = !self.doc.get(flag).and_then(Value::as_bool).unwrap_or(true);
        if p.override_card(&mut own, text) {
            self.doc.set(flag, !own);
        }
        own
    }

    #[cfg(test)]
    fn saw(&mut self, path: &str) {
        self.seen.push(path.to_string());
    }

    #[cfg(not(test))]
    fn saw(&mut self, _: &str) {}

    /// Whether a section is the page's own (always, for the defaults).
    fn own(&self, flag: &str) -> bool {
        !self.row || !self.doc.get(flag).and_then(Value::as_bool).unwrap_or(true)
    }

    fn b(&self, path: &str) -> bool {
        self.doc.bool(path)
    }

    /// A check box bound to `path`; greyed out when LawyerX does not act on it.
    fn check(&mut self, p: &mut PageUi, label: &str, path: &str) {
        self.saw(path);
        let mut v = self.doc.bool(path);
        if ts::honoured(path) {
            if p.check(label, &mut v) {
                self.doc.set(path, v);
            }
        } else {
            p.check_soon(label, v);
        }
    }

    /// A check box whose value is the inverse of a field (the Task page's "Override ...").
    fn check_inv(&mut self, p: &mut PageUi, label: &str, path: &str, live: bool) {
        self.saw(path);
        let mut v = !self.doc.get(path).and_then(Value::as_bool).unwrap_or(true);
        if live {
            if p.check(label, &mut v) {
                self.doc.set(path, !v);
            }
        } else {
            p.check_soon(label, v);
        }
    }

    /// A number in a row.
    #[allow(clippy::too_many_arguments)]
    fn number(&mut self, p: &mut PageUi, label: &str, path: &str, min: f64, max: f64, step: f64, decimals: usize, tip: Option<&str>) {
        self.saw(path);
        let live = ts::honoured(path);
        let mut v = self.doc.num(path);
        let tip = if live { tip } else { Some(tip.unwrap_or(NOT_YET)) };
        let mut changed = false;
        p.enabled(live, |p| {
            p.row(label, tip, |p| changed = p.number(&mut v, min, max, step, decimals));
        });
        if changed {
            if decimals == 0 {
                self.doc.set(path, v.round() as i64);
            } else {
                self.doc.set(path, v);
            }
        }
    }

    /// A drop-down of an enum: (stored name, shown text).
    fn combo(&mut self, p: &mut PageUi, label: &str, path: &str, options: &[(&str, &str)], tip: Option<&str>) {
        self.saw(path);
        let live = ts::honoured(path);
        let cur = self.doc.str(path).to_string();
        let mut i = options.iter().position(|(v, _)| *v == cur).unwrap_or(usize::MAX);
        let texts: Vec<&str> = options.iter().map(|(_, t)| *t).collect();
        let avail = vec![true; texts.len()];
        let tip = if live { tip } else { Some(tip.unwrap_or(NOT_YET)) };
        let mut changed = false;
        p.enabled(live, |p| {
            p.row(label, tip, |p| changed = p.combo(path, &mut i, &texts, &avail));
        });
        if changed {
            if let Some((v, _)) = options.get(i) {
                self.doc.set(path, *v);
            }
        }
    }

    /// A drop-down whose choices LawyerX can only partly act on (`available`).
    fn combo_some(&mut self, p: &mut PageUi, label: &str, path: &str, options: &[(&str, &str)], available: &[bool]) {
        self.saw(path);
        let cur = self.doc.str(path).to_string();
        let mut i = options.iter().position(|(v, _)| *v == cur).unwrap_or(usize::MAX);
        let texts: Vec<&str> = options.iter().map(|(_, t)| *t).collect();
        let mut changed = false;
        p.row(label, None, |p| changed = p.combo(path, &mut i, &texts, available));
        if changed {
            if let Some((v, _)) = options.get(i) {
                self.doc.set(path, *v);
            }
        }
    }

    /// A text box in a row (or on its own when `label` is empty).
    fn text(&mut self, p: &mut PageUi, label: &str, path: &str) {
        self.saw(path);
        let live = ts::honoured(path);
        let mut v = self.doc.str(path).to_string();
        let mut changed = false;
        p.enabled(live, |p| {
            if label.is_empty() {
                changed = p.text(&mut v);
            } else {
                p.row(label, if live { None } else { Some(NOT_YET) }, |p| changed = p.text(&mut v));
            }
        });
        if changed {
            self.doc.set(path, v);
        }
    }

    /// A list of strings shown as "a, b, c" in a text box (Advanced page lists).
    fn list_text(&mut self, p: &mut PageUi, label: &str, path: &str) {
        self.saw(path);
        let live = ts::honoured(path);
        let mut v = self.doc.get(path).and_then(Value::as_array).map(|a| a.iter().filter_map(Value::as_str).collect::<Vec<_>>().join(", ")).unwrap_or_default();
        let mut changed = false;
        p.enabled(live, |p| {
            p.row(label, if live { None } else { Some(NOT_YET) }, |p| changed = p.text(&mut v));
        });
        if changed {
            let items: Vec<Value> = v.split(',').map(str::trim).filter(|x| !x.is_empty()).map(|x| Value::String(x.to_string())).collect();
            self.doc.set(path, Value::Array(items));
        }
    }
}

// ---- pages (TaskSettingsPageBuilder.Build*Page, in order) ----

/// The menu button's text (the chosen tasks' names, or "None") and icon (the last one's).
fn flags_text(doc: &TaskDoc, path: &str, info: &'static [(&'static str, &'static str, &'static str)]) -> (String, &'static str) {
    let set = doc.flags(path);
    let names: Vec<&str> = info.iter().filter(|(f, _, _)| set.contains(f)).map(|(_, l, _)| *l).collect();
    let icon = info.iter().rev().find(|(f, _, _)| set.contains(f)).map(|(_, _, i)| *i).unwrap_or("");
    (if names.is_empty() { "None".into() } else { names.join(", ") }, icon)
}

fn flag_entries(doc: &TaskDoc, path: &str, info: &[(&str, &str, &'static str)], done: &[&str]) -> Vec<MenuEntry> {
    info.iter()
        .enumerate()
        .map(|(i, (f, l, icon))| {
            let ok = done.contains(f);
            MenuEntry::Item { icon: Some(icon), label: if ok { l.to_string() } else { format!("{l}  (not in LawyerX yet)") }, shortcut: String::new(), checked: Some(doc.has_flag(path, f)), enabled: ok, action: i as u32 }
        })
        .collect()
}

fn task_page(p: &mut PageUi, c: &mut Ctx, w: &mut Workflow, destinations: &[String], pick_folder: &mut bool) {
    p.card("Task", |p| {
        let job = w.job;
        let icon = if job == Job::None { "circle-dashed" } else { job.icon() };
        let mut jobs = Vec::new();
        let chosen = p.row("Task:", None, |p| {
            p.menu_button("task-job", icon, job.name(), 250.0, false, || {
                let mut root = Vec::new();
                for (cat, list) in Job::groups() {
                    let items: Vec<MenuEntry> = list
                        .into_iter()
                        .map(|j| {
                            jobs.push(j);
                            let ok = j.supported() || j == Job::None;
                            MenuEntry::Item { icon: Some(if j == Job::None { "circle-dashed" } else { j.icon() }), label: if ok { j.name().into() } else { format!("{}  (not in LawyerX yet)", j.name()) }, shortcut: String::new(), checked: Some(j == job), enabled: ok, action: (jobs.len() - 1) as u32 }
                        })
                        .collect();
                    if cat.is_empty() {
                        root.extend(items);
                    } else {
                        root.push(MenuEntry::Sub { icon: None, label: cat.into(), entries: items });
                    }
                }
                root
            })
        })
        .flatten();
        if let Some(a) = chosen {
            if let Some(j) = Job::groups().into_iter().flat_map(|(_, l)| l).nth(a as usize) {
                w.job = j;
            }
        }
        p.row("Description:", None, |p| p.text(&mut w.name));
    });
    p.card("After capture tasks", |p| {
        c.check_inv(p, "Override after capture tasks", "UseDefaultAfterCaptureJob", true);
        let own = c.own("UseDefaultAfterCaptureJob");
        let (text, icon) = flags_text(c.doc, "AfterCaptureJob", ts::AFTER_CAPTURE_INFO);
        let doc = c.doc.clone();
        let mut chosen = None;
        p.enabled(own, |p| chosen = p.menu_button("task-after-capture", if icon.is_empty() { "image-upload" } else { icon }, &text, 300.0, true, || flag_entries(&doc, "AfterCaptureJob", ts::AFTER_CAPTURE_INFO, ts::AFTER_CAPTURE_DONE)));
        if let Some((f, _, _)) = chosen.and_then(|a| ts::AFTER_CAPTURE_INFO.get(a as usize)) {
            let on = !c.doc.has_flag("AfterCaptureJob", f);
            c.doc.set_flag("AfterCaptureJob", ts::AFTER_CAPTURE, f, on);
        }
    });
    p.card("After upload tasks", |p| {
        c.check_inv(p, "Override after upload tasks", "UseDefaultAfterUploadJob", true);
        let own = c.own("UseDefaultAfterUploadJob");
        let (text, icon) = flags_text(c.doc, "AfterUploadJob", ts::AFTER_UPLOAD_INFO);
        let doc = c.doc.clone();
        let mut chosen = None;
        p.enabled(own, |p| chosen = p.menu_button("task-after-upload", if icon.is_empty() { "cloud-upload" } else { icon }, &text, 300.0, true, || flag_entries(&doc, "AfterUploadJob", ts::AFTER_UPLOAD_INFO, ts::AFTER_UPLOAD_DONE)));
        if let Some((f, _, _)) = chosen.and_then(|a| ts::AFTER_UPLOAD_INFO.get(a as usize)) {
            let on = !c.doc.has_flag("AfterUploadJob", f);
            c.doc.set_flag("AfterUploadJob", ts::AFTER_UPLOAD, f, on);
        }
    });
    p.card("Destinations", |p| {
        c.check_inv(p, "Override destinations", "UseDefaultDestinations", false);
        p.enabled(false, |p| {
            p.menu_button("task-destinations", "destinations", "Destinations...", 300.0, true, Vec::new);
        });
    });
    p.card("Uploader accounts", |p| {
        if !destinations.is_empty() {
            p.check_soon("Override default custom uploader", c.b("OverrideCustomUploader"));
            let mut i = c.doc.num("CustomUploaderIndex").max(0.0) as usize;
            let names: Vec<&str> = destinations.iter().map(String::as_str).collect();
            let avail = vec![true; names.len()];
            p.enabled(false, |p| {
                p.row("Custom uploader:", Some(NOT_YET), |p| p.combo("task-custom-uploader", &mut i, &names, &avail));
            });
        }
    });
    p.card("Screenshots folder", |p| {
        let v = c.b("OverrideScreenshotsFolder");
        p.check_soon("Override screenshots folder", v);
        let mut folder = c.doc.str("ScreenshotsFolder").to_string();
        p.enabled(false, |p| {
            p.line(|p| {
                p.text(&mut folder);
                if p.button("Browse...") {
                    *pick_folder = true;
                }
            });
        });
    });
}

fn notifications_page(p: &mut PageUi, c: &mut Ctx) {
    let live = c.own("UseDefaultGeneralSettings");
    p.card_enabled(live, "Sounds", |p| {
        c.check(p, "Play sound after capture is made", "GeneralSettings.PlaySoundAfterCapture");
        c.check(p, "Play sound after task is completed", "GeneralSettings.PlaySoundAfterUpload");
        c.check(p, "Play sound after action is completed", "GeneralSettings.PlaySoundAfterAction");
    });
    p.card_enabled(live, "Toast notification", |p| {
        c.check(p, "Show toast notification after task is completed", "GeneralSettings.ShowToastNotificationAfterTaskCompleted");
        let on = c.b("GeneralSettings.ShowToastNotificationAfterTaskCompleted");
        p.enabled(on, |p| {
            c.number(p, "Duration (seconds):", "GeneralSettings.ToastWindowDuration", 0.0, 60.0, 0.1, 1, None);
            c.number(p, "Fade duration (seconds):", "GeneralSettings.ToastWindowFadeDuration", 0.0, 10.0, 0.1, 1, None);
            let places = ["TopLeft", "TopCenter", "TopRight", "MiddleLeft", "MiddleCenter", "MiddleRight", "BottomLeft", "BottomCenter", "BottomRight"];
            let opts: Vec<(&str, &str)> = places.iter().map(|x| (*x, *x)).collect();
            c.combo(p, "Placement:", "GeneralSettings.ToastWindowPlacement", &opts, None);
            c.combo(p, "Monitor:", "GeneralSettings.ToastWindowMonitor", &[("ActiveMonitor", "Active monitor"), ("PrimaryMonitor", "Primary monitor")], None);
            size_part(p, c, "Width:", "GeneralSettings.ToastWindowSize", 0, 100.0);
            size_part(p, c, "Height:", "GeneralSettings.ToastWindowSize", 1, 50.0);
            let clicks = [
                ("CloseNotification", "Close notification"),
                ("AnnotateImage", "Edit image"),
                ("CopyImageToClipboard", "Copy image"),
                ("CopyFile", "Copy file"),
                ("CopyFilePath", "Copy file path"),
                ("CopyUrl", "Copy link"),
                ("OpenFile", "Open file"),
                ("OpenFolder", "Open folder"),
                ("OpenUrl", "Open link"),
                ("Upload", "Upload file"),
                ("PinToScreen", "Pin to screen"),
                ("DeleteFile", "Delete file locally"),
            ];
            c.combo(p, "Left click action:", "GeneralSettings.ToastWindowLeftClickAction", &clicks, None);
            c.combo(p, "Right click action:", "GeneralSettings.ToastWindowRightClickAction", &clicks, None);
            c.combo(p, "Middle click action:", "GeneralSettings.ToastWindowMiddleClickAction", &clicks, None);
            c.number(p, "Notification button size:", "GeneralSettings.ToastWindowButtonSize", 16.0, 128.0, 1.0, 0, None);
            p.row("Notification buttons:", Some(NOT_YET), |p| p.button_soon("Configure..."));
            c.check(p, "Automatically hide on screen capture", "GeneralSettings.ToastWindowAutoHide");
            c.check(p, "Disable toast notifications on fullscreen", "GeneralSettings.DisableNotificationsOnFullscreen");
        });
    });
    p.card_enabled(live, "Custom sounds", |p| {
        for (label, flag, path) in [
            ("Use custom capture sound", "GeneralSettings.UseCustomCaptureSound", "GeneralSettings.CustomCaptureSoundPath"),
            ("Use custom task completed sound", "GeneralSettings.UseCustomTaskCompletedSound", "GeneralSettings.CustomTaskCompletedSoundPath"),
            ("Use custom action completed sound", "GeneralSettings.UseCustomActionCompletedSound", "GeneralSettings.CustomActionCompletedSoundPath"),
            ("Use custom error sound", "GeneralSettings.UseCustomErrorSound", "GeneralSettings.CustomErrorSoundPath"),
        ] {
            c.check(p, label, flag);
            let mut v = c.doc.str(path).to_string();
            p.enabled(false, |p| {
                p.line(|p| {
                    p.text(&mut v);
                    p.button_soon("...");
                });
            });
        }
    });
}

/// One part of a "W, H" size stored as text ("400, 300").
fn size_part(p: &mut PageUi, c: &mut Ctx, label: &str, path: &str, part: usize, min: f64) {
    let text = c.doc.str(path).to_string();
    let mut parts: Vec<f64> = text.split(',').map(|x| x.trim().parse().unwrap_or(0.0)).collect();
    parts.resize(2, 0.0);
    let mut v = parts[part];
    let live = ts::honoured(path);
    let mut changed = false;
    p.enabled(live, |p| {
        p.row(label, if live { None } else { Some(NOT_YET) }, |p| changed = p.number(&mut v, min, 2000.0, 1.0, 0));
    });
    if changed {
        parts[part] = v.round();
        c.doc.set(path, format!("{}, {}", parts[0], parts[1]));
    }
}

fn image_page(p: &mut PageUi, c: &mut Ctx) {
    let live = c.override_card(p, "UseDefaultImageSettings", "Override image settings");
    let format = c.doc.str("ImageSettings.ImageFormat").to_string();
    p.card_enabled(live, "Image quality", |p| {
        // LawyerX writes PNG and JPEG; the other formats are listed, greyed out.
        c.combo_some(p, "Image format:", "ImageSettings.ImageFormat", &[("PNG", "PNG"), ("JPEG", "JPEG"), ("WebP", "WebP"), ("GIF", "GIF"), ("BMP", "BMP")], &[true, true, false, false, false]);
        match format.as_str() {
            "PNG" => {
                c.combo(p, "PNG bit depth:", "ImageSettings.ImagePNGBitDepth", &[("Default", "Default"), ("Automatic", "Automatically detect"), ("Bit32", "32 bit"), ("Bit24", "24 bit")], None);
                let levels: Vec<String> = (0..=9).map(|i| i.to_string()).collect();
                let opts: Vec<(&str, &str)> = levels.iter().map(|x| (x.as_str(), x.as_str())).collect();
                let mut i = c.doc.num("ImageSettings.ImagePNGCompressionLevel").clamp(0.0, 9.0) as usize;
                let texts: Vec<&str> = opts.iter().map(|o| o.1).collect();
                p.enabled(false, |p| {
                    p.row("PNG compression level:", Some("0 = no compression, 1 = fastest, 9 = smallest files. All levels are lossless."), |p| p.combo("png-level", &mut i, &texts, &[true; 10]));
                });
                c.combo(p, "PNG filter:", "ImageSettings.ImagePNGFilter", &[("AllFilters", "Automatic (all filters)"), ("NoFilters", "No filtering"), ("Sub", "Sub (left pixel)"), ("Up", "Up (pixel above)"), ("Avg", "Average (left and above)"), ("Paeth", "Paeth (prediction)")], None);
            }
            "JPEG" => {
                c.number(p, "JPEG quality:", "ImageSettings.ImageJPEGQuality", 0.0, 100.0, 1.0, 0, None);
                c.combo(p, "JPEG chroma subsampling:", "ImageSettings.ImageJPEGSubsampling", &[("Downsample420", "4:2:0 (smaller files)"), ("Downsample422", "4:2:2 (balanced)"), ("Downsample444", "4:4:4 (full color resolution)")], Some("4:4:4 preserves more color detail around text and sharp edges, but usually produces larger files."));
            }
            "GIF" => c.combo(p, "GIF quality:", "ImageSettings.ImageGIFQuality", &[("Default", "Default .NET encoding (Fast encoding but average quality)"), ("Bit8", "Octree quantizer 256 colors (Slow encoding but better quality)"), ("Bit4", "Octree quantizer 16 colors"), ("Grayscale", "Palette quantizer grayscale 256 colors"), ("Adaptive", "Adaptive quantizer 256 colors")], None),
            "BMP" => c.combo(p, "BMP bit depth:", "ImageSettings.ImageBMPBitDepth", &[("Automatic", "Automatically detect"), ("Bit32", "32 bit"), ("Bit24", "24 bit")], None),
            "WebP" => {
                c.check(p, "Lossless", "ImageSettings.ImageWebPLossless");
                if c.b("ImageSettings.ImageWebPLossless") {
                    c.number(p, "WebP compression effort:", "ImageSettings.ImageWebPCompressionEffort", 0.0, 100.0, 1.0, 0, Some("Lower values encode faster. Higher values produce smaller files. All values preserve image quality."));
                } else {
                    c.number(p, "WebP quality:", "ImageSettings.ImageWebPQuality", 0.0, 100.0, 1.0, 0, None);
                }
            }
            _ => {}
        }
        c.combo(p, "If file exists:", "ImageSettings.FileExistAction", &[("Ask", "Ask what to do"), ("Overwrite", "Overwrite file"), ("UniqueName", "Append number to the filename"), ("Cancel", "Do not save")], None);
    });
    if format != "JPEG" {
        p.card_enabled(live, "Automatic JPEG", |p| {
            c.check(p, "Use JPEG if image size is bigger than the specified size", "ImageSettings.ImageAutoUseJPEG");
            let on = c.b("ImageSettings.ImageAutoUseJPEG");
            p.enabled(on, |p| {
                c.number(p, "Size limit (kB):", "ImageSettings.ImageAutoUseJPEGSize", 0.0, 2147483647.0, 1.0, 0, None);
                c.check(p, "Adjust JPEG quality automatically to keep image size near the specified size", "ImageSettings.ImageAutoJPEGQuality");
            });
        });
    }
}

fn effects_page(p: &mut PageUi, c: &mut Ctx) {
    let live = c.own("UseDefaultImageSettings");
    p.card_enabled(live, "Image effects", |p| {
        c.check(p, "Show image effects window after capture", "ImageSettings.ShowImageEffectsWindowAfterCapture");
        c.check(p, "Only apply effects to region capture", "ImageSettings.ImageEffectOnlyRegionCapture");
        c.check(p, "Use random image effect", "ImageSettings.UseRandomImageEffect");
        p.button_soon("Image effects configuration...");
        p.hint("You can enable or disable image effects from After capture tasks \u{2192} Add image effects.");
    });
}

fn thumbnail_page(p: &mut PageUi, c: &mut Ctx) {
    let live = c.own("UseDefaultImageSettings");
    p.card_enabled(live, "Thumbnail", |p| {
        c.number(p, "Width:", "ImageSettings.ThumbnailWidth", 0.0, 10000.0, 1.0, 0, None);
        c.number(p, "Height:", "ImageSettings.ThumbnailHeight", 0.0, 10000.0, 1.0, 0, None);
        c.text(p, "Thumbnail name:", "ImageSettings.ThumbnailName");
        let preview = format!("ImageName{}.jpg", c.doc.str("ImageSettings.ThumbnailName"));
        p.row("Preview:", None, |p| p.label(&preview));
        c.check(p, "Create thumbnail only if image is bigger than thumbnail size", "ImageSettings.ThumbnailCheckSize");
    });
}

fn capture_page(p: &mut PageUi, c: &mut Ctx) {
    let live = c.override_card(p, "UseDefaultCaptureSettings", "Override capture settings");
    p.card_enabled(live, "Screenshots", |p| {
        c.check(p, "Show cursor in screenshots", "CaptureSettings.ShowCursor");
        c.number(p, "Screenshot delay (seconds):", "CaptureSettings.ScreenshotDelay", 0.0, 60.0, 0.1, 1, None);
        c.check(p, "Capture window with transparency", "CaptureSettings.CaptureTransparent");
        let transparent = c.b("CaptureSettings.CaptureTransparent");
        p.enabled(transparent, |p| {
            c.check(p, "Capture window with shadow", "CaptureSettings.CaptureShadow");
            c.number(p, "Shadow offset:", "CaptureSettings.CaptureShadowOffset", 0.0, 1000.0, 1.0, 0, None);
        });
        c.check(p, "Capture client area for window captures", "CaptureSettings.CaptureClientArea");
        c.check(p, "Hide taskbar when it intersects a captured window", "CaptureSettings.CaptureAutoHideTaskbar");
        c.check(p, "Automatically hide desktop icons", "CaptureSettings.CaptureAutoHideDesktopIcons");
        c.check(p, "HDR screenshot color corrector", "CaptureSettings.HDRScreenshotColorCorrection");
    });
    p.card_enabled(live, "Preconfigured region", |p| {
        let rect = c.doc.str("CaptureSettings.CaptureCustomRegion").to_string();
        let mut v: Vec<f64> = rect.split(',').map(|x| x.trim().parse().unwrap_or(0.0)).collect();
        v.resize(4, 0.0);
        p.enabled(false, |p| {
            for (pair, labels) in [(0usize, ["X:", "Y:"]), (2, ["Width:", "Height:"])] {
                p.line(|p| {
                    for k in 0..2 {
                        p.label(labels[k]);
                        let mut x = v[pair + k];
                        p.number(&mut x, -100000.0, 100000.0, 1.0, 0);
                    }
                });
            }
            p.button_soon("Select region...");
        });
    });
    p.card_enabled(live, "Preconfigured window", |p| {
        c.text(p, "Window title:", "CaptureSettings.CaptureCustomWindow");
    });
}

fn region_page(p: &mut PageUi, c: &mut Ctx) {
    let live = c.own("UseDefaultCaptureSettings");
    let r = "CaptureSettings.RegionCaptureOptions.";
    let path = |k: &str| format!("{r}{k}");
    p.card_enabled(live, "Selection", |p| {
        let multi = c.b(&path("MultiRegionMode"));
        p.enabled(!multi, |p| c.check(p, "Quick capture", &path("QuickCapture")));
        c.check(p, "Multi region mode", &path("MultiRegionMode"));
        c.check(p, "Detect window regions", &path("DetectWindows"));
        let detect = c.b(&path("DetectWindows"));
        p.enabled(detect, |p| c.check(p, "Also detect controls inside windows", &path("DetectControls")));
        c.check(p, "Restrict capture and cursor to the active monitor", &path("ActiveMonitorMode"));
        c.number(p, "Background dim strength (%):", &path("BackgroundDimStrength"), 0.0, 100.0, 1.0, 0, None);
        c.check(p, "Dim hovered windows and controls", &path("DimAllExceptSelection"));
        c.check(p, "Compact region capture toolbar", &path("CompactToolbar"));
        c.check(p, "Use custom toolbar button size", &path("UseCustomToolbarButtonSize"));
        let custom = c.b(&path("UseCustomToolbarButtonSize"));
        p.enabled(custom, |p| c.number(p, "Toolbar button size (pixels):", &path("ToolbarButtonSize"), 16.0, 96.0, 1.0, 0, None));
        p.button_soon("Customize toolbar...");
    });
    p.card_enabled(live, "Mouse actions", |p| {
        let actions = [
            ("None", "Do nothing"),
            ("CancelCapture", "Cancel capture"),
            ("RemoveShapeCancelCapture", "Remove shape or cancel capture"),
            ("RemoveShape", "Remove shape"),
            ("SwapToolType", "Swap tool type"),
            ("CaptureFullscreen", "Capture fullscreen"),
            ("CaptureActiveMonitor", "Capture active monitor"),
            ("CaptureLastRegion", "Capture last region"),
            ("CaptureSelectedRegion", "Capture selected region"),
        ];
        c.combo(p, "Right click:", &path("RegionCaptureActionRightClick"), &actions, None);
        c.combo(p, "Middle click:", &path("RegionCaptureActionMiddleClick"), &actions, None);
        c.combo(p, "Mouse 4 click:", &path("RegionCaptureActionX1Click"), &actions, None);
        c.combo(p, "Mouse 5 click:", &path("RegionCaptureActionX2Click"), &actions, None);
        c.combo(p, "Mouse wheel:", &path("MagnifierScrollAction"), &[("Resize", "Resize magnifier"), ("Zoom", "Zoom magnifier")], Some("What scrolling does to the magnifier. Hold Ctrl while scrolling to do the other one."));
    });
    p.card_enabled(live, "Information and magnifier", |p| {
        c.check(p, "Show position and size info", &path("ShowInfo"));
        c.check(p, "Use custom info text", &path("UseCustomInfoText"));
        let custom = c.b(&path("UseCustomInfoText"));
        p.enabled(custom, |p| c.text(p, "", &path("CustomInfoText")));
        c.check(p, "Show magnifier near cursor", &path("ShowMagnifier"));
        let mag = c.b(&path("ShowMagnifier"));
        p.enabled(mag, |p| {
            c.check(p, "Use square magnifier", &path("UseSquareMagnifier"));
            c.number(p, "Magnifier size:", &path("MagnifierSize"), 50.0, 500.0, 1.0, 0, None);
            c.number(p, "Magnifier pixel count:", &path("MagnifierPixelCount"), 3.0, 35.0, 1.0, 0, None);
        });
        c.check(p, "Show center crosshair", &path("ShowCenterCrosshair"));
        c.check(p, "Show screen-wide crosshair", &path("ShowScreenCrosshair"));
    });
}

/// Returns true when "Mouse highlighter options..." was clicked.
fn recorder_page(p: &mut PageUi, c: &mut Ctx) -> bool {
    let live = c.own("UseDefaultCaptureSettings");
    let k = |x: &str| format!("CaptureSettings.{x}");
    let native = c.b(&k("ScreenRecordUseNative"));
    let mut highlighter = false;
    p.card_enabled(live, "Built-in screen recorder", |p| {
        c.check(p, "Use built-in screen recorder", &k("ScreenRecordUseNative"));
        p.enabled(native, |p| {
            c.check(p, "Record system audio", &k("ScreenRecordSystemAudio"));
            c.combo(p, "System audio device:", &k("ScreenRecordSystemAudioDeviceId"), &[("", "Default output device")], None);
            c.check(p, "Record microphone", &k("ScreenRecordMicrophone"));
            c.combo(p, "Microphone:", &k("ScreenRecordMicrophoneDeviceId"), &[("", "Default microphone")], None);
            c.check(p, "Require hardware video encoding", &k("ScreenRecordRequireHardwareEncoder"));
            c.number(p, "Video bitrate (kbps):", &k("ScreenRecordVideoBitrate"), 100.0, 200000.0, 100.0, 0, None);
            c.check(p, "HDR tone mapping", &k("ScreenRecordHDRToneMapping"));
        });
    });
    p.card_enabled(live, "Camera overlay", |p| {
        p.enabled(native, |p| {
            c.check(p, "Show camera overlay", &k("ScreenRecordCamera"));
            let cam = c.b(&k("ScreenRecordCamera"));
            p.enabled(cam, |p| {
                c.combo(p, "Camera:", &k("ScreenRecordCameraDeviceId"), &[("", "First available camera")], None);
                c.combo(p, "Capture resolution:", &k("ScreenRecordCameraResolution"), &[("Size640x480", "640 \u{d7} 480"), ("Size1280x720", "1280 \u{d7} 720"), ("Size1920x1080", "1920 \u{d7} 1080")], None);
                c.number(p, "Camera FPS:", &k("ScreenRecordCameraFPS"), 1.0, 60.0, 1.0, 0, None);
                c.combo(p, "Shape:", &k("ScreenRecordCameraShape"), &[("Rectangle", "Rectangle"), ("Circle", "Circle")], None);
                c.combo(p, "Placement:", &k("ScreenRecordCameraPosition"), &[("TopLeft", "Top left"), ("TopRight", "Top right"), ("BottomLeft", "Bottom left"), ("BottomRight", "Bottom right")], None);
                c.number(p, "Width (% of recording):", &k("ScreenRecordCameraWidthPercent"), 5.0, 50.0, 1.0, 0, None);
                c.number(p, "Margin (pixels):", &k("ScreenRecordCameraMargin"), 0.0, 1000.0, 1.0, 0, None);
            });
        });
    });
    p.card_enabled(live, "Recording", |p| {
        c.check(p, "Show recorder bar before recording", &k("ScreenRecordShowBar"));
        c.number(p, "Screen recording FPS:", &k("ScreenRecordFPS"), 1.0, 120.0, 1.0, 0, None);
        c.number(p, "GIF FPS:", &k("GIFFPS"), 1.0, 30.0, 1.0, 0, None);
        c.check(p, "Show cursor in recording", &k("ScreenRecordShowCursor"));
        c.check(p, "Automatically start mouse highlighter", &k("ScreenRecordMouseHighlighter"));
        if p.button("Mouse highlighter options...") {
            highlighter = true;
        }
        c.check(p, "Show recording timer", &k("ScreenRecordShowTimer"));
        c.check(p, "Show recording toolbar button labels", &k("ScreenRecordShowButtonLabels"));
        c.check(p, "Use start delay", &k("ScreenRecordStartDelayEnabled"));
        let sd = c.b(&k("ScreenRecordStartDelayEnabled"));
        p.enabled(sd, |p| c.number(p, "Start delay (seconds):", &k("ScreenRecordStartDelay"), 0.0, 3600.0, 0.1, 1, None));
        c.check(p, "Use fixed duration", &k("ScreenRecordFixedDuration"));
        let fd = c.b(&k("ScreenRecordFixedDuration"));
        p.enabled(fd, |p| c.number(p, "Duration (seconds):", &k("ScreenRecordDuration"), 0.0, 86400.0, 0.1, 1, None));
    });
    p.card_enabled(live, "Encoding and capture", |p| {
        p.enabled(!native, |p| c.check(p, "Record losslessly first, then apply encoding options", &k("ScreenRecordTwoPassEncoding")));
        c.check(p, "Ask for confirmation when aborting", &k("ScreenRecordAskConfirmationOnAbort"));
        p.button_soon("Screen recording options...");
    });
    highlighter
}

fn ocr_page(p: &mut PageUi, c: &mut Ctx) {
    let live = c.own("UseDefaultCaptureSettings");
    p.card_enabled(live, "Optical character recognition", |p| {
        c.check(p, "Process OCR silently", "CaptureSettings.OCROptions.Silent");
        let silent = c.b("CaptureSettings.OCROptions.Silent");
        p.enabled(!silent, |p| c.check(p, "Automatically copy results to clipboard", "CaptureSettings.OCROptions.AutoCopy"));
        c.check(p, "Close OCR window after opening service link", "CaptureSettings.OCROptions.CloseWindowAfterOpeningServiceLink");
    });
}

fn naming_page(p: &mut PageUi, c: &mut Ctx) {
    let live = c.own("UseDefaultUploadSettings");
    p.card_enabled(live, "Name patterns", |p| {
        c.text(p, "Capture or clipboard upload:", "UploadSettings.NameFormatPattern");
        let preview = crate::pipeline::name_from_pattern(c.doc.str("UploadSettings.NameFormatPattern"), chrono::Local::now(), "", "", "png");
        p.row("Preview:", None, |p| p.label(&preview));
        c.text(p, "Window capture:", "UploadSettings.NameFormatPatternActiveWindow");
        let preview = crate::pipeline::name_from_pattern(c.doc.str("UploadSettings.NameFormatPatternActiveWindow"), chrono::Local::now(), "LawyerX - Task settings", "LawyerX", "png");
        p.row("Preview:", None, |p| p.label(&preview));
        c.check(p, "Use name pattern for file uploads", "UploadSettings.FileUploadUseNamePattern");
        c.check(p, "Replace URL-problematic characters with underscores", "UploadSettings.FileUploadReplaceProblematicCharacters");
        let mut n = 0.0;
        p.enabled(false, |p| {
            p.row("Auto increment number:", Some(NOT_YET), |p| p.number(&mut n, 0.0, 2147483647.0, 1.0, 0));
        });
    });
    p.card_enabled(live, "Time zone", |p| {
        c.check(p, "Use custom time zone", "UploadSettings.UseCustomTimeZone");
        let name = c.doc.get("UploadSettings.CustomTimeZone").and_then(|z| z.get("DisplayName")).and_then(Value::as_str).unwrap_or("(UTC) Coordinated Universal Time").to_string();
        let mut i = 0;
        p.enabled(false, |p| {
            p.row("Time zone:", Some(NOT_YET), |p| p.combo("time-zone", &mut i, &[name.as_str()], &[true]));
        });
    });
    p.card_enabled(live, "URL replacement", |p| {
        c.check(p, "Replace result URL using a regular expression", "UploadSettings.URLRegexReplace");
        let on = c.b("UploadSettings.URLRegexReplace");
        p.enabled(on, |p| {
            c.text(p, "Pattern:", "UploadSettings.URLRegexReplacePattern");
            c.text(p, "Replacement:", "UploadSettings.URLRegexReplaceReplacement");
        });
    });
}

fn clipboard_page(p: &mut PageUi, c: &mut Ctx) {
    let live = c.own("UseDefaultUploadSettings");
    p.card_enabled(live, "Clipboard content", |p| {
        c.check(p, "If clipboard contains a file URL, download and upload it", "UploadSettings.ClipboardUploadURLContents");
        c.check(p, "If clipboard contains a URL, use URL shortener", "UploadSettings.ClipboardUploadShortenURL");
        c.check(p, "If clipboard contains a URL, share it using URL sharing service", "UploadSettings.ClipboardUploadShareURL");
        c.check(p, "If clipboard contains a folder path, index and upload it", "UploadSettings.ClipboardUploadAutoIndexFolder");
    });
}

/// A read-only list box (ListBox.settings-list) of `rows`.
fn list_box(p: &mut PageUi, rows: &[String], min_h: f32) {
    let words: Vec<&str> = rows.iter().map(String::as_str).collect();
    p.custom(&words, |ui, sx, enabled| {
        let (r, _) = ui.allocate_exact_size(egui::vec2(ui.available_width(), min_h), egui::Sense::hover());
        ui.painter().rect_filled(r, 0.0, sx.bg_main);
        ui.painter().rect_stroke(r, 0.0, egui::Stroke::new(1.0, sx.border), egui::StrokeKind::Inside);
        let font = crate::settingsui::label_font();
        let ink = if enabled { sx.text } else { sx.text.gamma_multiply(0.45) };
        for (i, t) in rows.iter().enumerate() {
            let y = r.min.y + 6.0 + i as f32 * 26.0;
            if y + 26.0 > r.max.y {
                break;
            }
            ui.painter().text(egui::pos2(r.min.x + 8.0, y + 13.0), egui::Align2::LEFT_CENTER, t, font.clone(), ink);
        }
    });
}

fn filters_page(p: &mut PageUi, c: &mut Ctx) {
    let live = c.own("UseDefaultUploadSettings");
    let rows: Vec<String> = c
        .doc
        .get("UploadSettings.UploaderFilters")
        .and_then(Value::as_array)
        .map(|a| a.iter().map(|f| format!("{} \u{2014} {}", f.get("Uploader").and_then(Value::as_str).unwrap_or(""), f.get("Extensions").and_then(Value::as_array).map(|e| e.iter().filter_map(Value::as_str).collect::<Vec<_>>().join(", ")).unwrap_or_default())).collect())
        .unwrap_or_default();
    p.card_enabled(live, "Filters", |p| {
        p.enabled(false, |p| {
            list_box(p, &rows, 180.0);
            let mut i = 0;
            p.row("Uploader:", Some(NOT_YET), |p| p.combo("filter-uploader", &mut i, &["Imgur"], &[true]));
            let mut ext = String::new();
            p.row("Extensions:", Some(NOT_YET), |p| p.text(&mut ext));
        });
        p.hint("Separate extensions with commas, for example: png, jpg, jpeg");
        p.line(|p| {
            p.button_soon("Add");
            p.button_soon("Update");
            p.button_soon("Remove");
        });
    });
}

fn tools_page(p: &mut PageUi, c: &mut Ctx) {
    let live = c.override_card(p, "UseDefaultToolsSettings", "Override tools settings");
    let k = |x: &str| format!("ToolsSettings.ScreenColorPickerOptions.{x}");
    p.card_enabled(live, "Screen color picker", |p| {
        c.text(p, "Format:", &k("Format"));
        c.text(p, "Format (Ctrl + click):", &k("FormatCtrl"));
        c.text(p, "Info text:", &k("InfoText"));
        c.check(p, "Show magnifier", &k("ShowMagnifier"));
    });
}

fn image_editor_page(p: &mut PageUi, c: &mut Ctx) {
    let live = c.own("UseDefaultToolsSettings");
    let k = |x: &str| format!("ToolsSettings.ImageEditorOptions.{x}");
    p.card_enabled(live, "General", |p| {
        for (label, key) in [
            ("Remember window state", "RememberWindowState"),
            ("Size window to fit image", "AutoSizeWindow"),
            ("Show exit confirmation", "ShowExitConfirmation"),
            ("Zoom to fit on open", "ZoomToFitOnOpen"),
            ("Quick crop", "QuickCrop"),
            ("Right-click deletes the shape under the cursor", "RightClickDeletesShape"),
            ("Auto close editor on task", "AutoCloseEditorOnTask"),
            ("Auto copy image to clipboard", "AutoCopyImageToClipboard"),
            ("Show insert image dialog", "ShowInsertImageDialog"),
            ("Auto-expand canvas when text or shapes go beyond the edge", "AutoExpandCanvas"),
        ] {
            c.check(p, label, &k(key));
        }
        let hex = c.doc.str(&k("CanvasFillColorHex")).to_string();
        p.enabled(false, |p| {
            p.row("Fill color for added canvas area:", Some(NOT_YET), |p| p.label(if hex.is_empty() { "#00000000" } else { &hex }));
        });
        c.check(p, "Show notifications", &k("ShowNotifications"));
        c.check(p, "Compact image editor toolbar", &k("CompactToolbar"));
        p.button_soon("Customize toolbar...");
    });
}

fn highlighter_page(p: &mut PageUi, c: &mut Ctx) {
    let live = c.own("UseDefaultToolsSettings");
    let k = |x: &str| format!("ToolsSettings.MouseHighlighterOptions.{x}");
    let ripple = c.doc.str(&k("Mode")) != "Circle";
    p.card_enabled(live, "Mouse highlighter", |p| {
        c.combo(p, "Highlight mode:", &k("Mode"), &[("Circle", "Circle highlight"), ("Ripple", "Ripple")], None);
        for (label, flag, cross) in [
            ("Primary button color:", "HighlightPrimaryClicks", ("Show crosshairs on primary button release", "ShowPrimaryReleaseCrosshairs")),
            ("Secondary button color:", "HighlightSecondaryClicks", ("Show crosshairs on secondary button release", "ShowSecondaryReleaseCrosshairs")),
            ("Middle button color:", "HighlightMiddleClicks", ("Show crosshairs on middle button release", "ShowMiddleReleaseCrosshairs")),
        ] {
            c.check(p, label, &k(flag));
            if ripple {
                let on = c.b(&k(flag));
                p.enabled(on, |p| c.check(p, cross.0, &k(cross.1)));
            }
        }
        if ripple {
            c.number(p, "Ripple size (px):", &k("RippleSize"), 10.0, 300.0, 1.0, 0, None);
            c.number(p, "Ripple intensity:", &k("RippleIntensity"), 0.15, 1.35, 0.05, 2, None);
            c.number(p, "Ripple duration (ms):", &k("RippleDuration"), 60.0, 2000.0, 10.0, 0, None);
            c.check(p, "Follow cursor while a button is held", &k("FollowCursorWhileHeld"));
        } else {
            p.enabled(false, |p| {
                p.row("Always highlight color:", Some(NOT_YET), |p| p.label("Transparent"));
            });
            p.hint("Use a transparent color to disable the persistent highlight.");
            c.number(p, "Radius (px):", &k("Radius"), 5.0, 500.0, 1.0, 0, None);
            c.number(p, "Fade delay (ms):", &k("FadeDelay"), 0.0, 10000.0, 10.0, 0, None);
            c.number(p, "Fade duration (ms):", &k("FadeDuration"), 0.0, 10000.0, 10.0, 0, None);
        }
        c.check(p, "Automatically activate when ShareX starts", &k("AutoActivate"));
    });
}

fn actions_page(p: &mut PageUi, c: &mut Ctx) {
    let live = c.override_card(p, "UseDefaultActions", "Override actions");
    let rows: Vec<String> = c
        .doc
        .get("ExternalPrograms")
        .and_then(Value::as_array)
        .map(|a| a.iter().map(|x| format!("{}  \u{2014} {}", x.get("Name").and_then(Value::as_str).unwrap_or(""), x.get("Path").and_then(Value::as_str).unwrap_or(""))).collect())
        .unwrap_or_default();
    p.card_enabled(live, "Actions", |p| {
        p.enabled(false, |p| list_box(p, &rows, 230.0));
        p.line(|p| {
            p.button_soon("Add...");
            p.button_soon("Edit...");
            p.button_soon("Duplicate");
            p.button_soon("Remove");
        });
        p.hint("You can enable or disable actions from After capture tasks \u{2192} Perform actions.");
    });
}

fn watch_page(p: &mut PageUi, c: &mut Ctx) {
    let rows: Vec<String> = c
        .doc
        .get("WatchFolderList")
        .and_then(Value::as_array)
        .map(|a| {
            a.iter()
                .map(|f| format!("{} \u{2014} {} \u{2014} Include subfolders: {}", f.get("FolderPath").and_then(Value::as_str).unwrap_or(""), f.get("Filter").and_then(Value::as_str).unwrap_or(""), if f.get("IncludeSubdirectories").and_then(Value::as_bool).unwrap_or(false) { "Yes" } else { "No" }))
                .collect()
        })
        .unwrap_or_default();
    p.card("Watch folders", |p| {
        c.check(p, "Watch folders and upload newly created files", "WatchFolderEnabled");
        p.enabled(false, |p| list_box(p, &rows, 230.0));
        p.line(|p| {
            p.button_soon("Add...");
            p.button_soon("Edit...");
            p.button_soon("Remove");
        });
    });
}

fn advanced_page(p: &mut PageUi, c: &mut Ctx) {
    let live = c.override_card(p, "UseDefaultAdvancedSettings", "Override advanced settings");
    let k = |x: &str| format!("AdvancedSettings.{x}");
    p.card_enabled(live, "General", |p| {
        c.check(p, "Process images during file upload", &k("ProcessImagesDuringFileUpload"));
        c.check(p, "Process images during clipboard upload", &k("ProcessImagesDuringClipboardUpload"));
        c.check(p, "Process images during extension upload", &k("ProcessImagesDuringExtensionUpload"));
        c.check(p, "Use after capture tasks during file upload", &k("UseAfterCaptureTasksDuringFileUpload"));
        c.check(p, "Save text tasks as files", &k("TextTaskSaveAsFile"));
        c.check(p, "Automatically clear clipboard", &k("AutoClearClipboard"));
    });
    p.card_enabled(live, "Capture", |p| {
        c.check(p, "Disable region capture annotations", &k("RegionCaptureDisableAnnotation"));
    });
    p.card_enabled(live, "Upload", |p| {
        c.list_text(p, "Image extensions:", &k("ImageExtensions"));
        c.list_text(p, "Text extensions:", &k("TextExtensions"));
        c.check(p, "Copy URL before upload", &k("EarlyCopyURL"));
    });
    p.card_enabled(live, "Upload text", |p| {
        c.text(p, "Text file extension:", &k("TextFileExtension"));
        c.text(p, "Text format:", &k("TextFormat"));
        c.text(p, "Custom text:", &k("TextCustom"));
        c.check(p, "HTML encode custom text input", &k("TextCustomEncodeInput"));
    });
    p.card_enabled(live, "After upload", |p| {
        c.check(p, "Force HTTPS for result URLs", &k("ResultForceHTTPS"));
        c.text(p, "Clipboard content format:", &k("ClipboardContentFormat"));
        c.text(p, "Notification content format:", &k("BalloonTipContentFormat"));
        c.text(p, "Open URL format:", &k("OpenURLFormat"));
        c.number(p, "Automatic URL shortening length:", &k("AutoShortenURLLength"), -2147483648.0, 2147483647.0, 1.0, 0, None);
        c.check(p, "Automatically close after-upload window", &k("AutoCloseAfterUploadForm"));
    });
    p.card_enabled(live, "Name pattern", |p| {
        c.number(p, "Maximum name pattern length:", &k("NamePatternMaxLength"), -2147483648.0, 2147483647.0, 1.0, 0, None);
        c.number(p, "Maximum name pattern title length:", &k("NamePatternMaxTitleLength"), -2147483648.0, 2147483647.0, 1.0, 0, None);
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Every field a page binds exists in ShareX's default task settings (a typo would
    /// silently read a default). Runs every page, for a hotkey and for the defaults.
    #[test]
    fn every_bound_field_is_a_sharex_field() {
        let defaults = crate::tasksettings::sharex_defaults();
        let sx = Sx::of(true);
        let mut total = 0;
        for row in [true, false] {
            for item in nav(row).iter().flat_map(|i| std::iter::once(i).chain(i.children.iter())) {
                let mut doc = TaskDoc::sharex();
                let mut c = Ctx { doc: &mut doc, row, seen: Vec::new() };
                let mut p = PageUi::collect(&sx);
                let mut w = Workflow::default();
                let mut f = false;
                match item.id {
                    "task" => task_page(&mut p, &mut c, &mut w, &["x".into()], &mut f),
                    "general" => {
                        c.override_card(&mut p, "UseDefaultGeneralSettings", "Override general settings");
                    }
                    "general-notifications" => notifications_page(&mut p, &mut c),
                    "image" => image_page(&mut p, &mut c),
                    "image-effects" => effects_page(&mut p, &mut c),
                    "image-thumbnail" => thumbnail_page(&mut p, &mut c),
                    "capture" => capture_page(&mut p, &mut c),
                    "capture-region" => region_page(&mut p, &mut c),
                    "capture-screen-recorder" => {
                        recorder_page(&mut p, &mut c);
                    }
                    "capture-ocr" => ocr_page(&mut p, &mut c),
                    "upload" => {
                        c.override_card(&mut p, "UseDefaultUploadSettings", "Override upload settings");
                    }
                    "upload-file-naming" => naming_page(&mut p, &mut c),
                    "upload-clipboard" => clipboard_page(&mut p, &mut c),
                    "upload-filters" => filters_page(&mut p, &mut c),
                    "tools" => tools_page(&mut p, &mut c),
                    "tools-image-editor" => image_editor_page(&mut p, &mut c),
                    "tools-mouse-highlighter" => highlighter_page(&mut p, &mut c),
                    "actions" => actions_page(&mut p, &mut c),
                    "watch-folders" => watch_page(&mut p, &mut c),
                    "advanced" => advanced_page(&mut p, &mut c),
                    other => panic!("page {other} is not built"),
                }
                for path in &c.seen {
                    assert!(path.split('.').try_fold(defaults, |v, k| v.get(k)).is_some(), "page {}: {path} is not in sharex-task-defaults.json", item.id);
                }
                total += c.seen.len();
            }
        }
        assert!(total > 150, "only {total} bound fields seen");
    }

    /// The format page shows the other format panels too (each is reached by the combo).
    #[test]
    fn every_image_format_panel_binds_sharex_fields() {
        let sx = Sx::of(true);
        for f in ["PNG", "JPEG", "WebP", "GIF", "BMP"] {
            let mut doc = TaskDoc::sharex();
            doc.set("ImageSettings.ImageFormat", f);
            for lossless in [true, false] {
                doc.set("ImageSettings.ImageWebPLossless", lossless);
                let mut d2 = doc.clone();
                let mut c = Ctx { doc: &mut d2, row: false, seen: Vec::new() };
                let mut p = PageUi::collect(&sx);
                image_page(&mut p, &mut c);
                for path in &c.seen {
                    assert!(c.doc.0.pointer(&format!("/{}", path.replace('.', "/"))).is_some(), "{f}: {path}");
                }
            }
        }
    }
}
