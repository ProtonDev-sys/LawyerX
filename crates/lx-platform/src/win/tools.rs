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
}

// The handle is only used by the thread that owns the digest.
unsafe impl Send for Cng {}

impl Digest for Cng {
    fn update(&mut self, data: &[u8]) {
        // CNG takes at most u32::MAX bytes at once.
        for part in data.chunks(1 << 30) {
            unsafe {
                let _ = BCryptHashData(self.handle, part, 0);
            }
        }
    }

    fn finish(self: Box<Self>) -> Vec<u8> {
        let mut out = vec![0u8; self.len];
        unsafe {
            let _ = BCryptFinishHash(self.handle, &mut out, 0);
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
    status.is_ok().then(|| Box::new(Cng { handle, len: kind.bytes() }) as Box<dyn Digest>)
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
    fn hashes_in_parts_like_in_one() {
        let mut d = digest(HashKind::Sha256).unwrap();
        d.update(b"a");
        d.update(b"bc");
        assert_eq!(hex_upper(&d.finish()), of(HashKind::Sha256, b"abc"));
    }
}
