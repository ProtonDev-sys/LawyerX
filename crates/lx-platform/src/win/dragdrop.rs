//! Dragging a file out of LawyerX into another application.
//!
//! The data handed to Windows is the shell's own data object for the file, the same
//! object Explorer offers when you drag that file. So every drop target that accepts a
//! file from Explorer accepts it from LawyerX: chat apps, browsers, mail, editors.

use std::path::Path;
use windows::core::{implement, BOOL, HRESULT, HSTRING};
use windows::Win32::Foundation::{DRAGDROP_S_CANCEL, DRAGDROP_S_DROP, DRAGDROP_S_USEDEFAULTCURSORS, S_OK};
use windows::Win32::System::Com::IDataObject;
use windows::Win32::System::Ole::{DoDragDrop, IDropSource, IDropSource_Impl, DROPEFFECT, DROPEFFECT_COPY};
use windows::Win32::System::SystemServices::{MK_LBUTTON, MODIFIERKEYS_FLAGS};
use windows::Win32::UI::Shell::{BHID_DataObject, IShellItem, SHCreateItemFromParsingName};

#[implement(IDropSource)]
struct Source;

impl IDropSource_Impl for Source_Impl {
    fn QueryContinueDrag(&self, escape: BOOL, keys: MODIFIERKEYS_FLAGS) -> HRESULT {
        if escape.as_bool() {
            DRAGDROP_S_CANCEL
        } else if keys.0 & MK_LBUTTON.0 == 0 {
            // Button released: drop here.
            DRAGDROP_S_DROP
        } else {
            S_OK
        }
    }

    fn GiveFeedback(&self, _effect: DROPEFFECT) -> HRESULT {
        DRAGDROP_S_USEDEFAULTCURSORS
    }
}

/// The shell's data object for a file: what Explorer would offer for it.
pub fn file_data_object(path: &Path) -> windows::core::Result<IDataObject> {
    unsafe {
        let item: IShellItem = SHCreateItemFromParsingName(&HSTRING::from(path.as_os_str()), None)?;
        item.BindToHandler(None, &BHID_DataObject)
    }
}

/// Starts dragging `path`. Blocks until the drop or cancel, the way every Windows drag
/// does. Call on the interface thread (it must have OLE initialised, which the window
/// library does). Returns true if something accepted the file.
pub fn drag_file(path: &Path) -> bool {
    let Ok(data) = file_data_object(path) else {
        log::warn!("cannot drag {}: no data object", path.display());
        return false;
    };
    let source: IDropSource = Source.into();
    let mut effect = DROPEFFECT(0);
    let hr = unsafe { DoDragDrop(&data, &source, DROPEFFECT_COPY, &mut effect) };
    hr == DRAGDROP_S_DROP && effect.0 != 0
}

#[cfg(test)]
mod tests {
    use super::*;
    use windows::core::Interface;
    use windows::Win32::System::Com::{CoInitializeEx, COINIT_APARTMENTTHREADED, DVASPECT_CONTENT, FORMATETC, TYMED_HGLOBAL};
    use windows::Win32::System::Memory::{GlobalLock, GlobalUnlock};
    use windows::Win32::System::Ole::ReleaseStgMedium;

    /// The data object must carry the file as a file list (CF_HDROP), the format drop
    /// targets look for. Checked by reading it back the way a drop target would.
    #[test]
    fn data_object_offers_the_file_as_a_file_list() {
        unsafe {
            let _ = CoInitializeEx(None, COINIT_APARTMENTTHREADED);
        }
        let path = std::env::temp_dir().join(format!("lawyerx-drag-test-{}.png", std::process::id()));
        std::fs::write(&path, b"not really a png").unwrap();
        let data = file_data_object(&path).expect("data object");
        let format = FORMATETC { cfFormat: 15, ptd: std::ptr::null_mut(), dwAspect: DVASPECT_CONTENT.0, lindex: -1, tymed: TYMED_HGLOBAL.0 as u32 };
        unsafe {
            let mut medium = data.GetData(&format).expect("CF_HDROP present");
            let h = medium.u.hGlobal;
            let p = GlobalLock(h) as *const u8;
            assert!(!p.is_null());
            // DROPFILES: first field is the offset of the file list; `fWide` is the last field.
            let offset = *(p as *const u32) as usize;
            let wide = *(p.add(16) as *const i32) != 0;
            assert!(wide, "file names are UTF-16");
            let mut names = Vec::new();
            let mut q = p.add(offset) as *const u16;
            loop {
                let mut s = Vec::new();
                while *q != 0 {
                    s.push(*q);
                    q = q.add(1);
                }
                if s.is_empty() {
                    break;
                }
                names.push(String::from_utf16_lossy(&s));
                q = q.add(1);
            }
            let _ = GlobalUnlock(h);
            ReleaseStgMedium(&mut medium);
            assert_eq!(names.len(), 1);
            // The same file, whichever form of its path each side uses (a CI runner's temp
            // folder is an 8.3 short path; the shell hands back the long one).
            let same = |p: &Path| std::fs::canonicalize(p).ok();
            assert_eq!(same(Path::new(&names[0])), same(&path), "{names:?}");
        }
        let _ = data.cast::<IDataObject>();
        let _ = std::fs::remove_file(&path);
    }
}
