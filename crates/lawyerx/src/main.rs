//! LawyerX entry point.
//!
//! `lawyerx` starts the resident process. `lawyerx region|window|fullscreen|cancel|quit`
//! sends that command to the running instance (starting one first if needed).
// Byte-wise pixel loops read better as chunks_exact(4) than as_chunks; and a few worker
// entry points genuinely take many independent values.
#![allow(clippy::chunks_exact_to_as_chunks, clippy::too_many_arguments)]
#![cfg_attr(windows, windows_subsystem = "windows")]

mod about;
mod accent;
mod aiwin;
mod actionsbar;
mod aftercapture;
mod actionedit;
mod app;
mod autocapture;
mod bgremove;
mod appsettings;
mod appwin;
mod bind;
mod classicruler;
mod borderless;
mod backup;
mod boxes;
mod clipedit;
mod codemenu;
mod colorpicker;
mod colors;
mod clipview;
mod commands;
mod debuglog;
mod dirindex;
mod hashcheck;
mod dialogs;
mod displaydiag;
mod dlgui;
mod editor;
mod fxconfirm;
mod fxenv;
mod fxopts;
mod fxpack;
mod fxui;
mod fxwin;
mod errorwin;
mod gfx;
mod historywin;
mod iconconverter;
mod imgcombiner;
mod imgcomparer;
mod imgconverter;
mod imgresizer;
mod imgsplitter;
mod imgthumbnailer;
mod imgwatermark;
mod hotkeys;
mod iconpack;
mod icons;
mod inspectwin;
mod imageviewer;
mod inputbox;
mod jobs;
mod logger;
mod logo;
mod memprobe;
mod metawin;
mod monitortest;
mod netmon;
mod msgbox;
mod outputbox;
mod menus;
mod mhwin;
mod mainwin;
mod ocrwin;
mod overlay;
mod palette;
mod pin;
mod pinopts;
mod pinstart;
mod pipeline;
mod qrwin;
mod quicktask;
mod printwin;
mod recbar;
mod recsetup;
mod ruler;
mod scrollwin;
mod services;
mod settings;
mod settingsui;
mod spacing;
mod stats;
mod statswin;
mod tasksettings;
mod taskwin;
mod sharex;
mod startscreen;
mod sx;
#[cfg(test)]
mod shots;
mod theme;
mod toolctl;
mod toast;
mod tools;
mod watchedit;
mod toolui;
mod toolwin;
mod widgets;
mod afterupload;
mod beforeupload;
mod clipupload;
mod customuploaders;
mod destsettings;
mod dragdrop;
mod fileexist;
mod parserselect;
mod prompt;
mod responsewin;
mod shortenurl;
mod textupload;
mod uploadconfirm;
mod uploadui;
mod uploadwins;
mod urlupload;
mod ffmpeg;
mod ffmpegopts;
mod gifmaker;
mod giftrim;
mod trimkit;
mod videoplayer;
mod videotrim;
mod gditext;
mod videothumb;
mod videoconv;
mod videotools;
mod vtkit;

use std::time::Instant;
use winit::event_loop::EventLoop;

