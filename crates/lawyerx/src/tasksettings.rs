//! Task settings in ShareX's own shape (ShareX/TaskSettings.cs, as Json.NET writes it in
//! ApplicationConfig.json "DefaultTaskSettings" and in each hotkey of HotkeysConfig.json), so
//! ShareX's settings import as they are and every option of its Task settings window has a
//! place, whether or not LawyerX acts on it yet.
//!
//! The document is the stored truth. LawyerX reads it through `TaskView`, a typed snapshot made
//! when settings change, so capturing never walks JSON. `HONOURED` lists the fields the view
//! reads: the settings window shows every other field greyed out ("Not in LawyerX yet").

use serde::{Deserialize, Serialize};
use serde_json::{Map, Value};
use std::sync::OnceLock;

/// ShareX 22.5's defaults for a new TaskSettings.
pub fn sharex_defaults() -> &'static Value {
    static D: OnceLock<Value> = OnceLock::new();
    D.get_or_init(|| serde_json::from_str(include_str!("../res/sharex-task-defaults.json")).expect("sharex-task-defaults.json is valid JSON"))
}

/// The value at a dotted path ("CaptureSettings.ShowCursor"); a null reads as missing.
pub(crate) fn lookup<'v>(v: &'v Value, path: &str) -> Option<&'v Value> {
    path.split('.').try_fold(v, |v, k| v.get(k)).filter(|v| !v.is_null())
}

/// Sets the value at a dotted path, making the objects on the way. A section left null (as
/// ShareX's Cleanup leaves inherited sections) starts from that section in `defaults`.
pub(crate) fn set_path(root: &mut Value, path: &str, value: Value, defaults: &Value) {
    if !root.is_object() {
        *root = Value::Object(Map::new());
    }
    let mut keys = path.split('.').peekable();
    let mut at = root;
    let mut prefix = String::new();
    while let Some(k) = keys.next() {
        if !prefix.is_empty() {
            prefix.push('.');
        }
        prefix.push_str(k);
        let obj = at.as_object_mut().expect("objects on the way");
        if keys.peek().is_none() {
            obj.insert(k.to_string(), value);
            return;
        }
        let next = obj.entry(k.to_string()).or_insert_with(|| Value::Object(Map::new()));
        if !next.is_object() {
            *next = lookup(defaults, &prefix).cloned().filter(Value::is_object).unwrap_or_else(|| Value::Object(Map::new()));
        }
        at = next;
    }
}

/// One TaskSettings document. Missing fields read as ShareX's defaults.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(transparent)]
pub struct TaskDoc(pub Value);

impl Default for TaskDoc {
    fn default() -> Self {
        TaskDoc(Value::Object(Map::new()))
    }
}

impl TaskDoc {
    #[cfg(test)]
    /// A full copy of ShareX's defaults.
    pub fn sharex() -> Self {
        TaskDoc(sharex_defaults().clone())
    }

    /// The value at a dotted path ("CaptureSettings.ShowCursor"), else ShareX's default.
    pub fn get(&self, path: &str) -> Option<&Value> {
        lookup(&self.0, path).or_else(|| lookup(sharex_defaults(), path))
    }

    pub fn bool(&self, path: &str) -> bool {
        self.get(path).and_then(Value::as_bool).unwrap_or(false)
    }

    pub fn num(&self, path: &str) -> f64 {
        self.get(path).and_then(Value::as_f64).unwrap_or(0.0)
    }

    pub fn str(&self, path: &str) -> &str {
        self.get(path).and_then(Value::as_str).unwrap_or("")
    }

    /// Sets a value, making the objects on the way.
    pub fn set(&mut self, path: &str, value: impl Into<Value>) {
        set_path(&mut self.0, path, value.into(), sharex_defaults());
    }

    /// A [Flags] enum ("CopyImageToClipboard, SaveImageToFile") as its names.
    pub fn flags(&self, path: &str) -> Vec<&str> {
        self.str(path).split(',').map(str::trim).filter(|f| !f.is_empty() && *f != "None").collect()
    }

    pub fn has_flag(&self, path: &str, flag: &str) -> bool {
        self.flags(path).contains(&flag)
    }

    /// Turns one flag on or off, keeping the enum's order (`order`) as Json.NET writes it.
    pub fn set_flag(&mut self, path: &str, order: &[&str], flag: &str, on: bool) {
        let mut set: Vec<String> = self.flags(path).into_iter().map(str::to_string).collect();
        set.retain(|f| f != flag);
        if on {
            set.push(flag.to_string());
        }
        let mut ordered: Vec<&str> = order.iter().copied().filter(|f| set.iter().any(|s| s == f)).collect();
        // Names this build does not know stay, at the end.
        let unknown: Vec<String> = set.iter().filter(|s| !order.contains(&s.as_str())).cloned().collect();
        ordered.extend(unknown.iter().map(String::as_str));
        let text = if ordered.is_empty() { "None".to_string() } else { ordered.join(", ") };
        self.set(path, text);
    }
}

/// The sections a hotkey's task can take from the default task settings instead of its own
/// (TaskSettings.SetDefaultSettings): the UseDefault flag and the fields it covers.
pub const SECTIONS: &[(&str, &[&str])] = &[
    ("UseDefaultAfterCaptureJob", &["AfterCaptureJob"]),
    ("UseDefaultAfterUploadJob", &["AfterUploadJob"]),
    ("UseDefaultDestinations", &["ImageDestination", "ImageFileDestination", "TextDestination", "TextFileDestination", "FileDestination", "URLShortenerDestination", "URLSharingServiceDestination"]),
    ("UseDefaultGeneralSettings", &["GeneralSettings"]),
    ("UseDefaultImageSettings", &["ImageSettings"]),
    ("UseDefaultCaptureSettings", &["CaptureSettings"]),
    ("UseDefaultUploadSettings", &["UploadSettings"]),
    ("UseDefaultActions", &["ExternalPrograms"]),
    ("UseDefaultToolsSettings", &["ToolsSettings"]),
    ("UseDefaultAdvancedSettings", &["AdvancedSettings"]),
];

