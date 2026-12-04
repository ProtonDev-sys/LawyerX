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
/// When `settle` may try again, and how many times it has failed for this image.
static SETTLE_RETRY: Mutex<Option<(std::time::Instant, u32)>> = Mutex::new(None);
static GENERATION: Mutex<u64> = Mutex::new(0);
static OWNER: OnceLock<isize> = OnceLock::new();
static PNG_FORMAT: OnceLock<u32> = OnceLock::new();
/// ClipboardHelpers.CreateDib: the DIB keeps see-through pixels only with ShareX's
/// alternative copy (without its white fill); by default it is opaque, on white.
static DIB_KEEP_ALPHA: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);
/// UseAlternativeClipboardGetImage: read the "PNG" format first (it keeps transparency).
static GET_PNG_FIRST: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

/// Application settings > Clipboard: UseAlternativeClipboardCopyImage,
/// DefaultClipboardCopyImageFillBackground and UseAlternativeClipboardGetImage.
pub fn set_options(alternative_copy: bool, fill_background: bool, alternative_get: bool) {
    use std::sync::atomic::Ordering::Relaxed;
    DIB_KEEP_ALPHA.store(alternative_copy && !fill_background, Relaxed);
    GET_PNG_FIRST.store(alternative_get, Relaxed);
}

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
    // Transparent parts become white in the plain bitmap (ClipboardHelpers.cs:92); the PNG
    // keeps them.
    if let Some(h) = build_dib(&bitmap.on_white()) {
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

pub(crate) fn owner() -> Option<HWND> {
    OWNER.get().filter(|h| **h != 0).map(|h| HWND(*h as *mut _))
}

pub(crate) fn open(owner: HWND) -> bool {
    open_within(owner, std::time::Duration::from_millis(250))
}

fn open_within(owner: HWND, limit: std::time::Duration) -> bool {
    // Another app may hold the clipboard for a moment. Often that app is Windows' clipboard
    // history, waiting for *us* to render a format we promised earlier: its WM_RENDERFORMAT
    // is a message sent to this thread. Sleeping here would keep it waiting on us while we
    // wait on it, so between tries the thread answers incoming sent messages (and only
    // those: PM_QS_SENDMESSAGE dispatches nothing posted).
    let started = std::time::Instant::now();
    loop {
        if unsafe { OpenClipboard(Some(owner)) }.is_ok() {
            return true;
        }
        if started.elapsed() > limit {
            log::warn!("clipboard: still held by another program after {} ms", limit.as_millis());
            return false;
        }
        unsafe {
            let mut msg = MSG::default();
            let _ = PeekMessageW(&mut msg, None, 0, 0, PM_NOREMOVE | PM_QS_SENDMESSAGE);
        }
        std::thread::sleep(std::time::Duration::from_millis(1));
    }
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
            // All-zero alpha is the old DIB convention for "no alpha": nothing to fill then.
            let keep_alpha = DIB_KEEP_ALPHA.load(std::sync::atomic::Ordering::Relaxed) || !src.chunks_exact(4).any(|p| p[3] != 0);
            // Rows flipped bottom-up. It runs on the interface thread right after a
            // capture, so a large image is copied by a few cores at once.
            let flip = |first: usize, out: &mut [u8]| {
                for (k, row) in out.chunks_exact_mut(stride.max(1)).enumerate() {
                    let s = (h - 1 - (first + k)) * stride;
                    row.copy_from_slice(&src[s..s + stride]);
                    if !keep_alpha {
                        // FillBackground(White): over white, opaque.
                        for p in row.chunks_exact_mut(4) {
                            let a = p[3] as u32;
                            if a != 255 {
                                for c in &mut p[..3] {
                                    *c = ((*c as u32 * a + 255 * (255 - a) + 127) / 255) as u8;
                                }
                                p[3] = 255;
                            }
                        }
                    }
                }
            };
            let parts = if stride * h < 4 << 20 { 1 } else { std::thread::available_parallelism().map(|n| n.get()).unwrap_or(4).min(4) };
            let per = h.div_ceil(parts).max(1);
            std::thread::scope(|s| {
                let flip = &flip;
                let mut rest = &mut dst[header..];
                let mut first = 0;
                while first < h {
                    let n = per.min(h - first);
                    let (mine, tail) = rest.split_at_mut(n * stride);
                    rest = tail;
                    if first + n == h {
                        flip(first, mine);
                    } else {
                        s.spawn(move || flip(first, mine));
                    }
                    first += n;
                }
            });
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
        *SETTLE_RETRY.lock().unwrap() = None;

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
    // This runs on every turn of the event loop. If another program holds the clipboard,
    // try again later (backing off, then giving up) rather than stalling the interface.
    let now = std::time::Instant::now();
    if let Some((at, n)) = *SETTLE_RETRY.lock().unwrap() {
        // Waiting out the back-off, or given up on this image (it stays a promise, which a
        // paste can still fulfil).
        if now < at || n >= 8 {
            return;
        }
    }
    unsafe {
        let ours = GetClipboardOwner().map(|o| o == owner).unwrap_or(false);
        if !ours {
            return;
        }
        if !open_within(owner, std::time::Duration::from_millis(15)) {
            let mut retry = SETTLE_RETRY.lock().unwrap();
            let n = retry.map(|(_, n)| n).unwrap_or(0) + 1;
            *retry = Some((now + std::time::Duration::from_millis(50 << n.min(4)), n));
            return;
        }
        // Ownership may have moved while opening; only our own promise is fulfilled.
        if GetClipboardOwner().map(|o| o == owner).unwrap_or(false) {
            render_dib();
        }
        let _ = CloseClipboard();
        *SETTLE_RETRY.lock().unwrap() = None;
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

/// Parses a packed DIB (BITMAPINFOHEADER, optional masks or palette, pixels) into a bitmap.
/// Handles 24- and 32-bit, bottom-up and top-down, BI_RGB and BI_BITFIELDS with the usual
/// BGRA masks. Alpha is kept only if the image says it has some; most apps leave it zero.
pub fn parse_dib(bytes: &[u8]) -> Option<Bitmap> {
    let rd32 = |o: usize| bytes.get(o..o + 4).map(|b| u32::from_le_bytes(b.try_into().unwrap()));
    let rd16 = |o: usize| bytes.get(o..o + 2).map(|b| u16::from_le_bytes(b.try_into().unwrap()));
    let header = rd32(0)? as usize;
    let width = rd32(4)? as i32;
    let height = rd32(8)? as i32;
    let bits = rd16(14)?;
    let compression = rd32(16)?;
    let colors_used = rd32(32).unwrap_or(0) as usize;
    if header < 40 || width <= 0 || height == 0 || width > 32768 || height.unsigned_abs() > 32768 {
        return None;
    }
    let (w, h) = (width as usize, height.unsigned_abs() as usize);
    // BI_BITFIELDS with the 40-byte header puts three masks after it.
    let masks = if compression == 3 && header == 40 { 12 } else { 0 };
    let palette = if bits <= 8 { (if colors_used == 0 { 1 << bits } else { colors_used }) * 4 } else { colors_used * 4 };
    let start = header + masks + palette;
    let (bpp, ok) = match (bits, compression) {
        (32, 0) | (32, 3) => (4, true),
        (24, 0) => (3, true),
        _ => (0, false),
    };
    if !ok {
        return None;
    }
    let stride = (w * bpp).div_ceil(4) * 4;
    let pixels = bytes.get(start..start + stride * h)?;
    let mut out = vec![0u8; w * h * 4];
    let mut any_alpha = false;
    for y in 0..h {
        let src_y = if height > 0 { h - 1 - y } else { y };
        let src = &pixels[src_y * stride..src_y * stride + w * bpp];
        let dst = &mut out[y * w * 4..(y + 1) * w * 4];
        if bpp == 4 {
            dst.copy_from_slice(src);
            any_alpha |= src.chunks_exact(4).any(|p| p[3] != 0);
        } else {
            for (d, s) in dst.chunks_exact_mut(4).zip(src.chunks_exact(3)) {
                d[..3].copy_from_slice(s);
            }
        }
    }
    let mut b = Bitmap::from_bgra(w as u32, h as u32, out)?;
    if !any_alpha {
        b.make_opaque();
    }
    Some(b)
}

/// The clipboard's image, if it holds one (as a DIB, which Windows provides for any
/// bitmap on the clipboard).
pub fn get_image() -> Option<Bitmap> {
    let owner = owner()?;
    if !open(owner) {
        return None;
    }
    unsafe {
        // GetImageAlternative2: the PNG first, when there is one.
        if GET_PNG_FIRST.load(std::sync::atomic::Ordering::Relaxed) {
            let png = GetClipboardData(png_format()).ok().and_then(|h| {
                let h = HGLOBAL(h.0);
                let p = GlobalLock(h) as *const u8;
                if p.is_null() {
                    return None;
                }
                let size = windows::Win32::System::Memory::GlobalSize(h);
                let b = encode::decode_png(std::slice::from_raw_parts(p, size)).ok();
                let _ = GlobalUnlock(h);
                b
            });
            if png.is_some() {
                let _ = CloseClipboard();
                return png;
            }
        }
        let image = GetClipboardData(CF_DIB).ok().and_then(|h| {
            let h = HGLOBAL(h.0);
            let p = GlobalLock(h) as *const u8;
            if p.is_null() {
                return None;
            }
            let size = windows::Win32::System::Memory::GlobalSize(h);
            let b = parse_dib(std::slice::from_raw_parts(p, size));
            let _ = GlobalUnlock(h);
            b
        });
        let _ = CloseClipboard();
        image
    }
}

/// Files copied in Explorer (CF_HDROP), if any.
pub fn get_files() -> Vec<std::path::PathBuf> {
    use windows::Win32::UI::Shell::{DragQueryFileW, HDROP};
    const CF_HDROP: u32 = 15;
    let Some(owner) = owner() else { return Vec::new() };
    if !open(owner) {
        return Vec::new();
    }
    let mut files = Vec::new();
    unsafe {
        if let Ok(h) = GetClipboardData(CF_HDROP) {
            let drop = HDROP(h.0);
            let n = DragQueryFileW(drop, u32::MAX, None);
            for i in 0..n {
                let len = DragQueryFileW(drop, i, None) as usize;
                let mut buf = vec![0u16; len + 1];
                DragQueryFileW(drop, i, Some(&mut buf));
                files.push(std::path::PathBuf::from(String::from_utf16_lossy(&buf[..len])));
            }
        }
        let _ = CloseClipboard();
    }
    files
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

/// Empties the clipboard (ClipboardHelpers.Clear).
pub fn clear() -> bool {
    let Some(owner) = owner() else { return false };
    if !open(owner) {
        return false;
    }
    unsafe {
        let ok = EmptyClipboard().is_ok();
        let _ = CloseClipboard();
        ok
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_dib_is_on_white_unless_the_alternative_copy_keeps_alpha() {
        let mut src = Bitmap::new(2, 1);
        src.set_pixel(0, 0, [0, 0, 0, 128]);
        src.set_pixel(1, 0, [10, 20, 30, 255]);
        let read = |keep: bool| {
            set_options(keep, false, false);
            let h = build_dib(&src).unwrap();
            unsafe {
                let p = GlobalLock(h) as *const u8;
                let v = std::slice::from_raw_parts(p.add(40), 8).to_vec();
                let _ = GlobalUnlock(h);
                let _ = GlobalFree(Some(h));
                v
            }
        };
        assert_eq!(read(false), [127, 127, 127, 255, 10, 20, 30, 255]);
        assert_eq!(read(true), [0, 0, 0, 128, 10, 20, 30, 255]);
        set_options(false, false, false);
    }

    #[test]
    fn dibs_parse_in_every_layout_apps_use() {
        let mut src = Bitmap::new(3, 2);
        for (i, px) in [[1, 2, 3, 0], [4, 5, 6, 0], [7, 8, 9, 0], [10, 11, 12, 0], [13, 14, 15, 0], [16, 17, 18, 0]].iter().enumerate() {
            src.set_pixel(i as u32 % 3, i as u32 / 3, *px);
        }
        // Ours: 32-bit bottom-up BI_RGB.
        let h = build_dib(&src).unwrap();
        let bytes = unsafe {
            let p = GlobalLock(h) as *const u8;
            let v = std::slice::from_raw_parts(p, windows::Win32::System::Memory::GlobalSize(h)).to_vec();
            let _ = GlobalUnlock(h);
            let _ = GlobalFree(Some(h));
            v
        };
        let back = parse_dib(&bytes).unwrap();
        let mut opaque = src.clone();
        opaque.make_opaque();
        assert_eq!(back, opaque, "zero alpha means opaque");
        // 24-bit top-down, rows padded to 4 bytes.
        let mut d24 = vec![0u8; 40];
        d24[0..4].copy_from_slice(&40u32.to_le_bytes());
        d24[4..8].copy_from_slice(&3i32.to_le_bytes());
        d24[8..12].copy_from_slice(&(-2i32).to_le_bytes());
        d24[12..14].copy_from_slice(&1u16.to_le_bytes());
        d24[14..16].copy_from_slice(&24u16.to_le_bytes());
        for y in 0..2u32 {
            for x in 0..3u32 {
                let p = src.pixel(x, y);
                d24.extend_from_slice(&p[..3]);
            }
            d24.extend_from_slice(&[0, 0, 0]); // 9 bytes -> 12
        }
        assert_eq!(parse_dib(&d24).unwrap(), opaque);
        // Garbage is refused, not trusted.
        assert!(parse_dib(&d24[..30]).is_none());
        assert!(parse_dib(&[0u8; 8]).is_none());
    }
}