fn main() {
    let start = Instant::now();
    // Development builds only run with an explicit settings folder (tools/dev.ps1 sets
    // it). Without this, a test launch would use the real profile: real hotkeys, every
    // monitor, the user's Pictures folder and clipboard.
    if cfg!(debug_assertions) && std::env::var_os("LAWYERX_HOME").is_none() {
        eprintln!("development build: start it with tools/dev.ps1 (LAWYERX_HOME is not set)");
        return;
    }
    // Per-user install and uninstall, built in (see lx_platform::os::install).
    match std::env::args().nth(1).as_deref() {
        Some("--install") => return install(),
        Some("--uninstall") => return uninstall(),
        _ => {}
    }
    let command = std::env::args().nth(1).and_then(|a| app::command::parse(&a));    // `lawyerx --edit-file <file>` and friends carry a path.
    let path = command.filter(|c| app::command::takes_path(*c)).and_then(|_| std::env::args_os().nth(2)).map(std::path::PathBuf::from)
        // The resident instance has its own working directory: send an absolute path.
        .map(|p| std::path::absolute(&p).unwrap_or(p));
    lx_platform::os::init_process();
    // One resident instance per settings folder. The mutex decides who that is, so two
    // launches at the same moment cannot both win.
    lx_platform::os::ipc::set_scope(&settings::home().to_string_lossy());
    if !lx_platform::os::ipc::claim_instance() {
        // Already resident (or just starting): hand the command over and leave. Started again
        // with no command (the Start menu, a double-click), it opens the main window, as ShareX does.
        if let Some(code) = command.or(Some(app::command::SHOW)) {
            for _ in 0..60 {
                // Retry only while the instance is still starting; once it is there, one send
                // (even one that timed out) is final, so a file is never handled twice.
                let running = lx_platform::os::ipc::is_running();
                let sent = match &path {
                    Some(p) => lx_platform::os::ipc::send_text(code, &p.to_string_lossy()),
                    None => lx_platform::os::ipc::send(code),
                };
                if sent || (running && path.is_some()) {
                    break;
                }
                std::thread::sleep(std::time::Duration::from_millis(50));
            }
        }
        return;
    }
    if matches!(command, Some(app::command::QUIT | app::command::CANCEL)) {
        return;
    }
    // The graphics device takes most of start-up; begin it now, in parallel with the rest.
    let gfx_init = app::GfxInit::start();
    logger::init(&settings::home().join("logs"));
    let event_loop = match EventLoop::<app::UserEvent>::with_user_event().build() {
        Ok(l) => l,
        Err(e) => {
            log::error!("could not start the event loop: {e}");
            return;
        }
    };
    let proxy = event_loop.create_proxy();
    if let Some(code) = command {
        // Runs as soon as the app is ready.
        let _ = proxy.send_event(match path {
            Some(p) => app::UserEvent::CommandPath(code, p),
            None => app::UserEvent::Command(code),
        });
    }
    let mut app = app::App::new(proxy, start, gfx_init);
    if let Err(e) = event_loop.run_app(&mut app) {
        log::error!("event loop ended with an error: {e}");
    }
}

fn message(text: &str, error: bool) {
    use windows::Win32::UI::WindowsAndMessaging::{MessageBoxW, MB_ICONERROR, MB_ICONINFORMATION, MB_OK};
    let (t, c) = (windows::core::HSTRING::from(text), windows::core::HSTRING::from("LawyerX"));
    unsafe {
        MessageBoxW(None, &t, &c, MB_OK | if error { MB_ICONERROR } else { MB_ICONINFORMATION });
    }
}

/// `lawyerx --install`: copies itself into the user's programs folder, adds it to the Start
/// menu and Windows' installed apps, and starts the installed copy.
fn install() {
    match lx_platform::os::install::install(env!("CARGO_PKG_VERSION")) {
        Ok(exe) => {
            let started = std::process::Command::new(&exe).spawn().is_ok();
            message(&format!("LawyerX is installed in {}.\n\nIt is in the Start menu{}. Remove it any time from Windows Settings > Apps.", exe.parent().map(|d| d.display().to_string()).unwrap_or_default(), if started { " and is running now (tray icon)" } else { "" }), false);
        }
        Err(e) => message(&format!("LawyerX could not be installed: {e}"), true),
    }
}

/// `lawyerx --uninstall`: quits the running copy and removes the program, its shortcut and
/// its registrations. Settings and history stay.
fn uninstall() {
    lx_platform::os::ipc::set_scope(&settings::home().to_string_lossy());
    if lx_platform::os::ipc::send(app::command::QUIT) {
        std::thread::sleep(std::time::Duration::from_millis(800));
    }
    match lx_platform::os::install::uninstall() {
        Ok(()) => {
            message(&format!("LawyerX has been removed.\n\nYour settings and history are kept in {}.", settings::home().display()), false);
            // Last, once the message is closed: the folder goes after this process exits.
            let _ = lx_platform::os::install::remove_folder_after_exit();
        }
        Err(e) => message(&format!("LawyerX could not be removed completely: {e}"), true),
    }
}
