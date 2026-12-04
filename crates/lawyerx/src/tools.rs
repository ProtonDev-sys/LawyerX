//! ShareX's utility tool windows (ShareX.Tools): each is a dialog window
//! (`Dialog::Utility(Tool)`), drawn by its own module and kept here so the shared dialog code
//! needs one line per hook. Spec: docs/port/utility-tools-spec.md.

use crate::commands::Dialog;
use crate::mainwin::Request;
use crate::settings::Settings;
use std::path::PathBuf;

/// The tool windows.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Tool {
    HashChecker,
    DirectoryIndexer,
    ClipboardViewer,
    MonitorTest,
    NetworkMonitor,
    InspectWindow,
    BorderlessWindow,
    ClassicRuler,
    Metadata,
    QrCode,
    Ocr,
    AnalyzeImage,
    AnalyzeImageOptions,
}

/// What a borderless, topmost tool window covers.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Cover {
    /// The monitor under the pointer (MonitorTestWindow).
    Monitor,
    /// Every monitor (ClassicRulerWindow).
    Desktop,
}

impl Tool {
    pub fn cover(self) -> Option<Cover> {
        match self {
            Tool::MonitorTest => Some(Cover::Monitor),
            Tool::ClassicRuler => Some(Cover::Desktop),
            _ => None,
        }
    }

    /// The window title (ShareX's, with LawyerX's name).
    pub fn title(self) -> &'static str {
        match self {
            Tool::HashChecker => "LawyerX - Hash Checker",
            Tool::DirectoryIndexer => "LawyerX - Directory Indexer",
            Tool::ClipboardViewer => "LawyerX - Clipboard Viewer",
            Tool::MonitorTest => "LawyerX - Monitor Test",
            Tool::NetworkMonitor => "LawyerX - Network Monitor",
            Tool::InspectWindow => "LawyerX - Inspect Window",
            Tool::BorderlessWindow => "LawyerX - Borderless Window",
            Tool::ClassicRuler => "LawyerX - Ruler",
            Tool::Metadata => "LawyerX - Metadata",
            Tool::QrCode => "LawyerX - QR Code",
            Tool::Ocr => "LawyerX - Optical character recognition",
            Tool::AnalyzeImage => "LawyerX - Analyze image",
            Tool::AnalyzeImageOptions => "LawyerX - Analyze image options",
        }
    }

    /// Size in points when it opens.
    pub fn size(self) -> (f32, f32) {
        match self {
            Tool::HashChecker => (700.0, crate::hashcheck::height(false)),
            Tool::DirectoryIndexer => (980.0, 680.0),
            Tool::ClipboardViewer => (900.0, 580.0),
            Tool::MonitorTest => (1200.0, 760.0),
            Tool::NetworkMonitor => (1080.0, 760.0),
            Tool::InspectWindow => (940.0, 650.0),
            Tool::BorderlessWindow => (580.0, crate::borderless::height(0.0)),
            Tool::ClassicRuler => (800.0, 600.0),
            Tool::Metadata => (900.0, 650.0),
            Tool::QrCode => (940.0, 610.0),
            Tool::Ocr => (1100.0, 680.0),
            Tool::AnalyzeImage => (1000.0, 650.0),
            Tool::AnalyzeImageOptions => (650.0, 590.0),
        }
    }

    /// The smallest size it can be made.
    pub fn min_size(self) -> (f32, f32) {
        match self {
            Tool::HashChecker => (700.0, crate::hashcheck::height(false)),
            Tool::DirectoryIndexer => (820.0, 580.0),
            Tool::ClipboardViewer => (720.0, 460.0),
            Tool::MonitorTest => (100.0, 100.0),
            Tool::NetworkMonitor => (840.0, 620.0),
            Tool::InspectWindow => (800.0, 540.0),
            Tool::BorderlessWindow => (580.0, crate::borderless::height(0.0)),
            Tool::ClassicRuler => (100.0, 100.0),
            Tool::Metadata => (700.0, 500.0),
            Tool::QrCode => (760.0, 520.0),
            Tool::Ocr => (820.0, 520.0),
            Tool::AnalyzeImage => (820.0, 560.0),
            Tool::AnalyzeImageOptions => (580.0, 540.0),
        }
    }
}

