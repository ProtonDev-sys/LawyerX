//! Windows services for ShareX's Inspect window (ShareX.Tools/Tools/InspectWindow) and
//! Borderless window: what a window is (title, class, process, rectangles, styles, opacity,
//! icon), the list of windows to choose from, the window at a point, the picker overlay, and
//! the two settings the Inspect window changes on another program's window (always on top,
//! opacity). Nothing here runs in tests that could change a real window.

use lx_core::{Bitmap, Rect};
use std::sync::{Arc, Mutex};
use windows::core::{BOOL, PCWSTR, PWSTR};
use windows::Win32::Foundation::{CloseHandle, COLORREF, HWND, LPARAM, LRESULT, POINT, RECT, WPARAM};
use windows::Win32::Graphics::Dwm::{DwmGetWindowAttribute, DWMWA_CLOAKED, DWMWA_EXTENDED_FRAME_BOUNDS};
use windows::Win32::Graphics::Gdi::*;
use windows::Win32::System::Threading::{OpenProcess, QueryFullProcessImageNameW, PROCESS_NAME_WIN32, PROCESS_QUERY_LIMITED_INFORMATION};
use windows::Win32::UI::WindowsAndMessaging::*;

/// What the Inspect window shows of a window (WindowInfo in ShareX.HelpersLib).
#[derive(Clone, Debug, Default)]
pub struct Inspected {
    pub hwnd: isize,
    pub title: String,
    pub class: String,
    /// Process.ProcessName: the executable's name without its extension.
    pub process_name: String,
    /// The executable's file name.
    pub process_file: String,
    pub pid: u32,
    /// CaptureHelpers.GetWindowRectangle: the frame without its invisible border.
    pub rect: Rect,
    /// The client area, on the screen.
    pub client: Rect,
    pub style: u32,
    pub ex_style: u32,
    /// 255 unless the window is layered with an alpha.
    pub opacity: u8,
    pub icon: Option<Bitmap>,
}

fn hwnd(h: isize) -> HWND {
    HWND(h as *mut _)
}

fn text_of(h: HWND) -> String {
    let mut buf = [0u16; 512];
    let n = unsafe { GetWindowTextW(h, &mut buf) } as usize;
    String::from_utf16_lossy(&buf[..n])
}

fn class_of(h: HWND) -> String {
    let mut buf = [0u16; 256];
    let n = unsafe { GetClassNameW(h, &mut buf) } as usize;
    String::from_utf16_lossy(&buf[..n])
}

fn process_path(pid: u32) -> String {
    unsafe {
        let Ok(p) = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, false, pid) else { return String::new() };
        let mut buf = [0u16; 1024];
        let mut len = buf.len() as u32;
        let ok = QueryFullProcessImageNameW(p, PROCESS_NAME_WIN32, PWSTR(buf.as_mut_ptr()), &mut len).is_ok();
        let _ = CloseHandle(p);
        if ok { String::from_utf16_lossy(&buf[..len as usize]) } else { String::new() }
    }
}

fn frame_rect(h: HWND) -> Rect {
    let mut r = RECT::default();
    unsafe {
        if DwmGetWindowAttribute(h, DWMWA_EXTENDED_FRAME_BOUNDS, &mut r as *mut _ as *mut _, std::mem::size_of::<RECT>() as u32).is_err() || r.right <= r.left {
            let _ = GetWindowRect(h, &mut r);
        }
    }
    Rect::from_ltrb(r.left, r.top, r.right, r.bottom)
}

fn client_rect(h: HWND) -> Rect {
    let mut r = RECT::default();
    let mut p = POINT::default();
    unsafe {
        let _ = GetClientRect(h, &mut r);
        let _ = ClientToScreen(h, &mut p);
    }
    Rect::new(p.x, p.y, r.right - r.left, r.bottom - r.top)
}