/// A hotkey's own task settings with every section it takes from the defaults filled in from
/// `defaults` (TaskSettings.GetSafeTaskSettings).
pub fn effective(own: &TaskDoc, defaults: &TaskDoc) -> TaskDoc {
    // The hotkey's own fields stay its own (watch folders, overrides); only the sections it
    // takes from the defaults are filled in.
    let mut out = own.clone();
    for (flag, keys) in SECTIONS {
        if own.get(flag).and_then(Value::as_bool).unwrap_or(true) {
            for k in *keys {
                match defaults.0.get(*k) {
                    Some(v) => out.set(k, v.clone()),
                    None => {
                        if let Some(o) = out.0.as_object_mut() {
                            o.remove(*k);
                        }
                    }
                }
            }
        }
    }
    out
}

/// The hotkey uses the default task settings for everything (TaskSettings.IsUsingDefaultSettings).
pub fn using_defaults(own: &TaskDoc) -> bool {
    let yes = |k: &str| own.get(k).and_then(Value::as_bool).unwrap_or(true);
    let no = |k: &str| !own.get(k).and_then(Value::as_bool).unwrap_or(false);
    SECTIONS.iter().all(|(f, _)| yes(f)) && no("OverrideFTP") && no("OverrideCustomUploader") && no("OverrideScreenshotsFolder") && no("WatchFolderEnabled")
}

/// A hotkey's own document as ShareX stores it (TaskSettings.Cleanup): sections taken from the
/// defaults are left out.
pub fn cleaned(own: &TaskDoc) -> TaskDoc {
    let mut out = own.clone();
    for (flag, keys) in SECTIONS {
        if own.get(flag).and_then(Value::as_bool).unwrap_or(true) {
            if let Some(o) = out.0.as_object_mut() {
                for k in *keys {
                    o.remove(*k);
                }
            }
        }
    }
    out
}

/// ShareX's after capture tasks, in enum order (AfterCaptureTasks).
pub const AFTER_CAPTURE: &[&str] = &[
    "ShowQuickTaskMenu", "ShowAfterCaptureWindow", "BeautifyImage", "AddImageEffects", "AnnotateImage", "OpenInPhotoEditor", "CopyImageToClipboard", "PinToScreen", "SendImageToPrinter", "SaveImageToFile", "SaveImageToFileWithDialog",
    "SaveThumbnailImageToFile", "PerformActions", "CopyFileToClipboard", "CopyFilePathToClipboard", "CopyFolderPathToClipboard", "ShowInExplorer", "AnalyzeImage", "ScanQRCode", "DoOCR", "ShowBeforeUploadWindow", "UploadImageToHost", "DeleteFile",
];

/// ShareX's after upload tasks, in enum order (AfterUploadTasks).
pub const AFTER_UPLOAD: &[&str] = &["ShowAfterUploadWindow", "UseURLShortener", "ShareURL", "CopyURLToClipboard", "OpenURL", "ShowQRCode"];

/// ShareX's words and Modern icon for each after capture task (Strings.resx, TaskHelpers).
pub const AFTER_CAPTURE_INFO: &[(&str, &str, &str)] = &[
    ("ShowQuickTaskMenu", "Show quick task menu", "menu"),
    ("ShowAfterCaptureWindow", "Show \"After capture\" window", "window"),
    ("BeautifyImage", "Beautify image", "image-beautifier"),
    ("AddImageEffects", "Add image effects", "magic-wand"),
    ("AnnotateImage", "Open in image editor", "image-editor"),
    ("OpenInPhotoEditor", "Open in photo editor", "layers"),
    ("CopyImageToClipboard", "Copy image to clipboard", "clipboard-image"),
    ("PinToScreen", "Pin to screen", "pin"),
    ("SendImageToPrinter", "Print image", "printer"),
    ("SaveImageToFile", "Save image to file", "save"),
    ("SaveImageToFileWithDialog", "Save image to file as...", "save-as"),
    ("SaveThumbnailImageToFile", "Save thumbnail image to file", "image-download"),
    ("PerformActions", "Perform actions", "terminal"),
    ("CopyFileToClipboard", "Copy file to clipboard", "clipboard-copy"),
    ("CopyFilePathToClipboard", "Copy file path to clipboard", "clipboard-list"),
    ("CopyFolderPathToClipboard", "Copy folder path to clipboard", "folder-bookmark"),
    ("ShowInExplorer", "Show file in explorer", "folder-open"),
    ("AnalyzeImage", "Analyze image", "robot"),
    ("ScanQRCode", "Scan QR code", "qr-code"),
    ("DoOCR", "Recognize text (OCR)", "text-recognition"),
    ("ShowBeforeUploadWindow", "Show \"Before upload\" window", "window"),
    ("UploadImageToHost", "Upload image to host", "cloud-upload"),
    ("DeleteFile", "Delete file locally", "trash"),
];

pub const AFTER_UPLOAD_INFO: &[(&str, &str, &str)] = &[
    ("ShowAfterUploadWindow", "Show \"After upload\" window", "window"),
    ("UseURLShortener", "Shorten URL", "short-link"),
    ("ShareURL", "Share URL", "share"),
    ("CopyURLToClipboard", "Copy URL to clipboard", "clipboard-link"),
    ("OpenURL", "Open URL", "external-link"),
    ("ShowQRCode", "Show QR code window", "qr-code"),
];

/// The after capture tasks LawyerX carries out; the others are listed greyed out.
pub const AFTER_CAPTURE_DONE: &[&str] = &[
    "ShowQuickTaskMenu", "ShowAfterCaptureWindow", "BeautifyImage", "AnnotateImage", "CopyImageToClipboard", "PinToScreen", "SaveImageToFile", "SaveImageToFileWithDialog", "SaveThumbnailImageToFile", "PerformActions", "CopyFileToClipboard", "CopyFilePathToClipboard", "CopyFolderPathToClipboard", "ShowInExplorer", "DoOCR", "UploadImageToHost", "DeleteFile", "ShowBeforeUploadWindow", "AddImageEffects", "SendImageToPrinter", "AnalyzeImage", "ScanQRCode",
];
pub const AFTER_UPLOAD_DONE: &[&str] = &["UseURLShortener", "ShareURL", "CopyURLToClipboard", "OpenURL", "ShowAfterUploadWindow", "ShowQRCode"];