/// What a tool asks the system file dialogs for.
#[derive(Clone, Debug, PartialEq)]
pub enum PickKind {
    Open,
    Folder,
    /// Save as: the file name offered and the default extension.
    Save { name: String, ext: String },
}

/// A file or folder for a tool window; the answer comes back through `Tools::picked`.
#[derive(Clone, Debug, PartialEq)]
pub struct Pick {
    pub tool: Tool,
    /// Which of the window's fields the answer is for.
    pub slot: u32,
    pub title: String,
    pub kind: PickKind,
    /// (name, pattern) pairs such as ("All files", "*.*").
    pub filters: Vec<(String, String)>,
    pub start: Option<PathBuf>,
}

impl Pick {
    /// Shows the system dialog over `owner`; blocks until it is answered.
    pub fn run(&self, owner: isize) -> Option<PathBuf> {
        use lx_platform::os::{tools, wins};
        let filters: Vec<(&str, &str)> = self.filters.iter().map(|(n, p)| (n.as_str(), p.as_str())).collect();
        match &self.kind {
            PickKind::Open => tools::pick_file_in(owner, &self.title, &filters, self.start.as_deref()),
            PickKind::Folder => wins::pick_folder(owner, &self.title, self.start.as_deref()),
            PickKind::Save { name, ext } => wins::save_file(owner, &self.title, name, self.start.as_deref(), &filters, 0, ext),
        }
    }
}

/// What a tool window asks of the app this frame.
#[derive(Default)]
pub struct Out {
    pub requests: Vec<Request>,
}

impl Out {
    pub fn pick(&mut self, p: Pick) {
        self.requests.push(Request::UtilityPick(p));
    }

    /// The window's content height changed (SizeToContent="Height").
    pub fn fit(&mut self, tool: Tool, height: f32) {
        self.requests.push(Request::FitDialog(Dialog::Utility(tool), height));
    }

    pub fn push(&mut self, r: Request) {
        self.requests.push(r);
    }
}

/// The state of every tool window; a window's state is dropped when it closes.
#[derive(Default)]
pub struct Tools {
    hash: crate::hashcheck::HashWin,
    /// The Inspect window (the app hands it the picker overlay).
    pub inspect: crate::inspectwin::InspectWin,
    /// The titles last given to tool windows.
    titles: std::collections::HashMap<Tool, String>,
    dirindex: crate::dirindex::DirIndexWin,
    clipview: crate::clipview::ClipViewWin,
    monitortest: crate::monitortest::MonitorTestWin,
    netmon: crate::netmon::NetMonWin,
    borderless: crate::borderless::BorderlessWin,
    ruler: crate::classicruler::ClassicRulerWin,
    metadata: crate::metawin::MetaWin,
    /// The QR code window (the app hands it region captures and starts it scanning).
    pub qr: crate::qrwin::QrWin,
    /// The OCR window (the app hands it region captures).
    pub ocr: crate::ocrwin::OcrWin,
    /// The Analyze image window and its options window (the app hands it region captures).
    pub ai: crate::aiwin::AiWin,

}

impl Tools {
    pub fn show(&mut self, tool: Tool, ui: &mut egui::Ui, s: &mut Settings, dark: bool, requests: &mut Vec<Request>) {
        let mut out = Out::default();
        match tool {
            Tool::HashChecker => self.hash.show(ui, dark, &mut out),
            Tool::DirectoryIndexer => self.dirindex.show(ui, s, dark, &mut out),
            Tool::ClipboardViewer => self.clipview.show(ui, dark),
            Tool::MonitorTest => self.monitortest.show(ui, dark, &mut out),
            Tool::NetworkMonitor => self.netmon.show(ui, dark, &mut out),
            Tool::InspectWindow => self.inspect.show(ui, dark, &mut out),
            Tool::BorderlessWindow => self.borderless.show(ui, s, dark, &mut out),
            Tool::ClassicRuler => self.ruler.show(ui, dark, &mut out),
            Tool::Metadata => self.metadata.show(ui, dark, &mut out),
            Tool::QrCode => self.qr.show(ui, dark, &mut out),
            Tool::Ocr => self.ocr.show(ui, s, dark, &mut out),
            Tool::AnalyzeImage => self.ai.show(ui, s, dark, &mut out),
            Tool::AnalyzeImageOptions => self.ai.show_options(ui, s, dark, &mut out),
        }
        requests.append(&mut out.requests);
    }

