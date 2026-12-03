//! Printing an image page, as ShareX's PrintHelper does on Windows (ShareX.HelpersLib/Printer):
//! the Windows print dialog (PrintDlgEx) or the default printer (or a named one), then one page
//! drawn from a bitmap the caller renders for the page's size.
//!
//! Sizes are in hundredths of an inch, as .NET's PageSettings.Bounds are.

use lx_core::Bitmap;
use windows::core::{HSTRING, PCWSTR, PWSTR};
use windows::Win32::Foundation::{GlobalFree, HWND};
use windows::Win32::Graphics::Gdi::{CreateDCW, DeleteDC, GetDeviceCaps, SetStretchBltMode, StretchDIBits, BITMAPINFO, BITMAPINFOHEADER, BI_RGB, DIB_RGB_COLORS, HALFTONE, HDC, LOGPIXELSX, LOGPIXELSY, PHYSICALHEIGHT, PHYSICALOFFSETX, PHYSICALOFFSETY, PHYSICALWIDTH, SRCCOPY};
use windows::Win32::Graphics::Printing::GetDefaultPrinterW;
use windows::Win32::Storage::Xps::{AbortDoc, EndDoc, EndPage, StartDocW, StartPage, DOCINFOW};
use windows::Win32::UI::Controls::Dialogs::{PrintDlgExW, PD_NOCURRENTPAGE, PD_NOPAGENUMS, PD_NOSELECTION, PD_RESULT_PRINT, PD_RETURNDC, PD_USEDEVMODECOPIESANDCOLLATE, PRINTDLGEXW, START_PAGE_GENERAL};

/// A printer ready for a page: its device context.
pub struct Printer {
    dc: HDC,
}

// The device context is used by one thread at a time: made on one, printed on another.
unsafe impl Send for Printer {}

impl Drop for Printer {
    fn drop(&mut self) {
        // SAFETY: the DC was made by CreateDC or PrintDlgEx and is deleted once.
        unsafe {
            let _ = DeleteDC(self.dc);
        }
    }
}

/// The default printer's name.
pub fn default_printer() -> Option<String> {
    let mut len = 0u32;
    // SAFETY: the first call asks for the length, the second fills a buffer of that length.
    unsafe {
        let _ = GetDefaultPrinterW(None, &mut len);
        if len == 0 {
            return None;
        }
        let mut buf = vec![0u16; len as usize];
        if !GetDefaultPrinterW(Some(PWSTR(buf.as_mut_ptr())), &mut len).as_bool() {
            return None;
        }
        Some(String::from_utf16_lossy(&buf[..len.saturating_sub(1) as usize]))
    }
}

fn open(name: &str) -> Option<Printer> {
    let name = HSTRING::from(name);
    // SAFETY: plain GDI call; a null DC means the printer does not exist.
    let dc = unsafe { CreateDCW(&HSTRING::from("WINSPOOL"), &name, PCWSTR::null(), None) };
    (!dc.is_invalid()).then_some(Printer { dc })
}

