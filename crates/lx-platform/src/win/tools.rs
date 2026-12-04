//! Windows services for ShareX's utility tools (Hash checker, Clipboard viewer, Inspect window,
//! Borderless window, ...): hashing through CNG, file pickers that start in a folder.

use lx_core::hash::{Crc32, Digest, HashKind};
use windows::core::{HSTRING, PCWSTR};
use windows::Win32::Foundation::HWND;
use windows::Win32::Security::Cryptography::{
    BCryptCreateHash, BCryptDestroyHash, BCryptFinishHash, BCryptHashData, BCRYPT_ALG_HANDLE, BCRYPT_HASH_HANDLE, BCRYPT_MD5_ALG_HANDLE, BCRYPT_SHA1_ALG_HANDLE, BCRYPT_SHA256_ALG_HANDLE,
    BCRYPT_SHA384_ALG_HANDLE, BCRYPT_SHA512_ALG_HANDLE,
};

/// A CNG hash (the same provider .NET's MD5.Create and SHA*.Create use).
struct Cng {
    handle: BCRYPT_HASH_HANDLE,
    len: usize,
    /// A call failed: the hash would be wrong, so none is given.
    failed: bool,
}

// The handle is only used by the thread that owns the digest.
unsafe impl Send for Cng {}

impl Digest for Cng {
    fn update(&mut self, data: &[u8]) {
        // CNG takes at most u32::MAX bytes at once.
        for part in data.chunks(1 << 30) {
            self.failed |= unsafe { BCryptHashData(self.handle, part, 0) }.is_err();
        }
    }

    fn finish(self: Box<Self>) -> Vec<u8> {
        let mut out = vec![0u8; self.len];
        if self.failed || unsafe { BCryptFinishHash(self.handle, &mut out, 0) }.is_err() {
            return Vec::new();
        }
        out
    }
}

impl Drop for Cng {
    fn drop(&mut self) {
        unsafe {
            let _ = BCryptDestroyHash(self.handle);
        }
    }
}

/// A new running hash of this kind, or `None` if Windows could not make one.
pub fn digest(kind: HashKind) -> Option<Box<dyn Digest>> {
    let alg: BCRYPT_ALG_HANDLE = match kind {
        HashKind::Crc32 => return Some(Box::new(Crc32::default())),
        HashKind::Md5 => BCRYPT_MD5_ALG_HANDLE,
        HashKind::Sha1 => BCRYPT_SHA1_ALG_HANDLE,
        HashKind::Sha256 => BCRYPT_SHA256_ALG_HANDLE,
        HashKind::Sha384 => BCRYPT_SHA384_ALG_HANDLE,
        HashKind::Sha512 => BCRYPT_SHA512_ALG_HANDLE,
    };
    let mut handle = BCRYPT_HASH_HANDLE::default();
    let status = unsafe { BCryptCreateHash(alg, &mut handle, None, None, 0) };
    status.is_ok().then(|| Box::new(Cng { handle, len: kind.bytes(), failed: false }) as Box<dyn Digest>)
}

