//! Every command the menus can run, and the ShareX menu structure built from them.
//!
//! The same menu definitions feed the main window's left menu, the tray menu and the
//! task right-click menu, so they never disagree. Labels follow ShareX's wording.

use crate::app::Action;
use crate::menus::Entry;
use crate::settings::Settings;
use lx_platform::{MonitorInfo, WindowInfo};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Dialog {
    HotkeySettings,
    ApplicationSettings,
    TaskSettings,
    CustomUploaders,
    History,
    ImageHistory,
    About,
    /// Bring hotkeys, settings, uploaders and history over from ShareX.
    ImportShareX,
}

/// A flag in "After capture tasks" or "After upload tasks".
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TaskFlag {
    OpenInEditor,
    CopyImage,
    PinToScreen,
    SaveImage,
    CopyFile,
    CopyFilePath,
    ShowFileInExplorer,
    RecognizeText,
    UploadImage,
    Beautify,
    CopyUrl,
    OpenUrl,
    /// Capture > Show cursor.
    ShowCursor,
}

#[derive(Clone, Debug, PartialEq)]
pub enum Cmd {
    Capture(Action),
    CaptureMonitor(usize),
    CaptureWindow(u64),
    SetDelay(u32),
    /// Region capture whose result is pinned / read as text / used for its colour.
    PinRegion,
    OcrRegion,
    QrScan,
    /// A QR code of the clipboard's text, pinned to the screen.
    QrFromClipboard,
    ScreenColorPicker,
    /// Measure on screen.
    Ruler,
    ScrollingCapture,
    ToggleAutoCapture,
    UploadFile,
    UploadClipboard,
    OpenImageEditor,
    PinFile,
    Workflow(usize),
    Toggle(TaskFlag),
    SetDestination(Option<String>),
    Dialog(Dialog),
    ScreenshotsFolder,
    DebugLog,
    ToggleHotkeys,
    OpenMain,
    Exit,
}

/// Builds menus: entries refer to commands by index into `cmds`.
#[derive(Default)]
pub struct Builder {
    pub cmds: Vec<Cmd>,
}

impl Builder {
    fn id(&mut self, c: Cmd) -> u32 {
        self.cmds.push(c);
        (self.cmds.len() - 1) as u32
    }

    pub fn item(&mut self, icon: &'static str, label: &str, c: Cmd) -> Entry {
        let id = self.id(c);
        Entry::item(icon, label, id)
    }

    fn check(&mut self, label: &str, on: bool, c: Cmd) -> Entry {
        let id = self.id(c);
        Entry::check(label, on, id)
    }

    pub fn get(&self, action: u32) -> Option<Cmd> {
        self.cmds.get(action as usize).cloned()
    }

    /// A ShareX entry LawyerX does not have yet: shown in its place, greyed out.
    fn soon(icon: &'static str, label: &str) -> Entry {
        Entry::item(icon, label, u32::MAX).enabled(false)
    }

