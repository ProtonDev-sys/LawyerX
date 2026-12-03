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

const WM_COMMAND_MSG: u32 = WM_APP + 0x4C58; // "LX"

type Handler = Box<dyn Fn(u32) + Send + Sync>;
static HANDLER: OnceLock<Handler> = OnceLock::new();
/// Window class and mutex names. They include a hash of the settings folder, so an
/// installed copy and a development copy (different folders) never talk to each other.
static NAMES: OnceLock<(Vec<u16>, Vec<u16>)> = OnceLock::new();
static DISPLAY_CHANGED: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

fn names() -> &'static (Vec<u16>, Vec<u16>) {
    NAMES.get_or_init(|| (super::wide("LawyerX.Control"), super::wide("Local\\LawyerX.Instance")))
}

/// Sets the scope (normally the settings folder path) that separates one LawyerX
/// installation from another. Call before anything else in this module.
pub fn set_scope(scope: &str) {
    // FNV-1a: stable across runs, which std's hasher is not guaranteed to be.
    let hash = scope.to_lowercase().bytes().fold(0xcbf29ce484222325u64, |h, b| (h ^ b as u64).wrapping_mul(0x100000001b3));
    let _ = NAMES.set((super::wide(&format!("LawyerX.Control.{hash:016x}")), super::wide(&format!("Local\\LawyerX.Instance.{hash:016x}"))));
}

fn class() -> PCWSTR {
    PCWSTR(names().0.as_ptr())
}

/// Claims the right to be the resident instance. Exactly one process per scope gets
/// true; the claim lasts until that process exits.
pub fn claim_instance() -> bool {
    use windows::Win32::Foundation::{GetLastError, ERROR_ALREADY_EXISTS};
    use windows::Win32::System::Threading::CreateMutexW;
    unsafe {
        match CreateMutexW(None, true, PCWSTR(names().1.as_ptr())) {
            // The handle is deliberately never closed: the OS releases it at exit.
            Ok(_) => GetLastError() != ERROR_ALREADY_EXISTS,
            Err(_) => false,
        }
    }
}

/// True once after the display configuration changed (resolution, arrangement,
/// monitors added or removed).
pub fn take_display_changed() -> bool {
    DISPLAY_CHANGED.swap(false, std::sync::atomic::Ordering::Relaxed)
}

unsafe extern "system" fn wnd_proc(hwnd: HWND, msg: u32, wparam: WPARAM, lparam: LPARAM) -> LRESULT {
    if msg == WM_DISPLAYCHANGE || msg == WM_SETTINGCHANGE {
        DISPLAY_CHANGED.store(true, std::sync::atomic::Ordering::Relaxed);
    }
    if msg == WM_COMMAND_MSG {
        if let Some(h) = HANDLER.get() {
            h(wparam.0 as u32);
        }
        return LRESULT(0);
    }
    DefWindowProcW(hwnd, msg, wparam, lparam)
}

/// Starts listening on the calling (UI) thread. Call only after `claim_instance`
/// returned true.
pub fn listen(handler: Handler) -> bool {
    let _ = HANDLER.set(handler);
    unsafe {
        let hinstance = GetModuleHandleW(PCWSTR::null()).map(|h| h.into()).unwrap_or_default();
        RegisterClassW(&WNDCLASSW { lpfnWndProc: Some(wnd_proc), hInstance: hinstance, lpszClassName: class(), ..Default::default() });
        // A real (never shown) top-level window, not a message-only one, so FindWindow sees it.
        CreateWindowExW(WS_EX_TOOLWINDOW, class(), w!("LawyerX"), WS_POPUP, 0, 0, 0, 0, None, None, Some(hinstance), None).is_ok()
    }
}

fn find() -> Option<HWND> {
    unsafe { FindWindowW(class(), PCWSTR::null()).ok().filter(|h| !h.is_invalid()) }
}

pub fn is_running() -> bool {
    find().is_some()
}

/// Posts a command to the running instance. Returns false if none is running.
pub fn send(command: u32) -> bool {
    match find() {
        Some(hwnd) => unsafe {
            // We were probably started from the foreground (a terminal, a shortcut, a Stream
            // Deck); pass that right on so the resident app may bring its window forward.
            let _ = AllowSetForegroundWindow(ASFW_ANY);
            PostMessageW(Some(hwnd), WM_COMMAND_MSG, WPARAM(command as usize), LPARAM(0)).is_ok()
        },
        None => false,
    }
}