/// The system "open file" dialog with several filters, starting in `start` when it is a
/// folder. Blocks until a file is picked or the dialog is cancelled.
pub fn pick_file_in(owner: isize, title: &str, filters: &[(&str, &str)], start: Option<&std::path::Path>) -> Option<std::path::PathBuf> {
    use windows::Win32::System::Com::{CoCreateInstance, CoTaskMemFree, CLSCTX_INPROC_SERVER};
    use windows::Win32::UI::Shell::Common::COMDLG_FILTERSPEC;
    use windows::Win32::UI::Shell::{FileOpenDialog, IFileOpenDialog, IShellItem, SHCreateItemFromParsingName, SIGDN_FILESYSPATH};
    let wide: Vec<(Vec<u16>, Vec<u16>)> = filters.iter().map(|(n, p)| (super::wide(n), super::wide(p))).collect();
    let specs: Vec<COMDLG_FILTERSPEC> = wide.iter().map(|(n, p)| COMDLG_FILTERSPEC { pszName: PCWSTR(n.as_ptr()), pszSpec: PCWSTR(p.as_ptr()) }).collect();
    let title = super::wide(title);
    unsafe {
        let dialog: IFileOpenDialog = CoCreateInstance(&FileOpenDialog, None, CLSCTX_INPROC_SERVER).ok()?;
        let _ = dialog.SetTitle(PCWSTR(title.as_ptr()));
        if !specs.is_empty() {
            let _ = dialog.SetFileTypes(&specs);
        }
        if let Some(d) = start.filter(|d| d.is_dir()) {
            if let Ok(item) = SHCreateItemFromParsingName::<_, _, IShellItem>(&HSTRING::from(d.as_os_str()), None) {
                let _ = dialog.SetFolder(&item);
            }
        }
        dialog.Show((owner != 0).then_some(HWND(owner as *mut _))).ok()?;
        let item = dialog.GetResult().ok()?;
        let raw = item.GetDisplayName(SIGDN_FILESYSPATH).ok()?;
        let path = raw.to_string().ok().map(std::path::PathBuf::from);
        CoTaskMemFree(Some(raw.0 as *const _));
        path
    }
}

/// The pointer in client pixels of the top-level window under it (where a file was dropped:
/// Windows sends no pointer moves while a file is dragged over a window).
pub fn cursor_in_window_under() -> Option<(i32, i32)> {
    use windows::Win32::Foundation::POINT;
    use windows::Win32::Graphics::Gdi::ScreenToClient;
    use windows::Win32::UI::WindowsAndMessaging::{GetAncestor, GetCursorPos, WindowFromPoint, GA_ROOT};
    unsafe {
        let mut p = POINT::default();
        GetCursorPos(&mut p).ok()?;
        let top = GetAncestor(WindowFromPoint(p), GA_ROOT);
        if top.0.is_null() {
            return None;
        }
        ScreenToClient(top, &mut p).ok().ok()?;
        Some((p.x, p.y))
    }
}

/// One format on the clipboard, read for the Clipboard viewer.
#[derive(Clone, Debug)]
pub enum ClipValue {
    Text(String),
    Files(Vec<String>),
    Image(lx_core::Bitmap),
    /// Raw bytes (cut to `CLIP_BYTES`), shown as hex.
    Bytes(Vec<u8>),
    /// A handle that is not memory (a GDI bitmap, a metafile, a palette).
    Empty,
}

/// The most bytes of one format the Clipboard viewer reads.
pub const CLIP_BYTES: usize = 256 * 1024;

/// The name ShareX's viewer gives a standard clipboard format (Avalonia's names for the ones it
/// knows, ClipboardDataFormats for the rest).
pub fn clip_format_name(id: u32) -> String {
    match id {
        1 => "CF_TEXT".into(),
        2 => "Bitmap".into(),
        3 => "CF_METAFILEPICT".into(),
        4 => "CF_SYLK".into(),
        5 => "CF_DIF".into(),
        6 => "CF_TIFF".into(),
        7 => "CF_OEMTEXT".into(),
        8 => "DeviceIndependentBitmap".into(),
        9 => "CF_PALETTE".into(),
        10 => "CF_PENDATA".into(),
        11 => "CF_RIFF".into(),
        12 => "CF_WAVE".into(),
        13 => "UnicodeText".into(),
        14 => "CF_ENHMETAFILE".into(),
        15 => "FileDrop".into(),
        16 => "CF_LOCALE".into(),
        17 => "Format17".into(),
        n => format!("Format{n}"),
    }
}