/// The window's small icon (NativeMethods.GetApplicationIcon), drawn at `px` square.
pub fn window_icon(h: isize, px: u32) -> Option<Bitmap> {
    let h = hwnd(h);
    let ask = |kind: usize| -> isize {
        let mut out = 0usize;
        unsafe {
            let _ = SendMessageTimeoutW(h, WM_GETICON, WPARAM(kind), LPARAM(0), SMTO_ABORTIFHUNG, 1000, Some(&mut out));
        }
        out as isize
    };
    let mut icon = ask(ICON_SMALL2 as usize);
    if icon == 0 {
        icon = ask(ICON_SMALL as usize);
    }
    if icon == 0 {
        icon = unsafe { GetClassLongPtrW(h, GCLP_HICONSM) } as isize;
    }
    if icon == 0 {
        let mut out = 0usize;
        unsafe {
            let _ = SendMessageTimeoutW(h, WM_QUERYDRAGICON, WPARAM(0), LPARAM(0), SMTO_ABORTIFHUNG, 1000, Some(&mut out));
        }
        icon = out as isize;
    }
    if icon == 0 {
        icon = ask(ICON_BIG as usize);
    }
    if icon == 0 {
        icon = unsafe { GetClassLongPtrW(h, GCLP_HICON) } as isize;
    }
    (icon != 0).then(|| draw_icon(HICON(icon as *mut _), px)).flatten()
}

/// An icon drawn into a bitmap: drawn over black and over white, the difference gives its
/// alpha, so icons with and without their own alpha come out right.
fn draw_icon(icon: HICON, px: u32) -> Option<Bitmap> {
    let draw = |bg: u8| -> Option<Vec<u8>> {
        unsafe {
            let screen = GetDC(None);
            let dc = CreateCompatibleDC(Some(screen));
            let bmi = BITMAPINFO { bmiHeader: BITMAPINFOHEADER { biSize: std::mem::size_of::<BITMAPINFOHEADER>() as u32, biWidth: px as i32, biHeight: -(px as i32), biPlanes: 1, biBitCount: 32, biCompression: BI_RGB.0, ..Default::default() }, ..Default::default() };
            let mut bits = std::ptr::null_mut();
            let dib = CreateDIBSection(Some(dc), &bmi, DIB_RGB_COLORS, &mut bits, None, 0).ok();
            let out = dib.and_then(|dib| {
                let old = SelectObject(dc, dib.into());
                let n = (px * px * 4) as usize;
                std::ptr::write_bytes(bits as *mut u8, bg, n);
                let ok = DrawIconEx(dc, 0, 0, icon, px as i32, px as i32, 0, None, DI_NORMAL).is_ok();
                let v = ok.then(|| std::slice::from_raw_parts(bits as *const u8, n).to_vec());
                SelectObject(dc, old);
                let _ = DeleteObject(dib.into());
                v
            });
            let _ = DeleteDC(dc);
            ReleaseDC(None, screen);
            out
        }
    };
    let (black, white) = (draw(0)?, draw(255)?);
    let mut out = vec![0u8; black.len()];
    for i in (0..black.len()).step_by(4) {
        let a = 255 - (white[i + 1] as i32 - black[i + 1] as i32).clamp(0, 255);
        out[i + 3] = a as u8;
        for c in 0..3 {
            // Over black the colour is already premultiplied; undo it.
            out[i + c] = if a == 0 { 0 } else { ((black[i + c] as i32 * 255 + a / 2) / a).clamp(0, 255) as u8 };
        }
    }
    Bitmap::from_bgra(px, px, out)
}

/// Everything the Inspect window shows of `h`, or `None` if it is gone.
pub fn inspect(h: isize, icon_px: u32) -> Option<Inspected> {
    let w = hwnd(h);
    unsafe {
        if !IsWindow(Some(w)).as_bool() {
            return None;
        }
        let mut pid = 0u32;
        GetWindowThreadProcessId(w, Some(&mut pid));
        let path = process_path(pid);
        let file = path.rsplit(['\\', '/']).next().unwrap_or("").to_string();
        let name = match file.rfind('.') {
            Some(i) => file[..i].to_string(),
            None => file.clone(),
        };
        let style = GetWindowLongW(w, GWL_STYLE) as u32;
        let ex_style = GetWindowLongW(w, GWL_EXSTYLE) as u32;
        let mut opacity = 255u8;
        if ex_style & WS_EX_LAYERED.0 != 0 {
            let mut alpha = 255u8;
            let mut flags = LAYERED_WINDOW_ATTRIBUTES_FLAGS(0);
            if GetLayeredWindowAttributes(w, None, Some(&mut alpha), Some(&mut flags)).is_ok() {
                opacity = alpha;
            }
        }
        Some(Inspected { hwnd: h, title: text_of(w), class: class_of(w), process_name: name, process_file: file, pid, rect: frame_rect(w), client: client_rect(w), style, ex_style, opacity, icon: window_icon(h, icon_px) })
    }
}

