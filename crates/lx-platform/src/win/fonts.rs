//! The font file Windows picks for a family and style (as Skia's `SKTypeface.FromFamilyName`
//! does through the system), read with GDI's GetFontData. For text drawn from glyph outlines
//! (ShareX's text image effects). Works on any thread; nothing is shown.

use windows::core::PCWSTR;
use windows::Win32::Graphics::Gdi::*;

const GDI_ERROR: u32 = 0xFFFF_FFFF;

fn tag(t: &[u8; 4]) -> u32 {
    u32::from_le_bytes(*t)
}

fn be32(b: &[u8], i: usize) -> Option<u32> {
    Some(u32::from_be_bytes(b.get(i..i + 4)?.try_into().ok()?))
}

fn be16(b: &[u8], i: usize) -> Option<u16> {
    Some(u16::from_be_bytes(b.get(i..i + 2)?.try_into().ok()?))
}

/// The face of a collection whose `head` table is `head`.
fn face_index(ttc: &[u8], head: &[u8]) -> Option<u32> {
    let count = be32(ttc, 8)?;
    for i in 0..count.min(256) {
        let at = be32(ttc, 12 + 4 * i as usize)? as usize;
        let tables = be16(ttc, at + 4)? as usize;
        for t in 0..tables {
            let rec = at + 12 + 16 * t;
            if ttc.get(rec..rec + 4)? == b"head" {
                let off = be32(ttc, rec + 8)? as usize;
                let len = be32(ttc, rec + 12)? as usize;
                if ttc.get(off..off + len) == Some(head) {
                    return Some(i);
                }
            }
        }
    }
    None
}

/// The font file (its bytes, and the face's index in a collection) GDI matches for `family`.
pub fn font_file(family: &str, bold: bool, italic: bool) -> Option<(Vec<u8>, u32)> {
    let face: Vec<u16> = family.encode_utf16().take(31).chain(std::iter::once(0)).collect();
    unsafe {
        let dc = CreateCompatibleDC(None);
        if dc.is_invalid() {
            return None;
        }
        let font = CreateFontW(-64, 0, 0, 0, if bold { FW_BOLD.0 as i32 } else { FW_NORMAL.0 as i32 }, italic as u32, 0, 0, DEFAULT_CHARSET, OUT_TT_ONLY_PRECIS, CLIP_DEFAULT_PRECIS, ANTIALIASED_QUALITY, DEFAULT_PITCH.0 as u32, PCWSTR(face.as_ptr()));
        let old = SelectObject(dc, HGDIOBJ(font.0));
        let read = |table: u32| -> Option<Vec<u8>> {
            let n = GetFontData(dc, table, 0, None, 0);
            if n == GDI_ERROR || n == 0 {
                return None;
            }
            let mut buf = vec![0u8; n as usize];
            let got = GetFontData(dc, table, 0, Some(buf.as_mut_ptr() as *mut _), n);
            (got == n).then_some(buf)
        };
        // A collection (.ttc) is read whole and the selected face found by its head table.
        let out = match read(tag(b"ttcf")) {
            Some(ttc) => read(tag(b"head")).and_then(|head| face_index(&ttc, &head)).map(|i| (ttc, i)),
            None => read(0).map(|d| (d, 0)),
        };
        SelectObject(dc, old);
        let _ = DeleteObject(HGDIOBJ(font.0));
        let _ = DeleteDC(dc);
        out
    }
}
