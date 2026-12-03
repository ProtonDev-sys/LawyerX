//! Clipboard.
//!
//! Copying an image must feel instant, so `set_image` copies no pixels: CF_DIB, which
//! every Windows app can paste, is promised with delayed rendering and built from the
//! kept bitmap when something first asks for it. The "PNG" format, which Chromium,
//! Firefox, Office and Photoshop prefer because it is unambiguous about colour and alpha,
//! is promised the same way and encoded only when asked for (or handed over early via
//! `provide_png` if the save pipeline has already encoded it).

use super::wide;
use lx_core::{encode, Bitmap};
use std::sync::{Arc, Mutex, OnceLock};
use windows::core::{w, PCWSTR};
use windows::Win32::Foundation::{HANDLE, HGLOBAL, HWND, LPARAM, LRESULT, WPARAM};
use windows::Win32::Graphics::Gdi::{BITMAPINFOHEADER, BI_RGB};
use windows::Win32::System::DataExchange::*;
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::Foundation::GlobalFree;
use windows::Win32::System::Memory::{GlobalAlloc, GlobalLock, GlobalUnlock, GMEM_MOVEABLE};
use windows::Win32::UI::WindowsAndMessaging::*;

const CF_UNICODETEXT: u32 = 13;
const CF_DIB: u32 = 8;

struct Pending {
    generation: u64,
    bitmap: Arc<Bitmap>,
    png: Option<Arc<Vec<u8>>>,
    /// Which promised formats have been handed over for real.
    dib_done: bool,
    png_done: bool,
}

static PENDING: Mutex<Option<Pending>> = Mutex::new(None);
static GENERATION: Mutex<u64> = Mutex::new(0);
static OWNER: OnceLock<isize> = OnceLock::new();
static PNG_FORMAT: OnceLock<u32> = OnceLock::new();

fn png_format() -> u32 {
    *PNG_FORMAT.get_or_init(|| unsafe { RegisterClipboardFormatW(w!("PNG")) })
}

unsafe fn to_global(bytes_len: usize, fill: impl FnOnce(&mut [u8])) -> Option<HGLOBAL> {
    let h = GlobalAlloc(GMEM_MOVEABLE, bytes_len).ok()?;
    let p = GlobalLock(h) as *mut u8;
    if p.is_null() {
        let _ = GlobalFree(Some(h));
        return None;
    }
    fill(std::slice::from_raw_parts_mut(p, bytes_len));
    let _ = GlobalUnlock(h);
    Some(h)
}

unsafe fn render_png() {
    let (bitmap, ready) = {
        let guard = PENDING.lock().unwrap();
        match guard.as_ref() {
            Some(p) if !p.png_done => (p.bitmap.clone(), p.png.clone()),
            _ => return,
        }
    };
    let png = match ready {
        Some(p) => p,
        None => match encode::png_bytes(&bitmap, encode::PngEffort::Fast) {
            Ok(v) => Arc::new(v),
            Err(_) => return,
        },
    };
    if let Some(h) = to_global(png.len(), |dst| dst.copy_from_slice(&png)) {
        // The clipboard owns the memory only if it accepted it.
        if SetClipboardData(png_format(), Some(HANDLE(h.0))).is_err() {
            let _ = GlobalFree(Some(h));
        } else if let Some(p) = PENDING.lock().unwrap().as_mut() {
            p.png_done = true;
        }
    }
}

/// Hands over the promised CF_DIB, built when something first asks for it.
unsafe fn render_dib() {
    let bitmap = match PENDING.lock().unwrap().as_ref() {
        Some(p) if !p.dib_done => p.bitmap.clone(),
        _ => return,
    };
    if let Some(h) = build_dib(&bitmap) {
        if SetClipboardData(CF_DIB, Some(HANDLE(h.0))).is_err() {
            let _ = GlobalFree(Some(h));
        } else if let Some(p) = PENDING.lock().unwrap().as_mut() {
            p.dib_done = true;
        }
    }
}

/// `SetClipboardData` with no data (a promise) returns no handle even when it succeeds;
/// only a real error code counts as failure.
fn promised(r: windows::core::Result<HANDLE>) -> bool {
    match r {
        Ok(_) => true,
        Err(e) => e.code().is_ok(),
    }
}

