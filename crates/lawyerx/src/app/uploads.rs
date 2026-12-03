//! The app's side of ShareX's upload windows (crate::uploadwins): opening them with their own
//! window attributes, the questions upload threads ask, the menu and hotkey commands that open
//! them, and what the windows request.

use super::*;
use crate::customuploaders::Type;
use crate::uploadwins::{UpCmd, UpRequest, Win};
use std::path::PathBuf;

impl App {
    /// Upload threads ask their questions through the event loop.
    #[allow(clippy::result_large_err)]
    pub(super) fn install_prompts(&self) {
        let proxy = self.proxy.clone();
        crate::prompt::install(move |p| {
            proxy.send_event(UserEvent::Ask(Box::new(p))).map_err(|e| match e.0 {
                UserEvent::Ask(p) => *p,
                _ => unreachable!("only questions are sent here"),
            })
        });
    }

    pub(super) fn on_ask(&mut self, el: &ActiveEventLoop, p: crate::prompt::Pending) {
        self.dialogs.up.ask(p, &self.settings);
        self.open_upload_windows(el);
    }

    /// Opens the windows the upload windows asked for, and uploads what was dropped.
    pub(super) fn open_upload_windows(&mut self, el: &ActiveEventLoop) {
        for w in std::mem::take(&mut self.dialogs.up.open) {
            self.open_upload_window(el, w);
        }
        let dropped = std::mem::take(&mut self.dialogs.up.dropped);
        if !dropped.is_empty() {
            // UploadManager.UploadFile(string[]): asked first when more than ten.
            self.upload_files(dropped);
        }
    }

    /// The drop window: borderless, its size and corner from the settings (DD.cs:57-122).
    fn place_drop_window(&mut self, id: WindowId) {
        let Some(d) = self.dialogs.up.drop.as_ref() else { return };
        let Some(win) = self.wins.get(&id) else { return };
        let monitors = self.gfx.as_ref().map(|g| g.monitors()).unwrap_or_default();
        let Some(m) = monitors.iter().find(|m| m.primary).or(monitors.first()) else { return };
        let area = wins::work_area_at(lx_core::Point::new(m.rect.x + m.rect.w / 2, m.rect.y + m.rect.h / 2)).unwrap_or(m.rect);
        let px = (d.settings.size * m.scale).round() as i32;
        let (x, y) = crate::dragdrop::position(&d.settings.alignment, (area.x, area.y, area.w, area.h), px, d.settings.offset);
        win.window.set_decorations(false);
        win.window.set_min_inner_size(Some(PhysicalSize::new(px as u32, px as u32)));
        let _ = win.window.request_inner_size(PhysicalSize::new(px as u32, px as u32));
        win.window.set_outer_position(PhysicalPosition::new(x, y));
    }

    /// A file is dragged over (or away from) a window.
    pub(super) fn drag_hover(&mut self, id: WindowId, over: bool) {
        if self.wins.get(&id).is_some_and(|w| w.kind == WinKind::Dialog(Dialog::Upload(Win::DragDrop))) {
            if let Some(d) = self.dialogs.up.drop.as_mut() {
                d.hovered = over;
            }
            if let Some(w) = self.wins.get(&id) {
                w.window.request_redraw();
            }
        }
    }

    pub(super) fn open_upload_window(&mut self, el: &ActiveEventLoop, w: Win) {
        let d = Dialog::Upload(w);
        if let Some(id) = self.dialog_window(d) {
            // Already open: show its new content (ShareX's single-instance windows do).
            if let Some(win) = self.wins.get(&id) {
                win.window.set_title(&self.dialogs.up.title(w));
                win.window.set_minimized(false);
                win.window.focus_window();
                win.window.request_redraw();
            }
            return;
        }
        let a = crate::uploadwins::attrs(w);
        let title = self.dialogs.up.title(w);
        let Some(id) = self.open_app_window_with(el, WinKind::Dialog(d), &title, a.size, a.min, a.activate) else {
            // No window: a waiting question gets its "closed" answer rather than waiting forever.
            self.upload_closed(w);
            return;
        };
        if let Some(win) = self.wins.get(&id) {
            win.window.set_resizable(a.resizable);
            if !a.maximize {
                win.window.set_enabled_buttons(winit::window::WindowButtons::CLOSE | winit::window::WindowButtons::MINIMIZE);
            }
            if a.topmost {
                win.window.set_window_level(WindowLevel::AlwaysOnTop);
            }
            if !a.taskbar {
                use winit::platform::windows::WindowExtWindows;
                win.window.set_skip_taskbar(true);
            }
        }
        if w == Win::DragDrop {
            self.place_drop_window(id);
        }
        if a.activate {
            self.show_new(id);
        } else {
            self.render(id);
            if let Some(win) = self.wins.get(&id) {
                win.window.set_visible(true);
            }
        }
    }