    /// Capture (MainMenuBuilder.BuildCaptureMenu).
    pub fn capture(&mut self, s: &Settings, monitors: &[MonitorInfo], windows: &[WindowInfo]) -> Vec<Entry> {
        let mut window_items: Vec<Entry> = windows
            .iter()
            .filter(|w| !w.title.trim().is_empty())
            .map(|w| {
                // ShareX truncates titles to 50 characters with "...".
                let title = if w.title.chars().count() > 50 { format!("{}...", w.title.chars().take(47).collect::<String>()) } else { w.title.clone() };
                self.item("window", &title, Cmd::CaptureWindow(w.id))
            })
            .collect();
        if window_items.is_empty() {
            window_items.push(Entry::item("window", "No windows found", u32::MAX).enabled(false));
        }
        let monitor_items: Vec<Entry> = monitors.iter().enumerate().map(|(i, m)| self.item("monitor", &format!("{}. {}x{}", i + 1, m.rect.w, m.rect.h), Cmd::CaptureMonitor(i))).collect();
        let delay = s.capture_delay_s;
        let mut delays: Vec<Entry> = (0..=5u32)
            .map(|d| {
                let id = self.id(Cmd::SetDelay(d));
                Entry::Item { icon: Some(if d == 0 { "timer-off" } else { "timer" }), label: format!("Screenshot delay: {d}s"), shortcut: String::new(), checked: Some(delay == d), enabled: true, action: id }
            })
            .collect();
        delays.push(Entry::Sep);
        delays.push(Self::soon("timer", "Just once"));
        let show_cursor = {
            let id = self.id(Cmd::Toggle(TaskFlag::ShowCursor));
            Entry::Item { icon: Some("pointer"), label: "Show cursor".into(), shortcut: String::new(), checked: Some(s.show_cursor), enabled: true, action: id }
        };
        vec![
            self.item("fullscreen", "Fullscreen", Cmd::Capture(Action::Fullscreen)),
            Entry::sub("window", "Window", window_items),
            Entry::sub("monitor", "Monitor", monitor_items),
            self.item("region", "Region...", Cmd::Capture(Action::Region)),
            Self::soon("region-transparent", "Region (Transparent)..."),
            self.item("last-region", "Last region", Cmd::Capture(Action::LastRegion)),
            self.item("screen-recording", "Screen recording...", Cmd::Capture(Action::Record)),
            self.item("film", "Screen recording (GIF)...", Cmd::Capture(Action::RecordGif)),
            self.item("scrolling-capture", "Scrolling capture...", Cmd::ScrollingCapture),
            self.item("auto-capture", "Auto capture...", Cmd::ToggleAutoCapture),
            Entry::Sep,
            show_cursor,
            Entry::sub("timer", format!("Screenshot delay: {delay}s"), delays),
        ]
    }

    /// Upload (MainMenuBuilder.BuildUploadMenu).
    pub fn upload(&mut self) -> Vec<Entry> {
        vec![
            self.item("file-upload", "Upload file...", Cmd::UploadFile),
            Self::soon("folder-upload", "Upload folder..."),
            self.item("upload-clipboard", "Upload clipboard...", Cmd::UploadClipboard),
            Self::soon("file-text", "Upload text..."),
            Self::soon("link", "Upload URL..."),
            Self::soon("drag-drop-upload", "Drag and drop upload..."),
            Self::soon("short-link", "Shorten URL..."),
        ]
    }

    /// Workflows (MainMenuBuilder.BuildWorkflowsMenu): each with its hotkey after four spaces.
    pub fn workflows(&mut self, s: &Settings) -> Vec<Entry> {
        let mut v: Vec<Entry> = s
            .workflows
            .iter()
            .enumerate()
            .map(|(i, w)| {
                let id = self.id(Cmd::Workflow(i));
                let keys = crate::widgets::pretty_keys(&w.hotkey).join(" + ");
                let title = if keys.is_empty() { w.name.clone() } else { format!("{}    {keys}", w.name) };
                Entry::item(workflow_icon(w.capture), title, id)
            })
            .collect();
        if !v.is_empty() {
            v.push(Entry::Sep);
        }
        v.push(self.item("keyboard", "Add workflows from Hotkey settings...", Cmd::Dialog(Dialog::HotkeySettings)));
        v
    }

