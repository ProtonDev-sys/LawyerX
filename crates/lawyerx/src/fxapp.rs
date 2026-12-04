//! The app's side of ShareX's image effects: opening the Image effects window in its three
//! modes, answering its requests (files, clipboard, save, upload, packages), keeping its presets
//! in the task settings, and the "Add image effects" after capture task (TaskHelpers.cs:755-788,
//! WorkerTask.cs:575-584). A child module of `app`, so it works with the app's own state.

use super::*;
use crate::fxwin::{FxCmd, FxDialog, FxMain, FxRequest, Mode};
use lx_core::effects::{json as fxjson, Ctx, Preset};

/// A capture waiting for the image effects window (editor mode), and how to go on with it.
pub(super) struct Pending {
    capture: Capture,
    since: Instant,
    row: Option<usize>,
    view: crate::tasksettings::TaskView,
    tasks: crate::settings::Tasks,
    /// The name typed in the After capture window ("" for none) and whether it is a window
    /// capture, so the resumed delivery names the file the same way.
    name: String,
    window: bool,
}

#[derive(Default)]
pub(super) struct FxState {
    /// The next capture delivered is a region capture (Region, Last region).
    pub region_next: bool,
    /// Region captures on their way (through the After capture window, say), by image.
    regions: Vec<std::sync::Weak<lx_core::Bitmap>>,
    pending: Option<Pending>,
    /// The effects were applied already: deliver goes on with this image.
    resumed: Option<Arc<lx_core::Bitmap>>,
}

impl App {
    /// The task settings document whose image settings a hotkey row uses.
    fn fx_doc(&self, row: Option<usize>) -> crate::tasksettings::TaskDoc {
        match row.and_then(|i| self.settings.workflows.get(i)) {
            Some(w) if w.custom() => self.settings.row_doc(w),
            _ => self.settings.task_doc().clone(),
        }
    }

    /// The presets and the selected one (ImageSettingsReference).
    fn fx_presets(&self, row: Option<usize>) -> (Vec<Preset>, usize) {
        let doc = self.fx_doc(row);
        let presets = fxjson::presets_from(doc.get("ImageSettings.ImageEffectPresets"));
        let sel = doc.num("ImageSettings.SelectedImageEffectPreset").max(0.0) as usize;
        (presets, sel)
    }

    /// Keeps a window's presets and selection in the settings they came from.
    fn fx_store(&mut self, row: Option<usize>, presets: &[Preset], selected: usize) {
        let json = fxjson::presets_json(presets);
        let own = row.filter(|&i| self.settings.workflows.get(i).is_some_and(|w| w.custom() && w.task.get("UseDefaultImageSettings").and_then(|v| v.as_bool()) == Some(false)));
        let doc = match own {
            Some(i) => &mut self.settings.workflows[i].task,
            None => self.settings.task_mut(),
        };
        doc.set("ImageSettings.ImageEffectPresets", json);
        doc.set("ImageSettings.SelectedImageEffectPreset", selected as u64);
        if let Err(e) = self.settings.save() {
            log::error!("could not save settings: {e}");
        }
    }

    fn fx_open(&mut self, el: &ActiveEventLoop, mut main: FxMain, row: Option<usize>) {
        main.row = row;
        self.dialogs.fx.main = Some(main);
        self.open_dialog(el, Dialog::Effects(FxDialog::Main));
    }

    /// Notes whether a capture entering deliver is a region capture; the key finds it again
    /// after Beautify (ImageEffectOnlyRegionCapture).
    pub(super) fn fx_region_key(&mut self, capture: &Capture) -> usize {
        self.fx.regions.retain(|w| w.strong_count() > 0);
        if std::mem::take(&mut self.fx.region_next) {
            self.fx.regions.push(Arc::downgrade(&capture.bitmap));
        }
        Arc::as_ptr(&capture.bitmap) as usize
    }

    /// The app is closing: an open Image effects window keeps its presets.
    pub(super) fn fx_exit(&mut self) {
        if self.dialogs.fx.main.is_some() {
            self.dialogs.fx.closed(FxDialog::Main);
            self.fx.pending = None;
            if let Some(m) = self.dialogs.fx.finished.take() {
                self.fx_store(m.row, &m.presets, m.preset);
            }
        }
    }

    /// Hotkey rows were reordered or replaced: a row number held here would point elsewhere,
    /// so the presets go to the default task settings instead.
    pub(super) fn fx_forget_rows(&mut self) {
        if let Some(m) = self.dialogs.fx.main.as_mut() {
            m.row = None;
        }
        if let Some(p) = self.fx.pending.as_mut() {
            p.row = None;
        }
    }

