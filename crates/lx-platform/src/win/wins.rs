//! Top-level window enumeration, for snapping the selection to windows and for
//! labelling captures with the app and title they came from.

use crate::types::WindowInfo;
use lx_core::Rect;
use std::collections::HashMap;
use std::os::windows::process::CommandExt;
use windows::core::{BOOL, PWSTR};
use windows::Win32::Foundation::{CloseHandle, HWND, LPARAM, RECT};
use windows::Win32::Graphics::Dwm::{DwmGetWindowAttribute, DWMWA_CLOAKED, DWMWA_EXTENDED_FRAME_BOUNDS};
use windows::Win32::System::Threading::{
    GetCurrentProcessId, OpenProcess, QueryFullProcessImageNameW, PROCESS_NAME_WIN32, PROCESS_QUERY_LIMITED_INFORMATION,
};
use windows::Win32::UI::WindowsAndMessaging::*;

struct Ctx {
    own_pid: u32,
    out: Vec<WindowInfo>,
    names: HashMap<u32, String>,
}

fn process_name(pid: u32) -> String {
    unsafe {
        let Ok(h) = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, false, pid) else {
            return String::new();
        };
        let mut buf = [0u16; 520];
        let mut len = buf.len() as u32;
        let ok = QueryFullProcessImageNameW(h, PROCESS_NAME_WIN32, PWSTR(buf.as_mut_ptr()), &mut len).is_ok();
        let _ = CloseHandle(h);
        if !ok {
            return String::new();
        }
        let path = String::from_utf16_lossy(&buf[..len as usize]);
        path.rsplit(['\\', '/']).next().unwrap_or("").to_string()
    }
}

fn frame_bounds(hwnd: HWND) -> Option<Rect> {
    let mut r = RECT::default();
    unsafe {
        // The extended frame bounds exclude the invisible resize border that
        // GetWindowRect includes, so a snapped capture has no stray margin.
        if DwmGetWindowAttribute(hwnd, DWMWA_EXTENDED_FRAME_BOUNDS, &mut r as *mut _ as *mut _, std::mem::size_of::<RECT>() as u32).is_err()
            && GetWindowRect(hwnd, &mut r).is_err()
        {
            return None;
        }
    }
    let rect = Rect::from_ltrb(r.left, r.top, r.right, r.bottom);
    (!rect.is_empty()).then_some(rect)
}

unsafe extern "system" fn enum_proc(hwnd: HWND, lparam: LPARAM) -> BOOL {
    let ctx = &mut *(lparam.0 as *mut Ctx);
    if !IsWindowVisible(hwnd).as_bool() || IsIconic(hwnd).as_bool() {
        return true.into();
    }
    let mut cloaked = 0u32;
    let _ = DwmGetWindowAttribute(hwnd, DWMWA_CLOAKED, &mut cloaked as *mut _ as *mut _, 4);
    if cloaked != 0 {
        return true.into();
    }
    let ex = GetWindowLongW(hwnd, GWL_EXSTYLE) as u32;
    // Click-through overlays (GPU overlays, screen dimmers) would swallow every snap.
    if ex & WS_EX_TRANSPARENT.0 != 0 {
        return true.into();
    }
    let mut pid = 0u32;
    GetWindowThreadProcessId(hwnd, Some(&mut pid));
    if pid == ctx.own_pid {
        return true.into();
    }
    let mut class = [0u16; 64];
    let n = GetClassNameW(hwnd, &mut class) as usize;
    let class = String::from_utf16_lossy(&class[..n]);
    // The desktop itself is covered by monitor snapping.
    if class == "Progman" || class == "WorkerW" {
        return true.into();
    }
    let Some(rect) = frame_bounds(hwnd) else {
        return true.into();
    };
    let mut title = [0u16; 256];
    let n = GetWindowTextW(hwnd, &mut title) as usize;
    let title = String::from_utf16_lossy(&title[..n]);
    let app = ctx.names.entry(pid).or_insert_with(|| process_name(pid)).clone();
    ctx.out.push(WindowInfo { id: hwnd.0 as usize as u64, rect, title, app, pid });
    true.into()
}

/// Visible top-level windows, topmost first. LawyerX's own windows are left out.
pub fn list_windows() -> Vec<WindowInfo> {
    let mut ctx = Ctx { own_pid: unsafe { GetCurrentProcessId() }, out: Vec::with_capacity(48), names: HashMap::new() };
    unsafe {
        let _ = EnumWindows(Some(enum_proc), LPARAM(&mut ctx as *mut _ as isize));
    }
    ctx.out
}

