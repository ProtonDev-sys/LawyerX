//! A plain coloured window put just behind another one (Screenshot_Transparent's
//! "Transparent capture background"): capturing a window over white and then over black
//! shows which of its pixels are see-through (rounded corners, shadow, acrylic).

use lx_core::Rect;
use windows::core::w;
use windows::Win32::Foundation::{COLORREF, HWND, LPARAM, LRESULT, RECT, WPARAM};
use windows::Win32::Graphics::Dwm::DwmFlush;
use windows::Win32::Graphics::Gdi::{CreateSolidBrush, DeleteObject, FillRect, RedrawWindow, HDC, RDW_ERASE, RDW_INVALIDATE, RDW_UPDATENOW};
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::UI::WindowsAndMessaging::*;

unsafe extern "system" fn wndproc(hwnd: HWND, msg: u32, wparam: WPARAM, lparam: LPARAM) -> LRESULT {
    match msg {
        WM_ERASEBKGND => {
            let rgb = GetWindowLongPtrW(hwnd, GWLP_USERDATA) as u32;
            let mut r = RECT::default();
            let _ = GetClientRect(hwnd, &mut r);
            let brush = CreateSolidBrush(COLORREF(rgb));
            FillRect(HDC(wparam.0 as *mut _), &r, brush);
            let _ = DeleteObject(brush.into());
            LRESULT(1)
        }
        WM_NCHITTEST => LRESULT(-1),
        WM_MOUSEACTIVATE => LRESULT(3),
        _ => DefWindowProcW(hwnd, msg, wparam, lparam),
    }
}

pub struct Backdrop {
    hwnd: HWND,
}

impl Backdrop {
    /// A window over `rect`, just behind `behind`, not yet coloured.
    pub fn new(rect: Rect, behind: isize) -> Option<Backdrop> {
        unsafe {
            let instance = GetModuleHandleW(None).ok()?;
            let class = WNDCLASSW { lpfnWndProc: Some(wndproc), hInstance: instance.into(), lpszClassName: w!("LawyerXTransparentBackdrop"), ..Default::default() };
            RegisterClassW(&class);
            let ex = WS_EX_LAYERED | WS_EX_TOOLWINDOW | WS_EX_NOACTIVATE;
            let hwnd = CreateWindowExW(ex, w!("LawyerXTransparentBackdrop"), w!("LawyerX - Transparent capture background"), WS_POPUP, rect.x, rect.y, rect.w, rect.h, None, None, Some(instance.into()), None).ok()?;
            let _ = SetLayeredWindowAttributes(hwnd, COLORREF(0), 255, LWA_ALPHA);
            let b = Backdrop { hwnd };
            b.set_color([255, 255, 255]);
            let _ = ShowWindow(hwnd, SW_SHOWNOACTIVATE);
            // Directly behind the window being captured.
            if SetWindowPos(hwnd, Some(HWND(behind as *mut _)), 0, 0, 0, 0, SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE).is_err() {
                return None;
            }
            Some(b)
        }
    }

    /// Paints it in a colour, and waits for the screen to show it (FlushCaptureBackground).
    pub fn set_color(&self, rgb: [u8; 3]) {
        let colorref = rgb[0] as u32 | (rgb[1] as u32) << 8 | (rgb[2] as u32) << 16;
        unsafe {
            SetWindowLongPtrW(self.hwnd, GWLP_USERDATA, colorref as isize);
            let _ = RedrawWindow(Some(self.hwnd), None, None, RDW_ERASE | RDW_INVALIDATE | RDW_UPDATENOW);
            let _ = DwmFlush();
        }
        std::thread::sleep(std::time::Duration::from_millis(10));
    }
}

impl Drop for Backdrop {
    fn drop(&mut self) {
        unsafe {
            let _ = DestroyWindow(self.hwnd);
        }
    }
}

/// Screenshot.CreateTransparentImage: the window's own colours and alpha from its pixels over
/// white and over black (BGRA, same size).
pub fn transparent_from(white: &[u8], black: &[u8]) -> Vec<u8> {
    let mut out = vec![0u8; white.len()];
    for ((o, w), b) in out.chunks_exact_mut(4).zip(white.chunks_exact(4)).zip(black.chunks_exact(4)) {
        // From the red channel, as ShareX.
        let alpha = (b[2] as f64 - w[2] as f64 + 255.0) / 255.0;
        if alpha >= 1.0 {
            o.copy_from_slice(&[w[0], w[1], w[2], 255]);
        } else if alpha > 0.0 {
            o.copy_from_slice(&[(b[0] as f64 / alpha).min(255.0) as u8, (b[1] as f64 / alpha).min(255.0) as u8, (b[2] as f64 / alpha).min(255.0) as u8, (255.0 * alpha) as u8]);
        }
    }
    out
}

/// Screenshot.TrimShadow: without the shadow, the faint pixels left in the corners go
/// (Windows 11's thresholds).
pub fn trim_shadow(bgra: &mut [u8], w: usize, h: usize) {
    let corner = 10.min(w).min(h);
    let mut clear_run = |y: usize, xs: &mut dyn Iterator<Item = usize>, limit: u8| {
        for x in xs {
            let i = (y * w + x) * 4;
            if bgra[i + 3] < limit {
                bgra[i..i + 4].fill(0);
            } else {
                break;
            }
        }
    };
    for i in 0..corner {
        clear_run(i, &mut (0..corner), 75);
        clear_run(i, &mut (w - corner..w).rev(), 75);
        let y = h - i - 1;
        clear_run(y, &mut (0..corner), 123);
        clear_run(y, &mut (w - corner..w).rev(), 123);
    }
}

#[cfg(test)]
mod tests {
    #[test]
    fn alpha_comes_from_the_difference_over_white_and_black() {
        // Opaque blue; a half see-through grey; fully see-through.
        let white = [200, 0, 0, 255, 191, 191, 191, 255, 255, 255, 255, 255];
        let black = [200, 0, 0, 255, 64, 64, 64, 255, 0, 0, 0, 255];
        let t = super::transparent_from(&white, &black);
        assert_eq!(&t[0..4], &[200, 0, 0, 255]);
        assert_eq!(t[7], 128);
        assert!((t[4] as i32 - 128).abs() <= 1, "{}", t[4]);
        assert_eq!(&t[8..12], &[0, 0, 0, 0]);
    }
}