    /// An upload window closed (title bar, Escape or a button).
    pub(super) fn upload_closed(&mut self, w: Win) {
        self.dialogs.up.closed(w, &mut self.settings);
        self.upload_requests();
    }

    fn upload_requests(&mut self) {
        for r in std::mem::take(&mut self.dialogs.up.requests) {
            self.upload_request(r);
        }
        if !self.dialogs.up.open.is_empty() {
            let _ = self.proxy.send_event(UserEvent::Wake);
        }
    }

    /// Remembers what the task of capture `seq` asks of the upload windows.
    pub(super) fn note_upload_task(&mut self, seq: u64, workflow: Option<&crate::settings::Workflow>) {
        let flags = match workflow {
            Some(w) if w.custom() => {
                let doc = self.settings.row_doc(w);
                crate::uploadwins::TaskFlags {
                    before_upload: doc.flags("AfterCaptureJob").contains(&"ShowBeforeUploadWindow"),
                    after_upload: doc.flags("AfterUploadJob").contains(&"ShowAfterUploadWindow"),
                    auto_close: doc.bool("AdvancedSettings.AutoCloseAfterUploadForm"),
                }
            }
            _ => crate::uploadwins::flags_of(&self.settings),
        };
        self.dialogs.up.note_task(seq, flags);
    }

    pub(super) fn upload_cmd(&mut self, el: &ActiveEventLoop, c: UpCmd) {
        match c {
            UpCmd::Choose(t, name) => {
                crate::customuploaders::set_selected(&mut self.settings, t, Some(name));
                self.settings_changed();
                return;
            }
            UpCmd::Folder => {
                let start = self.settings.save_dir();
                if let Some(dir) = wins::pick_folder(self.owner_hwnd(), "LawyerX - Folder upload", Some(&start)) {
                    let mut files = Vec::new();
                    collect_files(&dir, &mut files);
                    self.upload_files(files);
                }
            }
            UpCmd::ClipboardMain if !self.settings.app_doc().bool("ShowClipboardContentViewer") => self.run_cmd(el, Cmd::UploadClipboard),
            UpCmd::ClipboardMain | UpCmd::ClipboardViewer => {
                let content = crate::clipupload::Content::pick(os::clipboard::get_image(), os::clipboard::get_text(), os::clipboard::get_files());
                self.dialogs.up.open_clipboard(content, c == UpCmd::ClipboardMain);
            }
            UpCmd::Text => self.dialogs.up.open_text(os::clipboard::get_text()),
            UpCmd::Url | UpCmd::Shorten => self.dialogs.up.open_url(c == UpCmd::Shorten, os::clipboard::get_text()),
            UpCmd::DragDrop => self.dialogs.up.open_drop(&self.settings),
        }
        self.open_upload_windows(el);
    }

