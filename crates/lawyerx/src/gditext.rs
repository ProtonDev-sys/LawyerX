//! Text drawn into a bitmap with Windows GDI, for images ShareX makes with Skia text (the video
//! thumbnailer's contact sheet: Arial 12 info line, Arial 10 bold timestamps). Works on any
//! thread; nothing is shown on screen.

use lx_core::Bitmap;
use windows::core::PCWSTR;
use windows::Win32::Foundation::SIZE;
use windows::Win32::Graphics::Gdi::*;

fn wide(s: &str) -> Vec<u16> {
    s.encode_utf16().chain(std::iter::once(0)).collect()
}

struct Dc {
    dc: HDC,
    font: HFONT,
    old: HGDIOBJ,
}

impl Dc {
    fn new(face: &str, px: i32, bold: bool) -> Option<Dc> {
        unsafe {
            let dc = CreateCompatibleDC(None);
            if dc.is_invalid() {
                return None;
            }
            let face = wide(face);
            let font = CreateFontW(-px, 0, 0, 0, if bold { FW_BOLD.0 as i32 } else { FW_NORMAL.0 as i32 }, 0, 0, 0, DEFAULT_CHARSET, OUT_TT_PRECIS, CLIP_DEFAULT_PRECIS, ANTIALIASED_QUALITY, (DEFAULT_PITCH.0 | FF_SWISS.0) as u32, PCWSTR(face.as_ptr()));
            let old = SelectObject(dc, HGDIOBJ(font.0));
            Some(Dc { dc, font, old })
        }
    }
}

impl Drop for Dc {
    fn drop(&mut self) {
        unsafe {
            SelectObject(self.dc, self.old);
            let _ = DeleteObject(HGDIOBJ(self.font.0));
            let _ = DeleteDC(self.dc);
        }
    }
}

/// The size of one line of text in `face` at `px` pixels per em.
pub fn measure(text: &str, face: &str, px: i32, bold: bool) -> (i32, i32) {
    let Some(dc) = Dc::new(face, px, bold) else { return (0, px) };
    let w: Vec<u16> = text.encode_utf16().collect();
    let mut size = SIZE::default();
    unsafe {
        let _ = GetTextExtentPoint32W(dc.dc, &w, &mut size);
    }
    (size.cx, size.cy)
}

/// Draws one line of text with its top-left at (x, y) in `rgb`, onto an opaque bitmap. Only the
/// pixels under the text are copied through GDI.
#[allow(clippy::too_many_arguments)]
pub fn draw(bmp: &mut Bitmap, x: i32, y: i32, text: &str, face: &str, px: i32, bold: bool, rgb: [u8; 3]) {
    let Some(dc) = Dc::new(face, px, bold) else { return };
    let t: Vec<u16> = text.encode_utf16().collect();
    let mut size = SIZE::default();
    unsafe {
        let _ = GetTextExtentPoint32W(dc.dc, &t, &mut size);
    }
    // The text's box, with room for overhangs (italic and bold glyphs), inside the bitmap.
    let pad = px / 2 + 2;
    let x0 = (x - pad).max(0);
    let y0 = (y - pad).max(0);
    let x1 = (x + size.cx + pad).min(bmp.width() as i32);
    let y1 = (y + size.cy + pad).min(bmp.height() as i32);
    if x1 <= x0 || y1 <= y0 {
        return;
    }
    let (w, h) = ((x1 - x0) as usize, (y1 - y0) as usize);
    unsafe {
        let info = BITMAPINFO {
            bmiHeader: BITMAPINFOHEADER { biSize: std::mem::size_of::<BITMAPINFOHEADER>() as u32, biWidth: w as i32, biHeight: -(h as i32), biPlanes: 1, biBitCount: 32, biCompression: BI_RGB.0, ..Default::default() },
            ..Default::default()
        };
        let mut bits = std::ptr::null_mut();
        let Ok(dib) = CreateDIBSection(Some(dc.dc), &info, DIB_RGB_COLORS, &mut bits, None, 0) else { return };
        if bits.is_null() {
            let _ = DeleteObject(HGDIOBJ(dib.0));
            return;
        }
        let pixels = std::slice::from_raw_parts_mut(bits as *mut u8, w * h * 4);
        let stride = bmp.stride();
        let row_bytes = w * 4;
        for row in 0..h {
            let at = (y0 as usize + row) * stride + x0 as usize * 4;
            pixels[row * row_bytes..(row + 1) * row_bytes].copy_from_slice(&bmp.bgra()[at..at + row_bytes]);
        }
        let old_bmp = SelectObject(dc.dc, HGDIOBJ(dib.0));
        SetBkMode(dc.dc, TRANSPARENT);
        SetTextColor(dc.dc, windows::Win32::Foundation::COLORREF(rgb[0] as u32 | (rgb[1] as u32) << 8 | (rgb[2] as u32) << 16));
        let _ = TextOutW(dc.dc, x - x0, y - y0, &t);
        let _ = GdiFlush();
        for row in 0..h {
            let at = (y0 as usize + row) * stride + x0 as usize * 4;
            let dst = &mut bmp.bgra_mut()[at..at + row_bytes];
            dst.copy_from_slice(&pixels[row * row_bytes..(row + 1) * row_bytes]);
            // GDI leaves the alpha byte zero where it drew; the sheet is opaque.
            for a in dst.iter_mut().skip(3).step_by(4) {
                *a = 255;
            }
        }
        SelectObject(dc.dc, old_bmp);
        let _ = DeleteObject(HGDIOBJ(dib.0));
    }
}

#[cfg(test)]
mod tests {
    #[test]
    fn draws_dark_text_on_white() {
        let mut b = lx_core::Bitmap::filled(80, 20, [0xF5, 0xF5, 0xF5, 0xFF]);
        super::draw(&mut b, 2, 2, "Hello", "Arial", 12, false, [0, 0, 0]);
        let dark = b.bgra().chunks(4).filter(|p| p[0] < 0x80).count();
        assert!(dark > 10, "no text drawn");
        assert!(b.bgra().chunks(4).all(|p| p[3] == 255));
        // Text near an edge is clipped, not a crash.
        super::draw(&mut b, 70, 15, "Edge", "Arial", 16, true, [255, 255, 255]);
        let (w, h) = super::measure("Hello", "Arial", 12, false);
        assert!(w > 20 && (12..=16).contains(&h), "{w}x{h}");
    }
}
