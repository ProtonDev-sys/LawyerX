//! LawyerX entry point.
//!
//! `lawyerx` starts the resident process. `lawyerx region|window|fullscreen|cancel|quit`
//! sends that command to the running instance (starting one first if needed).
#![cfg_attr(windows, windows_subsystem = "windows")]

mod app;
mod editor;
mod gfx;
mod logger;
mod logo;
mod overlay;
mod pipeline;
mod settings;
mod theme;
mod toast;

use std::time::Instant;
use winit::event_loop::EventLoop;

fn main() {
    let start = Instant::now();
    let command = std::env::args().nth(1).and_then(|a| app::command::parse(&a));
    lx_platform::os::init_process();
    if lx_platform::os::ipc::is_running() {
        // Already resident: hand the command over and leave.
        if let Some(code) = command {
            lx_platform::os::ipc::send(code);
        }
        return;
    }
    if matches!(command, Some(app::command::QUIT | app::command::CANCEL)) {
        return;
    }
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
        let _ = proxy.send_event(app::UserEvent::Command(code));
    }
    let mut app = app::App::new(proxy, start);
    if let Err(e) = event_loop.run_app(&mut app) {
        log::error!("event loop ended with an error: {e}");
    }
}