/// Every field `TaskView` reads. The settings window greys out the rest.
pub const HONOURED: &[&str] = &[
    "ImageSettings.ImageEffectPresets",
    "ImageSettings.SelectedImageEffectPreset",
    "ImageSettings.ShowImageEffectsWindowAfterCapture",
    "ImageSettings.ImageEffectOnlyRegionCapture",
    "ImageSettings.UseRandomImageEffect",
    "AfterCaptureJob",
    "AfterUploadJob",
    "GeneralSettings.ShowToastNotificationAfterTaskCompleted",
    "GeneralSettings.ToastWindowDuration",
    "GeneralSettings.ToastWindowFadeDuration",
    "GeneralSettings.ToastWindowPlacement",
    "GeneralSettings.ToastWindowMonitor",
    "GeneralSettings.ToastWindowMonitorDeviceName",
    "GeneralSettings.ToastWindowSize",
    "GeneralSettings.ToastWindowLeftClickAction",
    "GeneralSettings.ToastWindowRightClickAction",
    "GeneralSettings.ToastWindowMiddleClickAction",
    "GeneralSettings.ToastWindowButtonSize",
    "GeneralSettings.ToastWindowButtons",
    "GeneralSettings.ToastWindowAutoHide",
    "GeneralSettings.DisableNotificationsOnFullscreen",
    "ImageSettings.ImageFormat",
    "ImageSettings.ImageJPEGQuality",
    "ImageSettings.ImageAutoUseJPEG",
    "ImageSettings.ImageAutoUseJPEGSize",
    "ImageSettings.ThumbnailWidth",
    "ImageSettings.ThumbnailHeight",
    "ImageSettings.ThumbnailName",
    "ImageSettings.ThumbnailCheckSize",
    "CaptureSettings.ShowCursor",
    "CaptureSettings.ScreenshotDelay",
    "CaptureSettings.CaptureCustomRegion",
    "CaptureSettings.CaptureCustomWindow",
    "ExternalPrograms",
    "AdvancedSettings.RegionCaptureDisableAnnotation",
    "CaptureSettings.ScreenRecordFPS",
    "CaptureSettings.GIFFPS",
    "CaptureSettings.ScreenRecordShowCursor",
    "CaptureSettings.ScreenRecordMouseHighlighter",
    "OverrideScreenshotsFolder",
    "OverrideCustomUploader",
    "WatchFolderEnabled",
    "WatchFolderList",
    "CustomUploaderIndex",
    "ScreenshotsFolder",
    "ToolsSettings.MouseHighlighterOptions",
    "CaptureSettings.ScreenRecordSystemAudio",
    "CaptureSettings.ScreenRecordShowBar",
    "CaptureSettings.ScreenRecordStartDelayEnabled",
    "CaptureSettings.ScreenRecordStartDelay",
    "CaptureSettings.ScreenRecordFixedDuration",
    "CaptureSettings.ScreenRecordDuration",
    "CaptureSettings.ScreenRecordVideoBitrate",
    "CaptureSettings.ScreenRecordShowTimer",
    "CaptureSettings.ScreenRecordShowButtonLabels",
    "CaptureSettings.ScreenRecordAskConfirmationOnAbort",
    "UploadSettings.NameFormatPattern",
    "UploadSettings.NameFormatPatternActiveWindow",
    "ImageSettings.FileExistAction",
    "AdvancedSettings.AutoCloseAfterUploadForm",
    "ToolsSettings.ImageEditorOptions.RememberWindowState",
    "ToolsSettings.ImageEditorOptions.AutoSizeWindow",
    "ToolsSettings.ImageEditorOptions.ShowExitConfirmation",
    "ToolsSettings.ImageEditorOptions.ZoomToFitOnOpen",
    "ToolsSettings.ImageEditorOptions.RightClickDeletesShape",
    "ToolsSettings.ImageEditorOptions.AutoCloseEditorOnTask",
    "ToolsSettings.ImageEditorOptions.AutoCopyImageToClipboard",
    "ToolsSettings.ImageEditorOptions.ShowNotifications",
    "ToolsSettings.ImageEditorOptions.ShowInsertImageDialog",
    "ToolsSettings.ImageEditorOptions.AutoExpandCanvas",
    "ToolsSettings.ImageEditorOptions.QuickCrop",
    "ToolsSettings.ImageEditorOptions.CompactToolbar",
    "ToolsSettings.ImageEditorOptions.ToolbarItems",
    "ToolsSettings.ImageEditorOptions.CanvasFillColorHex",
    "CaptureSettings.CaptureClientArea",
    "CaptureSettings.CaptureAutoHideTaskbar",
    "CaptureSettings.CaptureAutoHideDesktopIcons",
    "CaptureSettings.CaptureTransparent",
    "CaptureSettings.CaptureShadow",
    "CaptureSettings.CaptureShadowOffset",
    // The OCR window (ocrwin.rs) reads and keeps these itself.
    "CaptureSettings.OCROptions.AutoCopy",
    "CaptureSettings.OCROptions.Silent",
    "CaptureSettings.OCROptions.CloseWindowAfterOpeningServiceLink",
    "GeneralSettings.PlaySoundAfterCapture",
    "GeneralSettings.PlaySoundAfterUpload",
    "GeneralSettings.PlaySoundAfterAction",
    "GeneralSettings.UseCustomCaptureSound",
    "GeneralSettings.UseCustomTaskCompletedSound",
    "GeneralSettings.UseCustomActionCompletedSound",
    "GeneralSettings.UseCustomErrorSound",
    "GeneralSettings.CustomCaptureSoundPath",
    "GeneralSettings.CustomTaskCompletedSoundPath",
    "GeneralSettings.CustomActionCompletedSoundPath",
    "GeneralSettings.CustomErrorSoundPath",
    // EarlyCopyURL: only some built-in uploaders report a link early; custom uploaders never do.
    "UploadSettings.URLRegexReplace",
    "UploadSettings.URLRegexReplacePattern",
    "UploadSettings.URLRegexReplaceReplacement",
    "AdvancedSettings.ResultForceHTTPS",
    "AdvancedSettings.AutoShortenURLLength",
    "AdvancedSettings.ClipboardContentFormat",
    "AdvancedSettings.OpenURLFormat",
    "AdvancedSettings.BalloonTipContentFormat",
    "AdvancedSettings.AutoClearClipboard",
    "AdvancedSettings.EarlyCopyURL",
    "AdvancedSettings.NamePatternMaxLength",
    "AdvancedSettings.NamePatternMaxTitleLength",
    "UploadSettings.UseCustomTimeZone",
    "UploadSettings.CustomTimeZone",
    "UploadSettings.FileUploadUseNamePattern",
    "UploadSettings.FileUploadReplaceProblematicCharacters",
    "UploadSettings.ClipboardUploadURLContents",
    "UploadSettings.ClipboardUploadShortenURL",
    "UploadSettings.ClipboardUploadShareURL",
    "UploadSettings.ClipboardUploadAutoIndexFolder",
    "AdvancedSettings.TextFileExtension",
    "AdvancedSettings.TextCustom",
    "AdvancedSettings.TextCustomEncodeInput",
    "AdvancedSettings.TextTaskSaveAsFile",
    // Pastebin-style syntax for built-in text services; custom uploaders do not use it.
    "AdvancedSettings.TextFormat",
    "AdvancedSettings.ImageExtensions",
    "AdvancedSettings.TextExtensions",
    "AdvancedSettings.ProcessImagesDuringFileUpload",
    "AdvancedSettings.ProcessImagesDuringClipboardUpload",
    "AdvancedSettings.UseAfterCaptureTasksDuringFileUpload",
    // For the browser extension, which LawyerX leaves out.
    "AdvancedSettings.ProcessImagesDuringExtensionUpload",
    "ImageSettings.ImagePNGBitDepth",
    "ImageSettings.ImagePNGCompressionLevel",
    "ImageSettings.ImagePNGFilter",
    "ImageSettings.ImageJPEGSubsampling",
    "ImageSettings.ImageGIFQuality",
    "ImageSettings.ImageBMPBitDepth",
    "ImageSettings.ImageWebPQuality",
    "ImageSettings.ImageWebPLossless",
    "ImageSettings.ImageWebPCompressionEffort",
    "ImageSettings.ImageAutoJPEGQuality",
    "UploadSettings.UploaderFilters",
    "CaptureSettings.ScreenRecordSystemAudioDeviceId",
    "CaptureSettings.ScreenRecordSystemAudioGain",
    "CaptureSettings.ScreenRecordMicrophone",
    "CaptureSettings.ScreenRecordMicrophoneDeviceId",
    "CaptureSettings.ScreenRecordMicrophoneGain",
    "CaptureSettings.ScreenRecordRequireHardwareEncoder",
    "CaptureSettings.ScreenRecordHDRToneMapping",
    "CaptureSettings.HDRScreenshotColorCorrection",
    "CaptureSettings.ScreenRecordUseNative",
    "CaptureSettings.ScreenRecordTwoPassEncoding",
    "CaptureSettings.ScreenRecordCamera",
    "CaptureSettings.ScreenRecordCameraDeviceId",
    "CaptureSettings.ScreenRecordCameraResolution",
    "CaptureSettings.ScreenRecordCameraFPS",
    "CaptureSettings.ScreenRecordCameraPosition",
    "CaptureSettings.ScreenRecordCameraShape",
    "CaptureSettings.ScreenRecordCameraWidthPercent",
    "CaptureSettings.ScreenRecordCameraMargin",
];

