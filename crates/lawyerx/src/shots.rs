//! Renders every window offscreen, the way they look in use, for checking by eye.
//!
//! `LAWYERX_TEST_OUT=dir cargo test -p lawyerx shots -- --ignored --test-threads 1`
//! writes one PNG per window. Nothing is shown on screen and no input is sent to Windows.

use crate::commands::Dialog;
use crate::dialogs::{self, Dialogs};
use crate::editor::Gpu;
use crate::gfx::{Painter, Surface};
use crate::mainwin::MainWin;
use crate::overlay::{self, FrameTex, Purpose, Session};
use crate::jobs::Job;
use crate::settings::{Settings, Workflow};
use crate::theme;
use egui::{pos2, vec2, Rect as ERect};
use lx_core::history::{Entry, MediaKind};
use lx_core::{Bitmap, Point, Rect};
use lx_platform::os::Gfx;
use lx_platform::MonitorInfo;

struct Rig {
    painter: Painter,
    surface: Surface,
    ctx: egui::Context,
    size: (f32, f32),
    time: f64,
}

impl Rig {
    fn new(w: f32, h: f32, dark: bool) -> Option<Self> {
        let gfx = Gfx::new().ok()?;
        let d = gfx.device(0);
        let painter = Painter::new(&d.device, &d.ctx).ok()?;
        let surface = painter.create_offscreen(w as u32, h as u32).ok()?;
        let ctx = egui::Context::default();
        theme::install(&ctx, &theme::Fonts::load(), dark);
        Some(Self { painter, surface, ctx, size: (w, h), time: 0.0 })
    }

    fn frame(&mut self, events: Vec<egui::Event>, mut f: impl FnMut(&mut egui::Ui, &mut Gpu)) {
        self.time += 1.0 / 60.0;
        let input = egui::RawInput { screen_rect: Some(ERect::from_min_size(pos2(0.0, 0.0), vec2(self.size.0, self.size.1))), time: Some(self.time), events, focused: true, ..Default::default() };
        let (painter, surface) = (&self.painter, &mut self.surface);
        let mut out = self.ctx.run_ui(input, |ui| {
            let mut gpu = Gpu { painter, surface: &mut *surface };
            f(ui, &mut gpu);
        });
        let prims = self.ctx.tessellate(std::mem::take(&mut out.shapes), out.pixels_per_point);
        self.painter.paint(&mut self.surface, [0.0, 0.0, 0.0, 1.0], out.pixels_per_point, &prims, &mut out.textures_delta).unwrap();
    }

    fn save(&mut self, name: &str) {
        if let Some(dir) = std::env::var_os("LAWYERX_TEST_OUT") {
            let bmp = self.painter.read_offscreen(&self.surface).unwrap();
            std::fs::write(std::path::Path::new(&dir).join(name), lx_core::encode::png_bytes(&bmp, lx_core::encode::PngEffort::Fast).unwrap()).unwrap();
        }
    }
}

fn click(at: egui::Pos2) -> Vec<Vec<egui::Event>> {
    let button = |pressed| egui::Event::PointerButton { pos: at, button: egui::PointerButton::Primary, pressed, modifiers: egui::Modifiers::NONE };
    vec![vec![egui::Event::PointerMoved(at)], vec![button(true)], vec![button(false)], vec![]]
}

fn hover(at: egui::Pos2) -> Vec<Vec<egui::Event>> {
    vec![vec![egui::Event::PointerMoved(at)], vec![], vec![]]
}

fn entries() -> Vec<Entry> {
    let titles = [
        ("Build failed - Visual Studio Code", "Code.exe"),
        ("Invoice March.pdf - Edge", "msedge.exe"),
        ("general - Discord", "Discord.exe"),
        ("Untitled - Paint", "mspaint.exe"),
        ("Downloads - File Explorer", "explorer.exe"),
        ("Pull request #42 - GitHub", "chrome.exe"),
        ("Spreadsheet Q3 - Excel", "EXCEL.EXE"),
    ];
    titles
        .iter()
        .enumerate()
        .map(|(i, (t, a))| {
            let id = i as i64 + 1;
            Entry { id, created_ms: chrono::Local::now().timestamp_millis() - id * 900_000, kind: MediaKind::Image, path: Some(format!("C:\\Users\\me\\Pictures\\LawyerX\\2026-12\\LawyerX_{id:03}.png")), width: 1280 + id as u32 * 20, height: 720, bytes: 100_000, app: (*a).into(), title: (*t).into(), text: String::new(), url: None, tags: vec![], pinned: false }
        })
        .collect()
}

/// A stand-in for a capture: a window with a title bar, text lines and a coloured block.
fn fake_window(w: u32, h: u32, accent: [u8; 4]) -> Bitmap {
    let mut b = Bitmap::filled(w, h, [0xF4, 0xF4, 0xF4, 255]);
    for y in 0..(h / 9).max(8) {
        for x in 0..w {
            b.set_pixel(x, y, [0x30, 0x2B, 0x28, 255]);
        }
    }
    for line in 0..8 {
        let y0 = h / 5 + line * (h / 14);
        let len = w * (5 + (line * 3) % 4) / 10;
        for y in y0..(y0 + h / 40).min(h) {
            for x in w / 12..(w / 12 + len).min(w) {
                b.set_pixel(x, y, [0xA0, 0xA0, 0xA0, 255]);
            }
        }
    }
    for y in h * 6 / 10..h * 9 / 10 {
        for x in w * 6 / 10..w * 9 / 10 {
            b.set_pixel(x, y, accent);
        }
    }
    b
}

fn settings() -> Settings {
    let mut workflows = crate::settings::default_hotkeys();
    workflows[0].hotkey = "shift+super+KeyD".into();
    workflows.push(Workflow { name: "Grab text".into(), hotkey: "ctrl+shift+KeyT".into(), job: Job::OCR, ..Default::default() });
    let mut pin = crate::tasksettings::TaskDoc::default();
    pin.set("UseDefaultAfterCaptureJob", false);
    pin.set("AfterCaptureJob", "PinToScreen");
    workflows.push(Workflow { name: "Pin region".into(), job: Job::RectangleRegion, task: pin, ..Default::default() });
    workflows.push(Workflow { hotkey: "ctrl+shift+KeyH".into(), job: Job::HashCheck, ..Default::default() });
    let mut s = Settings::default();
    s.workflows = workflows;
    s
}

fn monitors() -> Vec<MonitorInfo> {
    vec![MonitorInfo { id: "M".into(), rect: Rect::new(0, 0, 1280, 800), scale: 1.0, primary: true, hdr: false, refresh_hz: 60.0 }]
}