/// Everything on the clipboard, format by format, in the order the clipboard lists them. Only
/// reads: nothing on the clipboard changes.
pub fn clipboard_snapshot() -> Result<Vec<(String, ClipValue)>, String> {
    use windows::Win32::Foundation::HGLOBAL;
    use windows::Win32::System::DataExchange::{CloseClipboard, EnumClipboardFormats, GetClipboardData, GetClipboardFormatNameW};
    use windows::Win32::System::Memory::{GlobalLock, GlobalSize, GlobalUnlock};
    let owner = super::clipboard::owner().ok_or("the clipboard is not ready")?;
    if !super::clipboard::open(owner) {
        return Err("another program is using the clipboard".into());
    }
    let mut ids = Vec::new();
    let mut id = 0;
    loop {
        id = unsafe { EnumClipboardFormats(id) };
        if id == 0 {
            break;
        }
        ids.push(id);
    }
    let bytes_of = |id: u32, limit: usize| -> Option<Vec<u8>> {
        unsafe {
            let h = GetClipboardData(id).ok()?;
            let h = HGLOBAL(h.0);
            let p = GlobalLock(h) as *const u8;
            if p.is_null() {
                return None;
            }
            let size = GlobalSize(h).min(limit);
            let v = std::slice::from_raw_parts(p, size).to_vec();
            let _ = GlobalUnlock(h);
            Some(v)
        }
    };
    let mut out = Vec::new();
    for id in ids {
        let name = if id >= 0xC000 {
            let mut buf = [0u16; 256];
            let n = unsafe { GetClipboardFormatNameW(id, &mut buf) } as usize;
            if n == 0 { clip_format_name(id) } else { String::from_utf16_lossy(&buf[..n]) }
        } else {
            clip_format_name(id)
        };
        let value = match id {
            13 => bytes_of(id, usize::MAX).map(|b| {
                let units: Vec<u16> = b.chunks_exact(2).map(|c| u16::from_le_bytes([c[0], c[1]])).collect();
                let end = units.iter().position(|&u| u == 0).unwrap_or(units.len());
                ClipValue::Text(String::from_utf16_lossy(&units[..end]))
            }),
            15 => Some(ClipValue::Files(drop_files())),
            8 | 17 => bytes_of(id, usize::MAX).map(|b| match super::clipboard::parse_dib(&b) {
                Some(img) => ClipValue::Image(img),
                None => ClipValue::Bytes(b.into_iter().take(CLIP_BYTES).collect()),
            }),
            // A GDI bitmap: the same picture Windows also offers as a DIB.
            2 => bytes_of(8, usize::MAX).and_then(|b| super::clipboard::parse_dib(&b)).map(ClipValue::Image).or(Some(ClipValue::Empty)),
            3 | 9 | 14 | 0x80..=0x8F | 0x200..=0x2FF | 0x300..=0x3FF => Some(ClipValue::Empty),
            _ if name.eq_ignore_ascii_case("PNG") || name.eq_ignore_ascii_case("image/png") => bytes_of(id, usize::MAX).map(|b| match lx_core::encode::decode_png(&b) {
                Ok(img) => ClipValue::Image(img),
                Err(_) => ClipValue::Bytes(b.into_iter().take(CLIP_BYTES).collect()),
            }),
            _ => bytes_of(id, CLIP_BYTES).map(ClipValue::Bytes),
        };
        out.push((name, value.unwrap_or(ClipValue::Empty)));
    }
    unsafe {
        let _ = CloseClipboard();
    }
    Ok(out)
}

/// The files of the open clipboard's CF_HDROP.
fn drop_files() -> Vec<String> {
    use windows::Win32::System::DataExchange::GetClipboardData;
    use windows::Win32::UI::Shell::{DragQueryFileW, HDROP};
    let mut files = Vec::new();
    unsafe {
        if let Ok(h) = GetClipboardData(15) {
            let drop = HDROP(h.0);
            for i in 0..DragQueryFileW(drop, u32::MAX, None) {
                let len = DragQueryFileW(drop, i, None) as usize;
                let mut buf = vec![0u16; len + 1];
                DragQueryFileW(drop, i, Some(&mut buf));
                files.push(String::from_utf16_lossy(&buf[..len]));
            }
        }
    }
    files
}