/// The printer to print on (PrintHelper.Print, TryDefaultPrinterOverride): with `dialog`, the one
/// chosen in the Windows print dialog (`Ok(None)` if cancelled); else `name` if it exists,
/// else the default printer. The flag says `name` was set but not found.
pub fn choose(owner: isize, dialog: bool, name: &str) -> Result<(Option<Printer>, bool), String> {
    if dialog {
        let mut pd = PRINTDLGEXW {
            lStructSize: std::mem::size_of::<PRINTDLGEXW>() as u32,
            hwndOwner: HWND(owner as *mut _),
            Flags: PD_RETURNDC | PD_NOSELECTION | PD_NOPAGENUMS | PD_USEDEVMODECOPIESANDCOLLATE | PD_NOCURRENTPAGE,
            nMinPage: 1,
            nMaxPage: 9999,
            nCopies: 1,
            nStartPage: START_PAGE_GENERAL,
            ..Default::default()
        };
        // SAFETY: pd is a valid PRINTDLGEXW; the handles it returns are freed below.
        let result = unsafe { PrintDlgExW(&mut pd) };
        unsafe {
            if !pd.hDevMode.is_invalid() {
                let _ = GlobalFree(Some(pd.hDevMode));
            }
            if !pd.hDevNames.is_invalid() {
                let _ = GlobalFree(Some(pd.hDevNames));
            }
        }
        result.map_err(|e| e.message())?;
        let printer = (!pd.hDC.is_invalid()).then_some(Printer { dc: pd.hDC });
        return Ok((printer.filter(|_| pd.dwResultAction == PD_RESULT_PRINT), false));
    }
    let wanted = name.trim();
    if !wanted.is_empty() {
        if let Some(p) = open(wanted) {
            return Ok((Some(p), false));
        }
    }
    let p = default_printer().and_then(|d| open(&d)).ok_or("There is no default printer.")?;
    Ok((Some(p), !wanted.is_empty()))
}

/// The default printer's page in hundredths of an inch (PageSettings.Bounds).
pub fn default_page() -> Option<(u32, u32)> {
    default_printer().and_then(|d| open(&d)).map(|p| p.page())
}

impl Printer {
    fn caps(&self) -> [i32; 6] {
        // SAFETY: plain queries on a valid DC.
        [PHYSICALWIDTH, PHYSICALHEIGHT, PHYSICALOFFSETX, PHYSICALOFFSETY, LOGPIXELSX, LOGPIXELSY].map(|c| unsafe { GetDeviceCaps(Some(self.dc), c) })
    }

    /// The whole sheet in hundredths of an inch.
    pub fn page(&self) -> (u32, u32) {
        let [w, h, _, _, dx, dy] = self.caps();
        ((w.max(0) as i64 * 100 / dx.max(1) as i64) as u32, (h.max(0) as i64 * 100 / dy.max(1) as i64) as u32)
    }

    /// Prints one page: `render` draws the sheet (given its size in hundredths of an inch) and
    /// the bitmap is stretched over the whole sheet.
    pub fn print(self, document: &str, render: impl FnOnce((u32, u32)) -> Bitmap) -> Result<(), String> {
        let [w, h, ox, oy, _, _] = self.caps();
        let page = render(self.page());
        let name = HSTRING::from(document);
        let info = DOCINFOW { cbSize: std::mem::size_of::<DOCINFOW>() as i32, lpszDocName: PCWSTR(name.as_ptr()), ..Default::default() };
        let bmi = BITMAPINFO {
            bmiHeader: BITMAPINFOHEADER {
                biSize: std::mem::size_of::<BITMAPINFOHEADER>() as u32,
                biWidth: page.width() as i32,
                // Top-down rows.
                biHeight: -(page.height() as i32),
                biPlanes: 1,
                biBitCount: 32,
                biCompression: BI_RGB.0,
                ..Default::default()
            },
            ..Default::default()
        };
        // SAFETY: the DC is valid; the bitmap's rows are tightly packed BGRA as the header says.
        unsafe {
            if StartDocW(self.dc, &info) <= 0 {
                return Err("The printer did not start the document.".into());
            }
            if StartPage(self.dc) <= 0 {
                AbortDoc(self.dc);
                return Err("The printer did not start the page.".into());
            }
            SetStretchBltMode(self.dc, HALFTONE);
            // The device's origin is the printable area's corner: move the sheet back by it.
            let drawn = StretchDIBits(self.dc, -ox, -oy, w, h, 0, 0, page.width() as i32, page.height() as i32, Some(page.bgra().as_ptr() as *const _), &bmi, DIB_RGB_COLORS, SRCCOPY);
            if drawn == 0 {
                // No blank sheet.
                AbortDoc(self.dc);
                return Err("The page could not be drawn for the printer.".into());
            }
            EndPage(self.dc);
            EndDoc(self.dc);
        }
        Ok(())
    }
}