    pub(super) fn upload_request(&mut self, r: UpRequest) {
        match r {
            UpRequest::Close(w) => {
                if let Some(id) = self.dialog_window(Dialog::Upload(w)) {
                    self.close_window(id);
                }
            }
            UpRequest::Resize(w, (cw, ch)) => {
                if let Some(win) = self.dialog_window(Dialog::Upload(w)).and_then(|id| self.wins.get(&id)) {
                    let size = winit::dpi::LogicalSize::new(cw as f64, ch as f64);
                    win.window.set_min_inner_size(Some(size));
                    let _ = win.window.request_inner_size(size);
                }
            }
            UpRequest::MoveWindow(w) => {
                if let Some(win) = self.dialog_window(Dialog::Upload(w)).and_then(|id| self.wins.get(&id)) {
                    let _ = win.window.drag_window();
                }
            }
            UpRequest::UploadFiles(files) => {
                for f in files {
                    self.upload_one_file(f);
                }
            }
            UpRequest::UploadText(text) => match crate::customuploaders::destination_for(&self.settings, Type::Text).cloned() {
                Some(dest) => self.upload_text(dest, text, "Text upload"),
                None => self.open_custom_uploaders(),
            },
            UpRequest::UploadImage(bitmap) => self.upload_image(bitmap),
            UpRequest::Shorten(url) => self.shorten(url),
            UpRequest::DownloadUpload(url) => self.download_upload(url),
            UpRequest::CopyText(t) => {
                os::clipboard::set_text(&t);
            }
            UpRequest::CopyImage(b) => {
                os::clipboard::set_image(b);
            }
            UpRequest::Open(u) => wins::shell_open(std::path::Path::new(&u)),
            UpRequest::ShowInFolder(p) => wins::reveal_in_folder(&p),
            UpRequest::SaveSettings => self.settings_changed(),
            UpRequest::OpenCustomUploaders => self.open_custom_uploaders(),
            UpRequest::ImportUploaders => self.import_uploaders(),
            UpRequest::ExportUploader(i) => self.export_uploader(i),
            UpRequest::ExportAllUploaders => self.export_all_uploaders(),
            UpRequest::Test(t, i, text) => self.test_uploader(t, i, text),
            UpRequest::TestDone(record, view) => {
                let c = &mut self.dialogs.up.custom;
                c.testing = false;
                c.status = if record.is_error() { "Test failed.".into() } else { "Test completed.".into() };
                c.last_response = view;
                self.dialogs.up.open_response(*record);
                self.redraw_dialogs();
            }
            UpRequest::Notice(n) => log::warn!("{n}"),
        }
        if !self.dialogs.up.open.is_empty() {
            let _ = self.proxy.send_event(UserEvent::Wake);
        }
    }

    /// A request from a background step (a test, a download).
    pub(super) fn upload_reply(&mut self, el: &ActiveEventLoop, r: UpRequest) {
        match r {
            UpRequest::Notice(n) => {
                log::warn!("{n}");
                self.show_notice(el, n);
            }
            r => self.upload_request(r),
        }
        self.open_upload_windows(el);
    }

    /// Custom uploader settings, when there is nowhere to upload to (as the other entry points do).
    fn open_custom_uploaders(&mut self) {
        self.pending_cmds.push(Cmd::Dialog(Dialog::CustomUploaders));
        let _ = self.proxy.send_event(UserEvent::Wake);
    }

    /// Files to upload: confirmed first when there are more than ten.
    pub(super) fn upload_files(&mut self, files: Vec<PathBuf>) {
        self.dialogs.up.upload_files(files, &self.settings);
        self.upload_requests();
    }

    /// One file, to the custom uploader for its kind (ShareX's FindDataType).
    fn upload_one_file(&mut self, path: PathBuf) {
        let name = path.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
        let t = match crate::prompt::DataKind::of_name(&name) {
            crate::prompt::DataKind::Image => Type::Image,
            crate::prompt::DataKind::Text => Type::Text,
            _ => Type::File,
        };
        match crate::customuploaders::destination_for(&self.settings, t).cloned() {
            Some(dest) => {
                self.upload_path(dest, path.clone());
                self.dialogs.up.note_path(self.capture_seq, path);
            }
            None => self.open_custom_uploaders(),
        }
    }

    /// An image from the clipboard viewer: an image task with the upload (UploadManager.ProcessImageUpload).
    fn upload_image(&mut self, bitmap: Arc<lx_core::Bitmap>) {
        let Some(dest) = self.settings.upload_destination().cloned() else {
            self.open_custom_uploaders();
            return;
        };
        let rect = Rect::new(0, 0, bitmap.width() as i32, bitmap.height() as i32);
        let capture = Capture { bitmap, rect, app: String::new(), title: "Clipboard".into() };
        self.capture_seq += 1;
        let save_dir = self.settings.task().save.then(|| self.settings.save_dir());
        self.service(Job::Add { seq: self.capture_seq, capture: capture.clone(), save_dir, clipboard_generation: None, remember: self.settings.app().history, index_text: self.settings.app().index_text, upload: Some(dest), format: self.settings.save_format(), actions: Vec::new(), save_as: None });
        self.pending_upload = true;
        self.pending_toast = Some((capture, false));
        let _ = self.proxy.send_event(UserEvent::Wake);
    }

    /// UploadManager.ShortenURL: the URL goes to the URL shortener as `{input}`.
    fn shorten(&mut self, url: String) {
        let Some(dest) = crate::customuploaders::destination_for(&self.settings, Type::Shortener).cloned() else {
            self.open_custom_uploaders();
            return;
        };
        self.capture_seq += 1;
        self.dialogs.up.note_shorten(self.capture_seq);
        self.service(Job::UploadBytes { seq: self.capture_seq, name: String::new(), mime: "text/plain", bytes: url.into_bytes(), dest });
        let blank = Capture { bitmap: Arc::new(lx_core::Bitmap::filled(180, 100, [32, 32, 32, 255])), rect: Rect::new(0, 0, 180, 100), app: String::new(), title: "Shorten URL".into() };
        self.pending_upload = true;
        self.pending_toast = Some((blank, false));
        let _ = self.proxy.send_event(UserEvent::Wake);
    }

