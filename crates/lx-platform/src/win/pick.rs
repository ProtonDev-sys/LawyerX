//! The open-file dialog with what the video tools need beyond `wins::pick_file`: several
//! filters, a start folder and choosing more than one file.

use std::path::{Path, PathBuf};
use windows::core::{HSTRING, PCWSTR};
use windows::Win32::Foundation::HWND;
use windows::Win32::System::Com::{CoCreateInstance, CoInitializeEx, CoTaskMemFree, CLSCTX_INPROC_SERVER, COINIT_APARTMENTTHREADED};
use windows::Win32::UI::Shell::Common::COMDLG_FILTERSPEC;
use windows::Win32::UI::Shell::{FileOpenDialog, IFileOpenDialog, IShellItem, SHCreateItemFromParsingName, FOS_ALLOWMULTISELECT, FOS_FILEMUSTEXIST, FOS_FORCEFILESYSTEM, SIGDN_FILESYSPATH};

unsafe fn item_path(item: &IShellItem) -> Option<PathBuf> {
    let raw = item.GetDisplayName(SIGDN_FILESYSPATH).ok()?;
    let path = raw.to_string().ok().map(PathBuf::from);
    CoTaskMemFree(Some(raw.0 as *const _));
    path
}

/// Shows the system open dialog with `filters` ((name, `*.a;*.b`) pairs, the first selected),
/// starting in `start` when it is a folder. Returns the chosen files (none when cancelled).
pub fn open_files(owner: isize, title: &str, filters: &[(&str, &str)], start: Option<&Path>, multiple: bool) -> Vec<PathBuf> {
    let wide: Vec<(Vec<u16>, Vec<u16>)> = filters.iter().map(|(n, p)| (super::wide(n), super::wide(p))).collect();
    let specs: Vec<COMDLG_FILTERSPEC> = wide.iter().map(|(n, p)| COMDLG_FILTERSPEC { pszName: PCWSTR(n.as_ptr()), pszSpec: PCWSTR(p.as_ptr()) }).collect();
    let title = super::wide(title);
    unsafe {
        let _ = CoInitializeEx(None, COINIT_APARTMENTTHREADED);
        let Ok(dialog) = CoCreateInstance::<_, IFileOpenDialog>(&FileOpenDialog, None, CLSCTX_INPROC_SERVER) else { return Vec::new() };
        if let Ok(options) = dialog.GetOptions() {
            let mut o = options | FOS_FORCEFILESYSTEM | FOS_FILEMUSTEXIST;
            if multiple {
                o |= FOS_ALLOWMULTISELECT;
            }
            let _ = dialog.SetOptions(o);
        }
        let _ = dialog.SetTitle(PCWSTR(title.as_ptr()));
        if !specs.is_empty() {
            let _ = dialog.SetFileTypes(&specs);
        }
        if let Some(dir) = start.filter(|d| d.is_dir()) {
            if let Ok(item) = SHCreateItemFromParsingName::<_, _, IShellItem>(&HSTRING::from(dir.as_os_str()), None) {
                let _ = dialog.SetFolder(&item);
            }
        }
        if dialog.Show((owner != 0).then_some(HWND(owner as *mut _))).is_err() {
            return Vec::new();
        }
        let Ok(items) = dialog.GetResults() else { return Vec::new() };
        let count = items.GetCount().unwrap_or(0);
        (0..count).filter_map(|i| items.GetItemAt(i).ok()).filter_map(|item| item_path(&item)).collect()
    }
}
