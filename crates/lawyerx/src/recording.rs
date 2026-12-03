//! Screen recording, as the user experiences it.
//!
//! The record shortcut opens the same overlay as a screenshot. The chosen area is then
//! recorded to MP4 by the hardware encoder; a thin accent frame marks the area and a
//! small bar shows the time with pause and stop. Pressing the shortcut again stops.
//!
//! GIFs are recorded as MP4 first and converted afterwards, on a worker thread. That
//! keeps recording itself as light as a video recording, and does the slow part (colour
//! reduction) when nothing else is competing for the machine.
//!
//! This is a child module of `app`, so it works directly with the app's windows.

use super::*;
use crate::overlay::Purpose;
use crate::recbar;
use std::path::PathBuf;

/// The screen recorder setup bar while it is open (ShareX's ScreenRecorderBar).
pub(super) struct SetupBar {
    win: WindowId,
    frame: Vec<WindowId>,
    capture: Capture,
    gif: bool,
    row: Option<usize>,
    area: Rect,
    work: Rect,
    scale: f32,
    /// The size the window was last given, in pixels.
    size: (u32, u32),
    placed: bool,
    pub(super) ui: crate::recsetup::RecSetup,
}

/// A recording waiting out its start delay, with the settings it records with.
pub(super) struct PendingRecord {
    capture: Capture,
    gif: bool,
    pub(super) at: Instant,
    view: crate::tasksettings::TaskView,
    pub(super) row: Option<usize>,
}

/// A finished recording, as reported back to the event loop.
#[derive(Debug)]
pub struct Recorded {
    pub path: PathBuf,
    pub duration: Duration,
    pub width: u32,
    pub height: u32,
    pub bytes: u64,
    pub gif: bool,
}

pub(super) struct ActiveRecording {
    #[cfg(feature = "record")]
    recorder: Option<os::record::Recorder>,
    gif: bool,
    /// What the recording shows, for the card and history: the frozen first frame.
    capture: Capture,
    path: PathBuf,
    bar: Option<WindowId>,
    frame: Vec<WindowId>,
    shown_at: Instant,
    /// The task settings it records with (the hotkey's own, or the defaults).
    view: crate::tasksettings::TaskView,
}

impl App {
    pub(super) fn recording_active(&self) -> bool {
        self.recording.is_some()
    }

    /// The record shortcut: start choosing an area, or stop the running recording.
    pub(super) fn toggle_recording(&mut self, el: &ActiveEventLoop, gif: bool) {
        // While the setup bar is open the record shortcut means Record.
        if self.rec_setup.is_some() {
            self.setup_action(el, crate::recsetup::SetupAction::Record);
            return;
        }
        // During the start delay the shortcut skips the wait (ScreenRecordWindow).
        if self.pending_record_at.is_some() {
            self.fire_pending_record(el);
            return;
        }
        if self.recording.is_some() {
            self.stop_recording();
        } else if self.overlay.is_none() {
            self.begin_region(el, if gif { Purpose::RecordGif } else { Purpose::Record });
        }
    }

    /// Starts recording an area known without the overlay, or stops the running recording
    /// (ShareX's Start/Stop screen recording using active window / pre configured / last region).
    pub(super) fn record_from(&mut self, el: &ActiveEventLoop, from: crate::commands::RecordArea, gif: bool) {
        use crate::commands::RecordArea;
        if self.rec_setup.is_some() {
            self.setup_action(el, crate::recsetup::SetupAction::Record);
            return;
        }
        if self.pending_record_at.is_some() {
            self.fire_pending_record(el);
            return;
        }
        if self.recording.is_some() {
            self.stop_recording();
            return;
        }
        if self.overlay.is_some() || self.pending_recording.is_some() {
            return;
        }
        let area = match from {
            RecordArea::ActiveWindow => wins::foreground_window().map(|w| w.rect),
            RecordArea::CustomRegion => Some(self.capture_view().custom_region).filter(|r| r.w > 0 && r.h > 0),
            RecordArea::LastRegion => self.settings.last_record_region,
        };
        let desktop = self.gfx.as_ref().map(|g| g.virtual_desktop());
        let Some(area) = area.zip(desktop).and_then(|(a, d)| a.intersect(&d)) else {
            log::warn!("nothing to record: no {from:?} area");
            return;
        };
        let Some(Ok(bitmap)) = self.grab(area) else { return };
        self.record_view = Some(self.capture_view());
        self.record_row = self.active_workflow;
        let capture = Capture { bitmap: Arc::new(bitmap), rect: area, app: String::new(), title: String::new() };
        self.start_recording(el, capture, gif);
    }