    /// A child window owned by the main one and centred on it (ShowDialog(owner)).
    fn fx_child(&mut self, el: &ActiveEventLoop, d: FxDialog) {
        self.open_dialog(el, Dialog::Effects(d));
        let (Some(child), Some(main)) = (self.dialog_window(Dialog::Effects(d)), self.dialog_window(Dialog::Effects(FxDialog::Main))) else { return };
        let (Some(cw), Some(mw)) = (self.wins.get(&child), self.wins.get(&main)) else { return };
        use windows::Win32::UI::WindowsAndMessaging::{SetWindowLongPtrW, GWLP_HWNDPARENT};
        unsafe {
            SetWindowLongPtrW(hwnd_of(&cw.window), GWLP_HWNDPARENT, hwnd_of(&mw.window).0 as isize);
        }
        if let Ok(mp) = mw.window.outer_position() {
            let (ms, cs) = (mw.window.outer_size(), cw.window.outer_size());
            cw.window.set_outer_position(PhysicalPosition::new(mp.x + (ms.width as i32 - cs.width as i32) / 2, mp.y + (ms.height as i32 - cs.height as i32) / 2));
        }
    }

    pub(super) fn effects_cmd(&mut self, el: &ActiveEventLoop, c: FxCmd) {
        match c {
            FxCmd::Child(d) => self.fx_child(el, d),
            FxCmd::Tool => {
                let owner = self.owner_hwnd();
                if let Some(p) = wins::pick_file(owner, "Open image", "Image files", "*.png;*.jpg;*.jpeg;*.jpe;*.jfif;*.gif;*.bmp;*.ico;*.webp;*.tif;*.tiff") {
                    self.effects_cmd(el, FxCmd::ToolFile(p));
                }
            }
            FxCmd::ToolFile(path) => match os::image::load(&path) {
                Ok(b) => {
                    // An editor-mode window holds a capture: it is finished first.
                    if self.dialogs.fx.main.as_ref().is_some_and(|m| m.mode == Mode::Editor) {
                        self.open_dialog(el, Dialog::Effects(FxDialog::Main));
                        return;
                    }
                    if let Some(m) = self.dialogs.fx.main.as_mut() {
                        m.mode = Mode::Tool;
                        m.set_source(b, Some(path.to_string_lossy().into_owned()));
                        self.open_dialog(el, Dialog::Effects(FxDialog::Main));
                        return;
                    }
                    let (presets, sel) = self.fx_presets(None);
                    let main = FxMain::new(Some(Arc::new(b)), presets, sel, Mode::Tool, path.to_string_lossy().into_owned(), self.dark);
                    self.fx_open(el, main, None);
                }
                Err(e) => log::error!("image effects: could not open {}: {e}", path.display()),
            },
            FxCmd::Presets(row) => {
                // ShowPresetWindow: one window; an open one comes to the front.
                if self.dialogs.fx.main.is_some() {
                    self.open_dialog(el, Dialog::Effects(FxDialog::Main));
                    return;
                }
                let (presets, sel) = self.fx_presets(row);
                let main = FxMain::new(None, presets, sel, Mode::Presets, String::new(), self.dark);
                self.fx_open(el, main, row);
            }
            FxCmd::Import(path) => self.fx_import(el, &path),
            FxCmd::Select(i) => {
                self.settings.task_mut().set("ImageSettings.SelectedImageEffectPreset", i as u64);
                if let Err(e) = self.settings.save() {
                    log::error!("could not save settings: {e}");
                }
            }
        }
    }

    /// TaskHelpers.ImportImageEffect: extract, show it in the preset window, and offer to turn
    /// "Add image effects" on.
    fn fx_import(&mut self, el: &ActiveEventLoop, path: &std::path::Path) {
        let json = match lx_core::effects::package::extract(path, &crate::fxenv::effects_folder()) {
            Ok(j) => j,
            Err(e) => {
                log::error!("image effects: could not import {}: {e}", path.display());
                self.show_notice(el, format!("Could not import {}: {e}", path.display()));
                return;
            }
        };
        let Some(json) = json.filter(|j| !j.trim().is_empty()) else { return };
        self.effects_cmd(el, FxCmd::Presets(None));
        if let Some(m) = self.dialogs.fx.main.as_mut() {
            m.import(&json, &crate::fxenv::effects_folder());
        }
        if !self.settings.task_doc().has_flag("AfterCaptureJob", "AddImageEffects") && wins::ask_yes_no("LawyerX", "Would you like to enable image effects?\n\nYou can later disable it from \"After capture tasks\" menu.") {
            self.settings.task_mut().set_flag("AfterCaptureJob", crate::tasksettings::AFTER_CAPTURE, "AddImageEffects", true);
            if let Err(e) = self.settings.save() {
                log::error!("could not save settings: {e}");
            }
        }
    }