/// One window of the Inspect window's list.
#[derive(Clone, Debug)]
pub struct Listed {
    pub hwnd: isize,
    pub title: String,
    pub process_name: String,
    pub icon: Option<Bitmap>,
}

/// InspectWindowService.GetVisibleWindows: visible, uncloaked, titled windows with a size,
/// not the desktop or the Start button, nor `ignore`; in EnumWindows order (the caller sorts).
pub fn windows_to_inspect(ignore: isize, icon_px: u32) -> Vec<Listed> {
    struct Ctx {
        ignore: isize,
        px: u32,
        out: Vec<Listed>,
    }
    unsafe extern "system" fn each(h: HWND, l: LPARAM) -> BOOL {
        let ctx = &mut *(l.0 as *mut Ctx);
        if h.0 as isize == ctx.ignore || !IsWindowVisible(h).as_bool() {
            return true.into();
        }
        let mut cloaked = 0u32;
        let _ = DwmGetWindowAttribute(h, DWMWA_CLOAKED, &mut cloaked as *mut _ as *mut _, 4);
        let title = text_of(h);
        let class = class_of(h);
        let r = frame_rect(h);
        if cloaked != 0 || title.trim().is_empty() || r.w <= 0 || r.h <= 0 || class.eq_ignore_ascii_case("Progman") || class.eq_ignore_ascii_case("Button") {
            return true.into();
        }
        let mut pid = 0u32;
        GetWindowThreadProcessId(h, Some(&mut pid));
        let file = process_path(pid).rsplit(['\\', '/']).next().unwrap_or("").to_string();
        let name = match file.rfind('.') {
            Some(i) => file[..i].to_string(),
            None => file,
        };
        ctx.out.push(Listed { hwnd: h.0 as isize, title, process_name: name, icon: window_icon(h.0 as isize, ctx.px) });
        true.into()
    }
    let mut ctx = Ctx { ignore, px: icon_px, out: Vec::new() };
    unsafe {
        let _ = EnumWindows(Some(each), LPARAM(&mut ctx as *mut _ as isize));
    }
    ctx.out
}

/// InspectWindowService.GetWindowAtPoint: the window under a screen point, or its top-level
/// window.
pub fn window_at(x: i32, y: i32, top_level: bool) -> isize {
    unsafe {
        let h = WindowFromPoint(POINT { x, y });
        if top_level && !h.0.is_null() {
            GetAncestor(h, GA_ROOT).0 as isize
        } else {
            h.0 as isize
        }
    }
}

/// WindowInfo.TopMost = on.
pub fn set_topmost(h: isize, on: bool) {
    unsafe {
        let _ = SetWindowPos(hwnd(h), Some(if on { HWND_TOPMOST } else { HWND_NOTOPMOST }), 0, 0, 0, 0, SWP_NOMOVE | SWP_NOSIZE);
    }
}

/// WindowInfo.Opacity = alpha: layered with that alpha, or not layered at 255.
pub fn set_opacity(h: isize, alpha: u8) {
    let w = hwnd(h);
    unsafe {
        let ex = GetWindowLongW(w, GWL_EXSTYLE) as u32;
        if alpha < 255 {
            SetWindowLongW(w, GWL_EXSTYLE, (ex | WS_EX_LAYERED.0) as i32);
            let _ = SetLayeredWindowAttributes(w, COLORREF(0), alpha, LWA_ALPHA);
        } else {
            SetWindowLongW(w, GWL_EXSTYLE, (ex & !WS_EX_LAYERED.0) as i32);
        }
    }
}