#[test]
#[ignore]
fn shots_main_window() {
    let Some(mut rig) = Rig::new(900.0, 696.0, true) else { return };
    let s = settings();
    let ms = monitors();
    let mut main = MainWin::new();
    rig.frame(vec![], |ui, gpu| main.ui(ui, gpu, &s, &ms, true));
    main.requests.clear();
    main.set_results(1, vec![]);
    rig.frame(vec![], |ui, gpu| main.ui(ui, gpu, &s, &ms, true));
    rig.frame(vec![], |ui, gpu| main.ui(ui, gpu, &s, &ms, true));
    rig.save("main-empty.png");

    main.set_results(1, entries());
    let colours = [[0xF2, 0x8C, 0x30, 255], [0x50, 0xB0, 0x40, 255], [0x40, 0x40, 0xE0, 255], [0xC0, 0x60, 0xC0, 255]];
    for (i, e) in entries().iter().enumerate() {
        main.set_thumbnail(e.id, Some(fake_window(e.width / 4, e.height / 4, colours[i % 4])));
    }
    for _ in 0..3 {
        rig.frame(vec![], |ui, gpu| main.ui(ui, gpu, &s, &ms, true));
    }
    rig.save("main-thumbnails.png");
    let mut list = s.clone();
    list.app_mut().set("TaskViewMode", "ListView");
    for (i, e) in entries().iter().enumerate() {
        main.set_thumbnail(e.id, Some(fake_window(e.width / 4, e.height / 4, colours[i % 4])));
    }
    for events in click(pos2(300.0, 73.0)) {
        rig.frame(events, |ui, gpu| main.ui(ui, gpu, &list, &ms, true));
    }
    rig.frame(vec![], |ui, gpu| main.ui(ui, gpu, &list, &ms, true));
    rig.frame(vec![], |ui, gpu| main.ui(ui, gpu, &list, &ms, true));
    rig.save("main-list.png");
    // Back to thumbnails for the menus below.
    let mut main = { let mut m = MainWin::new(); rig.frame(vec![], |ui, gpu| m.ui(ui, gpu, &s, &ms, true)); m.set_results(1, entries()); for (i, e) in entries().iter().enumerate() { m.set_thumbnail(e.id, Some(fake_window(e.width / 4, e.height / 4, colours[i % 4]))); } m };
    for _ in 0..3 {
        rig.frame(vec![], |ui, gpu| main.ui(ui, gpu, &s, &ms, true));
    }

    for events in click(pos2(60.0, 59.0)).into_iter().chain(hover(pos2(260.0, 160.0))) {
        rig.frame(events, |ui, gpu| main.ui(ui, gpu, &s, &ms, true));
    }
    rig.save("main-capture-menu.png");
    for events in click(pos2(800.0, 650.0)).into_iter().chain(click(pos2(60.0, 184.0))).chain(hover(pos2(260.0, 200.0))) {
        rig.frame(events, |ui, gpu| main.ui(ui, gpu, &s, &ms, true));
    }
    rig.save("main-after-capture-menu.png");
    // Tools: ShareX's category grid.
    for events in click(pos2(800.0, 650.0)).into_iter().chain(click(pos2(60.0, 149.0))).chain(hover(pos2(330.0, 230.0))) {
        rig.frame(events, |ui, gpu| main.ui(ui, gpu, &s, &ms, true));
    }
    rig.save("main-tools-grid.png");
    // Right-click on the first thumbnail: ShareX's task menu.
    let at = pos2(320.0, 130.0);
    let right = |pressed| egui::Event::PointerButton { pos: at, button: egui::PointerButton::Secondary, pressed, modifiers: egui::Modifiers::NONE };
    for events in click(pos2(800.0, 680.0)).into_iter().chain([vec![egui::Event::PointerMoved(at)], vec![right(true)], vec![right(false)], vec![]]).chain(hover(pos2(350.0, 145.0))) {
        rig.frame(events, |ui, gpu| main.ui(ui, gpu, &s, &ms, true));
    }
    rig.save("main-task-menu.png");
}

#[test]
#[ignore]
fn shots_dialogs() {
    // The import window reads a sample ShareX setup, not the machine's.
    std::env::set_var("LAWYERX_SHAREX_DIR", crate::sharex::tests::sample_dir());
    for d in [Dialog::HotkeySettings, Dialog::ApplicationSettings, Dialog::TaskSettings, Dialog::CustomUploaders, Dialog::History, Dialog::ImageHistory, Dialog::About, Dialog::DebugLog, Dialog::ImportShareX] {
        let (w, h) = dialogs::size(d);
        let Some(mut rig) = Rig::new(w, h, true) else { return };
        let mut s = settings();
        let mut dl = Dialogs::new();
        rig.frame(vec![], |ui, gpu| dl.ui(d, ui, gpu, &mut s, true));
        dl.requests.clear();
        dl.set_results(dialogs::HISTORY_SERIAL + 1, entries(), 7);
        dl.set_results(dialogs::IMAGE_HISTORY_SERIAL + 1, entries(), 7);
        for e in entries() {
            dl.set_thumbnail(e.id, Some(fake_window(e.width / 4, e.height / 4, [0xF2, 0x8C, 0x30, 255])));
        }
        if d == Dialog::TaskSettings {
            // The Capture page (image format and naming).
            for events in click(pos2(60.0, 103.0)) {
                rig.frame(events, |ui, gpu| dl.ui(d, ui, gpu, &mut s, true));
            }
        }
        for _ in 0..3 {
            rig.frame(vec![], |ui, gpu| dl.ui(d, ui, gpu, &mut s, true));
        }
        rig.save(&format!("dialog-{d:?}.png").to_lowercase());
    }
}

/// Hotkey settings in the states that need explaining: a key another program holds (with
/// ShareX running), recording with modifiers held, and a refused key.
#[test]
#[ignore]
fn shots_hotkey_states() {
    use crate::app::Action;
    let d = Dialog::HotkeySettings;
    let (w, h) = dialogs::size(d);
    let Some(mut rig) = Rig::new(w, h, true) else { return };
    let mut s = settings();
    let mut dl = Dialogs::new();
    dl.sharex_running = true;
    dl.hotkey_errors.insert(Action::Workflow(0), "Another program has these keys. ShareX is running and is the likely one: right-click its tray icon > Disable hotkeys, or exit it.".into());
    for _ in 0..3 {
        rig.frame(vec![], |ui, gpu| dl.ui(d, ui, gpu, &mut s, true));
    }
    rig.save("hotkeys-taken.png");
    dl.hotkey_errors.clear();
    dl.recording = Some(Action::Workflow(1));
    dl.recording_held = "Ctrl + Shift".into();
    for _ in 0..3 {
        rig.frame(vec![], |ui, gpu| dl.ui(d, ui, gpu, &mut s, true));
    }
    rig.save("hotkeys-recording.png");
    dl.recording_note = crate::hotkeys::blocks_typing("KeyD");
    dl.recording_held.clear();
    for _ in 0..3 {
        rig.frame(vec![], |ui, gpu| dl.ui(d, ui, gpu, &mut s, true));
    }
    rig.save("hotkeys-refused.png");
    // The task menu of the first row, with the Screen capture group open.
    dl.recording = None;
    dl.recording_note = None;
    for events in click(pos2(120.0, 108.0)).into_iter().chain(hover(pos2(120.0, 200.0))) {
        rig.frame(events, |ui, gpu| dl.ui(d, ui, gpu, &mut s, true));
    }
    rig.save("hotkeys-task-menu.png");
    // Hotkeys disabled, and the reset question.
    dl.task_menu_close();
    s.app_mut().set("DisableHotkeys", true);
    dl.ask_reset();
    for _ in 0..3 {
        rig.frame(vec![], |ui, gpu| dl.ui(d, ui, gpu, &mut s, true));
    }
    rig.save("hotkeys-reset.png");
    s.workflows.clear();
    dl.closed(d);
    for _ in 0..3 {
        rig.frame(vec![], |ui, gpu| dl.ui(d, ui, gpu, &mut s, true));
    }
    rig.save("hotkeys-empty.png");
}

#[test]
#[ignore]
fn shots_toast() {
    use crate::pipeline::Capture;
    use crate::toast::{self, Toast};
    let capture = Capture { bitmap: std::sync::Arc::new(fake_window(1280, 720, [0x30, 0x8C, 0xF2, 255])), rect: Rect::new(0, 0, 1280, 720), app: String::new(), title: String::new() };
    let (w, h) = toast::size(&capture);
    let Some(mut rig) = Rig::new(w, h, true) else { return };
    let mut t = Toast { capture, tex: None, copied: true, saved: Some("C:\\Users\\me\\Pictures\\LawyerX\\2026-12\\LawyerX_2026-12-03_14-02-11.png".into()), error: None, deadline: std::time::Instant::now(), hovered: false, uploading: false, link: None, link_copied: false, seq: 1, video: None };
    rig.frame(vec![], |ui, gpu| {
        toast::ui(ui, &mut t, gpu, true);
    });
    rig.save("toast.png");
    for events in hover(pos2(200.0, 120.0)) {
        rig.frame(events, |ui, gpu| {
            toast::ui(ui, &mut t, gpu, true);
        });
    }
    rig.save("toast-hover.png");
}

#[test]
#[ignore]
fn shots_editor() {
    use crate::editor::Editor;
    let Some(mut rig) = Rig::new(1280.0, 720.0, true) else { return };
    let mut ed = Editor::new(std::sync::Arc::new(fake_window(800, 480, [0x30, 0x8C, 0xF2, 255])), "test".into(), true);
    rig.frame(vec![], |ui, gpu| ed.ui(ui, gpu));
    rig.frame(vec![], |ui, gpu| ed.ui(ui, gpu));
    rig.save("editor.png");
    // The File menu (the File button follows the drag handle).
    let bar_x = (1280.0 - 1153.0) / 2.0;
    for events in click(pos2(bar_x + 4.0 + 14.0 + 4.0 + 27.0, 24.0)) {
        rig.frame(events, |ui, gpu| ed.ui(ui, gpu));
    }
    rig.save("editor-file-menu.png");
    // The border colour popup of the Arrow tool's options row.
    for events in click(pos2(640.0, 400.0)).into_iter().chain(click(pos2(640.0 - 40.0, 70.0))) {
        rig.frame(events, |ui, gpu| ed.ui(ui, gpu));
    }
    rig.save("editor-style.png");
    // The canvas menu.
    let right = |down| egui::Event::PointerButton { pos: pos2(700.0, 420.0), button: egui::PointerButton::Secondary, pressed: down, modifiers: egui::Modifiers::NONE };
    for events in [vec![egui::Event::Key { key: egui::Key::Escape, physical_key: None, pressed: false, repeat: false, modifiers: egui::Modifiers::NONE }], vec![egui::Event::PointerMoved(pos2(700.0, 420.0))], vec![right(true)], vec![right(false)], vec![], vec![]] {
        rig.frame(events, |ui, gpu| ed.ui(ui, gpu));
    }
    rig.save("editor-canvas-menu.png");
}

