//! LawyerX entry point.
//!
//! `lawyerx` starts the resident process. `lawyerx region|window|fullscreen|cancel|quit`
//! sends that command to the running instance (starting one first if needed).
// Byte-wise pixel loops read better as chunks_exact(4) than as_chunks; and a few worker
// entry points genuinely take many independent values.
#![allow(clippy::chunks_exact_to_as_chunks, clippy::too_many_arguments)]
#![cfg_attr(windows, windows_subsystem = "windows")]

mod app;
mod commands;
mod dialogs;
mod editor;
mod gfx;
mod icons;
mod logger;
mod logo;
mod memprobe;
mod menus;
mod mainwin;
mod overlay;
mod palette;
mod pin;
mod pipeline;
mod recbar;
mod services;
mod settings;
#[cfg(test)]
mod shots;
mod theme;
mod toast;
mod widgets;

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
    let command = std::env::args().nth(1).and_then(|a| app::command::parse(&a));
    // `lawyerx --edit-file <file>` and friends carry a path.
    let path = command.filter(|c| app::command::takes_path(*c)).and_then(|_| std::env::args_os().nth(2)).map(std::path::PathBuf::from)
        // The resident instance has its own working directory: send an absolute path.
        .map(|p| std::path::absolute(&p).unwrap_or(p));
    lx_platform::os::init_process();
    // One resident instance per settings folder. The mutex decides who that is, so two
    // launches at the same moment cannot both win.
    lx_platform::os::ipc::set_scope(&settings::home().to_string_lossy());
    if !lx_platform::os::ipc::claim_instance() {
        // Already resident (or just starting): hand the command over and leave.
        if let Some(code) = command {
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