    /// UploadManager.DownloadAndUploadFile: saved in the screenshots folder, then uploaded.
    fn download_upload(&mut self, url: String) {
        let dir = self.settings.save_dir();
        let action = self.settings.task_doc().str("ImageSettings.FileExistAction").to_string();
        let proxy = self.proxy.clone();
        let _ = std::thread::Builder::new().name("lx-download".into()).spawn(move || {
            let r = match crate::urlupload::download_to(&url, &dir, &action) {
                Ok(Some(path)) => UpRequest::UploadFiles(vec![path]),
                Ok(None) => return,
                Err(e) => UpRequest::Notice(e),
            };
            let _ = proxy.send_event(UserEvent::Service(Reply::Upload(r)));
        });
    }

    /// Import... in Custom uploader settings (and the old Import entry point): each file is added.
    pub(super) fn import_uploaders(&mut self) {
        let owner = self.owner_hwnd();
        let Some(path) = wins::pick_file(owner, "Import custom uploaders", "ShareX custom uploader", "*.sxcu") else { return };
        self.import_sxcu_files(vec![path]);
    }

    fn import_sxcu_files(&mut self, paths: Vec<PathBuf>) {
        let mut imported = 0;
        for path in paths.into_iter().filter(|p| p.extension().is_some_and(|e| e.eq_ignore_ascii_case("sxcu"))) {
            match std::fs::read_to_string(&path).map_err(|e| e.to_string()).and_then(|t| lx_core::upload::import_sxcu(&t).map_err(|e| e.to_string())) {
                Ok((mut dest, warnings)) => {
                    // Uploaders are chosen by name: one without a name is named after its file.
                    if dest.name.trim().is_empty() {
                        dest.name = path.file_stem().map(|s| s.to_string_lossy().into_owned()).unwrap_or_default();
                    }
                    if !warnings.is_empty() {
                        log::warn!("{}: not everything is supported: {}", path.display(), warnings.join("; "));
                    }
                    self.settings.destinations.push(dest);
                    imported += 1;
                }
                Err(e) => self.dialogs.up.custom.status = e,
            }
        }
        if imported > 0 {
            self.dialogs.up.custom.select(Some(self.settings.destinations.len() - 1));
            self.dialogs.up.custom.status = format!("Imported {imported} custom uploader(s).");
            self.settings_changed();
        }
        self.redraw_dialogs();
    }

    fn export_uploader(&mut self, i: usize) {
        let Some(d) = self.settings.destinations.get(i).cloned() else {
            self.dialogs.up.custom.status = "Select a custom uploader to export.".into();
            return;
        };
        let text = match crate::customuploaders::export_sxcu(&d) {
            Ok(t) => t,
            Err(e) => {
                self.dialogs.up.custom.status = e.into();
                return;
            }
        };
        let name = format!("{}.sxcu", crate::customuploaders::title_of(&d));
        let Some(path) = wins::save_file(self.owner_hwnd(), "Export custom uploader", &name, None, &[("ShareX custom uploader", "*.sxcu")], 0, "sxcu") else { return };
        self.dialogs.up.custom.status = match std::fs::write(&path, text) {
            Ok(()) => format!("Exported {}.", crate::customuploaders::title_of(&d)),
            Err(e) => e.to_string(),
        };
        self.redraw_dialogs();
    }

    fn export_all_uploaders(&mut self) {
        let Some(dir) = wins::pick_folder(self.owner_hwnd(), "Export all custom uploaders", None) else { return };
        let mut n = 0;
        for d in &self.settings.destinations {
            let name = crate::urlupload::sanitize(&format!("{}.sxcu", crate::customuploaders::title_of(d)));
            // ShareX writes every uploader, whatever it holds (CUVM:346-357).
            let text = crate::customuploaders::export_sxcu(d).unwrap_or_else(|_| crate::customuploaders::export_sxcu(&lx_core::upload::Destination { url: if d.url.is_empty() { " ".into() } else { d.url.clone() }, destination_types: if d.destination_types.is_empty() { vec!["None".into()] } else { d.destination_types.clone() }, ..d.clone() }).unwrap_or_default());
            if std::fs::write(dir.join(name), text).is_ok() {
                n += 1;
            }
        }
        self.dialogs.up.custom.status = format!("Exported {n} custom uploader(s).");
        self.redraw_dialogs();
    }