/// The window the user was working in when capture started.
pub fn foreground_window() -> Option<WindowInfo> {
    unsafe {
        let hwnd = GetForegroundWindow();
        if hwnd.is_invalid() {
            return None;
        }
        let rect = frame_bounds(hwnd)?;
        let mut pid = 0u32;
        GetWindowThreadProcessId(hwnd, Some(&mut pid));
        let mut title = [0u16; 256];
        let n = GetWindowTextW(hwnd, &mut title) as usize;
        Some(WindowInfo {
            id: hwnd.0 as usize as u64,
            rect,
            title: String::from_utf16_lossy(&title[..n]),
            app: process_name(pid),
            pid,
        })
    }
}

/// Cursor position in physical virtual-desktop pixels.
pub fn cursor_pos() -> lx_core::Point {
    let mut p = windows::Win32::Foundation::POINT::default();
    unsafe {
        let _ = GetCursorPos(&mut p);
    }
    lx_core::Point::new(p.x, p.y)
}

/// Moves the OS cursor. Used for single-pixel keyboard nudging in the overlay.
pub fn set_cursor_pos(p: lx_core::Point) {
    unsafe {
        let _ = SetCursorPos(p.x, p.y);
    }
}

/// Puts the calling thread into (or out of) Windows' background mode: lowest CPU priority,
/// and low I/O and memory priority, so work nobody is waiting for never slows the
/// foreground app. Calling it twice with the same value is harmless.
pub fn set_background_mode(on: bool) {
    use windows::Win32::System::Threading::{GetCurrentThread, SetThreadPriority, THREAD_MODE_BACKGROUND_BEGIN, THREAD_MODE_BACKGROUND_END};
    unsafe {
        let _ = SetThreadPriority(GetCurrentThread(), if on { THREAD_MODE_BACKGROUND_BEGIN } else { THREAD_MODE_BACKGROUND_END });
    }
}

/// Turns the mouse wheel by `notches` (positive scrolls down) over the window at the
/// pointer. Used by scrolling capture, which moves the pointer there first.
pub fn scroll_wheel(notches: i32) -> bool {
    use windows::Win32::UI::Input::KeyboardAndMouse::{SendInput, INPUT, INPUT_0, INPUT_MOUSE, MOUSEEVENTF_WHEEL, MOUSEINPUT};
    let input = INPUT {
        r#type: INPUT_MOUSE,
        Anonymous: INPUT_0 { mi: MOUSEINPUT { dx: 0, dy: 0, mouseData: (-120 * notches) as u32, dwFlags: MOUSEEVENTF_WHEEL, time: 0, dwExtraInfo: 0 } },
    };
    unsafe { SendInput(&[input], std::mem::size_of::<INPUT>() as i32) == 1 }
}

/// Opens a folder or file with the shell's default handler.
pub fn shell_open(path: &std::path::Path) {
    use windows::Win32::UI::Shell::ShellExecuteW;
    let wide = super::wide(&path.to_string_lossy());
    unsafe {
        ShellExecuteW(None, windows::core::w!("open"), windows::core::PCWSTR(wide.as_ptr()), None, None, SW_SHOWNORMAL);
    }
}

/// Tunes a capture-overlay window: no show/hide animation, so it appears in one frame.
pub fn prepare_overlay_window(hwnd: isize) {
    use windows::Win32::Graphics::Dwm::{DwmSetWindowAttribute, DWMWA_TRANSITIONS_FORCEDISABLED};
    let on: i32 = 1;
    unsafe {
        let _ = DwmSetWindowAttribute(HWND(hwnd as *mut _), DWMWA_TRANSITIONS_FORCEDISABLED, &on as *const _ as *const _, 4);
    }
}

/// Makes a window a floating card: it never takes keyboard focus when clicked, stays
/// out of Alt+Tab, and (optionally) is invisible to every screen-capture API, so it
/// cannot end up in the user's next screenshot.
pub fn make_floating(hwnd: isize, hide_from_capture: bool) {
    let hwnd = HWND(hwnd as *mut _);
    unsafe {
        let ex = GetWindowLongPtrW(hwnd, GWL_EXSTYLE);
        SetWindowLongPtrW(hwnd, GWL_EXSTYLE, ex | (WS_EX_NOACTIVATE.0 | WS_EX_TOOLWINDOW.0) as isize);
        if hide_from_capture {
            let _ = SetWindowDisplayAffinity(hwnd, WDA_EXCLUDEFROMCAPTURE);
        }
    }
}