unsafe extern "system" fn wnd_proc(hwnd: HWND, msg: u32, wparam: WPARAM, lparam: LPARAM) -> LRESULT {
    match msg {
        WM_RENDERFORMAT => {
            if wparam.0 as u32 == png_format() {
                render_png();
            } else if wparam.0 as u32 == CF_DIB {
                render_dib();
            }
            LRESULT(0)
        }
        WM_RENDERALLFORMATS => {
            // We are exiting while still owning the clipboard: make the promise real.
            if OpenClipboard(Some(hwnd)).is_ok() {
                if GetClipboardOwner().map(|o| o == hwnd).unwrap_or(false) {
                    render_dib();
                    render_png();
                }
                let _ = CloseClipboard();
            }
            LRESULT(0)
        }
        WM_DESTROYCLIPBOARD => {
            *PENDING.lock().unwrap() = None;
            LRESULT(0)
        }
        _ => DefWindowProcW(hwnd, msg, wparam, lparam),
    }
}

/// Creates the hidden clipboard-owner window. Call once on the thread that pumps
/// messages (the UI thread); delayed rendering requests arrive there.
pub fn init() {
    OWNER.get_or_init(|| unsafe {
        let hinstance = GetModuleHandleW(PCWSTR::null()).map(|h| h.into()).unwrap_or_default();
        let class = w!("LawyerXClipboardOwner");
        let wc = WNDCLASSW { lpfnWndProc: Some(wnd_proc), hInstance: hinstance, lpszClassName: class, ..Default::default() };
        RegisterClassW(&wc);
        CreateWindowExW(WINDOW_EX_STYLE(0), class, w!(""), WINDOW_STYLE(0), 0, 0, 0, 0, Some(HWND_MESSAGE), None, Some(hinstance), None)
            .map(|h| h.0 as isize)
            .unwrap_or(0)
    });
}

fn owner() -> Option<HWND> {
    OWNER.get().filter(|h| **h != 0).map(|h| HWND(*h as *mut _))
}

fn open(owner: HWND) -> bool {
    // Another app may hold the clipboard for a moment (clipboard managers do); retry briefly.
    for attempt in 0..8 {
        if unsafe { OpenClipboard(Some(owner)) }.is_ok() {
            return true;
        }
        std::thread::sleep(std::time::Duration::from_millis(1 << attempt.min(4)));
    }
    false
}

/// The image as a bottom-up CF_DIB in movable global memory, the way every Windows app
/// expects to paste it.
pub(crate) fn build_dib(bitmap: &Bitmap) -> Option<HGLOBAL> {
    let (w, h) = (bitmap.width() as usize, bitmap.height() as usize);
    let header = std::mem::size_of::<BITMAPINFOHEADER>();
    let stride = w * 4;
    unsafe {
        to_global(header + stride * h, |dst| {
            let bih = BITMAPINFOHEADER {
                biSize: header as u32,
                biWidth: w as i32,
                // Positive height means bottom-up rows. Top-down DIBs are legal but a
                // number of applications mishandle them on paste.
                biHeight: h as i32,
                biPlanes: 1,
                biBitCount: 32,
                biCompression: BI_RGB.0,
                biSizeImage: (stride * h) as u32,
                ..Default::default()
            };
            std::ptr::copy_nonoverlapping(&bih as *const _ as *const u8, dst.as_mut_ptr(), header);
            let src = bitmap.bgra();
            for y in 0..h {
                let s = (h - 1 - y) * stride;
                dst[header + y * stride..header + (y + 1) * stride].copy_from_slice(&src[s..s + stride]);
            }
        })
    }
}

/// Puts an image on the clipboard. Returns a generation number to pass to
/// `provide_png`, or `None` if the clipboard could not be opened.
pub fn set_image(bitmap: Arc<Bitmap>) -> Option<u64> {
    let owner = owner()?;
    if bitmap.width() == 0 || bitmap.height() == 0 || !open(owner) {
        return None;
    }
    let generation = {
        let mut g = GENERATION.lock().unwrap();
        *g += 1;
        *g
    };
    unsafe {
        let _ = EmptyClipboard();
        // EmptyClipboard sent WM_DESTROYCLIPBOARD for the previous image; set ours after it.
        *PENDING.lock().unwrap() = Some(Pending { generation, bitmap: bitmap.clone(), png: None, dib_done: false, png_done: false });

        // Both formats are promised and built only when something asks (a paste, or a
        // clipboard history that copies at once). Copying therefore costs no pixel copy
        // at all; the first paste builds the 32-bit DIB in about 2 ms.
        let dib = promised(SetClipboardData(CF_DIB, None));
        let _ = SetClipboardData(png_format(), None);
        let _ = CloseClipboard();
        dib.then_some(generation)
    }
}

