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

/// Called with a command code and, for commands that carry one, its text (a file path).
type Handler = Box<dyn Fn(u32, Option<String>) + Send + Sync>;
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
            // The handle is kept until exit (or `release_instance`).
            Ok(h) => {
                let owned = GetLastError() != ERROR_ALREADY_EXISTS;
                if owned {
                    INSTANCE.store(h.0 as isize, std::sync::atomic::Ordering::SeqCst);
                }
                owned
            }
            Err(_) => false,
        }
    }
}

static INSTANCE: std::sync::atomic::AtomicIsize = std::sync::atomic::AtomicIsize::new(0);

/// Gives up the resident instance's claim before this process ends, so a copy started now
/// (Restart as administrator) can take it.
pub fn release_instance() {
    use windows::Win32::Foundation::{CloseHandle, HANDLE};
    use windows::Win32::System::Threading::ReleaseMutex;
    let h = INSTANCE.swap(0, std::sync::atomic::Ordering::SeqCst);
    if h != 0 {
        unsafe {
            let h = HANDLE(h as *mut _);
            let _ = ReleaseMutex(h);
            let _ = CloseHandle(h);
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
            h(wparam.0 as u32, None);
        }
        return LRESULT(0);
    }
    if msg == WM_COPYDATA {
        // A command with text: dwData is the code, the data UTF-16 without a terminator.
        let cds = &*(lparam.0 as *const windows::Win32::System::DataExchange::COPYDATASTRUCT);
        if cds.cbData as usize <= 64 * 1024 && cds.cbData.is_multiple_of(2) && !cds.lpData.is_null() {
            let text = String::from_utf16_lossy(std::slice::from_raw_parts(cds.lpData as *const u16, cds.cbData as usize / 2));
            if let Some(h) = HANDLER.get() {
                h(cds.dwData as u32, Some(text));
            }
            return LRESULT(1);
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

/// Sends a command with text (a file path) to the running instance and waits briefly for
/// it to be taken. Returns false if none is running or it did not answer.
pub fn send_text(command: u32, text: &str) -> bool {
    use windows::Win32::System::DataExchange::COPYDATASTRUCT;
    let Some(hwnd) = find() else { return false };
    let utf16: Vec<u16> = text.encode_utf16().collect();
    let cds = COPYDATASTRUCT { dwData: command as usize, cbData: (utf16.len() * 2) as u32, lpData: utf16.as_ptr() as *mut _ };
    unsafe {
        let _ = AllowSetForegroundWindow(ASFW_ANY);
        let mut result = 0usize;
        SendMessageTimeoutW(hwnd, WM_COPYDATA, WPARAM(0), LPARAM(&cds as *const _ as isize), SMTO_ABORTIFHUNG, 3000, Some(&mut result)).0 != 0 && result == 1
    }
}