    /// Tools (MainMenuBuilder.BuildToolCategories): five categories, each in ShareX's order.
    pub fn tool_categories(&mut self) -> Vec<(&'static str, Vec<Entry>)> {
        vec![
            ("Screen & color", vec![
                Self::soon("palette", "Color picker..."),
                self.item("measure", "Measure...", Cmd::Ruler),
                Self::soon("mouse-highlighter", "Mouse highlighter..."),
                self.item("pin", "Pin to screen...", Cmd::PinRegion),
                Self::soon("ruler", "Ruler..."),
                self.item("screen-color-picker", "Screen color picker...", Cmd::ScreenColorPicker),
            ]),
            ("Images", vec![
                Self::soon("background-remover", "Background remover..."),
                Self::soon("icon-converter", "Icon converter..."),
                Self::soon("image-beautifier", "Image beautifier..."),
                Self::soon("combine", "Image combiner..."),
                Self::soon("image-comparer", "Image comparer..."),
                Self::soon("image-converter", "Image converter..."),
                self.item("image-editor", "Image editor...", Cmd::OpenImageEditor),
                Self::soon("magic-wand", "Image effects..."),
                Self::soon("resize", "Image resizer..."),
                Self::soon("split", "Image splitter..."),
                Self::soon("image-thumbnailer", "Image thumbnailer..."),
                Self::soon("layers", "Photo editor..."),
                Self::soon("pixel-editor", "Pixel editor..."),
                Self::soon("eye", "Image viewer..."),
                Self::soon("stamp", "Image watermark..."),
            ]),
            ("Video", vec![
                Self::soon("animated-gif-maker", "Animated GIF maker..."),
                Self::soon("scissors-frame", "Animated GIF trimmer..."),
                Self::soon("video-converter", "Video converter..."),
                Self::soon("circle-play", "Video player..."),
                Self::soon("clapperboard", "Video thumbnailer..."),
                Self::soon("scissors", "Video trimmer..."),
            ]),
            ("Data & text", vec![
                Self::soon("robot", "Analyze image..."),
                Self::soon("hash", "Hash checker..."),
                Self::soon("folder-tree", "Index folder..."),
                Self::soon("tag", "Metadata..."),
                self.item("text-recognition", "OCR...", Cmd::OcrRegion),
                self.item("qr-code", "QR code...", Cmd::QrScan),
                Self::soon("remote-storage-browser", "Remote storage browser..."),
            ]),
            ("System", vec![
                Self::soon("borderless-window", "Borderless window..."),
                Self::soon("clipboard-viewer", "Clipboard viewer..."),
                Self::soon("inspect-window", "Inspect window..."),
                Self::soon("monitor-test", "Monitor test..."),
                Self::soon("activity", "Network monitor..."),
            ]),
        ]
    }

    /// Tools as one menu, its categories divided by separators (MainMenuBuilder.BuildToolsMenu).
    pub fn tools(&mut self, _s: &Settings) -> Vec<Entry> {
        let mut out = Vec::new();
        for (_, entries) in self.tool_categories() {
            if !out.is_empty() {
                out.push(Entry::Sep);
            }
            out.extend(entries);
        }
        out
    }