/// NativeMethods.SearchWindow: the top-level window titled exactly `title`, else the first
/// process main window (visible, unowned) whose title contains it, ignoring case.
pub fn search_window(title: &str) -> isize {
    let wide = super::wide(title);
    let exact = unsafe { FindWindowW(PCWSTR::null(), PCWSTR(wide.as_ptr())) }.map(|h| h.0 as isize).unwrap_or(0);
    if exact != 0 {
        return exact;
    }
    struct Ctx<'a> {
        search: &'a str,
        found: isize,
    }
    unsafe extern "system" fn each(h: HWND, l: LPARAM) -> BOOL {
        let ctx = &mut *(l.0 as *mut Ctx);
        let unowned = GetWindow(h, GW_OWNER).map_or(true, |o| o.0.is_null());
        if IsWindowVisible(h).as_bool() && unowned && lx_core::winstyle::title_matches(&text_of(h), ctx.search) && !text_of(h).is_empty() {
            ctx.found = h.0 as isize;
            return false.into();
        }
        true.into()
    }
    let mut ctx = Ctx { search: title, found: 0 };
    unsafe {
        let _ = EnumWindows(Some(each), LPARAM(&mut ctx as *mut _ as isize));
    }
    ctx.found
}

/// The windows made borderless, with what to restore: their rectangle and styles.
static BORDERLESS: Mutex<Vec<(isize, RECT, u32, u32)>> = Mutex::new(Vec::new());

/// BorderlessWindowManager.ToggleBorderlessWindow: a window made borderless is restored to its
/// border, styles and size; any other loses its frame and fills its monitor (or the monitor's
/// working area, to keep the taskbar visible).
pub fn toggle_borderless(h: isize, work_area: bool) {
    let w = hwnd(h);
    let flags = SWP_FRAMECHANGED | SWP_NOOWNERZORDER | SWP_NOZORDER;
    unsafe {
        if IsIconic(w).as_bool() {
            let _ = ShowWindow(w, SW_RESTORE);
        }
        let saved = {
            let mut list = BORDERLESS.lock().unwrap();
            list.iter().position(|e| e.0 == h).map(|i| list.remove(i))
        };
        match saved {
            Some((_, r, style, ex)) => {
                SetWindowLongW(w, GWL_STYLE, style as i32);
                SetWindowLongW(w, GWL_EXSTYLE, ex as i32);
                let _ = SetWindowPos(w, Some(HWND_TOP), r.left, r.top, r.right - r.left, r.bottom - r.top, flags);
            }
            None => {
                let mut r = RECT::default();
                let _ = GetWindowRect(w, &mut r);
                let style = GetWindowLongW(w, GWL_STYLE) as u32;
                let ex = GetWindowLongW(w, GWL_EXSTYLE) as u32;
                BORDERLESS.lock().unwrap().push((h, r, style, ex));
                let (ns, nex) = lx_core::winstyle::borderless(style, ex);
                SetWindowLongW(w, GWL_STYLE, ns as i32);
                SetWindowLongW(w, GWL_EXSTYLE, nex as i32);
                let mon = MonitorFromWindow(w, MONITOR_DEFAULTTONEAREST);
                let mut mi = MONITORINFO { cbSize: std::mem::size_of::<MONITORINFO>() as u32, ..Default::default() };
                let b = if GetMonitorInfoW(mon, &mut mi).as_bool() { if work_area { mi.rcWork } else { mi.rcMonitor } } else { RECT::default() };
                let mut f = flags;
                if b.right <= b.left || b.bottom <= b.top {
                    f |= SWP_NOMOVE | SWP_NOSIZE;
                }
                let _ = SetWindowPos(w, Some(HWND_TOP), b.left, b.top, b.right - b.left, b.bottom - b.top, f);
            }
        }
    }
}

/// How a pick on the overlay ended.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Picked {
    At(i32, i32),
    Cancelled,
}

struct Shared {
    result: Option<Picked>,
    waker: Box<dyn Fn() + Send>,
}

static PICK: Mutex<Option<Arc<Mutex<Shared>>>> = Mutex::new(None);

/// ShareX's InspectWindowPickerOverlay: over every monitor a 10 % black layer with a cross
/// pointer and, at the top centre, the instruction panel (drawn by the caller, `panel` per
/// monitor scale). A left click picks the point, a right click or Escape cancels. The windows go
/// when this is dropped.
pub struct PickOverlay {
    windows: Vec<isize>,
    shared: Arc<Mutex<Shared>>,
}