    /// Stops recording and deletes what was recorded (ShareX's Abort screen recording).
    pub(super) fn abort_recording(&mut self) {
        // The abort shortcut cancels the setup bar or a pending delayed start.
        if self.rec_setup.is_some() {
            self.setup_cancel();
            return;
        }
        if self.pending_record_at.take().is_some() {
            return;
        }
        let Some(mut active) = self.recording.take() else { return };
        for id in active.bar.take().into_iter().chain(active.frame.drain(..)) {
            self.close_window(id);
        }
        #[cfg(feature = "record")]
        if let Some(recorder) = active.recorder.take() {
            let mp4 = active.path.clone();
            self.finishing.retain(|t| !t.is_finished());
            if let Ok(t) = std::thread::Builder::new().name("lx-record-abort".into()).spawn(move || {
                let _ = recorder.stop();
                let _ = std::fs::remove_file(&mp4);
            }) {
                self.finishing.push(t);
            }
        }
        log::info!("recording aborted");
    }

    /// Called with the area picked in the overlay.
    pub(super) fn start_recording(&mut self, el: &ActiveEventLoop, capture: Capture, gif: bool) {
        // Taken first, so no early return leaves them for the next recording.
        let passed = std::mem::take(&mut self.setup_passed);
        let delayed = std::mem::take(&mut self.delay_passed);
        let row = self.record_row.take();
        let view = self.record_view.take().unwrap_or_else(|| self.settings.task().clone());
        if self.recording.is_some() {
            log::warn!("a recording is already running; the new one was not started");
            return;
        }
        self.auto_hide_toast();
        let Some(gfx) = self.gfx.as_ref() else { return };
        let monitors = gfx.monitors();
        // A recording covers one monitor: keep the part of the area on the monitor that
        // holds most of it.
        let Some(monitor) = monitors.iter().max_by_key(|m| m.rect.intersect(&capture.rect).map(|r| r.area()).unwrap_or(0)).cloned() else { return };
        let Some(area) = capture.rect.intersect(&monitor.rect) else { return };
        // ShareX's setup bar comes first, unless it was just confirmed.
        if view.record_bar && !passed {
            self.open_record_setup(el, Capture { rect: area, ..capture }, gif, row, &monitor);
            return;
        }
        // Then the start delay (ScreenRecordManager.cs:305-312), with or without the bar.
        if let Some(d) = view.start_delay.filter(|_| !delayed) {
            self.pending_record_at = Some(PendingRecord { capture: Capture { rect: area, ..capture }, gif, at: Instant::now() + Duration::from_secs_f32(d), view, row });
            return;
        }
        let now = chrono::Local::now();
        let stem = pipeline::file_name(now).trim_end_matches(".png").to_string();
        let path = if gif {
            // The MP4 is only an intermediate step for a GIF.
            std::env::temp_dir().join(format!("{stem} {}.mp4", std::process::id()))
        } else {
            let dir = self.settings.video_dir().join(now.format("%Y-%m").to_string());
            if let Err(e) = std::fs::create_dir_all(&dir) {
                log::error!("could not create {}: {e}", dir.display());
                return;
            }
            pipeline::unique_path(&dir, &format!("{stem}.mp4"))
        };
        #[cfg(feature = "record")]
        let recorder = {
            use os::record::{Options, Recorder, Target};
            let target = if area == monitor.rect { Target::Monitor(monitor.id.clone()) } else { Target::Region(area) };
            let t = &view;
            let options = Options { fps: if gif { t.gif_fps.max(10) * 2 } else { t.fps }, bitrate_kbps: (!gif).then_some(t.bitrate_kbps), cursor: t.record_cursor, system_audio: t.system_audio && !gif, path: path.clone() };
            match Recorder::start(target, options) {
                Ok(r) => Some(r),
                Err(e) => {
                    log::error!("recording could not start: {e}");
                    self.recording_failed(capture, format!("Could not record: {e}"));
                    return;
                }
            }
        };
        #[cfg(not(feature = "record"))]
        {
            let _ = (el, area, monitor, path, gif);
            self.recording_failed(capture, "This build cannot record".into());
            return;
        }
        #[cfg(feature = "record")]
        {
            log::info!("recording {}x{} at ({}, {}) to {}", area.w, area.h, area.x, area.y, path.display());
            if self.settings.last_record_region != Some(area) {
                self.settings.last_record_region = Some(area);
                if let Err(e) = self.settings.save() {
                    log::error!("could not save settings: {e}");
                }
            }
            let device = gfx.device_index_for_monitor(&monitor.id);
            let frame = self.create_record_frame(el, area, &monitor, device);
            let bar = self.create_record_bar(el, area, &monitor, device);
            self.recording = Some(ActiveRecording { recorder, gif, capture: Capture { rect: area, ..capture }, path, bar, frame, shown_at: Instant::now(), view });
        }
    }

