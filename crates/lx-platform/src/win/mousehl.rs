//! ShareX's mouse highlighter on Windows: a low-level mouse hook and one click-through layered
//! window per monitor (MouseHighlighterMouseHook, MouseHighlighterOverlayWindow), all on one
//! thread of their own so the interface never waits on them. The drawing is lx_core::mousehl.

use lx_core::mousehl::{self, Options, State};
use lx_core::Rect;
use std::cell::{Cell, RefCell};
use std::sync::{Arc, Mutex};
use std::time::Instant;
use windows::core::{w, PCWSTR};
use windows::Win32::Foundation::{COLORREF, HINSTANCE, HWND, LPARAM, LRESULT, POINT, SIZE, WPARAM};
use windows::Win32::Graphics::Gdi::{
    CreateCompatibleDC, CreateDIBSection, DeleteDC, DeleteObject, SelectObject, AC_SRC_ALPHA, AC_SRC_OVER, BITMAPINFO, BITMAPINFOHEADER, BI_RGB, BLENDFUNCTION, DIB_RGB_COLORS, HBITMAP, HDC, HGDIOBJ,
};
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::System::Threading::GetCurrentThreadId;
use windows::Win32::UI::WindowsAndMessaging::*;

/// A button event from the hook: button (0 primary, 1 secondary, 2 middle), pressed, where.
type Event = (usize, bool, (i32, i32), Instant);

thread_local! {
    static EVENTS: RefCell<Vec<Event>> = const { RefCell::new(Vec::new()) };
    static CURSOR: Cell<(i32, i32)> = const { Cell::new((0, 0)) };
    static DISPLAY_CHANGED: Cell<bool> = const { Cell::new(false) };
}

/// The running highlighter. Dropping it stops it.
pub struct Highlighter {
    thread: u32,
    join: Option<std::thread::JoinHandle<()>>,
    options: Arc<Mutex<(Options, u64)>>,
}

impl Highlighter {
    /// Starts it; fails when the hook cannot be installed.
    pub fn start(options: Options) -> Result<Self, String> {
        let shared = Arc::new(Mutex::new((options, 0u64)));
        let inner = shared.clone();
        let (tx, rx) = std::sync::mpsc::channel();
        let join = std::thread::Builder::new()
            .name("lx-mouse-highlighter".into())
            .spawn(move || run(inner, tx))
            .map_err(|e| e.to_string())?;
        match rx.recv() {
            Ok(Ok(thread)) => Ok(Self { thread, join: Some(join), options: shared }),
            Ok(Err(e)) => {
                let _ = join.join();
                Err(e)
            }
            Err(_) => Err("the highlighter thread ended".into()),
        }
    }

    /// RefreshOptions: what is showing starts over with the new options.
    pub fn update(&self, options: Options) {
        if let Ok(mut o) = self.options.lock() {
            o.0 = options;
            o.1 += 1;
        }
    }
}

impl Drop for Highlighter {
    fn drop(&mut self) {
        // SAFETY: posting to a thread id; harmless if the thread is already gone.
        unsafe {
            let _ = PostThreadMessageW(self.thread, WM_QUIT, WPARAM(0), LPARAM(0));
        }
        if let Some(j) = self.join.take() {
            let _ = j.join();
        }
    }
}

unsafe extern "system" fn hook(code: i32, wparam: WPARAM, lparam: LPARAM) -> LRESULT {
    if code >= 0 {
        let info = &*(lparam.0 as *const MSLLHOOKSTRUCT);
        let at = (info.pt.x, info.pt.y);
        CURSOR.with(|c| c.set(at));
        let ev = match wparam.0 as u32 {
            WM_LBUTTONDOWN => Some((0, true)),
            WM_LBUTTONUP => Some((0, false)),
            WM_RBUTTONDOWN => Some((1, true)),
            WM_RBUTTONUP => Some((1, false)),
            WM_MBUTTONDOWN => Some((2, true)),
            WM_MBUTTONUP => Some((2, false)),
            _ => None,
        };
        if let Some((b, down)) = ev {
            // MouseHighlighterInputBuffer: bounded; a burst beyond it starts over.
            EVENTS.with(|e| {
                let mut e = e.borrow_mut();
                if e.len() < 256 {
                    e.push((b, down, at, Instant::now()));
                }
            });
        }
    }
    CallNextHookEx(None, code, wparam, lparam)
}