#[test]
#[ignore]
fn shots_overlay() {
    let (w, h) = (1280.0, 800.0);
    let Some(mut rig) = Rig::new(w, h, true) else { return };
    let mut desktop = Bitmap::filled(1280, 800, [0x8A, 0x5A, 0x2E, 255]);
    desktop.blit(&fake_window(700, 460, [0x30, 0x8C, 0xF2, 255]), 160, 120);
    desktop.blit(&fake_window(420, 300, [0x40, 0xB0, 0x50, 255]), 760, 360);
    let ms = monitors();
    let mut tex = None;
    for (name, purpose, drag) in [("overlay-hover.png", Purpose::Screenshot, false), ("overlay-drag.png", Purpose::Screenshot, true), ("overlay-colour.png", Purpose::ColorPicker, false), ("overlay-ruler.png", Purpose::Ruler, true)] {
        let mut s = Session::new(ms.clone(), Point::new(420, 300));
        s.purpose = purpose;
        s.set_snaps(vec![lx_platform::os::wins::SnapRect { rect: Rect::new(160, 120, 700, 460), hwnd: 1, window: true }]);
        s.pixel = Some((Point::new(420, 300), desktop.pixel(420, 300)));
        let m = ms[0].clone();
        let mut fx = overlay::Effects::default();
        let mut frame = |rig: &mut Rig, s: &mut Session, events: Vec<egui::Event>| {
            rig.frame(events, |ui, gpu| {
                if tex.is_none() {
                    tex = gpu.upload_pair(&desktop).map(|[linear, nearest]| FrameTex { linear, nearest });
                }
                overlay::draw(ui, s, &m, tex, &mut fx);
            });
        };
        frame(&mut rig, &mut s, vec![egui::Event::PointerMoved(pos2(420.0, 300.0))]);
        if drag {
            let press = egui::Event::PointerButton { pos: pos2(300.0, 200.0), button: egui::PointerButton::Primary, pressed: true, modifiers: egui::Modifiers::NONE };
            frame(&mut rig, &mut s, vec![egui::Event::PointerMoved(pos2(300.0, 200.0))]);
            frame(&mut rig, &mut s, vec![press]);
            frame(&mut rig, &mut s, vec![egui::Event::PointerMoved(pos2(620.0, 430.0))]);
            s.pixel = Some((Point::new(620, 430), desktop.pixel(620, 430)));
        }
        frame(&mut rig, &mut s, vec![]);
        rig.save(name);
    }
    // Quick capture off: the area stays, with its resize nodes; a square magnifier and the
    // screen crosshair.
    let mut s = Session::new(ms.clone(), Point::new(300, 200));
    s.set_snaps(vec![]);
    let mut o = overlay::RegionOpts { quick_capture: false, square_magnifier: true, screen_crosshair: true, ..Default::default() };
    o.custom_info = Some("X: $x, Y: $y$nR: $r, G: $g, B: $b$nHex: $hex".into());
    s.set_opts(o, 1.0);
    s.pixel = Some((Point::new(620, 430), desktop.pixel(620, 430)));
    let m = ms[0].clone();
    let mut fx = overlay::Effects::default();
    let press = |down| egui::Event::PointerButton { pos: if down { pos2(300.0, 200.0) } else { pos2(620.0, 430.0) }, button: egui::PointerButton::Primary, pressed: down, modifiers: egui::Modifiers::NONE };
    for events in [vec![egui::Event::PointerMoved(pos2(300.0, 200.0))], vec![press(true)], vec![egui::Event::PointerMoved(pos2(620.0, 430.0))], vec![press(false)], vec![]] {
        rig.frame(events, |ui, gpu| {
            if tex.is_none() {
                tex = gpu.upload_pair(&desktop).map(|[linear, nearest]| FrameTex { linear, nearest });
            }
            overlay::draw(ui, &mut s, &m, tex, &mut fx);
        });
    }
    rig.save("overlay-edit.png");

    // Multi-region: two picked areas stay undimmed and outlined, and the window under the
    // pointer is outlined as well.
    let mut s = Session::new(ms.clone(), Point::new(200, 150));
    s.set_snaps(vec![lx_platform::os::wins::SnapRect { rect: Rect::new(760, 360, 420, 300), hwnd: 2, window: true }]);
    s.set_opts(overlay::RegionOpts { multi_region: true, ..Default::default() }, 1.0);
    let button = |x: f32, y: f32, down| egui::Event::PointerButton { pos: pos2(x, y), button: egui::PointerButton::Primary, pressed: down, modifiers: egui::Modifiers::NONE };
    let mv = |x: f32, y: f32| egui::Event::PointerMoved(pos2(x, y));
    let steps = vec![
        vec![mv(200.0, 150.0)], vec![button(200.0, 150.0, true)], vec![mv(400.0, 300.0)], vec![button(400.0, 300.0, false)],
        vec![mv(450.0, 380.0)], vec![button(450.0, 380.0, true)], vec![mv(620.0, 520.0)], vec![button(620.0, 520.0, false)],
        vec![mv(1000.0, 600.0)], vec![],
    ];
    s.pixel = Some((Point::new(1000, 600), desktop.pixel(1000, 600)));
    for events in steps {
        rig.frame(events, |ui, gpu| {
            if tex.is_none() {
                tex = gpu.upload_pair(&desktop).map(|[linear, nearest]| FrameTex { linear, nearest });
            }
            overlay::draw(ui, &mut s, &m, tex, &mut fx);
        });
    }
    rig.save("overlay-multi.png");

    // The annotation toolbar at the top, and an arrow drawn with it.
    let mut s = Session::new(ms.clone(), Point::new(640, 400));
    s.set_snaps(vec![lx_platform::os::wins::SnapRect { rect: Rect::new(160, 120, 700, 460), hwnd: 1, window: true }]);
    s.annot.enabled = true;
    let key = |k| egui::Event::Key { key: k, physical_key: None, pressed: true, repeat: false, modifiers: egui::Modifiers::NONE };
    let steps = vec![
        vec![mv(640.0, 400.0)], vec![key(egui::Key::A)], vec![], vec![button(400.0, 500.0, true)], vec![mv(600.0, 300.0)], vec![mv(700.0, 250.0)], vec![button(700.0, 250.0, false)], vec![mv(900.0, 600.0)], vec![],
    ];
    for events in steps {
        rig.frame(events, |ui, gpu| {
            if tex.is_none() {
                tex = gpu.upload_pair(&desktop).map(|[linear, nearest]| FrameTex { linear, nearest });
            }
            overlay::draw(ui, &mut s, &m, tex, &mut fx);
        });
    }
    rig.save("overlay-annotate.png");
}

#[test]
#[ignore]
fn shots_light_theme() {
    let ms = monitors();
    let s = settings();
    let Some(mut rig) = Rig::new(900.0, 580.0, false) else { return };
    let mut main = MainWin::new();
    rig.frame(vec![], |ui, gpu| main.ui(ui, gpu, &s, &ms, false));
    main.set_results(1, entries());
    for e in entries() {
        main.set_thumbnail(e.id, Some(fake_window(e.width / 4, e.height / 4, [0xF2, 0x8C, 0x30, 255])));
    }
    for events in [vec![], vec![]].into_iter().chain(click(pos2(60.0, 140.0))).chain(hover(pos2(250.0, 160.0))) {
        rig.frame(events, |ui, gpu| main.ui(ui, gpu, &s, &ms, false));
    }
    rig.save("light-main.png");

    let Some(mut rig) = Rig::new(1000.0, 640.0, false) else { return };
    let mut ed = crate::editor::Editor::new(std::sync::Arc::new(fake_window(800, 480, [0x30, 0x8C, 0xF2, 255])), "test".into(), false);
    rig.frame(vec![], |ui, gpu| ed.ui(ui, gpu));
    rig.frame(vec![], |ui, gpu| ed.ui(ui, gpu));
    rig.save("light-editor.png");

    let d = Dialog::HotkeySettings;
    let (w, h) = dialogs::size(d);
    let Some(mut rig) = Rig::new(w, h, false) else { return };
    let mut s = settings();
    let mut dl = Dialogs::new();
    for _ in 0..3 {
        rig.frame(vec![], |ui, gpu| dl.ui(d, ui, gpu, &mut s, false));
    }
    rig.save("light-hotkeys.png");
}