    /// A tool window closed: the next one starts afresh, as ShareX makes a new window each time.
    pub fn closed(&mut self, tool: Tool) {
        match tool {
            Tool::HashChecker => self.hash = Default::default(),
            Tool::DirectoryIndexer => self.dirindex = Default::default(),
            Tool::ClipboardViewer => self.clipview = Default::default(),
            Tool::MonitorTest => self.monitortest = Default::default(),
            Tool::NetworkMonitor => self.netmon = Default::default(),
            Tool::InspectWindow => self.inspect = Default::default(),
            Tool::BorderlessWindow => self.borderless = Default::default(),
            Tool::ClassicRuler => self.ruler = Default::default(),
            Tool::Metadata => {
                self.metadata = Default::default();
                self.titles.remove(&Tool::Metadata);
            }
            Tool::QrCode => {
                let waker = self.qr.waker.take();
                self.qr = Default::default();
                self.qr.waker = waker;
            }
            Tool::Ocr => {
                let waker = self.ocr.waker.take();
                self.ocr = Default::default();
                self.ocr.waker = waker;
            }
            Tool::AnalyzeImage => {
                let waker = self.ai.waker.take();
                self.ai = Default::default();
                self.ai.waker = waker;
            }
            Tool::AnalyzeImageOptions => self.ai.options_closed(),
        }
    }

    /// A tool window opened: its own handle (left out of window lists and picks).
    pub fn opened(&mut self, tool: Tool, hwnd: isize) {
        match tool {
            Tool::InspectWindow => self.inspect.set_own(hwnd),
            Tool::BorderlessWindow => self.borderless.set_own(hwnd),
            _ => {}
        }
    }

    /// The window's title when it changed since the last call (the Metadata window names its
    /// file).
    pub fn title_change(&mut self, tool: Tool) -> Option<String> {
        let title = match tool {
            Tool::Metadata => self.metadata.title(),
            _ => return None,
        };
        if self.titles.get(&tool) == Some(&title) {
            return None;
        }
        self.titles.insert(tool, title.clone());
        Some(title)
    }

    /// A tool window is about to open: what it needs from before it shows (the classic ruler's
    /// frozen screen).
    pub fn opening(&mut self, tool: Tool, monitors: &[lx_platform::MonitorInfo], s: &Settings) {
        if tool == Tool::ClassicRuler {
            self.ruler = Default::default();
            self.ruler.prepare(monitors, crate::overlay::RegionOpts::of(s.task_doc()), None);
        }
    }

    /// Work that ends while a tool window is hidden (the Inspect window's pick): what it asks
    /// of the app. `ctx` is the hidden window's.
    pub fn background(&mut self, ctx: Option<&egui::Context>) -> Vec<Request> {
        let mut r = self.inspect.finish_pick(ctx);
        r.extend(self.qr.background());
        r.extend(self.ocr.background());
        r.extend(self.ai.background());
        r
    }

    /// How a tool's worker wakes the app when its window is hidden or not open.
    pub fn set_waker(&mut self, waker: crate::qrwin::Waker) {
        self.qr.waker = Some(waker.clone());
        self.ocr.waker = Some(waker.clone());
        self.ai.waker = Some(waker);
    }

    /// The answer to a `Pick`.
    pub fn picked(&mut self, tool: Tool, slot: u32, path: PathBuf) {
        match tool {
            Tool::HashChecker => self.hash.picked(slot, path),
            Tool::DirectoryIndexer => self.dirindex.picked(slot, path),
            Tool::Metadata => self.metadata.picked(slot, path),
            Tool::QrCode => self.qr.picked(slot, path),
            Tool::Ocr => self.ocr.picked(slot, path),
            Tool::AnalyzeImage => self.ai.picked(slot, path),
            _ => {}
        }
    }
}
