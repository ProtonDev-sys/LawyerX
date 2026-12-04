//! What Windows says about the displays, for ShareX's Display diagnostics window
//! (ShareX/Presentation/DisplayDiagnostics/DisplayDiagnosticsNative.cs). Read only.

use lx_core::{Point, Rect};
use windows::core::{w, HSTRING, PCWSTR};
use windows::core::BOOL;
use windows::Win32::Foundation::{HWND, LPARAM, POINT, RECT};
use windows::Win32::Graphics::Gdi::{EnumDisplayDevicesW, EnumDisplayMonitors, EnumDisplaySettingsW, GetMonitorInfoW, MonitorFromPoint, DEVMODEW, DISPLAY_DEVICEW, ENUM_CURRENT_SETTINGS, HDC, HMONITOR, MONITORINFO, MONITORINFOEXW, MONITOR_DEFAULTTONULL};
use windows::Win32::System::Registry::{RegGetValueW, HKEY, HKEY_CURRENT_USER, HKEY_LOCAL_MACHINE, RRF_RT_REG_DWORD, RRF_RT_REG_SZ};
use windows::Win32::UI::HiDpi::{AreDpiAwarenessContextsEqual, GetAwarenessFromDpiAwarenessContext, GetDpiForMonitor, GetDpiForSystem, GetDpiForWindow, GetProcessDpiAwareness, GetThreadDpiAwarenessContext, DPI_AWARENESS_CONTEXT, MDT_ANGULAR_DPI, MDT_EFFECTIVE_DPI, MDT_RAW_DPI, MONITOR_DPI_TYPE};
use windows::Win32::UI::Shell::{GetScaleFactorForMonitor, IsUserAnAdmin, SHAppBarMessage, ABM_GETSTATE, ABM_GETTASKBARPOS, APPBARDATA};
use windows::Win32::UI::WindowsAndMessaging::{FindWindowExW, GetCursorPos, GetPhysicalCursorPos, GetSystemMetrics, GetWindowRect, IsWindowVisible, SM_CMONITORS, SM_CXVIRTUALSCREEN, SM_CYVIRTUALSCREEN, SM_SAMEDISPLAYFORMAT, SM_XVIRTUALSCREEN, SM_YVIRTUALSCREEN};