/// Shows a window without activating it.
pub fn show_no_activate(hwnd: isize) {
    unsafe {
        let _ = ShowWindow(HWND(hwnd as *mut _), SW_SHOWNOACTIVATE);
    }
}

/// The usable area (monitor minus taskbar) of the monitor containing `p`.
pub fn work_area_at(p: lx_core::Point) -> Option<Rect> {
    use windows::Win32::Graphics::Gdi::{GetMonitorInfoW, MonitorFromPoint, MONITORINFO, MONITOR_DEFAULTTONEAREST};
    unsafe {
        let mon = MonitorFromPoint(windows::Win32::Foundation::POINT { x: p.x, y: p.y }, MONITOR_DEFAULTTONEAREST);
        let mut info = MONITORINFO { cbSize: std::mem::size_of::<MONITORINFO>() as u32, ..Default::default() };
        if !GetMonitorInfoW(mon, &mut info).as_bool() {
            return None;
        }
        let r = info.rcWork;
        Some(Rect::from_ltrb(r.left, r.top, r.right, r.bottom))
    }
}

/// Opens the file manager with the given file selected.
pub fn reveal_in_folder(path: &std::path::Path) {
    let arg = format!("/select,\"{}\"", path.display());
    let _ = std::process::Command::new("explorer.exe").raw_arg(arg).spawn();
}

const RUN_KEY: windows::core::PCWSTR = windows::core::w!("Software\\Microsoft\\Windows\\CurrentVersion\\Run");
const RUN_VALUE: windows::core::PCWSTR = windows::core::w!("LawyerX");

/// Is LawyerX registered to start when the user signs in?
pub fn autostart_enabled() -> bool {
    use windows::Win32::System::Registry::{RegGetValueW, HKEY_CURRENT_USER, RRF_RT_REG_SZ};
    unsafe { RegGetValueW(HKEY_CURRENT_USER, RUN_KEY, RUN_VALUE, RRF_RT_REG_SZ, None, None, None).is_ok() }
}

/// Adds or removes the per-user "run at sign-in" entry for this executable.
pub fn set_autostart(enabled: bool) -> bool {
    use windows::Win32::System::Registry::{RegDeleteKeyValueW, RegSetKeyValueW, HKEY_CURRENT_USER, REG_SZ};
    unsafe {
        if !enabled {
            let _ = RegDeleteKeyValueW(HKEY_CURRENT_USER, RUN_KEY, RUN_VALUE);
            return true;
        }
        let Ok(exe) = std::env::current_exe() else { return false };
        let value = super::wide(&format!("\"{}\"", exe.display()));
        RegSetKeyValueW(HKEY_CURRENT_USER, RUN_KEY, RUN_VALUE, REG_SZ.0, Some(value.as_ptr() as *const _), (value.len() * 2) as u32).is_ok()
    }
}

/// Shows the system "open file" dialog. `spec` is a pattern list such as `*.sxcu;*.json`.
/// Blocks until the user picks a file or cancels.
pub fn pick_file(owner: isize, title: &str, filter_name: &str, spec: &str) -> Option<std::path::PathBuf> {
    use windows::core::PCWSTR;
    use windows::Win32::System::Com::{CoCreateInstance, CoTaskMemFree, CLSCTX_INPROC_SERVER};
    use windows::Win32::UI::Shell::Common::COMDLG_FILTERSPEC;
    use windows::Win32::UI::Shell::{FileOpenDialog, IFileOpenDialog, SIGDN_FILESYSPATH};
    let (title, name, spec) = (super::wide(title), super::wide(filter_name), super::wide(spec));
    unsafe {
        let dialog: IFileOpenDialog = CoCreateInstance(&FileOpenDialog, None, CLSCTX_INPROC_SERVER).ok()?;
        let _ = dialog.SetTitle(PCWSTR(title.as_ptr()));
        let _ = dialog.SetFileTypes(&[COMDLG_FILTERSPEC { pszName: PCWSTR(name.as_ptr()), pszSpec: PCWSTR(spec.as_ptr()) }]);
        dialog.Show(Some(HWND(owner as *mut _))).ok()?;
        let item = dialog.GetResult().ok()?;
        let raw = item.GetDisplayName(SIGDN_FILESYSPATH).ok()?;
        let path = raw.to_string().ok().map(std::path::PathBuf::from);
        CoTaskMemFree(Some(raw.0 as *const _));
        path
    }
}