pub fn honoured(path: &str) -> bool {
    HONOURED.contains(&path)
        || path.starts_with("ToolsSettings.MouseHighlighterOptions.")
        || path.strip_prefix("CaptureSettings.RegionCaptureOptions.").is_some_and(|k| crate::overlay::RegionOpts::PATHS.contains(&k))
        || path.strip_prefix("ToolsSettings.ScreenColorPickerOptions.").is_some_and(|k| crate::overlay::PickerOpts::PATHS.contains(&k))
}

/// An upload result's handling: URL regex replace, force HTTPS, shorten long URLs, and the
/// formats of the copied text, the opened URL and the notification text (empty: the link).
#[derive(Clone, Debug, Default, PartialEq)]
pub struct ResultOpts {
    pub regex: Option<(String, String)>,
    pub force_https: bool,
    pub auto_shorten: usize,
    pub clipboard_format: String,
    pub open_format: String,
    pub toast_format: String,
    pub clear_clipboard: bool,
}

impl ResultOpts {
    /// The URL after URLRegexReplace and ResultForceHTTPS.
    pub fn url(&self, url: &str) -> String {
        let mut u = url.to_string();
        if let Some((p, r)) = &self.regex {
            if let Some(x) = lx_core::upload::regex_replace(&u, p, r) {
                u = x;
            }
        }
        if self.force_https {
            u = lx_core::upload::force_https(&u);
        }
        u
    }
}

/// A System.Drawing.Rectangle as ShareX's JSON writes it: "X, Y, Width, Height".
pub fn parse_rect(s: &str) -> lx_core::Rect {
    let mut v = s.split(',').map(|x| x.trim().parse::<i32>().unwrap_or(0));
    let mut n = || v.next().unwrap_or(0);
    let (x, y, w, h) = (n(), n(), n(), n());
    lx_core::Rect::new(x, y, w, h)
}

pub fn rect_text(r: lx_core::Rect) -> String {
    format!("{}, {}, {}, {}", r.x, r.y, r.w, r.h)
}