unsafe extern "system" fn wndproc(hwnd: HWND, msg: u32, wparam: WPARAM, lparam: LPARAM) -> LRESULT {
    match msg {
        WM_NCHITTEST => LRESULT(-1), // HTTRANSPARENT: clicks go through.
        WM_MOUSEACTIVATE => LRESULT(3), // MA_NOACTIVATE
        WM_DISPLAYCHANGE => {
            DISPLAY_CHANGED.with(|d| d.set(true));
            DefWindowProcW(hwnd, msg, wparam, lparam)
        }
        _ => DefWindowProcW(hwnd, msg, wparam, lparam),
    }
}

/// One monitor's overlay window and its reusable DIB.
struct Overlay {
    hwnd: HWND,
    screen: Rect,
    dc: HDC,
    bitmap: HBITMAP,
    old: HGDIOBJ,
    bits: *mut u8,
    buf: (u32, u32),
    visible: bool,
}

impl Overlay {
    fn new(instance: HINSTANCE, screen: Rect) -> Option<Self> {
        let ex = WS_EX_LAYERED | WS_EX_TRANSPARENT | WS_EX_TOOLWINDOW | WS_EX_NOACTIVATE | WS_EX_TOPMOST;
        // SAFETY: a plain popup of our registered class.
        let hwnd = unsafe { CreateWindowExW(ex, w!("LawyerXMouseHighlighter"), w!("LawyerX - Mouse highlighter overlay"), WS_POPUP, screen.x, screen.y, 1, 1, None, None, Some(instance), None).ok()? };
        Some(Self { hwnd, screen, dc: HDC::default(), bitmap: HBITMAP::default(), old: HGDIOBJ::default(), bits: std::ptr::null_mut(), buf: (0, 0), visible: false })
    }

    /// EnsureBuffer: reused while the effect fits and is not far smaller.
    fn ensure(&mut self, w: u32, h: u32) -> bool {
        if !self.bits.is_null() && w <= self.buf.0 && h <= self.buf.1 && w >= self.buf.0 / 4 && h >= self.buf.1 / 4 {
            return true;
        }
        self.release();
        let (bw, bh) = (w.div_ceil(64) * 64, h.div_ceil(64) * 64);
        // SAFETY: a top-down 32-bit DIB section selected into a memory DC we own.
        unsafe {
            self.dc = CreateCompatibleDC(None);
            let info = BITMAPINFO {
                bmiHeader: BITMAPINFOHEADER { biSize: std::mem::size_of::<BITMAPINFOHEADER>() as u32, biWidth: bw as i32, biHeight: -(bh as i32), biPlanes: 1, biBitCount: 32, biCompression: BI_RGB.0, ..Default::default() },
                ..Default::default()
            };
            let mut bits = std::ptr::null_mut();
            let Ok(bitmap) = CreateDIBSection(Some(self.dc), &info, DIB_RGB_COLORS, &mut bits, None, 0) else {
                self.release();
                return false;
            };
            self.bitmap = bitmap;
            self.old = SelectObject(self.dc, HGDIOBJ(bitmap.0));
            self.bits = bits as *mut u8;
        }
        self.buf = (bw, bh);
        true
    }

    fn release(&mut self) {
        // SAFETY: undoes what ensure made, in reverse.
        unsafe {
            if !self.old.is_invalid() {
                SelectObject(self.dc, self.old);
            }
            if !self.bitmap.is_invalid() {
                let _ = DeleteObject(HGDIOBJ(self.bitmap.0));
            }
            if !self.dc.is_invalid() {
                let _ = DeleteDC(self.dc);
            }
        }
        self.old = HGDIOBJ::default();
        self.bitmap = HBITMAP::default();
        self.dc = HDC::default();
        self.bits = std::ptr::null_mut();
        self.buf = (0, 0);
    }