    /// What the image effects windows asked for.
    pub(super) fn effects_request(&mut self, r: FxRequest) {
        let owner = self.owner_hwnd();
        match r {
            FxRequest::Open(_) | FxRequest::OpenChild(_) | FxRequest::Close(_) => {}
            FxRequest::PickImage => {
                if let Some(p) = wins::pick_file(owner, "Open image", "Image files", "*.png;*.jpg;*.jpeg;*.jpe;*.jfif;*.gif;*.bmp;*.ico;*.webp;*.tif;*.tiff") {
                    self.effects_request(FxRequest::LoadImage(p));
                }
            }
            FxRequest::LoadImage(p) => match os::image::load(&p) {
                Ok(b) => {
                    if let Some(m) = self.dialogs.fx.main.as_mut() {
                        m.set_source(b, Some(p.to_string_lossy().into_owned()));
                    }
                }
                Err(e) => log::error!("image effects: could not open {}: {e}", p.display()),
            },
            FxRequest::PasteImage => {
                if let Some(b) = os::clipboard::get_image() {
                    if let Some(m) = self.dialogs.fx.main.as_mut() {
                        m.set_source(b, None);
                    }
                }
            }
            FxRequest::Save(b, path) => {
                let p = std::path::Path::new(&path);
                let name = p.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_else(|| "Image.png".into());
                let dir = p.parent().filter(|d| d.is_dir()).map(|d| d.to_path_buf());
                let filters = [("PNG", "*.png"), ("JPEG", "*.jpg;*.jpeg"), ("BMP", "*.bmp")];
                if let Some(out) = wins::save_file(owner, "Save image", &name, dir.as_deref(), &filters, 0, "png") {
                    let ext = out.extension().map(|e| e.to_string_lossy().to_lowercase()).unwrap_or_default();
                    let bytes = match ext.as_str() {
                        "jpg" | "jpeg" => lx_core::encode::jpeg_bytes(&b, 90).ok(),
                        "bmp" => Some(lx_core::encode::bmp_bytes(&b)),
                        _ => lx_core::encode::png_bytes(&b, lx_core::encode::PngEffort::Fast).ok(),
                    };
                    match bytes.map(|d| std::fs::write(&out, d)) {
                        Some(Ok(())) => {
                            if let Some(m) = self.dialogs.fx.main.as_mut() {
                                m.file_path = out.to_string_lossy().into_owned();
                            }
                        }
                        _ => log::error!("image effects: could not save {}", out.display()),
                    }
                }
            }
            FxRequest::Upload(b) => {
                // UploadManager.RunImageTask: the image goes through the after capture tasks.
                let (w, h) = (b.width() as i32, b.height() as i32);
                self.deliver(Capture { bitmap: b, rect: Rect::new(0, 0, w, h), app: String::new(), title: String::new() }, Instant::now());
            }
            FxRequest::OpenUrl(u) => wins::shell_open(std::path::Path::new(&u)),
            FxRequest::ViewImage(b, name) => {
                // LawyerX has no image viewer window yet: the system's viewer shows a PNG.
                let file = std::env::temp_dir().join(format!("{}.png", name.trim_end_matches(".png")));
                match lx_core::encode::png_bytes(&b, lx_core::encode::PngEffort::Fast).map(|d| std::fs::write(&file, d)) {
                    Ok(Ok(())) => wins::shell_open(&file),
                    _ => log::error!("image effects: could not show the preview"),
                }
            }
            FxRequest::Import(p) => {
                // A package dropped on the window: extracted, then imported into it.
                match lx_core::effects::package::extract(&p, &crate::fxenv::effects_folder()) {
                    Ok(Some(json)) => {
                        if let Some(m) = self.dialogs.fx.main.as_mut() {
                            m.import(&json, &crate::fxenv::effects_folder());
                        }
                    }
                    Ok(None) => {}
                    Err(e) => log::error!("image effects: could not import {}: {e}", p.display()),
                }
            }
            FxRequest::PickAssetsFolder => {
                let start = crate::fxenv::effects_folder();
                if let Some(d) = wins::pick_folder(owner, "Select effect assets folder", Some(&start)) {
                    if let Some(p) = self.dialogs.fx.packager.as_mut() {
                        p.assets = d.to_string_lossy().into_owned();
                    }
                }
            }
            FxRequest::PickPackageFile => {
                let (name, dir) = match self.dialogs.fx.packager.as_ref() {
                    Some(p) => (p.file_name(), std::path::Path::new(&p.file).parent().map(|d| d.to_path_buf())),
                    None => return,
                };
                if let Some(f) = wins::save_file(owner, "Save image effect package", &name, dir.as_deref(), &[("ShareX image effect", "*.sxie")], 0, "sxie") {
                    if let Some(p) = self.dialogs.fx.packager.as_mut() {
                        p.file = f.to_string_lossy().into_owned();
                    }
                }
            }
            FxRequest::OpenFolder(d) => {
                let _ = std::fs::create_dir_all(&d);
                wins::shell_open(&d);
            }
            FxRequest::ShowFile(f) => wins::reveal_in_folder(&f),
        }
    }