/// Hides a window. Pairs with `show_no_activate`: a window shown behind the windowing
/// library's back must also be hidden that way, because the library still believes it
/// is hidden and would do nothing.
pub fn hide_window(hwnd: isize) {
    unsafe {
        let _ = ShowWindow(HWND(hwnd as *mut _), SW_HIDE);
    }
}

/// Whether Windows itself takes the Print Screen key (to open Snipping Tool). On
/// Windows 11 this is on by default, and while it is on no app receives the key.
pub fn print_screen_taken_by_windows() -> bool {
    use windows::Win32::System::Registry::{RegGetValueW, HKEY_CURRENT_USER, RRF_RT_REG_DWORD};
    let mut value = 0u32;
    let mut size = 4u32;
    let read = unsafe {
        RegGetValueW(
            HKEY_CURRENT_USER,
            windows::core::w!("Control Panel\\Keyboard"),
            windows::core::w!("PrintScreenKeyForSnippingEnabled"),
            RRF_RT_REG_DWORD,
            None,
            Some(&mut value as *mut u32 as *mut _),
            Some(&mut size),
        )
    };
    if read.is_ok() {
        return value != 0;
    }
    // Not set: Windows 11 22H2 and later default to on, earlier versions to off.
    windows_build() >= 22621
}

fn windows_build() -> u32 {
    use windows::Win32::System::Registry::{RegGetValueW, HKEY_LOCAL_MACHINE, RRF_RT_REG_SZ};
    let mut buf = [0u16; 16];
    let mut size = (buf.len() * 2) as u32;
    let ok = unsafe {
        RegGetValueW(HKEY_LOCAL_MACHINE, windows::core::w!("SOFTWARE\\Microsoft\\Windows NT\\CurrentVersion"), windows::core::w!("CurrentBuildNumber"), RRF_RT_REG_SZ, None, Some(buf.as_mut_ptr() as *mut _), Some(&mut size))
    };
    if ok.is_err() {
        return 0;
    }
    super::from_wide(&buf).parse().unwrap_or(0)
}

/// Opens the Windows settings page where the Print Screen key can be given back to apps.
pub fn open_keyboard_settings() {
    shell_open(std::path::Path::new("ms-settings:easeofaccess-keyboard"));
}

/// Brings a window to the front and gives it the keyboard, the legitimate way: it works
/// when this thread has foreground rights (a hotkey was just pressed, or the process
/// that sent us a command passed its rights on with AllowSetForegroundWindow). It never
/// fakes input to get those rights. Returns false if Windows refused.
pub fn bring_to_front(hwnd: isize) -> bool {
    unsafe { SetForegroundWindow(HWND(hwnd as *mut _)).as_bool() }
}

/// Explorer's right-click entries for image files, as ShareX offers: (key, label, flag).
const EXPLORER_VERBS: [(&str, &str, &str); 3] = [
    ("LawyerX.Edit", "Edit with LawyerX", "--edit-file"),
    ("LawyerX.Upload", "Upload with LawyerX", "--upload-file"),
    ("LawyerX.Pin", "Pin with LawyerX", "--pin-file"),
];
/// Under the current user only; applies to every image type Windows knows.
const EXPLORER_MENU_ROOT: &str = r"Software\Classes\SystemFileAssociations\image\shell";

/// The command line Explorer runs for one entry.
pub fn explorer_command(exe: &std::path::Path, flag: &str) -> String {
    format!("\"{}\" {flag} \"%1\"", exe.display())
}

pub fn explorer_menu_enabled() -> bool {
    use windows::Win32::System::Registry::{RegCloseKey, RegOpenKeyExW, HKEY, HKEY_CURRENT_USER, KEY_READ};
    let path = super::wide(&format!(r"{EXPLORER_MENU_ROOT}\{}\command", EXPLORER_VERBS[0].0));
    let mut key = HKEY::default();
    unsafe {
        let ok = RegOpenKeyExW(HKEY_CURRENT_USER, windows::core::PCWSTR(path.as_ptr()), Some(0), KEY_READ, &mut key).is_ok();
        if ok {
            let _ = RegCloseKey(key);
        }
        ok
    }
}