/// What LawyerX does with one task's settings, read once from its document.
#[derive(Clone, Debug, PartialEq)]
pub struct TaskView {
    pub copy_image: bool,
    pub save: bool,
    pub upload: bool,
    pub open_editor: bool,
    pub pin: bool,
    /// "Print image" (SendImageToPrinter).
    pub print: bool,
    pub copy_text: bool,
    pub copy_file: bool,
    pub copy_path: bool,
    pub show_in_folder: bool,
    pub beautify: bool,
    /// "Add image effects", and its image settings (TaskHelpers.ApplyImageEffects).
    pub image_effects: bool,
    pub effects_window: bool,
    pub effects_region_only: bool,
    pub effects_random: bool,
    pub copy_folder: bool,
    pub delete_file: bool,
    /// After capture: Analyze image and Scan QR code, on the saved file.
    pub analyze_image: bool,
    pub scan_qr: bool,
    /// After upload: URL shortener, sharing service, QR code window.
    pub use_shortener: bool,
    pub share_url: bool,
    pub show_qr: bool,
    pub save_thumbnail: bool,
    pub thumbnail: crate::services::ThumbSpec,
    pub copy_link: bool,
    pub open_link: bool,
    /// The card shown after a capture (ShareX's toast notification).
    pub show_card: bool,
    pub card_seconds: f32,
    /// "Show After capture window": the capture waits for that window.
    pub after_capture_window: bool,
    /// "Show quick task menu": the capture waits for that menu (before the After capture window).
    pub quick_task_menu: bool,
    /// The screen recorder setup bar shows before recording.
    pub record_bar: bool,
    /// Seconds to wait before recording starts, when on.
    pub start_delay: Option<f32>,
    /// Recording stops by itself after this many seconds, when on.
    pub fixed_duration: Option<f32>,
    pub bitrate_kbps: u32,
    pub show_timer: bool,
    /// The recording window's buttons show their labels (86 wide) rather than icons only.
    pub button_labels: bool,
    /// Abort asks "Abort this recording?" first.
    pub ask_abort: bool,
    /// The toast's look and behaviour (ShareX's ToastWindow* settings).
    pub toast: crate::toast::ToastConfig,
    /// Every ImageSettings field that decides how the image is written.
    pub image: crate::services::ImageSave,
    pub jpeg: bool,
    pub auto_jpeg: bool,
    pub jpeg_quality: u8,
    pub auto_jpeg_kb: u32,
    pub show_cursor: bool,
    /// Window captures take the client area only (CaptureClientArea).
    pub client_area: bool,
    /// Hide the taskbar when it overlaps a captured window, and the desktop icons while
    /// capturing (CaptureAutoHideTaskbar, CaptureAutoHideDesktopIcons).
    pub hide_taskbar: bool,
    pub hide_desktop_icons: bool,
    /// Window captures keep their see-through parts, and the shadow (with this much room)
    /// (CaptureTransparent, CaptureShadow, CaptureShadowOffset).
    pub transparent: bool,
    pub shadow: bool,
    pub shadow_offset: i32,
    /// GeneralSettings' sounds: after capture, after upload (task completed and error), after
    /// an action; and each one's own sound file, when it is set to use one (Capture,
    /// TaskCompleted, ActionCompleted, Error).
    pub sound_capture: bool,
    pub sound_upload: bool,
    pub sound_action: bool,
    pub custom_sounds: [Option<std::path::PathBuf>; 4],
    /// NameParser's limits and the custom time zone's id (when it is used).
    pub max_name: usize,
    pub max_title: usize,
    pub time_zone: Option<String>,
    /// What happens to an upload's result (WorkerTask.DoAfterUploadJobs).
    pub result: ResultOpts,
    pub delay_s: f32,
    pub fps: u32,
    pub gif_fps: u32,
    pub record_cursor: bool,
    /// OverrideCustomUploader: the custom uploader (by its place in the list) this task uploads
    /// to instead of the chosen one.
    pub custom_uploader: Option<usize>,
    /// OverrideScreenshotsFolder: this task's own folder (variables expanded), instead of the
    /// screenshots folder and its sub folder.
    pub screenshots_folder: Option<std::path::PathBuf>,
    /// Highlight the mouse while recording (ScreenRecordMouseHighlighter).
    pub record_highlighter: bool,
    pub system_audio: bool,
    /// The native recorder's audio: the output device (empty: default) and volume, and the
    /// microphone (on, device, volume).
    pub system_audio_device: String,
    pub system_audio_gain: f32,
    pub microphone: bool,
    pub microphone_device: String,
    pub microphone_gain: f32,
    /// ScreenRecordRequireHardwareEncoder.
    pub require_hardware: bool,
    /// ScreenRecordUseNative: false records with ffmpeg and the Screen recording options.
    pub use_native: bool,
    /// ScreenRecordTwoPassEncoding.
    pub two_pass: bool,
    /// CaptureSettings.FFmpegOptions alone, for the ffmpeg recorder.
    pub ffmpeg: TaskDoc,
    /// HDRScreenshotColorCorrection.
    pub hdr_correction: bool,
    /// ScreenRecordHDRToneMapping.
    pub hdr_tone_mapping: bool,
    /// The camera overlay, when it is on.
    pub camera: Option<lx_platform::os::camera::CameraOptions>,
    pub name_pattern: String,
    /// The name pattern of window captures.
    pub name_pattern_window: String,
    /// The region capture options.
    pub region: crate::overlay::RegionOpts,
    /// The screen colour picker's options.
    pub picker: crate::overlay::PickerOpts,
    /// The pre-configured region ("X, Y, Width, Height").
    pub custom_region: lx_core::Rect,
    /// The pre-configured window's title (CaptureCustomWindow).
    pub custom_window: String,
    /// "Save image to file as...".
    pub save_as: bool,
    /// "Perform actions": the active actions, run on the saved file in order.
    pub actions: Vec<crate::pipeline::ExternalProgram>,
    /// ImageSettings.FileExistAction: Ask, Overwrite, UniqueName or Cancel.
    pub file_exist: String,
}