    /// The Image effects window closed: keep its presets; in editor mode, go on with the capture
    /// (Continue and Cancel both go on: ShareX never reads `Accepted`).
    pub(super) fn effects_closed(&mut self) {
        let Some(m) = self.dialogs.fx.finished.take() else { return };
        // Its child windows go with it (they are owned by it).
        for d in [FxDialog::Packager, FxDialog::Confirm] {
            if let Some(id) = self.dialog_window(Dialog::Effects(d)) {
                self.close_window(id);
            }
        }
        self.fx_store(m.row, &m.presets, m.preset);
        // An editor-mode capture goes on (Continue and Cancel alike).
        if let Some(p) = self.fx.pending.take() {
            let out = self.fx_apply(&p.capture.bitmap, p.row, &p.view);
            self.fx_resume(p, out);
        }
    }

    /// Applies the selected (or a random) preset; None when the result is empty.
    fn fx_apply(&self, b: &lx_core::Bitmap, row: Option<usize>, view: &crate::tasksettings::TaskView) -> Option<lx_core::Bitmap> {
        let (presets, sel) = self.fx_presets(row);
        let env = crate::fxenv::env();
        let cx = Ctx::new(&*env, crate::fxwin::seed());
        let preset = if view.effects_random { cx.rng.pick(&presets) } else { presets.get(sel) };
        match preset {
            Some(p) => p.apply(b, &cx),
            None => Some(b.clone()),
        }
    }

    fn fx_resume(&mut self, p: Pending, out: Option<lx_core::Bitmap>) {
        let Some(out) = out else {
            log::error!("Error: Applying image effects resulted empty image.");
            return;
        };
        self.fx.resumed = Some(Arc::new(out));
        let mut tasks = p.tasks;
        // Beautify ran already.
        tasks.beautify = false;
        self.after_override = Some((p.row, p.view, tasks, p.name, p.window));
        self.deliver(p.capture, p.since);
    }

    /// The "Add image effects" step of a capture (after Beautify). None when the capture
    /// waits for the image effects window, or the effects left no image.
    #[allow(clippy::too_many_arguments)]
    pub(super) fn fx_after_capture(&mut self, mut capture: Capture, key: usize, row: Option<usize>, view: &crate::tasksettings::TaskView, tasks: &crate::settings::Tasks, name: &str, window: bool, since: Instant) -> Option<Capture> {
        let region = match self.fx.regions.iter().position(|w| w.as_ptr() as usize == key && w.strong_count() > 0) {
            Some(i) => {
                self.fx.regions.remove(i);
                true
            }
            None => false,
        };
        let resumed = self.fx.resumed.take();
        // ImageEffectOnlyRegionCapture takes the task away from other captures.
        if !view.image_effects || (view.effects_region_only && !region && resumed.is_none()) {
            return Some(capture);
        }
        let out = match resumed {
            Some(b) => b,
            None if view.effects_window && self.dialogs.fx.main.is_none() => {
                let (presets, sel) = self.fx_presets(row);
                let mut main = FxMain::new(Some(capture.bitmap.clone()), presets, sel, Mode::Editor, String::new(), self.dark);
                main.row = row;
                self.dialogs.fx.main = Some(main);
                self.fx.pending = Some(Pending { capture, since, row, view: view.clone(), tasks: tasks.clone(), name: name.to_string(), window });
                self.pending_cmds.push(Cmd::Dialog(Dialog::Effects(FxDialog::Main)));
                let _ = self.proxy.send_event(UserEvent::Wake);
                return None;
            }
            None => {
                // The open window's edits count (ShareX would show a second window here).
                if let Some(m) = self.dialogs.fx.main.as_ref() {
                    let (r, presets, sel) = (m.row, m.presets.clone(), m.preset);
                    self.fx_store(r, &presets, sel);
                }
                let t = Instant::now();
                let out = self.fx_apply(&capture.bitmap, row, view);
                log::info!("image effects applied in {:.1} ms", t.elapsed().as_secs_f64() * 1000.0);
                match out {
                    Some(b) => Arc::new(b),
                    None => {
                        log::error!("Error: Applying image effects resulted empty image.");
                        return None;
                    }
                }
            }
        };
        if out.width() > MAX_STITCHED || out.height() > MAX_STITCHED {
            log::warn!("image effects made a {}x{} image, larger than LawyerX can show; kept the capture as it was", out.width(), out.height());
            return Some(capture);
        }
        capture.rect = Rect::new(capture.rect.x, capture.rect.y, out.width() as i32, out.height() as i32);
        capture.bitmap = out;
        self.last_capture = Some(capture.clone());
        Some(capture)
    }
}