    /// A small always-on-top window that is invisible to capture and never takes focus.
    fn floating_window(&mut self, el: &ActiveEventLoop, kind: WinKind, pos: PhysicalPosition<i32>, size: PhysicalSize<u32>, device: usize, monitor: &MonitorInfo, rounded: bool) -> Option<WindowId> {
        let attrs = Window::default_attributes()
            .with_title("LawyerX recording")
            .with_decorations(false)
            .with_resizable(false)
            .with_visible(false)
            .with_active(false)
            .with_position(pos)
            .with_inner_size(size)
            .with_window_level(WindowLevel::AlwaysOnTop)
            .with_skip_taskbar(true)
            .with_undecorated_shadow(rounded)
            .with_corner_preference(if rounded { CornerPreference::Round } else { CornerPreference::DoNotRound });
        let window = Arc::new(el.create_window(attrs).map_err(|e| log::error!("could not create a recording window: {e}")).ok()?);
        let hwnd = hwnd_of(&window);
        wins::make_floating(hwnd.0 as isize, std::env::var_os("LAWYERX_TEST_CAPTURABLE").is_none());
        os::wins::prepare_overlay_window(hwnd.0 as isize);
        let surface = self.painters.get(device)?.create_surface(hwnd, size.width, size.height).map_err(|e| log::error!("could not create a recording surface: {e}")).ok()?;
        let id = window.id();
        let (egui, input) = self.new_egui(&window, id);
        self.wins.insert(id, Win { window, kind, egui, input, surface, device, repaint_at: None, last_present: Instant::now(), frame_tex: None, monitor: Some(monitor.clone()) });
        self.render(id);
        if let Some(w) = self.wins.get(&id) {
            wins::show_no_activate(hwnd_of(&w.window).0 as isize);
        }
        Some(id)
    }

    /// Four thin strips just outside the recorded area, so it is clear what is recorded.
    fn create_record_frame(&mut self, el: &ActiveEventLoop, area: Rect, monitor: &MonitorInfo, device: usize) -> Vec<WindowId> {
        let t = (2.0 * monitor.scale).round().max(2.0) as i32;
        let strips = [
            Rect::new(area.x - t, area.y - t, area.w + 2 * t, t),
            Rect::new(area.x - t, area.bottom(), area.w + 2 * t, t),
            Rect::new(area.x - t, area.y, t, area.h),
            Rect::new(area.right(), area.y, t, area.h),
        ];
        strips
            .iter()
            // A whole-screen recording has no outside; its frame would be off screen.
            .filter_map(|s| s.intersect(&monitor.rect))
            .filter_map(|s| self.floating_window(el, WinKind::RecFrame, PhysicalPosition::new(s.x, s.y), PhysicalSize::new(s.w as u32, s.h as u32), device, monitor, false))
            .collect()
    }