/// Turns the promised CF_DIB into real data. Called a moment after `set_image`, once the
/// release path is over: copying stays instant, and from then on the image survives even
/// if LawyerX is killed before anything pastes. The PNG stays a promise (it is encoded on
/// demand, handed over by the save pipeline, or made real by `flush` at exit).
pub fn settle() {
    let Some(owner) = owner() else { return };
    if !PENDING.lock().unwrap().as_ref().is_some_and(|p| !p.dib_done) {
        return;
    }
    unsafe {
        if GetClipboardOwner().map(|o| o == owner).unwrap_or(false) && open(owner) {
            // Ownership may have moved while opening; only our own promise is fulfilled.
            if GetClipboardOwner().map(|o| o == owner).unwrap_or(false) {
                render_dib();
            }
            let _ = CloseClipboard();
        }
    }
}

/// Hands over an already encoded PNG for the image set with the given generation,
/// so a later paste does not have to encode.
pub fn provide_png(generation: u64, png: Arc<Vec<u8>>) {
    if let Some(p) = PENDING.lock().unwrap().as_mut() {
        if p.generation == generation {
            p.png = Some(png);
        }
    }
}

/// The clipboard's text, if it holds any.
pub fn get_text() -> Option<String> {
    let owner = owner()?;
    if !open(owner) {
        return None;
    }
    unsafe {
        let text = GetClipboardData(CF_UNICODETEXT).ok().and_then(|h| {
            let h = HGLOBAL(h.0);
            let p = GlobalLock(h) as *const u16;
            if p.is_null() {
                return None;
            }
            // CF_UNICODETEXT is NUL-terminated; never read past the block.
            let max = windows::Win32::System::Memory::GlobalSize(h) / 2;
            let len = (0..max).take_while(|&i| *p.add(i) != 0).count();
            let s = String::from_utf16_lossy(std::slice::from_raw_parts(p, len));
            let _ = GlobalUnlock(h);
            Some(s)
        });
        let _ = CloseClipboard();
        text
    }
}

pub fn set_text(text: &str) -> bool {
    let Some(owner) = owner() else { return false };
    if !open(owner) {
        return false;
    }
    let utf16 = wide(text);
    unsafe {
        let _ = EmptyClipboard();
        let h = to_global(utf16.len() * 2, |dst| {
            std::ptr::copy_nonoverlapping(utf16.as_ptr() as *const u8, dst.as_mut_ptr(), utf16.len() * 2);
        });
        let ok = match h {
            Some(h) => {
                let set = SetClipboardData(CF_UNICODETEXT, Some(HANDLE(h.0))).is_ok();
                if !set {
                    let _ = GlobalFree(Some(h));
                }
                set
            }
            None => false,
        };
        let _ = CloseClipboard();
        ok
    }
}

/// Makes any promised (delayed) format real. Call before the process exits, so an
/// image copied from LawyerX can still be pasted as PNG after LawyerX has quit.
pub fn flush() {
    let Some(owner) = owner() else { return };
    if PENDING.lock().unwrap().is_none() {
        return;
    }
    unsafe {
        if GetClipboardOwner().map(|o| o == owner).unwrap_or(false) && open(owner) {
            // Only the formats nothing has asked for yet are built.
            render_dib();
            render_png();
            let _ = CloseClipboard();
            *PENDING.lock().unwrap() = None;
        }
    }
}

/// Puts files on the clipboard as a file list (CF_HDROP), the way Explorer's Copy does.
/// Pasting then attaches the file in chat apps and mail, or copies it in Explorer.
pub fn set_files(paths: &[std::path::PathBuf]) -> bool {
    const CF_HDROP: u32 = 15;
    let Some(owner) = owner() else { return false };
    if paths.is_empty() || !open(owner) {
        return false;
    }
    // DROPFILES header, then each path as UTF-16 with a terminator, then one more.
    let mut list: Vec<u16> = Vec::new();
    for p in paths {
        list.extend(p.as_os_str().to_string_lossy().encode_utf16());
        list.push(0);
    }
    list.push(0);
    #[repr(C)]
    struct DropFiles {
        p_files: u32,
        x: i32,
        y: i32,
        non_client: i32,
        wide: i32,
    }
    let header = std::mem::size_of::<DropFiles>();
    unsafe {
        let _ = EmptyClipboard();
        let h = to_global(header + list.len() * 2, |dst| {
            let df = DropFiles { p_files: header as u32, x: 0, y: 0, non_client: 0, wide: 1 };
            std::ptr::copy_nonoverlapping(&df as *const _ as *const u8, dst.as_mut_ptr(), header);
            std::ptr::copy_nonoverlapping(list.as_ptr() as *const u8, dst.as_mut_ptr().add(header), list.len() * 2);
        });
        let ok = match h {
            Some(h) => {
                let set = SetClipboardData(CF_HDROP, Some(HANDLE(h.0))).is_ok();
                if !set {
                    let _ = GlobalFree(Some(h));
                }
                set
            }
            None => false,
        };
        let _ = CloseClipboard();
        ok
    }
}