impl TaskView {
    pub fn of(doc: &TaskDoc) -> Self {
        let ac = doc.flags("AfterCaptureJob");
        let au = doc.flags("AfterUploadJob");
        let has = |f: &str| ac.contains(&f);
        let format = doc.str("ImageSettings.ImageFormat");
        Self {
            copy_image: has("CopyImageToClipboard"),
            save: has("SaveImageToFile"),
            upload: has("UploadImageToHost"),
            open_editor: has("AnnotateImage"),
            pin: has("PinToScreen"),
            print: has("SendImageToPrinter"),
            copy_text: has("DoOCR"),
            copy_file: has("CopyFileToClipboard"),
            copy_path: has("CopyFilePathToClipboard"),
            show_in_folder: has("ShowInExplorer"),
            beautify: has("BeautifyImage"),
            image_effects: has("AddImageEffects"),
            effects_window: doc.bool("ImageSettings.ShowImageEffectsWindowAfterCapture"),
            effects_region_only: doc.bool("ImageSettings.ImageEffectOnlyRegionCapture"),
            effects_random: doc.bool("ImageSettings.UseRandomImageEffect"),
            copy_folder: has("CopyFolderPathToClipboard"),
            delete_file: has("DeleteFile"),
            analyze_image: has("AnalyzeImage"),
            scan_qr: has("ScanQRCode"),
            use_shortener: au.contains(&"UseURLShortener"),
            share_url: au.contains(&"ShareURL"),
            show_qr: au.contains(&"ShowQRCode"),
            save_thumbnail: has("SaveThumbnailImageToFile"),
            thumbnail: crate::services::ThumbSpec {
                width: doc.num("ImageSettings.ThumbnailWidth").clamp(0.0, 10000.0) as u32,
                height: doc.num("ImageSettings.ThumbnailHeight").clamp(0.0, 10000.0) as u32,
                name: doc.str("ImageSettings.ThumbnailName").to_string(),
                check_size: doc.bool("ImageSettings.ThumbnailCheckSize"),
            },
            copy_link: au.contains(&"CopyURLToClipboard"),
            open_link: au.contains(&"OpenURL"),
            show_card: doc.bool("GeneralSettings.ShowToastNotificationAfterTaskCompleted"),
            card_seconds: doc.num("GeneralSettings.ToastWindowDuration").clamp(0.0, 60.0) as f32,
            toast: crate::toast::ToastConfig::of(doc),
            record_bar: doc.bool("CaptureSettings.ScreenRecordShowBar"),
            after_capture_window: has("ShowAfterCaptureWindow"),
            quick_task_menu: has("ShowQuickTaskMenu"),
            start_delay: doc.bool("CaptureSettings.ScreenRecordStartDelayEnabled").then(|| doc.num("CaptureSettings.ScreenRecordStartDelay").clamp(0.0, 3600.0) as f32).filter(|d| *d > 0.0),
            // ShareX: a duration of 0 means no limit.
            fixed_duration: doc.bool("CaptureSettings.ScreenRecordFixedDuration").then(|| doc.num("CaptureSettings.ScreenRecordDuration").min(86400.0) as f32).filter(|d| *d > 0.0),
            bitrate_kbps: doc.num("CaptureSettings.ScreenRecordVideoBitrate").clamp(100.0, 200000.0) as u32,
            show_timer: doc.bool("CaptureSettings.ScreenRecordShowTimer"),
            button_labels: doc.bool("CaptureSettings.ScreenRecordShowButtonLabels"),
            ask_abort: doc.bool("CaptureSettings.ScreenRecordAskConfirmationOnAbort"),
            image: image_save(doc),
            jpeg: format.eq_ignore_ascii_case("JPEG"),
            auto_jpeg: format.eq_ignore_ascii_case("PNG") && doc.bool("ImageSettings.ImageAutoUseJPEG"),
            jpeg_quality: doc.num("ImageSettings.ImageJPEGQuality").clamp(1.0, 100.0) as u8,
            auto_jpeg_kb: doc.num("ImageSettings.ImageAutoUseJPEGSize").clamp(1.0, u32::MAX as f64) as u32,
            show_cursor: doc.bool("CaptureSettings.ShowCursor"),
            client_area: doc.bool("CaptureSettings.CaptureClientArea"),
            hide_taskbar: doc.bool("CaptureSettings.CaptureAutoHideTaskbar"),
            hide_desktop_icons: doc.bool("CaptureSettings.CaptureAutoHideDesktopIcons"),
            transparent: doc.bool("CaptureSettings.CaptureTransparent"),
            shadow: doc.bool("CaptureSettings.CaptureShadow"),
            shadow_offset: doc.num("CaptureSettings.CaptureShadowOffset").clamp(0.0, 100.0) as i32,
            max_name: doc.num("AdvancedSettings.NamePatternMaxLength").max(0.0) as usize,
            max_title: doc.num("AdvancedSettings.NamePatternMaxTitleLength").max(0.0) as usize,
            time_zone: doc.bool("UploadSettings.UseCustomTimeZone").then(|| doc.get("UploadSettings.CustomTimeZone").and_then(|z| z.get("Id")).and_then(serde_json::Value::as_str).unwrap_or("UTC").to_string()),
            result: ResultOpts {
                regex: doc.bool("UploadSettings.URLRegexReplace").then(|| (doc.str("UploadSettings.URLRegexReplacePattern").to_string(), doc.str("UploadSettings.URLRegexReplaceReplacement").to_string())),
                force_https: doc.bool("AdvancedSettings.ResultForceHTTPS"),
                auto_shorten: doc.num("AdvancedSettings.AutoShortenURLLength").max(0.0) as usize,
                clipboard_format: doc.str("AdvancedSettings.ClipboardContentFormat").to_string(),
                open_format: doc.str("AdvancedSettings.OpenURLFormat").to_string(),
                toast_format: doc.str("AdvancedSettings.BalloonTipContentFormat").to_string(),
                clear_clipboard: doc.bool("AdvancedSettings.AutoClearClipboard"),
            },
            sound_capture: doc.bool("GeneralSettings.PlaySoundAfterCapture"),
            sound_upload: doc.bool("GeneralSettings.PlaySoundAfterUpload"),
            sound_action: doc.bool("GeneralSettings.PlaySoundAfterAction"),
            custom_sounds: ["Capture", "TaskCompleted", "ActionCompleted", "Error"].map(|k| {
                let path = doc.str(&format!("GeneralSettings.Custom{k}SoundPath")).trim().to_string();
                (doc.bool(&format!("GeneralSettings.UseCustom{k}Sound")) && !path.is_empty()).then(|| std::path::PathBuf::from(path))
            }),
            delay_s: doc.num("CaptureSettings.ScreenshotDelay").clamp(0.0, 60.0) as f32,
            // The recorder takes up to 120.
            fps: (doc.num("CaptureSettings.ScreenRecordFPS") as u32).clamp(1, 120),
            gif_fps: (doc.num("CaptureSettings.GIFFPS") as u32).clamp(1, 60),
            record_cursor: doc.bool("CaptureSettings.ScreenRecordShowCursor"),
            record_highlighter: doc.bool("CaptureSettings.ScreenRecordMouseHighlighter"),
            custom_uploader: doc.bool("OverrideCustomUploader").then(|| doc.num("CustomUploaderIndex").max(0.0) as usize),
            screenshots_folder: (doc.bool("OverrideScreenshotsFolder") && !doc.str("ScreenshotsFolder").trim().is_empty()).then(|| std::path::PathBuf::from(crate::pipeline::expand_folder_vars(doc.str("ScreenshotsFolder").trim()))),
            system_audio: doc.bool("CaptureSettings.ScreenRecordSystemAudio"),
            system_audio_device: doc.str("CaptureSettings.ScreenRecordSystemAudioDeviceId").to_string(),
            system_audio_gain: doc.get("CaptureSettings.ScreenRecordSystemAudioGain").and_then(serde_json::Value::as_f64).unwrap_or(1.0).clamp(0.0, 4.0) as f32,
            microphone: doc.bool("CaptureSettings.ScreenRecordMicrophone"),
            microphone_device: doc.str("CaptureSettings.ScreenRecordMicrophoneDeviceId").to_string(),
            camera: doc.bool("CaptureSettings.ScreenRecordCamera").then(|| {
                let s = |k: &str| doc.str(&format!("CaptureSettings.ScreenRecordCamera{k}")).to_string();
                let n = |k: &str| doc.num(&format!("CaptureSettings.ScreenRecordCamera{k}"));
                lx_platform::os::camera::CameraOptions {
                    device: Some(s("DeviceId")).filter(|d| !d.is_empty()),
                    size: match s("Resolution").as_str() {
                        "Size640x480" => (640, 480),
                        "Size1920x1080" => (1920, 1080),
                        _ => (1280, 720),
                    },
                    fps: n("FPS").clamp(1.0, 60.0) as u32,
                    corner: match s("Position").as_str() {
                        "TopLeft" => 0,
                        "TopRight" => 1,
                        "BottomLeft" => 2,
                        _ => 3,
                    },
                    circle: s("Shape") == "Circle",
                    width_percent: n("WidthPercent").clamp(5.0, 50.0) as u32,
                    margin: n("Margin").clamp(0.0, 1000.0) as u32,
                }
            }),
            require_hardware: doc.bool("CaptureSettings.ScreenRecordRequireHardwareEncoder"),
            hdr_tone_mapping: doc.bool("CaptureSettings.ScreenRecordHDRToneMapping"),
            hdr_correction: doc.bool("CaptureSettings.HDRScreenshotColorCorrection"),
            use_native: doc.bool("CaptureSettings.ScreenRecordUseNative"),
            two_pass: doc.bool("CaptureSettings.ScreenRecordTwoPassEncoding"),
            ffmpeg: {
                let mut f = TaskDoc::default();
                if let Some(v) = doc.get("CaptureSettings.FFmpegOptions") {
                    f.set("CaptureSettings.FFmpegOptions", v.clone());
                }
                f
            },
            microphone_gain: doc.get("CaptureSettings.ScreenRecordMicrophoneGain").and_then(serde_json::Value::as_f64).unwrap_or(1.0).clamp(0.0, 4.0) as f32,
            name_pattern: doc.str("UploadSettings.NameFormatPattern").to_string(),
            name_pattern_window: doc.str("UploadSettings.NameFormatPatternActiveWindow").to_string(),
            region: crate::overlay::RegionOpts::of(doc),
            picker: crate::overlay::PickerOpts::of(doc),
            custom_region: parse_rect(doc.str("CaptureSettings.CaptureCustomRegion")),
            custom_window: doc.str("CaptureSettings.CaptureCustomWindow").to_string(),
            save_as: has("SaveImageToFileWithDialog"),
            file_exist: doc.str("ImageSettings.FileExistAction").to_string(),
            actions: if has("PerformActions") {
                doc.get("ExternalPrograms").and_then(|v| v.as_array()).map(|a| a.iter().map(crate::pipeline::ExternalProgram::of).filter(|p| p.active).collect()).unwrap_or_default()
            } else {
                Vec::new()
            },
        }
    }
}