    fn create_record_bar(&mut self, el: &ActiveEventLoop, area: Rect, monitor: &MonitorInfo, device: usize) -> Option<WindowId> {
        let (w, h) = ((recbar::WIDTH * monitor.scale).round() as i32, (recbar::HEIGHT * monitor.scale).round() as i32);
        let gap = (10.0 * monitor.scale) as i32;
        let work = wins::work_area_at(monitor.rect.center()).and_then(|r| r.intersect(&monitor.rect)).unwrap_or(monitor.rect);
        let x = (area.center().x - w / 2).clamp(work.x + gap, work.right() - w - gap);
        // Below the area if there is room, else above, else inside its bottom edge
        // (the bar is invisible to capture, so it never appears in the recording).
        let y = if area.bottom() + gap + h <= work.bottom() {
            area.bottom() + gap
        } else if area.y - gap - h >= work.y {
            area.y - gap - h
        } else {
            area.bottom() - gap - h
        };
        self.floating_window(el, WinKind::RecBar, PhysicalPosition::new(x, y), PhysicalSize::new(w as u32, h as u32), device, monitor, true)
    }

    pub(super) fn recbar_view(&self) -> Option<recbar::View> {
        let r = self.recording.as_ref()?;
        #[cfg(feature = "record")]
        {
            let rec = r.recorder.as_ref()?;
            let starting = matches!(rec.status(), os::record::Status::Starting);
            Some(recbar::View { elapsed: rec.elapsed(), paused: rec.is_paused(), starting, gif: r.gif, clock: r.shown_at.elapsed().as_secs_f64(), show_timer: r.view.show_timer })
        }
        #[cfg(not(feature = "record"))]
        Some(recbar::View { elapsed: Duration::ZERO, paused: false, starting: true, gif: r.gif, clock: r.shown_at.elapsed().as_secs_f64(), show_timer: r.view.show_timer })
    }

    /// Checked on every bar redraw: a recorder that failed on its own is stopped, so the
    /// user sees what went wrong instead of a clock that never moves.
    pub(super) fn recording_health(&mut self) {
        #[cfg(feature = "record")]
        {
            let failed = self.recording.as_ref().and_then(|r| r.recorder.as_ref()).map(|rec| matches!(rec.status(), os::record::Status::Failed(_))).unwrap_or(false);
            // "Use fixed duration": stop once the recording is that long.
            let done = self.recording.as_ref().is_some_and(|r| r.view.fixed_duration.zip(r.recorder.as_ref()).is_some_and(|(d, rec)| rec.elapsed().as_secs_f32() >= d));
            if failed || done {
                self.stop_recording();
            }
        }
    }

    pub(super) fn recbar_action(&mut self, action: recbar::Action) {
        match action {
            recbar::Action::Stop => self.stop_recording(),
            recbar::Action::TogglePause => {
                #[cfg(feature = "record")]
                if let Some(rec) = self.recording.as_ref().and_then(|r| r.recorder.as_ref()) {
                    if rec.is_paused() {
                        rec.resume();
                    } else {
                        rec.pause();
                    }
                }
            }
        }
    }

    /// Stops and finalises on a worker thread: writing the file index (and, for a GIF,
    /// the conversion) must not freeze the interface.
    pub(super) fn stop_recording(&mut self) {
        if self.rec_setup.is_some() {
            self.setup_cancel();
            return;
        }
        // Stop during the start delay calls the recording off.
        if self.pending_record_at.take().is_some() {
            return;
        }
        let Some(mut active) = self.recording.take() else { return };
        for id in active.bar.take().into_iter().chain(active.frame.drain(..)) {
            self.close_window(id);
        }
        let proxy = self.proxy.clone();
        let gif = active.gif;
        let capture = active.capture.clone();
        let settings = self.settings.recording.clone();
        let gif_fps = active.view.gif_fps;
        let gif_dir = self.settings.video_dir();
        #[cfg(feature = "record")]
        {
            let Some(recorder) = active.recorder.take() else { return };
            let mp4 = active.path.clone();
            self.finishing.retain(|t| !t.is_finished());
            if let Ok(t) = std::thread::Builder::new().name("lx-record-finish".into()).spawn(move || {
                let result = finish(recorder, mp4, gif, &settings, gif_fps, &gif_dir);
                let _ = proxy.send_event(UserEvent::Recorded(Box::new(capture), result));
            }) {
                self.finishing.push(t);
            }
        }
        #[cfg(not(feature = "record"))]
        {
            let _ = (proxy, gif, settings, gif_dir, capture);
        }
    }