/// First frame (fresh interface context: glyphs and icons rasterised) against the next
/// one, per window. `cargo test -p lawyerx --release first_frames -- --ignored --nocapture`
#[test]
#[ignore]
fn first_frames() {
    let ms_ = |t: std::time::Instant| t.elapsed().as_secs_f64() * 1000.0;
    let s = settings();
    let mons = monitors();
    {
        let Some(mut rig) = Rig::new(900.0, 580.0, true) else { return };
        let mut main = MainWin::new();
        let t = std::time::Instant::now();
        rig.frame(vec![], |ui, gpu| main.ui(ui, gpu, &s, &mons, true));
        let first = ms_(t);
        let t = std::time::Instant::now();
        rig.frame(vec![], |ui, gpu| main.ui(ui, gpu, &s, &mons, true));
        println!("main window: first frame {first:.1} ms, next {:.2} ms", ms_(t));
    }
    for d in [Dialog::HotkeySettings, Dialog::TaskSettings, Dialog::History] {
        let (w, h) = dialogs::size(d);
        let Some(mut rig) = Rig::new(w, h, true) else { return };
        let mut st = settings();
        let mut dl = Dialogs::new();
        let t = std::time::Instant::now();
        rig.frame(vec![], |ui, gpu| dl.ui(d, ui, gpu, &mut st, true));
        let first = ms_(t);
        let t = std::time::Instant::now();
        rig.frame(vec![], |ui, gpu| dl.ui(d, ui, gpu, &mut st, true));
        println!("{d:?}: first frame {first:.1} ms, next {:.2} ms", ms_(t));
    }
    {
        let Some(mut rig) = Rig::new(1280.0, 800.0, true) else { return };
        let mut ed = crate::editor::Editor::new(std::sync::Arc::new(fake_window(1200, 700, [0x30, 0x8C, 0xF2, 255])), "t".into(), true);
        let t = std::time::Instant::now();
        rig.frame(vec![], |ui, gpu| ed.ui(ui, gpu));
        let first = ms_(t);
        let t = std::time::Instant::now();
        rig.frame(vec![], |ui, gpu| ed.ui(ui, gpu));
        println!("editor: first frame {first:.1} ms, next {:.2} ms", ms_(t));
    }
    {
        // The card shown after every capture: its first frame includes uploading the image.
        use crate::pipeline::Capture;
        use crate::toast::{self, Toast};
        let capture = Capture { bitmap: std::sync::Arc::new(fake_window(2560, 1440, [0x30, 0x8C, 0xF2, 255])), rect: Rect::new(0, 0, 2560, 1440), app: String::new(), title: String::new() };
        let (w, h) = toast::size(&capture);
        let Some(mut rig) = Rig::new(w, h, true) else { return };
        let mut card = Toast { capture, tex: None, copied: true, saved: None, error: None, deadline: std::time::Instant::now(), hovered: false, uploading: false, link: None, link_copied: false, seq: 1, video: None };
        let t = std::time::Instant::now();
        rig.frame(vec![], |ui, gpu| {
            toast::ui(ui, &mut card, gpu, true);
        });
        let first = ms_(t);
        let t = std::time::Instant::now();
        rig.frame(vec![], |ui, gpu| {
            toast::ui(ui, &mut card, gpu, true);
        });
        println!("toast (2560x1440 capture): first frame {first:.1} ms, next {:.2} ms", ms_(t));
    }
}

/// Drawing one overlay frame at 2560x1440 (frozen screen, dim, magnifier, labels), warm.
/// `cargo test -p lawyerx --release overlay_frame_cost -- --ignored --nocapture`
#[test]
#[ignore]
fn overlay_frame_cost() {
    let (w, h) = (2560.0, 1440.0);
    let Some(mut rig) = Rig::new(w, h, true) else { return };
    let desktop = fake_window(2560, 1440, [0x30, 0x8C, 0xF2, 255]);
    let ms = vec![MonitorInfo { id: "M".into(), rect: Rect::new(0, 0, 2560, 1440), scale: 1.0, primary: true, hdr: false, refresh_hz: 165.0 }];
    let mut s = Session::new(ms.clone(), Point::new(900, 600));
    let m = ms[0].clone();
    let mut tex = None;
    let mut fx = overlay::Effects::default();
    let mut times = Vec::new();
    for i in 0..120 {
        let at = pos2(900.0 + (i % 40) as f32 * 3.0, 600.0);
        s.pixel = Some((Point::new(at.x as i32, at.y as i32), [200, 200, 200, 255]));
        let t = std::time::Instant::now();
        rig.frame(vec![egui::Event::PointerMoved(at)], |ui, gpu| {
            if tex.is_none() {
                tex = gpu.upload_pair(&desktop).map(|[linear, nearest]| FrameTex { linear, nearest });
            }
            overlay::draw(ui, &mut s, &m, tex, &mut fx);
        });
        if i >= 20 {
            times.push(t.elapsed().as_secs_f64() * 1000.0);
        }
    }
    times.sort_by(|a, b| a.partial_cmp(b).unwrap());
    println!("overlay frame 2560x1440 (CPU: interface, tessellation, draw calls): median {:.2} ms, p95 {:.2} ms", times[times.len() / 2], times[times.len() * 95 / 100]);
}

#[test]
#[ignore]
fn shots_beautify() {
    if let Some(dir) = std::env::var_os("LAWYERX_TEST_OUT") {
        let src = fake_window(900, 520, [0x30, 0x8C, 0xF2, 255]);
        let out = lx_core::beautify::beautify(&src, &settings().beautify_options());
        std::fs::write(std::path::Path::new(&dir).join("beautify.png"), lx_core::encode::png_bytes(&out, lx_core::encode::PngEffort::Fast).unwrap()).unwrap();
    }
}

#[test]
#[ignore]
fn shots_light_dialogs() {
    for d in [Dialog::ApplicationSettings, Dialog::TaskSettings, Dialog::History, Dialog::CustomUploaders] {
        let (w, h) = dialogs::size(d);
        let Some(mut rig) = Rig::new(w, h, false) else { return };
        let mut s = settings();
        let mut dl = Dialogs::new();
        rig.frame(vec![], |ui, gpu| dl.ui(d, ui, gpu, &mut s, false));
        dl.set_results(dialogs::HISTORY_SERIAL + 1, entries(), 7);
        if d == Dialog::TaskSettings {
            for events in click(pos2(60.0, 47.0)) {
                rig.frame(events, |ui, gpu| dl.ui(d, ui, gpu, &mut s, false));
            }
        }
        for _ in 0..3 {
            rig.frame(vec![], |ui, gpu| dl.ui(d, ui, gpu, &mut s, false));
        }
        rig.save(&format!("light-{d:?}.png").to_lowercase());
    }
}

#[test]
#[ignore]
fn shots_history_menu() {
    let d = Dialog::History;
    let (w, h) = dialogs::size(d);
    let Some(mut rig) = Rig::new(w, h, true) else { return };
    let mut s = settings();
    let mut dl = Dialogs::new();
    rig.frame(vec![], |ui, gpu| dl.ui(d, ui, gpu, &mut s, true));
    dl.set_results(dialogs::HISTORY_SERIAL + 1, entries(), 7);
    rig.frame(vec![], |ui, gpu| dl.ui(d, ui, gpu, &mut s, true));
    let at = pos2(300.0, 102.0);
    let right = |pressed| egui::Event::PointerButton { pos: at, button: egui::PointerButton::Secondary, pressed, modifiers: egui::Modifiers::NONE };
    for events in [vec![egui::Event::PointerMoved(at)], vec![right(true)], vec![right(false)], vec![]].into_iter().chain(hover(pos2(330.0, 140.0))) {
        rig.frame(events, |ui, gpu| dl.ui(d, ui, gpu, &mut s, true));
    }
    rig.save("history-menu.png");
}

