//! Single-instance control channel.
//!
//! The resident process owns a hidden window; `lawyerx region` (a second, short-lived
//! process) finds that window and posts it a command. This is how the command line,
//! shell shortcuts and automation tools drive LawyerX without a hotkey.

use std::sync::OnceLock;
use windows::core::{w, PCWSTR};
use windows::Win32::Foundation::{HWND, LPARAM, LRESULT, WPARAM};
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::UI::WindowsAndMessaging::*;

const CLASS: PCWSTR = w!("LawyerX.Control");
const WM_COMMAND_MSG: u32 = WM_APP + 0x4C58; // "LX"

type Handler = Box<dyn Fn(u32) + Send + Sync>;
static HANDLER: OnceLock<Handler> = OnceLock::new();

unsafe extern "system" fn wnd_proc(hwnd: HWND, msg: u32, wparam: WPARAM, lparam: LPARAM) -> LRESULT {
    if msg == WM_COMMAND_MSG {
        if let Some(h) = HANDLER.get() {
            h(wparam.0 as u32);
        }
        return LRESULT(0);
    }
    DefWindowProcW(hwnd, msg, wparam, lparam)
}

/// Starts listening on the calling (UI) thread. Returns false if another instance
/// already listens, in which case this process should forward its command and exit.
pub fn listen(handler: Handler) -> bool {
    if is_running() {
        return false;
    }
    let _ = HANDLER.set(handler);
    unsafe {
        let hinstance = GetModuleHandleW(PCWSTR::null()).map(|h| h.into()).unwrap_or_default();
        RegisterClassW(&WNDCLASSW { lpfnWndProc: Some(wnd_proc), hInstance: hinstance, lpszClassName: CLASS, ..Default::default() });
        // A real (never shown) top-level window, not a message-only one, so FindWindow sees it.
        CreateWindowExW(WS_EX_TOOLWINDOW, CLASS, w!("LawyerX"), WS_POPUP, 0, 0, 0, 0, None, None, Some(hinstance), None).is_ok()
    }
}

fn find() -> Option<HWND> {
    unsafe { FindWindowW(CLASS, PCWSTR::null()).ok().filter(|h| !h.is_invalid()) }
}

pub fn is_running() -> bool {
    find().is_some()
}

/// Posts a command to the running instance. Returns false if none is running.
pub fn send(command: u32) -> bool {
    match find() {
        Some(hwnd) => unsafe { PostMessageW(Some(hwnd), WM_COMMAND_MSG, WPARAM(command as usize), LPARAM(0)).is_ok() },
        None => false,
    }
}