    /// After capture tasks (AfterCaptureTasks, in ShareX's order and words).
    pub fn after_capture(&mut self, s: &Settings) -> Vec<Entry> {
        let t = s.tasks_for(None);
        let mut check = |icon: &'static str, label: &str, on: bool, flag: Option<TaskFlag>| match flag {
            Some(f) => {
                let id = self.id(Cmd::Toggle(f));
                Entry::Item { icon: Some(icon), label: label.into(), shortcut: String::new(), checked: Some(on), enabled: true, action: id }
            }
            None => Entry::Item { icon: Some(icon), label: label.into(), shortcut: String::new(), checked: Some(false), enabled: false, action: u32::MAX },
        };
        vec![
            check("menu", "Show quick task menu", false, None),
            check("window", "Show \"After capture\" window", false, None),
            check("image-beautifier", "Beautify image", t.beautify, Some(TaskFlag::Beautify)),
            check("magic-wand", "Add image effects", false, None),
            check("image-editor", "Open in image editor", t.open_editor, Some(TaskFlag::OpenInEditor)),
            check("layers", "Open in photo editor", false, None),
            check("clipboard-image", "Copy image to clipboard", t.copy_image, Some(TaskFlag::CopyImage)),
            check("pin", "Pin to screen", t.pin, Some(TaskFlag::PinToScreen)),
            check("printer", "Print image", false, None),
            check("save", "Save image to file", t.save, Some(TaskFlag::SaveImage)),
            check("save-as", "Save image to file as...", false, None),
            check("image-download", "Save thumbnail image to file", false, None),
            check("terminal", "Perform actions", false, None),
            check("clipboard-copy", "Copy file to clipboard", t.copy_file, Some(TaskFlag::CopyFile)),
            check("clipboard-list", "Copy file path to clipboard", t.copy_path, Some(TaskFlag::CopyFilePath)),
            check("folder-bookmark", "Copy folder path to clipboard", false, None),
            check("folder-open", "Show file in explorer", t.show_in_folder, Some(TaskFlag::ShowFileInExplorer)),
            check("robot", "Analyze image", false, None),
            check("qr-code", "Scan QR code", false, None),
            check("text-recognition", "Recognize text (OCR)", t.copy_text, Some(TaskFlag::RecognizeText)),
            check("window", "Show \"Before upload\" window", false, None),
            check("cloud-upload", "Upload image to host", t.upload.is_some(), Some(TaskFlag::UploadImage)),
            check("trash", "Delete file locally", false, None),
        ]
    }

    /// After upload tasks (AfterUploadTasks).
    pub fn after_upload(&mut self, s: &Settings) -> Vec<Entry> {
        let mut check = |icon: &'static str, label: &str, on: bool, flag: Option<TaskFlag>| match flag {
            Some(f) => {
                let id = self.id(Cmd::Toggle(f));
                Entry::Item { icon: Some(icon), label: label.into(), shortcut: String::new(), checked: Some(on), enabled: true, action: id }
            }
            None => Entry::Item { icon: Some(icon), label: label.into(), shortcut: String::new(), checked: Some(false), enabled: false, action: u32::MAX },
        };
        vec![
            check("window", "Show \"After upload\" window", false, None),
            check("short-link", "Shorten URL", false, None),
            check("share", "Share URL", false, None),
            check("clipboard-link", "Copy URL to clipboard", s.copy_link, Some(TaskFlag::CopyUrl)),
            check("external-link", "Open URL", s.open_link, Some(TaskFlag::OpenUrl)),
            check("qr-code", "Show QR code window", false, None),
        ]
    }

    /// Destinations (MainMenuBuilder.BuildDestinationsMenu): the image uploader is the custom
    /// uploader chosen (LawyerX has custom uploaders only, so far).
    pub fn destinations(&mut self, s: &Settings) -> Vec<Entry> {
        let current = s.upload_to.clone().unwrap_or_else(|| "None".into());
        let mut uploaders = vec![self.check("None", s.upload_to.is_none(), Cmd::SetDestination(None))];
        for d in &s.destinations {
            uploaders.push(self.check(&d.name, s.upload_to.as_deref() == Some(d.name.as_str()), Cmd::SetDestination(Some(d.name.clone()))));
        }
        vec![
            Entry::sub("image", format!("Image uploader: {current}"), uploaders),
            Self::soon("file-text", "Text uploader"),
            Self::soon("file-upload", "File uploader"),
            Self::soon("short-link", "URL shortener"),
            Self::soon("share", "URL sharing service"),
        ]
    }

    /// Debug (MainMenuBuilder.BuildDebugMenu).
    pub fn debug(&mut self) -> Vec<Entry> {
        vec![
            self.item("file-text", "Show debug log...", Cmd::DebugLog),
            Self::soon("monitor", "Display diagnostics..."),
            Self::soon("image-upload", "Test image upload"),
            Self::soon("file-upload", "Test text upload"),
            Self::soon("upload", "Test file upload"),
            Self::soon("short-link", "Test URL shortener"),
            Self::soon("share", "Test URL sharing"),
        ]
    }

    /// The tray menu (MainMenuBuilder.BuildTrayMenu).
    pub fn tray(&mut self, s: &Settings, monitors: &[MonitorInfo], windows: &[WindowInfo], hotkeys_on: bool) -> Vec<Entry> {
        let capture = self.capture(s, monitors, windows);
        let upload = self.upload();
        let workflows = self.workflows(s);
        let tools = self.tools(s);
        let after_capture = self.after_capture(s);
        let after_upload = self.after_upload(s);
        let destinations = self.destinations(s);
        vec![
            Entry::sub("camera", "Capture", capture),
            Entry::sub("upload", "Upload", upload),
            Entry::sub("workflows", "Workflows", workflows),
            Entry::sub("wrench", "Tools", tools),
            Entry::Sep,
            Entry::sub("after-capture-tasks", "After capture tasks", after_capture),
            Entry::sub("after-upload-tasks", "After upload tasks", after_upload),
            Entry::sub("destinations", "Destinations", destinations),
            Entry::Sep,
            self.item("settings", "Application settings...", Cmd::Dialog(Dialog::ApplicationSettings)),
            self.item("sliders", "Task settings...", Cmd::Dialog(Dialog::TaskSettings)),
            self.item("keyboard", "Hotkey settings...", Cmd::Dialog(Dialog::HotkeySettings)),
            self.item(if hotkeys_on { "keyboard-off" } else { "keyboard" }, if hotkeys_on { "Disable hotkeys" } else { "Enable hotkeys" }, Cmd::ToggleHotkeys),
            Self::soon("destination-settings", "Destination settings..."),
            self.item("custom-uploader-settings", "Custom uploader settings...", Cmd::Dialog(Dialog::CustomUploaders)),
            Entry::Sep,
            self.item("screenshots-folder", "Screenshots folder...", Cmd::ScreenshotsFolder),
            self.item("history", "History...", Cmd::Dialog(Dialog::History)),
            self.item("image-history", "Image history...", Cmd::Dialog(Dialog::ImageHistory)),
            Entry::Sep,
            Self::soon("restart-as-admin", "Restart as administrator"),
            Self::soon("toolbar", "Actions toolbar"),
            self.item("window", "Show LawyerX", Cmd::OpenMain),
            self.item("exit", "Exit", Cmd::Exit),
        ]
    }
}