    fn refresh(&mut self, s: &State, o: &Options, time: f64) {
        let Some(b) = mousehl::effect_bounds(s, o, self.screen) else {
            if self.visible {
                // SAFETY: our own window.
                unsafe {
                    let _ = ShowWindow(self.hwnd, SW_HIDE);
                }
                self.visible = false;
            }
            return;
        };
        let (w, h) = (b.w as u32, b.h as u32);
        if w == 0 || h == 0 || !self.ensure(w, h) {
            return;
        }
        // SAFETY: `bits` is the DIB's buf.0 x buf.1 x 4 bytes, alive until release.
        let bytes = unsafe { std::slice::from_raw_parts_mut(self.bits, (self.buf.0 * self.buf.1 * 4) as usize) };
        let Some(mut pm) = mousehl::PixmapMut::from_bytes(&mut bytes[..(self.buf.0 * h * 4) as usize], self.buf.0, h) else { return };
        mousehl::draw(s, o, time, &mut pm, (b.x, b.y), true);
        let dst = POINT { x: b.x, y: b.y };
        let src = POINT { x: 0, y: 0 };
        let size = SIZE { cx: w as i32, cy: h as i32 };
        let blend = BLENDFUNCTION { BlendOp: AC_SRC_OVER as u8, BlendFlags: 0, SourceConstantAlpha: 255, AlphaFormat: AC_SRC_ALPHA as u8 };
        // SAFETY: our layered window, our DC; the arguments outlive the call.
        unsafe {
            let _ = UpdateLayeredWindow(self.hwnd, None, Some(&dst), Some(&size), Some(self.dc), Some(&src), COLORREF(0), Some(&blend), ULW_ALPHA);
            if !self.visible {
                let _ = SetWindowPos(self.hwnd, Some(HWND_TOPMOST), b.x, b.y, w as i32, h as i32, SWP_NOACTIVATE | SWP_SHOWWINDOW);
                self.visible = true;
            }
        }
    }
}

impl Drop for Overlay {
    fn drop(&mut self) {
        self.release();
        // SAFETY: our own window, on its own thread.
        unsafe {
            let _ = DestroyWindow(self.hwnd);
        }
    }
}

fn overlays(instance: HINSTANCE) -> Vec<Overlay> {
    crate::win::display::monitors().into_iter().filter_map(|m| Overlay::new(instance, m.bounds)).collect()
}

fn run(shared: Arc<Mutex<(Options, u64)>>, ready: std::sync::mpsc::Sender<Result<u32, String>>) {
    // SAFETY: everything below is created, used and destroyed on this thread.
    unsafe {
        let Ok(module) = GetModuleHandleW(PCWSTR::null()) else {
            let _ = ready.send(Err("no module handle".into()));
            return;
        };
        let instance = HINSTANCE(module.0);
        let class = WNDCLASSEXW { cbSize: std::mem::size_of::<WNDCLASSEXW>() as u32, lpfnWndProc: Some(wndproc), hInstance: instance, lpszClassName: w!("LawyerXMouseHighlighter"), ..Default::default() };
        RegisterClassExW(&class);
        let Ok(hook_handle) = SetWindowsHookExW(WH_MOUSE_LL, Some(hook), Some(instance), 0) else {
            let _ = ready.send(Err("the mouse hook could not be installed".into()));
            return;
        };
        let mut cursor = POINT::default();
        let _ = GetCursorPos(&mut cursor);
        CURSOR.with(|c| c.set((cursor.x, cursor.y)));
        let start = Instant::now();
        let (mut options, mut seen) = shared.lock().map(|o| (o.0.clone(), o.1)).unwrap_or_default();
        let mut state = State::new((cursor.x, cursor.y));
        let mut windows = overlays(instance);
        // 60 frames a second, as the service's timer.
        let timer = SetTimer(None, 0, 16, None);
        let _ = ready.send(Ok(GetCurrentThreadId()));
        let mut msg = MSG::default();
        while GetMessageW(&mut msg, None, 0, 0).as_bool() {
            if msg.message != WM_TIMER || !msg.hwnd.is_invalid() {
                let _ = TranslateMessage(&msg);
                DispatchMessageW(&msg);
                continue;
            }
            if let Ok(o) = shared.lock() {
                if o.1 != seen {
                    options = o.0.clone();
                    seen = o.1;
                    state.reset();
                    EVENTS.with(|e| e.borrow_mut().clear());
                }
            }
            if DISPLAY_CHANGED.with(|d| d.replace(false)) {
                windows = overlays(instance);
            }
            let ms = |t: Instant| t.duration_since(start).as_secs_f64() * 1000.0;
            for (b, down, at, t) in EVENTS.with(|e| std::mem::take(&mut *e.borrow_mut())) {
                state.move_cursor(&options, at);
                if down {
                    state.press(&options, b, at, ms(t));
                } else {
                    state.release(&options, b, at, ms(t));
                }
            }
            state.move_cursor(&options, CURSOR.with(|c| c.get()));
            let now = ms(Instant::now());
            state.tick(&options, now);
            for w in &mut windows {
                w.refresh(&state, &options, now);
            }
        }
        let _ = KillTimer(None, timer);
        let _ = UnhookWindowsHookEx(hook_handle);
        drop(windows);
        let _ = UnregisterClassW(w!("LawyerXMouseHighlighter"), Some(instance));
    }
}