    fn recording_failed(&mut self, capture: Capture, message: String) {
        let _ = self.proxy.send_event(UserEvent::Recorded(Box::new(capture), Err(message)));
    }

    /// The event loop's side of a finished recording.
    pub(super) fn recorded(&mut self, el: &ActiveEventLoop, capture: Capture, result: Result<Recorded, String>) {
        self.capture_seq += 1;
        match result {
            Ok(rec) => {
                log::info!("recording saved: {} ({:.1} s, {} KB)", rec.path.display(), rec.duration.as_secs_f64(), rec.bytes / 1024);
                // As a file on the clipboard it pastes as an attachment in chat and mail.
                let copied = self.settings.task().copy_image && os::clipboard::set_files(std::slice::from_ref(&rec.path));
                let upload = self.settings.upload_destination().filter(|_| self.settings.task().upload).cloned();
                self.pending_upload = upload.is_some();
                if let Some(services) = &self.services {
                    services.send(Job::AddFile {
                        seq: self.capture_seq,
                        path: rec.path.clone(),
                        kind: if rec.gif { lx_core::history::MediaKind::Gif } else { lx_core::history::MediaKind::Video },
                        width: rec.width,
                        height: rec.height,
                        bytes: rec.bytes,
                        thumb: capture.bitmap.clone(),
                        app: capture.app.clone(),
                        title: capture.title.clone(),
                        remember: self.settings.app().history,
                        upload,
                    });
                }
                self.show_toast_with(el, capture, copied, |t| {
                    t.saved = Some(rec.path.clone());
                    t.video = Some((rec.path, rec.duration, rec.gif));
                });
            }
            Err(message) => {
                log::error!("recording failed: {message}");
                self.pending_upload = false;
                let _ = capture;
                self.show_error_toast(el, message);
            }
        }
    }
}

/// Stops the recorder and, for a GIF, converts the intermediate MP4.
#[cfg(feature = "record")]
fn finish(recorder: os::record::Recorder, mp4: PathBuf, gif: bool, settings: &crate::settings::RecordingSettings, gif_fps: u32, gif_dir: &std::path::Path) -> Result<Recorded, String> {
    let t = Instant::now();
    let done = match recorder.stop() {
        Ok(d) => d,
        Err(e) => {
            if gif {
                let _ = std::fs::remove_file(&mp4);
            }
            return Err(e.to_string());
        }
    };
    log::info!("recording finalised in {:.0} ms: {} frames, {} dropped, encoder {}", t.elapsed().as_secs_f64() * 1000.0, done.frames, done.dropped, done.encoder);
    let duration = Duration::from_millis(done.duration_ms);
    if !gif {
        return Ok(Recorded { path: done.path, duration, width: done.width, height: done.height, bytes: done.bytes, gif: false });
    }
    let result = to_gif(&done, settings, gif_fps, gif_dir, duration);
    let _ = std::fs::remove_file(&mp4);
    result
}

#[cfg(feature = "record")]
fn to_gif(done: &os::record::Finished, settings: &crate::settings::RecordingSettings, gif_fps: u32, dir: &std::path::Path, duration: Duration) -> Result<Recorded, String> {
    use lx_core::gifenc::{GifEncoder, GifOptions};
    let t = Instant::now();
    let now = chrono::Local::now();
    let dir = dir.join(now.format("%Y-%m").to_string());
    std::fs::create_dir_all(&dir).map_err(|e| format!("{}: {e}", dir.display()))?;
    let name = pipeline::file_name(now).replace(".png", ".gif");
    let path = pipeline::unique_path(&dir, &name);
    let file = std::io::BufWriter::new(std::fs::File::create(&path).map_err(|e| format!("{}: {e}", path.display()))?);
    let fps = gif_fps.clamp(5, 50);
    let options = GifOptions { fps, max_width: Some(settings.gif_max_width.max(160)), repeat: true };
    // Any failure from here on must not leave a half-written GIF behind.
    let result = (|| -> Result<(u64, (u32, u32)), String> {
        let mut encoder = GifEncoder::new(file, done.width, done.height, options).map_err(|e| e.to_string())?;
        let mut error = None;
        // Decoding runs on its own thread, ahead of the encoder, instead of taking turns.
        let frames = os::video::decode_overlapped(&done.path, fps, done.width, done.height, 8, |bitmap, _| match encoder.frame(&bitmap) {
            Ok(()) => true,
            Err(e) => {
                error = Some(e.to_string());
                false
            }
        })?;
        if let Some(e) = error {
            return Err(e);
        }
        let size = encoder.size();
        encoder.finish().map_err(|e| e.to_string())?;
        Ok((frames, size))
    })();
    let (frames, (w, h)) = match result {
        Ok(v) => v,
        Err(e) => {
            let _ = std::fs::remove_file(&path);
            return Err(e);
        }
    };
    let bytes = std::fs::metadata(&path).map(|m| m.len()).unwrap_or(0);
    log::info!("GIF made from {frames} frames in {:.0} ms ({} KB)", t.elapsed().as_secs_f64() * 1000.0, bytes / 1024);
    Ok(Recorded { path, duration, width: w, height: h, bytes, gif: true })
}