const CLASS: PCWSTR = windows::core::w!("LawyerXInspectPicker");

unsafe extern "system" fn picker_proc(h: HWND, msg: u32, w: WPARAM, l: LPARAM) -> LRESULT {
    let done = |r: Picked| {
        if let Some(s) = PICK.lock().unwrap().as_ref() {
            let mut s = s.lock().unwrap();
            if s.result.is_none() {
                s.result = Some(r);
                (s.waker)();
            }
        }
    };
    match msg {
        WM_LBUTTONUP => {
            let mut p = POINT::default();
            let _ = GetCursorPos(&mut p);
            done(Picked::At(p.x, p.y));
            LRESULT(0)
        }
        WM_RBUTTONUP => {
            done(Picked::Cancelled);
            LRESULT(0)
        }
        WM_KEYDOWN if w.0 == 0x1B => {
            done(Picked::Cancelled);
            LRESULT(0)
        }
        // Closed another way (Alt+F4): the pick ends too.
        WM_CLOSE => {
            done(Picked::Cancelled);
            LRESULT(0)
        }
        WM_SETCURSOR => {
            if let Ok(c) = LoadCursorW(None, IDC_CROSS) {
                SetCursor(Some(c));
            }
            LRESULT(1)
        }
        _ => DefWindowProcW(h, msg, w, l),
    }
}

impl PickOverlay {
    /// One overlay per monitor (`rect` in screen pixels, `panel` its instruction panel image,
    /// placed 16 points below the top, centred). `waker` is called once when the pick ends.
    pub fn start(monitors: &[(Rect, Bitmap, i32)], waker: Box<dyn Fn() + Send>) -> Self {
        let shared = Arc::new(Mutex::new(Shared { result: None, waker }));
        *PICK.lock().unwrap() = Some(shared.clone());
        let mut windows = Vec::new();
        unsafe {
            let inst = windows::Win32::System::LibraryLoader::GetModuleHandleW(None).unwrap_or_default();
            let wc = WNDCLASSW { lpfnWndProc: Some(picker_proc), hInstance: inst.into(), lpszClassName: CLASS, hCursor: LoadCursorW(None, IDC_CROSS).unwrap_or_default(), ..Default::default() };
            RegisterClassW(&wc);
            for (r, panel, top) in monitors {
                // A monitor whose panel could not be drawn still gets the dim.
                let panel = if panel.width() == 0 { &Bitmap::new(0, 0) } else { panel };
                let Ok(h) = CreateWindowExW(WS_EX_LAYERED | WS_EX_TOPMOST | WS_EX_TOOLWINDOW, CLASS, windows::core::w!("LawyerX - Inspect"), WS_POPUP, r.x, r.y, r.w, r.h, None, None, Some(inst.into()), None) else { continue };
                paint_layer(h, *r, panel, *top);
                let _ = ShowWindow(h, SW_SHOW);
                windows.push((h.0 as isize, *r));
            }
            // Keys go to the overlay under the pointer.
            let mut p = POINT::default();
            let _ = GetCursorPos(&mut p);
            let under = windows.iter().position(|(_, r)| r.contains(lx_core::Point::new(p.x, p.y))).unwrap_or(0);
            if let Some(&(h, _)) = windows.get(under) {
                let _ = SetForegroundWindow(hwnd(h));
                let _ = windows::Win32::UI::Input::KeyboardAndMouse::SetFocus(Some(hwnd(h)));
            }
        }
        Self { windows: windows.into_iter().map(|(h, _)| h).collect(), shared }
    }

    /// No overlay window could be made.
    pub fn is_empty(&self) -> bool {
        self.windows.is_empty()
    }

    pub fn result(&self) -> Option<Picked> {
        self.shared.lock().unwrap().result
    }

    /// Hides the overlays (before looking for the window under the picked point).
    pub fn hide(&self) {
        for &h in &self.windows {
            unsafe {
                let _ = ShowWindow(hwnd(h), SW_HIDE);
            }
        }
    }
}