/// If the right-click entries are on but the program they run no longer exists (LawyerX was
/// moved), points them at this copy. Another copy that still exists (an installed one,
/// while a development build runs) is left alone. Does nothing when they are off.
pub fn refresh_explorer_menu() {
    use windows::Win32::System::Registry::{RegGetValueW, HKEY_CURRENT_USER, RRF_RT_REG_SZ};
    if !explorer_menu_enabled() {
        return;
    }
    let Ok(exe) = std::env::current_exe() else { return };
    let path = super::wide(&format!(r"{EXPLORER_MENU_ROOT}\{}\command", EXPLORER_VERBS[0].0));
    let mut buf = vec![0u16; 1024];
    let mut size = (buf.len() * 2) as u32;
    let current = unsafe { RegGetValueW(HKEY_CURRENT_USER, windows::core::PCWSTR(path.as_ptr()), windows::core::PCWSTR::null(), RRF_RT_REG_SZ, None, Some(buf.as_mut_ptr() as *mut _), Some(&mut size)) };
    let stored = if current.is_ok() { super::from_wide(&buf) } else { String::new() };
    // The command starts with the program's path in quotes.
    let program = stored.strip_prefix('"').and_then(|s| s.split('"').next()).map(std::path::PathBuf::from);
    if program.as_deref().is_some_and(|p| p.exists()) || stored == explorer_command(&exe, EXPLORER_VERBS[0].2) {
        return;
    }
    {
        log::info!("Explorer entries pointed at another copy of LawyerX; updating them");
        let _ = set_explorer_menu(true);
    }
}

/// Adds or removes the right-click entries. Returns true if every change was made.
pub fn set_explorer_menu(enabled: bool) -> bool {
    use windows::core::PCWSTR;
    use windows::Win32::System::Registry::{RegCloseKey, RegCreateKeyExW, RegDeleteTreeW, RegSetValueExW, HKEY, HKEY_CURRENT_USER, KEY_WRITE, REG_OPTION_NON_VOLATILE, REG_SZ};
    let Ok(exe) = std::env::current_exe() else { return false };
    let set = |path: &str, name: Option<&str>, value: &str| -> bool {
        let p = super::wide(path);
        let mut key = HKEY::default();
        unsafe {
            if RegCreateKeyExW(HKEY_CURRENT_USER, PCWSTR(p.as_ptr()), Some(0), PCWSTR::null(), REG_OPTION_NON_VOLATILE, KEY_WRITE, None, &mut key, None).is_err() {
                return false;
            }
            let v = super::wide(value);
            let bytes = std::slice::from_raw_parts(v.as_ptr() as *const u8, v.len() * 2);
            let n = name.map(super::wide);
            let ok = RegSetValueExW(key, n.as_ref().map(|n| PCWSTR(n.as_ptr())).unwrap_or(PCWSTR::null()), Some(0), REG_SZ, Some(bytes)).is_ok();
            let _ = RegCloseKey(key);
            ok
        }
    };
    let mut all = true;
    for (key, label, flag) in EXPLORER_VERBS {
        let verb = format!(r"{EXPLORER_MENU_ROOT}\{key}");
        if enabled {
            all &= set(&verb, Some("MUIVerb"), label);
            all &= set(&verb, Some("Icon"), &format!("\"{}\",0", exe.display()));
            all &= set(&format!(r"{verb}\command"), None, &explorer_command(&exe, flag));
        } else {
            let p = super::wide(&verb);
            unsafe {
                let r = RegDeleteTreeW(HKEY_CURRENT_USER, PCWSTR(p.as_ptr()));
                // Already absent counts as done.
                all &= r.is_ok() || r == windows::Win32::Foundation::ERROR_FILE_NOT_FOUND;
            }
        }
    }
    all
}

#[cfg(test)]
mod explorer_tests {
    #[test]
    fn the_explorer_command_quotes_the_program_and_the_file() {
        let c = super::explorer_command(std::path::Path::new(r"C:\Program Files\LawyerX\lawyerx.exe"), "--edit-file");
        assert_eq!(c, r#""C:\Program Files\LawyerX\lawyerx.exe" --edit-file "%1""#);
    }
}