impl App {
    // ---- the setup bar (ShareX's ScreenRecorderBar) ----

    /// Opens the bar for this area (ScreenRecordManager.StartRecording), with the area outlined.
    fn open_record_setup(&mut self, el: &ActiveEventLoop, capture: Capture, gif: bool, row: Option<usize>, monitor: &MonitorInfo) {
        let doc = match row.and_then(|i| self.settings.workflows.get(i)).filter(|w| w.custom()) {
            Some(w) => self.settings.row_doc(w),
            None => self.settings.task_doc().clone(),
        };
        let draft = crate::recsetup::Draft::of(&doc);
        let Some(gfx) = self.gfx.as_ref() else { return };
        let device = gfx.device_index_for_monitor(&monitor.id);
        let area = capture.rect;
        let work = wins::work_area_at(monitor.rect.center()).and_then(|r| r.intersect(&monitor.rect)).unwrap_or(monitor.rect);
        let size = PhysicalSize::new((520.0 * monitor.scale).round() as u32, (46.0 * monitor.scale).round() as u32);
        let attrs = Window::default_attributes()
            .with_title("Built-in screen recorder")
            .with_decorations(false)
            .with_resizable(false)
            .with_visible(false)
            .with_position(PhysicalPosition::new(work.x, work.y))
            .with_inner_size(size)
            .with_window_level(WindowLevel::AlwaysOnTop)
            .with_skip_taskbar(true)
            .with_undecorated_shadow(true)
            .with_corner_preference(CornerPreference::Round);
        let window = match el.create_window(attrs) {
            Ok(w) => Arc::new(w),
            Err(e) => {
                log::error!("could not create the recorder bar: {e}");
                return;
            }
        };
        let hwnd = hwnd_of(&window);
        // A tool window (not in Alt+Tab), kept out of captures; it does take focus.
        wins::make_tool_window(hwnd.0 as isize, std::env::var_os("LAWYERX_TEST_CAPTURABLE").is_none());
        let Some(surface) = self.painters.get(device).and_then(|p| p.create_surface(hwnd, size.width, size.height).map_err(|e| log::error!("could not create the recorder bar surface: {e}")).ok()) else { return };
        let id = window.id();
        let (egui, input) = self.new_egui(&window, id);
        self.wins.insert(id, Win { window, kind: WinKind::RecSetup, egui, input, surface, device, repaint_at: None, last_present: Instant::now(), frame_tex: None, monitor: Some(monitor.clone()) });
        let frame = self.create_record_frame(el, area, monitor, device);
        self.rec_setup = Some(SetupBar { win: id, frame, capture, gif, row, area, work, scale: monitor.scale, size: (size.width, size.height), placed: false, ui: crate::recsetup::RecSetup::new(draft, gif) });
        // The first frame measures the bar; it is then sized, placed and shown.
        self.render(id);
        if let Some(w) = self.wins.get(&id) {
            w.window.set_visible(true);
            // winit rewrites the extended style when showing; apply the tool style after.
            wins::make_tool_window(hwnd_of(&w.window).0 as isize, std::env::var_os("LAWYERX_TEST_CAPTURABLE").is_none());
            w.window.focus_window();
            w.window.request_redraw();
        }
    }