/// ImageSettings as TaskHelpers.PrepareImage reads them.
pub fn image_save(doc: &TaskDoc) -> crate::services::ImageSave {
    use lx_core::imagetools::convert::{Depth, Format, GifQuality, Options, PngFilter, Subsampling};
    let s = |k: &str| doc.str(&format!("ImageSettings.{k}")).to_string();
    let n = |k: &str| doc.num(&format!("ImageSettings.{k}"));
    let format = match s("ImageFormat").as_str() {
        "JPEG" => Format::Jpeg,
        "WebP" => Format::Webp,
        "GIF" => Format::Gif,
        "BMP" => Format::Bmp,
        _ => Format::Png,
    };
    let depth = |v: String| match v.as_str() {
        "Bit32" => Depth::Bit32,
        "Bit24" => Depth::Bit24,
        _ => Depth::Automatic,
    };
    let webp_lossless = doc.bool("ImageSettings.ImageWebPLossless");
    let opts = Options {
        format,
        // Lossy WebP takes its own quality; JPEG the JPEG quality.
        quality: if format == Format::Webp { n("ImageWebPQuality") } else { n("ImageJPEGQuality") }.clamp(0.0, 100.0) as u8,
        webp_lossless,
        webp_effort: n("ImageWebPCompressionEffort").clamp(0.0, 100.0) as u8,
        png_level: n("ImagePNGCompressionLevel").clamp(0.0, 9.0) as u8,
        png_filter: match s("ImagePNGFilter").as_str() {
            "NoFilters" | "None" => PngFilter::None,
            "Sub" => PngFilter::Sub,
            "Up" => PngFilter::Up,
            "Avg" => PngFilter::Average,
            "Paeth" => PngFilter::Paeth,
            _ => PngFilter::Automatic,
        },
        png_depth: depth(s("ImagePNGBitDepth")),
        bmp_depth: depth(s("ImageBMPBitDepth")),
        subsampling: match s("ImageJPEGSubsampling").as_str() {
            "Downsample422" => Subsampling::S422,
            "Downsample444" => Subsampling::S444,
            _ => Subsampling::S420,
        },
        gif_quality: match s("ImageGIFQuality").as_str() {
            "Default" => GifQuality::Default,
            "Bit8" => GifQuality::Bit8,
            "Bit4" => GifQuality::Bit4,
            "Grayscale" => GifQuality::Grayscale,
            _ => GifQuality::Adaptive,
        },
        background: [255, 255, 255],
    };
    let auto = doc.bool("ImageSettings.ImageAutoUseJPEG") && format != Format::Jpeg;
    crate::services::ImageSave { opts, auto_jpeg: auto.then(|| n("ImageAutoUseJPEGSize").max(0.0) as u64 * 1000), auto_quality: doc.bool("ImageSettings.ImageAutoJPEGQuality") }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn all_paths(v: &Value, prefix: &str, out: &mut Vec<String>) {
        if let Some(o) = v.as_object() {
            for (k, x) in o {
                let p = if prefix.is_empty() { k.clone() } else { format!("{prefix}.{k}") };
                out.push(p.clone());
                all_paths(x, &p, out);
            }
        }
    }

    #[test]
    fn every_honoured_field_exists_in_sharex_defaults() {
        let mut paths = Vec::new();
        all_paths(sharex_defaults(), "", &mut paths);
        for p in HONOURED {
            assert!(paths.iter().any(|x| x == p), "{p} is not a ShareX TaskSettings field");
        }
    }

    #[test]
    fn the_parity_checklist_lists_the_after_tasks_lawyerx_does() {
        let text = std::fs::read_to_string(std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../tools/parity.ps1")).unwrap();
        let list = |name: &str| -> Vec<String> {
            let line = text.lines().find(|l| l.starts_with(&format!("${name} = "))).unwrap();
            let mut v: Vec<String> = line.split_once(" = ").unwrap().1.split(',').map(|n| n.trim().trim_matches('\'').to_string()).collect();
            v.sort();
            v
        };
        let sorted = |v: &[&str]| -> Vec<String> {
            let mut v: Vec<String> = v.iter().map(|s| s.to_string()).collect();
            v.sort();
            v
        };
        assert_eq!(list("after_capture"), sorted(AFTER_CAPTURE_DONE), "update $after_capture in tools/parity.ps1");
        assert_eq!(list("after_upload"), sorted(AFTER_UPLOAD_DONE), "update $after_upload in tools/parity.ps1");
    }

    #[test]
    fn defaults_read_as_sharex_sets_them() {
        let v = TaskView::of(&TaskDoc::default());
        assert!(v.copy_image && v.save && !v.upload && v.copy_link && v.show_cursor && v.show_card);
        assert_eq!((v.jpeg_quality, v.fps, v.gif_fps), (90, 30, 15));
    }

    #[test]
    fn flags_keep_enum_order() {
        let mut d = TaskDoc::default();
        d.set_flag("AfterCaptureJob", AFTER_CAPTURE, "PinToScreen", true);
        assert_eq!(d.str("AfterCaptureJob"), "CopyImageToClipboard, PinToScreen, SaveImageToFile");
        d.set_flag("AfterCaptureJob", AFTER_CAPTURE, "CopyImageToClipboard", false);
        d.set_flag("AfterCaptureJob", AFTER_CAPTURE, "PinToScreen", false);
        d.set_flag("AfterCaptureJob", AFTER_CAPTURE, "SaveImageToFile", false);
        assert_eq!(d.str("AfterCaptureJob"), "None");
    }

    #[test]
    fn the_newer_after_tasks_are_read_and_analyze_saves_the_file() {
        let mut d = TaskDoc::default();
        d.set("AfterCaptureJob", "AnalyzeImage, ScanQRCode");
        d.set("AfterUploadJob", "UseURLShortener, ShareURL, ShowQRCode");
        let v = TaskView::of(&d);
        assert!(v.analyze_image && v.scan_qr && v.use_shortener && v.share_url && v.show_qr);
        assert!(!v.save, "not saved by its own flag");
        let t = crate::settings::Tasks::of(&v, None);
        assert!(t.save, "Analyze image needs the file, as ShareX");
        assert!(t.analyze_image && t.scan_qr && t.use_shortener && t.share_url && t.show_qr);
    }

    #[test]
    fn a_hotkey_takes_only_the_sections_it_does_not_override() {
        let mut defaults = TaskDoc::default();
        defaults.set("CaptureSettings.ShowCursor", false);
        defaults.set("AfterCaptureJob", "PinToScreen");
        let mut own = TaskDoc::default();
        own.set("UseDefaultAfterCaptureJob", false);
        own.set("AfterCaptureJob", "DoOCR");
        own.set("CaptureSettings.ShowCursor", true);
        let e = effective(&own, &defaults);
        assert_eq!(e.str("AfterCaptureJob"), "DoOCR", "its own after capture tasks");
        assert!(!e.bool("CaptureSettings.ShowCursor"), "capture settings from the defaults");
        assert!(!using_defaults(&own) && using_defaults(&TaskDoc::default()));
        // Stored as ShareX stores it: inherited sections left out.
        let c = cleaned(&own);
        assert!(c.0.get("CaptureSettings").is_none() && c.0.get("AfterCaptureJob").is_some());
    }

    #[test]
    fn setting_inside_a_null_section_starts_from_defaults() {
        let mut d = TaskDoc(serde_json::json!({ "CaptureSettings": null }));
        d.set("CaptureSettings.ShowCursor", false);
        assert!(!d.bool("CaptureSettings.ShowCursor"));
        assert_eq!(d.num("CaptureSettings.GIFFPS"), 15.0, "the rest of the section keeps ShareX's defaults");
    }
}