/// The user's culture order of two names (what .NET's String.CompareTo gives): Windows'
/// linguistic comparison for the user's locale.
pub fn culture_order(a: &str, b: &str) -> std::cmp::Ordering {
    use windows::Win32::Globalization::{CompareStringEx, COMPARE_STRING_FLAGS, CSTR_EQUAL, CSTR_GREATER_THAN, CSTR_LESS_THAN};
    let (wa, wb): (Vec<u16>, Vec<u16>) = (a.encode_utf16().collect(), b.encode_utf16().collect());
    let r = unsafe { CompareStringEx(PCWSTR::null(), COMPARE_STRING_FLAGS(0), &wa, &wb, None, None, None) };
    match r {
        CSTR_LESS_THAN => std::cmp::Ordering::Less,
        CSTR_GREATER_THAN => std::cmp::Ordering::Greater,
        CSTR_EQUAL => std::cmp::Ordering::Equal,
        _ => a.cmp(b),
    }
}

/// One ICMP echo (ping) of an IPv4 address: the round trip in milliseconds, or why it failed
/// ("timed out" or the IP status code). Blocks up to `timeout_ms`.
pub fn ping(ip: [u8; 4], timeout_ms: u32) -> Result<f64, String> {
    use windows::Win32::NetworkManagement::IpHelper::{IcmpCloseHandle, IcmpCreateFile, IcmpSendEcho, ICMP_ECHO_REPLY};
    const IP_REQ_TIMED_OUT: u32 = 11010;
    let started = std::time::Instant::now();
    let data = *b"LawyerX ping 32 bytes of payload";
    let mut reply = vec![0u8; std::mem::size_of::<ICMP_ECHO_REPLY>() + data.len() + 8 + 64];
    unsafe {
        let h = IcmpCreateFile().map_err(|e| e.to_string())?;
        let n = IcmpSendEcho(h, u32::from_le_bytes(ip), data.as_ptr() as *const _, data.len() as u16, None, reply.as_mut_ptr() as *mut _, reply.len() as u32, timeout_ms);
        let err = windows::Win32::Foundation::GetLastError();
        let _ = IcmpCloseHandle(h);
        if n == 0 {
            return Err(if err.0 == IP_REQ_TIMED_OUT { "timed out".into() } else { format!("{}", err.0) });
        }
        let r = std::ptr::read_unaligned(reply.as_ptr() as *const ICMP_ECHO_REPLY);
        match r.Status {
            0 => Ok(if r.RoundTripTime > 0 { r.RoundTripTime as f64 } else { started.elapsed().as_secs_f64() * 1000.0 }),
            IP_REQ_TIMED_OUT => Err("timed out".into()),
            s => Err(format!("{s}")),
        }
    }
}