    /// After each frame of the bar: fit the window to its content and act on what it asked.
    pub(super) fn setup_after_frame(&mut self, id: WindowId, action: Option<crate::recsetup::SetupAction>) {
        if let Some(s) = self.rec_setup.as_mut() {
            let (w, h) = s.ui.want;
            if let Some(win) = self.wins.get(&id) {
                if s.placed {
                    // The screen the bar is on now (it may have been dragged), at its scale.
                    s.scale = win.window.scale_factor() as f32;
                    if let Ok(p) = win.window.outer_position() {
                        if let Some(work) = wins::work_area_at(lx_core::Point::new(p.x, p.y)) {
                            s.work = work;
                        }
                    }
                }
                let want = ((w * s.scale).round().max(1.0) as u32, (h * s.scale).round().max(1.0) as u32);
                if want != s.size || !s.placed {
                    s.size = want;
                    let size = (want.0 as i32, want.1 as i32);
                    let (x, y) = if s.placed {
                        // Keep where the user put it, inside the work area.
                        let p = win.window.outer_position().map(|p| (p.x, p.y)).unwrap_or((s.work.x, s.work.y));
                        (p.0.clamp(s.work.x, (s.work.right() - size.0).max(s.work.x)), p.1.clamp(s.work.y, (s.work.bottom() - size.1).max(s.work.y)))
                    } else {
                        crate::recsetup::place(s.area, s.work, size, s.scale)
                    };
                    s.placed = true;
                    win.window.set_outer_position(PhysicalPosition::new(x, y));
                    let _ = win.window.request_inner_size(PhysicalSize::new(want.0, want.1));
                    win.window.request_redraw();
                }
            }
        }
        match action {
            Some(crate::recsetup::SetupAction::Drag) => {
                if let Some(win) = self.wins.get(&id) {
                    let _ = win.window.drag_window();
                }
            }
            Some(a) => {
                self.pending_setup_action = Some(a);
                let _ = self.proxy.send_event(UserEvent::Wake);
            }
            None => {}
        }
    }

    /// Writes the bar's draft into the settings that own the capture settings (the hotkey
    /// row's own, or the defaults), on Record and on Cancel alike (SRBS:43-88).
    fn setup_commit(&mut self) -> Option<SetupBar> {
        let s = self.rec_setup.take()?;
        if let Some(d) = s.ui.draft.as_ref() {
            let own = s.row.filter(|&i| self.settings.workflows.get(i).is_some_and(|w| w.custom() && !w.task.bool("UseDefaultCaptureSettings")));
            match own {
                Some(i) => d.write(&mut self.settings.workflows[i].task),
                None => d.write(self.settings.task_mut()),
            }
            if let Err(e) = self.settings.save() {
                log::error!("could not save settings: {e}");
            }
        }
        for id in std::iter::once(s.win).chain(s.frame.iter().copied()) {
            self.close_window(id);
        }
        Some(s)
    }

    fn setup_cancel(&mut self) {
        self.setup_commit();
    }

    /// Hotkey rows were reordered or removed: the open bar no longer knows its row, so it
    /// saves to the defaults.
    pub(super) fn forget_setup_row(&mut self) {
        if let Some(s) = self.rec_setup.as_mut() {
            s.row = None;
        }
    }

    /// Starts the delayed recording now (its delay ran out, or the shortcut skipped it).
    pub(super) fn fire_pending_record(&mut self, el: &ActiveEventLoop) {
        let Some(p) = self.pending_record_at.take() else { return };
        self.record_view = Some(p.view);
        self.record_row = p.row;
        self.setup_passed = true;
        self.delay_passed = true;
        self.start_recording(el, p.capture, p.gif);
    }

    pub(super) fn setup_action(&mut self, el: &ActiveEventLoop, action: crate::recsetup::SetupAction) {
        use crate::recsetup::SetupAction as A;
        match action {
            A::Cancel => self.setup_cancel(),
            A::Drag => {}
            A::Record => {
                let Some(s) = self.setup_commit() else { return };
                // Record with what was just saved (the start delay, if on, follows).
                self.record_view = Some(self.settings.view_for(s.row.and_then(|i| self.settings.workflows.get(i))));
                self.record_row = s.row;
                self.setup_passed = true;
                self.start_recording(el, s.capture, s.gif);
            }
        }
    }
}