impl Drop for PickOverlay {
    fn drop(&mut self) {
        for &h in &self.windows {
            unsafe {
                let _ = DestroyWindow(hwnd(h));
            }
        }
        let mut g = PICK.lock().unwrap();
        if g.as_ref().is_some_and(|s| Arc::ptr_eq(s, &self.shared)) {
            *g = None;
        }
    }
}

/// The layer's pixels: black at alpha 0x19 everywhere, the panel image on top.
fn paint_layer(h: HWND, r: Rect, panel: &Bitmap, top: i32) {
    let (w, hgt) = (r.w.max(1) as u32, r.h.max(1) as u32);
    let px = layer_pixels(w, hgt, panel, top);
    unsafe {
        let screen = GetDC(None);
        let dc = CreateCompatibleDC(Some(screen));
        let bmi = BITMAPINFO { bmiHeader: BITMAPINFOHEADER { biSize: std::mem::size_of::<BITMAPINFOHEADER>() as u32, biWidth: w as i32, biHeight: -(hgt as i32), biPlanes: 1, biBitCount: 32, biCompression: BI_RGB.0, ..Default::default() }, ..Default::default() };
        let mut bits = std::ptr::null_mut();
        if let Ok(dib) = CreateDIBSection(Some(dc), &bmi, DIB_RGB_COLORS, &mut bits, None, 0) {
            std::ptr::copy_nonoverlapping(px.as_ptr(), bits as *mut u8, px.len());
            let old = SelectObject(dc, dib.into());
            let pos = POINT { x: r.x, y: r.y };
            let size = windows::Win32::Foundation::SIZE { cx: w as i32, cy: hgt as i32 };
            let src = POINT::default();
            let blend = BLENDFUNCTION { BlendOp: AC_SRC_OVER as u8, BlendFlags: 0, SourceConstantAlpha: 255, AlphaFormat: AC_SRC_ALPHA as u8 };
            let _ = UpdateLayeredWindow(h, Some(screen), Some(&pos), Some(&size), Some(dc), Some(&src), COLORREF(0), Some(&blend), ULW_ALPHA);
            SelectObject(dc, old);
            let _ = DeleteObject(dib.into());
        }
        let _ = DeleteDC(dc);
        ReleaseDC(None, screen);
    }
}

/// Premultiplied BGRA for the layer: 0x19 black, the (straight alpha) panel blended in at the top
/// centre, `top` pixels down.
pub fn layer_pixels(w: u32, h: u32, panel: &Bitmap, top: i32) -> Vec<u8> {
    let mut px = vec![0u8; (w * h * 4) as usize];
    for p in px.chunks_exact_mut(4) {
        p[3] = 0x19;
    }
    let (pw, ph) = (panel.width() as i32, panel.height() as i32);
    let x0 = (w as i32 - pw) / 2;
    let src = panel.bgra();
    for y in 0..ph {
        let ty = top + y;
        if ty < 0 || ty >= h as i32 {
            continue;
        }
        for x in 0..pw {
            let tx = x0 + x;
            if tx < 0 || tx >= w as i32 {
                continue;
            }
            let s = ((y * pw + x) * 4) as usize;
            let d = ((ty as u32 * w + tx as u32) * 4) as usize;
            let a = src[s + 3] as u32;
            // Source over the 0x19 black, premultiplied.
            for c in 0..3 {
                px[d + c] = ((src[s + c] as u32 * a + px[d + c] as u32 * (255 - a)) / 255) as u8;
            }
            px[d + 3] = (a + 0x19 * (255 - a) / 255) as u8;
        }
    }
    px
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_layer_is_a_light_dim_with_the_panel_on_top() {
        let panel = Bitmap::filled(4, 2, [10, 20, 30, 255]);
        let px = layer_pixels(10, 6, &panel, 1);
        // Away from the panel: transparent black at alpha 0x19.
        assert_eq!(&px[0..4], &[0, 0, 0, 0x19]);
        // The panel's first pixel, centred: x = 3, y = 1.
        let d = ((10 + 3) * 4) as usize;
        assert_eq!(&px[d..d + 4], &[10, 20, 30, 255]);
    }
}