/// The menu icon ShareX uses for a workflow's task (TaskHelpers.FindMenuIcon).
fn workflow_icon(kind: crate::settings::CaptureKind) -> &'static str {
    use crate::settings::CaptureKind as K;
    match kind {
        K::Region => "region",
        K::Window => "window",
        K::Fullscreen => "fullscreen",
        K::LastRegion => "last-region",
        K::ActiveMonitor => "monitor",
        K::ScrollingCapture => "scrolling-capture",
        K::Ocr => "text-recognition",
        K::QrScan => "qr-code",
        K::ColorPicker => "screen-color-picker",
        K::Ruler => "measure",
        K::PinRegion => "pin",
        K::UploadClipboard => "upload-clipboard",
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn icons(entries: &[Entry], out: &mut Vec<&'static str>) {
        for e in entries {
            match e {
                Entry::Item { icon: Some(i), .. } => out.push(i),
                Entry::Sub { icon, entries, .. } => {
                    out.extend(icon.iter());
                    icons(entries, out);
                }
                _ => {}
            }
        }
    }

    #[test]
    fn tray_menu_has_sharex_order_and_every_icon_exists() {
        let mut s = Settings::default();
        s.workflows.push(crate::settings::Workflow { name: "Grab text".into(), ..Default::default() });
        let monitors = vec![MonitorInfo { id: "M".into(), rect: lx_core::Rect::new(0, 0, 1920, 1080), scale: 1.0, primary: true, hdr: false, refresh_hz: 60.0 }];
        let windows = vec![WindowInfo { id: 7, rect: lx_core::Rect::new(0, 0, 100, 100), title: "Notes".into(), app: String::new(), pid: 0 }];
        let mut b = Builder::default();
        let entries = b.tray(&s, &monitors, &windows, true);
        let labels: Vec<&str> = entries
            .iter()
            .filter_map(|e| match e {
                Entry::Item { label, .. } | Entry::Sub { label, .. } => Some(label.as_str()),
                Entry::Sep => None,
            })
            .collect();
        assert_eq!(&labels[..4], ["Capture", "Upload", "Workflows", "Tools"]);
        assert_eq!(labels.last(), Some(&"Exit"));
        let mut names = Vec::new();
        icons(&entries, &mut names);
        for n in names {
            assert!(crate::icons::exists(n), "missing icon {n}");
        }
        // Every action number refers to a command.
        fn actions(entries: &[Entry], out: &mut Vec<u32>) {
            for e in entries {
                match e {
                    Entry::Item { action, enabled: true, .. } => out.push(*action),
                    Entry::Sub { entries, .. } => actions(entries, out),
                    _ => {}
                }
            }
        }
        let mut ids = Vec::new();
        actions(&entries, &mut ids);
        assert!(ids.iter().all(|&a| b.get(a).is_some()));
        assert_eq!(b.get(ids[0]), Some(Cmd::Capture(Action::Fullscreen)));
    }
}