    /// A Custom uploader test, on a worker thread; its answer opens the Response window.
    fn test_uploader(&mut self, t: Type, i: usize, text: Option<String>) {
        let Some(dest) = self.settings.destinations.get(i).cloned() else { return };
        let c = &mut self.dialogs.up.custom;
        if c.testing {
            return;
        }
        c.testing = true;
        c.select(Some(i));
        c.status = format!("Testing {}...", crate::customuploaders::title_of(&dest));
        let proxy = self.proxy.clone();
        let _ = std::thread::Builder::new().name("lx-upload-test".into()).spawn(move || {
            let (record, view) = crate::uploadwins::run_test(t, &dest, text.as_deref());
            let _ = proxy.send_event(UserEvent::Service(Reply::Upload(UpRequest::TestDone(Box::new(record), view))));
        });
        self.redraw_dialogs();
    }

    /// Files dropped on a window.
    pub(super) fn dropped_file(&mut self, id: WindowId, path: PathBuf) {
        let Some(kind) = self.wins.get(&id).map(|w| w.kind.clone()) else { return };
        if kind == WinKind::Dialog(Dialog::CustomUploaders) {
            self.import_sxcu_files(vec![path]);
        } else if kind == WinKind::Dialog(Dialog::Upload(Win::DragDrop)) {
            // One event per file: they are uploaded together on the loop's next turn.
            self.dialogs.up.dropped.push(path);
            self.drag_hover(id, false);
            let _ = self.proxy.send_event(UserEvent::Wake);
        }
    }

    /// An upload ended (after its toast was updated): After upload, when the task asks for it.
    pub(super) fn upload_finished(&mut self, el: &ActiveEventLoop, seq: u64, ok: bool) {
        if !ok || !self.dialogs.up.task(seq, &self.settings).after_upload {
            return;
        }
        let Some(mut record) = self.dialogs.up.record_of(seq).cloned() else { return };
        let toast = self.toast.as_ref().filter(|t| t.seq == seq);
        if record.file_path.is_none() {
            record.file_path = toast.and_then(|t| t.saved.clone()).or_else(|| self.dialogs.up.path_of(seq));
        }
        // The local image, else the task's image (AU.cs:166-183).
        let is_image = crate::prompt::DataKind::of_name(&record.file_name) == crate::prompt::DataKind::Image;
        let preview = if is_image {
            record.file_path.as_ref().filter(|p| p.exists()).and_then(|p| os::image::load(p).ok()).map(Arc::new).or_else(|| toast.map(|t| t.capture.bitmap.clone()))
        } else {
            None
        };
        self.dialogs.up.open_after_upload(record, preview, &self.settings);
        self.open_upload_windows(el);
    }

    /// The large file warning or Before upload stopped an upload: the card stops waiting.
    pub(super) fn upload_cancelled(&mut self, seq: u64) {
        // "Delete file locally" still runs: ShareX deletes in the task's finally (WorkerTask.cs:338-342).
        if let Some(p) = self.delete_after_upload.remove(&seq) {
            if let Err(e) = std::fs::remove_file(&p) {
                log::warn!("could not delete {}: {e}", p.display());
            }
        }
        if let Some(t) = self.toast.as_mut().filter(|t| t.seq == seq) {
            t.uploading = false;
            t.deadline = Instant::now() + Duration::from_millis(1500);
            let at = t.deadline;
            if let Some(w) = self.toast_window().and_then(|id| self.wins.get_mut(&id)) {
                w.repaint_at = Some(at);
                w.window.request_redraw();
            }
        }
    }
}

/// Every file under `dir` (Directory.GetFiles with AllDirectories). Links to folders are not
/// followed, so a junction loop cannot recurse forever.
fn collect_files(dir: &std::path::Path, out: &mut Vec<PathBuf>) {
    let Ok(entries) = std::fs::read_dir(dir) else { return };
    let mut entries: Vec<_> = entries.flatten().filter_map(|e| Some((e.path(), e.file_type().ok()?))).collect();
    entries.sort_by(|a, b| a.0.cmp(&b.0));
    for (p, t) in entries {
        if t.is_dir() && !t.is_symlink() {
            collect_files(&p, out);
        } else if p.is_file() {
            out.push(p);
        }
    }
}