/// The shared settings window pieces (settingsui.rs) on a sample page: every kind of control,
/// a row, the override card, a greyed card, then the same with a search typed in.
#[test]
#[ignore]
fn shots_settings_controls() {
    use crate::settingsui::{NavItem, SettingsUi};
    let nav = vec![
        NavItem::new("task", "Task", "settings").with(vec![NavItem::new("notifications", "Notifications", "bell")]),
        NavItem::new("image", "Image", "image").with(vec![NavItem::new("effects", "Effects", "magic-wand"), NavItem::new("thumbnail", "Thumbnail", "image-thumbnailer")]),
        NavItem::new("capture", "Capture", "camera"),
    ];
    for dark in [true, false] {
        let Some(mut rig) = Rig::new(950.0, 720.0, dark) else { return };
        let sx = crate::sx::Sx::of(dark);
        let mut st = SettingsUi::new("capture");
        let (mut over, mut cursor, mut delay, mut fmt, mut name, mut fps) = (true, true, 0.0f64, 0usize, "%y-%mo-%d_%h-%mi".to_string(), 30i64);
        let mut draw = |st: &mut SettingsUi, ui: &mut egui::Ui| {
            st.show(ui, &sx, &nav, |id, p| {
                if id != "capture" {
                    p.card("Sample", |p| p.label(id));
                    return;
                }
                p.override_card(&mut over, "Override capture settings");
                p.card("Capture", |p| {
                    p.check("Show cursor in screenshots", &mut cursor);
                    p.row("Screenshot delay:", Some("Seconds to wait before capturing"), |p| p.number(&mut delay, 0.0, 10.0, 0.1, 1));
                    p.row("Image format:", None, |p| p.combo("fmt", &mut fmt, &["PNG", "JPEG", "GIF", "BMP", "TIFF", "WebP"], &[true, true, false, false, false, false]));
                    p.row("File name:", None, |p| p.text(&mut name));
                    p.hint("Use %y, %mo, %d for the date.");
                    p.check_soon("Capture with transparency", false);
                    p.line(|p| {
                        p.button("Open folder");
                        p.button_soon("Test");
                    });
                });
                p.card_enabled(false, "Screen recording", |p| {
                    p.row("Frames per second:", None, |p| p.number_i(&mut fps, 1, 120, 1));
                    p.check("Show recording bar", &mut cursor);
                });
            });
        };
        for _ in 0..3 {
            rig.frame(vec![], |ui, _| draw(&mut st, ui));
        }
        rig.save(if dark { "settings-controls.png" } else { "light-settings-controls.png" });
        if dark {
            st.search = "format".into();
            for _ in 0..3 {
                rig.frame(vec![], |ui, _| draw(&mut st, ui));
            }
            rig.save("settings-search.png");
        }
    }
}

