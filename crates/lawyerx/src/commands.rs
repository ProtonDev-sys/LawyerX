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
    ShowNotification,
    Beautify,
    CopyUrl,
    OpenUrl,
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
    Palette,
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

    fn keyed(&mut self, icon: &'static str, label: &str, c: Cmd, keys: &str) -> Entry {
        let id = self.id(c);
        Entry::item(icon, label, id).shortcut(crate::widgets::pretty_keys(keys).join("+"))
    }

    fn check(&mut self, label: &str, on: bool, c: Cmd) -> Entry {
        let id = self.id(c);
        Entry::check(label, on, id)
    }

    pub fn get(&self, action: u32) -> Option<Cmd> {
        self.cmds.get(action as usize).cloned()
    }

    pub fn capture(&mut self, s: &Settings, monitors: &[MonitorInfo], windows: &[WindowInfo]) -> Vec<Entry> {
        let hk = |a: Action| a.hotkey(s).to_string();
        let mut window_items: Vec<Entry> = windows
            .iter()
            .filter(|w| !w.title.trim().is_empty())
            .take(25)
            .map(|w| {
                let title = if w.title.chars().count() > 60 { format!("{}…", w.title.chars().take(60).collect::<String>()) } else { w.title.clone() };
                self.item("window", &title, Cmd::CaptureWindow(w.id))
            })
            .collect();
        if window_items.is_empty() {
            window_items.push(Entry::plain("No windows found", u32::MAX).enabled(false));
        }
        let monitor_items: Vec<Entry> = monitors
            .iter()
            .enumerate()
            .map(|(i, m)| self.item("monitor", &format!("{}. {}x{}{}", i + 1, m.rect.w, m.rect.h, if m.primary { " (primary)" } else { "" }), Cmd::CaptureMonitor(i)))
            .collect();
        let delay = s.capture_delay_s;
        let delays: Vec<Entry> = [(0, "No delay"), (1, "1 second"), (2, "2 seconds"), (3, "3 seconds"), (4, "4 seconds"), (5, "5 seconds")].iter().map(|(d, l)| self.check(l, delay == *d, Cmd::SetDelay(*d))).collect();
        vec![
            self.keyed("fullscreen", "Fullscreen", Cmd::Capture(Action::Fullscreen), &hk(Action::Fullscreen)),
            Entry::sub("window", "Window", window_items),
            Entry::sub("monitor", "Monitor", monitor_items),
            self.keyed("region", "Region", Cmd::Capture(Action::Region), &hk(Action::Region)),
            self.keyed("last-region", "Last region", Cmd::Capture(Action::LastRegion), &hk(Action::LastRegion)),
            self.keyed("screen-recording", "Screen recording", Cmd::Capture(Action::Record), &hk(Action::Record)),
            self.keyed("animated-gif-maker", "Screen recording (GIF)", Cmd::Capture(Action::RecordGif), &hk(Action::RecordGif)),
            self.item("scrolling-capture", "Scrolling capture...", Cmd::ScrollingCapture),
            self.check("Auto capture", s.auto_capture_running, Cmd::ToggleAutoCapture),
            Entry::Sep,
            Entry::sub("timer", "Screenshot delay", delays),
        ]
    }

    pub fn upload(&mut self) -> Vec<Entry> {
        vec![self.item("file-upload", "Upload file...", Cmd::UploadFile), self.item("upload-clipboard", "Upload from clipboard", Cmd::UploadClipboard)]
    }

    pub fn workflows(&mut self, s: &Settings) -> Vec<Entry> {
        let mut v: Vec<Entry> = s
            .workflows
            .iter()
            .enumerate()
            .map(|(i, w)| {
                let id = self.id(Cmd::Workflow(i));
                Entry::item("workflows", &w.name, id).shortcut(crate::widgets::pretty_keys(&w.hotkey).join("+"))
            })
            .collect();
        if !v.is_empty() {
            v.push(Entry::Sep);
        }
        v.push(self.item("keyboard", "Add workflows from Hotkey settings...", Cmd::Dialog(Dialog::HotkeySettings)));
        v
    }

    pub fn tools(&mut self, s: &Settings) -> Vec<Entry> {
        vec![
            self.item("screen-color-picker", "Screen color picker...", Cmd::ScreenColorPicker),
            self.item("ruler", "Ruler...", Cmd::Ruler),
            self.item("pin", "Pin to screen...", Cmd::PinRegion),
            self.item("pin", "Pin image file to screen...", Cmd::PinFile),
            Entry::Sep,
            self.item("image-editor", "Image editor...", Cmd::OpenImageEditor),
            Entry::Sep,
            self.item("text-recognition", "OCR...", Cmd::OcrRegion),
            self.item("qr-scan", "Scan QR code...", Cmd::QrScan),
            self.item("qr-code", "QR code from clipboard text", Cmd::QrFromClipboard),
            Entry::Sep,
            self.keyed("search", "Command palette...", Cmd::Palette, &s.hotkeys.palette),
        ]
    }

    pub fn after_capture(&mut self, s: &Settings) -> Vec<Entry> {
        let t = s.tasks_for(None);
        vec![
            self.check("Beautify image", t.beautify, Cmd::Toggle(TaskFlag::Beautify)),
            self.check("Open in image editor", t.open_editor, Cmd::Toggle(TaskFlag::OpenInEditor)),
            self.check("Copy image to clipboard", t.copy_image, Cmd::Toggle(TaskFlag::CopyImage)),
            self.check("Pin to screen", t.pin, Cmd::Toggle(TaskFlag::PinToScreen)),
            self.check("Save image to file", t.save, Cmd::Toggle(TaskFlag::SaveImage)),
            self.check("Copy file to clipboard", t.copy_file, Cmd::Toggle(TaskFlag::CopyFile)),
            self.check("Copy file path to clipboard", t.copy_path, Cmd::Toggle(TaskFlag::CopyFilePath)),
            self.check("Show file in explorer", t.show_in_folder, Cmd::Toggle(TaskFlag::ShowFileInExplorer)),
            self.check("Recognize text (OCR)", t.copy_text, Cmd::Toggle(TaskFlag::RecognizeText)),
            self.check("Upload image to host", t.upload.is_some(), Cmd::Toggle(TaskFlag::UploadImage)),
            Entry::Sep,
            self.check("Show after capture notification", t.show_card, Cmd::Toggle(TaskFlag::ShowNotification)),
        ]
    }

    pub fn after_upload(&mut self, s: &Settings) -> Vec<Entry> {
        vec![
            self.check("Copy URL to clipboard", s.copy_link, Cmd::Toggle(TaskFlag::CopyUrl)),
            self.check("Open URL", s.open_link, Cmd::Toggle(TaskFlag::OpenUrl)),
        ]
    }

    pub fn destinations(&mut self, s: &Settings) -> Vec<Entry> {
        let mut uploaders = vec![self.check("None (keep files local)", s.upload_to.is_none(), Cmd::SetDestination(None))];
        for d in &s.destinations {
            uploaders.push(self.check(&d.name, s.upload_to.as_deref() == Some(d.name.as_str()), Cmd::SetDestination(Some(d.name.clone()))));
        }
        vec![Entry::sub("image-upload", "Image uploaders", uploaders), Entry::Sep, self.item("custom-uploader-settings", "Custom uploader settings...", Cmd::Dialog(Dialog::CustomUploaders))]
    }

    pub fn debug(&mut self) -> Vec<Entry> {
        vec![self.item("file-text", "Debug log...", Cmd::DebugLog)]
    }

    /// The tray menu, in ShareX's order.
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
            self.item("keyboard-off", if hotkeys_on { "Disable hotkeys" } else { "Enable hotkeys" }, Cmd::ToggleHotkeys),
            self.item("custom-uploader-settings", "Custom uploader settings...", Cmd::Dialog(Dialog::CustomUploaders)),
            Entry::Sep,
            self.item("screenshots-folder", "Screenshots folder...", Cmd::ScreenshotsFolder),
            self.item("history", "History...", Cmd::Dialog(Dialog::History)),
            self.item("image-history", "Image history...", Cmd::Dialog(Dialog::ImageHistory)),
            Entry::Sep,
            self.item("circle-check", "Open main window", Cmd::OpenMain),
            self.item("exit", "Exit", Cmd::Exit),
        ]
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