/// Empties the clipboard (the Clipboard viewer's Clear).
pub fn clear_clipboard() {
    use windows::Win32::System::DataExchange::{CloseClipboard, EmptyClipboard};
    let Some(owner) = super::clipboard::owner() else { return };
    if super::clipboard::open(owner) {
        unsafe {
            let _ = EmptyClipboard();
            let _ = CloseClipboard();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use lx_core::hash::hex_upper;

    fn of(kind: HashKind, data: &[u8]) -> String {
        let mut d = digest(kind).unwrap();
        d.update(data);
        hex_upper(&d.finish())
    }

    #[test]
    fn known_vectors() {
        assert_eq!(of(HashKind::Crc32, b"123456789"), "CBF43926");
        assert_eq!(of(HashKind::Md5, b"abc"), "900150983CD24FB0D6963F7D28E17F72");
        assert_eq!(of(HashKind::Sha1, b"abc"), "A9993E364706816ABA3E25717850C26C9CD0D89D");
        assert_eq!(of(HashKind::Sha256, b"abc"), "BA7816BF8F01CFEA414140DE5DAE2223B00361A396177A9CB410FF61F20015AD");
        assert_eq!(of(HashKind::Sha384, b""), "38B060A751AC96384CD9327EB1B1E36A21FDB71114BE07434C0CC7BF63F6E1DA274EDEBFE76F65FBD51AD2F14898B95B");
        assert_eq!(&of(HashKind::Sha512, b"abc")[..32], "DDAF35A193617ABACC417349AE204131");
    }

    #[test]
    fn names_sort_in_the_culture_order() {
        use std::cmp::Ordering::*;
        assert_eq!(culture_order("_a", "1a"), Less);
        assert_eq!(culture_order("\u{e9}cole", "zebra"), Less);
        assert_eq!(culture_order("a", "B"), Less);
        assert_eq!(culture_order("b", "A"), Greater);
    }

    #[test]
    fn clipboard_format_names() {
        assert_eq!(clip_format_name(13), "UnicodeText");
        assert_eq!(clip_format_name(8), "DeviceIndependentBitmap");
        assert_eq!(clip_format_name(17), "Format17");
        assert_eq!(clip_format_name(15), "FileDrop");
    }

    #[test]
    fn hashes_in_parts_like_in_one() {
        let mut d = digest(HashKind::Sha256).unwrap();
        d.update(b"a");
        d.update(b"bc");
        assert_eq!(hex_upper(&d.finish()), of(HashKind::Sha256, b"abc"));
    }
}

/// DPAPI.Encrypt in ShareX: CryptProtectData for the current user with no entropy, as base64.
/// ShareX writes `$DPAPIEncrypted$` before it in the settings file ([JsonEncrypt]).
pub fn dpapi_encrypt(text: &str) -> Option<String> {
    dpapi(text.as_bytes(), true).map(|b| lx_core::ai::base64(&b))
}

/// DPAPI.Decrypt: base64, then CryptUnprotectData. None when it was made for another user
/// or another PC, or is not DPAPI data at all.
pub fn dpapi_decrypt(base64: &str) -> Option<String> {
    let data = lx_core::ai::unbase64(base64)?;
    String::from_utf8(dpapi(&data, false)?).ok()
}

fn dpapi(data: &[u8], protect: bool) -> Option<Vec<u8>> {
    use windows::Win32::Foundation::{LocalFree, HLOCAL};
    use windows::Win32::Security::Cryptography::{CryptProtectData, CryptUnprotectData, CRYPTPROTECT_UI_FORBIDDEN, CRYPT_INTEGER_BLOB};
    let input = CRYPT_INTEGER_BLOB { cbData: data.len() as u32, pbData: data.as_ptr() as *mut u8 };
    let mut out = CRYPT_INTEGER_BLOB::default();
    unsafe {
        let r = if protect {
            CryptProtectData(&input, PCWSTR::null(), None, None, None, CRYPTPROTECT_UI_FORBIDDEN, &mut out)
        } else {
            CryptUnprotectData(&input, None, None, None, None, CRYPTPROTECT_UI_FORBIDDEN, &mut out)
        };
        r.ok()?;
        let bytes = std::slice::from_raw_parts(out.pbData, out.cbData as usize).to_vec();
        LocalFree(Some(HLOCAL(out.pbData as *mut _)));
        Some(bytes)
    }
}

#[cfg(test)]
mod dpapi_tests {
    #[test]
    fn dpapi_round_trips() {
        let enc = super::dpapi_encrypt("sk-test é").unwrap();
        assert_ne!(enc, "sk-test é");
        assert_eq!(super::dpapi_decrypt(&enc).as_deref(), Some("sk-test é"));
        assert_eq!(super::dpapi_decrypt("AQID"), None);
        assert_eq!(super::dpapi_decrypt("not base64!"), None);
    }
}