/// Task settings (taskwin.rs): the defaults on several pages, and one hotkey's Task page with
/// its override cards, in both themes.
#[test]
#[ignore]
fn shots_task_settings() {
    use crate::taskwin::TaskWin;
    let (w, h) = crate::taskwin::SIZE;
    for dark in [true, false] {
        let Some(mut rig) = Rig::new(w, h, dark) else { return };
        let mut s = settings();
        let pages: &[(Option<usize>, &'static str)] = if dark {
            &[(None, "general-notifications"), (None, "image"), (None, "capture"), (None, "capture-screen-recorder"), (None, "upload-file-naming"), (None, "advanced"), (Some(7), "task"), (Some(7), "capture"), (Some(0), "task")]
        } else {
            &[(None, "capture"), (Some(7), "task")]
        };
        for (row, page) in pages {
            let mut tw = TaskWin::new(*row);
            tw.ui.selected = page;
            for _ in 0..3 {
                rig.frame(vec![], |ui, _| tw.show(ui, &mut s, dark));
            }
            let row_name = row.map(|r| format!("-row{r}")).unwrap_or_default();
            rig.save(&format!("{}task-{page}{row_name}.png", if dark { "" } else { "light-" }));
        }
        // The Actions page with two actions, then its editor open.
        s.task_mut().set("ExternalPrograms", serde_json::json!([
            { "IsActive": true, "Name": "Paint", "Path": "%windir%\\system32\\mspaint.exe", "Args": "\"$input\"" },
            { "IsActive": false, "Name": "Optimise PNG", "Path": "C:\\Tools\\oxipng.exe", "Args": "-o 4 \"$input\"", "Extensions": "png", "HiddenWindow": true }
        ]));
        let mut tw = TaskWin::new(None);
        tw.ui.selected = "actions";
        tw.actions.selected = Some(1);
        for _ in 0..3 {
            rig.frame(vec![], |ui, _| tw.show(ui, &mut s, dark));
        }
        rig.save(&format!("{}task-actions.png", if dark { "" } else { "light-" }));
        tw.actions.add();
        for _ in 0..3 {
            rig.frame(vec![], |ui, _| tw.show(ui, &mut s, dark));
        }
        rig.save(&format!("{}task-action-editor.png", if dark { "" } else { "light-" }));
    }
}

/// Application settings (appwin.rs) on its pages, dark, and one page light.
#[test]
#[ignore]
fn shots_app_settings() {
    use crate::appwin::AppWin;
    let (w, h) = crate::appwin::SIZE;
    for dark in [true, false] {
        let Some(mut rig) = Rig::new(w, h, dark) else { return };
        let mut s = settings();
        let pages: &[&'static str] = if dark { &["general", "theme", "integration", "paths", "main-window", "history", "advanced"] } else { &["general"] };
        for page in pages {
            let mut aw = AppWin::new();
            aw.ui.selected = page;
            for _ in 0..3 {
                rig.frame(vec![], |ui, _| aw.show(ui, &mut s, dark));
            }
            rig.save(&format!("{}app-{page}.png", if dark { "" } else { "light-" }));
        }
    }
}

/// How long the region overlay takes to draw one frame of one monitor: building the shapes,
/// tessellating them, and painting (2560 x 1440, a large hovered window, the screen
/// crosshair, the magnifier, three picked areas).
#[test]
#[ignore]
fn bench_overlay_draw() {
    let (w, h) = (2560.0, 1440.0);
    let Some(mut rig) = Rig::new(w, h, true) else { return };
    let ms = vec![MonitorInfo { id: "M".into(), rect: Rect::new(0, 0, 2560, 1440), scale: 1.0, primary: true, hdr: false, refresh_hz: 60.0 }];
    let desktop = Bitmap::filled(2560, 1440, [0x8A, 0x5A, 0x2E, 255]);
    let mut tex = None;
    for (label, multi) in [("hover", false), ("multi-region", true)] {
        let mut s = Session::new(ms.clone(), Point::new(1200, 700));
        s.set_snaps(vec![lx_platform::os::wins::SnapRect { rect: Rect::new(40, 30, 2480, 1380), hwnd: 1, window: true }]);
        s.set_opts(overlay::RegionOpts { screen_crosshair: true, multi_region: multi, ..Default::default() }, 1.0);
        let m = ms[0].clone();
        let mut fx = overlay::Effects::default();
        let mv = |x: f32, y: f32| egui::Event::PointerMoved(pos2(x, y));
        let button = |x: f32, y: f32, down| egui::Event::PointerButton { pos: pos2(x, y), button: egui::PointerButton::Primary, pressed: down, modifiers: egui::Modifiers::NONE };
        if multi {
            for (a, b) in [((100.0, 100.0), (900.0, 600.0)), ((1000.0, 200.0), (2000.0, 1200.0)), ((300.0, 800.0), (800.0, 1300.0))] {
                for ev in [vec![mv(a.0, a.1)], vec![button(a.0, a.1, true)], vec![mv(b.0, b.1)], vec![button(b.0, b.1, false)]] {
                    rig.frame(ev, |ui, gpu| {
                        if tex.is_none() {
                            tex = gpu.upload_pair(&desktop).map(|[linear, nearest]| FrameTex { linear, nearest });
                        }
                        overlay::draw(ui, &mut s, &m, tex, &mut fx);
                    });
                }
            }
        }
        let n = 300;
        let mut times = Vec::with_capacity(n);
        for i in 0..n {
            let x = 1100.0 + (i % 50) as f32 * 3.0;
            let t = std::time::Instant::now();
            rig.frame(vec![mv(x, 700.0)], |ui, gpu| {
                if tex.is_none() {
                    tex = gpu.upload_pair(&desktop).map(|[linear, nearest]| FrameTex { linear, nearest });
                }
                overlay::draw(ui, &mut s, &m, tex, &mut fx);
            });
            times.push(t.elapsed().as_secs_f64() * 1000.0);
        }
        times.sort_by(|a, b| a.partial_cmp(b).unwrap());
        let mean = times.iter().sum::<f64>() / n as f64;
        eprintln!("overlay draw ({label}): mean {mean:.3} ms, median {:.3} ms, p95 {:.3} ms, max {:.3} ms", times[n / 2], times[n * 95 / 100], times[n - 1]);
    }
}

/// The editor's shapes in ShareX's styles: filled and dashed boxes, the five arrow heads,
/// smoothed freehand with a head, outlined text and steps.
#[test]
#[ignore]
fn shots_editor_shapes() {
    use crate::editor::Editor;
    use lx_core::annotate::{ArrowHead, Dash, Pt, Shape, Style};
    let Some(mut rig) = Rig::new(1280.0, 720.0, true) else { return };
    let mut ed = Editor::new(std::sync::Arc::new(Bitmap::filled(1000, 560, [0xF4, 0xF4, 0xF4, 255])), "test".into(), true);
    let base = Style::default();
    let d = &mut ed.doc;
    d.add(Shape::Rect { a: Pt::new(40.0, 40.0), b: Pt::new(220.0, 160.0) }, Style { fill: [0x30, 0x8C, 0xF2, 0x80], ..base });
    d.add(Shape::Rect { a: Pt::new(260.0, 40.0), b: Pt::new(440.0, 160.0) }, Style { dash: Dash::Dash, radius: 15.0, ..base });
    d.add(Shape::Ellipse { a: Pt::new(480.0, 40.0), b: Pt::new(660.0, 160.0) }, Style { dash: Dash::DashDot, width: 6.0, ..base });
    d.add(Shape::Line { from: Pt::new(700.0, 60.0), to: Pt::new(960.0, 140.0) }, Style { dash: Dash::Dot, width: 6.0, ..base });
    for (k, head) in ArrowHead::ALL.iter().enumerate() {
        let y = 220.0 + k as f32 * 50.0;
        d.add(Shape::Arrow { from: Pt::new(40.0, y), to: Pt::new(300.0, y) }, Style { arrow: *head, ..base });
    }
    let wave: Vec<Pt> = (0..60).map(|i| Pt::new(360.0 + i as f32 * 5.0, 260.0 + (i as f32 * 0.25).sin() * 40.0)).collect();
    d.add(Shape::Pen { points: wave }, Style { freehand_arrow: true, ..base });
    d.add(Shape::Text { at: Pt::new(360.0, 360.0), text: "Outlined text".into() }, Style { width: 8.0, size: 48.0, ..base });
    let step = Style { rgb: [0, 0, 0], alpha: 0, size: 30.0, fill: [0xF2, 0x3C, 0x3C, 255], ..base };
    d.add(Shape::Step { at: Pt::new(760.0, 260.0), number: 1 }, step);
    d.add(Shape::Step { at: Pt::new(840.0, 260.0), number: 12 }, step);
    d.add(Shape::Rect { a: Pt::new(720.0, 340.0), b: Pt::new(940.0, 460.0) }, Style { shadow: true, fill: [255, 255, 255, 255], ..base });
    for _ in 0..3 {
        rig.frame(vec![], |ui, gpu| ed.ui(ui, gpu));
    }
    rig.save("editor-shapes-sharex.png");
}

/// ShareX's History window with a few items, one selected, and its right-click menu.
#[test]
#[ignore]
fn shots_history_window() {
    use crate::historywin::HistoryWin;
    let Some(mut rig) = Rig::new(1300.0, 700.0, true) else { return };
    let mut s = settings();
    let mut w = HistoryWin::new();
    let now = 1_764_800_000_000i64;
    let items: Vec<Entry> = (0..40)
        .map(|i| Entry {
            id: 100 - i,
            created_ms: now - i * 3_600_000,
            kind: if i % 7 == 3 { MediaKind::Video } else { MediaKind::Image },
            path: Some(format!(r"C:\Users\me\Documents\LawyerX\Screenshots\2026-12\Code_{i:02}.png")),
            width: 1920,
            height: 1080,
            bytes: 123_456,
            app: "Code.exe".into(),
            title: format!("Window {i}"),
            text: String::new(),
            url: (i % 3 == 0).then(|| format!("https://i.example.com/{i}.png")),
            tags: if i % 5 == 1 { vec!["Favorite".into()] } else { vec![] },
            pinned: false,
        })
        .collect();
    w.set_items(items);
    for _ in 0..3 {
        rig.frame(vec![], |ui, gpu| w.show(ui, gpu, &mut s, true));
    }
    rig.save("history.png");
    let right = |down| egui::Event::PointerButton { pos: pos2(300.0, 220.0), button: egui::PointerButton::Secondary, pressed: down, modifiers: egui::Modifiers::NONE };
    for events in [vec![egui::Event::PointerMoved(pos2(300.0, 220.0))], vec![right(true)], vec![right(false)], vec![], vec![]] {
        rig.frame(events, |ui, gpu| w.show(ui, gpu, &mut s, true));
    }
    rig.save("history-menu.png");
}

/// ShareX's Image history window: thumbnail cards, a favorite, a video, a selection, the menu
/// and the settings dialog.
#[test]
#[ignore]
fn shots_image_history_window() {
    use crate::historywin::{HistRequest, HistoryWin};
    let Some(mut rig) = Rig::new(1100.0, 720.0, true) else { return };
    let mut s = settings();
    let mut w = HistoryWin::new_images();
    let now = 1_764_800_000_000i64;
    let items: Vec<Entry> = (0..60)
        .map(|i| Entry {
            id: 200 - i,
            created_ms: now - i * 3_600_000,
            kind: if i % 7 == 3 { MediaKind::Video } else { MediaKind::Image },
            path: Some(if i % 7 == 3 { format!(r"C:\Users\me\Videos\LawyerX\Recording_{i:02}.mp4") } else { format!(r"C:\Users\me\Documents\LawyerX\Screenshots\2026-12\Code_{i:02}.png") }),
            width: 1920,
            height: 1080,
            bytes: 123_456,
            app: "Code.exe".into(),
            title: format!("Window {i}"),
            text: String::new(),
            url: None,
            tags: if i % 5 == 1 { vec!["Favorite".into()] } else { vec![] },
            pinned: false,
        })
        .collect();
    w.set_items(items);
    let feed = |w: &mut HistoryWin| {
        let ids: Vec<i64> = w.requests.drain(..).filter_map(|r| if let HistRequest::Thumbnail(id) = r { Some(id) } else { None }).collect();
        for id in ids {
            // Leave one card loading.
            if id == 196 {
                continue;
            }
            let shade = (id * 37 % 200) as u8;
            w.set_thumbnail(id, Some(fake_window(480, 270, [shade, 0x60, 0xC0 - shade / 2, 255])));
        }
    };
    for _ in 0..4 {
        rig.frame(vec![], |ui, gpu| w.show(ui, gpu, &mut s, true));
        feed(&mut w);
    }
    // Select a card with a press (and keep the pointer down so it does not open).
    let at = pos2(400.0, 200.0);
    let press = |down| egui::Event::PointerButton { pos: at, button: egui::PointerButton::Primary, pressed: down, modifiers: egui::Modifiers::NONE };
    for events in [vec![egui::Event::PointerMoved(at)], vec![press(true)], vec![]] {
        rig.frame(events, |ui, gpu| w.show(ui, gpu, &mut s, true));
        feed(&mut w);
    }
    rig.save("image-history.png");
    assert!(!w.requests.iter().any(|r| matches!(r, HistRequest::OpenPath(_))));
    let right = |down| egui::Event::PointerButton { pos: at, button: egui::PointerButton::Secondary, pressed: down, modifiers: egui::Modifiers::NONE };
    for events in [vec![press(false), egui::Event::PointerMoved(at)], vec![right(true)], vec![right(false)], vec![], vec![]] {
        rig.frame(events, |ui, gpu| w.show(ui, gpu, &mut s, true));
        feed(&mut w);
    }
    rig.save("image-history-menu.png");
    let esc = egui::Event::Key { key: egui::Key::Escape, physical_key: None, pressed: true, repeat: false, modifiers: egui::Modifiers::NONE };
    rig.frame(vec![esc], |ui, gpu| w.show(ui, gpu, &mut s, true));
    w.open_settings(&s);
    for events in [vec![], vec![], vec![]] {
        rig.frame(events, |ui, gpu| w.show(ui, gpu, &mut s, true));
        feed(&mut w);
    }
    rig.save("image-history-settings.png");
}

/// ShareX's Debug log window with a few lines, then its upload warning.
#[test]
#[ignore]
fn shots_debug_log_window() {
    let Some(mut rig) = Rig::new(850.0, 600.0, true) else { return };
    for l in ["LawyerX 0.1.0 started", "Settings loaded in 3 ms", "Hotkeys registered: 12", "Region capture: 2560x1440 at 0,0", r"Saved C:\Users\me\Pictures\LawyerX\2026-12\Code_01.png", "Upload done: https://i.example.com/abc.png"] {
        crate::logger::push_for_test(l);
    }
    let mut w = crate::debuglog::DebugLogWin::default();
    for _ in 0..3 {
        rig.frame(vec![], |ui, _| w.show(ui, true));
    }
    rig.save("debug-log.png");
    w.ask_upload();
    for _ in 0..2 {
        rig.frame(vec![], |ui, _| w.show(ui, true));
    }
    rig.save("debug-log-upload.png");
}

/// ShareX's About window, then its clicker game with the store open.
#[test]
#[ignore]
fn shots_about_window() {
    let Some(mut rig) = Rig::new(920.0, 540.0, true) else { return };
    let mut w = crate::about::AboutWin::default();
    for _ in 0..3 {
        rig.frame(vec![], |ui, _| w.show(ui, true));
    }
    rig.save("about.png");
    w.click_for_test(140);
    // A real press on the logo too, for the effects.
    let at = pos2(150.0, 150.0);
    let press = |down| egui::Event::PointerButton { pos: at, button: egui::PointerButton::Primary, pressed: down, modifiers: egui::Modifiers::NONE };
    for events in [vec![egui::Event::PointerMoved(at)], vec![press(true)], vec![press(false)], vec![], vec![]] {
        rig.frame(events, |ui, _| w.show(ui, true));
    }
    rig.save("about-clicker.png");
}

/// ShareX's Hash checker: a match, two files that differ, and a check under way.
#[test]
#[ignore]
fn shots_hash_checker() {
    for (name, compare, working, dark) in [("hash-checker.png", false, false, true), ("hash-checker-compare.png", true, false, true), ("hash-checker-working.png", false, true, true), ("hash-checker-light.png", true, false, false)] {
        let h = crate::hashcheck::height(compare);
        let Some(mut rig) = Rig::new(700.0, h, dark) else { return };
        let mut w = crate::hashcheck::HashWin::sample(compare, working);
        let mut out = crate::tools::Out::default();
        for _ in 0..3 {
            rig.frame(vec![], |ui, _| w.show(ui, dark, &mut out));
        }
        rig.save(name);
    }
}

/// ShareX's Directory indexer: before a folder, a text index, and an HTML one.
#[test]
#[ignore]
fn shots_directory_indexer() {
    use lx_core::indexer::{FileEntry, Folder, Output, Settings as Opts};
    let mut root = Folder::new(r"C:\Users\me\Documents\Projects");
    root.files = vec![FileEntry { name: "notes.md".into(), len: 4_210 }, FileEntry { name: "todo.txt".into(), len: 312 }];
    let mut app = Folder::new(r"C:\Users\me\Documents\Projects\app");
    app.files = (1..=14).map(|i| FileEntry { name: format!("module_{i:02}.rs"), len: 1_000 * i }).collect();
    root.folders = vec![app, Folder::new(r"C:\Users\me\Documents\Projects\assets")];
    root.update();
    let footer = lx_core::indexer::Footer { product: "LawyerX".into(), when: "2026-12-03 at 10:00:00 UTC".into() };
    let text = lx_core::indexer::text(&root, &Opts::default(), &footer);
    let mut s = settings();
    for (name, output, source) in [("dir-indexer-empty.png", Output::Html, String::new()), ("dir-indexer-text.png", Output::Txt, text), ("dir-indexer-html.png", Output::Html, "<html></html>".to_string())] {
        let Some(mut rig) = Rig::new(980.0, 680.0, true) else { return };
        let mut w = crate::dirindex::DirIndexWin::sample(output, &source);
        let mut out = crate::tools::Out::default();
        for _ in 0..3 {
            rig.frame(vec![], |ui, _| w.show(ui, &mut s, true, &mut out));
        }
        rig.save(name);
    }
}

/// ShareX's Clipboard viewer with made-up formats: text, an image, raw bytes, an empty one.
#[test]
#[ignore]
fn shots_clipboard_viewer() {
    use lx_platform::os::tools::ClipValue;
    let formats = || {
        vec![
            ("UnicodeText".to_string(), ClipValue::Text("fn main() {\r\n    println!(\"Hello from the clipboard\");\r\n}\r\n".into())),
            ("PNG".to_string(), ClipValue::Image(fake_window(640, 400, [0x09, 0xAA, 0xFF, 255]))),
            ("HTML Format".to_string(), ClipValue::Bytes(b"Version:0.9\r\nStartHTML:00000097".to_vec())),
            ("CF_LOCALE".to_string(), ClipValue::Empty),
            ("Format17".to_string(), ClipValue::Image(fake_window(320, 200, [0xF2, 0x3C, 0x3C, 255]))),
        ]
    };
    for (name, pick, dark) in [("clipboard-viewer-text.png", 0usize, true), ("clipboard-viewer-image.png", 1, true), ("clipboard-viewer-bytes.png", 2, false), ("clipboard-viewer-none.png", 3, true)] {
        let Some(mut rig) = Rig::new(900.0, 580.0, dark) else { return };
        let mut w = crate::clipview::ClipViewWin::with(formats());
        let item = pos2(16.0 + 13.0 + 20.0, 16.0 + 13.0 + 20.0 + 10.0 + 34.0 * pick as f32 + 17.0);
        let mut steps = click(item);
        steps.push(vec![]);
        for ev in steps {
            rig.frame(ev, |ui, _| w.show(ui, dark));
        }
        rig.save(name);
    }
}

/// ShareX's Monitor test: each mode with its panel, and the colour flyout.
#[test]
#[ignore]
fn shots_monitor_test() {
    use crate::monitortest::{Mode, MonitorTestWin};
    for (name, mode, click_at) in [("monitor-test-gray.png", Mode::Grayscale, None), ("monitor-test-rgb.png", Mode::Rgb, Some(pos2(700.0, 159.0))), ("monitor-test-gradient.png", Mode::Gradient, None), ("monitor-test-pattern.png", Mode::Pattern, None), ("monitor-test-motion.png", Mode::Motion, None)] {
        let Some(mut rig) = Rig::new(1280.0, 720.0, true) else { return };
        let mut w = MonitorTestWin::sample(mode);
        let mut out = crate::tools::Out::default();
        let mut steps = vec![vec![], vec![]];
        if let Some(at) = click_at {
            steps.extend(click(at));
        }
        for ev in steps {
            rig.frame(ev, |ui, _| w.show(ui, true, &mut out));
        }
        rig.save(name);
    }
}

/// ShareX's Network monitor with a made-up hour: latency, two drops, the events.
#[test]
#[ignore]
fn shots_network_monitor() {
    use lx_core::netmon::{Event, Sample};
    let now = chrono::Local::now().timestamp_millis();
    let samples: Vec<Sample> = (0..150)
        .map(|i| {
            let at = now - (150 - i) * 2000;
            let down = (40..44).contains(&i) || (110..112).contains(&i);
            Sample { at_ms: at, success: !down, latency: (!down).then_some(12.0 + ((i * 7) % 23) as f64 + if i % 31 == 0 { 40.0 } else { 0.0 }) }
        })
        .collect();
    let events = vec![
        Event { at_ms: now - 38 * 2000, connected: true },
        Event { at_ms: now - 40 * 2000, connected: false },
        Event { at_ms: now - 106 * 2000, connected: true },
        Event { at_ms: now - 110 * 2000, connected: false },
        Event { at_ms: now - 150 * 2000, connected: true },
    ];
    for (name, dark, empty) in [("network-monitor.png", true, false), ("network-monitor-light.png", false, false), ("network-monitor-empty.png", true, true)] {
        let Some(mut rig) = Rig::new(1080.0, 760.0, dark) else { return };
        let mut w = if empty { crate::netmon::NetMonWin::sample(vec![], vec![], None) } else { crate::netmon::NetMonWin::sample(samples.clone(), events.clone(), Some(true)) };
        let mut out = crate::tools::Out::default();
        for _ in 0..3 {
            rig.frame(vec![], |ui, _| w.show(ui, dark, &mut out));
        }
        rig.save(name);
    }
}

/// ShareX's Inspect window: nothing picked, a window, a control; and the picker's layer over a
/// made-up desktop.
#[test]
#[ignore]
fn shots_inspect_window() {
    for (name, sample, dark) in [("inspect-empty.png", None, true), ("inspect-window.png", Some(true), true), ("inspect-control.png", Some(false), false)] {
        let Some(mut rig) = Rig::new(940.0, 650.0, dark) else { return };
        let mut w = match sample {
            Some(top) => crate::inspectwin::InspectWin::sample(top),
            None => Default::default(),
        };
        let mut out = crate::tools::Out::default();
        for _ in 0..3 {
            rig.frame(vec![], |ui, _| w.show(ui, dark, &mut out));
        }
        rig.save(name);
    }
    // The picker: its panel drawn by egui, laid over a desktop as the layered window shows it.
    let Some(mut rig) = Rig::new(900.0, 46.0, true) else { return };
    let Some(panel) = crate::inspectwin::picker_panel(&mut rig.painter, &theme::Fonts::load(), true, true, 1.0) else { return };
    let (w, h) = (1280u32, 720u32);
    let desk = fake_window(w, h, [0x40, 0x90, 0x20, 255]);
    let layer = lx_platform::os::inspect::layer_pixels(w, h, &panel, 16);
    let mut out = desk.clone();
    for y in 0..h {
        for x in 0..w {
            let i = ((y * w + x) * 4) as usize;
            let a = layer[i + 3] as u32;
            let d = desk.pixel(x, y);
            let mix = |c: usize| (layer[i + c] as u32 + d[c] as u32 * (255 - a) / 255) as u8;
            out.set_pixel(x, y, [mix(0), mix(1), mix(2), 255]);
        }
    }
    if let Some(dir) = std::env::var_os("LAWYERX_TEST_OUT") {
        std::fs::write(std::path::Path::new(&dir).join("inspect-picker.png"), lx_core::encode::png_bytes(&out, lx_core::encode::PngEffort::Fast).unwrap()).unwrap();
    }
}

/// ShareX's Borderless window: a remembered title, and the not-found error.
#[test]
#[ignore]
fn shots_borderless_window() {
    let mut s = settings();
    for (name, error, dark) in [("borderless.png", "", true), ("borderless-error.png", "Unable to find a window with the specified title.", false)] {
        let mut w = crate::borderless::BorderlessWin::sample("Minecraft 1.21.4", error);
        let h = crate::borderless::height(if error.is_empty() { 0.0 } else { 17.0 });
        let Some(mut rig) = Rig::new(580.0, h, dark) else { return };
        let mut out = crate::tools::Out::default();
        for _ in 0..3 {
            rig.frame(vec![], |ui, _| w.show(ui, &mut s, dark, &mut out));
        }
        rig.save(name);
    }
}

/// ShareX's classic ruler over a made-up screen: a rectangle being measured, and hovering.
#[test]
#[ignore]
fn shots_classic_ruler() {
    use lx_core::{Point, Rect};
    for (name, sel, pointer) in [("classic-ruler.png", Some(Rect::new(300, 160, 520, 300)), Point::new(980, 520)), ("classic-ruler-pointer.png", None, Point::new(400, 300))] {
        let Some(mut rig) = Rig::new(1280.0, 720.0, true) else { return };
        let mut w = crate::classicruler::ClassicRulerWin::sample(fake_window(1280, 720, [0x30, 0x90, 0xE0, 255]), sel, pointer);
        let mut out = crate::tools::Out::default();
        for _ in 0..3 {
            rig.frame(vec![], |ui, _| w.show(ui, true, &mut out));
        }
        rig.save(name);
    }
}

/// ShareX's Metadata window with a photo's tags, and its strip warning.
#[test]
#[ignore]
fn shots_metadata_window() {
    use lx_core::metadata::MetaValue;
    let v = |g: &str, t: &str, val: &str| MetaValue { group: g.into(), tag: t.into(), value: val.into() };
    let values = vec![
        v("File", "File name", "IMG_2041.jpg"),
        v("File", "File size", "4.21 MB"),
        v("File", "MIME type", "image/jpeg"),
        v("Image", "Width", "4032 px"),
        v("Image", "Height", "3024 px"),
        v("EXIF", "Make", "Apple"),
        v("EXIF", "Model", "iPhone 13"),
        v("EXIF", "Date taken", "2026:11:28 14:02:11"),
        v("EXIF", "Software", "17.1 https://www.apple.com/ios"),
        v("GPS", "Latitude", "52.0907 N"),
        v("GPS", "Longitude", "5.1214 E"),
    ];
    for (name, confirm, dark) in [("metadata.png", false, true), ("metadata-strip.png", true, false)] {
        let Some(mut rig) = Rig::new(900.0, 650.0, dark) else { return };
        let mut w = crate::metawin::MetaWin::sample(r"C:\Users\me\Pictures\IMG_2041.jpg", values.clone(), confirm);
        let mut out = crate::tools::Out::default();
        for _ in 0..3 {
            rig.frame(vec![], |ui, _| w.show(ui, dark, &mut out));
        }
        rig.save(name);
    }
}

/// ShareX's QR code window: a code for a link, and empty.
#[test]
#[ignore]
fn shots_qr_code_window() {
    for (name, text, dark) in [("qr-code.png", "https://github.com/ShareX/ShareX\nScanned on 2026-12-04", true), ("qr-code-empty.png", "", false)] {
        let Some(mut rig) = Rig::new(940.0, 610.0, dark) else { return };
        let mut w = crate::qrwin::QrWin::sample(text);
        let mut out = crate::tools::Out::default();
        for _ in 0..3 {
            rig.frame(vec![], |ui, _| w.show(ui, dark, &mut out));
        }
        rig.save(name);
    }
}

/// ShareX's OCR window: what was read from a made-up window, reading, and the service editor.
#[test]
#[ignore]
fn shots_ocr_window() {
    use lx_core::ocr::TextRegion;
    let r = |t: &str, l: f32, top: f32, right: f32, b: f32| TextRegion { text: t.into(), bounds: [l, top, right, b] };
    let regions = vec![r("Build failed", 40.0, 70.0, 300.0, 92.0), r("error[E0308]: mismatched types", 40.0, 110.0, 470.0, 128.0), r("expected u32, found f64", 40.0, 134.0, 400.0, 152.0), r("Run cargo fix to apply", 40.0, 190.0, 380.0, 208.0)];
    for (name, busy, editing, dark) in [("ocr.png", false, false, true), ("ocr-reading.png", true, false, true), ("ocr-services.png", false, true, false)] {
        let Some(mut rig) = Rig::new(1100.0, 680.0, dark) else { return };
        let mut w = crate::ocrwin::OcrWin::sample(fake_window(640, 300, [0x60, 0x40, 0xC0, 255]), regions.clone(), busy, editing);
        let mut s = settings();
        let mut out = crate::tools::Out::default();
        for ev in [vec![], vec![egui::Event::PointerMoved(pos2(300.0, 260.0))], vec![]] {
            rig.frame(ev, |ui, _| w.show(ui, &mut s, dark, &mut out));
        }
        rig.save(name);
    }
}

#[test]
#[ignore]
fn shots_analyze_image_window() {
    let text = "The image shows a code editor with a build error.\n\nThe compiler reports **error[E0308]: mismatched types**: a function expected a `u32` but was given an `f64`.\n\nThe last line suggests running `cargo fix` to apply the suggested changes.";
    let cases = [
        ("analyze-image.png", true, text, "", false, true),
        ("analyze-image-empty.png", false, "", "", false, false),
        ("analyze-image-thinking.png", true, "", "", true, true),
        ("analyze-image-error.png", true, "", "Response status code does not indicate success: 401 (Unauthorized).", false, false),
    ];
    for (name, image, result, error, busy, dark) in cases {
        let Some(mut rig) = Rig::new(1000.0, 650.0, dark) else { return };
        let img = image.then(|| fake_window(640, 300, [0x60, 0x40, 0xC0, 255]));
        let mut w = crate::aiwin::AiWin::sample(img, result, error, busy, true);
        let mut s = settings();
        let mut out = crate::tools::Out::default();
        for _ in 0..3 {
            rig.frame(vec![], |ui, _| w.show(ui, &mut s, dark, &mut out));
        }
        rig.save(name);
    }
    for (name, provider, status, dark) in [("analyze-image-options.png", lx_core::ai::Provider::OpenAI, "Connection OK.", true), ("analyze-image-options-gemini.png", lx_core::ai::Provider::Gemini, "", false)] {
        let Some(mut rig) = Rig::new(650.0, 590.0, dark) else { return };
        let mut w = crate::aiwin::AiWin::sample_options(provider, status);
        let mut s = settings();
        let mut out = crate::tools::Out::default();
        for _ in 0..3 {
            rig.frame(vec![], |ui, _| w.show_options(ui, &mut s, dark, &mut out));
        }
        rig.save(name);
    }
}
