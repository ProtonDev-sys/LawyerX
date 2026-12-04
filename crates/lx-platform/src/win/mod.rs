//! Windows backend.

pub mod capture;
pub mod clipboard;
pub mod display;
pub mod dragdrop;
pub mod tools;
pub mod fonts;
pub mod emoji;
pub mod gfx;
pub mod hdr;
pub mod image;
pub mod inspect;
pub mod install;
pub mod ipc;
pub mod jobobj;
pub mod keyrec;
pub mod backdrop;
pub mod camera;
pub mod mousehl;
pub mod sound;
pub mod timezone;
pub mod ocr;
pub mod pick;
pub mod player;
pub mod print;
#[cfg(feature = "record")]
pub mod record;
#[cfg(feature = "record")]
pub mod video;
pub mod watch;
pub mod wins;
pub mod winml;

pub use capture::{capture_all, capture_area, compose, gdi_compose, CaptureJob, Frame};
pub use gfx::{list_monitors, Device, Gfx, Output};

use windows::Win32::UI::HiDpi::{SetProcessDpiAwarenessContext, DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2};

/// Must be called before any window is created. Makes every coordinate the process
/// sees a physical pixel, which is what pixel-accurate capture needs.
pub fn init_process() {
    unsafe {
        let _ = SetProcessDpiAwarenessContext(DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2);
    }
}

pub(crate) fn wide(s: &str) -> Vec<u16> {
    s.encode_utf16().chain(std::iter::once(0)).collect()
}

pub(crate) fn from_wide(w: &[u16]) -> String {
    let end = w.iter().position(|&c| c == 0).unwrap_or(w.len());
    String::from_utf16_lossy(&w[..end])
}