/// A display mode (EnumDisplaySettings).
#[derive(Clone, Debug, PartialEq)]
pub struct Mode {
    pub width: u32,
    pub height: u32,
    pub position: Point,
    pub frequency: u32,
    pub bits: u32,
    /// 0 landscape, 1 portrait, 2 landscape flipped, 3 portrait flipped.
    pub orientation: u32,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Monitor {
    pub device: String,
    pub primary: bool,
    pub bounds: Rect,
    pub work: Rect,
    pub handle: isize,
    pub effective_dpi: Option<(u32, u32)>,
    pub angular_dpi: Option<(u32, u32)>,
    pub raw_dpi: Option<(u32, u32)>,
    pub windows_scale: Option<u32>,
    pub mode: Option<Mode>,
    /// The graphics adapter and the monitor's own name (EnumDisplayDevices).
    pub adapter: Option<String>,
    pub monitor_name: Option<String>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Adapter {
    pub device: String,
    pub name: String,
    pub driver: String,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Info {
    pub monitors: Vec<Monitor>,
    pub gdi_virtual: Rect,
    pub monitor_count: i32,
    pub same_format: bool,
    pub elevated: bool,
    /// (edition, version, build).
    pub windows: (String, String, String),
    pub dpi_awareness: String,
    pub system_dpi: Option<u32>,
    pub compat_user: Option<String>,
    pub compat_machine: Option<String>,
    /// (edge: 0 left, 1 top, 2 right, 3 bottom, bounds, auto-hide).
    pub taskbar: Option<(u32, Rect, bool)>,
    pub secondary_taskbars: Vec<Rect>,
    pub adapters: Vec<Adapter>,
    pub cursor: Option<Point>,
    pub physical_cursor: Option<Point>,
    /// The monitor handle under the cursor.
    pub cursor_monitor: Option<isize>,
}

fn rect(r: RECT) -> Rect {
    Rect::new(r.left, r.top, r.right - r.left, r.bottom - r.top)
}

fn wide(s: &[u16]) -> String {
    String::from_utf16_lossy(&s[..s.iter().position(|c| *c == 0).unwrap_or(s.len())])
}

pub(crate) fn reg_string(root: HKEY, key: &str, value: &str) -> Option<String> {
    let (k, v) = (HSTRING::from(key), HSTRING::from(value));
    let mut len = 0u32;
    // SAFETY: the first call sizes the buffer, the second fills it.
    unsafe {
        RegGetValueW(root, &k, &v, RRF_RT_REG_SZ, None, None, Some(&mut len)).ok().ok()?;
        let mut buf = vec![0u16; len as usize / 2 + 1];
        RegGetValueW(root, &k, &v, RRF_RT_REG_SZ, None, Some(buf.as_mut_ptr() as *mut _), Some(&mut len)).ok().ok()?;
        Some(wide(&buf))
    }
}

pub(crate) fn reg_dword(root: HKEY, key: &str, value: &str) -> Option<u32> {
    let (k, v) = (HSTRING::from(key), HSTRING::from(value));
    let mut out = 0u32;
    let mut len = 4u32;
    // SAFETY: a DWORD-sized buffer.
    unsafe { RegGetValueW(root, &k, &v, RRF_RT_REG_DWORD, None, Some(&mut out as *mut u32 as *mut _), Some(&mut len)).ok().ok()? };
    Some(out)
}

fn dpi(h: HMONITOR, kind: MONITOR_DPI_TYPE) -> Option<(u32, u32)> {
    let (mut x, mut y) = (0u32, 0u32);
    // SAFETY: plain query.
    unsafe { GetDpiForMonitor(h, kind, &mut x, &mut y).ok()? };
    Some((x, y))
}

fn display_device(adapter: Option<&str>, index: u32) -> Option<DISPLAY_DEVICEW> {
    let mut d = DISPLAY_DEVICEW { cb: std::mem::size_of::<DISPLAY_DEVICEW>() as u32, ..Default::default() };
    let name = adapter.map(HSTRING::from);
    let p = name.as_ref().map(|n| PCWSTR(n.as_ptr())).unwrap_or(PCWSTR::null());
    // SAFETY: d is sized; p is null or a live string.
    unsafe { EnumDisplayDevicesW(p, index, &mut d, 0).as_bool().then_some(d) }
}

fn mode(device: &str) -> Option<Mode> {
    let name = HSTRING::from(device);
    let mut dm = DEVMODEW { dmSize: std::mem::size_of::<DEVMODEW>() as u16, ..Default::default() };
    // SAFETY: dm is sized; the union is read as the display variant it is for a display.
    unsafe {
        if !EnumDisplaySettingsW(&name, ENUM_CURRENT_SETTINGS, &mut dm).as_bool() {
            return None;
        }
        let disp = dm.Anonymous1.Anonymous2;
        Some(Mode { width: dm.dmPelsWidth, height: dm.dmPelsHeight, position: Point::new(disp.dmPosition.x, disp.dmPosition.y), frequency: dm.dmDisplayFrequency, bits: dm.dmBitsPerPel, orientation: disp.dmDisplayOrientation.0 })
    }
}

unsafe extern "system" fn collect(h: HMONITOR, _: HDC, _: *mut RECT, data: LPARAM) -> BOOL {
    let out = &mut *(data.0 as *mut Vec<Monitor>);
    let mut mi = MONITORINFOEXW { monitorInfo: MONITORINFO { cbSize: std::mem::size_of::<MONITORINFOEXW>() as u32, ..Default::default() }, ..Default::default() };
    if GetMonitorInfoW(h, &mut mi as *mut _ as *mut MONITORINFO).as_bool() {
        let device = wide(&mi.szDevice);
        let adapter = (0..16).filter_map(|i| display_device(None, i)).find(|d| wide(&d.DeviceName).eq_ignore_ascii_case(&device));
        let monitor_name = display_device(Some(&device), 0).map(|d| wide(&d.DeviceString)).filter(|s| !s.is_empty());
        out.push(Monitor {
            primary: mi.monitorInfo.dwFlags & 1 != 0,
            bounds: rect(mi.monitorInfo.rcMonitor),
            work: rect(mi.monitorInfo.rcWork),
            handle: h.0 as isize,
            effective_dpi: dpi(h, MDT_EFFECTIVE_DPI),
            angular_dpi: dpi(h, MDT_ANGULAR_DPI),
            raw_dpi: dpi(h, MDT_RAW_DPI),
            windows_scale: GetScaleFactorForMonitor(h).ok().map(|s| s.0 as u32),
            mode: mode(&device),
            adapter: adapter.map(|a| wide(&a.DeviceString)),
            monitor_name,
            device,
        });
    }
    BOOL(1)
}

fn awareness() -> String {
    // SAFETY: plain queries about this thread and process.
    unsafe {
        let ctx = GetThreadDpiAwarenessContext();
        let mut name = if AreDpiAwarenessContextsEqual(ctx, DPI_AWARENESS_CONTEXT(-4isize as _)).as_bool() {
            "Per-monitor v2".to_string()
        } else if AreDpiAwarenessContextsEqual(ctx, DPI_AWARENESS_CONTEXT(-5isize as _)).as_bool() {
            "Unaware (GDI scaled)".to_string()
        } else {
            match GetAwarenessFromDpiAwarenessContext(ctx).0 {
                0 => "Unaware",
                1 => "System aware",
                2 => "Per-monitor v1",
                _ => "Unknown",
            }
            .to_string()
        };
        if let Ok(p) = GetProcessDpiAwareness(None) {
            let process = match p.0 {
                0 => "unaware".to_string(),
                1 => "system aware".to_string(),
                2 => "per-monitor aware".to_string(),
                n => n.to_string(),
            };
            name.push_str(&format!(" (process: {process})"));
        }
        name
    }
}

/// Every monitor, with its DPI, mode and device names (no registry).
pub fn monitors() -> Vec<Monitor> {
    let mut monitors: Vec<Monitor> = Vec::new();
    // SAFETY: the callback gets a pointer to `monitors`, alive for the call.
    unsafe {
        let _ = EnumDisplayMonitors(None, None, Some(collect), LPARAM(&mut monitors as *mut _ as isize));
    }
    monitors
}

/// Everything the report needs.
pub fn collect_info() -> Info {
    let monitors = monitors();
    let nt = r"SOFTWARE\Microsoft\Windows NT\CurrentVersion";
    let build = reg_string(HKEY_LOCAL_MACHINE, nt, "CurrentBuild").unwrap_or_default();
    let mut edition = reg_string(HKEY_LOCAL_MACHINE, nt, "ProductName").unwrap_or_else(|| "Windows".into());
    // Windows 11 still names itself "Windows 10".
    if build.parse::<u32>().is_ok_and(|b| b >= 22000) {
        edition = edition.replace("Windows 10", "Windows 11");
    }
    let version = reg_string(HKEY_LOCAL_MACHINE, nt, "DisplayVersion").or_else(|| reg_string(HKEY_LOCAL_MACHINE, nt, "ReleaseId")).unwrap_or_else(|| "Unknown".into());
    let build = match reg_dword(HKEY_LOCAL_MACHINE, nt, "UBR") {
        Some(ubr) => format!("{build}.{ubr}"),
        None => build,
    };
    let exe = std::env::current_exe().map(|p| p.to_string_lossy().into_owned()).unwrap_or_default();
    let layers = r"Software\Microsoft\Windows NT\CurrentVersion\AppCompatFlags\Layers";
    let mut adapters: Vec<Adapter> = Vec::new();
    for i in 0..32 {
        let Some(d) = display_device(None, i) else { break };
        // DISPLAY_DEVICE_ATTACHED_TO_DESKTOP.
        if d.StateFlags.0 & 1 == 0 {
            continue;
        }
        let key = wide(&d.DeviceKey);
        let driver = key
            .get(..18)
            .filter(|p| p.eq_ignore_ascii_case(r"\Registry\Machine\"))
            .map(|_| {
                let sub = &key[18..];
                let v = reg_string(HKEY_LOCAL_MACHINE, sub, "DriverVersion").unwrap_or_default();
                match reg_string(HKEY_LOCAL_MACHINE, sub, "DriverDate") {
                    Some(date) if !date.is_empty() => format!("{v} ({date})"),
                    _ => v,
                }
            })
            .unwrap_or_default();
        let a = Adapter { device: wide(&d.DeviceName), name: wide(&d.DeviceString), driver };
        if !adapters.iter().any(|x| x.name.eq_ignore_ascii_case(&a.name) && x.driver == a.driver) {
            adapters.push(a);
        }
    }
    // SAFETY: the remaining calls are plain queries.
    unsafe {
        let mut abd = APPBARDATA { cbSize: std::mem::size_of::<APPBARDATA>() as u32, ..Default::default() };
        let taskbar = (SHAppBarMessage(ABM_GETTASKBARPOS, &mut abd) != 0).then(|| {
            let mut st = APPBARDATA { cbSize: std::mem::size_of::<APPBARDATA>() as u32, ..Default::default() };
            let auto_hide = SHAppBarMessage(ABM_GETSTATE, &mut st) & 1 != 0;
            (abd.uEdge, rect(abd.rc), auto_hide)
        });
        let mut secondary = Vec::new();
        let mut w = HWND::default();
        while let Ok(h) = FindWindowExW(None, Some(w), w!("Shell_SecondaryTrayWnd"), PCWSTR::null()) {
            if h.is_invalid() {
                break;
            }
            w = h;
            let mut r = RECT::default();
            if IsWindowVisible(h).as_bool() && GetWindowRect(h, &mut r).is_ok() {
                secondary.push(rect(r));
            }
        }
        let mut c = POINT::default();
        let cursor = GetCursorPos(&mut c).is_ok().then(|| Point::new(c.x, c.y));
        let mut pc = POINT::default();
        let physical = GetPhysicalCursorPos(&mut pc).is_ok().then(|| Point::new(pc.x, pc.y));
        let cursor_monitor = cursor.map(|p| MonitorFromPoint(POINT { x: p.x, y: p.y }, MONITOR_DEFAULTTONULL).0 as isize).filter(|h| *h != 0);
        let sys = GetDpiForSystem();
        Info {
            monitors,
            gdi_virtual: Rect::new(GetSystemMetrics(SM_XVIRTUALSCREEN), GetSystemMetrics(SM_YVIRTUALSCREEN), GetSystemMetrics(SM_CXVIRTUALSCREEN), GetSystemMetrics(SM_CYVIRTUALSCREEN)),
            monitor_count: GetSystemMetrics(SM_CMONITORS),
            same_format: GetSystemMetrics(SM_SAMEDISPLAYFORMAT) != 0,
            elevated: IsUserAnAdmin().as_bool(),
            windows: (edition, version, build),
            dpi_awareness: awareness(),
            system_dpi: (sys > 0).then_some(sys),
            compat_user: reg_string(HKEY_CURRENT_USER, layers, &exe),
            compat_machine: reg_string(HKEY_LOCAL_MACHINE, layers, &exe),
            taskbar,
            secondary_taskbars: secondary,
            adapters,
            cursor,
            physical_cursor: physical,
            cursor_monitor,
        }
    }
}

/// A window's outer bounds and DPI ("This window").
pub fn window_bounds_and_dpi(hwnd: isize) -> (Option<Rect>, Option<u32>) {
    let h = HWND(hwnd as *mut _);
    let mut r = RECT::default();
    // SAFETY: plain queries on a window handle.
    unsafe {
        let bounds = GetWindowRect(h, &mut r).is_ok().then(|| rect(r));
        let dpi = GetDpiForWindow(h);
        (bounds, (dpi > 0).then_some(dpi))
    }
}

#[cfg(test)]
mod tests {
    /// Read only: lists the monitors as the diagnostics window does (no registry, no window).
    #[test]
    fn monitors_are_listed() {
        let ms = super::monitors();
        assert!(!ms.is_empty(), "no monitors listed");
        for m in &ms {
            assert!(m.bounds.w > 0 && m.bounds.h > 0, "{m:?}");
            assert!(m.device.to_ascii_uppercase().starts_with(r"\\.\DISPLAY"), "{m:?}");
        }
        assert_eq!(ms.iter().filter(|m| m.primary).count(), 1);
    }
}
